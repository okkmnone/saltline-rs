//! PAC-9 detachable magazine geometry driven by the native reload clock.

use engine::{
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{MeshSource, MeshVertex, Primitive, Scene},
};

use super::pac9_materials as mat;

const MAG_OUT_SECONDS: f32 = 0.47;
#[cfg(test)]
const MAG_CLEAR_SECONDS: f32 = 0.80;
const MAG_IN_SECONDS: f32 = 1.345;

#[derive(Clone, Copy, Debug)]
pub(super) struct MagazinePose {
    translation: Vector3,
    rotation: Quaternion,
}

/// Source dm(): during magout/magin the detached magazine follows the
/// support hand in both translation and orientation, around its own mount.
pub(super) fn magazine_pose(elapsed: f32) -> MagazinePose {
    if !elapsed.is_finite() || !(MAG_OUT_SECONDS..MAG_IN_SECONDS).contains(&elapsed) {
        return MagazinePose {
            translation: Vector3::ZERO,
            rotation: Quaternion::IDENTITY,
        };
    }
    let (_, seated, _, _) = super::pac9_hands::source_poses();
    let hand = super::pac9_hands::support_pose(elapsed, false);
    let rotation = hand.rotation * seated.rotation.inverse();
    let mount = hand.position + rotation * (MAG_MOUNT - seated.position);
    MagazinePose {
        translation: mount - rotation * MAG_MOUNT,
        rotation,
    }
}

const MAG_MOUNT: Vector3 = Vector3::new(0.0, -0.02, -0.0665);
const MAG_LENGTH: f32 = 0.212;
const MAG_SEGMENTS: usize = 20;
const MAG_RIBS: usize = 8;
const MAG_CROSS_SECTION: usize = 8;

/// Source w_() curves the PAC-9 magazine rearward below the first 70mm.
fn bend(depth: f32) -> f32 {
    1.5 * (depth - 0.07).max(0.0).powi(2)
}

fn magazine_center(depth: f32) -> Vector3 {
    MAG_MOUNT + Vector3::new(0.0, -depth, -bend(depth))
}

fn magazine_slope(depth: f32) -> Quaternion {
    Quaternion::from_rotation_x((3.0 * (depth - 0.07).max(0.0)).atan())
}

fn push_triangle(
    out: &mut MeshSource,
    a: Vector3,
    b: Vector3,
    c: Vector3,
    exterior: Vector3,
    color: [f32; 3],
) {
    let cross = (b - a).cross(c - a);
    if cross.length_squared() < 1.0e-18 {
        return;
    }
    let swapped = cross.dot(exterior) < 0.0;
    let normal = if swapped { -cross } else { cross }.normalize();
    let start = out.vertices.len() as u16;
    for point in [a, b, c] {
        out.vertices.push(MeshVertex::with_color(
            point.to_array(),
            normal.to_array(),
            color,
        ));
    }
    if swapped {
        out.indices
            .extend_from_slice(&[start, start + 2, start + 1]);
    } else {
        out.indices
            .extend_from_slice(&[start, start + 1, start + 2]);
    }
}

fn push_quad(out: &mut MeshSource, corners: [Vector3; 4], exterior: Vector3, color: [f32; 3]) {
    push_triangle(out, corners[0], corners[1], corners[2], exterior, color);
    push_triangle(out, corners[0], corners[2], corners[3], exterior, color);
}

fn push_box(
    out: &mut MeshSource,
    center: Vector3,
    size: Vector3,
    rotation: Quaternion,
    color: [f32; 3],
) {
    let h = size * 0.5;
    let point = |x: f32, y: f32, z: f32| center + rotation * Vector3::new(x, y, z);
    let p = [
        point(-h.x, -h.y, -h.z),
        point(h.x, -h.y, -h.z),
        point(h.x, h.y, -h.z),
        point(-h.x, h.y, -h.z),
        point(-h.x, -h.y, h.z),
        point(h.x, -h.y, h.z),
        point(h.x, h.y, h.z),
        point(-h.x, h.y, h.z),
    ];
    let faces = [
        ([p[0], p[3], p[2], p[1]], rotation * Vector3::NEG_Z),
        ([p[4], p[5], p[6], p[7]], rotation * Vector3::Z),
        ([p[0], p[4], p[7], p[3]], rotation * Vector3::NEG_X),
        ([p[1], p[2], p[6], p[5]], rotation * Vector3::X),
        ([p[0], p[1], p[5], p[4]], rotation * Vector3::NEG_Y),
        ([p[3], p[7], p[6], p[2]], rotation * Vector3::Y),
    ];
    for (corners, normal) in faces {
        push_quad(out, corners, normal, color);
    }
}

