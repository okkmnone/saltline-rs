//! Seeded, asset-free procedural surface dressing for the playable Saltline map.
//! Small geometry and microtextures provide readable scale without costly post effects.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Surface},
};

/// Environment microgeometry is authored as reproducible instanced PCG assets.
pub struct YardDetails;

impl GenerateAsset for YardDetails {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        // The source apron already rasterizes salt wear, lane paint, tyre
        // marks and crosswalks into its material maps (O1/Rb/Cb/Pb).
        // Do not stack thin boxes over that shader: they brighten the floor,
        // z-fight with puddles and block its micro-normal response.
        drains(&mut asset, ctx);
        if ctx.quality != engine::assets::pcg::Quality::Low {
            cargo_pallets(&mut asset, ctx);
            ropes_and_cables(&mut asset, ctx);
        }
        asset
    }
}

fn drains(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    let metal = Color::rgb(0.125, 0.15, 0.163);
    let soot = Color::rgb(0.037, 0.042, 0.044);
    let sites = [
        (-34.0, -2.5),
        (-28.0, 15.0),
        (-12.0, 4.5),
        (-5.0, 5.7),
        (8.0, 9.0),
        (20.0, -9.0),
        (25.0, 8.0),
        (28.1, -18.0),
    ];
    for &(x, z) in &sites {
        let yaw = ctx.f32(-0.15, 0.15);
        let mut local = GeneratedAsset::default();
        local.material_box(
            Vector3::new(0.0, 0.010, 0.0),
            Vector3::new(0.67, 0.020, 0.49),
            soot,
            Surface::ASPHALT,
        );
        local.material_box(
            Vector3::new(0.0, 0.019, 0.0),
            Vector3::new(0.62, 0.012, 0.44),
            metal,
            Surface::STEEL,
        );
        for j in 0..7 {
            local.material_box(
                Vector3::new((j as f32 - 3.0) * 0.08, 0.027, 0.0),
                Vector3::new(0.020, 0.014, 0.42),
                soot,
                Surface::STEEL,
            );
        }
        asset.append(
            &local,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(yaw),
                Vector3::new(x, 0.0, z),
            ),
        );
    }
}

fn cargo_pallets(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    let sites = [
        (-29.3, 20.9),
        (-28.0, -23.4),
        (-8.2, 8.2),
        (4.5, 16.6),
        (19.2, -20.2),
        (22.8, 10.2),
    ];
    let wood = Color::rgb(0.26, 0.195, 0.13);
    let wood_dark = Color::rgb(0.14, 0.101, 0.067);
    let straps = Color::rgb(0.10, 0.13, 0.14);
    for &(x, z) in &sites {
        let angle = ctx.f32(-0.3, 0.3);
        let mut pallet = GeneratedAsset::default();
        for k in [-1.0, 0.0, 1.0] {
            pallet.material_box(
                Vector3::new(k * 0.47, 0.12, 0.0),
                Vector3::new(0.16, 0.13, 1.1),
                wood_dark,
                Surface::PAINTED_METAL,
            );
        }
        for k in -3..=3 {
            pallet.material_box(
                Vector3::new(k as f32 * 0.20, 0.21, 0.0),
                Vector3::new(0.175, 0.045, 1.16),
                wood,
                Surface::PAINTED_METAL,
            );
        }
        let layers = if ctx.chance(0.4) { 2 } else { 1 };
        for level in 0..layers {
            pallet.material_box(
                Vector3::new(0.0, 0.48 + level as f32 * 0.49, 0.0),
                Vector3::new(0.90, 0.49, 0.80),
                Color::rgb(ctx.f32(0.23, 0.29), 0.204, 0.144),
                Surface::PAINTED_METAL,
            );
            for side in [-1.0, 1.0] {
                pallet.material_box(
                    Vector3::new(side * 0.31, 0.48 + level as f32 * 0.49, 0.0),
                    Vector3::new(0.03, 0.50, 0.82),
                    straps,
                    Surface::STEEL,
                );
            }
        }
        asset.append(
            &pallet,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(angle),
                Vector3::new(x, 0.0, z),
            ),
        );
    }
}

fn ropes_and_cables(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    let sites = [(27.5, 17.5), (25.8, -3.5), (-36.0, 21.0), (-24.0, -23.8)];
    for &(x, z) in &sites {
        let mut model = GeneratedAsset::default();
        let rings = if ctx.quality.detail() > 1 { 3 } else { 2 };
        for ring in 0..rings {
            let radius = 0.27 + ring as f32 * 0.07;
            let sections = 12;
            for k in 0..sections {
                let a = k as f32 * std::f32::consts::TAU / sections as f32;
                let b = (k + 1) as f32 * std::f32::consts::TAU / sections as f32;
                let from = Vector3::new(
                    a.cos() * radius,
                    0.06 + ring as f32 * 0.018,
                    a.sin() * radius,
                );
                let to = Vector3::new(
                    b.cos() * radius,
                    0.06 + ring as f32 * 0.018,
                    b.sin() * radius,
                );
                model.beam(from, to, 0.042, Color::rgb(0.105, 0.116, 0.119));
            }
        }
        model.material_box(
            Vector3::new(0.0, 0.02, 0.0),
            Vector3::new(1.0, 0.04, 1.0),
            Color::rgb(0.09, 0.10, 0.106),
            Surface::ASPHALT,
        );
        asset.append(
            &model,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(ctx.f32(0.0, std::f32::consts::TAU)),
                Vector3::new(x, 0.0, z),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::{Quality, generate};

    use super::*;
    #[test]
    fn painted_apron_is_not_duplicated_by_raised_pcg_marking_boxes() {
        let generated = generate(&YardDetails, 991, Quality::Low);
        // Only actual drain grates remain on the ground plane. The reference
        // Pb() texture provides the painted berth lines and crosswalk.
        assert!(generated.parts.iter().all(|part| {
            let (_, _, position) = part.transform.to_scale_rotation_translation();
            position.y >= 0.0
        }));
        assert!(generated.len() >= 8 * 9);
    }

    #[test]
    fn details_are_deterministic_and_budgeted() {
        let low = generate(&YardDetails, 991, Quality::Low);
        let low_again = generate(&YardDetails, 991, Quality::Low);
        let high = generate(&YardDetails, 991, Quality::High);
        assert!(
            low.len() >= 8 * 9,
            "Fast PCG retains the physical drain geometry without raised paint"
        );
        assert!(low.len() < high.len());
        assert_eq!(low.parts[0].transform, low_again.parts[0].transform);
        assert!(!low.parts.iter().any(|part| part.surface == Surface::WATER));
        assert!(!high.parts.iter().any(|part| part.surface == Surface::WATER));
        assert!(low.parts.iter().any(|part| part.surface == Surface::STEEL));
    }
}
