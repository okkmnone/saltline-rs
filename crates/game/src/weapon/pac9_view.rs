//! Browser PAC-9 first-person rest/ADS/sprint anchors, separate from movement springs.
use engine::math::Vector3;

use super::pac9_motion::ReloadPose;

const HIP_POSITION: Vector3 = Vector3::new(0.118, -0.122, -0.275);
const HIP_ROTATION: Vector3 = Vector3::new(0.034, 0.085, -0.030);
const ADS_POSITION: Vector3 = Vector3::new(0.0, -0.069, -0.135);
const SPRINT_POSITION: Vector3 = Vector3::new(-0.035, 0.004, 0.030);
const SPRINT_ROTATION: Vector3 = Vector3::new(-0.040, 0.620, 0.260);

/// Model-local camera pose matching the source's eu/qv/tu viewmodel anchors.
pub(super) fn pose(ads: f32, sprint: f32) -> ReloadPose {
    let ads = ads.clamp(0.0, 1.0);
    let sprint = sprint.clamp(0.0, 1.0);
    ReloadPose {
        translation: HIP_POSITION.lerp(ADS_POSITION, ads) + SPRINT_POSITION * sprint,
        rotation: HIP_ROTATION * (1.0 - ads) + SPRINT_ROTATION * sprint,
    }
}

/// Continuous source breathing motion in camera-local metres and radians.
pub(super) fn breathing(seconds: f32, ads: f32) -> ReloadPose {
    if seconds == 0.0 {
        return ReloadPose::default();
    }
    let amplitude = 1.0 - 0.7 * ads.clamp(0.0, 1.0);
    ReloadPose {
        translation: Vector3::new(
            (seconds * 0.85 + 1.0).sin() * 0.0012,
            (seconds * 1.7).sin() * 0.0016,
            0.0,
        ) * amplitude,
        rotation: Vector3::new(
            (seconds * 1.7 + 0.8).sin() * 0.0035,
            (seconds * 0.6).sin() * 0.002,
            (seconds * 0.5).sin() * 0.004,
        ) * amplitude,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_hip_ads_and_sprint_anchors_are_preserved() {
        let hip = pose(0.0, 0.0);
        assert_eq!(hip.translation, Vector3::new(0.118, -0.122, -0.275));
        assert_eq!(hip.rotation, Vector3::new(0.034, 0.085, -0.030));
        let ads = pose(1.0, 0.0);
        assert_eq!(ads.translation, Vector3::new(0.0, -0.069, -0.135));
        assert_eq!(ads.rotation, Vector3::ZERO);
        let sprint = pose(0.0, 1.0);
        assert!((sprint.translation - Vector3::new(0.083, -0.118, -0.245)).length() < 1e-6);
        assert!((sprint.rotation - Vector3::new(-0.006, 0.705, 0.230)).length() < 1e-6);
        let mid = pose(0.5, 0.0);
        assert!((mid.translation - hip.translation.lerp(ads.translation, 0.5)).length() < 1e-6);
    }
}
