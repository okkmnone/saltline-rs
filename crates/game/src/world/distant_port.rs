//! Source-only visual industrial backdrop beyond the player collision map.
//! The browser's Mb() owns long cargo-block bands, gantries, tall cranes and
//! a skyline stretching hundreds of metres. The port was previously empty
//! beyond the playable fence; these visual-only instances do not make the
//! simulation or navmesh enormous.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub(crate) const SOURCE_GANTRIES: [(f32, f32); 5] = [
    (-61.0, -52.06),
    (-61.0, 41.10),
    (-103.0, -10.14),
    (-6.0, -62.60),
    (-12.0, 60.10),
];
/// Browser Mb().mb() stores the crane run along world Z; the old native
/// port accidentally put these values on X and collapsed every crane to Z=23.5.
pub(crate) const SOURCE_OFFSHORE_CRANES: [(f32, f32, bool, [f32; 3]); 8] = [
    (-132.0, 1.15, true, [0.14, 0.17, 0.21]),
    (-186.0, 1.25, false, [0.14, 0.17, 0.21]),
    (-252.0, 1.35, true, [0.26, 0.12, 0.06]),
    (-336.0, 1.40, false, [0.26, 0.12, 0.06]),
    (128.0, 1.20, false, [0.14, 0.17, 0.21]),
    (182.0, 1.30, true, [0.24, 0.25, 0.27]),
    (250.0, 1.40, false, [0.24, 0.25, 0.27]),
    (330.0, 1.45, true, [0.26, 0.12, 0.06]),
];
pub struct DistantHarbor;

const STEEL: Color = Color::rgb(0.20, 0.23, 0.25);
const DARK: Color = Color::rgb(0.11, 0.14, 0.16);
const RUST: Color = Color::rgb(0.25, 0.17, 0.13);
const GREY: Color = Color::rgb(0.37, 0.39, 0.38);
const HAZE: Color = Color::rgb(0.26, 0.30, 0.31);
const PAINTED: Surface = Surface::PAINTED_METAL;
const YELLOW: Color = Color::rgb(0.78, 0.56, 0.14);

fn cuboid(out: &mut GeneratedAsset, p: Vector3, size: Vector3, color: Color, surface: Surface) {
    out.material_box(p, size, color, surface);
}
fn cable(out: &mut GeneratedAsset, a: Vector3, b: Vector3, diameter: f32, color: Color) {
    out.beam(a, b, diameter, color);
}

