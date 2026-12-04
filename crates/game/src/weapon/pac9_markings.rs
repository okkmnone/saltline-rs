//! Tiny source-labeled PAC-9 receiver legends and paint witness marks.
//! Uses native instanced geometry instead of requiring a texture atlas.
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive},
};

const PAINT: Color = Color::rgb(0.285, 0.287, 0.267);
const CAUTION: Color = Color::rgb(0.34, 0.13, 0.092);

fn rows(glyph: char) -> [u8; 5] {
    match glyph {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b110],
        '-' => [0, 0, 0b111, 0, 0],
        ' ' => [0; 5],
        _ => [0; 5],
    }
}

/// Stamp small 3x5 legends onto source X-side receiver panels, with z direction
/// running along the firearm's horizontal text placement.
fn legend(model: &mut GeneratedAsset, word: &str, origin: Vector3, pitch: f32, tint: Color) {
    let count = word.chars().count() as f32;
    for (letter, glyph) in word.chars().enumerate() {
        for (line, mask) in rows(glyph).into_iter().enumerate() {
            for pixel in 0..3 {
                if mask & (0b100 >> pixel) == 0 {
                    continue;
                }
                let span = (letter as f32 * 4.0 + pixel as f32 - count * 2.0) * pitch;
                let center = origin
                    + Vector3::new(0.0, (2.0 - line as f32) * pitch, -origin.x.signum() * span);
                model.add_surface(
                    Primitive::Box,
                    center,
                    Vector3::new(0.00065, pitch * 0.85, pitch * 0.84),
                    Quaternion::IDENTITY,
                    tint,
                    super::pac9_materials::POLYMER_FINISH,
                );
            }
        }
    }
}

/// Source positions from the browser's F_() PAC-9 markings atlas.
pub(super) fn build(model: &mut GeneratedAsset, quality: Quality) {
    legend(
        model,
        "PAC-9",
        Vector3::new(-0.0168, -0.0315, -0.064),
        0.00155,
        PAINT,
    );
    legend(
        model,
        "PAC-9",
        Vector3::new(0.0168, -0.0315, -0.068),
        0.00155,
        PAINT,
    );
    if quality == Quality::Low {
        return;
    }
    legend(
        model,
        "LONGSHORE",
        Vector3::new(-0.0168, -0.042, -0.064),
        0.00072,
        PAINT,
    );
    legend(
        model,
        "B4-07",
        Vector3::new(-0.0168, -0.004, 0.205),
        0.0010,
        PAINT,
    );
    legend(
        model,
        "HX-2",
        Vector3::new(0.0195, 0.0735, -0.021),
        0.0008,
        PAINT,
    );
    for (glyph, y, z, ink) in [
        ("A", -0.027, 0.0335, CAUTION),
        ("1", -0.0262, 0.049, PAINT),
        ("S", -0.0362, 0.062, PAINT),
    ] {
        legend(model, glyph, Vector3::new(-0.0168, y, z), 0.00065, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_legends_have_bounded_geometry_and_expected_materials() {
        let mut low = GeneratedAsset::default();
        let mut high = GeneratedAsset::default();
        build(&mut low, Quality::Low);
        build(&mut high, Quality::High);
        assert!((45..110).contains(&low.len()));
        assert!(high.len() > low.len() + 45);
        assert!(high.len() < 380);
        assert!(high.parts.iter().all(|part| part.transform.is_finite()));
        assert!(high.parts.iter().any(|part| {
            let (_, _, center) = part.transform.to_scale_rotation_translation();
            (center.x + 0.0168).abs() < 0.0004 && (center.y + 0.0315).abs() < 0.006
        }));
        assert!(high.parts.iter().any(|part| part.surface.pattern == 10.0));
    }
}
