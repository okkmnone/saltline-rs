//! Native single-Hound windup, cover-aware lunge and recovery.
//! Lives alongside the Enemy Component, not in an ECS/scheduler.
use engine::{math::Vector3, world::physics::CollisionWorld};

/// Source-authored melee tunables (seconds, world units, health).
pub const WINDUP_SECONDS: f32 = 0.28;
pub const LUNGE_SECONDS: f32 = 0.36;
pub const RECOVERY_SECONDS: f32 = 0.55;
pub const COOLDOWN_SECONDS: f32 = 3.5;
pub const LUNGE_RANGE: f32 = 3.0;
pub const LUNGE_SPEED: f32 = 9.5;
pub const STRIKE_RANGE: f32 = 1.35;
pub const STRIKE_DAMAGE: f32 = 15.0;

/// One Hound's current melee stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MeleeStage {
    #[default]
    Ready,
    Windup {
        remaining: f32,
    },
    Lunging {
        remaining: f32,
    },
    Recovery {
        remaining: f32,
    },
}

/// A fixed-step result, consumed only by the owning Hound behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeleeStep {
    Inactive,
    Active,
    Hit,
}

/// State for one native Hound. The cooldown is independent of ranged cooldown.
#[derive(Clone, Copy, Debug, Default)]
pub struct HoundMelee {
    pub stage: MeleeStage,
    pub cooldown: f32,
}

impl HoundMelee {
    pub const fn is_winding_up(&self) -> bool {
        matches!(self.stage, MeleeStage::Windup { .. })
    }

    /// Cancel an attack on death, preserving the original cooldown on other cancels.
    pub fn cancel(&mut self) {
        self.stage = MeleeStage::Ready;
    }

    fn recover(&mut self) {
        self.stage = MeleeStage::Recovery {
            remaining: RECOVERY_SECONDS,
        };
        self.cooldown = COOLDOWN_SECONDS;
    }

