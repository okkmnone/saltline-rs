//! Procedural front-access dressing for the mission warehouse.
//! Existing warehouse structural collision, roof and walls remain unchanged.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Surface},
};

/// Local-space front entrance equipment for the warehouse at (-2,0,-19.5).
pub struct WarehouseFront;

impl GenerateAsset for WarehouseFront {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        let galvanized = Color::rgb(0.265, 0.316, 0.326);
        let soot = Color::rgb(0.077, 0.092, 0.098);
        let paint = Color::rgb(0.64, 0.484, 0.188);
        let aged = Color::rgb(0.31, 0.331, 0.31);

        // Clear existing walk-through opening: columns are decorative
        // strips directly on the jamb edges, not new gameplay colliders.
        for x in [-4.0_f32, 1.0] {
            asset.material_box(
                Vector3::new(x, 3.46, 8.51),
                Vector3::new(0.105, 6.84, 0.086),
                galvanized,
                Surface::STEEL,
            );
            for band in 0..4 {
                asset.material_box(
                    Vector3::new(x, 0.35 + band as f32 * 0.57, 8.571),
                    Vector3::new(0.101, 0.18, 0.016),
                    paint,
                    Surface::PAINTED_METAL,
                );
            }
        }
        asset.material_box(
            Vector3::new(-1.50, 6.91, 8.53),
            Vector3::new(5.15, 0.18, 0.16),
            soot,
            Surface::STEEL,
        );
        asset.material_box(
            Vector3::new(-1.50, 6.63, 8.625),
            Vector3::new(1.85, 0.27, 0.046),
            paint,
            Surface::PAINTED_METAL,
        );
        asset.material_box(
            Vector3::new(-1.50, 6.58, 8.655),
            Vector3::new(1.42, 0.04, 0.014),
            soot,
            Surface::PAINTED_METAL,
        );

        // Surface-mounted electrical cut-off box on the concrete frontage.
        asset.material_box(
            Vector3::new(-7.14, 1.65, 8.66),
            Vector3::new(0.57, 0.83, 0.21),
            galvanized,
            Surface::PAINTED_METAL,
        );
        asset.material_box(
            Vector3::new(-7.14, 1.68, 8.784),
            Vector3::new(0.48, 0.72, 0.031),
            aged,
            Surface::STEEL,
        );
        asset.material_box(
            Vector3::new(-7.14, 1.93, 8.808),
            Vector3::new(0.22, 0.085, 0.014),
            paint,
            Surface::PAINTED_METAL,
        );
        asset.material_cylinder(
            Vector3::new(-7.02, 1.45, 8.823),
            0.022,
            0.08,
            soot,
            Surface::STEEL,
        );

        // Weatherproof loading-bay utilities stay attached to the walls,
        // leaving the central walk-through volume entirely unobstructed.
        for x in [-5.3_f32, 2.65] {
            asset.material_box(
                Vector3::new(x, 4.71, 8.624),
                Vector3::new(0.53, 0.18, 0.095),
                galvanized,
                Surface::STEEL,
            );
            asset.material_box(
                Vector3::new(x, 4.64, 8.691),
                Vector3::new(0.38, 0.045, 0.015),
                soot,
                Surface::RUBBER,
            );
            asset.emissive(
                engine::world::scene::Primitive::Box,
                Vector3::new(x, 4.635, 8.709),
                Vector3::new(0.31, 0.025, 0.011),
                Color::rgb(0.93, 0.79, 0.54),
                0.90,
            );
            asset.material_box(
                Vector3::new(x, 3.71, 8.571),
                Vector3::new(0.035, 1.66, 0.045),
                soot,
                Surface::STEEL,
            );
        }
        // Cable tray and anchoring saddles over the walk-through frame.
        asset.material_box(
            Vector3::new(-1.5, 7.15, 8.577),
            Vector3::new(5.20, 0.067, 0.116),
            galvanized,
            Surface::STEEL,
        );
        for x in [-3.65_f32, -1.5, 0.6] {
            asset.material_box(
                Vector3::new(x, 7.19, 8.624),
                Vector3::new(0.10, 0.12, 0.16),
                soot,
                Surface::STEEL,
            );
        }

