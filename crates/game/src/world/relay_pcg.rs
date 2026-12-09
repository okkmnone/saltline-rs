//! Small, physically grounded procedural control cabinets owned by relay GameObjects.
//! Geometry and materials are generated locally; there are no external assets.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

/// A port-side industrial uplink enclosure, with deterministic paint and wear.
pub struct RelayCabinet;

impl GenerateAsset for RelayCabinet {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut out = GeneratedAsset::default();
        let shell = Color::rgb(0.255, 0.328, 0.342);
        let painted = Color::rgb(0.33, 0.394, 0.408);
        let edge = Color::rgb(0.115, 0.151, 0.161);
        let steel = Color::rgb(0.25, 0.281, 0.292);
        let concrete = Color::rgb(0.233, 0.249, 0.242);
        let rubber = Color::rgb(0.056, 0.068, 0.073);
        let warning = Color::rgb(0.77, 0.55, 0.173);
        let amber = Color::rgb(0.93, 0.69, 0.284);

        // Anchor pad, folded steel plinth and bolted adjustable feet.
        out.material_box(
            Vector3::new(0.0, 0.12, 0.0),
            Vector3::new(1.28, 0.24, 1.06),
            concrete,
            Surface::CONCRETE,
        );
        out.material_box(
            Vector3::new(0.0, 0.31, 0.0),
            Vector3::new(0.74, 0.18, 0.59),
            edge,
            Surface::STEEL,
        );
        for x in [-0.48, 0.48] {
            for z in [-0.37, 0.37] {
                out.material_cylinder(
                    Vector3::new(x, 0.255, z),
                    0.047,
                    0.035,
                    steel,
                    Surface::STEEL,
                );
                out.material_cylinder(
                    Vector3::new(x, 0.29, z),
                    0.024,
                    0.045,
                    rubber,
                    Surface::RUBBER,
                );
            }
        }

        // Folded cabinet body, shallow front door and visible sealing gasket.
        out.material_box(
            Vector3::new(0.0, 1.01, 0.0),
            Vector3::new(0.70, 1.47, 0.54),
            shell,
            Surface::PAINTED_METAL,
        );
        out.material_box(
            Vector3::new(0.0, 1.02, 0.279),
            Vector3::new(0.61, 1.34, 0.032),
            rubber,
            Surface::RUBBER,
        );
        out.material_box(
            Vector3::new(0.0, 1.02, 0.305),
            Vector3::new(0.57, 1.29, 0.030),
            painted,
            Surface::PAINTED_METAL,
        );
        for x in [-0.32, 0.32] {
            out.material_box(
                Vector3::new(x, 1.02, 0.296),
                Vector3::new(0.035, 1.40, 0.068),
                edge,
                Surface::STEEL,
            );
        }
        for y in [0.32, 1.73] {
            out.material_box(
                Vector3::new(0.0, y, 0.296),
                Vector3::new(0.73, 0.042, 0.69),
                edge,
                Surface::STEEL,
            );
        }
        // Door piano hinges and a working-height latch.
        for y in [0.52, 1.04, 1.53] {
            out.material_cylinder(
                Vector3::new(-0.33, y, 0.331),
                0.034,
                0.14,
                steel,
                Surface::STEEL,
            );
        }
        out.material_cylinder(
            Vector3::new(0.217, 0.95, 0.338),
            0.053,
            0.023,
            steel,
            Surface::STEEL,
        );
        out.material_box(
            Vector3::new(0.217, 0.914, 0.355),
            Vector3::new(0.030, 0.145, 0.027),
            rubber,
            Surface::RUBBER,
        );

        // Display and instrument cluster. The panel stays readable in the
        // inexpensive debug renderer; release adds engraved control details.
        out.material_box(
            Vector3::new(0.0, 1.475, 0.339),
            Vector3::new(0.44, 0.37, 0.044),
            edge,
            Surface::STEEL,
        );
        out.material_box(
            Vector3::new(0.0, 1.505, 0.365),
            Vector3::new(0.355, 0.231, 0.015),
            rubber,
            Surface::RUBBER,
        );
        out.emissive(
            Primitive::Box,
            Vector3::new(0.0, 1.513, 0.377),
            Vector3::new(0.278, 0.116, 0.008),
            amber,
            1.15,
        );
        for x in [-0.122, -0.060, 0.0, 0.060, 0.122] {
            out.material_box(
                Vector3::new(x, 1.411, 0.381),
                Vector3::new(0.038, 0.009, 0.007),
                steel,
                Surface::STEEL,
            );
        }
        out.material_box(
            Vector3::new(0.0, 0.68, 0.335),
            Vector3::new(0.39, 0.285, 0.022),
            edge,
            Surface::STEEL,
        );
        for i in -2..=2 {
            out.material_box(
                Vector3::new(0.0, 0.68 + i as f32 * 0.040, 0.354),
                Vector3::new(0.292, 0.009, 0.010),
                steel,
                Surface::STEEL,
            );
        }

