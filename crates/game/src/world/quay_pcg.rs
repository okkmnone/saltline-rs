//! Source cb() quay edge, access ladder, mooring bollards and rail fittings.
//! All geometry is game-owned PCG content; the engine only receives primitives.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub const SOURCE_QUAY_X: f32 = 30.0;
pub const SOURCE_LADDER_Z: f32 = 20.0;
pub const LADDER_SHORE: Vector3 = Vector3::new(SOURCE_QUAY_X - 0.96, 0.0, SOURCE_LADDER_Z);
pub const LADDER_X: f32 = SOURCE_QUAY_X + 0.31;
pub const LADDER_BOAT: Vector3 = Vector3::new(
    super::boat_pcg::BOAT_DECK_CENTER.x - 0.46,
    super::boat_pcg::BOAT_DECK_CENTER.y + super::boat_pcg::BOAT_DECK_SIZE.y * 0.5,
    SOURCE_LADDER_Z,
);
pub const SOURCE_MOORING_Z: [f32; 6] = [-22.0, -12.0, -2.0, 9.0, 16.4, 25.6];
pub const SOURCE_RAIL_X: [f32; 2] = [18.5, 28.5];

pub struct SourceQuay;

const CONCRETE: Color = Color::rgb(0.36, 0.37, 0.36);
const CONCRETE_DIRTY: Color = Color::rgb(0.23, 0.25, 0.25);
const STEEL_WORN: Color = Color::rgb(0.34, 0.37, 0.37);
const STEEL_DARK: Color = Color::rgb(0.075, 0.09, 0.10);
const STEEL_GALV: Color = Color::rgb(0.40, 0.44, 0.45);
const STEEL_RUST: Color = Color::rgb(0.24, 0.12, 0.075);
const PAINT_YELLOW: Color = Color::rgb(0.82, 0.56, 0.18);
const WOOD_DARK: Color = Color::rgb(0.15, 0.12, 0.09);
const RUBBER: Color = Color::rgb(0.055, 0.065, 0.068);

fn bounds(asset: &mut GeneratedAsset, min: Vector3, max: Vector3, color: Color, surface: Surface) {
    asset.add_surface(
        Primitive::Box,
        (min + max) * 0.5,
        max - min,
        Quaternion::IDENTITY,
        color,
        surface,
    );
}

fn cylinder(
    asset: &mut GeneratedAsset,
    center: Vector3,
    radius: f32,
    height: f32,
    color: Color,
    surface: Surface,
) {
    asset.add_surface(
        Primitive::Cylinder,
        center,
        Vector3::new(radius * 2.0, height, radius * 2.0),
        Quaternion::IDENTITY,
        color,
        surface,
    );
}

fn beam(asset: &mut GeneratedAsset, from: Vector3, to: Vector3, width: f32, color: Color) {
    asset.beam(from, to, width, color);
}

pub(super) fn bollard(asset: &mut GeneratedAsset, at: Vector3, seed: usize) {
    // Source P3(): cast steel pedestal with a rusty bolted foot, waisted
    // lathe body and transverse horns. The segmented profile preserves the
    // original silhouette without adding a renderer-specific mesh slot.
    cylinder(
        asset,
        at + Vector3::new(0.0, 0.0225, 0.0),
        0.34,
        0.045,
        STEEL_DARK,
        Surface::STEEL,
    );
    cylinder(
        asset,
        at + Vector3::new(0.0, 0.003, 0.0),
        0.37,
        0.006,
        STEEL_RUST,
        Surface::STEEL,
    );
    for bolt in 0..6 {
        let angle = bolt as f32 * std::f32::consts::TAU / 6.0 + 0.3;
        let point = Vector3::new(angle.cos() * 0.285, 0.0, angle.sin() * 0.285);
        cylinder(
            asset,
            at + point + Vector3::new(0.0, 0.058, 0.0),
            0.026,
            0.03,
            STEEL_RUST,
            Surface::STEEL,
        );
        cylinder(
            asset,
            at + point + Vector3::new(0.0, 0.08, 0.0),
            0.013,
            0.022,
            STEEL_WORN,
            Surface::STEEL,
        );
    }
    let profile = [
        (0.045, 0.25),
        (0.08, 0.21),
        (0.16, 0.165),
        (0.27, 0.145),
        (0.36, 0.15),
        (0.43, 0.17),
        (0.50, 0.19),
        (0.57, 0.17),
        (0.60, 0.10),
        (0.602, 0.02),
    ];
    for pair in profile.windows(2) {
        let (y0, r0) = pair[0];
        let (y1, r1) = pair[1];
        let variation = 0.94 + ((seed * 17 + pair.len()) % 7) as f32 * 0.01;
        cylinder(
            asset,
            at + Vector3::new(0.0, (y0 + y1) * 0.5, 0.0),
            (r0 + r1) * 0.5 * variation,
            y1 - y0,
            STEEL_WORN,
            Surface::STEEL,
        );
    }
    // The source crossbar is a horizontal, rounded 500mm cylinder.
    asset.add_surface(
        Primitive::Cylinder,
        at + Vector3::new(0.0, 0.485, 0.0),
        Vector3::new(0.21, 0.50, 0.23),
        Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
        STEEL_WORN,
        Surface::STEEL,
    );
    for side in [-1.0_f32, 1.0] {
        asset.add_surface(
            Primitive::Sphere,
            at + Vector3::new(side * 0.25, 0.485, 0.0),
            Vector3::new(0.12, 0.216, 0.216),
            Quaternion::IDENTITY,
            STEEL_WORN,
            Surface::STEEL,
        );
        asset.add_surface(
            Primitive::Cylinder,
            at + Vector3::new(side * 0.235, 0.485, 0.0),
            Vector3::new(0.25, 0.25, 0.03),
            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
            STEEL_RUST,
            Surface::STEEL,
        );
    }
}

