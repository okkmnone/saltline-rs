//! Fixed-step PAC-9 reciprocating bolt and empty-magazine hold-open.

use engine::math::Vector3;

const BOLT_CYCLE_SECONDS: f32 = 0.072;
const BOLT_TRAVEL_METERS: f32 = 0.062;
pub(super) const EMPTY_BOLT_RELEASE_SECONDS: f32 = 2.19;

#[derive(Debug, Clone, Copy)]
pub(super) struct BoltMotion {
    elapsed: f32,
    locked: bool,
}

impl BoltMotion {
    pub(super) const fn new() -> Self {
        Self {
            elapsed: 9.0,
            locked: false,
        }
    }

    pub(super) fn on_shot(&mut self, magazine_empty: bool) {
        self.elapsed = 0.0;
        self.locked = magazine_empty;
    }

    pub(super) fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.elapsed = (self.elapsed + dt).min(9.0);
        }
    }

    pub(super) fn release(&mut self) {
        self.locked = false;
    }

    pub(super) fn travel(&self) -> f32 {
        let cycle = if self.elapsed < BOLT_CYCLE_SECONDS {
            (std::f32::consts::PI * self.elapsed / BOLT_CYCLE_SECONDS)
                .sin()
                .max(0.0)
        } else {
            0.0
        };
        let hold = if self.locked && self.elapsed > BOLT_CYCLE_SECONDS * 0.5 {
            0.86
        } else {
            0.0
        };
        BOLT_TRAVEL_METERS * cycle.max(hold) * 0.95
    }

    #[cfg(test)]
    pub(super) fn is_locked(&self) -> bool {
        self.locked
    }
}

/// Source empty-reload manual bolt travel takes precedence over the shot spring.
pub(super) fn reload_bolt_travel(elapsed: f32) -> f32 {
    if !(2.02..2.225).contains(&elapsed) {
        return 0.0;
    }
    let amount = if elapsed < 2.14 {
        smootherstep((elapsed - 2.02) / 0.12)
    } else if elapsed < 2.19 {
        1.0
    } else {
        (1.0 - (elapsed - 2.19) / 0.035).max(0.0)
    };
    BOLT_TRAVEL_METERS * amount
}

/// Relative PAC-9 viewmodel transform while a magazine is manipulated.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ReloadPose {
    pub(super) translation: Vector3,
    pub(super) rotation: Vector3,
}

fn smootherstep(value: f32) -> f32 {
    let x = value.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

pub(super) fn reload_pose(elapsed: f32, total: f32, empty: bool) -> ReloadPose {
    if !elapsed.is_finite() || !total.is_finite() || elapsed <= 0.0 || total <= 0.0 {
        return ReloadPose::default();
    }
    let fade_in = smootherstep(elapsed / 0.3);
    let fade_out = 1.0 - smootherstep((elapsed - (total - 0.46)) / 0.4);
    let reload_weight = fade_in.min(fade_out);
    let rack_weight = if empty {
        smootherstep((elapsed - 1.62) / 0.3) * reload_weight
    } else {
        0.0
    };
    ReloadPose {
        translation: Vector3::new(-0.03, 0.10, -0.02) * reload_weight,
        rotation: Vector3::new(0.46, 0.22, -0.8) * reload_weight
            + Vector3::new(-0.16, 0.0, 0.62) * rack_weight,
    }
}

/// Bounded spring used for first-person visual offsets only.
#[derive(Debug, Clone, Copy, Default)]
struct MotionSpring {
    value: f32,
    velocity: f32,
}

impl MotionSpring {
    fn advance(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let duration = dt.min(0.1);
        let count = (duration / 0.008).ceil() as usize;
        let step = duration / count as f32;
        for _ in 0..count {
            self.velocity += ((target - self.value) * stiffness - self.velocity * damping) * step;
            self.value += self.velocity * step;
        }
    }
}

/// PAC-9 source look inertia uses a light spring separate from gameplay yaw.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LookSway {
    yaw: MotionSpring,
    pitch: MotionSpring,
}