        if ctx.quality != Quality::Low {
            // Fine mechanical hardware reserved for the non-debug tier.
            for x in [-4.0_f32, 1.0] {
                for y in [0.55, 1.25, 2.0, 3.4, 4.65, 5.95] {
                    asset.material_cylinder(
                        Vector3::new(x, y, 8.588),
                        0.019,
                        0.024,
                        soot,
                        Surface::STEEL,
                    );
                }
            }
            for stripe in 0..12 {
                let x = -2.35 + stripe as f32 * 0.146;
                asset.material_box(
                    Vector3::new(x, 6.75, 8.658),
                    Vector3::new(0.031, 0.042, 0.013),
                    soot,
                    Surface::PAINTED_METAL,
                );
            }
            for row in 0..5 {
                asset.material_box(
                    Vector3::new(-7.14, 1.55 + row as f32 * 0.04, 8.810),
                    Vector3::new(0.30, 0.011, 0.014),
                    soot,
                    Surface::STEEL,
                );
            }
            for _ in 0..5 {
                let x = ctx.f32(-7.31, -6.96);
                let y = ctx.f32(1.34, 1.75);
                asset.material_box(
                    Vector3::new(x, y, 8.816),
                    Vector3::new(0.014, 0.020, 0.008),
                    soot,
                    Surface::PAINTED_METAL,
                );
            }
        }
        asset
    }
}

/// Browser-authored warehouse contents (source `ab()`), separate from
/// structural walls and the physical collision scene.
pub struct WarehouseInterior;

const RACK: Color = Color::rgb(0.27, 0.30, 0.31);
const WOOD: Color = Color::rgb(0.43, 0.29, 0.16);
const NEUTRAL: Color = Color::rgb(0.57, 0.57, 0.51);
const RUBBER: Color = Color::rgb(0.08, 0.09, 0.095);
pub(crate) const CORRUGATED_WALL_SURFACE: Surface = Surface::new(1.0, 0.0, 1.0, -14.0);
pub(crate) const CORRUGATED_ROOF_SURFACE: Surface = CORRUGATED_WALL_SURFACE;
const TIMBER_SURFACE: Surface = Surface::new(0.84, 0.02, 0.18, 15.0);
#[cfg(test)]
const CARTON_SURFACE: Surface = Surface::new(0.88, 0.01, 0.08, 14.0);

fn block(asset: &mut GeneratedAsset, at: Vector3, size: Vector3, tint: Color, surface: Surface) {
    asset.material_box(at, size, tint, surface);
}

/// Double-upright rack with five slotted tiers, rear braces and shelf cargo.
/// Source U3() rack: 4.2 m blue uprights, two orange load levels,
/// open wire deck and separate shared cargo pieces.
pub(super) fn shelf(asset: &mut GeneratedAsset, x: f32, z: f32, seed: u32, quality: Quality) {
    use super::yard_props::{BarrelColor, PropKind, build_prop};

    let blue = Color::srgb_hex(0x365e80);
    let orange = Color::srgb_hex(0xbb572c);
    let origin = Vector3::new(x, 0.0, z);
    for side in [-1.0, 1.0] {
        for depth in [-1.0, 1.0] {
            let pos = origin + Vector3::new(side * 1.305, 2.1, depth * 0.5);
            block(
                asset,
                pos,
                Vector3::new(0.09, 4.2, 0.07),
                blue,
                Surface::PAINTED_METAL,
            );
            block(
                asset,
                origin + Vector3::new(side * 1.305, 0.005, depth * 0.5),
                Vector3::new(0.14, 0.01, 0.12),
                RACK,
                Surface::STEEL,
            );
        }
        for (i, h) in [0.2, 1.1, 2.0, 2.9, 3.8].into_iter().enumerate() {
            block(
                asset,
                origin + Vector3::new(side * 1.305, h, 0.0),
                Vector3::new(0.03, 0.03, 0.93),
                blue,
                Surface::PAINTED_METAL,
            );
            if i < 4 {
                let z = if i % 2 == 0 { -0.46 } else { 0.46 };
                let a = origin + Vector3::new(side * 1.305, h, z);
                let b = origin + Vector3::new(side * 1.305, h + 0.9, -z);
                asset.beam(a, b, 0.03, blue);
            }
        }
    }
    for h in [1.45, 2.86] {
        for z in [-0.51, 0.51] {
            block(
                asset,
                origin + Vector3::new(0.0, h, z),
                Vector3::new(2.52, 0.12, 0.05),
                orange,
                Surface::PAINTED_METAL,
            );
        }
        for x in [-0.85, 0.0, 0.85] {
            block(
                asset,
                origin + Vector3::new(x, h + 0.045, 0.0),
                Vector3::new(0.04, 0.025, 1.0),
                RACK,
                Surface::STEEL,
            );
        }
        for i in 0..10 {
            block(
                asset,
                origin + Vector3::new(0.0, h + 0.062, -0.45 + i as f32 * 0.1),
                Vector3::new(2.51, 0.005, 0.005),
                RACK,
                Surface::STEEL,
            );
        }
        for i in 0..13 {
            block(
                asset,
                origin + Vector3::new(-1.2 + i as f32 * 0.2, h + 0.066, 0.0),
                Vector3::new(0.005, 0.005, 1.04),
                RACK,
                Surface::STEEL,
            );
        }
    }
    for (row, h) in [0.0, 1.518, 2.928].into_iter().enumerate() {
        for col in 0..2 {
            let kind = match (seed as usize + row * 3 + col * 7) % 7 {
                0 | 3 => PropKind::Cardboard,
                1 | 4 => PropKind::TarpCargo,
                2 if row < 2 => PropKind::Barrel(BarrelColor::Blue),
                5 => PropKind::PalletStack,
                6 => continue,
                _ => PropKind::CrateWood,
            };
            let prop = build_prop(kind, seed + row as u32 * 2 + col as u32, quality);
            let scale = if matches!(kind, PropKind::TarpCargo) {
                0.43
            } else if matches!(kind, PropKind::PalletStack) {
                0.65
            } else {
                0.8
            };
            asset.append(
                &prop,
                Matrix4x4::from_scale_rotation_translation(
                    Vector3::splat(scale),
                    Quaternion::from_rotation_y(0.025 * (col as f32 - 0.5)),
                    origin + Vector3::new((col as f32 - 0.5) * 1.23, h, 0.0),
                ),
            );
        }
    }
}

