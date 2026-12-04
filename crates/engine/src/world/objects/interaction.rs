//! Native, reusable hold-to-interact GameObject component and behaviour.
use super::{
    component::{BehaviourContext, NativeBehaviour},
    hierarchy::GameObjectId,
};
use glam::Vec3;

/// Camera-facing and proximity constraints for one interactable GameObject.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InteractionSettings {
    pub hold_seconds: f32,
    pub decay_per_second: f32,
    pub max_distance: f32,
    pub min_facing_dot: f32,
    pub focus_offset: Vec3,
}
impl InteractionSettings {
    /// Construct validated native interaction settings.
    ///
    /// # Panics
    /// Panics for non-finite or invalid durations, ranges, and facing thresholds.
    pub fn new(
        hold_seconds: f32,
        decay_per_second: f32,
        max_distance: f32,
        min_facing_dot: f32,
        focus_offset: Vec3,
    ) -> Self {
        assert!(hold_seconds.is_finite() && hold_seconds > 0.0);
        assert!(decay_per_second.is_finite() && decay_per_second >= 0.0);
        assert!(max_distance.is_finite() && max_distance > 0.0);
        assert!(min_facing_dot.is_finite() && (-1.0..=1.0).contains(&min_facing_dot));
        assert!(focus_offset.is_finite());
        Self {
            hold_seconds,
            decay_per_second,
            max_distance,
            min_facing_dot,
            focus_offset,
        }
    }
}

/// One object owns its interaction configuration, progress, and completion state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoldInteraction {
    pub settings: InteractionSettings,
    progress: f32,
    complete: bool,
}
impl HoldInteraction {
    pub const fn new(settings: InteractionSettings) -> Self {
        Self {
            settings,
            progress: 0.0,
            complete: false,
        }
    }
    pub const fn progress(&self) -> f32 {
        self.progress
    }
    pub const fn complete(&self) -> bool {
        self.complete
    }
    pub fn reset(&mut self) {
        self.progress = 0.0;
        self.complete = false;
    }
    /// Eligibility check only; no gameplay side effects or global object query.
    pub fn can_focus(
        &self,
        object_position: Vec3,
        observer_ground: Vec3,
        camera_eye: Vec3,
        camera_forward: Vec3,
    ) -> bool {
        if self.complete {
            return false;
        }
        let flat = Vec3::new(
            object_position.x - observer_ground.x,
            0.0,
            object_position.z - observer_ground.z,
        );
        let camera_to_target = object_position + self.settings.focus_offset - camera_eye;
        flat.length() < self.settings.max_distance
            && camera_to_target.normalize_or_zero().dot(camera_forward)
                > self.settings.min_facing_dot
    }
}

/// Input to native hold behaviours, supplied only during the game's interaction phase.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InteractionFrame {
    pub enabled: bool,
    pub target: Option<GameObjectId>,
    pub holding: bool,
}
/// One-shot native completion notification; mission semantics belong to the game crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteractionCompleted {
    pub owner: GameObjectId,
}