impl LookSway {
    pub(super) fn update(&mut self, look_pixels: (f32, f32), ads: f32, dt: f32) {
        if !dt.is_finite()
            || dt <= 0.0
            || !look_pixels.0.is_finite()
            || !look_pixels.1.is_finite()
            || !ads.is_finite()
        {
            return;
        }
        let attenuation = 1.0 - ads.clamp(0.0, 1.0) * 0.6;
        let dx = (look_pixels.0 * 0.0022).clamp(-0.2, 0.2);
        let dy = (look_pixels.1 * 0.0022).clamp(-0.2, 0.2);
        self.yaw.velocity += dx * 3.2 * attenuation;
        self.pitch.velocity += dy * 2.6 * attenuation;
        self.yaw.advance(0.0, 110.0, 15.0, dt);
        self.pitch.advance(0.0, 110.0, 15.0, dt);
        self.yaw.value = self.yaw.value.clamp(-0.09, 0.09);
        self.pitch.value = self.pitch.value.clamp(-0.07, 0.07);
    }

    pub(super) fn pose(&self) -> ReloadPose {
        ReloadPose {
            translation: Vector3::new(-self.yaw.value * 0.06, self.pitch.value * 0.05, 0.0),
            rotation: Vector3::new(self.pitch.value, self.yaw.value, self.yaw.value * 0.7),
        }
    }
}

/// Source-strength first-person firing springs; never modify recoil/shot aim.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ShotKick {
    depth: MotionSpring,
    pitch: MotionSpring,
    yaw: MotionSpring,
    roll: MotionSpring,
}

impl ShotKick {
    pub(super) fn on_shot(&mut self, ads: f32, crouching: bool, shot_index: u32) {
        if !ads.is_finite() {
            return;
        }
        let aim = ads.clamp(0.0, 1.0);
        let stance = (1.0 - aim * 0.45) * if crouching { 0.85 } else { 1.0 };
        self.depth.velocity += 1.5 * (1.0 - aim * 0.4);
        self.pitch.velocity += 1.5 * stance;
        let phase = shot_index as f32;
        self.yaw.velocity += (phase * 2.399_963_1).sin() * 0.5 * stance;
        self.roll.velocity += (phase * 1.73).cos() * 0.9 * stance;
    }

    pub(super) fn advance(&mut self, dt: f32) {
        self.depth.advance(0.0, 520.0, 30.0, dt);
        self.pitch.advance(0.0, 380.0, 26.0, dt);
        self.yaw.advance(0.0, 300.0, 22.0, dt);
        self.roll.advance(0.0, 300.0, 20.0, dt);
    }

    pub(super) fn pose(&self) -> ReloadPose {
        ReloadPose {
            translation: Vector3::new(0.0, 0.0, self.depth.value * 0.55),
            rotation: Vector3::new(self.pitch.value, self.yaw.value, self.roll.value),
        }
    }
}

/// Reference 24-second PAC-9 idle inspection, interrupted by live controls.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct InspectMotion {
    idle_seconds: f32,
    inspect_seconds: Option<f32>,
}

impl InspectMotion {
    pub(super) fn advance(&mut self, dt: f32, busy: bool) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if busy {
            self.idle_seconds = 0.0;
            if let Some(elapsed) = &mut self.inspect_seconds {
                *elapsed = elapsed.max(2.9);
            }
        } else if self.inspect_seconds.is_none() {
            self.idle_seconds += dt;
            if self.idle_seconds > 24.0 {
                self.inspect_seconds = Some(0.0);
            }
        }
        if let Some(elapsed) = &mut self.inspect_seconds {
            *elapsed += dt;
            if *elapsed > 3.5 {
                self.inspect_seconds = None;
                self.idle_seconds = 0.0;
            }
        }
    }

    pub(super) fn pose(&self) -> ReloadPose {
        let Some(elapsed) = self.inspect_seconds else {
            return ReloadPose::default();
        };
        let sweep = smootherstep(elapsed / 0.5) * (1.0 - smootherstep((elapsed - 1.4) / 0.5));
        let return_sweep =
            smootherstep((elapsed - 1.5) / 0.5) * (1.0 - smootherstep((elapsed - 2.8) / 0.5));
        let lift = smootherstep(elapsed / 0.5) * (1.0 - smootherstep((elapsed - 2.9) / 0.5));
        ReloadPose {
            translation: Vector3::new(-0.035 * lift, 0.045 * lift, 0.0),
            rotation: Vector3::new(
                0.3 * lift,
                0.18 * lift + 0.25 * return_sweep,
                -0.75 * sweep + 0.55 * return_sweep,
            ),
        }
    }

    #[cfg(test)]
    pub(super) fn is_active(&self) -> bool {
        self.inspect_seconds.is_some()
    }
}

