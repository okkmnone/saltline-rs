//! Native NativeBehaviour adapters for object-owned core mechanics.
//! Explicit phases preserve gameplay update order without ECS scheduling.
use engine::{
    math::Vector3,
    platform::input::Input,
    world::{
        objects::{BehaviourContext, Health, NativeBehaviour},
        physics::CollisionWorld,
    },
};
use std::sync::Arc;
use winit::keyboard::KeyCode;

use crate::{
    actors::{aiming::PlayerMotion, enemies::Attack, player::Player},
    weapon::Weapon,
};

/// Explicit fixed-step phases, dispatched on the small GameObject hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulationPhase {
    Movement,
    Weapons,
    Objectives,
    Enemies,
    Projectiles,
}

/// Immutable input snapshot supplied by the human-input/harness adapter.
#[derive(Debug, Clone, Default)]
pub struct FrameInput(pub Input);

/// Read-only static world collision reused across native behaviours.
#[derive(Clone)]
pub struct StaticPhysics(pub Arc<CollisionWorld>);

/// Reusable authored-ground walkability for native Hound route planning.
/// Generated once per port level; not an ECS navigation component array.
#[derive(Clone)]
pub struct StaticNavigation(pub Arc<engine::world::navigation::NavigationGrid>);

/// Player position after the movement behaviour has completed.
#[derive(Clone, Copy, Default)]
pub struct PlayerPosition(pub Vector3);

/// One-frame weapon firing request emitted from an owned weapon component.
#[derive(Default)]
pub struct WeaponTrigger(pub bool);

/// Enemy combat results transferred back to the mission event controller.
#[derive(Default)]
pub struct IncomingAttacks(pub Vec<Attack>);

/// Regenerate the owner's native Health component on its fixed movement phase.
pub struct PlayerVitalsBehaviour;
impl NativeBehaviour for PlayerVitalsBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Movement) {
            return;
        }
        let dt = ctx.delta_time();
        if let Some(health) = ctx.get_component_mut::<Health>() {
            health.tick(dt);
        }
    }
}

pub struct PlayerMovementBehaviour;
impl NativeBehaviour for PlayerMovementBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Movement) {
            return;
        }
        let Some(input) = ctx
            .get_resource::<FrameInput>()
            .map(|resource| resource.0.clone())
        else {
            return;
        };
        let Some(physics) = ctx
            .get_resource::<StaticPhysics>()
            .map(|resource| Arc::clone(&resource.0))
        else {
            return;
        };
        let dt = ctx.delta_time();
        if !ctx.get_component::<Health>().is_some_and(Health::alive) {
            return;
        }
        let Some(player) = ctx.get_component_mut::<Player>() else {
            return;
        };
        let prior = player.pos;
        player.update(&input, &physics, dt);
        let position = player.pos;
        let fall_damage = player.take_landing_damage();
        if fall_damage > 0.0 {
            let applied = ctx
                .get_component_mut::<Health>()
                .map(|health| health.damage(fall_damage).applied)
                .unwrap_or(0.0);
            if let Some(player) = ctx.get_component_mut::<Player>() {
                player.on_damage(applied);
            }
        }
        ctx.transform_mut().position = position;
        if let Some(motion) = ctx.get_resource_mut::<PlayerMotion>() {
            motion.observe(prior, position, dt);
        }
        if let Some(known) = ctx.get_resource_mut::<PlayerPosition>() {
            known.0 = position;
        }
    }
}

