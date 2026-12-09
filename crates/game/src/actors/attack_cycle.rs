//! Per-enemy native telegraph/burst firing sequence; not ECS.
use super::enemies::EnemyKind;

/// Stage of a single enemy's weapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackStage {
    Ready,
    Telegraph { remaining: f32 },
    Burst { until_next: f32, shots_left: u8 },
}

/// Source-authored attack pattern, measured in fixed-step seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackPattern {
    pub telegraph: f32,
    pub shots: u8,
    pub shot_gap: f32,
    pub cooldown_min: f32,
    pub cooldown_max: f32,
}
impl EnemyKind {
    pub const fn attack_pattern(self) -> AttackPattern {
        match self {
            Self::Gull => AttackPattern {
                telegraph: 0.55,
                shots: 3,
                shot_gap: 0.12,
                cooldown_min: 1.9,
                cooldown_max: 3.3,
            },
            Self::Hound => AttackPattern {
                telegraph: 0.5,
                shots: 4,
                shot_gap: 0.11,
                cooldown_min: 1.8,
                cooldown_max: 3.0,
            },
        }
    }
}

/// Mutable attack sequence on one native Enemy Component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackCycle {
    pub stage: AttackStage,
}
impl Default for AttackCycle {
    fn default() -> Self {
        Self {
            stage: AttackStage::Ready,
        }
    }
}
impl AttackCycle {
    pub fn cancel(&mut self) {
        self.stage = AttackStage::Ready;
    }

    pub const fn is_telegraphing(&self) -> bool {
        matches!(self.stage, AttackStage::Telegraph { .. })
    }

    /// Return true only on a scheduled shot frame.
    /// Visibility includes awareness, range and cover-clear raycast;
    /// losing visibility interrupts telegraph and burst.
    pub fn tick(
        &mut self,
        kind: EnemyKind,
        visible: bool,
        dt: f32,
        cooldown: &mut f32,
        rng: &mut u32,
    ) -> bool {
        if !visible {
            self.cancel();
            return false;
        }
        let pattern = kind.attack_pattern();
        match self.stage {
            AttackStage::Ready => {
                if *cooldown <= 0.0 {
                    self.stage = AttackStage::Telegraph {
                        remaining: pattern.telegraph,
                    };
                }
                false
            }
            AttackStage::Telegraph { remaining } => {
                let remaining = remaining - dt;
                if remaining <= 0.0 {
                    // The first shot follows the completed tell on the next tick.
                    self.stage = AttackStage::Burst {
                        until_next: 0.0,
                        shots_left: pattern.shots,
                    };
                } else {
                    self.stage = AttackStage::Telegraph { remaining };
                }
                false
            }
            AttackStage::Burst {
                until_next,
                shots_left,
            } => {
                let remaining = until_next - dt;
                if remaining > 0.0 {
                    self.stage = AttackStage::Burst {
                        until_next: remaining,
                        shots_left,
                    };
                    return false;
                }
                if shots_left == 1 {
                    self.stage = AttackStage::Ready;
                    *cooldown = pattern.cooldown_min
                        + random_fraction(rng) * (pattern.cooldown_max - pattern.cooldown_min);
                } else {
                    self.stage = AttackStage::Burst {
                        until_next: pattern.shot_gap,
                        shots_left: shots_left - 1,
                    };
                }
                true
            }
        }
    }
}

/// Xorshift32 shared by attack scheduling and shot variance.
pub(crate) fn random_fraction(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    *rng as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_patterns_produce_correct_burst_counts_and_gaps() {
        for (kind, expected) in [
            (EnemyKind::Gull, (0.55, 3, 0.12, 1.9, 3.3)),
            (EnemyKind::Hound, (0.5, 4, 0.11, 1.8, 3.0)),
        ] {
            let pattern = kind.attack_pattern();
            assert_eq!(
                (
                    pattern.telegraph,
                    pattern.shots,
                    pattern.shot_gap,
                    pattern.cooldown_min,
                    pattern.cooldown_max
                ),
                expected
            );
            let mut cycle = AttackCycle::default();
            let mut cooldown = 0.0;
            let mut rng = 9001;
            let mut shots = Vec::new();
            for frame in 0..160 {
                cooldown -= 1.0 / 60.0;
                if cycle.tick(kind, true, 1.0 / 60.0, &mut cooldown, &mut rng) {
                    shots.push(frame);
                }
                if shots.len() == pattern.shots as usize {
                    break;
                }
            }
            assert_eq!(shots.len(), pattern.shots as usize);
            assert!(shots[0] as f32 / 60.0 >= pattern.telegraph);
            for pair in shots.windows(2) {
                let seconds = (pair[1] - pair[0]) as f32 / 60.0;
                assert!((seconds - pattern.shot_gap).abs() <= 1.0 / 60.0 + 0.0001);
            }
            assert_eq!(cycle.stage, AttackStage::Ready);
            assert!((pattern.cooldown_min..=pattern.cooldown_max).contains(&cooldown));
        }
    }
    #[test]
    fn sight_loss_aborts_both_telegraph_and_burst() {
        let mut cycle = AttackCycle::default();
        let mut rng = 12345;
        let mut cooldown = -1.0;
        cycle.tick(EnemyKind::Gull, true, 1.0 / 60.0, &mut cooldown, &mut rng);
        assert!(cycle.is_telegraphing());
        cycle.tick(EnemyKind::Gull, false, 1.0 / 60.0, &mut cooldown, &mut rng);
        assert_eq!(cycle.stage, AttackStage::Ready);
        for _ in 0..35 {
            if matches!(cycle.stage, AttackStage::Burst { .. }) {
                break;
            }
            assert!(!cycle.tick(EnemyKind::Gull, true, 1.0 / 60.0, &mut cooldown, &mut rng));
        }
        assert!(matches!(cycle.stage, AttackStage::Burst { .. }));
        assert!(cycle.tick(EnemyKind::Gull, true, 1.0 / 60.0, &mut cooldown, &mut rng));
        cycle.tick(EnemyKind::Gull, false, 1.0 / 60.0, &mut cooldown, &mut rng);
        assert_eq!(cycle.stage, AttackStage::Ready);
    }
    #[test]
    fn seeded_schedule_reproduces_exact_frame_sequence() {
        let run = || {
            let mut rng = 9001;
            let mut cooldown = 0.7;
            let mut cycle = AttackCycle::default();
            let mut times = Vec::new();
            for frame in 0..900 {
                cooldown -= 1.0 / 60.0;
                if cycle.tick(EnemyKind::Hound, true, 1.0 / 60.0, &mut cooldown, &mut rng) {
                    times.push(frame);
                }
            }
            times
        };
        assert_eq!(run(), run());
        assert!(run().len() >= 8);
    }
}
