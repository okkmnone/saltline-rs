//! Exact cross-section of browser S3() jersey barriers.
//! Source size is 3 × 0.81 × 0.6 metres; the profile tapers toward its top.
use engine::{
    math::Vector3,
    world::scene::{MeshSource, MeshVertex},
};

use super::container_mesh::source_noise;

const PROFILE: [(f32, f32); 12] = [
    (-0.3, 0.0),
    (0.3, 0.0),
    (0.3, 0.076),
    (0.127, 0.33),
    (0.1, 0.57),
    (0.077, 0.79),
    (0.06, 0.81),
    (-0.06, 0.81),
    (-0.077, 0.79),
    (-0.1, 0.57),
    (-0.127, 0.33),
    (-0.3, 0.076),
];

fn span_points() -> Vec<f32> {
    let mut spans = vec![-1.5, -1.47];
    let mut cursor = -1.25_f32;
    while cursor <= 1.26 {
        spans.push(cursor);
        cursor += 0.25;
    }
    spans.extend([1.47, 1.5]);
    spans
}

/// Browser S3(): the cap profile shrinks by 9% in Z and tilts by 22mm at ends.
fn profile_at(x: f32, z: f32, y: f32) -> Vector3 {
    let end = if x.abs() > 1.49 { 1.0 } else { 0.0 };
    Vector3::new(x, y - end * 0.022 * y / 0.81, z * (1.0 - end * 0.09))
}

