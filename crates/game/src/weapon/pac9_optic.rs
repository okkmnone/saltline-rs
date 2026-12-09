//! Open, source-proportioned PAC-9 reflex optic built from existing primitives.
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Quaternion, Vector2, Vector3},
    world::scene::{Color, Primitive},
};

use super::pac9_materials as mat;

pub(super) const SIGHT_Y: f32 = 0.069;
pub(super) const WINDOW_FRONT_Z: f32 = -0.034;
pub(super) const WINDOW_REAR_Z: f32 = -0.008;
pub(super) const OUTER_FRONT_Z: f32 = -0.038;
pub(super) const OUTER_REAR_Z: f32 = -0.029;

/// Browser viewmodel `H` optic housing perimeter in local X/Y coordinates.
pub(super) const HOUSING: [Vector2; 6] = [
    Vector2::new(-0.0192, 0.0525),
    Vector2::new(0.0192, 0.0525),
    Vector2::new(0.0192, 0.0788),
    Vector2::new(0.0138, 0.0842),
    Vector2::new(-0.0138, 0.0842),
    Vector2::new(-0.0192, 0.0788),
];

/// Browser `mi.window`: central air gap remains open, not black-filled.
pub(super) const WINDOW: [Vector2; 6] = [
    Vector2::new(-0.0160, 0.0570),
    Vector2::new(0.0160, 0.0570),
    Vector2::new(0.0160, 0.0772),
    Vector2::new(0.0122, 0.0810),
    Vector2::new(-0.0122, 0.0810),
    Vector2::new(-0.0160, 0.0772),
];

/// Browser w_() outer 12-point bezel, with its open lower mounting gap.
pub(super) const OUTER_HOUSING: [Vector2; 12] = [
    Vector2::new(-0.0204, 0.0600),
    Vector2::new(-0.0204, 0.0792),
    Vector2::new(-0.0143, 0.0854),
    Vector2::new(0.0143, 0.0854),
    Vector2::new(0.0204, 0.0792),
    Vector2::new(0.0204, 0.0600),
    Vector2::new(0.0193, 0.0600),
    Vector2::new(0.0193, 0.0788),
    Vector2::new(0.0138, 0.0843),
    Vector2::new(-0.0138, 0.0843),
    Vector2::new(-0.0193, 0.0788),
    Vector2::new(-0.0193, 0.0600),
];

const ANODIZED_TINT: Color = mat::ANODIZED_TINT;

