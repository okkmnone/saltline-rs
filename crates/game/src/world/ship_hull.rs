//! Source-sectioned KITTIWAKE hull surface, not a chain of axis-aligned boxes.
//! The browser's `vb()` lofts longitudinal stations through ten rising
//! waterline-to-sheer layers, with its distinctive taper toward the stern.
//! This supplies two reusable static triangle meshes to generic engine slots.

use engine::{
    math::Vector3,
    world::scene::{MeshSource, MeshVertex},
};

const LENGTH: f32 = super::ship_pcg::SHIP_LENGTH;
const BEAM_HALF: f32 = super::ship_pcg::SHIP_BEAM * 0.5;
const SEA_Y: f32 = -1.6;
const SOURCE_END_CAP: f32 = 13.0;
const SOURCE_LOWER: [f32; 4] = [-4.4, -2.3, -0.4, 1.0];
const RISE: [f32; 6] = [0.17, 0.34, 0.50, 0.66, 0.83, 1.0];

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sheer(station: f32) -> f32 {
    SOURCE_END_CAP
        + 1.7 * (1.0 - station / 20.0).max(0.0).powi(2)
        + 0.5 * ((station - (LENGTH - 12.0)) / 12.0).max(0.0).powi(2)
}

fn deck(station: f32) -> f32 {
    sheer(station)
        + 1.15
            * (1.0 - smoothstep(14.5, 18.0, station)
                + smoothstep(LENGTH - 10.5, LENGTH - 8.0, station))
}

/// Deck height relative to the vessel origin, for game-owned freight placement.
pub(super) fn deck_height(station: f32) -> f32 {
    deck(station) - SEA_Y
}

fn levels(station: f32) -> [f32; 11] {
    let mut result = [0.0; 11];
    result[..4].copy_from_slice(&SOURCE_LOWER);
    for (i, ratio) in RISE.into_iter().enumerate() {
        result[4 + i] = 1.0 + (sheer(station) - 1.0) * ratio;
    }
    result[10] = deck(station);
    result
}

/// Original browser `fn(station, height, side)` relative to the ship's
/// origin (41, -1.6, -9). At the near end the hull curves inward to 0.2m;
/// the broadest beam is 16m and its longitudinal bow remains tapered.
pub(super) fn station_point(station: f32, height: f32, side: f32) -> Vector3 {
    let height_factor = ((height - SEA_Y) / (SOURCE_END_CAP - SEA_Y)).clamp(0.0, 1.0);
    let span_at_height = 17.0 - 8.5 * height_factor.powf(1.3);
    let along = (station / span_at_height).min(1.0);
    let widening = if along >= 1.0 {
        1.0
    } else {
        (along * std::f32::consts::FRAC_PI_2)
            .sin()
            .max(0.0)
            .powf(0.72)
    };
    let mut beam = 0.2 + (BEAM_HALF - 0.2) * widening;
    let bow = (station - (LENGTH - 10.0)) / 10.0;
    if bow > 0.0 {
        beam *= 1.0 - 0.24 * bow * bow * (1.0 - 0.60 * height_factor);
    }
    let stern_curve = (1.0 - station / 22.0).max(0.0);
    let lengthwise_shift = (deck(0.0) - height) * 0.22 * stern_curve;
    Vector3::new(beam * side, height - SEA_Y, -station - lengthwise_shift)
}

fn stations() -> Vec<f32> {
    let mut values = vec![
        0.0, 0.35, 0.9, 1.8, 3.0, 4.5, 6.0, 8.0, 10.0, 12.0, 14.5, 17.0, 20.0,
    ];
    let mut x = 23.0;
    while x < LENGTH - 0.5 {
        values.push(x);
        x += 3.0;
    }
    values.push(LENGTH);
    values
}

fn add_quad(mesh: &mut MeshSource, corners: [Vector3; 4], outward: Vector3) {
    let n = (corners[1] - corners[0])
        .cross(corners[3] - corners[0])
        .normalize_or_zero();
    let flip = n.dot(outward) < 0.0;
    let normal = if flip { -n } else { n };
    let at = mesh.vertices.len() as u16;
    for pos in corners {
        mesh.vertices
            .push(MeshVertex::new(pos.to_array(), normal.to_array()));
    }
    if flip {
        mesh.indices
            .extend_from_slice(&[at, at + 2, at + 1, at, at + 3, at + 2]);
    } else {
        mesh.indices
            .extend_from_slice(&[at, at + 1, at + 2, at, at + 2, at + 3]);
    }
}

/// Material split follows the source's lower red paint and upper dark hull.
/// Each mesh is closed at the bow and stern; no render-specific pipeline
/// or game-specific ship identity lives in the engine.
pub fn mesh(lower_red: bool) -> MeshSource {
    let positions = stations();
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let bottom = if lower_red { 0 } else { 3 };
    let top = if lower_red { 3 } else { 10 };
    for adjacent in positions.windows(2) {
        let a = levels(adjacent[0]);
        let b = levels(adjacent[1]);
        for side in [-1.0_f32, 1.0] {
            for level in bottom..top {
                let corners = [
                    station_point(adjacent[0], a[level], side),
                    station_point(adjacent[1], b[level], side),
                    station_point(adjacent[1], b[level + 1], side),
                    station_point(adjacent[0], a[level + 1], side),
                ];
                add_quad(&mut mesh, corners, Vector3::X * side);
            }
        }
        for (level, toward) in [(bottom, Vector3::NEG_Y), (top, Vector3::Y)] {
            add_quad(
                &mut mesh,
                [
                    station_point(adjacent[0], a[level], -1.0),
                    station_point(adjacent[1], b[level], -1.0),
                    station_point(adjacent[1], b[level], 1.0),
                    station_point(adjacent[0], a[level], 1.0),
                ],
                toward,
            );
        }
    }
    for (station, outward) in [(0.0_f32, Vector3::Z), (LENGTH, Vector3::NEG_Z)] {
        let h = levels(station);
        for level in bottom..top {
            add_quad(
                &mut mesh,
                [
                    station_point(station, h[level], -1.0),
                    station_point(station, h[level], 1.0),
                    station_point(station, h[level + 1], 1.0),
                    station_point(station, h[level + 1], -1.0),
                ],
                outward,
            );
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ship_hull_has_a_lofted_sheer_fine_stern_and_closed_ends() {
        let red = mesh(true);
        let slate = mesh(false);
        assert!(red.vertices.len() > 300 && slate.vertices.len() > 700);
        assert!(red.indices.len().is_multiple_of(3) && slate.indices.len().is_multiple_of(3));
        for m in [&red, &slate] {
            assert!(m.indices.iter().all(|&n| usize::from(n) < m.vertices.len()));
            assert!(
                m.vertices
                    .iter()
                    .all(|v| v.normal.iter().all(|x| x.is_finite()))
            );
        }
        assert!((deck(20.0) - 13.0).abs() < 1.5);
        assert!(station_point(0.0, 7.0, 1.0).x < 0.22);
        assert!(station_point(25.0, 7.0, 1.0).x > 7.0);
        assert!(station_point(60.0, 7.0, 1.0).x < 8.0);
    }
}
