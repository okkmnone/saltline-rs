//! Browser ab() triangular gable skins, in world metres.
use engine::{
    math::Vector3,
    world::scene::{MeshSource, MeshVertex},
};

/// Exact source ridge and eave boundaries; fan aperture remains a separate gap.
pub fn mesh() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for (x, direction) in [(-16.0, -1.0), (12.0, 1.0)] {
        for (offset, normal) in [
            (if direction > 0.0 { 0.02 } else { -0.06 }, Vector3::X),
            (if direction > 0.0 { -0.13 } else { 0.1 }, -Vector3::X),
        ] {
            let mut points = [
                Vector3::new(x + offset, 6.98, -10.95),
                Vector3::new(x + offset, 9.5, -19.5),
                Vector3::new(x + offset, 6.98, -28.05),
            ];
            if (points[1] - points[0])
                .cross(points[2] - points[0])
                .dot(normal)
                < 0.0
            {
                points.swap(1, 2);
            }
            let first = u16::try_from(mesh.vertices.len()).expect("gable vertex capacity");
            mesh.vertices
                .extend(points.map(|p| MeshVertex::new(p.to_array(), normal.to_array())));
            mesh.indices.extend([first, first + 1, first + 2]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_gables_have_exact_ridge_eaves_and_outward_winding() {
        let mesh = mesh();
        assert_eq!(mesh.indices.len(), 12);
        for triangle in mesh.vertices.as_chunks::<3>().0 {
            let p: [Vector3; 3] =
                std::array::from_fn(|i| Vector3::from_array(triangle[i].position));
            assert!(
                (p[1] - p[0])
                    .cross(p[2] - p[0])
                    .dot(Vector3::from_array(triangle[0].normal))
                    > 0.0
            );
            assert_eq!(p.iter().filter(|v| v.y == 9.5 && v.z == -19.5).count(), 1);
            assert_eq!(p.iter().filter(|v| v.y == 6.98).count(), 2);
        }
    }
}