/// Build the source H/O bezel pair, mounting block and phosphate fasteners.
/// The physical glass pane is supplied separately to the translucent mesh pass.
pub(super) fn build(model: &mut GeneratedAsset, _quality: Quality) {
    model.material_box(
        Vector3::new(0.0, 0.048, -0.021),
        Vector3::new(0.030, 0.0092, 0.040),
        ANODIZED_TINT,
        mat::METAL_FINISH,
    );
    model.add_surface(
        Primitive::CustomG,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        ANODIZED_TINT,
        mat::METAL_FINISH,
    );
    // Browser Rt(.0045,.0085,.034,.001,-.0162,.0452,-.021) mounting block.
    model.material_box(
        Vector3::new(-0.0162, 0.0452, -0.021),
        Vector3::new(0.0045, 0.0085, 0.034),
        ANODIZED_TINT,
        mat::METAL_FINISH,
    );

    // All eight phosphate Fi() pins are now included in CustomS, along
    // with the original optic side dial, so they are not drawn twice.

    // Browser f[] plain-material lens-side tabs and lower window retainer.
    for z in [0.0165, 0.0245] {
        model.material_box(
            Vector3::new(-0.0196, 0.064, -z),
            Vector3::new(0.0022, 0.0055, 0.0055),
            mat::PLAIN,
            mat::PLAIN_FINISH,
        );
    }
    model.material_box(
        Vector3::new(0.0, 0.058, -0.0115),
        Vector3::new(0.009, 0.0026, 0.006),
        mat::PLAIN_DARK,
        mat::PLAIN_FINISH,
    );
    model.material_box(
        Vector3::new(0.009, 0.0855, -0.014),
        Vector3::new(0.0012, 0.0002, 0.0044),
        mat::PLAIN_DARK,
        mat::PLAIN_FINISH,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_optic_has_chamfered_six_side_window_and_clear_center() {
        assert_eq!(WINDOW.len(), 6);
        assert_eq!(WINDOW[0], Vector2::new(-0.016, 0.057));
        assert_eq!(WINDOW[3], Vector2::new(0.0122, 0.081));
        assert!(HOUSING[3].y > WINDOW[3].y);
        assert!(HOUSING[3].x > WINDOW[3].x);

        for quality in [Quality::Low, Quality::Medium, Quality::High] {
            let mut model = GeneratedAsset::default();
            build(&mut model, quality);
            assert_eq!(model.len(), 7);
            assert_eq!(model.parts[1].shape, Primitive::CustomG);
            assert!(model.parts.iter().all(|part| part.transform.is_finite()));
            let center = Vector2::new(0.0, 0.070);
            assert!(
                model
                    .parts
                    .iter()
                    .filter(|part| part.shape == Primitive::Box)
                    .all(|part| {
                        let (scale, rotation, position) =
                            part.transform.to_scale_rotation_translation();
                        let local = rotation.inverse()
                            * (Vector3::new(center.x, center.y, position.z) - position);
                        !(local.x.abs() < scale.x * 0.5
                            && local.y.abs() < scale.y * 0.5
                            && (position.z - WINDOW_FRONT_Z).abs() < 0.01)
                    }),
                "no opaque box may cover the middle of the sight window",
            );
        }
    }

    #[test]
    fn source_optic_keeps_the_plain_side_tabs_and_lens_retainer() {
        let mut model = GeneratedAsset::default();
        build(&mut model, Quality::High);
        let plain = model
            .parts
            .iter()
            .filter(|part| part.surface == mat::PLAIN_FINISH)
            .collect::<Vec<_>>();
        assert_eq!(plain.len(), 4);
        for (center, size) in [
            (
                Vector3::new(-0.0196, 0.064, -0.0165),
                Vector3::new(0.0022, 0.0055, 0.0055),
            ),
            (
                Vector3::new(-0.0196, 0.064, -0.0245),
                Vector3::new(0.0022, 0.0055, 0.0055),
            ),
            (
                Vector3::new(0.0, 0.058, -0.0115),
                Vector3::new(0.009, 0.0026, 0.006),
            ),
            (
                Vector3::new(0.009, 0.0855, -0.014),
                Vector3::new(0.0012, 0.0002, 0.0044),
            ),
        ] {
            assert!(plain.iter().any(|part| {
                let (actual_size, _, actual_center) =
                    part.transform.to_scale_rotation_translation();
                (actual_center - center).length() < 1e-6
                    && (actual_size - size).length() < 1e-6
                    && (part.color.0 == mat::PLAIN.0 || part.color.0 == mat::PLAIN_DARK.0)
            }));
        }
    }

    #[test]
    fn source_optic_mount_and_eight_fasteners_use_their_correct_material_group() {
        let mut model = GeneratedAsset::default();
        build(&mut model, Quality::High);
        assert_eq!(
            model
                .parts
                .iter()
                .filter(|part| part.shape == Primitive::Cylinder)
                .count(),
            0,
            "source phosphate Fi() pins must not be duplicated as generic cylinders"
        );
        let phosphate = super::super::pac9_hardware::phosphate_hardware();
        for center in [
            Vector3::new(-0.020, 0.0452, -0.009),
            Vector3::new(0.016, 0.0452, -0.009),
            Vector3::new(-0.020, 0.0452, -0.033),
            Vector3::new(0.016, 0.0452, -0.033),
            Vector3::new(-0.0195, 0.0555, -0.012),
            Vector3::new(0.0195, 0.0555, -0.012),
            Vector3::new(-0.0195, 0.0555, -0.030),
            Vector3::new(0.0195, 0.0555, -0.030),
        ] {
            assert!(
                phosphate.vertices.iter().any(|vertex| {
                    (Vector3::from_array(vertex.position) - center).length() < 0.0045
                }),
                "source phosphate optic pin missing at {center:?}"
            );
        }
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains("r.push(Rt(.0045,.0085,.034,.001,-.0162,.0452,.021,i,p))"));
        assert!(source.contains("for(let F of[.009,.033])a.push(Fi(.004,.0042,-.02,.0452,F,t,6))"));
        assert!(source.contains("a.push(Fi(.003,.0022,.016,.0452,F,t,10))"));
        assert!(source.contains(
            "for(let F of[.012,.03])for(let X of[-1,1])a.push(Fi(.0016,.0012,X*.0195,.0555,F,t,8))"
        ));
    }

    #[test]
    fn optic_perimeter_is_represented_by_actual_indexed_geometry() {
        let mesh = super::super::pac9_mesh::optic();
        for corner in HOUSING {
            assert!(
                mesh.vertices.iter().any(|point| {
                    (point.position[0] - corner.x).abs() < 0.0001
                        && (point.position[1] - corner.y).abs() < 0.0001
                        && (point.position[2] - WINDOW_FRONT_Z - 0.001).abs() < 0.0001
                }),
                "source H housing corner missing from real mesh"
            );
        }
        for corner in OUTER_HOUSING {
            assert!(
                mesh.vertices.iter().any(|point| {
                    (point.position[0] - corner.x).abs() < 0.0001
                        && (point.position[1] - corner.y).abs() < 0.0001
                        && (point.position[2] - OUTER_FRONT_Z - 0.0003).abs() < 0.0001
                }),
                "source O outer-bezel corner missing from real mesh"
            );
        }
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains("let O=[[-.0204,.06],[-.0204,.0792],[-.0143,.0854]"));
        assert!(source.contains("r.push(qo(O,.029,.038,3e-4,i,p))"));
    }

    #[test]
    fn optic_matte_liner_and_glass_seat_leave_an_open_aperture() {
        let mut mesh = engine::world::scene::MeshSource {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        super::super::pac9_mesh::append_optic_liner(&mut mesh);
        for depth in [-0.0342, -0.0078, -0.0318, -0.0304] {
            assert!(
                mesh.vertices
                    .iter()
                    .any(|vertex| (vertex.position[2] - depth).abs() < 1e-6)
            );
        }
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let point = |index: u16| {
                let [x, y, _] = mesh.vertices[usize::from(index)].position;
                Vector2::new(x, y - SIGHT_Y)
            };
            let a = point(triangle[0]);
            let b = point(triangle[1]);
            let c = point(triangle[2]);
            if (b - a).perp_dot(c - a).abs() > 1e-9 {
                let signs = [a.perp_dot(b), b.perp_dot(c), c.perp_dot(a)];
                assert!(signs.iter().any(|s| *s < 0.0) && signs.iter().any(|s| *s > 0.0));
            }
        }
    }
}