fn quay_surface(asset: &mut GeneratedAsset) {
    let x = SOURCE_QUAY_X;
    let h = SOURCE_LADDER_Z;
    let ladder_low = h - 0.42;
    let ladder_high = h + 0.42;
    // Source cb() deck slabs stop either side of the ladder opening.
    for (z0, z1) in [(-31.0_f32, ladder_low), (ladder_high, 29.0)] {
        bounds(
            asset,
            Vector3::new(x - 0.65, -0.70, z0),
            Vector3::new(x, 0.028, z1),
            CONCRETE,
            Surface::CONCRETE,
        );
        bounds(
            asset,
            Vector3::new(x - 0.55, -4.20, z0),
            Vector3::new(x - 0.02, -0.70, z1),
            CONCRETE_DIRTY,
            Surface::CONCRETE,
        );
        bounds(
            asset,
            Vector3::new(x - 0.07, -0.16, z0),
            Vector3::new(x + 0.022, 0.036, z1),
            STEEL_WORN,
            Surface::STEEL,
        );
        bounds(
            asset,
            Vector3::new(x - 0.66, 0.0, z0),
            Vector3::new(x - 0.50, 0.032, z1),
            PAINT_YELLOW,
            Surface::PAINTED_METAL,
        );
    }
    bounds(
        asset,
        Vector3::new(x - 0.65, -0.70, ladder_low),
        Vector3::new(x - 0.38, 0.028, ladder_high),
        CONCRETE,
        Surface::CONCRETE,
    );
    bounds(
        asset,
        Vector3::new(x - 0.55, -4.20, ladder_low),
        Vector3::new(x - 0.38, -0.70, ladder_high),
        CONCRETE_DIRTY,
        Surface::CONCRETE,
    );
    for z in [ladder_low, ladder_high] {
        bounds(
            asset,
            Vector3::new(x - 0.38, -0.16, z - 0.02),
            Vector3::new(x + 0.02, 0.034, z + 0.02),
            STEEL_WORN,
            Surface::STEEL,
        );
    }
}

