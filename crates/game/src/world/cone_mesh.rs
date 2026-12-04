//! Source jA() traffic cone lathe: 16 angular segments and two reflective bands.
use engine::{
    math::{Vector2, Vector3},
    world::scene::{MeshSource, MeshVertex},
};

const SEGMENTS: usize = 16;
fn radius(y: f32) -> f32 {
    0.128 + (0.031 - 0.128) * (y - 0.05) / (0.685 - 0.05)
}

fn source_hash(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / 4_294_967_296.0
}

fn wear(p: Vector3, band: bool) -> f32 {
    let x = p.z.atan2(p.x) * 3.0;
    let y = p.y * 14.0;
    let smooth = |f: f32| f * f * (3.0 - 2.0 * f);
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = smooth(x - x.floor());
    let v = smooth(y - y.floor());
    let a = source_hash(i, j);
    let b = source_hash(i + 1, j);
    let c = source_hash(i, j + 1);
    let d = source_hash(i + 1, j + 1);
    let n = (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v;
    let color = if n > 0.68 { 0.45 } else { 0.85 + 0.15 * n };
    color * if band { 0.85 } else { 1.0 }
}

/// Each color is its own indexed mesh so the original plastic material can
/// be selected independently. Shared ring boundaries meet exactly.
fn lathe(mesh: &mut MeshSource, profile: &[(f32, f32)], band: bool) {
    let base = u16::try_from(mesh.vertices.len()).expect("cone vertex budget");
    for (i, &(r, y)) in profile.iter().enumerate() {
        let prev = profile[i.saturating_sub(1)];
        let next = profile[(i + 1).min(profile.len() - 1)];
        let tangent =
            |a: (f32, f32), b: (f32, f32)| Vector2::new(b.0 - a.0, b.1 - a.1).normalize_or_zero();
        let slope = (tangent(prev, (r, y)) + tangent((r, y), next)).normalize_or_zero();
        for j in 0..=SEGMENTS {
            let angle = j as f32 * std::f32::consts::TAU / SEGMENTS as f32;
            let (sin, cos) = angle.sin_cos();
            let p = Vector3::new(r * sin, y, r * cos);
            let n = Vector3::new(slope.y * sin, -slope.x, slope.y * cos);
            mesh.vertices.push(MeshVertex::with_color(
                p.to_array(),
                n.to_array(),
                [wear(p, band); 3],
            ));
        }
    }
    for i in 0..profile.len() - 1 {
        for j in 0..SEGMENTS {
            let a = base + (i * (SEGMENTS + 1) + j) as u16;
            let b = a + (SEGMENTS + 1) as u16;
            if profile[i].0 > 0.0 {
                mesh.indices.extend([a, a + 1, b]);
            }
            if profile[i + 1].0 > 0.0 {
                mesh.indices.extend([a + 1, b + 1, b]);
            }
        }
    }
}
pub fn source(band: bool) -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    if band {
        for (a, b) in [(0.36, 0.5), (0.56, 0.61)] {
            lathe(&mut mesh, &[(radius(a), a), (radius(b), b)], true);
        }
    } else {
        lathe(
            &mut mesh,
            &[
                (0.165, 0.03),
                (0.15, 0.04),
                (0.136, 0.05),
                (radius(0.05), 0.05),
                (radius(0.36), 0.36),
            ],
            false,
        );
        lathe(
            &mut mesh,
            &[(radius(0.5), 0.5), (radius(0.56), 0.56)],
            false,
        );
        lathe(
            &mut mesh,
            &[
                (radius(0.61), 0.61),
                (radius(0.685), 0.685),
                (0.028, 0.696),
                (0.018, 0.7),
                (0.0, 0.7),
            ],
            false,
        );
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_two_bands_and_tapered_profile() {
        let body = source(false);
        let bands = source(true);
        assert!(
            body.vertices
                .iter()
                .any(|v| (v.position[1] - 0.7).abs() < 1e-5)
        );
        assert!(bands.vertices.iter().all(|v| {
            [0.36, 0.5, 0.56, 0.61]
                .iter()
                .any(|y| (v.position[1] - y).abs() < 1e-5)
        }));
        assert!((radius(0.05) - 0.128).abs() < 1e-5);
        assert!((radius(0.685) - 0.031).abs() < 1e-5);
        for m in [body, bands] {
            for [a, b, c] in m.indices.as_chunks::<3>().0 {
                let a = m.vertices[*a as usize];
                let b = m.vertices[*b as usize];
                let c = m.vertices[*c as usize];
                let normal = (Vector3::from_array(b.position) - Vector3::from_array(a.position))
                    .cross(Vector3::from_array(c.position) - Vector3::from_array(a.position));
                assert!(
                    normal.dot(
                        Vector3::from_array(a.normal)
                            + Vector3::from_array(b.normal)
                            + Vector3::from_array(c.normal)
                    ) > 0.0
                );
            }
        }
    }
}
