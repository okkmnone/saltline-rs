//! Native Enemy GameObject lifecycle, combat and mission-owned token requests.
use std::sync::Arc;

use engine::world::{
    objects::{BehaviourContext, Health, NativeBehaviour},
    physics::CollisionWorld,
};

use crate::{
    actors::{
        aiming::PlayerMotion,
        attack_cycle::AttackStage,
        combat_tokens::CombatTokens,
        enemies::{CombatRng, Enemy, EnemyFrame, EnemyStep},
    },
    mission::behaviours::{
        IncomingAttacks, PlayerPosition, SimulationPhase, StaticNavigation, StaticPhysics,
    },
};

/// A single machine opponent owns this behaviour next to its Enemy component.
/// The shared tokens only bound when separate GameObjects may start ranged volleys.
pub struct EnemyActorBehaviour;

impl NativeBehaviour for EnemyActorBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Enemies) {
            return;
        }
        let Some(player) = ctx.get_resource::<PlayerPosition>().copied() else {
            return;
        };
        let motion = ctx
            .get_resource::<PlayerMotion>()
            .copied()
            .unwrap_or_default();
        let Some(physics) = ctx
            .get_resource::<StaticPhysics>()
            .map(|value| Arc::<CollisionWorld>::clone(&value.0))
        else {
            return;
        };
        let navigation = ctx
            .get_resource::<StaticNavigation>()
            .map(|value| Arc::clone(&value.0));
        let Some(mut rng) = ctx.get_resource::<CombatRng>().copied() else {
            return;
        };
        let dt = ctx.delta_time();
        let owner = ctx.owner();
        let alive = ctx.get_component::<Health>().is_some_and(Health::alive);
        let Some(enemy) = ctx.get_component_mut::<Enemy>() else {
            return;
        };
        let before = enemy.attack.stage;
        let previous_position = enemy.pos;
        let attack = enemy.advance(
            EnemyFrame {
                player: player.0,
                world: &physics,
                navigation: navigation.as_deref(),
                motion,
                delta_time: dt,
                alive,
            },
            &mut rng.0,
        );
        let position = enemy.pos;
        let step_event = enemy.take_step_event(owner, previous_position, dt, alive);
        // Browser Hound wrecks settle and persist until roughly 6.5 s;
        // airborne Gulls retire after falling below the playable surface.
        let expired = !alive && enemy.death_age >= enemy.kind.wreck_duration();
        let starting = matches!(before, AttackStage::Ready)
            && matches!(enemy.attack.stage, AttackStage::Telegraph { .. });
        let holding = matches!(
            enemy.attack.stage,
            AttackStage::Telegraph { .. } | AttackStage::Burst { .. }
        );
        let kind = enemy.kind;

        // The enemy owns its attack timeline; the scene resource only approves
        // a new warning after the per-actor logic has checked awareness/cover.
        if starting {
            let granted = ctx
                .get_resource_mut::<CombatTokens>()
                .expect("mission token resource")
                .request(owner, kind);
            if !granted {
                ctx.get_component_mut::<Enemy>()
                    .expect("Enemy Component")
                    .attack
                    .cancel();
            }
        } else if !holding {
            ctx.get_resource_mut::<CombatTokens>()
                .expect("mission token resource")
                .release(owner);
        }

        ctx.transform_mut().position = position;
        if let Some(random) = ctx.get_resource_mut::<CombatRng>() {
            *random = rng;
        }
        if let Some(attack) = attack
            && let Some(buffer) = ctx.get_resource_mut::<IncomingAttacks>()
        {
            buffer.0.push(attack);
        }
        if let Some(step) = step_event {
            ctx.emit(EnemyStep {
                owner: step.owner,
                position: step.position,
                speed: step.speed,
            });
        }
        if expired {
            ctx.destroy_self();
        }
    }

    fn on_disable(&mut self, ctx: &mut BehaviourContext<'_>) {
        if let Some(enemy) = ctx.get_component_mut::<Enemy>() {
            enemy.attack.cancel();
            enemy.volley.interrupt();
        }
        let owner = ctx.owner();
        if let Some(tokens) = ctx.get_resource_mut::<CombatTokens>() {
            tokens.release(owner);
        }
    }

    fn on_destroy(&mut self, ctx: &mut BehaviourContext<'_>) {
        let owner = ctx.owner();
        if let Some(tokens) = ctx.get_resource_mut::<CombatTokens>() {
            tokens.release(owner);
        }
    }
}