fn boat_station_ladder(asset: &mut GeneratedAsset) {
    let x = SOURCE_QUAY_X - 0.12;
    let h = SOURCE_LADDER_Z;
    for side in [-1.0_f32, 1.0] {
        let z = h + side * 0.26;
        let path = [
            Vector3::new(x, -3.9, z),
            Vector3::new(x, 0.2, z),
            Vector3::new(x, 0.95, z),
            Vector3::new(x - 0.12, 1.12, z),
            Vector3::new(x - 0.50, 1.12, z),
            Vector3::new(x - 0.62, 0.95, z),
            Vector3::new(x - 0.62, 0.03, z),
        ];
        for segment in path.windows(2) {
            beam(asset, segment[0], segment[1], 0.048, PAINT_YELLOW);
        }
        bounds(
            asset,
            Vector3::new(x - 0.68, 0.028, z - 0.06),
            Vector3::new(x - 0.56, 0.040, z + 0.06),
            STEEL_DARK,
            Surface::STEEL,
        );
    }
    let mut y = -3.7;
    while y < 0.0 {
        beam(
            asset,
            Vector3::new(x, y, h - 0.26),
            Vector3::new(x, y, h + 0.26),
            0.028,
            STEEL_GALV,
        );
        y += 0.30;
    }
    for y in [-3.0_f32, -1.6, -0.3] {
        for side in [-1.0_f32, 1.0] {
            beam(
                asset,
                Vector3::new(x, y, h + side * 0.26),
                Vector3::new(x - 0.38, y, h + side * 0.26),
                0.024,
                STEEL_GALV,
            );
        }
    }
    for z in [h - 2.6, h - 0.9, h + 0.9, h + 2.6] {
        cylinder(
            asset,
            Vector3::new(x - 0.70, 0.525, z),
            0.032,
            1.05,
            PAINT_YELLOW,
            Surface::PAINTED_METAL,
        );
        cylinder(
            asset,
            Vector3::new(x - 0.70, 0.01, z),
            0.09,
            0.02,
            STEEL_DARK,
            Surface::STEEL,
        );
        cylinder(
            asset,
            Vector3::new(x - 0.70, 1.06, z),
            0.045,
            0.03,
            STEEL_DARK,
            Surface::STEEL,
        );
    }
    for (z0, z1) in [(h - 2.6, h - 0.9), (h + 0.9, h + 2.6)] {
        for y in [0.98_f32, 0.55] {
            let middle = (z0 + z1) * 0.5;
            let points = [
                Vector3::new(x - 0.70, y, z0),
                Vector3::new(x - 0.70, y - 0.10, middle - 0.30),
                Vector3::new(x - 0.70, y - 0.12, middle + 0.30),
                Vector3::new(x - 0.70, y, z1),
            ];
            for segment in points.windows(2) {
                beam(asset, segment[0], segment[1], 0.024, STEEL_GALV);
            }
        }
    }
}

fn wall_fenders(asset: &mut GeneratedAsset, quality: Quality) {
    let x = SOURCE_QUAY_X;
    let mut z = -27.5_f32;
    let mut index = 0usize;
    while z < 28.0 {
        if (z - SOURCE_LADDER_Z).abs() >= 2.0 {
            bounds(
                asset,
                Vector3::new(x, -3.9, z - 0.16),
                Vector3::new(x + 0.20, -0.25, z + 0.16),
                WOOD_DARK,
                Surface::new(0.86, 0.02, 0.12, 0.0),
            );
            bounds(
                asset,
                Vector3::new(x - 0.01, -0.50, z - 0.20),
                Vector3::new(x + 0.215, -0.42, z + 0.20),
                STEEL_DARK,
                Surface::STEEL,
            );
            bounds(
                asset,
                Vector3::new(x - 0.01, -2.40, z - 0.20),
                Vector3::new(x + 0.215, -2.32, z + 0.20),
                STEEL_DARK,
                Surface::STEEL,
            );
        }
        let tire_z = z + 2.4;
        if quality != Quality::Low && (tire_z - SOURCE_LADDER_Z).abs() >= 1.6 && tire_z <= 27.5 {
            let y = -0.85 - (index % 3) as f32 * 0.18;
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(x + 0.17, y, tire_z),
                Vector3::new(0.24, 0.48, 0.48),
                Quaternion::IDENTITY,
                RUBBER,
                Surface::RUBBER,
            );
            for side in [-1.0_f32, 1.0] {
                beam(
                    asset,
                    Vector3::new(x - 0.02, 0.02, tire_z + side * 0.30),
                    Vector3::new(x + 0.17, y + 0.36, tire_z + side * 0.16),
                    0.022,
                    STEEL_GALV,
                );
            }
            bounds(
                asset,
                Vector3::new(x - 0.11, 0.025, tire_z - 0.40),
                Vector3::new(x - 0.01, 0.055, tire_z + 0.40),
                STEEL_DARK,
                Surface::STEEL,
            );
        }
        z += 5.0;
        index += 1;
    }
}

fn mooring_bollards(asset: &mut GeneratedAsset) {
    for (index, z) in SOURCE_MOORING_Z.into_iter().enumerate() {
        bollard(asset, Vector3::new(SOURCE_QUAY_X - 0.8, 0.0, z), index);
    }
    // Yellow curb blocks fill the source gaps between mooring bollards.
    let mut intervals: Vec<(f32, f32)> = SOURCE_MOORING_Z
        .iter()
        .map(|z| (z - 1.1, z + 1.1))
        .collect();
    intervals.push((SOURCE_LADDER_Z - 3.0, SOURCE_LADDER_Z + 3.0));
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cursor = -29.7_f32;
    for (start, end) in intervals.into_iter().chain([(27.7, 28.0)]) {
        if start - cursor > 1.0 {
            bounds(
                asset,
                Vector3::new(SOURCE_QUAY_X - 0.40, 0.12, cursor),
                Vector3::new(SOURCE_QUAY_X - 0.20, 0.30, start),
                PAINT_YELLOW,
                Surface::PAINTED_METAL,
            );
            let mut mark = cursor + 0.3;
            while mark < start {
                bounds(
                    asset,
                    Vector3::new(SOURCE_QUAY_X - 0.42, 0.028, mark - 0.12),
                    Vector3::new(SOURCE_QUAY_X - 0.18, 0.12, mark + 0.12),
                    STEEL_DARK,
                    Surface::STEEL,
                );
                mark += 1.6;
            }
        }
        cursor = cursor.max(end);
    }
}

