//! Source-keyed PAC-9 support-hand motion, independent of the receiver mesh.
use engine::{
    math::{Matrix3x3, Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Primitive, Scene},
};

use super::{
    pac9_fingers::{FINGERS, LEFT_FINGER_POSES, source_joints},
    pac9_materials as mat,
    spec::WeaponKind,
};

const PALM_OFFSET: Vector3 = Vector3::new(0.0, -0.015, -0.055);
const REST_CONTACT: Vector3 = Vector3::new(-0.015, -0.062, -0.236);
const MAG_CONTACT: Vector3 = Vector3::new(-0.0135, -0.15, -0.0745);
const RACK_CONTACT: Vector3 = Vector3::new(-0.030, 0.007, -0.078);
const SOURCE_BOLT_TRAVEL: f32 = 0.062;
const SOURCE_TACTICAL_RELOAD_END: f32 = 2.02;

#[derive(Clone, Copy, Debug)]
pub(super) struct HandPose {
    pub(super) position: Vector3,
    pub(super) rotation: Quaternion,
}

impl HandPose {
    #[cfg(test)]
    fn contact(self) -> Vector3 {
        self.position + self.rotation * PALM_OFFSET
    }

    fn from_contact(contact: Vector3, rotation: Quaternion) -> Self {
        Self {
            position: contact - rotation * PALM_OFFSET,
            rotation,
        }
    }

    fn offset(self, displacement: Vector3, rotation: Option<Quaternion>) -> Self {
        Self {
            position: self.position + displacement,
            rotation: rotation.unwrap_or(self.rotation),
        }
    }

    fn blend(self, next: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let eased = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        Self {
            position: self.position.lerp(next.position, eased),
            rotation: self.rotation.slerp(next.rotation, eased),
        }
    }
}

pub(super) fn source_poses() -> (HandPose, HandPose, HandPose, HandPose) {
    let rest_rotation = super::pac9_forearm::left_rest_rotation();
    let magazine_rotation = Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2)
        * Quaternion::from_rotation_x(0.12);
    let palm = HandPose::from_contact(REST_CONTACT, rest_rotation);
    let magazine = HandPose::from_contact(MAG_CONTACT, magazine_rotation);
    let grab_rotation =
        magazine_rotation * Quaternion::from_rotation_x(-0.5) * Quaternion::from_rotation_z(0.25);
    let grab = magazine.offset(Vector3::new(-0.06, -0.30, 0.13), Some(grab_rotation));
    let rack_basis = Matrix3x3::from_cols(Vector3::Z, Vector3::NEG_X, Vector3::NEG_Y);
    let rack_rotation = Quaternion::from_rotation_x(-0.6) * Quaternion::from_mat3(&rack_basis);
    let rack_palm_offset = Vector3::new(0.0, -0.024, -0.118);
    let rack = HandPose {
        position: RACK_CONTACT - rack_rotation * rack_palm_offset,
        rotation: rack_rotation,
    };
    (palm, magazine, grab, rack)
}