fn hardware(asset: &mut GeneratedAsset) {
    use engine::world::scene::Primitive;

    let center = Vector3::new(12.02, 8.02, -19.5);
    // Open gable fan rings, cross braces, five individual pitched blades.
    for x in [-0.16, 0.04] {
        asset.add_surface(
            Primitive::CustomAK,
            center + Vector3::X * x,
            Vector3::new(1.8, 3.45, 3.45),
            Quaternion::IDENTITY,
            RACK,
            Surface::STEEL,
        );
    }
    for i in 0..5 {
        let a = i as f32 * std::f32::consts::TAU / 5.0;
        asset.add_surface(
            Primitive::CustomAG,
            center + Vector3::new(-0.05, a.cos() * 0.30, a.sin() * 0.30),
            Vector3::new(0.025, 0.42, 0.20),
            Quaternion::from_rotation_x(a) * Quaternion::from_rotation_y(0.5),
            NEUTRAL,
            Surface::STEEL,
        );
    }
    asset.add_surface(
        Primitive::Cylinder,
        center - Vector3::X * 0.13,
        Vector3::new(0.26, 0.26, 0.26),
        Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
        RACK,
        Surface::STEEL,
    );
    // Source nine overhead hanging lamps in the two warehouse rows.
    for z in [-15.4, -23.6] {
        for x in [-13.6, -8.5, -3.5, 2.6, 8.6] {
            if z < -20.0 && x < -10.0 {
                continue;
            }
            let roof = 9.5 - 2.5 * (z + 19.5_f32).abs() / 8.5 - 0.3;
            asset.material_cylinder(
                Vector3::new(x, (roof + 6.35) * 0.5, z),
                0.012,
                (roof - 6.35).max(0.03),
                RACK,
                Surface::STEEL,
            );
            asset.add_surface(
                Primitive::CustomAG,
                Vector3::new(x, 6.20, z),
                Vector3::new(0.66, 0.30, 0.66),
                Quaternion::IDENTITY,
                NEUTRAL,
                Surface::STEEL,
            );
            asset.material_cylinder(Vector3::new(x, 6.42, z), 0.09, 0.14, RACK, Surface::STEEL);
            asset.emissive(
                Primitive::Cylinder,
                Vector3::new(x, 6.07, z),
                Vector3::new(0.48, 0.02, 0.48),
                Color::srgb_hex(0xffb468),
                7.0,
            );
        }
    }
    office(asset);
}