fn quay_rails(asset: &mut GeneratedAsset) {
    for x in SOURCE_RAIL_X {
        bounds(
            asset,
            Vector3::new(x - 0.19, 0.0, -29.6),
            Vector3::new(x + 0.19, 0.007, 27.6),
            STEEL_DARK,
            Surface::STEEL,
        );
        bounds(
            asset,
            Vector3::new(x - 0.075, 0.0, -29.6),
            Vector3::new(x + 0.075, 0.018, 27.6),
            STEEL_RUST,
            Surface::STEEL,
        );
        bounds(
            asset,
            Vector3::new(x - 0.037, 0.0, -29.6),
            Vector3::new(x + 0.037, 0.034, 27.6),
            STEEL_WORN,
            Surface::STEEL,
        );
        let mut z = -29.2_f32;
        while z < 27.5 {
            for side in [-1.0_f32, 1.0] {
                bounds(
                    asset,
                    Vector3::new(x + side * 0.115 - 0.035, 0.001, z - 0.05),
                    Vector3::new(x + side * 0.115 + 0.035, 0.023, z + 0.05),
                    STEEL_DARK,
                    Surface::STEEL,
                );
            }
            z += 0.9;
        }
        for (z, direction) in [(-29.25_f32, 1.0_f32), (27.25, -1.0)] {
            bounds(
                asset,
                Vector3::new(x - 0.28, 0.0, z - 0.30),
                Vector3::new(x + 0.28, 0.75, z + 0.30),
                PAINT_YELLOW,
                Surface::PAINTED_METAL,
            );
            bounds(
                asset,
                Vector3::new(x - 0.16, 0.30, z + direction * 0.30 - 0.42),
                Vector3::new(x + 0.16, 0.62, z + direction * 0.30 + 0.42),
                RUBBER,
                Surface::RUBBER,
            );
            bounds(
                asset,
                Vector3::new(x - 0.34, 0.0, z - 0.38),
                Vector3::new(x + 0.34, 0.04, z + 0.38),
                STEEL_DARK,
                Surface::STEEL,
            );
        }
    }
}

impl GenerateAsset for SourceQuay {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        quay_surface(&mut asset);
        boat_station_ladder(&mut asset);
        wall_fenders(&mut asset, ctx.quality);
        mooring_bollards(&mut asset);
        quay_rails(&mut asset);
        asset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::assets::pcg::generate;

    #[test]
    fn source_quay_has_six_mooring_bollards_and_both_longitudinal_rails() {
        let low = generate(&SourceQuay, 2026, Quality::Low);
        let high = generate(&SourceQuay, 2026, Quality::High);
        assert!(low.len() > 180 && low.len() < 1_000);
        assert!(high.len() > low.len());
        let bollard_centers = SOURCE_MOORING_Z.map(|z| Vector3::new(SOURCE_QUAY_X - 0.8, 0.0, z));
        for center in bollard_centers {
            assert!(low.parts.iter().any(|part| {
                let at = part.transform.w_axis.truncate();
                (at.x - center.x).abs() < 0.001
                    && (at.z - center.z).abs() < 0.001
                    && part.transform.x_axis.length() > 0.6
            }));
        }
        for x in SOURCE_RAIL_X {
            assert!(low.parts.iter().any(|part| {
                let at = part.transform.w_axis.truncate();
                (at.x - x).abs() < 0.001 && part.transform.z_axis.length() > 50.0
            }));
        }
        assert!(low.parts.iter().all(|part| part.transform.is_finite()));
    }

    #[test]
    fn source_quay_ladder_is_centered_on_boat_station_four() {
        let low = generate(&SourceQuay, 2026, Quality::Low);
        let ladder_parts = low
            .parts
            .iter()
            .filter(|part| {
                let at = part.transform.w_axis.truncate();
                (at.z - SOURCE_LADDER_Z).abs() < 0.27
                    && (at.x - (SOURCE_QUAY_X - 0.12)).abs() < 0.02
            })
            .count();
        assert!(ladder_parts >= 10, "ladder parts: {ladder_parts}");
        assert!(low.parts.iter().any(|part| {
            part.surface == Surface::CONCRETE
                && (part.transform.w_axis.z - SOURCE_LADDER_Z).abs() < 0.5
        }));
    }
}