        // Armoured side conduit and pole-mounted status lamp.
        out.material_cylinder(
            Vector3::new(0.404, 0.50, 0.05),
            0.052,
            0.72,
            steel,
            Surface::STEEL,
        );
        out.material_box(
            Vector3::new(0.385, 0.33, 0.045),
            Vector3::new(0.15, 0.13, 0.17),
            edge,
            Surface::STEEL,
        );
        out.material_box(
            Vector3::new(0.0, 1.79, 0.0),
            Vector3::new(0.83, 0.082, 0.62),
            edge,
            Surface::STEEL,
        );
        out.material_cylinder(
            Vector3::new(0.0, 2.004, 0.0),
            0.047,
            0.39,
            steel,
            Surface::STEEL,
        );
        out.material_cylinder(
            Vector3::new(0.0, 2.207, 0.0),
            0.104,
            0.065,
            edge,
            Surface::STEEL,
        );
        out.emissive(
            Primitive::Sphere,
            Vector3::new(0.0, 2.255, 0.0),
            Vector3::splat(0.16),
            warning,
            1.3,
        );

        // Seeded, bounded exterior wear and high-quality fine construction detail.
        let tiny = if ctx.quality == Quality::Low { 3 } else { 7 };
        for i in 0..tiny {
            let x = ctx.f32(-0.23, 0.17);
            let y = ctx.f32(0.44, 1.19);
            let w = ctx.f32(0.025, 0.073);
            let h = ctx.f32(0.025, 0.115);
            let rust = if i % 3 == 0 {
                Color::rgb(0.27, 0.16, 0.102)
            } else {
                Color::rgb(0.18, 0.207, 0.211)
            };
            out.material_box(
                Vector3::new(x, y, 0.327),
                Vector3::new(w, h, 0.007),
                rust,
                Surface::PAINTED_METAL,
            );
        }
        if ctx.quality != Quality::Low {
            // Panel rivets, UV-resistant ID badge, auxiliary wiring and rain hood.
            for x in [-0.269, 0.269] {
                for y in [0.386, 0.82, 1.275, 1.643] {
                    out.material_cylinder(
                        Vector3::new(x, y, 0.341),
                        0.012,
                        0.022,
                        steel,
                        Surface::STEEL,
                    );
                }
            }
            out.material_box(
                Vector3::new(-0.102, 1.202, 0.34),
                Vector3::new(0.19, 0.065, 0.011),
                warning,
                Surface::PAINTED_METAL,
            );
            out.material_box(
                Vector3::new(-0.102, 1.202, 0.350),
                Vector3::new(0.106, 0.013, 0.008),
                rubber,
                Surface::RUBBER,
            );
            out.add_surface(
                Primitive::Cylinder,
                Vector3::new(0.402, 0.84, 0.012),
                Vector3::new(0.065, 0.38, 0.065),
                Quaternion::IDENTITY,
                steel,
                Surface::STEEL,
            );
            out.material_box(
                Vector3::new(0.0, 1.808, 0.105),
                Vector3::new(0.78, 0.030, 0.55),
                painted,
                Surface::PAINTED_METAL,
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;

    #[test]
    fn cabinet_is_seeded_and_has_budgeted_visual_fidelity() {
        let fast = generate(&RelayCabinet, 71, Quality::Low);
        let repeat = generate(&RelayCabinet, 71, Quality::Low);
        let release = generate(&RelayCabinet, 71, Quality::High);
        assert_eq!(fast.len(), repeat.len());
        assert_eq!(fast.parts[0].transform, repeat.parts[0].transform);
        for (a, b) in fast.parts.iter().zip(&repeat.parts) {
            assert_eq!(a.transform, b.transform);
            assert_eq!(a.surface, b.surface);
            assert_eq!(a.emissive, b.emissive);
        }
        assert!(
            fast.len() >= 38 && fast.len() < 65,
            "cheap detailed objective: {}",
            fast.len()
        );
        assert!(release.len() > fast.len() && release.len() < 90);
        assert!(fast.parts.iter().any(|p| p.surface == Surface::CONCRETE));
        assert!(
            fast.parts
                .iter()
                .any(|p| p.surface == Surface::PAINTED_METAL)
        );
        assert!(fast.parts.iter().any(|p| p.surface == Surface::STEEL));
        assert!(fast.parts.iter().any(|p| p.emissive > 0.0));
    }
}