fn office(asset: &mut GeneratedAsset) {
    use engine::world::scene::Primitive;

    // Source raised northwest office and two connected grating catwalks.
    let white = Color::srgb_hex(0xc6c6bd);
    block(
        asset,
        Vector3::new(-12.99, 2.55, -25.73),
        Vector3::new(5.48, 0.1, 3.96),
        RACK,
        Surface::STEEL,
    );
    for (x, z) in [(-10.33, -23.83), (-10.33, -27.43), (-13.0, -23.83)] {
        block(
            asset,
            Vector3::new(x, 1.25, z),
            Vector3::new(0.14, 2.5, 0.14),
            RACK,
            Surface::STEEL,
        );
    }
    for (bottom, top) in [(2.6, 3.5), (4.45, 5.0)] {
        block(
            asset,
            Vector3::new(-12.99, (bottom + top) * 0.5, -23.82),
            Vector3::new(5.38, top - bottom, 0.07),
            white,
            Surface::PAINTED_METAL,
        );
        block(
            asset,
            Vector3::new(-10.32, (bottom + top) * 0.5, -25.78),
            Vector3::new(0.07, top - bottom, 3.84),
            white,
            Surface::PAINTED_METAL,
        );
    }
    // Dirty glass is approximated by dark reflective panels, matching the frame layout.
    for (at, size) in [
        (
            Vector3::new(-12.99, 3.975, -23.82),
            Vector3::new(5.38, 0.95, 0.02),
        ),
        (
            Vector3::new(-10.32, 3.975, -25.78),
            Vector3::new(0.02, 0.95, 3.84),
        ),
    ] {
        block(
            asset,
            at,
            size,
            Color::rgb(0.09, 0.15, 0.17),
            Surface::OPTIC,
        );
    }
    for x in [-15.64, -14.2, -12.9, -11.75, -10.34] {
        block(
            asset,
            Vector3::new(x, 3.975, -23.78),
            Vector3::new(0.08, 0.95, 0.07),
            white,
            Surface::PAINTED_METAL,
        );
    }
    for z in [-27.62, -26.3, -25.0, -23.82] {
        block(
            asset,
            Vector3::new(-10.30, 3.975, z),
            Vector3::new(0.07, 0.95, 0.08),
            white,
            Surface::PAINTED_METAL,
        );
    }
    block(
        asset,
        Vector3::new(-11.2, 3.60, -23.75),
        Vector3::new(0.9, 2.0, 0.04),
        NEUTRAL,
        Surface::PAINTED_METAL,
    );
    block(
        asset,
        Vector3::new(-12.99, 5.04, -25.7),
        Vector3::new(5.6, 0.08, 4.06),
        white,
        Surface::PAINTED_METAL,
    );
    asset.emissive(
        Primitive::Box,
        Vector3::new(-13.0, 4.95, -25.8),
        Vector3::new(1.2, 0.04, 0.14),
        Color::srgb_hex(0xcfe3ff),
        2.4,
    );
    let mut deck = GeneratedAsset::default();
    super::yard_props::catwalk_with_rails(&mut deck, [false, true]);
    for x in [-14.25, -11.25] {
        asset.append(
            &deck,
            Matrix4x4::from_translation(Vector3::new(x, 2.55, -23.15)),
        );
    }
    for x in [-15.6, -12.75, -9.85] {
        block(
            asset,
            Vector3::new(x, 1.24, -22.65),
            Vector3::new(0.1, 2.48, 0.1),
            RACK,
            Surface::STEEL,
        );
    }
    block(
        asset,
        Vector3::new(-12.75, 2.41, -22.65),
        Vector3::new(6.0, 0.14, 0.12),
        RACK,
        Surface::STEEL,
    );
    let mut stairs = GeneratedAsset::default();
    super::yard_props::stairs(&mut stairs);
    asset.append(
        &stairs,
        Matrix4x4::from_rotation_translation(
            Quaternion::from_rotation_y(std::f32::consts::PI),
            Vector3::new(-8.25, 0.0, -23.15),
        ),
    );
}

