//! Deterministic port-side structural hardware, authored as native PCG prefabs.
//! Crane rigs and quay fittings are GameObject-owned visuals; physics stays static.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

use super::source_materials::PAINT_GREY_ID;

const FRAME: Color = Color::rgb(0.82, 0.95, 1.12);
const FRAME_SURFACE: Surface = Surface::source_material(PAINT_GREY_ID, 1.0);
const FADED: Color = Color::rgb(0.16, 0.19, 0.23);
const STEEL: Color = Color::rgb(0.29, 0.337, 0.349);
const DARK: Color = Color::rgb(0.085, 0.110, 0.119);
const YELLOW: Color = Color::rgb(0.78, 0.572, 0.213);
const RUST: Color = Color::rgb(0.38, 0.234, 0.139);

fn member(
    model: &mut GeneratedAsset,
    start: Vector3,
    end: Vector3,
    width: f32,
    tint: Color,
    surface: Surface,
) {
    let span = end - start;
    let length = span.length();
    if length > 1e-4 {
        model.add_surface(
            Primitive::Cylinder,
            (start + end) * 0.5,
            Vector3::new(width, length, width),
            Quaternion::from_rotation_arc(Vector3::Y, span / length),
            tint,
            surface,
        );
    }
}

/// Source port gantry with its paired box girders, raked mast and hanging load.
///
/// The main structure is deliberately sparse in Debug while high quality
/// adds ladder rungs, rail hardware and more truss diagonals.
pub struct GantryCrane {
    pub scale: f32,
}

impl GantryCrane {
    fn girder(&self, scene: &mut GeneratedAsset, low: [f32; 3], high: [f32; 3]) {
        let low = Vector3::from(low) * self.scale;
        let high = Vector3::from(high) * self.scale;
        scene.material_box((low + high) * 0.5, high - low, FRAME, FRAME_SURFACE);
    }

    fn brace(&self, scene: &mut GeneratedAsset, from: [f32; 3], to: [f32; 3], section: f32) {
        let from = Vector3::from(from) * self.scale;
        let to = Vector3::from(to) * self.scale;
        let span = to - from;
        scene.add_surface(
            Primitive::Box,
            (from + to) * 0.5,
            Vector3::new(section * self.scale, span.length(), section * self.scale),
            Quaternion::from_rotation_arc(Vector3::Y, span.normalize()),
            FRAME,
            FRAME_SURFACE,
        );
    }

    fn portal(&self, scene: &mut GeneratedAsset) {
        let s = self.scale;
        let joints = [3.6, 7.6, 11.2, 12.5, 13.5, 17.2, 20.6, 23.8];
        for x in [-5.0_f32, 5.0] {
            for z in [-5.4_f32, 5.4] {
                for (index, joint) in joints.windows(2).enumerate() {
                    self.girder(
                        scene,
                        [x - 0.6, joint[0], z - 0.6],
                        [x + 0.6, joint[1], z + 0.6],
                    );
                    if [0, 1, 5].contains(&index) {
                        self.girder(
                            scene,
                            [x - 0.64, joint[0] - 0.05, z - 0.64],
                            [x + 0.64, joint[0] + 0.05, z + 0.64],
                        );
                    }
                }
                scene.material_box(
                    Vector3::new(x, 2.6, z) * s,
                    Vector3::new(1.2, 2.0, 1.2) * s,
                    YELLOW,
                    Surface::source_material(20, 1.0),
                );
                self.girder(scene, [x - 0.34, 0.9, z - 1.8], [x + 0.34, 1.42, z + 1.8]);
                self.girder(scene, [x - 0.54, 1.42, z - 0.54], [x + 0.54, 1.6, z + 0.54]);
                for bogie in [-1.12, 1.12] {
                    scene.material_box(
                        Vector3::new(x, 0.60, z + bogie) * s,
                        Vector3::new(0.60, 0.48, 1.96) * s,
                        YELLOW,
                        Surface::PAINTED_METAL,
                    );
                    for wheel in [-0.56, 0.56] {
                        scene.add_surface(
                            Primitive::Cylinder,
                            Vector3::new(x, 0.33, z + bogie + wheel) * s,
                            Vector3::new(0.66, 0.14, 0.66) * s,
                            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                            DARK,
                            Surface::STEEL,
                        );
                    }
                }
                self.brace(
                    scene,
                    [x, 9.6, z - z.signum() * 0.5],
                    [x, 12.6, z - z.signum() * 3.4],
                    0.4,
                );
            }
            for (bottom, top) in [(3.6, 4.6), (12.5, 13.5), (22.8, 23.8)] {
                self.girder(scene, [x - 0.45, bottom, -4.8], [x + 0.45, top, 4.8]);
            }
            for side in [-1.0, 1.0] {
                self.brace(scene, [x, 20.2, side * 4.9], [x, 22.8, side * 3.0], 0.36);
            }
        }
        for z in [-5.4_f32, 5.4] {
            self.girder(scene, [-4.4, 12.5, z - 0.45], [4.4, 13.5, z + 0.45]);
            self.girder(scene, [-4.4, 22.95, z - 0.35], [4.4, 23.7, z + 0.35]);
            self.brace(scene, [-4.5, 9.6, z], [-1.6, 12.6, z], 0.4);
            self.brace(scene, [4.5, 9.6, z], [1.6, 12.6, z], 0.4);
            for sign in [-1.0, 1.0] {
                member(
                    scene,
                    Vector3::new(sign * 4.6, 13.7, z) * s,
                    Vector3::new(-sign * 4.6, 22.7, z) * s,
                    0.40 * s,
                    FRAME,
                    FRAME_SURFACE,
                );
            }
        }
    }