/// Source w_()/mag group: one continuous curved extruded magazine body,
/// rounded corners, raised transverse ribs and a separate thick base plate.
pub(crate) fn mesh() -> MeshSource {
    let mut out = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let half_width = 0.0113_f32;
    let half_depth = 0.0298_f32;
    let corner = 0.0042_f32;
    let profile = [
        Vector3::new(-half_width + corner, 0.0, -half_depth),
        Vector3::new(half_width - corner, 0.0, -half_depth),
        Vector3::new(half_width, 0.0, -half_depth + corner),
        Vector3::new(half_width, 0.0, half_depth - corner),
        Vector3::new(half_width - corner, 0.0, half_depth),
        Vector3::new(-half_width + corner, 0.0, half_depth),
        Vector3::new(-half_width, 0.0, half_depth - corner),
        Vector3::new(-half_width, 0.0, -half_depth + corner),
    ];
    let mut rings = Vec::with_capacity(MAG_SEGMENTS + 1);
    for ring in 0..=MAG_SEGMENTS {
        let depth = MAG_LENGTH * ring as f32 / MAG_SEGMENTS as f32;
        let center = magazine_center(depth);
        let rotation = magazine_slope(depth);
        rings.push(profile.map(|point| center + rotation * point));
    }
    for segment in 0..MAG_SEGMENTS {
        let depth = MAG_LENGTH * (segment as f32 + 0.5) / MAG_SEGMENTS as f32;
        let rotation = magazine_slope(depth);
        for side in 0..MAG_CROSS_SECTION {
            let next = (side + 1) % MAG_CROSS_SECTION;
            let a = rings[segment][side];
            let b = rings[segment][next];
            let c = rings[segment + 1][next];
            let d = rings[segment + 1][side];
            let local = (profile[side] + profile[next]) * 0.5;
            let normal = (rotation * Vector3::new(local.x, 0.0, local.z)).normalize();
            push_quad(&mut out, [a, b, c, d], normal, [1.0, 1.0, 1.0]);
        }
    }
    let top_center = magazine_center(0.0);
    let bottom_center = magazine_center(MAG_LENGTH);
    for side in 0..MAG_CROSS_SECTION {
        let next = (side + 1) % MAG_CROSS_SECTION;
        push_triangle(
            &mut out,
            top_center,
            rings[0][next],
            rings[0][side],
            Vector3::Y,
            [1.0, 1.0, 1.0],
        );
        push_triangle(
            &mut out,
            bottom_center,
            rings[MAG_SEGMENTS][side],
            rings[MAG_SEGMENTS][next],
            -magazine_slope(MAG_LENGTH) * Vector3::Y,
            [1.0, 1.0, 1.0],
        );
    }
    for rib in 0..MAG_RIBS {
        let depth = 0.082 + rib as f32 * 0.0155;
        let rotation = magazine_slope(depth);
        let center = magazine_center(depth) + rotation * Vector3::new(0.0, 0.0, -0.0302);
        push_box(
            &mut out,
            center,
            Vector3::new(0.0246, 0.0058, 0.0030),
            rotation,
            [0.78, 0.75, 0.69],
        );
    }
    push_box(
        &mut out,
        magazine_center(MAG_LENGTH + 0.003),
        Vector3::new(0.029, 0.010, 0.067),
        magazine_slope(MAG_LENGTH),
        [0.58, 0.59, 0.61],
    );
    out
}