/// Source warehouse loose machinery and packing accessories are composed
/// from bounded material-aware prefabs, not placeholder blue-gray cuboids.
fn loose_equipment(asset: &mut GeneratedAsset) {
    use engine::world::scene::Primitive;

    // Source workbench, lower cabinet, tool board, vice and task light.
    block(
        asset,
        Vector3::new(3.3, 0.91, -11.675),
        Vector3::new(3.4, 0.06, 0.75),
        WOOD,
        TIMBER_SURFACE,
    );
    for x in [1.66, 3.3, 4.94] {
        for z in [-12.0, -11.35] {
            block(
                asset,
                Vector3::new(x, 0.43, z),
                Vector3::new(0.05, 0.86, 0.05),
                RACK,
                Surface::STEEL,
            );
        }
    }
    block(
        asset,
        Vector3::new(3.3, 0.215, -11.675),
        Vector3::new(3.32, 0.03, 0.64),
        RACK,
        Surface::STEEL,
    );
    block(
        asset,
        Vector3::new(2.3, 0.705, -11.675),
        Vector3::new(1.2, 0.31, 0.64),
        NEUTRAL,
        Surface::PAINTED_METAL,
    );
    for y in [0.61, 0.72, 0.82] {
        block(
            asset,
            Vector3::new(2.3, y, -12.005),
            Vector3::new(1.1, 0.025, 0.02),
            RACK,
            Surface::STEEL,
        );
    }
    block(
        asset,
        Vector3::new(3.3, 1.775, -11.28),
        Vector3::new(3.4, 1.05, 0.03),
        WOOD,
        TIMBER_SURFACE,
    );
    for i in 0..7 {
        let x = 1.9 + i as f32 * 0.42;
        asset.material_cylinder(
            Vector3::new(x, 1.8, -11.32),
            0.012 + i as f32 % 2.0 * 0.006,
            0.5,
            RACK,
            Surface::STEEL,
        );
    }
    block(
        asset,
        Vector3::new(4.5, 1.01, -11.85),
        Vector3::new(0.16, 0.14, 0.30),
        RACK,
        Surface::STEEL,
    );
    block(
        asset,
        Vector3::new(4.5, 1.10, -11.93),
        Vector3::new(0.03, 0.03, 0.34),
        NEUTRAL,
        Surface::STEEL,
    );
    asset.add_surface(
        Primitive::CustomAG,
        Vector3::new(3.5, 1.05, -11.7),
        Vector3::new(0.45, 0.22, 0.24),
        Quaternion::from_rotation_y(0.3),
        Color::srgb_hex(0xab3020),
        Surface::PAINTED_METAL,
    );
    block(
        asset,
        Vector3::new(3.3, 2.515, -11.45),
        Vector3::new(3.4, 0.03, 0.30),
        RACK,
        Surface::STEEL,
    );
    asset.emissive(
        Primitive::Box,
        Vector3::new(3.3, 2.48, -11.46),
        Vector3::new(3.0, 0.03, 0.1),
        Color::srgb_hex(0xfff1d0),
        3.0,
    );
    // Source portable gantry and suspended motor.
    let yellow = Color::srgb_hex(0xc69c26);
    for x in [-12.9, -10.3] {
        for z in [-18.5, -16.7] {
            asset.beam(
                Vector3::new(x, 0.0, z),
                Vector3::new(x, 3.3, -17.6),
                0.09,
                yellow,
            );
        }
        asset.beam(
            Vector3::new(x, 1.0, -18.22),
            Vector3::new(x, 1.0, -16.98),
            0.06,
            yellow,
        );
    }
    block(
        asset,
        Vector3::new(-11.6, 3.4, -17.6),
        Vector3::new(3.1, 0.22, 0.14),
        yellow,
        Surface::PAINTED_METAL,
    );
    block(
        asset,
        Vector3::new(-11.4, 3.16, -17.6),
        Vector3::new(0.3, 0.26, 0.24),
        RACK,
        Surface::STEEL,
    );
    asset.material_cylinder(
        Vector3::new(-11.4, 2.4, -17.6),
        0.012,
        1.3,
        RACK,
        Surface::STEEL,
    );
    asset.add_surface(
        Primitive::CustomAG,
        Vector3::new(-11.4, 1.42, -17.6),
        Vector3::new(0.85, 0.5, 0.55),
        Quaternion::from_rotation_y(0.2),
        RACK,
        Surface::STEEL,
    );
    let hose = [
        Vector3::new(1.7, 0.9, -11.9),
        Vector3::new(1.4, 0.4, -12.3),
        Vector3::new(1.2, 0.06, -13.2),
        Vector3::new(2.4, 0.055, -14.0),
        Vector3::new(1.0, 0.055, -14.9),
        Vector3::new(-0.8, 0.055, -14.4),
        Vector3::new(-1.6, 0.055, -15.6),
    ];
    for pair in hose.windows(2) {
        let d = pair[1] - pair[0];
        asset.add_surface(
            Primitive::Cylinder,
            (pair[0] + pair[1]) * 0.5,
            Vector3::new(0.036, d.length(), 0.036),
            Quaternion::from_rotation_arc(Vector3::Y, d.normalize()),
            RUBBER,
            Surface::RUBBER,
        );
    }
}

