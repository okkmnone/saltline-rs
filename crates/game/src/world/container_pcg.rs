//! Browser ISO container vents and articulated locking hardware.

use engine::{
    assets::pcg::GeneratedAsset,
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Surface},
};

/// Source-family wet corrugated steel used by ISO container shells.
pub const SOURCE_CONTAINER_SURFACE: Surface = Surface::new(0.66, 0.22, 0.68, 20.0);
/// Feed the UV-authored shell dimensions and marking variant to the paint shader.
pub fn painted_shell(length: f32, height: f32, seed: u32) -> Surface {
    Surface::new(
        length,
        (seed % 6) as f32,
        height,
        SOURCE_CONTAINER_SURFACE.pattern,
    )
}
const HALF_WIDTH: f32 = 2.438 * 0.5;
const SILL: f32 = 0.175;

/// Both door leaves use the same hinge transform for their panels and fittings.
pub fn door_hinge(length: f32, side: f32, opening: f32) -> (Vector3, Quaternion) {
    let position = Vector3::new(length * 0.5 - 0.066, 0.0, side * (HALF_WIDTH - 0.058));
    let degrees = if side > 0.0 { 112.0_f32 } else { 88.0_f32 };
    let angle = -side * opening.clamp(0.0, 1.0) * degrees.to_radians();
    (position, Quaternion::from_rotation_y(angle))
}

/// Shared cooling-unit housing and grille, local origin at container base.
pub fn reefer_unit(height: f32) -> GeneratedAsset {
    let mut asset = GeneratedAsset::default();
    asset.material_box(
        Vector3::Y * height * 0.5,
        Vector3::new(0.27, height * 0.82, 1.78),
        Color::rgb(0.72, 0.73, 0.69),
        Surface::PAINTED_METAL,
    );
    for z in [-0.52_f32, -0.17, 0.17, 0.52] {
        asset.material_box(
            Vector3::new(-0.15, height * 0.5, z),
            Vector3::new(0.035, height * 0.60, 0.045),
            Color::rgb(0.30, 0.345, 0.375),
            Surface::STEEL,
        );
    }
    asset
}

pub fn cargo_fittings(length: f32, height: f32, paint: Color, opening: f32) -> GeneratedAsset {
    let mut asset = GeneratedAsset::default();
    let galvanized = Color::srgb_hex(0x889193);
    let dark = paint.mix(Color::rgb(0.05, 0.05, 0.05), 0.6);
    let vent_z = HALF_WIDTH - 0.016;
    for side in [-1.0, 1.0] {
        let ends: &[f32] = if length > 7.0 { &[-1.0, 1.0] } else { &[1.0] };
        for end in ends {
            let x = side * end * (length * 0.5 - 0.62);
            let y = height - 0.165;
            asset.material_box(
                Vector3::new(x, y, side * vent_z),
                Vector3::new(0.24, 0.10, 0.030),
                paint,
                Surface::PAINTED_METAL,
            );
            for offset in [-0.026, 0.0, 0.026] {
                asset.material_box(
                    Vector3::new(x, y + offset, side * (vent_z + 0.016)),
                    Vector3::new(0.18, 0.012, 0.002),
                    dark,
                    Surface::PAINTED_METAL,
                );
            }
        }
        let (hinge, rotation) = door_hinge(length, side, opening);
        let leaf = lock_hardware(height, side, paint, galvanized);
        asset.append(&leaf, Matrix4x4::from_rotation_translation(rotation, hinge));
    }
    asset
}

fn lock_hardware(height: f32, side: f32, paint: Color, galvanized: Color) -> GeneratedAsset {
    let mut asset = GeneratedAsset::default();
    let panel_height = height - 0.124 - SILL;
    let middle = SILL + panel_height * 0.5;
    let inward = |width: f32| -side * width;
    let hinge_count = if height > 2.6 { 5 } else { 4 };
    for index in 0..hinge_count {
        let y = SILL + 0.16 + index as f32 * (panel_height - 0.32) / (hinge_count - 1) as f32;
        asset.material_box(
            Vector3::new(0.021, y, inward(0.085)),
            Vector3::new(0.012, 0.062, 0.15),
            paint,
            Surface::PAINTED_METAL,
        );
        asset.material_cylinder(
            Vector3::new(0.026, y, inward(-0.002)),
            0.013,
            0.086,
            galvanized,
            Surface::STEEL,
        );
    }
    for (offset, handle_y, direction) in [(0.31, 1.15, 1.0), (0.83, 1.02, -1.0)] {
        let z = inward(offset);
        asset.material_cylinder(
            Vector3::new(0.052, middle, z),
            0.0155,
            panel_height + 0.2,
            galvanized,
            Surface::STEEL,
        );
        for sign in [-1.0, 1.0] {
            asset.material_box(
                Vector3::new(0.048, middle + sign * (panel_height * 0.5 + 0.065), z),
                Vector3::new(0.03, 0.045, 0.085),
                galvanized,
                Surface::STEEL,
            );
        }
        for fraction in [0.30, 0.72] {
            asset.material_box(
                Vector3::new(0.040, SILL + panel_height * fraction, z),
                Vector3::new(0.026, 0.04, 0.07),
                paint,
                Surface::PAINTED_METAL,
            );
        }
        asset.material_box(
            Vector3::new(0.068, handle_y, inward(offset + direction * 0.19)),
            Vector3::new(0.011, 0.032, 0.36),
            galvanized,
            Surface::STEEL,
        );
    }
    asset
}

#[cfg(test)]
mod tests {
    use engine::world::scene::Primitive;

    use super::*;

    #[test]
    fn cargo_locking_bars_follow_the_four_door_hinge_positions() {
        let paint = Color::srgb_hex(0x397e78);
        for opening in [0.0, 0.8] {
            let asset = cargo_fittings(6.06, 2.59, paint, opening);
            let bars: Vec<_> = asset
                .parts
                .iter()
                .filter(|part| part.shape == Primitive::Cylinder && part.transform.y_axis.y > 2.0)
                .collect();
            assert_eq!(bars.len(), 4);
            for side in [-1.0, 1.0] {
                let (hinge, rotation) = door_hinge(6.06, side, opening);
                for offset in [0.31, 0.83] {
                    let expected = hinge + rotation * Vector3::new(0.052, 1.3205, -side * offset);
                    assert!(bars.iter().any(|bar| {
                        bar.transform
                            .w_axis
                            .truncate()
                            .abs_diff_eq(expected, 0.0001)
                    }));
                }
            }
        }
    }
}
