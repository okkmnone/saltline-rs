//! Source-authored offshore KITTIWAKE berth model.
//!
//! The original backdrop ship spans 63m along negative Z from the stern at
//! (41, -1.6, -9). This bounded, static PCG silhouette intentionally does not
//! introduce a water simulation or expensive moving offshore reflections.

use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::Vector3,
    world::scene::{Color, Primitive, Surface},
};

use super::source_materials::{HULL_PAINT_ID, HULL_RED_ID};

pub const SHIP_ORIGIN: Vector3 = Vector3::new(41.0, -1.6, -9.0);
pub const SHIP_LENGTH: f32 = 63.0;
pub const SHIP_BEAM: f32 = 16.0;

const HULL: Color = Color::rgb(0.25, 0.31, 0.34);
const WHITE: Color = Color::rgb(0.68, 0.70, 0.65);
const STEEL: Color = Color::rgb(0.22, 0.25, 0.27);
const DARK: Color = Color::rgb(0.075, 0.085, 0.09);

/// Vessel-specific authored prefab; engine has no knowledge of this identity.
pub struct Kittiwake;

/// Source KITTIWAKE stencil painted directly on curved hull sides.
fn paint_ship_name(model: &mut GeneratedAsset) {
    type Stroke = ((f32, f32), (f32, f32));
    const K: &[Stroke] = &[
        ((0.0, 0.0), (0.0, 1.0)),
        ((0.0, 0.5), (0.85, 1.0)),
        ((0.0, 0.5), (0.85, 0.0)),
    ];
    const I: &[Stroke] = &[
        ((0.0, 0.0), (0.8, 0.0)),
        ((0.4, 0.0), (0.4, 1.0)),
        ((0.0, 1.0), (0.8, 1.0)),
    ];
    const T: &[Stroke] = &[((0.0, 1.0), (0.9, 1.0)), ((0.45, 0.0), (0.45, 1.0))];
    const W: &[Stroke] = &[
        ((0.0, 1.0), (0.2, 0.0)),
        ((0.2, 0.0), (0.45, 0.58)),
        ((0.45, 0.58), (0.68, 0.0)),
        ((0.68, 0.0), (0.9, 1.0)),
    ];
    const A: &[Stroke] = &[
        ((0.0, 0.0), (0.43, 1.0)),
        ((0.43, 1.0), (0.88, 0.0)),
        ((0.2, 0.43), (0.66, 0.43)),
    ];
    const E: &[Stroke] = &[
        ((0.8, 0.0), (0.0, 0.0)),
        ((0.0, 0.0), (0.0, 1.0)),
        ((0.0, 1.0), (0.8, 1.0)),
        ((0.0, 0.53), (0.65, 0.53)),
    ];
    let glyphs = [K, I, T, T, I, W, A, K, E];
    for side in [-1.0_f32, 1.0] {
        for (index, strokes) in glyphs.into_iter().enumerate() {
            for &((x0, y0), (x1, y1)) in strokes {
                let pos = |x: f32, y: f32| {
                    super::ship_hull::station_point(
                        7.6 + index as f32 * 1.26 + x * 1.02,
                        10.25 + y * 1.7,
                        side,
                    ) + Vector3::X * side * 0.055
                };
                spar(model, pos(x0, y0), pos(x1, y1), 0.032, WHITE);
            }
        }
    }
}

/// Follow the lofted hull's upper strakes instead of adding cuboid facades.
fn side_strakes(model: &mut GeneratedAsset) {
    for side in [-1.0_f32, 1.0] {
        for height in [9.5_f32, 11.4] {
            let mut station = 4.0_f32;
            while station < 59.0 {
                let end = (station + 5.2).min(59.0);
                let pos = |s: f32| {
                    super::ship_hull::station_point(s, height, side) + Vector3::X * side * 0.075
                };
                spar(model, pos(station), pos(end), 0.035, STEEL);
                station = end;
            }
        }
    }
}

fn box_part(
    asset: &mut GeneratedAsset,
    at: Vector3,
    size: Vector3,
    color: Color,
    material: Surface,
) {
    asset.material_box(at, size, color, material);
}

fn spar(asset: &mut GeneratedAsset, from: Vector3, to: Vector3, radius: f32, color: Color) {
    asset.beam(from, to, radius * 2.0, color);
}