use super::yard_props::{BarrelColor, PropKind};
/// Exact authored ab() loose prefab placements. Shared with yard generation.
pub(super) const INTERIOR_PROPS: &[(PropKind, f32, f32, f32, f32, u32)] = &[
    (PropKind::PalletStack, 0.0, 0.0, -26.9, 0.1, 3),
    (PropKind::Cardboard, -0.05, 1.15, -26.9, 0.5, 4),
    (PropKind::CrateStack, 2.9, 0.0, -15.9, 0.12, 11),
    (PropKind::CrateWood, 4.15, 0.0, -16.3, -0.25, 12),
    (PropKind::PalletStack, 2.0, 0.0, -17.3, 1.45, 13),
    (PropKind::Tote, 6.9, 0.0, -19.6, 0.1, 14),
    (
        PropKind::Barrel(BarrelColor::Blue),
        7.9,
        0.0,
        -18.5,
        0.0,
        15,
    ),
    (PropKind::Barrel(BarrelColor::Red), 6.0, 0.0, -18.4, 0.6, 16),
    (PropKind::Tote, -7.6, 0.0, -16.4, -0.08, 17),
    (
        PropKind::Barrel(BarrelColor::Blue),
        -8.6,
        0.0,
        -15.3,
        0.0,
        18,
    ),
    (
        PropKind::Barrel(BarrelColor::Yellow),
        -7.9,
        0.0,
        -15.0,
        0.9,
        19,
    ),
    (
        PropKind::Sandbags,
        10.2,
        0.0,
        -16.4,
        std::f32::consts::FRAC_PI_2 + 0.05,
        20,
    ),
    (PropKind::ToolboxCart, 6.0, 0.0, -12.2, 0.15, 22),
    (PropKind::GasCylinders, 10.9, 0.0, -11.9, 0.0, 23),
    (PropKind::TarpCargo, -13.2, 0.0, -13.2, 0.12, 24),
    (PropKind::TireStack, -15.0, 0.0, -15.6, 0.0, 25),
    (PropKind::TireStack, -14.9, 0.0, -16.6, 0.4, 26),
    (PropKind::Cardboard, -14.6, 0.0, -26.6, 0.2, 27),
    (PropKind::CrateWood, -12.4, 0.0, -26.9, -0.1, 28),
    (
        PropKind::Barrel(BarrelColor::Green),
        -10.9,
        0.0,
        -27.0,
        0.0,
        29,
    ),
    (PropKind::CrateWood, -14.7, 0.0, -24.6, 0.3, 30),
    (PropKind::JerryCan, -9.3, 0.0, -12.0, 0.4, 31),
    (PropKind::JerryCan, -9.7, 0.0, -12.1, 1.2, 32),
    (PropKind::Pallet, 10.6, 0.0, -13.6, 0.2, 33),
    (PropKind::Cardboard, 10.6, 0.17, -13.6, 0.3, 34),
    (PropKind::Cone, -6.6, 0.0, -12.2, 0.0, 35),
    (PropKind::Cone, -0.4, 0.0, -12.3, 0.0, 36),
];

fn source_props(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    for x in [-8.4_f32, -5.6, -2.8, 2.8, 5.6, 8.4] {
        shelf(
            asset,
            x,
            -27.13,
            (x * 7.0 + 90.0).round() as u32,
            ctx.quality,
        );
    }
    for x in [2.8_f32, 5.6, 8.4] {
        shelf(
            asset,
            x,
            -23.45,
            (x * 5.0 + 40.0).round() as u32,
            ctx.quality,
        );
    }
    for &(kind, x, y, z, yaw, seed) in INTERIOR_PROPS {
        asset.append(
            &super::yard_props::build_prop(kind, seed, ctx.quality),
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(yaw),
                Vector3::new(x, y, z),
            ),
        );
    }
    loose_equipment(asset);
    let forklift =
        engine::assets::pcg::generate(&super::forklift_pcg::Forklift::INDOOR, 21, ctx.quality);
    asset.append(
        &forklift,
        Matrix4x4::from_rotation_translation(
            Quaternion::from_rotation_y(2.75),
            Vector3::new(8.3, 0.0, -13.9),
        ),
    );
}