/// Match the reference entrance barrier's shared vertex treatment (S3, seed 3).
fn concrete_color(p: Vector3) -> [f32; 3] {
    let seed = 3.0_f32 * 3.7;
    let x = p.x;
    let y = p.y;
    let z = p.z;
    let smooth = |a: f32, b: f32, value: f32| {
        let t = ((value - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let base = 0.86
        + 0.2 * source_noise(x * 1.3 + seed, y * 3.0 + z * 2.0)
        + 0.08 * source_noise(x * 7.0, y * 9.0 + seed);
    let mut color = Vector3::new(base, base * 0.99, base * 0.97);
    color = color.lerp(
        Vector3::new(base * 0.5, base * 0.48, base * 0.44),
        smooth(0.3, 0.0, y) * 0.8,
    );
    let dirt = smooth(0.55, 0.8, source_noise(x * 4.5 + seed, 3.3)) * smooth(0.25, 0.8, y);
    color = color.lerp(
        Vector3::new(base * 0.62, base * 0.6, base * 0.56),
        dirt * 0.6,
    );
    let stain = smooth(0.6, 0.85, source_noise(x * 2.1 + seed * 2.0, z * 3.0))
        * smooth(0.2, 0.33, y)
        * smooth(0.62, 0.4, y);
    color = color.lerp(Vector3::splat(0.22), stain * 0.65);
    // Browser $a(seed+11): wrapping integer Mulberry32 supplies seven local chips.
    let mut state = 14_u32.wrapping_mul(2_654_435_761);
    let mut random = || {
        state = state.wrapping_add(1_831_565_813);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f32 / 4_294_967_296.0
    };
    for _ in 0..7 {
        let bx = (random() * 2.0 - 1.0) * 1.5;
        let by = random() * 0.8;
        let br = 0.08 + random() * 0.14;
        let side = if random() < 0.5 { 1.0 } else { -1.0 };
        let d = Vector3::new(x - bx, y - by, 0.0).length() / br;
        if (if z == 0.0 { 1.0 } else { z.signum() }) == side && d < 1.0 {
            color = color.lerp(Vector3::new(1.12, 1.1, 1.05), (1.0 - d) * 0.7);
        }
    }
    if x.abs() > 1.4 {
        color = color.lerp(
            Vector3::new(1.08, 1.06, 1.02),
            0.4 * source_noise(y * 9.0, z * 9.0 + seed),
        );
    }
    color.to_array()
}

struct Builder {
    vertices: Vec<MeshVertex>,
    indices: Vec<u16>,
}

impl Builder {
    fn tri(&mut self, positions: [Vector3; 3], expected: Vector3) {
        let raw = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
        if raw.length_squared() < 1e-12 {
            return;
        }
        let normal = raw.normalize() * raw.dot(expected).signum();
        let base = u16::try_from(self.vertices.len()).expect("jersey source mesh vertex budget");
        for p in positions {
            self.vertices.push(MeshVertex::with_color(
                p.to_array(),
                normal.to_array(),
                concrete_color(p),
            ));
        }
        let offsets = if raw.dot(expected) > 0.0 {
            [0_u16, 1, 2]
        } else {
            [0, 2, 1]
        };
        self.indices.extend(offsets.map(|offset| base + offset));
    }

    fn quad(&mut self, corners: [Vector3; 4], expected: Vector3) {
        self.tri([corners[0], corners[1], corners[2]], expected);
        self.tri([corners[0], corners[2], corners[3]], expected);
    }
}

/// Browser S3() uses this tapered polygon instead of two stacked rectangular
/// native boxes. X is the 3m longitudinal axis; the side profile is Z/Y.
pub fn source() -> MeshSource {
    let mut mesh = Builder {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let x_positions = span_points();
    for pair in x_positions.windows(2) {
        for (index, &(z0, y0)) in PROFILE.iter().enumerate() {
            let next = (index + 1) % PROFILE.len();
            let (z1, y1) = PROFILE[next];
            mesh.quad(
                [
                    profile_at(pair[0], z0, y0),
                    profile_at(pair[1], z0, y0),
                    profile_at(pair[1], z1, y1),
                    profile_at(pair[0], z1, y1),
                ],
                Vector3::new(0.0, z0 - z1, y1 - y0),
            );
        }
    }
    for x in [-1.5_f32, 1.5] {
        let center = profile_at(x, 0.0, 0.37);
        for (index, &(z0, y0)) in PROFILE.iter().enumerate() {
            let next = (index + 1) % PROFILE.len();
            let (z1, y1) = PROFILE[next];
            mesh.tri(
                [center, profile_at(x, z0, y0), profile_at(x, z1, y1)],
                Vector3::new(x.signum(), 0.0, 0.0),
            );
        }
    }
    MeshSource {
        vertices: mesh.vertices,
        indices: mesh.indices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_preserves_source_jersey_dimensions_and_end_chamfers() {
        let mesh = source();
        assert!(mesh.indices.len() >= 1000);
        assert!(mesh.vertices.iter().all(|v| {
            v.position
                .iter()
                .chain(v.normal.iter())
                .all(|value| value.is_finite())
        }));
        assert!(
            mesh.indices
                .iter()
                .all(|i| usize::from(*i) < mesh.vertices.len())
        );
        let mut low = Vector3::splat(f32::INFINITY);
        let mut high = Vector3::splat(f32::NEG_INFINITY);
        for vertex in &mesh.vertices {
            let pos = Vector3::from_array(vertex.position);
            low = low.min(pos);
            high = high.max(pos);
        }
        assert!((high.x - low.x - 3.0).abs() < 1e-4);
        assert!((high.y - low.y - 0.81).abs() < 1e-4);
        assert!((high.z - low.z - 0.6).abs() < 1e-4);
        assert!(mesh.vertices.iter().any(|v| v.normal[0] > 0.99));
        assert!(mesh.vertices.iter().any(|v| v.normal[0] < -0.99));
        assert!(mesh.vertices.iter().any(|v| v.normal[1] > 0.2));
        assert!(mesh.vertices.iter().any(|v| v.normal[2] > 0.2));
    }

    #[test]
    fn actual_source_profile_has_narrow_top_not_native_block_shape() {
        assert_eq!(PROFILE[0], (-0.3, 0.0));
        assert_eq!(PROFILE[1], (0.3, 0.0));
        assert_eq!(PROFILE[6], (0.06, 0.81));
        assert_eq!(PROFILE[7], (-0.06, 0.81));
        let mesh = source();
        let near_top = mesh
            .vertices
            .iter()
            .filter(|v| v.position[1] > 0.78)
            .collect::<Vec<_>>();
        assert!(near_top.iter().all(|v| v.position[2].abs() < 0.09));
    }
}
