//! The source apron is a 190 × 320 m plane. Basin depth belongs to its material.

use engine::{
    math::Vector3,
    world::scene::{MeshSource, MeshVertex},
};

pub(super) const MIN: Vector3 = Vector3::new(-160.0, 0.0, -160.0);
pub(super) const MAX: Vector3 = Vector3::new(30.0, 0.0, 160.0);

pub fn mesh() -> MeshSource {
    MeshSource {
        vertices: [
            MIN.to_array(),
            [MAX.x, 0.0, MIN.z],
            [MIN.x, 0.0, MAX.z],
            MAX.to_array(),
        ]
        .map(|position| MeshVertex::new(position, [0.0, 1.0, 0.0]))
        .to_vec(),
        indices: vec![0, 2, 1, 1, 2, 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_apron_is_level_with_the_reflection_plane_and_ends_at_the_quay() {
        let apron = mesh();
        assert_eq!(apron.vertices.len(), 4);
        assert_eq!(apron.vertices[0].position, [-160.0, 0.0, -160.0]);
        assert_eq!(apron.vertices[3].position, [30.0, 0.0, 160.0]);
        for triangle in apron.indices.as_chunks::<3>().0 {
            let point =
                |index: usize| Vector3::from(apron.vertices[triangle[index] as usize].position);
            assert!((point(1) - point(0)).cross(point(2) - point(0)).y > 0.0);
        }
    }
}