/// Browser vb(): accommodation is aft at world Z=-53..-66.5, not amidships.
fn source_accommodation(model: &mut GeneratedAsset) {
    let local = |p: Vector3| p - SHIP_ORIGIN;
    let white = Color::rgb(0.92, 0.93, 0.92);
    let mut slab = |min: Vector3, max: Vector3, color: Color| {
        box_part(
            model,
            local((min + max) * 0.5),
            max - min,
            color,
            Surface::PAINTED_METAL,
        );
    };
    for (half_width, bottom, top, inset) in [
        (7.2, 13.0, 15.9, 0.0),
        (6.7, 15.9, 18.7, 0.5),
        (6.3, 18.7, 21.5, 1.0),
        (6.5, 21.5, 24.4, 1.5),
    ] {
        let rear = -66.5 + inset * 0.4;
        let front = -53.0 - inset;
        slab(
            Vector3::new(41.0 - half_width, bottom, rear),
            Vector3::new(41.0 + half_width, top, front),
            white,
        );
        slab(
            Vector3::new(41.0 - half_width - 0.7, top - 0.06, rear - 0.3),
            Vector3::new(41.0 + half_width + 0.7, top + 0.06, front + 1.0),
            Color::rgb(0.7, 0.72, 0.72),
        );
        if bottom < 21.0 {
            let mut z = front - 1.2;
            while z > -65.0 {
                for side in [-1.0, 1.0] {
                    let x = 41.0 + side * (half_width + 0.012);
                    slab(
                        Vector3::new(x - 0.012, bottom + 1.25, z - 0.33),
                        Vector3::new(x + 0.012, bottom + 1.85, z + 0.33),
                        DARK,
                    );
                }
                z -= 1.45;
            }
        }
    }
    slab(
        Vector3::new(34.7, 22.8, -54.51),
        Vector3::new(47.3, 23.75, -54.48),
        DARK,
    );
    for (min, max, color) in [
        (
            Vector3::new(39.3, 24.4, -64.9),
            Vector3::new(42.7, 29.3, -60.5),
            Color::rgb(0.2, 0.34, 0.5),
        ),
        (
            Vector3::new(39.28, 27.2, -64.92),
            Vector3::new(42.72, 28.1, -60.48),
            Color::rgb(0.9, 0.88, 0.8),
        ),
        (
            Vector3::new(39.25, 29.3, -64.95),
            Vector3::new(42.75, 30.3, -60.45),
            Color::rgb(0.07, 0.07, 0.08),
        ),
    ] {
        slab(min, max, color);
    }
    spar(
        model,
        local(Vector3::new(41.0, 24.46, -57.5)),
        local(Vector3::new(41.0, 32.96, -57.5)),
        0.16,
        white,
    );
    for (width, y) in [(2.4, 29.74), (1.3, 31.82)] {
        spar(
            model,
            local(Vector3::new(41.0 - width, y, -57.5)),
            local(Vector3::new(41.0 + width, y, -57.5)),
            0.06,
            white,
        );
    }
}

