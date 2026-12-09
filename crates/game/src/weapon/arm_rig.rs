//! Shared first-person armature for all firearms.
//! The game defines one high-detail cloth sleeve, glove palm and skinned
//! fingers. Every firearm is fitted to the same source grip and support
//! datums, so the exact same mesh and camera-space scale are reused per slot.
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::Scene,
};

use super::{pac9_arm, pac9_hands, spec::WeaponKind};

#[derive(Clone, Copy, Debug)]
pub(super) struct ArmAnimation {
    pub trigger_finger: f32,
    pub reload_elapsed: f32,
    pub reload_duration: f32,
    pub empty_reload: bool,
    pub inspection_hand: Option<(pac9_hands::HandPose, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ArmMount {
    pub grip_offset: Vector3,
    pub support_offset: Vector3,
}
impl ArmMount {
    pub(super) fn for_kind(_kind: WeaponKind) -> Self {
        // Every firearm is authored around the source PAC-9 hand datums.
        // The shared grip lives at z=+0.073 and the support contact at z=-0.236;
        // moving either arm per class changes its camera depth and makes the
        // exact same 34cm sleeve appear to change thickness between slots.
        Self {
            grip_offset: Vector3::ZERO,
            support_offset: Vector3::ZERO,
        }
    }
}

/// Build the right-hand glove once per Weapon instance. Every weapon slot
/// instances this exact same asset at its receiver grip; the arm is not copied
/// into five independently generated gun models.
pub(super) fn right_arm(quality: Quality) -> GeneratedAsset {
    let mut model = GeneratedAsset::default();
    pac9_arm::append_grip(&mut model, quality);
    model
}

/// Both arms are drawn for *all* weapons, even in Fast/Debug quality. The
/// animated left-hand grips the forend (or moves through PAC-9 reload).
/// The right fingers track trigger articulation using the shared rig.
pub(super) fn draw(
    scene: &mut Scene,
    right_arm: &GeneratedAsset,
    weapon: Matrix4x4,
    kind: WeaponKind,
    animation: ArmAnimation,
) {
    let mount = ArmMount::for_kind(kind);
    let right = weapon * Matrix4x4::from_translation(mount.grip_offset);
    let left = weapon * Matrix4x4::from_translation(mount.support_offset);
    right_arm.instance(scene, right);
    if let Some((pose, open)) = animation.inspection_hand {
        pac9_hands::draw_pose(scene, left, pose, open);
    } else {
        pac9_hands::draw(
            scene,
            left,
            kind,
            animation.reload_elapsed,
            animation.reload_duration,
            kind == WeaponKind::Smg && animation.empty_reload,
        );
    }
    pac9_arm::draw_rest_fingers(scene, right);
    pac9_arm::draw_thumb(scene, right);
    pac9_arm::draw_index(scene, right, animation.trigger_finger);
}

#[cfg(test)]
mod tests {
    use engine::{assets::pcg::generate, world::scene::Primitive};

    use super::*;

    #[test]
    fn all_five_guns_instance_one_shared_right_arm_and_the_same_left_rig() {
        let shared_right_arm = right_arm(Quality::Low);
        assert_eq!(
            shared_right_arm.parts.len(),
            4,
            "one source sleeve/cuff/palm/overlay asset is shared by every gun"
        );
        assert!(
            shared_right_arm
                .parts
                .iter()
                .any(|p| p.shape == Primitive::CustomA)
        );
        assert!(
            shared_right_arm
                .parts
                .iter()
                .any(|p| p.shape == Primitive::CustomB)
        );
        let mut reference: Option<Vec<Vec<[[f32; 4]; 4]>>> = None;
        for kind in WeaponKind::ALL {
            let model = generate(
                &super::super::generator::WeaponGenerator { kind },
                42,
                Quality::Low,
            );
            assert!(
                !model.parts.iter().any(|p| matches!(
                    p.shape,
                    Primitive::CustomA | Primitive::CustomB | Primitive::CustomO
                )),
                "weapon {kind:?} must not contain a duplicate embedded arm"
            );
            let mut scene = Scene::default();
            draw(
                &mut scene,
                &shared_right_arm,
                Matrix4x4::IDENTITY,
                kind,
                ArmAnimation {
                    trigger_finger: 0.0,
                    reload_elapsed: 0.0,
                    reload_duration: 2.1,
                    empty_reload: false,
                    inspection_hand: None,
                },
            );
            assert_eq!(scene.instances[Primitive::CustomA.index()].len(), 2);
            assert_eq!(scene.instances[Primitive::CustomB.index()].len(), 2);
            assert!(
                scene.instances[Primitive::DeformedTube.index()].len() >= 8,
                "missing articulated fingers for {kind:?}"
            );
            let transforms = scene
                .instances
                .iter()
                .map(|batch| batch.iter().map(|part| part.model).collect::<Vec<_>>())
                .collect::<Vec<_>>();
            if let Some(expected) = &reference {
                assert_eq!(
                    &transforms, expected,
                    "all idle arm, cuff, palm and finger transforms must be shared for {kind:?}"
                );
            } else {
                reference = Some(transforms);
            }
        }
    }
    #[test]
    fn all_weapon_mount_points_are_identical_and_cloth_skin_stays_shared() {
        for kind in WeaponKind::ALL {
            let m = ArmMount::for_kind(kind);
            assert!(m.grip_offset.is_finite() && m.support_offset.is_finite());
        }
        let source = ArmMount::for_kind(WeaponKind::Smg);
        for kind in WeaponKind::ALL {
            let mount = ArmMount::for_kind(kind);
            assert_eq!(mount.grip_offset, source.grip_offset, "{kind:?}");
            assert_eq!(mount.support_offset, source.support_offset, "{kind:?}");
        }
        assert_eq!(source.grip_offset, Vector3::ZERO);
        assert_eq!(source.support_offset, Vector3::ZERO);
        // All hand models use the same world transform API.
        let q = Matrix4x4::from_quat(Quaternion::from_rotation_y(0.3));
        let shared = right_arm(Quality::High);
        let mut scene = Scene::default();
        draw(
            &mut scene,
            &shared,
            q,
            WeaponKind::Sniper,
            ArmAnimation {
                trigger_finger: 0.0,
                reload_elapsed: 0.0,
                reload_duration: 3.5,
                empty_reload: false,
                inspection_hand: None,
            },
        );
        assert!(
            scene.count() >= 14,
            "two sleeves, two palms, two glove guards and articulated fingers"
        );
    }
}