/// The source magazine is one CustomQ mesh instance; all geometry shares the
/// exact magout/magin transform rather than 17 independent box draw calls.
pub(super) fn draw(scene: &mut Scene, weapon: Matrix4x4, elapsed: f32) {
    let pose = magazine_pose(elapsed);
    let (_, weapon_rotation, _) = weapon.to_scale_rotation_translation();
    scene.add_surface(
        Primitive::CustomQ,
        weapon.transform_point3(pose.translation),
        Vector3::ONE,
        weapon_rotation * pose.rotation,
        mat::TAN,
        mat::TAN_FINISH,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magazine_is_seated_before_magout_and_after_magin() {
        for elapsed in [0.0, 0.46, MAG_OUT_SECONDS, MAG_IN_SECONDS, 2.1, 2.72] {
            assert!(
                magazine_pose(elapsed)
                    .translation
                    .abs_diff_eq(Vector3::ZERO, 1e-6)
            );
            assert!(
                magazine_pose(elapsed)
                    .rotation
                    .abs_diff_eq(Quaternion::IDENTITY, 1e-6)
            );
        }
        assert_eq!(magazine_pose(f32::NAN).translation, Vector3::ZERO);
    }

    #[test]
    fn magazine_curvature_and_ribs_follow_browser_profile() {
        assert_eq!(MAG_MOUNT, Vector3::new(0.0, -0.02, -0.0665));
        assert_eq!(bend(0.04), 0.0);
        assert!((bend(0.212) - 0.030246).abs() < 1e-6);
        let first = magazine_center(0.04);
        let tip = magazine_center(MAG_LENGTH);
        assert!((first.y + 0.06).abs() < 1e-6);
        assert!((tip.y + 0.232).abs() < 1e-6);
        assert!((tip.z - (MAG_MOUNT.z - 0.030246)).abs() < 1e-6);
        let source_mesh = mesh();
        assert!(source_mesh.vertices.len() > 500);
        assert!(source_mesh.indices.len() > 500);
        assert_eq!(source_mesh.indices.len() % 3, 0);
        assert!(
            source_mesh
                .indices
                .iter()
                .all(|&index| usize::from(index) < source_mesh.vertices.len())
        );
        assert!(source_mesh.vertices.iter().all(|vertex| {
            Vector3::from_array(vertex.position).is_finite()
                && Vector3::from_array(vertex.normal).is_finite()
        }));
        let lowest_y = source_mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::INFINITY, f32::min);
        let most_rearward_z = source_mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position[2])
            .fold(f32::INFINITY, f32::min);
        assert!(lowest_y < -0.23);
        assert!(most_rearward_z < -0.095);

        let mut magazine = Scene::default();
        draw(&mut magazine, Matrix4x4::IDENTITY, 0.0);
        let meshes = &magazine.instances[Primitive::CustomQ.index()];
        assert_eq!(meshes.len(), 1);
        assert!(magazine.instances[Primitive::Box.index()].is_empty());
        assert!(Matrix4x4::from_cols_array_2d(&meshes[0].model).is_finite());
    }

    #[test]
    fn magazine_translates_and_returns_across_original_reload_milestones() {
        let removed = magazine_pose(MAG_CLEAR_SECONDS);
        assert!(removed.translation.y < -0.23);
        assert!(removed.rotation.dot(Quaternion::IDENTITY).abs() < 0.99);
        for step in 47..134 {
            let time = step as f32 / 100.0;
            let pose = magazine_pose(time);
            let (_, seat, _, _) = super::super::pac9_hands::source_poses();
            let hand = super::super::pac9_hands::support_pose(time, false);
            let mount = pose.translation + pose.rotation * MAG_MOUNT;
            assert!(
                (hand.rotation.inverse() * (mount - hand.position))
                    .abs_diff_eq(seat.rotation.inverse() * (MAG_MOUNT - seat.position), 1e-6)
            );
        }
        let mut seated = Scene::default();
        let mut detached = Scene::default();
        let weapon = Matrix4x4::from_translation(Vector3::new(1.0, 2.0, 3.0));
        draw(&mut seated, weapon, 0.0);
        draw(&mut detached, weapon, MAG_CLEAR_SECONDS);
        let mesh_index = Primitive::CustomQ.index();
        assert_eq!(seated.instances[mesh_index].len(), 1);
        assert_eq!(detached.instances[mesh_index].len(), 1);
        assert_ne!(
            seated.instances[mesh_index][0].model,
            detached.instances[mesh_index][0].model
        );
        assert_eq!(seated.instances[mesh_index][0].model, {
            let mut returned = Scene::default();
            draw(&mut returned, weapon, 2.72);
            returned.instances[mesh_index][0].model
        });
    }
}