    /// Step one native melee state using the same static collision as Hound movement.
    ///
    /// A warning begins only during visible engagement within 3 m. Its victim
    /// can retreat, hide behind cover, or dodge the 0.36s charge.
    pub fn tick(
        &mut self,
        position: &mut Vector3,
        player: Vector3,
        physics: &CollisionWorld,
        visible: bool,
        dt: f32,
    ) -> MeleeStep {
        self.cooldown = (self.cooldown - dt).max(0.0);
        let delta = player - *position;
        let visible = visible && delta.y.abs() < 1.0;
        let flat = delta.with_y(0.0);
        let distance = flat.length();
        match self.stage {
            MeleeStage::Ready => {
                if visible && self.cooldown <= 0.0 && distance < LUNGE_RANGE {
                    self.stage = MeleeStage::Windup {
                        remaining: WINDUP_SECONDS,
                    };
                    return MeleeStep::Active;
                }
                MeleeStep::Inactive
            }
            MeleeStage::Windup { remaining } => {
                if !visible {
                    self.cancel();
                    return MeleeStep::Inactive;
                }
                let remaining = remaining - dt;
                if remaining <= 0.0 {
                    self.stage = MeleeStage::Lunging {
                        remaining: LUNGE_SECONDS,
                    };
                } else {
                    self.stage = MeleeStage::Windup { remaining };
                }
                MeleeStep::Active
            }
            MeleeStage::Lunging { remaining } => {
                if !visible {
                    self.recover();
                    return MeleeStep::Active;
                }
                let travel = flat.normalize_or_zero() * (LUNGE_SPEED * dt);
                // Block the actual travel segment, not just its destination.
                let chest = *position + Vector3::Y * 0.9;
                let path_clear = physics.line_of_sight(chest, chest + travel);
                let before = *position;
                if path_clear {
                    *position = physics.move_with_slide(*position, travel, 0.48, 1.25);
                }
                let blocked = !path_clear || (*position - before).length_squared() < 1e-7;
                let horizontal = Vector3::new(player.x - position.x, 0.0, player.z - position.z);
                if horizontal.length() < STRIKE_RANGE
                    && physics
                        .line_of_sight(*position + Vector3::Y * 0.95, player + Vector3::Y * 0.95)
                {
                    self.recover();
                    return MeleeStep::Hit;
                }
                let remaining = remaining - dt;
                if remaining <= 0.0 || blocked {
                    self.recover();
                } else {
                    self.stage = MeleeStage::Lunging { remaining };
                }
                MeleeStep::Active
            }
            MeleeStage::Recovery { remaining } => {
                let remaining = remaining - dt;
                if remaining <= 0.0 {
                    self.stage = MeleeStage::Ready;
                } else {
                    self.stage = MeleeStage::Recovery { remaining };
                }
                MeleeStep::Active
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_parameters_are_preserved() {
        assert_eq!(
            (
                WINDUP_SECONDS,
                LUNGE_SECONDS,
                RECOVERY_SECONDS,
                COOLDOWN_SECONDS
            ),
            (0.28, 0.36, 0.55, 3.5)
        );
        assert_eq!(
            (LUNGE_RANGE, LUNGE_SPEED, STRIKE_RANGE, STRIKE_DAMAGE),
            (3.0, 9.5, 1.35, 15.0)
        );
    }

    #[test]
    fn windup_then_approach_delivers_exactly_one_hit_and_recovers() {
        let run = || {
            let physics = CollisionWorld::default();
            let mut melee = HoundMelee::default();
            let mut hound = Vector3::ZERO;
            let player = Vector3::new(0.0, 0.0, 2.65);
            let mut shots = Vec::new();
            let mut first_move = None;
            for frame in 0..120 {
                let result = melee.tick(&mut hound, player, &physics, true, 1.0 / 60.0);
                if hound != Vector3::ZERO && first_move.is_none() {
                    first_move = Some(frame);
                }
                if result == MeleeStep::Hit {
                    shots.push(frame);
                }
            }
            (shots, first_move, hound, melee.cooldown)
        };
        let result = run();
        assert_eq!(result, run());
        assert_eq!(result.0.len(), 1);
        assert!(result.0[0] >= 17, "must wind up before striking");
        assert!(result.1.is_some_and(|frame| frame >= 17));
        assert!(result.2.z > 1.0);
        assert!(result.3 > 0.0);
    }

    #[test]
    fn retreating_or_cover_dodges_a_wound_up_hound() {
        let physics = CollisionWorld::default();
        let mut melee = HoundMelee::default();
        let mut hound = Vector3::ZERO;
        let nearby = Vector3::new(0.0, 0.0, 2.7);
        assert_eq!(
            melee.tick(&mut hound, nearby, &physics, true, 1.0 / 60.0),
            MeleeStep::Active
        );
        for _ in 0..18 {
            melee.tick(&mut hound, nearby, &physics, true, 1.0 / 60.0);
        }
        let away = Vector3::new(0.0, 0.0, 8.5);
        for _ in 0..30 {
            assert_ne!(
                melee.tick(&mut hound, away, &physics, true, 1.0 / 60.0),
                MeleeStep::Hit
            );
        }
        assert!(melee.cooldown > 0.0);

        let mut blocked = HoundMelee::default();
        let mut pos = Vector3::ZERO;
        assert_eq!(
            blocked.tick(&mut pos, nearby, &physics, true, 1.0 / 60.0),
            MeleeStep::Active
        );
        assert_eq!(
            blocked.tick(&mut pos, nearby, &physics, false, 1.0 / 60.0),
            MeleeStep::Inactive
        );
        assert_eq!(blocked.stage, MeleeStage::Ready);
    }

    #[test]
    fn physical_cover_stops_a_lunge_and_cannot_receive_a_hit_through_it() {
        let mut world = CollisionWorld::default();
        world.add(Vector3::new(0.0, 1.0, 1.4), Vector3::new(5.0, 2.0, 0.20));
        let mut melee = HoundMelee::default();
        let mut pos = Vector3::ZERO;
        let target = Vector3::new(0.0, 0.0, 2.65);
        // Start with visibility, then add intervening cover before the charge.
        assert_eq!(
            melee.tick(
                &mut pos,
                target,
                &CollisionWorld::default(),
                true,
                1.0 / 60.0
            ),
            MeleeStep::Active
        );
        for _ in 0..35 {
            assert_ne!(
                melee.tick(&mut pos, target, &world, true, 1.0 / 60.0),
                MeleeStep::Hit
            );
            if matches!(melee.stage, MeleeStage::Recovery { .. }) {
                break;
            }
        }
        assert!(pos.z < 1.35);
        assert_eq!(
            melee.stage,
            MeleeStage::Recovery {
                remaining: RECOVERY_SECONDS
            }
        );
    }
}
