//! Source-guided Gull leading and exposure-based bolt spread.
//! Aim state is stored on the owning Enemy; movement observation is a typed scene resource.
use engine::math::Vector3;

use super::{attack_cycle::random_fraction, projectile::BOLT_SPEED};

/// Source spread: 0.065 before long exposure, narrowing to 0.018 afterward.
pub const SPREAD_FAR: f32 = 0.065;
pub const SPREAD_NEAR: f32 = 0.018;
pub const EXPOSURE_GAIN: f32 = 0.10;
pub const EXPOSURE_LOSS: f32 = 0.45;
pub const LEAD_MIN: f32 = 0.20;
pub const LEAD_MAX: f32 = 0.85;

/// Observed, bounded human movement; impossible teleports must not produce aim leads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerMotion {
    pub velocity: Vector3,
    pub smoothed_speed: f32,
}
impl PlayerMotion {
    /// Refresh once per live player movement phase; no wall-clock dependence.
    pub fn observe(&mut self, from: Vector3, to: Vector3, dt: f32) {
        if !from.is_finite() || !to.is_finite() || !dt.is_finite() || dt <= 0.0 || dt > 0.1 {
            self.velocity = Vector3::ZERO;
            self.smoothed_speed = 0.0;
            return;
        }
        let flat = Vector3::new(to.x - from.x, 0.0, to.z - from.z);
        let velocity = flat / dt;
        // Scripted test teleports and missed inputs are not physical locomotion.
        self.velocity = if velocity.length_squared() <= 14.0 * 14.0 {
            velocity
        } else {
            Vector3::ZERO
        };
        let alpha = 1.0 - (-6.0 * dt).exp();
        self.smoothed_speed += (self.velocity.length() - self.smoothed_speed) * alpha;
    }
}

/// Each Gull owns its own current exposure and per-burst leading fraction.
#[derive(Clone, Debug)]
pub struct GullAim {
    pub exposure: f32,
    pub lead: f32,
}
impl Default for GullAim {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            lead: 0.5,
        }
    }
}
impl GullAim {
    pub fn observe(&mut self, visible: bool, dt: f32) {
        self.exposure = (self.exposure
            + if visible {
                EXPOSURE_GAIN * dt
            } else {
                -EXPOSURE_LOSS * dt
            })
        .clamp(0.0, 1.0);
    }

    pub fn begin_burst(&mut self, rng: &mut u32) {
        self.lead = LEAD_MIN + (LEAD_MAX - LEAD_MIN) * random_fraction(rng);
    }

    /// Return a finite normalized direction; use a fixed lead fraction for all
    /// shots in one volley and new RNG samples for each projectile spread.
    pub fn shot_direction(
        &self,
        muzzle: Vector3,
        player: Vector3,
        motion: PlayerMotion,
        rng: &mut u32,
    ) -> Vector3 {
        let distance = muzzle.distance(player);
        let flight_time = (distance / BOLT_SPEED).min(1.3);
        let predicted = player + Vector3::Y * 1.05 + motion.velocity * flight_time * self.lead;
        let mut direction = (predicted - muzzle).normalize_or_zero();
        let spread = (SPREAD_FAR + (SPREAD_NEAR - SPREAD_FAR) * self.exposure)
            * (1.0 + motion.smoothed_speed * 0.45);
        direction.x += (random_fraction(rng) - 0.5) * 2.0 * spread;
        direction.y += (random_fraction(rng) - 0.5) * 2.0 * spread;
        direction.z += (random_fraction(rng) - 0.5) * 2.0 * spread;
        direction.normalize_or_zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn velocity_tracks_physical_motion_and_discards_instant_teleport() {
        let mut motion = PlayerMotion::default();
        for i in 0..120 {
            let at = i as f32 * 2.0 / 60.0;
            motion.observe(
                Vector3::new(at, 0.0, 0.0),
                Vector3::new(at + 2.0 / 60.0, 0.0, 0.0),
                1.0 / 60.0,
            );
        }
        assert!((motion.velocity.x - 2.0).abs() < 0.0002);
        assert!((motion.smoothed_speed - 2.0).abs() < 0.01);
        motion.observe(Vector3::ZERO, Vector3::new(40.0, 0.0, 0.0), 1.0 / 60.0);
        assert_eq!(motion.velocity, Vector3::ZERO);
        motion.observe(Vector3::ZERO, Vector3::ZERO, 0.0);
        assert_eq!(motion, PlayerMotion::default());
    }
    #[test]
    fn exposure_improves_spread_and_cover_makes_it_decay() {
        let mut aim = GullAim::default();
        for _ in 0..600 {
            aim.observe(true, 1.0 / 60.0);
        }
        assert!((aim.exposure - 1.0).abs() < 0.001);
        for _ in 0..160 {
            aim.observe(false, 1.0 / 60.0);
        }
        assert_eq!(aim.exposure, 0.0);
        assert_eq!(
            (SPREAD_FAR, SPREAD_NEAR, EXPOSURE_GAIN, EXPOSURE_LOSS),
            (0.065, 0.018, 0.1, 0.45)
        );
    }
    #[test]
    fn bounded_lead_and_spread_reproduce_with_same_seed() {
        let run = || {
            let mut rng = 9001;
            let mut aim = GullAim::default();
            aim.begin_burst(&mut rng);
            assert!((LEAD_MIN..=LEAD_MAX).contains(&aim.lead));
            let motion = PlayerMotion {
                velocity: Vector3::X * 4.0,
                smoothed_speed: 4.0,
            };
            let dir = aim.shot_direction(
                Vector3::new(0.0, 5.0, -18.0),
                Vector3::ZERO,
                motion,
                &mut rng,
            );
            assert!(dir.is_finite());
            assert!((dir.length() - 1.0).abs() < 0.0001);
            (aim.lead, dir, rng)
        };
        assert_eq!(run(), run());
    }
    #[test]
    fn predicted_direction_leads_player_movement_not_omniscient_future() {
        let source = Vector3::new(0.0, 5.0, -20.0);
        let stationary = PlayerMotion::default();
        let moving = PlayerMotion {
            velocity: Vector3::X * 5.0,
            smoothed_speed: 0.0,
        };
        let aim = GullAim {
            exposure: 0.0,
            lead: 0.85,
        };
        let mut a = 1234;
        let mut b = 1234;
        let straight = aim.shot_direction(source, Vector3::ZERO, stationary, &mut a);
        let ahead = aim.shot_direction(source, Vector3::ZERO, moving, &mut b);
        assert!(
            ahead.x > straight.x + 0.03,
            "moving target must shift bolt direction toward observed travel"
        );
        assert_eq!(a, b, "same spread draws must be consumed per bolt");
    }
}