pub struct WeaponControlBehaviour;
impl NativeBehaviour for WeaponControlBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Weapons) {
            return;
        }
        let Some(input) = ctx
            .get_resource::<FrameInput>()
            .map(|resource| resource.0.clone())
        else {
            return;
        };
        let dt = ctx.delta_time();
        let fired = ctx
            .get_component_mut::<Weapon>()
            .is_some_and(|weapon| weapon.update(&input, dt, !input.held(KeyCode::KeyE)));
        if let Some(shot) = ctx.get_resource_mut::<WeaponTrigger>() {
            shot.0 = fired;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mission::objects::MissionObjects, world::Level};

    #[test]
    fn native_player_gameobject_resolves_elevated_collision_in_movement_phase() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        let mut collision = CollisionWorld::default();
        collision.add(Vector3::new(-32.0, 1.0, 6.0), Vector3::new(4.0, 2.0, 4.0));
        objects
            .world
            .insert_resource(StaticPhysics(Arc::new(collision)));
        objects.player_mut().pos = Vector3::new(-32.0, 4.5, 6.0);
        objects.player_mut().vel = Vector3::ZERO;
        objects.player_mut().on_ground = false;
        let neutral = Input::default();
        for _ in 0..100 {
            objects.prepare_frame(&neutral);
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
            if objects.player().on_ground {
                break;
            }
        }
        assert!((objects.player().pos.y - 2.0).abs() < 0.001);
        assert!(objects.player().on_ground);
        assert_eq!(
            objects
                .world
                .get(objects.player_id())
                .expect("Player GameObject")
                .transform
                .position,
            objects.player().pos,
        );
        assert_eq!(
            objects
                .world
                .get_resource::<PlayerPosition>()
                .expect("typed PlayerPosition")
                .0,
            objects.player().pos,
        );
    }

    #[test]
    fn native_player_impact_reduces_owned_health_and_updates_render_response() {
        let mut objects = MissionObjects::new(&Level::new());
        objects
            .world
            .insert_resource(StaticPhysics(Arc::new(CollisionWorld::default())));
        {
            let player = objects.player_mut();
            player.pos = Vector3::new(-32.0, 18.0, 6.0);
            player.on_ground = false;
            player.vel = Vector3::ZERO;
        }
        for _ in 0..150 {
            objects.prepare_frame(&Input::default());
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
            if objects.player().on_ground {
                break;
            }
        }
        assert!(objects.player().on_ground);
        assert!(objects.player_health().current() < 50.0);
        assert!(objects.player().hurt_flash > 0.0);
        assert_eq!(
            objects
                .world
                .get(objects.player_id())
                .expect("player")
                .transform
                .position,
            objects.player().pos
        );
        let damaged = objects.player_health().current();
        objects.prepare_frame(&Input::default());
        objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        assert_eq!(objects.player_health().current(), damaged);
    }

    #[test]
    fn native_player_gameobject_buffers_jump_until_crate_landing() {
        use winit::keyboard::KeyCode;
        let mut objects = MissionObjects::new(&Level::new());
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(4.0, 2.0, 4.0));
        objects
            .world
            .insert_resource(StaticPhysics(Arc::new(physics)));
        {
            let player = objects.player_mut();
            player.pos = Vector3::new(0.0, 2.27, 0.0);
            player.vel = Vector3::new(0.0, -5.0, 0.0);
            player.on_ground = false;
        }
        let mut jump = Input::default();
        jump.set_key(KeyCode::Space, true);
        objects.prepare_frame(&jump);
        objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        assert!(objects.player().vel.y < 0.0);
        jump.end_frame();
        let mut grounded_once = false;
        let mut bounced = false;
        for _ in 0..9 {
            objects.prepare_frame(&jump);
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
            grounded_once |= objects.player().on_ground;
            if grounded_once && objects.player().vel.y > 0.0 {
                bounced = true;
                break;
            }
        }
        assert!(
            grounded_once && bounced,
            "native Movement phase must consume queued jump after contact"
        );
        assert!(objects.player().pos.y >= 2.0);
        assert_eq!(
            objects
                .world
                .get(objects.player_id())
                .expect("Player GameObject")
                .transform
                .position,
            objects.player().pos,
        );
        assert_eq!(
            objects
                .world
                .get_resource::<PlayerPosition>()
                .expect("position")
                .0,
            objects.player().pos,
        );
    }

    #[test]
    fn movement_weapon_and_enemy_behaviours_execute_once_in_their_phases() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        let before = objects.player().pos;
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        objects.prepare_frame(&input);
        objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        assert_ne!(objects.player().pos, before);
        let moved = objects.player().pos;
        objects.tick_phase(SimulationPhase::Weapons, 1.0 / 60.0);
        assert_eq!(objects.player().pos, moved);
        assert_eq!(objects.weapon().selected().index(), 0);
        objects.tick_phase(SimulationPhase::Enemies, 1.0 / 60.0);
        assert_eq!(objects.player().pos, moved);
        assert_eq!(
            objects
                .world
                .get(objects.player_id())
                .expect("player")
                .transform
                .position,
            moved
        );
    }
}