fn row_cargo(model: &mut GeneratedAsset, ctx: &mut GenerationContext, quality: Quality) {
    const LANES_B: [f32; 8] = [-48.6, -61.2, -73.8, -90.5, -103.1, -115.7, -132.0, -144.6];
    const LANES_M: [f32; 4] = [-40.1, -53.4, -66.7, -80.0];
    const PALETTE: [[f32; 3]; 8] = [
        [0.62, 0.17, 0.13],
        [0.17, 0.29, 0.50],
        [0.20, 0.42, 0.30],
        [0.78, 0.36, 0.12],
        [0.80, 0.62, 0.16],
        [0.82, 0.83, 0.80],
        [0.40, 0.43, 0.47],
        [0.16, 0.42, 0.45],
    ];
    let groups: [(&[f32], f32, f32, usize, bool); 4] = [
        (&LANES_B, -4.9, -112.0, 15, true),
        (&LANES_B, 14.9, 112.0, 15, true),
        (&LANES_M, -36.4, -110.0, 12, false),
        (&LANES_M, 33.9, 110.0, 12, false),
    ];
    for (lanes, start_z, end_z, door_rows, west) in groups {
        let direction = if end_z < start_z { -1.0_f32 } else { 1.0 };
        let mut z = start_z;
        let mut row = 0usize;
        while if direction < 0.0 {
            z >= end_z
        } else {
            z <= end_z
        } {
            // Source y(): five occupied rows in every eight-row weather gap.
            if (1..=5).contains(&(row % 8)) {
                for (lane, x) in lanes.iter().copied().enumerate() {
                    let smooth = ((x * 0.04 + 3.0).sin() + (z * 0.05 + 7.0).cos()) * 0.25 + 0.5;
                    let noise = ctx.f32(-1.2, 1.2);
                    let mut count = (0.2 + smooth * 5.4 + noise).round().clamp(0.0, 5.0) as usize;
                    if row == 1 {
                        count = count.max(2);
                    } else if ctx.f32(0.0, 1.0) < 0.07 {
                        count = 0;
                    }
                    for tier in 0..count {
                        let jitter_x = ctx.f32(-0.11, 0.11);
                        let jitter_z = ctx.f32(-0.10, 0.10);
                        let yaw = ctx.f32(-0.012, 0.012);
                        let palette_index =
                            ctx.f32(0.0, PALETTE.len() as f32).floor() as usize % PALETTE.len();
                        let brightness = 0.80 + ctx.f32(0.0, 0.40);
                        let rgb = PALETTE[palette_index].map(|channel| channel * brightness);
                        let paint = Color::rgb(rgb[0], rgb[1], rgb[2]);
                        let center =
                            Vector3::new(x + jitter_x, tier as f32 * 2.62 + 1.295, z + jitter_z);
                        let rotation = Quaternion::from_rotation_y(yaw);
                        model.add_surface(
                            Primitive::Box,
                            center,
                            Vector3::new(12.19, 2.59, 2.44),
                            rotation,
                            paint,
                            PAINTED,
                        );
                        // Only the near rows carry the source's corrugation and
                        // end hardware; distant tiers remain merged silhouettes.
                        let near = (x + 5.0).abs() - 40.0 < 55.0 && z.abs() - 30.0 < 55.0;
                        if quality != Quality::Low && near {
                            let rib_spacing = if quality == Quality::High { 5.0 } else { 2.30 };
                            for side in [-1.0_f32, 1.0] {
                                let mut rx: f32 = -5.65;
                                while rx < 5.65 {
                                    let shade = if (row + lane + tier + rx.abs() as usize)
                                        .is_multiple_of(7)
                                    {
                                        DARK
                                    } else {
                                        paint.mix(DARK, 0.22)
                                    };
                                    model.material_box(
                                        center + rotation * Vector3::new(rx, 0.0, side * 1.225),
                                        Vector3::new(0.035, 2.40, 0.035),
                                        shade,
                                        Surface::STEEL,
                                    );
                                    rx += rib_spacing;
                                }
                            }
                            if row < door_rows {
                                let door_x = if west { -6.12 } else { 6.12 };
                                model.material_box(
                                    center + rotation * Vector3::new(door_x, 0.0, 0.0),
                                    Vector3::new(0.055, 2.45, 2.30),
                                    paint.mix(DARK, 0.30),
                                    Surface::PAINTED_METAL,
                                );
                                for side in [-0.55_f32, 0.55] {
                                    model.material_box(
                                        center
                                            + rotation
                                                * Vector3::new(
                                                    door_x + if west { -0.04 } else { 0.04 },
                                                    0.0,
                                                    side,
                                                ),
                                        Vector3::new(0.045, 2.30, 0.035),
                                        GREY,
                                        Surface::STEEL,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            row += 1;
            z += direction * 2.62;
        }
    }
}
fn pier_gantry(model: &mut GeneratedAsset, at: Vector3) {
    // Mb().S: massive source gantries with 20.2m rails, 3D diagonal
    // transverse braces, cab and an open central container passage.
    for x in [-7.5_f32, 7.5] {
        for z in [-9.5_f32, 9.5] {
            cuboid(
                model,
                at + Vector3::new(x, 9.55, z),
                Vector3::new(0.72, 19.1, 0.74),
                GREY,
                Surface::STEEL,
            );
            cable(
                model,
                at + Vector3::new(x, 4.5, z),
                at + Vector3::new(x * 0.7, 18.8, z),
                0.11,
                DARK,
            );
        }
    }
    for z in [-9.5_f32, 9.5] {
        cuboid(
            model,
            at + Vector3::new(0.0, 19.5, z),
            Vector3::new(18.6, 1.25, 0.77),
            GREY,
            Surface::STEEL,
        );
        for x in [-6.5_f32, 6.5] {
            cable(
                model,
                at + Vector3::new(x, 19.4, z),
                at + Vector3::new(x * 0.67, 16.5, z),
                0.10,
                HAZE,
            );
        }
    }
    for x in [-3.3_f32, 3.3] {
        cuboid(
            model,
            at + Vector3::new(x, 20.95, 0.0),
            Vector3::new(0.48, 1.75, 29.2),
            STEEL,
            Surface::STEEL,
        );
    }
    cuboid(
        model,
        at + Vector3::new(0.0, 22.22, 2.0),
        Vector3::new(8.0, 1.1, 4.6),
        STEEL,
        PAINTED,
    );
    cuboid(
        model,
        at + Vector3::new(-0.6, 23.7, 2.0),
        Vector3::new(4.0, 2.2, 3.2),
        HAZE,
        Surface::STEEL,
    );
    for x in [-2.2_f32, 2.2] {
        cable(
            model,
            at + Vector3::new(x, 21.9, 0.0),
            at + Vector3::new(x, 16.8, 0.0),
            0.045,
            DARK,
        );
    }
}
fn offshore_crane(model: &mut GeneratedAsset, z: f32, scale: f32, up: bool, tint: [f32; 3]) {
    // Exact Mb().mb() anchor convention: x=23.5, z=the authored run station.
    let origin = Vector3::new(23.5, 0.0, z);
    let frame = Color::rgb(tint[0], tint[1], tint[2]);
    let scaled = |p: Vector3| origin + p * scale;
    let beam_box = |model: &mut GeneratedAsset, lo: Vector3, hi: Vector3, color: Color| {
        let center = (lo + hi) * 0.5;
        cuboid(
            model,
            scaled(center),
            Vector3::new(
                (hi.x - lo.x).abs(),
                (hi.y - lo.y).abs(),
                (hi.z - lo.z).abs(),
            ) * scale,
            color,
            Surface::STEEL,
        );
    };
    for x in [-5.0_f32, 5.0] {
        for z_side in [-5.4_f32, 5.4] {
            cuboid(
                model,
                scaled(Vector3::new(x, 12.0, z_side)),
                Vector3::new(1.2, 24.0, 1.2) * scale,
                frame,
                Surface::STEEL,
            );
        }
    }
    for z_side in [-5.4_f32, 5.4] {
        beam_box(
            model,
            Vector3::new(-5.0, 12.5, z_side - 0.45),
            Vector3::new(5.0, 13.5, z_side + 0.45),
            frame,
        );
        beam_box(
            model,
            Vector3::new(-5.0, 23.0, z_side - 0.4),
            Vector3::new(5.0, 23.8, z_side + 0.4),
            frame,
        );
        model.beam(
            scaled(Vector3::new(-5.0, 13.5, z_side)),
            scaled(Vector3::new(5.0, 23.0, z_side)),
            0.20 * scale,
            STEEL,
        );
    }
    for x in [-5.0_f32, 5.0] {
        beam_box(
            model,
            Vector3::new(x - 0.45, 12.5, -5.4),
            Vector3::new(x + 0.45, 13.5, 5.4),
            frame,
        );
        beam_box(
            model,
            Vector3::new(x - 0.45, 22.8, -5.4),
            Vector3::new(x + 0.45, 23.8, 5.4),
            frame,
        );
        beam_box(
            model,
            Vector3::new(x - 0.45, 3.6, -5.4),
            Vector3::new(x + 0.45, 4.6, 5.4),
            frame,
        );
    }
    // Rear boom and cab, shared by both raised and lowered crane variants.
    beam_box(
        model,
        Vector3::new(-11.5, 21.2, -2.3),
        Vector3::new(6.3, 22.8, 2.3),
        frame,
    );
    beam_box(
        model,
        Vector3::new(-10.9, 22.8, -2.9),
        Vector3::new(-3.1, 26.0, 2.9),
        GREY,
    );
    for side in [-1.0_f32, 1.0] {
        model.beam(
            scaled(Vector3::new(5.0, 23.8, side * 5.4)),
            scaled(Vector3::new(4.1, 30.0, side * 1.5)),
            0.30 * scale,
            STEEL,
        );
        model.beam(
            scaled(Vector3::new(-5.0, 23.8, side * 5.4)),
            scaled(Vector3::new(4.1, 30.0, side * 1.5)),
            0.25 * scale,
            STEEL,
        );
    }
    beam_box(
        model,
        Vector3::new(3.6, 29.6, -2.0),
        Vector3::new(4.6, 30.4, 2.0),
        GREY,
    );
    // Main jib: raised on four source cranes, horizontal on the other four.
    if up {
        model.beam(
            scaled(Vector3::new(6.6, 22.0, 0.0)),
            scaled(Vector3::new(10.5, 52.0, 0.0)),
            2.3 * scale,
            frame,
        );
        model.beam(
            scaled(Vector3::new(4.1, 30.0, 0.0)),
            scaled(Vector3::new(9.4, 44.0, 0.0)),
            0.15 * scale,
            STEEL,
        );
    } else {
        beam_box(
            model,
            Vector3::new(6.6, 21.2, -2.3),
            Vector3::new(38.5, 22.8, 2.3),
            frame,
        );
        model.beam(
            scaled(Vector3::new(4.1, 30.0, 0.0)),
            scaled(Vector3::new(20.5, 24.3, 0.0)),
            0.15 * scale,
            STEEL,
        );
        model.beam(
            scaled(Vector3::new(4.1, 30.0, 0.0)),
            scaled(Vector3::new(34.5, 24.3, 0.0)),
            0.15 * scale,
            STEEL,
        );
        beam_box(
            model,
            Vector3::new(15.0, 18.3, 2.4),
            Vector3::new(19.5, 22.2, 4.4),
            GREY,
        );
    }
    // Source cable runs, maintenance ladder and spreader trolley.
    for x in [15.4_f32, 22.0, 25.2, 34.6, 39.2] {
        for side in [-1.0_f32, 1.0] {
            model.beam(
                scaled(Vector3::new(x, 21.8, side * 2.3)),
                scaled(Vector3::new(x, 21.2, side * 2.3)),
                0.055 * scale,
                DARK,
            );
        }
    }
    let spreader_x = 17.5;
    for side in [-1.0_f32, 1.0] {
        model.beam(
            scaled(Vector3::new(spreader_x, 22.8, side * 2.3)),
            scaled(Vector3::new(spreader_x, 20.7, side * 2.3)),
            0.035 * scale,
            DARK,
        );
    }
    beam_box(
        model,
        Vector3::new(spreader_x - 6.1, 20.55, -1.0),
        Vector3::new(spreader_x + 6.1, 20.85, 1.0),
        YELLOW,
    );
    if up {
        model.beam(
            scaled(Vector3::new(10.5, 52.0, 0.0)),
            scaled(Vector3::new(10.5, 44.0, 0.0)),
            0.10 * scale,
            DARK,
        );
    }
}
fn skyline(model: &mut GeneratedAsset) {
    // Source Mb().q() warehouse silhouettes: the original four remote piers.
    for (x0, x1, z0, z1, h, color) in [
        (34.0, 62.0, 140.0, 345.0, 11.0, Color::rgb(0.10, 0.13, 0.20)),
        (
            34.0,
            58.0,
            -360.0,
            -205.0,
            10.0,
            Color::rgb(0.20, 0.08, 0.07),
        ),
        (
            470.0,
            500.0,
            -190.0,
            -40.0,
            9.0,
            Color::rgb(0.12, 0.14, 0.17),
        ),
        (
            600.0,
            626.0,
            160.0,
            300.0,
            9.0,
            Color::rgb(0.16, 0.12, 0.10),
        ),
    ] {
        let center = Vector3::new((x0 + x1) * 0.5, (h - 1.6) * 0.5, (z0 + z1) * 0.5);
        let size = Vector3::new(x1 - x0, h + 1.6, z1 - z0);
        cuboid(model, center, size, color, Surface::CONCRETE);
        cuboid(
            model,
            Vector3::new(center.x, h + 0.2, center.z),
            Vector3::new(size.x + 1.0, 0.5, size.z + 1.0),
            GREY,
            Surface::STEEL,
        );
        for x in [x0 + 1.0, x1 - 1.0] {
            for z in [z0 + 2.0, z1 - 2.0] {
                cuboid(
                    model,
                    Vector3::new(x, h * 0.5, z),
                    Vector3::new(0.45, h, 0.45),
                    DARK,
                    Surface::STEEL,
                );
            }
        }
        for x in (x0 as i32 + 3..x1 as i32 - 2).step_by(5) {
            cuboid(
                model,
                Vector3::new(x as f32, h + 0.55, (z0 + z1) * 0.5),
                Vector3::new(0.18, 0.6, size.z),
                GREY,
                Surface::STEEL,
            );
        }
    }
    // The source repeats a low warehouse line along Z from +340 to -66.
    let mut z = 340.0_f32;
    while z > -66.0 {
        let x = 398.0 + (z * 0.013).sin() * 14.0;
        let width = 12.0 + (z * 0.037).sin().abs() * 4.0;
        let depth = 9.0 + (z * 0.021).cos().abs() * 5.0;
        let height = 4.2 + (z * 0.017).sin().abs() * 2.2;
        cuboid(
            model,
            Vector3::new(x, 0.3 + height * 0.5, z),
            Vector3::new(width, height, depth),
            HAZE,
            Surface::CONCRETE,
        );
        cuboid(
            model,
            Vector3::new(x, 0.3 + height + 0.25, z),
            Vector3::new(width + 0.8, 0.35, depth + 0.8),
            GREY,
            Surface::STEEL,
        );
        z -= 12.5;
    }
    // Distant stacks, tower cranes and chimneys visible above the port sheds.
    for (x, z, h, w, d) in [
        (300.0, -470.0, 96.0, 3.0, 3.0),
        (468.0, -475.0, 70.0, 3.0, 3.0),
        (70.0, -455.0, 16.0, 70.0, 30.0),
        (290.0, -445.0, 22.0, 30.0, 18.0),
        (570.0, -450.0, 12.0, 60.0, 30.0),
        (450.0, -448.0, 28.0, 26.0, 14.0),
    ] {
        cuboid(
            model,
            Vector3::new(x, 2.2 + h * 0.5, z),
            Vector3::new(w, h, d),
            HAZE,
            Surface::CONCRETE,
        );
        if w < 5.0 {
            cuboid(
                model,
                Vector3::new(x, 2.2 + h * 0.85, z),
                Vector3::new(w + 0.5, 1.7, d + 0.5),
                RUST,
                PAINTED,
            );
        }
    }
    for (x, z, h) in [
        (-178.0, -70.0, 90.0),
        (-182.0, 40.0, 110.0),
        (-60.0, -150.0, 70.0),
        (-70.0, 150.0, 80.0),
    ] {
        cuboid(
            model,
            Vector3::new(x, 4.75, z),
            Vector3::new(h, 9.5, 32.0),
            DARK,
            PAINTED,
        );
        cuboid(
            model,
            Vector3::new(x, 11.4, z),
            Vector3::new(h, 3.0, 24.0),
            STEEL,
            Surface::STEEL,
        );
    }
}
impl GenerateAsset for DistantHarbor {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut result = GeneratedAsset::default();
        let quality = ctx.quality;
        row_cargo(&mut result, ctx, quality);
        for (x, z) in SOURCE_GANTRIES {
            pier_gantry(&mut result, Vector3::new(x, 0.0, z));
        }
        for (z, scale, up, tint) in SOURCE_OFFSHORE_CRANES {
            offshore_crane(&mut result, z, scale, up, tint);
        }
        skyline(&mut result);
        result
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    #[test]
    fn external_source_classes_are_present_and_seeded_without_colliders() {
        let low = generate(&DistantHarbor, 90417, Quality::Low);
        let same = generate(&DistantHarbor, 90417, Quality::Low);
        assert!(
            low.len() > 400 && low.len() < 5000,
            "source harbor instance count {}",
            low.len()
        );
        assert!(
            low.parts
                .iter()
                .zip(same.parts.iter())
                .all(|(a, b)| a.transform == b.transform)
        );
        for (x, z) in SOURCE_GANTRIES {
            assert!(
                low.parts.iter().any(|part| {
                    let p = part.transform.w_axis.truncate();
                    (p.x - x).abs() < 8.0 && (p.z - z).abs() < 10.0 && p.y > 15.0
                }),
                "gantry missing ({x},{z})"
            );
        }
        assert!(
            low.parts.iter().any(|p| {
                let v = p.transform.w_axis.truncate();
                v.x > 260.0 && v.z < -440.0 && v.y > 12.0
            }),
            "far shore skyline omitted"
        );
    }
}
