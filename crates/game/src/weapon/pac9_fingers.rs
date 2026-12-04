//! Source `Vv()` glove phalange proportions from the read-only browser model.

use engine::math::{Quaternion, Vector3};

#[derive(Clone, Copy)]
pub(super) struct FingerProfile {
    pub source_base: Vector3,
    pub lengths: [f32; 3],
    pub radii: [f32; 4],
}

impl FingerProfile {
    #[cfg(test)]
    pub fn fractions(self) -> (f32, f32) {
        let total: f32 = self.lengths.iter().sum();
        (
            self.lengths[0] / total,
            (self.lengths[0] + self.lengths[1]) / total,
        )
    }

    #[cfg(test)]
    pub fn segment_diameter(self, index: usize) -> f32 {
        (self.radii[index] + self.radii[index + 1]) * 0.90
    }
}

/// Original source `om` data, in order index, middle, ring, little finger.
/// The fitted native pose bends these dimensions around the existing grip.
pub(super) const FINGERS: [FingerProfile; 4] = [
    FingerProfile {
        source_base: Vector3::new(-0.031, 0.0, -0.094),
        lengths: [0.044, 0.026, 0.022],
        radii: [0.0096, 0.0090, 0.0083, 0.0076],
    },
    FingerProfile {
        source_base: Vector3::new(-0.0105, 0.001, -0.099),
        lengths: [0.049, 0.030, 0.023],
        radii: [0.0097, 0.0091, 0.0084, 0.0077],
    },
    FingerProfile {
        source_base: Vector3::new(0.0105, 0.0, -0.095),
        lengths: [0.045, 0.028, 0.022],
        radii: [0.0094, 0.0088, 0.0081, 0.0074],
    },
    FingerProfile {
        source_base: Vector3::new(0.030, -0.002, -0.086),
        lengths: [0.035, 0.021, 0.020],
        radii: [0.0084, 0.0078, 0.0072, 0.0066],
    },
];

/// Browser C_() pose arrays: three X-axis phalanx bends and a Y-axis splay.
pub(super) const INDEX_REST_POSE: [f32; 4] = [0.10, 0.16, 0.10, 0.05];
pub(super) const INDEX_FIRE_POSE: [f32; 4] = [0.46, 1.15, 0.50, 0.0];

pub(super) const RIGHT_FINGER_POSES: [[f32; 4]; 4] = [
    INDEX_REST_POSE,
    [0.62, 1.72, 0.80, 0.0],
    [0.68, 1.70, 0.80, -0.03],
    [0.74, 1.66, 0.80, -0.09],
];

pub(super) const LEFT_FINGER_POSES: [[f32; 4]; 4] = [
    [1.27, 1.42, 0.75, 0.02],
    [1.30, 1.45, 0.75, 0.0],
    [1.30, 1.45, 0.75, -0.02],
    [1.33, 1.45, 0.75, -0.05],
];

/// Source z_() joint chain. The browser's local finger axis is -Z and each
/// phalanx inherits the preceding joint's rotation.
pub(super) fn source_joints(profile: FingerProfile, pose: [f32; 4]) -> [Vector3; 4] {
    let root = Quaternion::from_rotation_y(pose[3]);
    let first = root * Quaternion::from_rotation_x(-pose[0]);
    let second = first * Quaternion::from_rotation_x(-pose[1]);
    let third = second * Quaternion::from_rotation_x(-pose[2]);
    let directions = [
        first * Vector3::NEG_Z,
        second * Vector3::NEG_Z,
        third * Vector3::NEG_Z,
    ];
    let base = profile.source_base;
    let joint1 = base + directions[0] * profile.lengths[0];
    let joint2 = joint1 + directions[1] * profile.lengths[1];
    let tip = joint2 + directions[2] * profile.lengths[2];
    [base, joint1, joint2, tip]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_glove_has_four_three_bone_fingers_with_tapered_radii() {
        assert_eq!(FINGERS.len(), 4);
        assert_eq!(FINGERS[0].source_base, Vector3::new(-0.031, 0.0, -0.094));
        assert_eq!(FINGERS[3].lengths, [0.035, 0.021, 0.020]);
        assert_eq!(INDEX_REST_POSE, [0.10, 0.16, 0.10, 0.05]);
        assert_eq!(INDEX_FIRE_POSE, [0.46, 1.15, 0.50, 0.0]);
        for profile in FINGERS {
            let (first, second) = profile.fractions();
            assert!(first > 0.4 && first < 0.55);
            assert!(second > first && second < 0.8);
            for index in 0..3 {
                assert!(profile.radii[index] > profile.radii[index + 1]);
                assert!(profile.segment_diameter(index) > 0.011);
            }
        }
    }

    #[test]
    fn source_joint_chain_preserves_three_phalanx_lengths_and_trigger_pose() {
        for (profile, pose) in FINGERS.into_iter().zip(RIGHT_FINGER_POSES) {
            let joints = source_joints(profile, pose);
            for segment in 0..3 {
                assert!(
                    (joints[segment].distance(joints[segment + 1]) - profile.lengths[segment])
                        .abs()
                        < 1e-5
                );
            }
        }
        let rest = source_joints(FINGERS[0], INDEX_REST_POSE);
        let fire = source_joints(FINGERS[0], INDEX_FIRE_POSE);
        assert!((rest[3] - fire[3]).length() > 0.01);
    }
}