pub(super) fn interior_colliders() -> Vec<(Vector3, Vector3, Surface)> {
    use super::yard_props::placed_collision;

    let mut out = Vec::new();
    for &(kind, x, y, z, yaw, _) in INTERIOR_PROPS {
        if y == 1.15 {
            continue;
        } // source noCol stacked cardboard
        if let Some(a) = placed_collision(kind, Vector3::new(x, y, z), yaw) {
            out.push(a);
        }
    }
    for (xs, z) in [
        (&[-8.4_f32, -5.6, -2.8, 2.8, 5.6, 8.4][..], -27.13),
        (&[2.8_f32, 5.6, 8.4][..], -23.45),
    ] {
        for &x in xs {
            out.push((
                Vector3::new(x, 2.1, z),
                Vector3::new(2.7, 4.2, 1.1),
                Surface::STEEL,
            ));
        }
    }
    let r = Quaternion::from_rotation_y(2.75);
    let origin = Vector3::new(8.3, 0.0, -13.9);
    for (at, size) in [
        (
            Vector3::new(-0.56, 0.62, 0.0),
            Vector3::new(2.28, 1.24, 1.2),
        ),
        (
            Vector3::new(0.67, 1.02, 0.0),
            Vector3::new(0.24, 2.04, 0.84),
        ),
        (
            Vector3::new(1.23, 0.065, 0.0),
            Vector3::new(0.94, 0.13, 0.65),
        ),
    ] {
        out.push((
            origin + r * at,
            (r * Vector3::X).abs() * size.x + (r * Vector3::Z).abs() * size.z + Vector3::Y * size.y,
            Surface::STEEL,
        ));
    }
    out.push((
        Vector3::new(-12.99, 3.78, -25.73),
        Vector3::new(5.48, 2.6, 3.96),
        Surface::STEEL,
    ));
    out.push((
        Vector3::new(-12.75, 2.55, -23.15),
        Vector3::new(6.0, 0.08, 1.2),
        Surface::STEEL,
    ));
    for tread in super::yard_props::stair_treads() {
        let top = tread.y + 0.0275;
        out.push((
            Vector3::new(-8.25 - tread.x, top * 0.5, -23.15),
            Vector3::new(0.27, top, 0.9),
            Surface::STEEL,
        ));
    }
    out.push((
        Vector3::new(3.3, 0.47, -11.675),
        Vector3::new(3.4, 0.94, 0.75),
        TIMBER_SURFACE,
    ));
    out.push((
        Vector3::new(-11.6, 0.95, -17.6),
        Vector3::new(2.8, 1.9, 0.7),
        Surface::STEEL,
    ));
    out
}

impl GenerateAsset for WarehouseInterior {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        hardware(&mut asset);
        source_props(&mut asset, ctx);
        asset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::assets::pcg::generate;
    #[test]
    fn source_shed_contains_the_bay_racks_totes_vent_and_loose_machine_inventory() {
        let low = generate(&WarehouseInterior, 1973, Quality::Low);
        let detailed = generate(&WarehouseInterior, 1973, Quality::High);
        let repeated = generate(&WarehouseInterior, 1973, Quality::Low);
        assert!(low.len() > 240 && low.len() < 2400);
        assert!(detailed.len() > low.len());
        assert_eq!(low.len(), repeated.len());
        assert!(
            low.parts
                .iter()
                .zip(repeated.parts.iter())
                .all(|(a, b)| a.transform == b.transform && a.color.0 == b.color.0)
        );
        assert!(low.parts.iter().any(|p| p.surface == CARTON_SURFACE));
        assert!(low.parts.iter().any(|p| p.surface == TIMBER_SURFACE));
        assert!(low.parts.iter().any(|p| p.surface == Surface::STEEL));
        assert!(
            low.parts.iter().any(|p| {
                let at = p.transform.w_axis.truncate();
                (at.x - 8.3).abs() < 1.1 && (at.z + 13.9).abs() < 1.0 && at.y > 0.2 && at.y < 2.4
            }),
            "source indoor forklift absent"
        );
        assert!(
            low.parts.iter().any(|p| {
                let at = p.transform.w_axis.truncate();
                (at.x - 12.02).abs() < 0.11 && (at.y - 8.02).abs() < 0.11
            }),
            "source east gable fan absent"
        );
        for location in [(-8.4, -27.0), (5.6, -23.45), (7.9, -18.5), (-7.6, -16.4)] {
            assert!(
                low.parts.iter().any(|p| {
                    let at = p.transform.w_axis.truncate();
                    (at.x - location.0).abs() < 1.3 && (at.z - location.1).abs() < 1.1
                }),
                "source shelf/prop anchor missing: {location:?}"
            );
        }
    }

