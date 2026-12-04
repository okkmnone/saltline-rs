//! Source Vv() right-arm mount and glove assembly.
use super::{
    pac9_fingers::{FINGERS, INDEX_FIRE_POSE, INDEX_REST_POSE, RIGHT_FINGER_POSES, source_joints},
    pac9_forearm::{WRIST_PIVOT, local_direction, right_rotation},
    pac9_materials as mat,
};
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Primitive, Scene},
};

const THUMB_BASE: Vector3 = Vector3::new(-0.028, -0.007, -0.014);
const THUMB_LENGTHS: [f32; 3] = [0.044, 0.031, 0.026];
const THUMB_RADII: [f32; 4] = [0.0165, 0.0118, 0.011, 0.010];

/// Browser dm(): A.Quaternionernion = Rx(-.24) * Rz(-PI/2).
fn source_arm_rotation() -> Quaternion {
    right_rotation()
}

/// Browser dm(): A.position = mi.grip - (.006,-.031,-.085) rotated by A.
fn source_arm_position() -> Vector3 {
    let rotation = source_arm_rotation();
    Vector3::new(0.0, -0.1, 0.073) - rotation * Vector3::new(0.006, -0.031, -0.085)
}

fn source_sleeve_mesh_rotation_local() -> Quaternion {
    Quaternion::from_rotation_arc(Vector3::Z, local_direction(false))
}

pub(super) fn right_group_transform() -> Matrix4x4 {
    Matrix4x4::from_rotation_translation(source_arm_rotation(), source_arm_position())
}

/// The sleeve/cuff use the source forearm pivot; palm/details stay in the
/// original hand-group coordinates. All four meshes share browser A's transform.
pub(super) fn append_grip(model: &mut GeneratedAsset, _quality: Quality) {
    let group = right_group_transform();
    let (_, group_rotation, group_position) = group.to_scale_rotation_translation();
    let sleeve_axis = source_sleeve_mesh_rotation_local();
    let pivot = Vector3::Z * WRIST_PIVOT;
    let sleeve_start = group.transform_point3(pivot - sleeve_axis * pivot);

    model.add_surface(
        Primitive::CustomA,
        sleeve_start,
        Vector3::ONE,
        group_rotation * sleeve_axis,
        mat::SLEEVE,
        mat::SLEEVE_FINISH,
    );
    model.add_surface(
        Primitive::CustomN,
        group_position,
        Vector3::ONE,
        group_rotation,
        mat::CUFF,
        mat::GLOVE_FINISH,
    );
    model.add_surface(
        Primitive::CustomB,
        group_position,
        Vector3::ONE,
        group_rotation,
        mat::GLOVE,
        mat::GLOVE_FINISH,
    );
    model.add_surface(
        Primitive::CustomO,
        group_position,
        Vector3::ONE,
        group_rotation,
        mat::GLOVE,
        mat::GLOVE_FINISH,
    );
}

fn draw_profile_finger(
    scene: &mut Scene,
    group: Matrix4x4,
    profile: super::pac9_fingers::FingerProfile,
    pose: [f32; 4],
) {
    let joints = source_joints(profile, pose).map(|point| group.transform_point3(point));
    scene.deformed_tube(joints, profile.radii, mat::GLOVE, mat::SKINNED_GLOVE_FINISH);
}

pub(super) fn draw_rest_fingers(scene: &mut Scene, weapon: Matrix4x4) {
    let group = weapon * right_group_transform();
    for index in 1..FINGERS.len() {
        draw_profile_finger(scene, group, FINGERS[index], RIGHT_FINGER_POSES[index]);
    }
}

pub(super) fn draw_thumb(scene: &mut Scene, weapon: Matrix4x4) {
    // Source MC() receives these directions in the inverse of browser A.
    let directions = super::pac9_forearm::thumb_directions(false);
    let joint1 = THUMB_BASE + directions[0] * THUMB_LENGTHS[0];
    let joint2 = joint1 + directions[1] * THUMB_LENGTHS[1];
    let tip = joint2 + directions[2] * THUMB_LENGTHS[2];
    let group = weapon * right_group_transform();
    let joints = [THUMB_BASE, joint1, joint2, tip].map(|point| group.transform_point3(point));
    scene.deformed_tube(joints, THUMB_RADII, mat::GLOVE, mat::SKINNED_GLOVE_FINISH);
}

