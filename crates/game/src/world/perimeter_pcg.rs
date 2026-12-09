//! Source-positioned gate-control booth, window glazing, barrier mast and
//! maintenance details. This replaces the anonymous solid cube that stood at
//! the wrong world coordinates in the north-west gate approach.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub const SOURCE_BOOTH: Vector3 = Vector3::new(-35.2, 0.0, 0.35);
pub const SOURCE_ARM: Vector3 = Vector3::new(-36.3, 0.0, 5.0);
const PAINT: Color = Color::rgb(0.56, 0.59, 0.57);
const STEEL: Color = Color::rgb(0.21, 0.26, 0.28);
const GLASS: Color = Color::rgb(0.16, 0.23, 0.26);
const DARK: Color = Color::rgb(0.065, 0.075, 0.082);
const WARM: Color = Color::rgb(0.85, 0.55, 0.20);

pub struct GateControl;

fn panel(g: &mut GeneratedAsset, center: Vector3, size: Vector3, color: Color, surface: Surface) {
    g.material_box(center, size, color, surface);
}

fn rod(asset: &mut GeneratedAsset, a: Vector3, b: Vector3, radius: f32) {
    let d = b - a;
    if d.length_squared() < 1e-10 {
        return;
    }
    asset.add_surface(
        Primitive::Cylinder,
        (a + b) * 0.5,
        Vector3::new(radius * 2.0, d.length(), radius * 2.0),
        Quaternion::from_rotation_arc(Vector3::Y, d.normalize()),
        Color::rgb(1.0, 1.0, 1.0),
        Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0),
    );
}

/// Source fR() panel runs (start/end in XZ), including the gate opening.
pub(super) const FENCE_RUNS: [([f32; 2], [f32; 2]); 4] = [
    ([-38., -30.], [30., -30.]),
    ([-38., 28.], [30., 28.]),
    ([-38., -30.], [-38., 2.]),
    ([-38., 8.], [-38., 28.]),
];

/// Source A3(): round posts, concrete feet, rails, inclined security wires
/// and an open diamond lattice. The source alpha texture is represented by
/// thin geometry here so shadows and openings do not become opaque cubes.
pub(super) fn fence_panel(last: bool) -> GeneratedAsset {
    let mut a = GeneratedAsset::default();
    for x in if last { vec![-1.5, 1.5] } else { vec![-1.5] } {
        panel(
            &mut a,
            Vector3::new(x, 0.035, 0.0),
            Vector3::new(0.32, 0.09, 0.32),
            Color::rgb(0.45, 0.45, 0.43),
            Surface::DEFAULT,
        );
        rod(
            &mut a,
            Vector3::new(x, 0.04, 0.0),
            Vector3::new(x, 2.06, 0.0),
            0.03,
        );
        rod(
            &mut a,
            Vector3::new(x, 2.02, 0.0),
            Vector3::new(x, 2.38, -0.36),
            0.019,
        );
        for y in [0.086, 0.20, 1.05, 1.90, 2.03] {
            rod(
                &mut a,
                Vector3::new(x, y - 0.015, 0.0),
                Vector3::new(x, y + 0.015, 0.0),
                if y < 0.1 { 0.05 } else { 0.034 },
            );
        }
    }
    for (y, z, r) in [
        (2.0, 0.036, 0.021),
        (0.09, 0.012, 0.0035),
        (1.02, 0.012, 0.0035),
    ] {
        rod(&mut a, Vector3::new(-1.5, y, z), Vector3::new(1.5, y, z), r);
    }
    a.add_surface(
        Primitive::CustomAD,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        Color::rgb(1.0, 1.0, 1.0),
        Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0),
    );
    for d in [0.3, 0.63, 0.96] {
        rod(
            &mut a,
            Vector3::new(-1.5, 2.02 + d * 0.36, -d * 0.36),
            Vector3::new(1.5, 2.02 + d * 0.36, -d * 0.36),
            0.0032,
        );
    }
    a
}