    fn boom(&self, scene: &mut GeneratedAsset, detail: bool) {
        let s = self.scale;
        let stations = [
            -11.5, -8.1, -5.0, -1.5, 1.7, 5.0, 6.15, 6.45, 11.1, 15.7, 20.3, 24.9, 29.5, 34.1, 38.5,
        ];
        for side in [-1.0_f32, 1.0] {
            let z = 1.8 * side;
            for (index, pair) in stations.windows(2).enumerate() {
                if index != 6 {
                    self.girder(scene, [pair[0], 21.2, z - 0.45], [pair[1], 22.8, z + 0.45]);
                }
            }
            let edge = z + 0.45 * side;
            let rail = z + 1.35 * side;
            scene.material_box(
                Vector3::new(13.5, 21.88, (edge + rail) * 0.5) * s,
                Vector3::new(49.6, 0.04, 0.90) * s,
                STEEL,
                Surface::STEEL,
            );
            self.girder(
                scene,
                [-11.5, 21.9, rail - 0.008],
                [38.5, 22.02, rail + 0.008],
            );
            for (x, width) in [(-5.0, 0.5), (5.0, 0.55)] {
                self.brace(scene, [x, 23.8, side * 5.4], [4.1, 30.0, side * 1.5], width);
            }
            for x in [20.5, 34.5] {
                member(
                    scene,
                    Vector3::new(4.4, 30.0, side * 1.5) * s,
                    Vector3::new(x, 24.25, z) * s,
                    0.20 * s,
                    FRAME,
                    FRAME_SURFACE,
                );
            }
            member(
                scene,
                Vector3::new(3.8, 30.0, side * 1.5) * s,
                Vector3::new(-11.2, 23.6, side * 3.3) * s,
                0.20 * s,
                FRAME,
                FRAME_SURFACE,
            );
            if detail {
                for index in 0..20 {
                    let x = -10.9 + index as f32 * 2.45;
                    self.girder(
                        scene,
                        [x - 0.035, 21.3, edge - 0.035],
                        [x + 0.035, 21.84, edge + 0.035],
                    );
                    self.brace(scene, [x, 21.36, edge], [x, 21.82, rail], 0.07);
                }
            }
        }
        for x in [-11.25, 38.25] {
            self.girder(scene, [x - 0.25, 21.3, -1.35], [x + 0.25, 22.7, 1.35]);
        }
        self.girder(scene, [3.65, 29.65, -2.0], [4.55, 30.30, 2.0]);
        self.girder(scene, [3.1, 30.30, -2.1], [5.1, 30.34, 2.1]);
        member(
            scene,
            Vector3::new(4.1, 30.34, 0.0) * s,
            Vector3::new(4.1, 33.6, 0.0) * s,
            0.06 * s,
            STEEL,
            Surface::STEEL,
        );
    }