/// Source `$ / ue` reload hand poses, sampled at the deterministic gameplay reload clock.
pub(super) fn support_pose(elapsed: f32, empty: bool) -> HandPose {
    let (rest, mag, grab, rack) = source_poses();
    if !elapsed.is_finite() || elapsed <= 0.0 {
        return rest;
    }
    let nudge = mag.offset(Vector3::new(-0.035, -0.02, 0.01), None);
    let align = mag.offset(Vector3::new(0.0, -0.035, 0.004), None);
    let grip = mag.offset(Vector3::new(-0.004, -0.06, 0.0), None);
    let settle = mag.offset(Vector3::new(0.0, -0.012, 0.0), None);
    let empty_keyframes = [
        (0.0, rest),
        (0.10, rest),
        (0.36, nudge),
        (0.44, mag),
        (0.50, mag),
        (0.80, grab),
        (0.98, grab),
        (1.28, align),
        (1.35, mag),
        (1.45, grip),
        (1.52, settle),
        (1.62, mag),
        (1.70, nudge),
        (1.96, rack),
        (2.02, rack),
        (2.14, rack.offset(Vector3::Z * SOURCE_BOLT_TRAVEL, None)),
        (2.19, rack.offset(Vector3::Z * SOURCE_BOLT_TRAVEL, None)),
        (2.26, rack),
        (2.36, rack),
        (2.66, rest),
        (9.0, rest),
    ];
    let tactical_keyframes = [
        (0.0, rest),
        (0.10, rest),
        (0.36, nudge),
        (0.44, mag),
        (0.50, mag),
        (0.80, grab),
        (0.98, grab),
        (1.28, align),
        (1.35, mag),
        (1.45, grip),
        (1.52, settle),
        (1.62, mag),
        (1.70, nudge),
        (2.02, rest),
        (9.0, rest),
    ];
    let frames: &[(f32, HandPose)] = if empty {
        &empty_keyframes
    } else {
        &tactical_keyframes
    };
    let clamped = elapsed.min(9.0);
    for window in frames.windows(2) {
        let (start, from) = window[0];
        let (end, to) = window[1];
        if clamped <= end {
            return from.blend(to, (clamped - start) / (end - start));
        }
    }
    rest
}

fn add_primitive(
    scene: &mut Scene,
    weapon: Matrix4x4,
    primitive: Primitive,
    center: Vector3,
    scale: Vector3,
    rotation: Quaternion,
    color: Color,
) {
    let (_, weapon_rotation, _) = weapon.to_scale_rotation_translation();
    scene.add_surface(
        primitive,
        weapon.transform_point3(center),
        scale,
        weapon_rotation * rotation,
        color,
        mat::GLOVE_FINISH,
    );
}

/// Native shotgun extension: shell-by-shell support-hand reach to the tube
/// loading port. The original source has no shotgun, so this is game-owned.
fn shotgun_support_pose(elapsed: f32) -> HandPose {
    let (rest, _, _, _) = source_poses();
    if !elapsed.is_finite() || elapsed <= 0.0 {
        return rest;
    }
    let shell_rotation = rest.rotation * Quaternion::from_rotation_x(-0.28);
    let shell = HandPose::from_contact(Vector3::new(-0.012, -0.145, -0.47), shell_rotation);
    let phase = elapsed.rem_euclid(0.78);
    if phase < 0.22 {
        rest.blend(shell, phase / 0.22)
    } else if phase < 0.43 {
        shell
    } else if phase < 0.62 {
        shell.blend(rest, (phase - 0.43) / 0.19)
    } else {
        rest
    }
}

/// Source-keyed left arm with bent sleeve and independently rotating, curved
/// fingers. Magazine classes reuse the source reach animation; the native
/// shotgun uses its own repeated shell-loading reach with the same arm asset.
pub(super) fn draw(
    scene: &mut Scene,
    weapon: Matrix4x4,
    kind: WeaponKind,
    elapsed: f32,
    reload_duration: f32,
    empty: bool,
) {
    let pose = match kind {
        WeaponKind::Shotgun => shotgun_support_pose(elapsed),
        WeaponKind::Smg => support_pose(elapsed, empty),
        // The browser only defines the PAC-9 reload. Native rifle/DMR/sniper
        // variants reuse its glove mesh and reach poses, retimed to their own
        // reload durations so the hand never finishes while the gun is busy.
        WeaponKind::Rifle | WeaponKind::Dmr | WeaponKind::Sniper => {
            let duration = if reload_duration.is_finite() && reload_duration > 0.01 {
                reload_duration
            } else {
                SOURCE_TACTICAL_RELOAD_END
            };
            support_pose(elapsed * SOURCE_TACTICAL_RELOAD_END / duration, false)
        }
    };
    draw_pose(scene, weapon, pose, 0.0);
}

