//! Optional player-triggered inspection; never participates in combat state.
use engine::math::{Matrix4x4, Quaternion, Vector3};

use super::{
    WeaponKind,
    pac9_hands::{HandPose, source_poses},
    pac9_motion::ReloadPose,
};

/// Camera-local one-handed inspection, with a separately articulated support hand.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ManualInspect {
    elapsed: Option<f32>,
    initial: ReloadPose,
}

impl ManualInspect {
    pub(super) const DURATION: f32 = 3.9;

    pub(super) fn active(&self) -> bool {
        self.elapsed.is_some()
    }

    pub(super) fn start(&mut self, initial: ReloadPose) {
        if !self.active() {
            self.elapsed = Some(0.0);
            self.initial = initial;
        }
    }

    pub(super) fn cancel(&mut self) {
        *self = Self::default();
    }

    pub(super) fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if let Some(t) = &mut self.elapsed {
            *t += dt;
            if *t >= Self::DURATION {
                self.cancel();
            }
        }
    }

    /// The support hand leaves before the main weapon sweep starts.
    /// During the one-handed phase this weight also anchors the right grip.
    pub(super) fn release_weight(&self) -> f32 {
        let Some(t) = self.elapsed else {
            return 0.0;
        };
        smoother((t - 0.10) / 0.32) * (1.0 - smoother((t - 3.24) / 0.38))
    }

    fn finger_open(&self) -> f32 {
        let Some(t) = self.elapsed else {
            return 0.0;
        };
        smoother(t / 0.21) * (1.0 - smoother((t - 3.50) / 0.38))
    }

    /// Park the left hand relative to the ordinary (uninspected) viewmodel,
    /// not relative to the rolling gun. Blend back onto its exact grip datum.
    pub(super) fn support_hand(
        &self,
        weapon: Matrix4x4,
        ordinary: Matrix4x4,
    ) -> Option<(HandPose, f32)> {
        let weight = self.release_weight();
        let open = self.finger_open();
        if weight == 0.0 && open == 0.0 {
            return None;
        }
        let rest = source_poses().0;
        if weight == 0.0 {
            return Some((rest, open));
        }
        let relative = weapon.inverse() * ordinary;
        let (_, relative_rotation, _) = relative.to_scale_rotation_translation();
        let parked = HandPose {
            position: relative
                .transform_point3(rest.position + Vector3::new(-0.175, -0.085, 0.038)),
            rotation: relative_rotation
                * Quaternion::from_rotation_z(-0.58)
                * rest.rotation
                * Quaternion::from_rotation_x(-0.20),
        };
        Some((
            HandPose {
                position: rest.position.lerp(parked.position, weight),
                rotation: rest.rotation.slerp(parked.rotation, weight),
            },
            open,
        ))
    }

    pub(super) fn pose(&self, kind: WeaponKind) -> ReloadPose {
        let Some(t) = self.elapsed else {
            return ReloadPose::default();
        };
        let (roll, yaw, pitch, lift, retreat) = match kind {
            WeaponKind::Smg => (1.08, 0.38, 0.32, 0.057, 0.052),
            WeaponKind::Rifle => (0.91, 0.29, 0.26, 0.050, 0.065),
            WeaponKind::Shotgun => (0.81, 0.23, 0.23, 0.045, 0.078),
            WeaponKind::Dmr => (0.82, 0.24, 0.24, 0.046, 0.075),
            WeaponKind::Sniper => (0.70, 0.20, 0.20, 0.039, 0.085),
        };
        let first = ReloadPose {
            translation: Vector3::new(-0.043, lift, -retreat),
            rotation: Vector3::new(pitch, yaw, -roll),
        };
        let reverse = ReloadPose {
            translation: Vector3::new(-0.024, lift * 0.78, -retreat),
            rotation: Vector3::new(pitch * 0.65, -yaw * 0.95, roll * 0.85),
        };
        let rest = ReloadPose::default();
        let (a, b, u) = match t {
            t if t < 0.42 => (self.initial, rest, t / 0.42),
            t if t < 1.08 => (rest, first, (t - 0.42) / 0.66),
            t if t < 1.35 => (first, first, 0.0),
            t if t < 2.18 => (first, reverse, (t - 1.35) / 0.83),
            t if t < 2.52 => (reverse, reverse, 0.0),
            t if t < 3.24 => (reverse, rest, (t - 2.52) / 0.72),
            _ => (rest, rest, 0.0),
        };
        let ease = smoother(u);
        ReloadPose {
            translation: a.translation.lerp(b.translation, ease),
            rotation: a.rotation.lerp(b.rotation, ease),
        }
    }
}
fn smoother(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}