/// Browser's indexPoses morph between relaxed and trigger-held poses.
pub(super) fn draw_index(scene: &mut Scene, weapon: Matrix4x4, trigger: f32) {
    let rest = source_joints(FINGERS[0], INDEX_REST_POSE);
    let fire = source_joints(FINGERS[0], INDEX_FIRE_POSE);
    let blend = trigger.clamp(0.0, 1.0);
    let group = weapon * right_group_transform();
    let joints =
        std::array::from_fn(|index| group.transform_point3(rest[index].lerp(fire[index], blend)));
    scene.deformed_tube(
        joints,
        FINGERS[0].radii,
        mat::GLOVE,
        mat::SKINNED_GLOVE_FINISH,
    );
}

#[cfg(test)]
mod tests {
    use super::super::pac9_forearm::RIGHT_SOURCE_DIRECTION;
    use super::*;

    #[test]
    fn source_right_arm_mount_matches_browser_group_and_forearm_pivot() {
        let group = right_group_transform();
        let (_, rotation, position) = group.to_scale_rotation_translation();
        assert!(position.is_finite());
        assert!(rotation.is_finite());
        assert!((rotation * Vector3::Y - source_arm_rotation() * Vector3::Y).length() < 1e-6);

        let center = group.transform_point3(Vector3::Z * WRIST_PIVOT);
        let axis = rotation * source_sleeve_mesh_rotation_local() * Vector3::Z;
        assert!(center.is_finite());
        assert!((axis - RIGHT_SOURCE_DIRECTION.normalize()).length() < 1e-6);
    }

    #[test]
    fn right_arm_asset_uses_one_shared_source_group_for_sleeve_cuff_palm_and_guard() {
        let mut model = GeneratedAsset::default();
        append_grip(&mut model, Quality::High);
        assert_eq!(model.parts.len(), 4);
        assert_eq!(model.parts[0].shape, Primitive::CustomA);
        assert_eq!(model.parts[1].shape, Primitive::CustomN);
        assert_eq!(model.parts[2].shape, Primitive::CustomB);
        assert_eq!(model.parts[3].shape, Primitive::CustomO);

        let group = right_group_transform();
        let (_, group_rotation, group_position) = group.to_scale_rotation_translation();
        for part in &model.parts[2..] {
            let (_, rotation, position) = part.transform.to_scale_rotation_translation();
            assert!((position - group_position).length() < 1e-6);
            assert!(rotation.dot(group_rotation).abs() > 0.99999);
            assert!(
                (part.transform.to_scale_rotation_translation().0 - Vector3::ONE).length() < 1e-5
            );
        }
        let (sleeve_scale, sleeve_rotation, _) =
            model.parts[0].transform.to_scale_rotation_translation();
        assert!((sleeve_scale - Vector3::ONE).length() < 1e-6);
        assert!(
            (sleeve_rotation * Vector3::Z - RIGHT_SOURCE_DIRECTION.normalize()).length() < 1e-6
        );
        assert!(model.parts[1].transform.abs_diff_eq(group, 1e-6));
    }

    #[test]
    fn source_index_morph_changes_only_the_trigger_digit() {
        let mut rest = Scene::default();
        let mut held = Scene::default();
        draw_rest_fingers(&mut rest, Matrix4x4::IDENTITY);
        draw_thumb(&mut rest, Matrix4x4::IDENTITY);
        draw_index(&mut rest, Matrix4x4::IDENTITY, 0.0);
        draw_rest_fingers(&mut held, Matrix4x4::IDENTITY);
        draw_thumb(&mut held, Matrix4x4::IDENTITY);
        draw_index(&mut held, Matrix4x4::IDENTITY, 1.0);
        assert_eq!(rest.count(), held.count());
        let index = Primitive::DeformedTube.index();
        assert_eq!(rest.instances[index].len(), 5);
        for finger in 0..4 {
            assert_eq!(
                rest.instances[index][finger].model,
                held.instances[index][finger].model
            );
        }
        let rest_tip = rest.instances[index][4].model[3];
        let held_tip = held.instances[index][4].model[3];
        assert!(
            Vector3::from_array([rest_tip[0], rest_tip[1], rest_tip[2]])
                .distance(Vector3::from_array([held_tip[0], held_tip[1], held_tip[2]]))
                > 0.01
        );
    }
}
