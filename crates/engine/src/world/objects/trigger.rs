//! A simple, object-owned proximity trigger for native fixed-step gameplay.
//! All checks run on the owning GameObject, never an ECS global collider query.
use super::{
    component::{BehaviourContext, NativeBehaviour},
    hierarchy::GameObjectId,
};
use glam::Vec3;

/// A planar (X/Z) circular trigger, suitable for dock and objective zones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProximityTrigger {
    radius: f32,
    fired: bool,
}
impl ProximityTrigger {
    /// Construct a radius in world units.
    ///
    /// # Panics
    /// Panics for non-positive or non-finite radii.
    pub fn new(radius: f32) -> Self {
        assert!(radius.is_finite() && radius > 0.0);
        Self {
            radius,
            fired: false,
        }
    }
    pub fn reached(&self) -> bool {
        self.fired
    }
    pub fn reset(&mut self) {
        self.fired = false;
    }
    pub fn contains(&self, origin: Vec3, point: Vec3) -> bool {
        let dx = origin.x - point.x;
        let dz = origin.z - point.z;
        dx * dx + dz * dz < self.radius * self.radius
    }
}

/// An explicit observer snapshot, provided by the hosting game only in its relevant phase.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProximityFrame {
    pub enabled: bool,
    pub position: Vec3,
}
/// One-shot native proximity entry for the owning GameObject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProximityReached {
    pub owner: GameObjectId,
}
/// Native trigger logic independent of extraction, weapons and game-specific rules.
pub struct ProximityTriggerBehaviour;
impl NativeBehaviour for ProximityTriggerBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        let Some(frame) = ctx.get_resource::<ProximityFrame>().copied() else {
            return;
        };
        if !frame.enabled {
            return;
        }
        let origin = ctx.transform().position;
        let owner = ctx.owner();
        let Some(trigger) = ctx.get_component_mut::<ProximityTrigger>() else {
            return;
        };
        if !trigger.fired && trigger.contains(origin, frame.position) {
            trigger.fired = true;
            ctx.emit(ProximityReached { owner });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::objects::{ObjectWorld, Transform};

    #[test]
    fn radius_is_horizontal_strict_and_one_shot() {
        let mut world = ObjectWorld::new();
        let id = world.spawn("dock");
        let obj = world.get_mut(id).expect("dock");
        obj.transform = Transform::at(Vec3::new(29.0, 0.0, 12.0));
        obj.add_component(ProximityTrigger::new(2.5));
        obj.add_behaviour(ProximityTriggerBehaviour);
        world.register_events::<ProximityReached>();
        world.insert_resource(ProximityFrame {
            enabled: false,
            position: Vec3::new(29.0, 500.0, 12.0),
        });
        world.tick_fixed(1.0 / 60.0);
        assert!(world.drain_events::<ProximityReached>().is_empty());
        world.insert_resource(ProximityFrame {
            enabled: true,
            position: Vec3::new(31.5, 8.0, 12.0),
        });
        world.tick_fixed(1.0 / 60.0);
        assert!(world.drain_events::<ProximityReached>().is_empty());
        world.insert_resource(ProximityFrame {
            enabled: true,
            position: Vec3::new(31.49, 8.0, 12.0),
        });
        world.tick_fixed(1.0 / 60.0);
        assert_eq!(
            world.drain_events::<ProximityReached>(),
            vec![ProximityReached { owner: id }]
        );
        world.tick_fixed(1.0 / 60.0);
        assert!(world.drain_events::<ProximityReached>().is_empty());
        world
            .get_component_mut::<ProximityTrigger>(id)
            .expect("trigger")
            .reset();
        world.tick_fixed(1.0 / 60.0);
        assert_eq!(world.drain_events::<ProximityReached>().len(), 1);
    }
    #[test]
    fn parent_activation_prevents_proximity_events() {
        let mut world = ObjectWorld::new();
        let parent = world.spawn("mission");
        let id = world.spawn_child(parent, "dock").expect("child");
        world
            .get_mut(id)
            .expect("dock")
            .add_component(ProximityTrigger::new(2.5));
        world
            .get_mut(id)
            .expect("dock")
            .add_behaviour(ProximityTriggerBehaviour);
        world.register_events::<ProximityReached>();
        world.insert_resource(ProximityFrame {
            enabled: true,
            position: Vec3::ZERO,
        });
        world.set_active(parent, false).expect("mission");
        world.tick_fixed(1.0 / 60.0);
        assert!(world.drain_events::<ProximityReached>().is_empty());
        world.set_active(parent, true).expect("mission");
        world.tick_fixed(1.0 / 60.0);
        assert_eq!(
            world.drain_events::<ProximityReached>(),
            vec![ProximityReached { owner: id }]
        );
    }
}
