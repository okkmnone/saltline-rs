//! Distinct weathered freight containers loaded on the 63 m KITTIWAKE.
//! Replaces anonymous deck cuboids with doors, continuous side corrugation,
//! upper/lower corner castings and weathered source-family paint.
//!
//! Ship deck cargo never participates in port mission collision/navigation.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

const STEEL: Color = Color::rgb(0.15, 0.18, 0.19);
const DARK: Color = Color::rgb(0.075, 0.085, 0.098);
const L: f32 = 6.06;
const W: f32 = 2.44;
const H: f32 = 2.59;

pub struct ShipDeckCargo;

fn iso_box(model: &mut GeneratedAsset, x: f32, y: f32, z: f32, color: Color, high: bool) {
    let rust = color.mix(Color::rgb(0.29, 0.14, 0.08), 0.28);
    let pale = color.mix(Color::rgb(0.61, 0.58, 0.50), 0.21);
    model.material_box(
        Vector3::new(x, y, z),
        Vector3::new(W, H, L),
        color,
        super::container_pcg::SOURCE_CONTAINER_SURFACE,
    );
    // Four different side/door materials keep the silhouette legible even in
    // fog. Both freight ends have a twin-door center seam and lock rods.
    for end in [-1.0_f32, 1.0] {
        let zz = z + end * (L * 0.5 + 0.016);
        model.material_box(
            Vector3::new(x, y, zz),
            Vector3::new(W - 0.16, H - 0.14, 0.026),
            pale,
            super::container_pcg::SOURCE_CONTAINER_SURFACE,
        );
        model.material_box(
            Vector3::new(x, y, zz + end * 0.018),
            Vector3::new(0.036, H - 0.19, 0.025),
            DARK,
            Surface::STEEL,
        );
        for side in [-0.51_f32, 0.51] {
            model.material_box(
                Vector3::new(x + side, y, zz + end * 0.029),
                Vector3::new(0.047, H - 0.24, 0.055),
                STEEL,
                Surface::STEEL,
            );
        }
        for side in [-1.08_f32, 1.08] {
            for up in [-1.16_f32, 1.16] {
                model.material_box(
                    Vector3::new(x + side, y + up, zz),
                    Vector3::new(0.16, 0.18, 0.19),
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
    }
    // Ribs in world-space along the two long flanks: the hull had literal
    // cubes here; the corrugated steel now has substantial depth and seams.
    let seams = if high { 13 } else { 7 };
    for flank in [-1.0_f32, 1.0] {
        let xx = x + flank * (W * 0.5 + 0.010);
        for rib in 0..seams {
            let dz = -L * 0.5 + 0.25 + (rib as f32 + 0.5) * (L - 0.5) / seams as f32;
            model.material_box(
                Vector3::new(xx, y, z + dz),
                Vector3::new(0.041, H - 0.19, 0.073),
                if rib % 5 == 0 { rust } else { color },
                Surface::PAINTED_METAL,
            );
        }
        // Stencilled line suggests container serial without HUD glyph overlays.
        model.material_box(
            Vector3::new(xx + flank * 0.018, y + 0.65, z - 1.35),
            Vector3::new(0.018, 0.092, 1.15),
            pale,
            Surface::PAINTED_METAL,
        );
    }
    // Visible rooftop compression channels, battered pale corner rails.
    for side in [-1.07_f32, 1.07] {
        model.material_box(
            Vector3::new(x + side, y + H * 0.5 + 0.013, z),
            Vector3::new(0.064, 0.028, L - 0.18),
            rust,
            Surface::STEEL,
        );
    }
    if high {
        // Roof grooves are visible from quay gantry viewpoints.
        for zoffset in [-2.0_f32, 0.0, 2.0] {
            model.add_surface(
                Primitive::Box,
                Vector3::new(x, y + H * 0.5 + 0.016, z + zoffset),
                Vector3::new(W - 0.19, 0.022, 0.044),
                Quaternion::IDENTITY,
                pale,
                Surface::PAINTED_METAL,
            );
        }
    }
}

impl GenerateAsset for ShipDeckCargo {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut model = GeneratedAsset::default();
        let colors = [
            Color::rgb(0.40, 0.21, 0.14), // oxidized red
            Color::rgb(0.19, 0.34, 0.37), // old harbor blue
            Color::rgb(0.40, 0.41, 0.29), // olive
            Color::rgb(0.50, 0.42, 0.23), // mustard
            Color::rgb(0.33, 0.35, 0.35), // galvanized
        ];
        for (row, z) in [-28.0_f32, -35.1, -42.2, -49.3, -56.4]
            .into_iter()
            .enumerate()
        {
            for (lane, x) in [-4.35_f32, 0.0, 4.35].into_iter().enumerate() {
                // Source deck rail and crane stations demand a staggered load
                // rather than a continuous solid stack hiding the rigging.
                if row == 0 && lane == 1 {
                    continue;
                }
                if row == 4 && lane == 0 {
                    continue;
                }
                let layers = if (row + lane) % 4 == 0 { 2 } else { 1 };
                for stack in 0..layers {
                    let color = colors[(row * 3 + lane + stack * 2) % colors.len()];
                    // Seat every container's bottom on the varying source hull
                    // sheer. The earlier fixed 13.14m deck embedded cargo in
                    // the tall loft by up to 1.5m near the bow.
                    let deck = super::ship_hull::deck_height(-z);
                    let y = deck + H * 0.5 + H * stack as f32 + 0.04;
                    iso_box(&mut model, x, y, z, color, ctx.quality != Quality::Low);
                }
            }
        }
        model
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    #[test]
    fn freighter_cargo_is_colored_corrugated_and_anchored_on_deck() {
        let a = generate(&ShipDeckCargo, 47, Quality::Low);
        let b = generate(&ShipDeckCargo, 47, Quality::Low);
        let high = generate(&ShipDeckCargo, 47, Quality::High);
        assert!(a.len() > 200 && a.len() < 800);
        assert!(high.len() > a.len());
        assert_eq!(a.len(), b.len());
        assert!(
            a.parts
                .iter()
                .zip(b.parts.iter())
                .all(|(l, r)| l.transform == r.transform)
        );
        assert!(a.parts.iter().any(|part| {
            let p = part.transform.w_axis.truncate();
            p.z < -48.0 && p.y > 14.0 && p.y < 21.0
        }));
        assert!(
            a.parts.iter().any(|part| {
                part.surface == crate::world::container_pcg::SOURCE_CONTAINER_SURFACE
            })
        );
        assert!(a.parts.iter().any(|p| p.surface == Surface::PAINTED_METAL));
        assert!(a.parts.iter().any(|p| p.surface == Surface::STEEL));
        let freight = a
            .parts
            .iter()
            .filter_map(|part| {
                let (size, _, center) = part.transform.to_scale_rotation_translation();
                ((size - Vector3::new(W, H, L)).length() < 0.01).then_some(center)
            })
            .collect::<Vec<_>>();
        assert!(freight.len() > 12);
        for location in freight {
            let bottom = location.y - H * 0.5;
            let deck = super::super::ship_hull::deck_height(-location.z);
            // Every ISO box rests on the station-varying deck, or is stacked
            // above another cargo box; none may be buried in the hull.
            assert!(bottom >= deck - 0.02, "container embedded below hull deck");
            assert!(bottom < deck + 2.0 * H + 0.2);
        }
    }
}