    #[test]
    fn interior_cones_share_the_outdoor_prefab_without_cylinder_fallback() {
        use engine::world::scene::Primitive;
        for quality in [Quality::Low, Quality::High] {
            let scene = generate(&WarehouseInterior, 1973, quality);
            for (x, z) in [(-6.6, -12.2), (-0.4, -12.3)] {
                let parts: Vec<_> = scene
                    .parts
                    .iter()
                    .filter(|p| {
                        let at = p.transform.w_axis.truncate();
                        (at.x - x).abs() < 0.01 && (at.z - z).abs() < 0.01 && at.y < 0.6
                    })
                    .collect();
                assert!(parts.iter().any(|p| p.shape == Primitive::CustomAA));
                assert!(parts.iter().any(|p| p.shape == Primitive::CustomAB));
                assert!(!parts.iter().any(|p| p.shape == Primitive::Cylinder));
            }
        }
        assert_eq!(INTERIOR_PROPS.len(), 27);
    }

    #[test]
    fn entrance_kit_preserves_walkway_and_has_tiered_detail() {
        let fast = generate(&WarehouseFront, 813, Quality::Low);
        let high = generate(&WarehouseFront, 813, Quality::High);
        assert!(fast.len() >= 25 && fast.len() < 45);
        assert!(high.len() > fast.len());
        assert!(fast.parts.iter().any(|p| p.surface == Surface::STEEL));
        assert!(
            fast.parts
                .iter()
                .any(|p| p.surface == Surface::PAINTED_METAL)
        );
        // The central passage (-6..-1 in world coordinates) is not filled.
        assert!(!fast.parts.iter().any(|part| {
            let location = part.transform.w_axis.truncate();
            location.x > -3.88 && location.x < 0.88 && location.y < 6.25
        }));
    }
}

/// Source ab() roof bands and authored missing sheets, without invented glazing.
pub struct WarehouseRoof;

const ROOF_HOLES: [(i32, usize, usize); 8] = [
    (1, 1, 4),
    (1, 2, 5),
    (1, 1, 11),
    (1, 2, 15),
    (1, 3, 8),
    (-1, 2, 7),
    (-1, 1, 13),
    (-1, 3, 17),
];

impl GenerateAsset for WarehouseRoof {
    fn generate(&self, _ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        let bands = [-0.04_f32, 0.25, 0.5, 0.75, 1.0];
        let angle = (2.5_f32 / 8.5).atan();
        let slant = 8.5_f32.hypot(2.5);
        let width = 28.6 / 20.0;
        for side in [-1, 1] {
            let rotation = Quaternion::from_rotation_x(side as f32 * angle);
            for band in 0..4 {
                let low = bands[band];
                let high = bands[band + 1];
                let middle = (low + high) * 0.5;
                for lane in 0..20 {
                    if ROOF_HOLES.contains(&(side, band, lane)) {
                        continue;
                    }
                    let center = Vector3::new(
                        -16.3 + (lane as f32 + 0.5) * width,
                        7.0 + 2.5 * middle,
                        -19.5 + side as f32 * 8.5 * (1.0 - middle),
                    );
                    for (offset, thickness) in [(0.03, 0.04), (-0.02, 0.02)] {
                        asset.add_surface(
                            engine::world::scene::Primitive::Box,
                            center + rotation * Vector3::Y * offset,
                            Vector3::new(width, thickness, (high - low) * slant + 0.02),
                            rotation,
                            Color::rgb(0.27, 0.37, 0.41),
                            CORRUGATED_ROOF_SURFACE,
                        );
                    }
                }
            }
        }
        asset
    }
}

#[cfg(test)]
mod roof_tests {
    use super::*;
    use engine::assets::pcg::generate;
    #[test]
    fn source_roof_has_eight_openings_and_slopes_toward_eaves() {
        let roof = generate(&WarehouseRoof, 0, Quality::Low);
        assert_eq!(roof.len(), (2 * 4 * 20 - 8) * 2);
        for part in &roof.parts {
            let center = part.transform.w_axis.truncate();
            let side = if center.z > -19.5 { 1.0 } else { -1.0 };
            let inner = part
                .transform
                .transform_point3(Vector3::new(0.0, 0.0, -side * 0.5));
            let outer = part
                .transform
                .transform_point3(Vector3::new(0.0, 0.0, side * 0.5));
            assert!(inner.y > outer.y);
            for &(hole_side, band, lane) in &ROOF_HOLES {
                let bands = [-0.04, 0.25, 0.5, 0.75, 1.0];
                let middle = (bands[band] + bands[band + 1]) * 0.5;
                let point = Vector3::new(
                    -16.3 + (lane as f32 + 0.5) * 28.6 / 20.0,
                    7.0 + 2.5 * middle,
                    -19.5 + hole_side as f32 * 8.5 * (1.0 - middle),
                );
                let local = part.transform.inverse().transform_point3(point);
                assert!(local.x.abs() > 0.5 || local.z.abs() > 0.5);
            }
        }
    }
}
