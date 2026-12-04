//! Source-profiled PAC-9 receiver shell; hardware is merged by source material.
use super::pac9_materials as mat;
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::Primitive,
};

pub(super) fn build(model: &mut GeneratedAsset, _quality: Quality) {
    // CustomF is the two browser xr() side shells, their actual apertures,
    // the anodized stock tube, ejection cover and receiver-side rails.
    model.add_surface(
        Primitive::CustomF,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        mat::ANODIZED_TINT,
        mat::METAL_FINISH,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECEIVER_HALF_WIDTH: f32 = 0.0205 * 0.86;

    #[test]
    fn source_receiver_is_one_squeezed_xr_mesh_with_anodized_stock_and_side_hardware() {
        assert!((RECEIVER_HALF_WIDTH - 0.01763).abs() < 1e-7);
        let mut built = GeneratedAsset::default();
        build(&mut built, Quality::High);
        assert_eq!(built.parts.len(), 1);
        assert_eq!(built.parts[0].shape, Primitive::CustomF);
        assert_eq!(built.parts[0].transform, Matrix4x4::IDENTITY);
        assert_eq!(built.parts[0].surface, mat::METAL_FINISH);

        let mesh = super::super::pac9_mesh::receiver();
        assert!(
            mesh.vertices
                .iter()
                .any(|v| { (v.position[0] - RECEIVER_HALF_WIDTH).abs() < 1e-6 })
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|v| { (v.position[0] + RECEIVER_HALF_WIDTH).abs() < 1e-6 })
        );
        assert!(mesh.vertices.iter().any(|v| {
            (v.position[2] - 0.1205).abs() < 1e-5 && (v.position[1].abs() - 0.0195).abs() < 1e-5
        }));
        assert!(mesh.indices.len().is_multiple_of(3));
        assert!(
            mesh.indices
                .iter()
                .all(|&index| usize::from(index) < mesh.vertices.len())
        );
        assert!(mesh.vertices.iter().all(|v| {
            Vector3::from_array(v.position).is_finite() && Vector3::from_array(v.normal).is_finite()
        }));
    }

    #[test]
    fn source_receiver_shells_keep_both_rounded_apertures_open() {
        let mesh = super::super::pac9_mesh::receiver_shells();
        let service_inside = |u: f32, y: f32| {
            let nearest = Vector3::new(u.clamp(-0.009, 0.057), y.clamp(-0.007, 0.009), 0.0);
            Vector3::new(u, y, 0.0).distance(nearest) < 0.003 - 1e-6
        };
        let bolt_inside = |u: f32, y: f32| {
            let nearest_u = u.clamp(-0.02025, 0.08425);
            Vector3::new(u - nearest_u, y - 0.007, 0.0).length() < 0.00375 - 1e-6
        };
        let positive_service_open = mesh.vertices.iter().all(|vertex| {
            let [x, y, z] = vertex.position;
            !(x > RECEIVER_HALF_WIDTH - 1e-6 && service_inside(-z, y))
        });
        let negative_bolt_open = mesh.vertices.iter().all(|vertex| {
            let [x, y, z] = vertex.position;
            !(x < -RECEIVER_HALF_WIDTH + 1e-6 && bolt_inside(-z, y))
        });
        assert!(
            positive_service_open,
            "positive-X source fC() aperture must remain open"
        );
        assert!(
            negative_bolt_open,
            "negative-X source Dv() slot must remain open"
        );
    }
}