/// Source 36–56ms PAC-9 muzzle flash, with deterministic visual-only jitter.
pub(super) fn muzzle_flash_duration(shot_index: u32) -> f32 {
    let hash = shot_index
        .wrapping_mul(747_796_405)
        .wrapping_add(2_891_336_453);
    0.036 + (hash % 1000) as f32 * 0.000_02
}

/// Cheap renderer-independent flash intensity envelope.
#[cfg(test)]
pub(super) fn muzzle_flash_intensity(remaining: f32, duration: f32) -> f32 {
    if !remaining.is_finite() || !duration.is_finite() || remaining <= 0.0 || duration <= 0.0 {
        return 0.0;
    }
    9.5 * (remaining / duration).clamp(0.0, 1.0).sqrt()
}

/// PAC-9 view-only jump launch and landing spring response.
#[derive(Debug, Clone, Copy)]
pub(super) struct JumpMotion {
    height: MotionSpring,
    pitch: MotionSpring,
    was_grounded: bool,
    last_air_velocity: f32,
}

impl JumpMotion {
    pub(super) const fn new() -> Self {
        Self {
            height: MotionSpring {
                value: 0.0,
                velocity: 0.0,
            },
            pitch: MotionSpring {
                value: 0.0,
                velocity: 0.0,
            },
            was_grounded: true,
            last_air_velocity: 0.0,
        }
    }

    pub(super) fn update(&mut self, vertical_velocity: f32, grounded: bool, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || !vertical_velocity.is_finite() {
            return;
        }
        if self.was_grounded && !grounded && vertical_velocity > 1.0 {
            self.height.velocity -= 0.22;
            self.pitch.velocity += 0.7;
        }
        if !self.was_grounded && grounded {
            let impact = (-self.last_air_velocity * 0.06).clamp(0.0, 0.6);
            self.height.velocity -= impact;
            self.pitch.velocity -= impact * 3.2;
        }
        self.was_grounded = grounded;
        if !grounded {
            self.last_air_velocity = vertical_velocity;
        }
        let height_target = if grounded {
            0.0
        } else {
            (-vertical_velocity * 0.0045).clamp(-0.02, 0.024)
        };
        let pitch_target = if grounded {
            0.0
        } else {
            (vertical_velocity * 0.012).clamp(-0.06, 0.06)
        };
        self.height.advance(height_target, 140.0, 13.0, dt);
        self.pitch.advance(pitch_target, 140.0, 13.0, dt);
    }