/// One indexed open chain-link panel, shared by all perimeter instances.
pub(super) fn fence_lattice_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for sign in [-1.0_f32, 1.0] {
        for k in -14..=23 {
            let base = k as f32 * 0.14 - 1.46;
            let a0 = 0.06 + (-1.46 - base) / sign;
            let a1 = 0.06 + (1.46 - base) / sign;
            let y0 = 0.06_f32.max(a0.min(a1));
            let y1 = 1.99_f32.min(a0.max(a1));
            if y1 <= y0 {
                continue;
            }
            let a = Vector3::new(base + sign * (y0 - 0.06), y0, 0.012 + sign * 0.002);
            let b = Vector3::new(base + sign * (y1 - 0.06), y1, 0.012 + sign * 0.002);
            let side = (b - a).normalize().cross(Vector3::Z);
            let start = mesh.vertices.len() as u16;
            for p in [a, b] {
                for k in 0..4 {
                    let ang = (k as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
                    let n = Vector3::Z * ang.cos() + side * ang.sin();
                    mesh.vertices
                        .push(MeshVertex::new((p + n * 0.0017).to_array(), n.to_array()));
                }
            }
            for k in 0..4_u16 {
                let a = start + k;
                let b = start + (k + 1) % 4;
                let c = a + 4;
                let d = b + 4;
                mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
    }
    mesh
}

pub(super) struct GuardBooth;
pub(super) struct GateArm;

impl GenerateAsset for GuardBooth {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut model = GeneratedAsset::default();
        let a = |p: Vector3| p;
        // Source prefab R3 uses 2.6m x 2.2m x 2.54m, pale dirty steel.
        panel(
            &mut model,
            a(Vector3::new(0.0, 0.06, 0.0)),
            Vector3::new(2.60, 0.12, 2.20),
            STEEL,
            Surface::STEEL,
        );
        for sx in [-1.255_f32, 1.255] {
            for sz in [-1.055_f32, 1.055] {
                panel(
                    &mut model,
                    a(Vector3::new(sx, 1.27, sz)),
                    Vector3::new(0.09, 2.30, 0.09),
                    PAINT,
                    Surface::PAINTED_METAL,
                );
            }
        }
        // Side and front window bands; solid walls only beneath the sills
        // and in the top spandrel. The previous cuboid covered all glass.
        for face in [-1.07_f32, 1.07] {
            panel(
                &mut model,
                a(Vector3::new(0.0, 0.49, face)),
                Vector3::new(2.42, 0.74, 0.054),
                PAINT,
                Surface::PAINTED_METAL,
            );
            panel(
                &mut model,
                a(Vector3::new(0.0, 1.55, face)),
                Vector3::new(2.35, 1.04, 0.014),
                GLASS,
                Surface::OPTIC,
            );
            panel(
                &mut model,
                a(Vector3::new(0.0, 2.26, face)),
                Vector3::new(2.43, 0.32, 0.065),
                PAINT,
                Surface::PAINTED_METAL,
            );
            for x in [-0.50_f32, 0.50] {
                panel(
                    &mut model,
                    a(Vector3::new(x, 1.57, face + face.signum() * 0.012)),
                    Vector3::new(0.032, 1.04, 0.061),
                    PAINT,
                    Surface::PAINTED_METAL,
                );
            }
            panel(
                &mut model,
                a(Vector3::new(0.0, 1.02, face + face.signum() * 0.014)),
                Vector3::new(2.38, 0.058, 0.069),
                STEEL,
                Surface::STEEL,
            );
        }
        for face in [-1.27_f32, 1.27] {
            panel(
                &mut model,
                a(Vector3::new(face, 0.51, 0.0)),
                Vector3::new(0.055, 0.77, 2.03),
                PAINT,
                Surface::PAINTED_METAL,
            );
            panel(
                &mut model,
                a(Vector3::new(face, 1.55, 0.0)),
                Vector3::new(0.018, 1.03, 2.02),
                GLASS,
                Surface::OPTIC,
            );
            panel(
                &mut model,
                a(Vector3::new(face, 2.25, 0.0)),
                Vector3::new(0.055, 0.32, 2.03),
                PAINT,
                Surface::PAINTED_METAL,
            );
            panel(
                &mut model,
                a(Vector3::new(face + face.signum() * 0.015, 1.55, 0.0)),
                Vector3::new(0.063, 1.04, 0.058),
                STEEL,
                Surface::STEEL,
            );
        }
        // Entry door on positive-z side, with its own inset pane and handle.
        panel(
            &mut model,
            a(Vector3::new(0.71, 1.0, 1.111)),
            Vector3::new(0.83, 1.82, 0.042),
            PAINT,
            Surface::PAINTED_METAL,
        );
        panel(
            &mut model,
            a(Vector3::new(0.71, 1.52, 1.141)),
            Vector3::new(0.56, 0.82, 0.009),
            GLASS,
            Surface::OPTIC,
        );
        panel(
            &mut model,
            a(Vector3::new(0.40, 1.03, 1.160)),
            Vector3::new(0.028, 0.12, 0.052),
            STEEL,
            Surface::STEEL,
        );

        // Low overhang, flange and box gutter make the silhouette distinct
        // from an oversized cube with a flat black cap.
        panel(
            &mut model,
            a(Vector3::new(0.0, 2.47, 0.0)),
            Vector3::new(2.96, 0.11, 2.60),
            PAINT,
            Surface::PAINTED_METAL,
        );
        panel(
            &mut model,
            a(Vector3::new(0.0, 2.54, 0.0)),
            Vector3::new(2.91, 0.034, 2.55),
            DARK,
            Surface::RUBBER,
        );
        for z in [-1.31_f32, 1.31] {
            panel(
                &mut model,
                a(Vector3::new(0.0, 2.43, z)),
                Vector3::new(2.96, 0.08, 0.062),
                STEEL,
                Surface::STEEL,
            );
        }

        // The reference includes a worked-in control room behind the windows:
        // desk, console screen, stools and external electrical meter.
        panel(
            &mut model,
            a(Vector3::new(-0.74, 0.75, 0.0)),
            Vector3::new(0.63, 0.055, 1.75),
            Color::rgb(0.34, 0.23, 0.15),
            Surface::new(0.86, 0.02, 0.20, 15.0),
        );
        for zz in [-0.78_f32, 0.78] {
            panel(
                &mut model,
                a(Vector3::new(-0.75, 0.40, zz)),
                Vector3::new(0.10, 0.7, 0.08),
                STEEL,
                Surface::STEEL,
            );
        }
        panel(
            &mut model,
            a(Vector3::new(-0.99, 1.02, -0.33)),
            Vector3::new(0.10, 0.43, 0.47),
            DARK,
            Surface::RUBBER,
        );
        model.emissive(
            Primitive::Box,
            a(Vector3::new(-0.93, 1.03, -0.33)),
            Vector3::new(0.025, 0.29, 0.34),
            Color::rgb(0.22, 0.47, 0.63),
            1.0,
        );
        panel(
            &mut model,
            a(Vector3::new(-0.99, 0.58, -0.38)),
            Vector3::new(0.23, 0.12, 0.32),
            DARK,
            Surface::RUBBER,
        );
        panel(
            &mut model,
            a(Vector3::new(-1.43, 0.74, -0.20)),
            Vector3::new(0.27, 0.52, 0.70),
            PAINT,
            Surface::PAINTED_METAL,
        );
        model.emissive(
            Primitive::Box,
            a(Vector3::new(0.58, 2.22, 1.32)),
            Vector3::new(0.19, 0.050, 0.10),
            WARM,
            2.4,
        );
        if ctx.quality != Quality::Low {
            for zz in [-1.0_f32, 1.0] {
                // Gutter downpipe from overhang, external gate signal cables.
                model.beam(
                    a(Vector3::new(-1.36, 2.38, zz)),
                    a(Vector3::new(-1.36, 0.13, zz)),
                    0.034,
                    STEEL,
                );
            }
        }
        model
    }
}

impl GenerateAsset for GateArm {
    fn generate(&self, _ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut gate = GeneratedAsset::default();
        let u = -2.31;
        panel(
            &mut gate,
            Vector3::new(u, 0.03, 0.0),
            Vector3::new(0.5, 0.06, 0.46),
            Color::rgb(0.45, 0.45, 0.43),
            Surface::DEFAULT,
        );
        panel(
            &mut gate,
            Vector3::new(u, 0.56, 0.0),
            Vector3::new(0.36, 1.0, 0.3),
            Color::rgb(0.8, 0.43, 0.16),
            Surface::PAINTED_METAL,
        );
        panel(
            &mut gate,
            Vector3::new(u, 1.075, 0.0),
            Vector3::new(0.4, 0.04, 0.34),
            DARK,
            Surface::STEEL,
        );
        rod(
            &mut gate,
            Vector3::new(u, 0.92, -0.18),
            Vector3::new(u, 0.92, 0.18),
            0.075,
        );
        for side in [-1.0, 1.0] {
            panel(
                &mut gate,
                Vector3::new(u + 0.05, 0.92, side * 0.175),
                Vector3::new(0.62, 0.11, 0.012),
                DARK,
                Surface::STEEL,
            );
        }
        for i in 0..9 {
            let width = 4.62 / 9.0;
            panel(
                &mut gate,
                Vector3::new(u + 0.12 + width * (i as f32 + 0.5), 0.92, 0.0),
                Vector3::new(width + 0.001, 0.10 - i as f32 * 0.003, 0.05),
                if i % 2 == 0 {
                    Color::srgb_hex(0xb52a24)
                } else {
                    Color::srgb_hex(0xdedbd0)
                },
                Surface::PAINTED_METAL,
            );
        }
        panel(
            &mut gate,
            Vector3::new(u + 4.752, 0.92, 0.0),
            Vector3::new(0.03, 0.11, 0.06),
            DARK,
            Surface::STEEL,
        );
        let end = 2.4;
        panel(
            &mut gate,
            Vector3::new(end, 0.025, 0.0),
            Vector3::new(0.3, 0.05, 0.3),
            Color::rgb(0.45, 0.45, 0.43),
            Surface::DEFAULT,
        );
        gate.add_surface(
            Primitive::Cylinder,
            Vector3::new(end, 0.45, 0.0),
            Vector3::new(0.08, 0.8, 0.08),
            Quaternion::IDENTITY,
            Color::srgb_hex(0xe0a927),
            Surface::PAINTED_METAL,
        );
        for side in [-1.0, 1.0] {
            panel(
                &mut gate,
                Vector3::new(end, 0.93, side * 0.073),
                Vector3::new(0.14, 0.14, 0.014),
                Color::srgb_hex(0xe0a927),
                Surface::PAINTED_METAL,
            );
        }
        gate
    }
}

impl GenerateAsset for GateControl {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut model = GeneratedAsset::default();
        model.append(
            &GuardBooth.generate(ctx),
            Matrix4x4::from_translation(SOURCE_BOOTH),
        );
        model.append(
            &GateArm.generate(ctx),
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2),
                SOURCE_ARM,
            ),
        );
        model
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    #[test]
    fn source_booth_is_glazed_furnished_and_not_a_solid_cube() {
        let low = generate(&GateControl, 1, Quality::Low);
        assert!(low.len() > 30 && low.len() < 190);
        assert!(low.parts.iter().any(|p| p.surface == Surface::OPTIC));
        assert!(low.parts.iter().any(|p| p.emissive > 1.0));
        assert!(low.parts.iter().any(|p| {
            let pos = p.transform.w_axis.truncate();
            (pos.x - SOURCE_BOOTH.x).abs() < 0.1 && pos.y > 2.4 && pos.y < 2.6
        }));
        assert!(low.parts.iter().any(|p| {
            let pos = p.transform.w_axis.truncate();
            (pos.x - SOURCE_ARM.x).abs() < 0.2
                && (pos.z - (SOURCE_ARM.z - 2.4)).abs() < 0.3
                && pos.y > 0.8
                && pos.y < 1.2
        }));
    }
}