impl GenerateAsset for Kittiwake {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut model = GeneratedAsset::default();
        let high = ctx.quality != Quality::Low;
        // Source lofted lower red and upper slate hull, rendered as closed
        // indexed surfaces rather than dozens of rectangular boxes.
        for (shape, material) in [
            (Primitive::CustomD, HULL_PAINT_ID),
            (Primitive::CustomE, HULL_RED_ID),
        ] {
            model.add_surface(
                shape,
                Vector3::new(0.0, -11.0, 0.0),
                Vector3::ONE,
                engine::math::Quaternion::IDENTITY,
                Color::rgb(1.0, 1.0, 1.0),
                Surface::source_material(material, 1.0),
            );
        }
        // Hatches, railings and deck fittings are bounded by quality tier.
        let hatch_count = if high { 9 } else { 5 };
        for i in 0..hatch_count {
            let z = -26.0 - 3.7 * i as f32;
            box_part(
                &mut model,
                Vector3::new(0.0, 3.61, z),
                Vector3::new(6.8, 0.28, 2.45),
                HULL,
                Surface::PAINTED_METAL,
            );
            if high {
                box_part(
                    &mut model,
                    Vector3::new(0.0, 3.79, z),
                    Vector3::new(6.3, 0.1, 2.17),
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
        if high {
            for side in [-1.0_f32, 1.0] {
                for i in 0..28 {
                    let z = -5.0 - i as f32 * 2.0;
                    spar(
                        &mut model,
                        Vector3::new(side * 6.6, 3.5, z),
                        Vector3::new(side * 6.6, 4.5, z),
                        0.032,
                        STEEL,
                    );
                }
                spar(
                    &mut model,
                    Vector3::new(side * 6.6, 4.5, -4.0),
                    Vector3::new(side * 6.6, 4.5, -59.0),
                    0.035,
                    WHITE,
                );
            }
            for z in [-7.0, -59.0] {
                for side in [-1.0_f32, 1.0] {
                    model.emissive(
                        Primitive::Sphere,
                        Vector3::new(side * 6.5, 4.55, z),
                        Vector3::splat(0.2),
                        if side > 0.0 {
                            Color::rgb(0.12, 0.62, 0.32)
                        } else {
                            Color::rgb(0.7, 0.12, 0.1)
                        },
                        0.6,
                    );
                }
            }
        }
        // Existing deck hardware/superstructure was authored around a low
        // prototype deck. The source's ship sheer is ~13m above datum.
        // Raise fittings as one hierarchy; the loft is already in source space.
        let raise = engine::math::Matrix4x4::from_translation(Vector3::Y * 11.0);
        for part in &mut model.parts {
            part.transform = raise * part.transform;
        }
        source_accommodation(&mut model);
        side_strakes(&mut model);
        paint_ship_name(&mut model);
        // Visible freight blocks on the 63m ocean-going vessel must read as
        // separate ISO containers with doors, corrugation and corner fittings.
        let cargo = super::ship_cargo::ShipDeckCargo.generate(ctx);
        model.append(&cargo, engine::math::Matrix4x4::IDENTITY);
        model
    }
}

#[cfg(test)]
mod tests {
    use engine::{assets::pcg::generate, math::Matrix4x4, world::scene::Scene};

    use super::*;

    #[test]
    fn source_accommodation_occupies_aft_datum_without_prototype_deck_raise() {
        let mut model = GeneratedAsset::default();
        source_accommodation(&mut model);
        for (width, bottom, top, inset) in [
            (14.4, 13.0, 15.9, 0.0),
            (13.4, 15.9, 18.7, 0.5),
            (12.6, 18.7, 21.5, 1.0),
            (13.0, 21.5, 24.4, 1.5),
        ] {
            assert!(model.parts.iter().any(|part| {
                let (size, _, position) = part.transform.to_scale_rotation_translation();
                let world = position + SHIP_ORIGIN;
                (size.x - width).abs() < 1e-4
                    && (world.y - (bottom + top) * 0.5).abs() < 1e-4
                    && (world.z - (-119.5 - inset * 0.6) * 0.5).abs() < 1e-4
            }));
        }
        assert!(
            model
                .parts
                .iter()
                .all(|part| (part.transform.w_axis.truncate() + SHIP_ORIGIN).z < -52.0)
        );
    }

    #[test]
    fn source_63m_kittiwake_is_separate_from_generic_engine_starters() {
        assert_eq!(SHIP_ORIGIN, Vector3::new(41.0, -1.6, -9.0));
        assert_eq!(SHIP_LENGTH, 63.0);
        assert_eq!(SHIP_BEAM, 16.0);
        let low = generate(&Kittiwake, 90417, Quality::Low);
        let high = generate(&Kittiwake, 90417, Quality::High);
        assert!(low.len() > 400 && low.len() < 1000);
        assert!(high.len() > low.len());
        assert!(high.len() < 1400);
        let mut scene = Scene::default();
        high.instance(&mut scene, Matrix4x4::IDENTITY);
        assert_eq!(scene.count(), high.len());
        assert!(high.parts.iter().any(|part| part.emissive > 0.0));
        assert!(
            high.parts
                .iter()
                .all(|part| { part.transform.to_cols_array().iter().all(|n| n.is_finite()) })
        );
    }

    #[test]
    fn ship_generation_is_seed_deterministic() {
        let a = generate(&Kittiwake, 90417, Quality::High);
        let b = generate(&Kittiwake, 90417, Quality::High);
        assert_eq!(a.len(), b.len());
        for (left, right) in a.parts.iter().zip(b.parts.iter()) {
            assert_eq!(left.transform, right.transform);
            assert_eq!(left.color.0, right.color.0);
        }
        assert!(
            a.parts
                .iter()
                .all(|p| p.transform != engine::math::Matrix4x4::ZERO)
        );
    }
}