    pub(super) fn pose(&self) -> ReloadPose {
        ReloadPose {
            translation: Vector3::new(0.0, self.height.value, 0.0),
            rotation: Vector3::new(self.pitch.value, 0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_muzzle_flash_pulse_is_bounded_and_fades_without_random_draws() {
        let first = muzzle_flash_duration(12);
        assert_eq!(first, muzzle_flash_duration(12));
        assert!((0.036..0.056).contains(&first));
        for shot in 0..300 {
            assert!((0.036..0.056).contains(&muzzle_flash_duration(shot)));
        }
        assert_eq!(muzzle_flash_intensity(first, first), 9.5);
        assert!((muzzle_flash_intensity(first * 0.25, first) - 4.75).abs() < 1e-5);
        assert_eq!(muzzle_flash_intensity(0.0, first), 0.0);
        assert_eq!(muzzle_flash_intensity(f32::NAN, first), 0.0);
        assert_eq!(muzzle_flash_intensity(first, f32::INFINITY), 0.0);
    }

    #[test]
    fn idle_pac9_inspection_triggers_after_24_seconds_then_quits_on_input() {
        let mut inspect = InspectMotion::default();
        for _ in 0..(24 * 60) {
            inspect.advance(1.0 / 60.0, false);
        }
        assert!(!inspect.is_active());
        for _ in 0..60 {
            inspect.advance(1.0 / 60.0, false);
        }
        assert!(inspect.is_active());
        let pose = inspect.pose();
        assert!(pose.translation.x < 0.0 && pose.translation.y > 0.0);
        assert!(pose.rotation.z < 0.0);
        inspect.advance(1.0 / 60.0, true);
        for _ in 0..60 {
            inspect.advance(1.0 / 60.0, true);
        }
        assert!(!inspect.is_active());
        assert_eq!(inspect.pose().rotation, Vector3::ZERO);
        for _ in 0..60 {
            inspect.advance(1.0 / 60.0, true);
        }
        assert!(!inspect.is_active());
        let before = inspect.idle_seconds;
        inspect.advance(f32::NAN, false);
        assert_eq!(inspect.idle_seconds, before);
    }

    #[test]
    fn firing_springs_use_source_strength_ads_and_damping_without_rng() {
        let mut hip = ShotKick::default();
        let mut replay = ShotKick::default();
        let mut aimed = ShotKick::default();
        let mut crouched = ShotKick::default();
        for spring in [&mut hip, &mut replay] {
            spring.on_shot(0.0, false, 4);
            spring.advance(1.0 / 60.0);
        }
        aimed.on_shot(1.0, false, 4);
        aimed.advance(1.0 / 60.0);
        crouched.on_shot(0.0, true, 4);
        crouched.advance(1.0 / 60.0);
        assert_eq!(hip.pose().rotation, replay.pose().rotation);
        assert!(hip.pose().rotation.x > 0.0);
        assert!(hip.pose().translation.z > 0.0);
        assert!((aimed.pose().rotation.x / hip.pose().rotation.x - 0.55).abs() < 1e-5);
        assert!((crouched.pose().rotation.x / hip.pose().rotation.x - 0.85).abs() < 1e-5);
        let preserved = hip.pose().rotation;
        hip.on_shot(f32::NAN, false, 9);
        assert_eq!(hip.pose().rotation, preserved);
        for _ in 0..180 {
            hip.advance(1.0 / 60.0);
        }
        assert!(hip.pose().rotation.length() < 0.0001);
        assert!(hip.pose().translation.length() < 0.0001);
    }

    #[test]
    fn source_jump_and_landing_springs_are_view_only_deterministic_and_settle() {
        let mut first = JumpMotion::new();
        let mut replay = JumpMotion::new();
        assert_eq!(first.pose().rotation, Vector3::ZERO);
        for spring in [&mut first, &mut replay] {
            spring.update(6.4, false, 1.0 / 60.0);
            assert!(spring.pose().translation.y < 0.0);
            assert!(spring.pose().rotation.x > 0.0);
            for _ in 0..15 {
                spring.update(-10.0, false, 1.0 / 60.0);
            }
        }
        assert_eq!(first.pose().translation, replay.pose().translation);
        let before_land = first.pose().translation.y;
        first.update(0.0, true, 1.0 / 60.0);
        replay.update(0.0, true, 1.0 / 60.0);
        assert!(first.pose().translation.y < before_land);
        assert_eq!(first.pose().rotation, replay.pose().rotation);
        let after_land = first.pose().rotation;
        first.update(f32::NAN, true, 1.0 / 60.0);
        assert_eq!(first.pose().rotation, after_land);
        for _ in 0..180 {
            first.update(0.0, true, 1.0 / 60.0);
        }
        assert!(first.pose().translation.length() < 1e-5);
        assert!(first.pose().rotation.length() < 1e-5);
        assert!(first.was_grounded);
    }

    #[test]
    fn source_look_sway_respects_direction_ads_and_spring_recovery() {
        let mut hip = LookSway::default();
        let mut ads = LookSway::default();
        hip.update((40.0, -20.0), 0.0, 1.0 / 60.0);
        ads.update((40.0, -20.0), 1.0, 1.0 / 60.0);
        let hip_pose = hip.pose();
        let ads_pose = ads.pose();
        assert!(hip_pose.translation.x < 0.0);
        assert!(hip_pose.rotation.x < 0.0);
        assert!((ads_pose.rotation.y / hip_pose.rotation.y - 0.4).abs() < 1e-5);
        let previous = hip.pose().rotation;
        hip.update((f32::NAN, 0.0), 0.0, 1.0 / 60.0);
        assert_eq!(hip.pose().rotation, previous);
        for _ in 0..120 {
            hip.update((0.0, 0.0), 0.0, 1.0 / 60.0);
        }
        assert!(hip.pose().rotation.length() < 0.001);
        for _ in 0..60 {
            hip.update((f32::MAX, -f32::MAX), 0.0, 1.0 / 60.0);
        }
        assert!(hip.yaw.value.abs() <= 0.09);
        assert!(hip.pitch.value.abs() <= 0.07);
    }

    #[test]
    fn source_reload_view_pose_fades_in_racks_on_empty_and_returns_to_zero() {
        let rest = reload_pose(0.0, 2.10, false);
        assert_eq!(rest.translation, Vector3::ZERO);
        assert_eq!(rest.rotation, Vector3::ZERO);
        let raised = reload_pose(0.30, 2.10, false);
        assert!((raised.translation.y - 0.10).abs() < 1e-6);
        assert!((raised.rotation.z + 0.8).abs() < 1e-6);
        let at_rack = reload_pose(1.92, 2.72, true);
        let without_rack = reload_pose(1.92, 2.72, false);
        assert!(at_rack.rotation.x < without_rack.rotation.x);
        assert!(at_rack.rotation.z > without_rack.rotation.z);
        assert_eq!(reload_pose(2.10, 2.10, false).translation, Vector3::ZERO);
        assert_eq!(reload_pose(2.72, 2.72, true).rotation, Vector3::ZERO);
        assert_eq!(reload_pose(f32::NAN, 2.72, true).translation, Vector3::ZERO);
    }

    #[test]
    fn manual_empty_reload_reaches_full_stroke_and_releases() {
        assert_eq!(reload_bolt_travel(1.96), 0.0);
        assert!((reload_bolt_travel(2.08) - BOLT_TRAVEL_METERS * 0.5).abs() < 1e-6);
        assert_eq!(reload_bolt_travel(2.14), BOLT_TRAVEL_METERS);
        assert_eq!(reload_bolt_travel(2.19), BOLT_TRAVEL_METERS);
        assert_eq!(reload_bolt_travel(2.23), 0.0);
    }

    #[test]
    fn bolt_cycles_and_last_round_holds_open_until_release() {
        let mut bolt = BoltMotion::new();
        assert_eq!(bolt.travel(), 0.0);
        bolt.on_shot(false);
        bolt.advance(BOLT_CYCLE_SECONDS * 0.5);
        assert!((bolt.travel() - BOLT_TRAVEL_METERS * 0.95).abs() < 1e-6);
        bolt.advance(BOLT_CYCLE_SECONDS);
        assert_eq!(bolt.travel(), 0.0);
        bolt.on_shot(true);
        bolt.advance(0.08);
        assert!(bolt.is_locked());
        assert!((bolt.travel() - BOLT_TRAVEL_METERS * 0.86 * 0.95).abs() < 1e-6);
        bolt.advance(f32::NAN);
        assert!((bolt.travel() - BOLT_TRAVEL_METERS * 0.86 * 0.95).abs() < 1e-6);
        bolt.release();
        assert!(!bolt.is_locked());
        assert_eq!(bolt.travel(), 0.0);
    }
}