/// Shared glove geometry and source-length digit chains. Only the optional
/// inspection supplies an open-hand blend; ordinary reload/idle are unchanged.
pub(super) fn draw_pose(scene: &mut Scene, weapon: Matrix4x4, pose: HandPose, open: f32) {
    let mirror = Matrix3x3::from_diagonal(Vector3::new(-1.0, 1.0, 1.0));
    let (_, weapon_rotation, _) = weapon.to_scale_rotation_translation();

    // Vv(mirror:true) mirrors the completed sleeve geometry. Conjugating the
    // local alignment rotation lets the native negative-X scale reproduce that
    // same transform without moving the source forearm axis.
    let local_forearm = super::pac9_forearm::local_direction(true);
    let pivot = Vector3::Z * super::pac9_forearm::WRIST_PIVOT;
    let cloth_alignment = Quaternion::from_rotation_arc(Vector3::Z, local_forearm);
    let mirrored_cloth =
        Quaternion::from_mat3(&(mirror * Matrix3x3::from_quat(cloth_alignment) * mirror));
    let sleeve_start_local = mirror * (pivot - cloth_alignment * pivot);
    let sleeve_start = pose.position + pose.rotation * sleeve_start_local;
    scene.add_surface(
        Primitive::CustomA,
        weapon.transform_point3(sleeve_start),
        Vector3::new(-1.0, 1.0, 1.0),
        weapon_rotation * pose.rotation * mirrored_cloth,
        mat::SLEEVE,
        mat::SLEEVE_FINISH,
    );
    scene.add_surface(
        Primitive::CustomJ,
        weapon.transform_point3(pose.position),
        Vector3::new(-1.0, 1.0, 1.0),
        weapon_rotation * pose.rotation,
        mat::CUFF,
        mat::GLOVE_FINISH,
    );

    // The source palm, guard, three bars, seam, heel and tabs all share the
    // Vv group origin/Quaternionernion; only the mirror flag changes handedness.
    let mirrored_hand = Vector3::new(-1.0, 1.0, 1.0);
    add_primitive(
        scene,
        weapon,
        Primitive::CustomB,
        pose.position,
        mirrored_hand,
        pose.rotation,
        mat::GLOVE,
    );
    add_primitive(
        scene,
        weapon,
        Primitive::CustomO,
        pose.position,
        mirrored_hand,
        pose.rotation,
        mat::GLOVE,
    );

    // The left Vv() digit poses are authored in source group space and mirrored
    // on X after their three-joint Quaternionernion chains have been constructed.
    for (index, profile) in FINGERS.iter().enumerate() {
        let mut angles = LEFT_FINGER_POSES[index];
        if open > 0.0 {
            let relaxed = [
                0.28 + index as f32 * 0.055,
                0.42,
                0.22,
                0.09 - index as f32 * 0.07,
            ];
            for (angle, target) in angles.iter_mut().zip(relaxed) {
                *angle += (target - *angle) * open;
            }
        }
        let local =
            source_joints(*profile, angles).map(|point| Vector3::new(-point.x, point.y, point.z));
        let joints =
            local.map(|point| weapon.transform_point3(pose.position + pose.rotation * point));
        scene.deformed_tube(joints, profile.radii, mat::GLOVE, mat::SKINNED_GLOVE_FINISH);
    }

    // MC() left-thumb base and three source directions, after Vv's X mirror.
    let mut thumb_directions = super::pac9_forearm::thumb_directions(true).map(|d| mirror * d);
    if open > 0.0 {
        for (direction, target) in thumb_directions.iter_mut().zip([
            Vector3::new(0.64, -0.14, -0.75),
            Vector3::new(0.40, -0.10, -0.91),
            Vector3::new(0.25, 0.0, -0.97),
        ]) {
            *direction = Quaternion::IDENTITY.slerp(
                Quaternion::from_rotation_arc(*direction, target.normalize()),
                open,
            ) * *direction;
        }
    }
    let thumb_base = Vector3::new(0.028, -0.007, -0.014);
    let thumb_joint1 = thumb_base + thumb_directions[0] * 0.044;
    let thumb_joint2 = thumb_joint1 + thumb_directions[1] * 0.031;
    let thumb_tip = thumb_joint2 + thumb_directions[2] * 0.026;
    let thumb_joints = [thumb_base, thumb_joint1, thumb_joint2, thumb_tip]
        .map(|point| weapon.transform_point3(pose.position + pose.rotation * point));
    scene.deformed_tube(
        thumb_joints,
        [0.0165, 0.0118, 0.0110, 0.0100],
        mat::GLOVE,
        mat::SKINNED_GLOVE_FINISH,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_sleeve_keeps_source_length_and_follows_hand_rotation() {
        let centers = |elapsed: f32, empty: bool| {
            let mut scene = Scene::default();
            draw(
                &mut scene,
                Matrix4x4::IDENTITY,
                WeaponKind::Smg,
                elapsed,
                2.1,
                empty,
            );
            let sleeves = &scene.instances[Primitive::CustomA.index()];
            assert_eq!(sleeves.len(), 1, "one continuous sleeve per moving glove");
            let model = Matrix4x4::from_cols_array_2d(&sleeves[0].model);
            assert!(model.is_finite());
            assert!((model.x_axis.length() - 1.0).abs() < 1e-6);
            (
                model.z_axis.length(),
                model.w_axis.truncate(),
                model.z_axis.normalize(),
            )
        };
        let rest = centers(0.0, false);
        let mag = centers(0.80, false);
        let rack = centers(2.16, true);
        for pose in [rest, mag, rack] {
            assert!(
                (pose.0 - 1.0).abs() < 1e-6,
                "source sleeve is already modeled at 34cm"
            );
        }
        assert!(rest.1.distance(mag.1) > 0.1);
        assert!(mag.1.distance(rack.1) > 0.1);
        assert!(rest.2.distance(rack.2) > 0.15);
    }

    #[test]
    fn support_hand_follows_source_magazine_and_empty_bolt_keyframes() {
        let rest = support_pose(0.0, false);
        assert!(rest.contact().distance(REST_CONTACT) < 1e-6);
        let mag = support_pose(0.44, false);
        assert!(mag.contact().distance(MAG_CONTACT) < 1e-6);
        let drop = support_pose(0.80, false).contact();
        assert!(drop.y < -0.35);
        assert!(drop.z > MAG_CONTACT.z);
        let tactical_finish = support_pose(2.1, false).contact();
        assert!(tactical_finish.distance(REST_CONTACT) < 1e-6);
        let rack = support_pose(2.02, true);
        let open = support_pose(2.14, true);
        assert!((open.position - rack.position - Vector3::Z * SOURCE_BOLT_TRAVEL).length() < 1e-6);
        assert!(support_pose(2.72, true).contact().distance(REST_CONTACT) < 1e-6);
        assert!(
            support_pose(f32::NAN, true)
                .contact()
                .distance(REST_CONTACT)
                < 1e-6
        );
    }

    #[test]
    fn support_glove_finger_segments_and_fabric_move_with_source_reload_poses() {
        let mut rest = Scene::default();
        let mut mag = Scene::default();
        let mut rack = Scene::default();
        draw(
            &mut rest,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            0.0,
            2.1,
            false,
        );
        draw(
            &mut mag,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            0.80,
            2.1,
            false,
        );
        draw(
            &mut rack,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            2.16,
            2.72,
            true,
        );
        assert!(
            rest.count() >= 9,
            "source left hand is palm/guard/cuff/sleeve plus five articulated digits"
        );
        assert_eq!(rest.instances[Primitive::CustomO.index()].len(), 1);
        assert_eq!(
            rest.instances[Primitive::Box.index()].len(),
            0,
            "browser Vv() does not create box knuckle patches"
        );
        assert_eq!(rest.count(), mag.count());
        assert_eq!(mag.count(), rack.count());
        assert!(rest.instances.iter().flatten().any(|part| part.surface[3]
            == -((crate::world::source_materials::GLOVE_FABRIC_ID as f32) + 1.0)));
        assert!(
            rest.instances[Primitive::DeformedTube.index()]
                .iter()
                .all(|part| part.surface[3]
                    == -((crate::world::source_materials::GLOVE_FABRIC_ID as f32) + 1.0)),
            "all articulated fingers use the same source glove_fabric finish"
        );
        let tip = |scene: &Scene| {
            let endpoint = scene.instances[Primitive::DeformedTube.index()][0].model[3];
            Vector3::new(endpoint[0], endpoint[1], endpoint[2])
        };
        assert_eq!(
            rest.instances[Primitive::DeformedTube.index()].len(),
            FINGERS.len() + 1,
            "four continuous fingers plus one continuous source-radius thumb"
        );
        assert!(tip(&rest).distance(tip(&mag)) > 0.10);
        assert!(tip(&mag).distance(tip(&rack)) > 0.10);
        for (index, batch) in rack.instances.iter().enumerate() {
            for part in batch {
                let matrix = Matrix4x4::from_cols_array_2d(&part.model);
                assert!(matrix.is_finite());
                if index == Primitive::DeformedTube.index() {
                    assert!(part.model.iter().all(|joint| joint[3] > 0.0));
                    assert_eq!(
                        part.surface[3],
                        -((crate::world::source_materials::GLOVE_FABRIC_ID as f32) + 1.0)
                    );
                } else if [
                    Primitive::CustomA.index(),
                    Primitive::CustomJ.index(),
                    Primitive::CustomB.index(),
                    Primitive::CustomO.index(),
                ]
                .contains(&index)
                {
                    assert!(
                        matrix.determinant() < 0.0,
                        "left glove geometry must be mirrored"
                    );
                } else {
                    assert!(matrix.determinant() > 0.0);
                }
            }
        }
    }

    #[test]
    fn support_hand_matches_source_mirrored_forearm_and_digit_anchors() {
        let pose = source_poses().0;
        let mut scene = Scene::default();
        draw(
            &mut scene,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            0.0,
            2.1,
            false,
        );

        let sleeve =
            Matrix4x4::from_cols_array_2d(&scene.instances[Primitive::CustomA.index()][0].model);
        let expected_axis = super::super::pac9_forearm::LEFT_SOURCE_DIRECTION.normalize();
        assert!((sleeve.z_axis.truncate().normalize() - expected_axis).length() < 1e-5);
        let cuff =
            Matrix4x4::from_cols_array_2d(&scene.instances[Primitive::CustomJ.index()][0].model);
        assert!((cuff.w_axis.truncate() - pose.position).length() < 1e-5);
        assert!((cuff.z_axis.truncate() - pose.rotation * Vector3::Z).length() < 1e-5);
        let wrist = pose.position + pose.rotation * Vector3::Z * 0.022;
        assert!((sleeve.transform_point3(Vector3::Z * 0.022) - wrist).length() < 1e-5);

        let palm =
            Matrix4x4::from_cols_array_2d(&scene.instances[Primitive::CustomB.index()][0].model);
        assert!((palm.w_axis.truncate() - pose.position).length() < 1e-6);
        assert!(palm.determinant() < 0.0, "the source palm is mirrored on X");

        let digits = &scene.instances[Primitive::DeformedTube.index()];
        let index_base = Vector3::from_array([
            digits[0].model[0][0],
            digits[0].model[0][1],
            digits[0].model[0][2],
        ]);
        let expected_index = pose.position + pose.rotation * Vector3::new(0.031, 0.0, -0.094);
        assert!((index_base - expected_index).length() < 1e-5);

        let thumb_base = Vector3::from_array([
            digits[4].model[0][0],
            digits[4].model[0][1],
            digits[4].model[0][2],
        ]);
        let expected_thumb = pose.position + pose.rotation * Vector3::new(0.028, -0.007, -0.014);
        assert!((thumb_base - expected_thumb).length() < 1e-5);
    }

    #[test]
    fn native_shotgun_support_hand_repeats_shell_loading_reaches() {
        let pose = |elapsed| shotgun_support_pose(elapsed);
        let rest = pose(0.0).contact();
        let reach = pose(0.34).contact();
        let next_reach = pose(1.12).contact();
        assert!(reach.distance(rest) > 0.08);
        assert!(next_reach.distance(rest) > 0.08);
        assert!(pose(0.70).contact().distance(rest) < 1e-5);
        assert!(pose(f32::NAN).contact().distance(rest) < 1e-5);
    }

    #[test]
    fn source_support_glove_panels_follow_reload_hand_without_box_patches() {
        let panel = |elapsed: f32| {
            let mut scene = Scene::default();
            draw(
                &mut scene,
                Matrix4x4::IDENTITY,
                WeaponKind::Smg,
                elapsed,
                2.1,
                false,
            );
            assert_eq!(
                scene.instances[Primitive::CustomO.index()].len(),
                1,
                "source Vv guard/three bars/seam/heel/tabs must move with palm"
            );
            assert_eq!(
                scene.instances[Primitive::Box.index()].len(),
                0,
                "invented cubic knuckle patches are not in Vv()"
            );
            Matrix4x4::from_cols_array_2d(&scene.instances[Primitive::CustomO.index()][0].model)
                .w_axis
                .truncate()
        };
        assert!(panel(0.0).distance(panel(0.80)) > 0.10);
    }

    #[test]
    fn source_support_hand_detaches_without_duplicate_rest_glove() {
        let mut rest = Scene::default();
        let mut mag = Scene::default();
        draw(
            &mut rest,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            0.0,
            2.1,
            false,
        );
        draw(
            &mut mag,
            Matrix4x4::IDENTITY,
            WeaponKind::Smg,
            0.8,
            2.1,
            false,
        );
        let palm_idx = Primitive::CustomB.index();
        assert_eq!(rest.instances[palm_idx].len(), 1);
        assert_eq!(mag.instances[palm_idx].len(), 1);
        let from = Matrix4x4::from_cols_array_2d(&rest.instances[palm_idx][0].model)
            .w_axis
            .truncate();
        let to = Matrix4x4::from_cols_array_2d(&mag.instances[palm_idx][0].model)
            .w_axis
            .truncate();
        assert!(from.distance(to) > 0.15);
        assert_eq!(rest.count(), mag.count());
        assert!(
            mag.instances
                .iter()
                .flat_map(|batch| batch.iter())
                .all(|part| { Matrix4x4::from_cols_array_2d(&part.model).is_finite() })
        );
    }
    #[test]
    fn optional_rifle_reload_poses_retime_the_shared_hand_to_each_reload_duration() {
        for (kind, duration) in [
            (WeaponKind::Rifle, 2.55),
            (WeaponKind::Dmr, 2.80),
            (WeaponKind::Sniper, 3.50),
        ] {
            let sample = duration * 0.44 / SOURCE_TACTICAL_RELOAD_END;
            let mut scene = Scene::default();
            draw(
                &mut scene,
                Matrix4x4::IDENTITY,
                kind,
                sample,
                duration,
                false,
            );
            let palm = Matrix4x4::from_cols_array_2d(
                &scene.instances[Primitive::CustomB.index()][0].model,
            );
            assert!(
                (palm.w_axis.truncate() - support_pose(0.44, false).position).length() < 1e-5,
                "{kind:?} must reach the same source magazine contact at its retimed keyframe"
            );
            let mut finished = Scene::default();
            draw(
                &mut finished,
                Matrix4x4::IDENTITY,
                kind,
                duration,
                duration,
                false,
            );
            let palm = Matrix4x4::from_cols_array_2d(
                &finished.instances[Primitive::CustomB.index()][0].model,
            );
            assert!(
                (palm.w_axis.truncate() - support_pose(SOURCE_TACTICAL_RELOAD_END, false).position)
                    .length()
                    < 1e-5,
                "{kind:?} support hand must return exactly when its reload completes"
            );
        }
    }

    #[test]
    fn shotgun_shell_reach_contacts_the_forward_loading_port() {
        let reach = shotgun_support_pose(0.34).contact();
        assert!((reach.z - -0.47).abs() < 1e-5);
        assert!(reach.distance(REST_CONTACT) > 0.15);
    }
}
