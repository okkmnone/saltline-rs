//! Browser Vv() 34cm first-person sleeve direction and grip anchoring.

use engine::math::{Quaternion, Vector3};

pub(crate) const SLEEVE_LENGTH: f32 = 0.34;
pub(super) const WRIST_PIVOT: f32 = 0.022;
pub(super) const RIGHT_SOURCE_DIRECTION: Vector3 = Vector3::new(0.27, -0.44, 0.86);
pub(super) const LEFT_SOURCE_DIRECTION: Vector3 = Vector3::new(-0.50, -0.35, 0.79);

pub(super) fn right_rotation() -> Quaternion {
    Quaternion::from_rotation_x(-0.24) * Quaternion::from_rotation_z(-std::f32::consts::FRAC_PI_2)
}

pub(super) fn left_rest_rotation() -> Quaternion {
    Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2) * Quaternion::from_rotation_x(0.06)
}

/// Unmirrored Vv forearm direction. The complete left mesh is mirrored by its instance.
pub(super) fn local_direction(left: bool) -> Vector3 {
    if left {
        Vector3::new(-1.0, 1.0, 1.0)
            * (left_rest_rotation().inverse() * LEFT_SOURCE_DIRECTION.normalize())
    } else {
        right_rotation().inverse() * RIGHT_SOURCE_DIRECTION.normalize()
    }
}

/// Browser Vv h(): blend the cuff and wrist tabs from the palm axis to the
/// forearm axis per vertex, around the same pivot as the rigid sleeve.
pub(crate) fn bend_wrist(point: Vector3, left: bool) -> Vector3 {
    let t = ((point.z - 0.002) / 0.040).clamp(0.0, 1.0);
    let blend = t * t * (3.0 - 2.0 * t);
    let rotation = Quaternion::IDENTITY.slerp(
        Quaternion::from_rotation_arc(Vector3::Z, local_direction(left)),
        blend,
    );
    let pivot = Vector3::Z * WRIST_PIVOT;
    pivot + rotation * (point - pivot)
}

/// Browser MC()/SC() thumb directions, in the unmirrored Vv hand frame.
pub(crate) fn thumb_directions(left: bool) -> [Vector3; 3] {
    if left {
        [
            Vector3::new(0.0, 0.25, -0.97),
            Vector3::new(0.05, 0.10, -0.99),
            Vector3::NEG_Z,
        ]
        .map(|d| Vector3::new(-1.0, 1.0, 1.0) * (left_rest_rotation().inverse() * d.normalize()))
    } else {
        [
            Vector3::new(-0.85, 0.05, -0.5),
            Vector3::new(-0.6, -0.05, -0.8),
            Vector3::new(-0.05, -0.2, -0.97),
        ]
        .map(|d| right_rotation().inverse() * d.normalize())
    }
}

/// Right-hand sleeve remains fixed in weapon space and follows the entire gun.
#[cfg(test)]
pub(super) fn grip_axis() -> Vector3 {
    RIGHT_SOURCE_DIRECTION.normalize()
}

/// Left sleeve direction is tied to the source hand `q` rotation, not an
/// immobile world-space elbow (the browser animates the whole Vv group).
#[cfg(test)]
pub(super) fn support_axis(rest: Quaternion, current: Quaternion) -> Vector3 {
    current * (rest.inverse() * LEFT_SOURCE_DIRECTION.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_sleeve_is_34cm_and_direction_is_unit_length() {
        let axis = grip_axis();
        assert!((SLEEVE_LENGTH - 0.34).abs() < f32::EPSILON);
        assert!((axis.length() - 1.0).abs() < 1e-6);
        assert!((axis - RIGHT_SOURCE_DIRECTION.normalize()).length() < 1e-6);
    }

    #[test]
    fn support_sleeve_rotates_rigidly_with_reload_hand_group() {
        let rest = Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2)
            * Quaternion::from_rotation_x(0.06);
        let rack = rest * Quaternion::from_rotation_x(-0.7);
        let resting = support_axis(rest, rest);
        let racking = support_axis(rest, rack);
        assert!((resting - LEFT_SOURCE_DIRECTION.normalize()).length() < 1e-6);
        assert!((racking.length() - 1.0).abs() < 1e-6);
        assert!(resting.distance(racking) > 0.1);
    }
}