/// Generic native behaviour attached to a specific GameObject.
pub struct HoldInteractionBehaviour;
impl NativeBehaviour for HoldInteractionBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        let Some(frame) = ctx.get_resource::<InteractionFrame>().copied() else {
            return;
        };
        if !frame.enabled {
            return;
        }
        let owner = ctx.owner();
        let dt = ctx.delta_time();
        let Some(interaction) = ctx.get_component_mut::<HoldInteraction>() else {
            return;
        };
        if interaction.complete {
            return;
        }
        let before = interaction.progress;
        if frame.target == Some(owner) && frame.holding {
            interaction.progress = (before + dt / interaction.settings.hold_seconds).min(1.0);
        } else {
            interaction.progress = (before - dt * interaction.settings.decay_per_second).max(0.0);
        }
        if interaction.progress >= 1.0 {
            interaction.complete = true;
            ctx.emit(InteractionCompleted { owner });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::objects::ObjectWorld;
    #[test]
    fn hold_interaction_emits_once_and_resets_without_replacing_the_object() {
        let mut world = ObjectWorld::new();
        let id = world.spawn("test terminal");
        let rule = InteractionSettings::new(2.4, 0.8, 2.2, 0.45, Vec3::Y * 1.15);
        world
            .get_mut(id)
            .expect("terminal")
            .add_component(HoldInteraction::new(rule));
        world
            .get_mut(id)
            .expect("terminal")
            .add_behaviour(HoldInteractionBehaviour);
        world.register_events::<InteractionCompleted>();
        world.insert_resource(InteractionFrame {
            enabled: true,
            target: Some(id),
            holding: true,
        });
        for _ in 0..30 {
            world.tick_fixed(1.0 / 60.0);
        }
        assert!(
            (world
                .get_component::<HoldInteraction>(id)
                .expect("hold")
                .progress()
                - 30.0 / 144.0)
                .abs()
                < 0.001
        );
        world.insert_resource(InteractionFrame {
            enabled: true,
            target: None,
            holding: false,
        });
        for _ in 0..30 {
            world.tick_fixed(1.0 / 60.0);
        }
        assert_eq!(
            world
                .get_component::<HoldInteraction>(id)
                .expect("hold")
                .progress(),
            0.0
        );
        world.insert_resource(InteractionFrame {
            enabled: true,
            target: Some(id),
            holding: true,
        });
        for _ in 0..150 {
            world.tick_fixed(1.0 / 60.0);
        }
        assert_eq!(
            world.drain_events::<InteractionCompleted>(),
            vec![InteractionCompleted { owner: id }]
        );
        for _ in 0..120 {
            world.tick_fixed(1.0 / 60.0);
        }
        assert!(world.drain_events::<InteractionCompleted>().is_empty());
        world
            .get_component_mut::<HoldInteraction>(id)
            .expect("hold")
            .reset();
        for _ in 0..150 {
            world.tick_fixed(1.0 / 60.0);
        }
        assert_eq!(world.drain_events::<InteractionCompleted>().len(), 1);
    }
    #[test]
    fn multiple_objects_emit_in_stable_order_and_respect_disabled_parents() {
        let mut world = ObjectWorld::new();
        let parent = world.spawn("mission");
        let first = world.spawn_child(parent, "first").expect("first");
        let second = world.spawn_child(parent, "second").expect("second");
        let settings = InteractionSettings::new(0.05, 0.8, 2.2, 0.45, Vec3::Y);
        for id in [first, second] {
            world
                .get_mut(id)
                .expect("child")
                .add_component(HoldInteraction::new(settings));
            world
                .get_mut(id)
                .expect("child")
                .add_behaviour(HoldInteractionBehaviour);
        }
        world.register_events::<InteractionCompleted>();
        world.insert_resource(InteractionFrame {
            enabled: false,
            target: Some(first),
            holding: true,
        });
        world.tick_fixed(1.0);
        assert_eq!(
            world
                .get_component::<HoldInteraction>(first)
                .expect("hold")
                .progress(),
            0.0
        );
        world.insert_resource(InteractionFrame {
            enabled: true,
            target: Some(first),
            holding: true,
        });
        world.set_active(parent, false).expect("parent");
        world.tick_fixed(1.0);
        assert!(world.drain_events::<InteractionCompleted>().is_empty());
        world.set_active(parent, true).expect("parent");
        world.tick_fixed(1.0);
        world.insert_resource(InteractionFrame {
            enabled: true,
            target: Some(second),
            holding: true,
        });
        world.tick_fixed(1.0);
        world.register_events::<InteractionCompleted>();
        assert_eq!(
            world.drain_events::<InteractionCompleted>(),
            vec![
                InteractionCompleted { owner: first },
                InteractionCompleted { owner: second }
            ],
        );
        assert!(world.drain_events::<InteractionCompleted>().is_empty());
    }

    #[test]
    fn focus_requires_proximity_and_camera_alignment() {
        let rule = InteractionSettings::new(2.4, 0.8, 2.2, 0.45, Vec3::Y * 1.15);
        let state = HoldInteraction::new(rule);
        let target = Vec3::new(0.0, 0.0, 1.0);
        let eye = Vec3::new(0.0, 1.68, 0.0);
        let from = Vec3::ZERO;
        assert!(state.can_focus(target, from, eye, Vec3::Z));
        assert!(!state.can_focus(target, from, eye, -Vec3::Z));
        assert!(!state.can_focus(Vec3::new(0.0, 0.0, 4.0), from, eye, Vec3::Z));
    }
}