    fn cabin_and_access(&self, scene: &mut GeneratedAsset, detail: bool) {
        let s = self.scale;
        scene.material_box(
            Vector3::new(0.65, 24.4, 0.0) * s,
            Vector3::new(7.5, 3.2, 5.8) * s,
            Color::rgb(0.95, 0.96, 0.97),
            Surface::source_material(29, 1.0),
        );
        self.girder(scene, [-3.30, 26.0, -3.1], [4.60, 26.12, 3.1]);
        for z in [-2.907, 2.907] {
            for x in [-1.7, 0.8, 3.0] {
                scene.material_box(
                    Vector3::new(x, 24.5, z) * s,
                    Vector3::new(1.5, 1.3, 0.02) * s,
                    DARK,
                    Surface::OPTIC,
                );
                if detail {
                    for slat in 0..11 {
                        self.girder(
                            scene,
                            [x - 0.72, 23.9 + slat as f32 * 0.118, z - 0.045],
                            [x + 0.72, 23.92 + slat as f32 * 0.118, z + 0.045],
                        );
                    }
                }
            }
        }
        for x in [3.6, 4.6] {
            scene.emissive(
                Primitive::Sphere,
                Vector3::new(x, 31.72, 0.0) * s,
                Vector3::splat(0.30 * s),
                Color::rgb(1.0, 0.05, 0.025),
                8.0,
            );
        }
        self.suspended_load(scene);
        for flight in 0..5 {
            let y = 3.6 + flight as f32 * 3.3;
            let (a, b, z) = if flight % 2 == 0 {
                (-2.9, 2.9, 6.56)
            } else {
                (2.9, -2.9, 7.38)
            };
            for side in [-0.38, 0.38] {
                self.brace(
                    scene,
                    [a, y - 0.12, z + side],
                    [b, y + 3.18, z + side],
                    0.10,
                );
                self.brace(scene, [a, y + 1.0, z + side], [b, y + 4.3, z + side], 0.04);
            }
            let count = if detail { 16 } else { 8 };
            for step in 1..=count {
                let ratio = step as f32 / count as f32;
                let x = a + (b - a) * ratio;
                scene.material_box(
                    Vector3::new(x, y + 3.3 * ratio, z) * s,
                    Vector3::new(0.26, 0.04, 0.70) * s,
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
    }

    fn suspended_load(&self, scene: &mut GeneratedAsset) {
        let s = self.scale;
        let x = 17.5;
        scene.material_box(
            Vector3::new(x, 21.775, 0.0) * s,
            Vector3::new(4.6, 0.85, 2.5) * s,
            YELLOW,
            Surface::PAINTED_METAL,
        );
        for rail_x in [-0.9, 0.9] {
            for rail_z in [-0.8, 0.8] {
                member(
                    scene,
                    Vector3::new(x + rail_x, 20.7, rail_z) * s,
                    Vector3::new(x + 0.8 * rail_x, 12.4, 0.7 * rail_z) * s,
                    0.044 * s,
                    DARK,
                    Surface::STEEL,
                );
            }
        }
        for rail_x in [-0.6, 0.6] {
            scene.material_box(
                Vector3::new(x + rail_x, 11.68, 0.0) * s,
                Vector3::new(0.32, 0.34, 12.04) * s,
                YELLOW,
                Surface::PAINTED_METAL,
            );
        }
        scene.material_box(
            Vector3::new(x, 10.085, 0.0) * s,
            Vector3::new(2.4, 2.59, 12.16) * s,
            Color::srgb_hex(0x7d_22_19),
            Surface::PAINTED_METAL,
        );
    }
}

impl GenerateAsset for GantryCrane {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut scene = GeneratedAsset::default();
        let detail = ctx.quality != Quality::Low;
        self.portal(&mut scene);
        self.boom(&mut scene, detail);
        self.cabin_and_access(&mut scene, detail);
        scene
    }
}

/// Grounded quay bollards and fenders, without altering the authored dock collision.
pub struct QuayHardware;

impl GenerateAsset for QuayHardware {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut scene = GeneratedAsset::default();
        let bollards = [-22.0_f32, -12.0, -2.0, 9.0, 16.4, 25.6];
        for z in bollards {
            scene.material_box(
                Vector3::new(0.0, 0.20, z),
                Vector3::new(0.74, 0.39, 0.61),
                STEEL,
                Surface::CONCRETE,
            );
            scene.material_cylinder(Vector3::new(0.0, 0.60, z), 0.21, 0.43, DARK, Surface::STEEL);
            scene.material_cylinder(Vector3::new(0.0, 0.80, z), 0.32, 0.13, DARK, Surface::STEEL);
            scene.material_box(
                Vector3::new(0.0, 0.85, z),
                Vector3::new(0.64, 0.12, 0.15),
                STEEL,
                Surface::STEEL,
            );
            scene.material_box(
                Vector3::new(0.0, 0.13, z),
                Vector3::new(0.93, 0.025, 0.80),
                YELLOW,
                Surface::PAINTED_METAL,
            );
            if ctx.quality != Quality::Low {
                for x in [-0.29_f32, 0.29] {
                    for dz in [-0.24_f32, 0.24] {
                        scene.material_cylinder(
                            Vector3::new(x, 0.32, z + dz),
                            0.024,
                            0.038,
                            FADED,
                            Surface::STEEL,
                        );
                    }
                }
            }
        }
        for z in [-21.0_f32, -11.0, -1.0, 9.8, 17.0, 25.0] {
            scene.material_box(
                Vector3::new(0.90, -0.61, z),
                Vector3::new(0.19, 2.3, 0.62),
                DARK,
                Surface::RUBBER,
            );
            scene.material_box(
                Vector3::new(1.03, -0.55, z),
                Vector3::new(0.042, 1.71, 0.18),
                RUST,
                Surface::STEEL,
            );
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;

    #[test]
    fn primary_crane_uses_source_square_portal_girders() {
        let model = generate(&GantryCrane { scale: 1.0 }, 4401, Quality::Low);
        let uprights = model
            .parts
            .iter()
            .filter(|part| {
                if part.shape != Primitive::Box {
                    return false;
                }
                let (scale, _, translation) = part.transform.to_scale_rotation_translation();
                (scale - Vector3::new(1.2, 4.0, 1.2)).length() < 0.002
                    && (translation.y - 5.6).abs() < 0.002
                    && (translation.x.abs() - 5.0).abs() < 0.002
                    && (translation.z.abs() - 5.4).abs() < 0.002
                    && part.surface == FRAME_SURFACE
            })
            .count();
        assert_eq!(uprights, 4, "source z1() has four 1.2m portal legs");
        assert!(model.parts.iter().any(|part| {
            let (scale, _, position) = part.transform.to_scale_rotation_translation();
            (scale - Vector3::new(3.4, 1.6, 0.9)).length() < 1e-4
                && (position - Vector3::new(-9.8, 22.0, 1.8)).length() < 1e-4
        }));
    }

    #[test]
    fn crane_pcg_is_deterministic_bounded_and_tiered() {
        for scale in [1.0, 1.18] {
            let low = generate(&GantryCrane { scale }, 4401, Quality::Low);
            let repeat = generate(&GantryCrane { scale }, 4401, Quality::Low);
            let high = generate(&GantryCrane { scale }, 4401, Quality::High);
            assert_eq!(low.len(), repeat.len());
            for (a, b) in low.parts.iter().zip(&repeat.parts) {
                assert_eq!(a.transform, b.transform);
                assert_eq!(a.color.0, b.color.0);
                assert_eq!(a.surface, b.surface);
            }
            assert!(
                low.len() > 100 && low.len() < 260,
                "crane fast {}",
                low.len()
            );
            assert!(high.len() > low.len() && high.len() < 420);
            assert!(
                low.parts
                    .iter()
                    .any(|p| p.surface == Surface::PAINTED_METAL)
            );
            assert!(low.parts.iter().any(|p| p.surface == Surface::OPTIC));
            assert!(low.parts.iter().any(|p| p.emissive > 0.0));
        }
    }
    #[test]
    fn dock_hardware_is_bounded_and_has_high_quality_fasteners() {
        let low = generate(&QuayHardware, 701, Quality::Low);
        let high = generate(&QuayHardware, 701, Quality::High);
        assert_eq!(low.len(), 42);
        assert!(high.len() > low.len());
        assert!(low.parts.iter().any(|p| p.surface == Surface::RUBBER));
        assert!(low.parts.iter().any(|p| p.surface == Surface::CONCRETE));
    }
}
