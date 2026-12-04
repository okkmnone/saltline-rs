//! Source U_() collimated PAC-9 lens, submitted as depth-tested translucent geometry.
use engine::{
    math::{Matrix4x4, Vector3},
    world::scene::{Color, MeshSource, MeshVertex, Scene, Surface},
};

use super::pac9_optic::{SIGHT_Y, WINDOW};

/// Source lens-center anchor shared with first-person geometry validation.
pub(super) const LENS_LOCAL: Vector3 = Vector3::new(0.0, SIGHT_Y, -0.031);
const LENS_SCALE: f32 = 1.01;

/// Build the source six-sided U_() pane, including its 1% expanded aperture.
pub(crate) fn window_mesh() -> MeshSource {
    let vertices = WINDOW
        .iter()
        .map(|point| {
            let position = Vector3::new(
                point.x * LENS_SCALE,
                (point.y - SIGHT_Y) * LENS_SCALE + SIGHT_Y,
                LENS_LOCAL.z,
            );
            MeshVertex::new(position.to_array(), Vector3::Z.to_array())
        })
        .collect();
    MeshSource {
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5],
    }
}

/// Keep the source U_() reflective pane present in hip fire and ADS alike.
/// Its view-dependent shader naturally reveals the reticle only when aligned.
pub(super) fn draw(scene: &mut Scene, weapon: Matrix4x4) {
    scene.translucent(
        weapon,
        Color::rgb(1.0, 1.0, 1.0),
        1.0,
        Surface::new(0.07, 0.12, 0.12, 20.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_window_is_a_real_six_sided_pane_at_lens_focal_depth() {
        let mesh = window_mesh();
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5]);
        for (vertex, source) in mesh.vertices.iter().zip(WINDOW) {
            let x = source.x * LENS_SCALE;
            let y = (source.y - SIGHT_Y) * LENS_SCALE + SIGHT_Y;
            assert!((vertex.position[0] - x).abs() < 1e-7);
            assert!((vertex.position[1] - y).abs() < 1e-7);
            assert!((vertex.position[2] - LENS_LOCAL.z).abs() < 1e-7);
            assert_eq!(vertex.normal, [0.0, 0.0, 1.0]);
        }
    }

    #[test]
    fn source_reflective_pane_is_present_in_hip_fire_and_ads() {
        let mut scene = Scene::default();
        draw(&mut scene, Matrix4x4::IDENTITY);
        assert_eq!(scene.translucent_instances.len(), 1);
        assert_eq!(scene.translucent_instances[0].tint[3], 1.0);
        assert_eq!(scene.translucent_instances[0].surface[3], 20.0);
        draw(&mut scene, Matrix4x4::IDENTITY);
        assert_eq!(scene.translucent_instances.len(), 2);
        assert_eq!(scene.count(), 2);
    }
}
