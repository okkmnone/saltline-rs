//! Source oR()/ib()/tv() industrial forklift, including the separate
//! raised yard configuration and unloaded indoor configuration.
use std::f32::consts::{FRAC_PI_2, TAU};

use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, MeshSource, MeshVertex, Primitive, Surface},
};

pub const FRONT_WHEEL_X: f32 = 0.22;
pub const REAR_WHEEL_X: f32 = -1.10;
pub const FRONT_WHEEL_Y: f32 = 0.33;
pub const REAR_WHEEL_Y: f32 = 0.27;
pub const WHEEL_Z: f32 = 0.47;
pub const MAST_X: f32 = 0.665;
pub const GUARD_TOP_Y: f32 = 2.045;
pub const YARD_YAW: f32 = -0.22;
pub const YARD_LIFT: f32 = 0.45;
pub const YARD_LOAD_Y: f32 = 0.535;

pub struct Forklift {
    pub lift: f32,
    pub number: u8,
}
impl Forklift {
    pub const INDOOR: Self = Self {
        lift: 0.0,
        number: 7,
    };
    pub const YARD: Self = Self {
        lift: YARD_LIFT,
        number: 12,
    };
}
fn mesh() -> MeshSource {
    MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    }
}
fn quad(m: &mut MeshSource, p: [Vector3; 4], n: [Vector3; 4]) {
    let a = m.vertices.len() as u16;
    for (p, n) in p.into_iter().zip(n) {
        m.vertices.push(MeshVertex::new(p.to_array(), n.to_array()));
    }
    m.indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
}
/// Rounded unit box, with smooth normals on bevels and planar central faces.
pub(super) fn rounded_box() -> MeshSource {
    let mut m = mesh();
    let grid = [-0.5, -0.46, -0.40, 0.40, 0.46, 0.5];
    for (n, u, v) in [
        (Vector3::X, Vector3::Y, Vector3::Z),
        (Vector3::NEG_X, Vector3::Z, Vector3::Y),
        (Vector3::Y, Vector3::Z, Vector3::X),
        (Vector3::NEG_Y, Vector3::X, Vector3::Z),
        (Vector3::Z, Vector3::X, Vector3::Y),
        (Vector3::NEG_Z, Vector3::Y, Vector3::X),
    ] {
        let point = |x: f32, y: f32| {
            let p = n * 0.5 + u * x + v * y;
            let q = p.clamp(Vector3::splat(-0.40), Vector3::splat(0.40));
            let normal = (p - q).normalize();
            (q + normal * 0.10, normal)
        };
        for x in grid.windows(2) {
            for y in grid.windows(2) {
                let corners = [
                    point(x[0], y[0]),
                    point(x[1], y[0]),
                    point(x[1], y[1]),
                    point(x[0], y[1]),
                ];
                quad(&mut m, corners.map(|p| p.0), corners.map(|p| p.1));
            }
        }
    }
    m
}

/// Lathed cross sections reproduce the reference's shoulder, grooved tread
/// and recessed hub profiles. Axis Y, in the authored wheel-local units.
fn lathe(profile: &[[f32; 2]], sides: usize) -> MeshSource {
    let mut m = mesh();
    let mut arc = vec![0.0; profile.len()];
    for j in 1..profile.len() {
        arc[j] = arc[j - 1]
            + (profile[j][0] - profile[j - 1][0]).hypot(profile[j][1] - profile[j - 1][1]);
    }
    let radius = profile.iter().map(|p| p[0]).fold(0.0_f32, f32::max);
    let circumference = (TAU * radius / 0.5).round().max(1.0) * 0.5;
    let middle = (arc[7] + arc[8]) * 0.5;
    let tread = middle - arc[4];
    let shoulder = arc[4] - arc[0];
    let coord = |j: usize| {
        let g = if j == profile.len() - 1 {
            -(tread + shoulder)
        } else {
            arc[j] - middle
        };
        let q = g.abs();
        g.signum()
            * if q <= tread {
                q / tread * 0.126
            } else {
                0.126 + ((q - tread) / shoulder).min(1.0) * 0.022
            }
    };
    for j in 0..profile.len() - 1 {
        let [r0, y0] = profile[j];
        let [r1, y1] = profile[j + 1];
        let dr = r1 - r0;
        let dy = y1 - y0;
        if dr.abs() + dy.abs() < 1e-8 {
            continue;
        }
        for k in 0..sides {
            let a = k as f32 * TAU / sides as f32;
            let b = (k + 1) as f32 * TAU / sides as f32;
            let pos = |r: f32, y: f32, a: f32| Vector3::new(r * a.cos(), y, r * a.sin());
            let normal = |a: f32| Vector3::new(dy * a.cos(), -dr, dy * a.sin()).normalize();
            // profile runs from inner front across the exterior towards the back.
            quad(
                &mut m,
                [
                    pos(r0, y0, a),
                    pos(r1, y1, a),
                    pos(r1, y1, b),
                    pos(r0, y0, b),
                ],
                [normal(a), normal(a), normal(b), normal(b)],
            );
            let start = m.vertices.len() - 4;
            for (i, v) in m.vertices[start..].iter_mut().enumerate() {
                let pos = Vector3::from_array(v.position);
                let r = pos.x.hypot(pos.z);
                let variation = 0.86 + 0.14 * (pos.x * 31.0 + pos.z * 19.0).sin().abs();
                v.color = [if r < radius * 0.66 { 0.55 } else { variation }; 3];
                v.uv = [
                    if i < 2 {
                        k as f32 / sides as f32 * circumference
                    } else {
                        (k + 1) as f32 / sides as f32 * circumference
                    },
                    if i == 0 || i == 3 {
                        coord(j)
                    } else {
                        coord(j + 1)
                    },
                ];
            }
        }
    }
    m
}

pub(super) fn tire(front: bool) -> MeshSource {
    let (r, w, h, n) = if front {
        (0.33, 0.23, 0.195, 24)
    } else {
        (0.27, 0.18, 0.155, 20)
    };
    let s = r - h;
    let o = 0.011_f32.min(s * 0.08);
    lathe(
        &[
            [h, w * 0.18],
            [h + s * 0.45, w * 0.035],
            [r - s * 0.2, w * 0.02],
            [r - s * 0.06, w * 0.07],
            [r, w * 0.17],
            [r, w * 0.355],
            [r - o, w * 0.385],
            [r, w * 0.415],
            [r, w * 0.585],
            [r - o, w * 0.615],
            [r, w * 0.645],
            [r, w * 0.83],
            [r - s * 0.06, w * 0.93],
            [r - s * 0.2, w * 0.98],
            [h + s * 0.45, w * 0.965],
            [h, w * 0.82],
            [h, w * 0.18],
        ],
        n,
    )
}

pub(super) fn steering_ring() -> MeshSource {
    let mut m = mesh();
    for a in 0..24 {
        for b in 0..8 {
            let point = |i: usize, j: usize| {
                let u = i as f32 * TAU / 24.0;
                let v = j as f32 * TAU / 8.0;
                let radial = Vector3::new(0.0, u.cos(), u.sin());
                let n = radial * v.cos() + Vector3::X * v.sin();
                (radial * 0.165 + n * 0.014, n)
            };
            let p = [
                point(a, b),
                point(a + 1, b),
                point(a + 1, b + 1),
                point(a, b + 1),
            ];
            // orient triangles to match the analytic normal.
            let flip = (p[1].0 - p[0].0).cross(p[2].0 - p[0].0).dot(p[0].1) < 0.0;
            let p = if flip { [p[0], p[3], p[2], p[1]] } else { p };
            quad(&mut m, p.map(|p| p.0), p.map(|p| p.1));
        }
    }
    m
}

/// Extruded authored fork-tine profile, including tapered tips and heel.
pub(super) fn fork_tine() -> MeshSource {
    let p = [
        [0.777, 0.035],
        [1.45, 0.035],
        [1.7, 0.041],
        [1.7, 0.051],
        [0.87, 0.081],
        [0.826, 0.110],
        [0.822, 0.655],
        [0.777, 0.655],
    ];
    let mut m = mesh();
    let at = |i: usize, z: f32| Vector3::new(p[i][0], p[i][1], z);
    let mut tri = |a: Vector3, b: Vector3, c: Vector3| {
        let n = (b - a).cross(c - a).normalize();
        let j = m.vertices.len() as u16;
        m.vertices
            .extend([a, b, c].map(|p| MeshVertex::new(p.to_array(), n.to_array())));
        m.indices.extend([j, j + 1, j + 2]);
    };
    for i in 1..p.len() - 1 {
        tri(at(0, 0.05), at(i, 0.05), at(i + 1, 0.05));
        tri(at(0, -0.05), at(i + 1, -0.05), at(i, -0.05));
    }
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        tri(at(i, -0.05), at(j, -0.05), at(j, 0.05));
        tri(at(i, -0.05), at(j, 0.05), at(i, 0.05));
    }
    m
}

/// Source semi-circular front fender with open wheel aperture.
pub(super) fn fender() -> MeshSource {
    let mut m = mesh();
    for i in 0..14 {
        let angle = |i: usize| 0.12 + (std::f32::consts::PI - 0.5) * i as f32 / 14.0;
        let pt = |r: f32, a: f32, z: f32| Vector3::new(0.22 + r * a.cos(), 0.33 + r * a.sin(), z);
        let a = angle(i);
        let b = angle(i + 1);
        let n = |a: f32| Vector3::new(a.cos(), a.sin(), 0.0);
        quad(
            &mut m,
            [
                pt(0.39, a, -0.135),
                pt(0.39, b, -0.135),
                pt(0.39, b, 0.135),
                pt(0.39, a, 0.135),
            ],
            [n(a), n(b), n(b), n(a)],
        );
        quad(
            &mut m,
            [
                pt(0.365, a, 0.135),
                pt(0.365, b, 0.135),
                pt(0.365, b, -0.135),
                pt(0.365, a, -0.135),
            ],
            [-n(a), -n(b), -n(b), -n(a)],
        );
        for z in [-0.135, 0.135] {
            let p = [
                pt(0.365, a, z),
                pt(0.39, a, z),
                pt(0.39, b, z),
                pt(0.365, b, z),
            ];
            let p = if z < 0.0 { [p[0], p[3], p[2], p[1]] } else { p };
            quad(&mut m, p, [Vector3::Z * z.signum(); 4]);
        }
    }
    // End caps close the two edges without blocking the wheel aperture.
    for (a, sign) in [(0.12, -1.0), (0.12 + std::f32::consts::PI - 0.5, 1.0)] {
        let p = |r: f32, z: f32| Vector3::new(0.22 + r * a.cos(), 0.33 + r * a.sin(), z);
        let n = Vector3::new(-a.sin(), a.cos(), 0.0) * sign;
        let pts = [
            p(0.365, -0.135),
            p(0.39, -0.135),
            p(0.39, 0.135),
            p(0.365, 0.135),
        ];
        let pts = if (pts[1] - pts[0]).cross(pts[2] - pts[0]).dot(n) < 0.0 {
            [pts[0], pts[3], pts[2], pts[1]]
        } else {
            pts
        };
        quad(&mut m, pts, [n; 4]);
    }
    m
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}
fn material(id: u32) -> Surface {
    Surface::source_material(id, 1.0)
}
fn shade(a: f32) -> Color {
    Color::rgb(a, a, a)
}
fn part(
    a: &mut GeneratedAsset,
    shape: Primitive,
    p: Vector3,
    s: Vector3,
    q: Quaternion,
    id: u32,
    tint: f32,
) {
    // Use the already GPU-verified authored Tn.paint atlas, rather than
    // the incomplete generic material-family fallback for yellow paint.
    let (color, surface) = if id == YELLOW {
        (
            Color::rgb(0.48514995 * tint, 0.2541521 * tint, 0.011612245 * tint),
            super::container_pcg::SOURCE_CONTAINER_SURFACE,
        )
    } else if id == TIRE {
        // Tn.tire's linear rubber base is 0.022; the generic fallback is
        // 0.45. The lathed geometry carries the source longitudinal grooves.
        (shade(tint * 0.022 / 0.45), material(id))
    } else {
        (shade(tint), material(id))
    };
    a.add_surface(shape, p, s, q, color, surface);
}
fn block(a: &mut GeneratedAsset, p: Vector3, s: Vector3, id: u32, tint: f32) {
    part(a, Primitive::CustomAG, p, s, Quaternion::IDENTITY, id, tint);
}
fn rod(a: &mut GeneratedAsset, p: Vector3, q: Vector3, r: f32, id: u32, tint: f32) {
    let d = q - p;
    if d.length_squared() < 1e-10 {
        return;
    }
    part(
        a,
        Primitive::Cylinder,
        (p + q) * 0.5,
        v(r * 2.0, d.length(), r * 2.0),
        Quaternion::from_rotation_arc(Vector3::Y, d.normalize()),
        id,
        tint,
    );
}
fn beam(a: &mut GeneratedAsset, p: Vector3, q: Vector3, w: f32, d: f32, id: u32) {
    let delta = q - p;
    part(
        a,
        Primitive::CustomAG,
        (p + q) * 0.5,
        v(w, delta.length(), d),
        Quaternion::from_rotation_arc(Vector3::Y, delta.normalize()),
        id,
        0.78,
    );
}
fn line(a: &mut GeneratedAsset, p: &[Vector3], r: f32, id: u32) {
    for w in p.windows(2) {
        rod(a, w[0], w[1], r, id, 0.8);
    }
}
const YELLOW: u32 = 30;
const DARK: u32 = 39;
const BARE: u32 = 38;
const GALV: u32 = 40;
const WORN: u32 = 42;
const RUBBER: u32 = 37;
const TIRE: u32 = 44;
const DIAMOND: u32 = 14;

impl GenerateAsset for Forklift {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut a = GeneratedAsset::default();
        let o = self.lift;
        let r = o * 0.5;
        for side in [-1.0, 1.0] {
            for (front, x, y, w, h, z) in [
                (true, FRONT_WHEEL_X, FRONT_WHEEL_Y, 0.23, 0.195, WHEEL_Z),
                (false, REAR_WHEEL_X, REAR_WHEEL_Y, 0.18, 0.155, 0.46),
            ] {
                let origin = v(x, y, side * (z - w * 0.5));
                let rot = Quaternion::from_rotation_x(side * FRAC_PI_2);
                part(
                    &mut a,
                    if front {
                        Primitive::CustomAH
                    } else {
                        Primitive::CustomAI
                    },
                    origin,
                    Vector3::ONE,
                    rot,
                    TIRE,
                    0.88,
                );
                // Recessed yellow rim, dark disc, central hub and six wheel studs.
                let face = origin + Vector3::Z * side * w * 0.80;
                part(
                    &mut a,
                    Primitive::Cylinder,
                    face,
                    v(2.0 * h, 0.035, 2.0 * h),
                    rot,
                    YELLOW,
                    0.65,
                );
                part(
                    &mut a,
                    Primitive::Cylinder,
                    face + Vector3::Z * side * 0.019,
                    v(h * 0.87, 0.023, h * 0.87),
                    rot,
                    DARK,
                    0.7,
                );
                if ctx.quality != Quality::Low {
                    for k in 0..6 {
                        let t = k as f32 * TAU / 6.0;
                        part(
                            &mut a,
                            Primitive::Cylinder,
                            face + v(t.cos() * h * 0.33, t.sin() * h * 0.33, side * 0.022),
                            v(0.022, 0.016, 0.022),
                            rot,
                            GALV,
                            ctx.f32(0.5, 0.8),
                        );
                    }
                }
            }
            block(
                &mut a,
                v(-0.47, 0.4, side * 0.42),
                v(0.6, 0.3, 0.17),
                YELLOW,
                0.92,
            );
            block(
                &mut a,
                v(-0.32, 0.556, side * 0.42),
                v(0.3, 0.012, 0.16),
                DIAMOND,
                0.7,
            );
            part(
                &mut a,
                Primitive::CustomAL,
                v(0.0, 0.0, side * 0.475),
                Vector3::ONE,
                Quaternion::IDENTITY,
                YELLOW,
                0.95,
            );
        }
        rod(
            &mut a,
            v(0.22, 0.33, -0.4),
            v(0.22, 0.33, 0.4),
            0.07,
            DARK,
            0.5,
        );
        block(&mut a, v(-1.1, 0.27, 0.0), v(0.12, 0.1, 0.78), DARK, 0.5);
        block(
            &mut a,
            v(-0.425, 0.37, 0.0),
            v(1.95, 0.34, 0.68),
            DARK,
            0.55,
        );
        block(
            &mut a,
            v(0.2, 0.548, 0.0),
            v(0.66, 0.016, 0.68),
            DIAMOND,
            0.6,
        );
        block(
            &mut a,
            v(-1.39, 0.915, 0.0),
            v(0.62, 0.63, 1.12),
            YELLOW,
            0.97,
        );
        block(
            &mut a,
            v(-1.4, 0.43, 0.0),
            v(0.56, 0.37, 0.64),
            YELLOW,
            0.85,
        );
        a.material_box(
            v(-1.702, 0.77, 0.0),
            v(0.014, 0.085, 0.84),
            Color::srgb_hex(0x1a1a1c),
            Surface::PAINTED_METAL,
        );
        for i in 0..8 {
            let z = -0.3675 + i as f32 * 0.105;
            // Narrow rows form the diagonal stripe without a thick raised block.
            for j in 0..5 {
                a.material_box(
                    v(
                        -1.710,
                        0.736 + j as f32 * 0.017,
                        z + (j as f32 - 2.0) * 0.011,
                    ),
                    v(0.001, 0.017, 0.0525),
                    Color::srgb_hex(0xdba81a),
                    Surface::PAINTED_METAL,
                );
            }
        }
        block(
            &mut a,
            v(-0.59, 0.79, 0.0),
            v(0.98, 0.46, 0.94),
            YELLOW,
            0.88,
        );
        for side in [-1.0, 1.0] {
            block(
                &mut a,
                v(-0.36, 0.8, side * 0.47),
                v(0.34, 0.2, 0.004),
                DARK,
                0.2,
            );
            for j in 0..5 {
                part(
                    &mut a,
                    Primitive::CustomAG,
                    v(-0.36, 0.72 + j as f32 * 0.04, side * 0.474),
                    v(0.34, 0.03, 0.006),
                    Quaternion::from_rotation_x(side * 0.5),
                    YELLOW,
                    0.85,
                );
            }
            block(
                &mut a,
                v(-1.684, 1.1, side * 0.37),
                v(0.016, 0.066, 0.126),
                DARK,
                0.4,
            );
            a.emissive(
                Primitive::CustomAG,
                v(-1.696, 1.1, side * 0.37),
                v(0.012, 0.05, 0.11),
                Color::srgb_hex(0xff2c12),
                0.16,
            );
        }
        // Seat, controls and hollow steering wheel.
        block(&mut a, v(-0.54, 1.045, 0.0), v(0.4, 0.05, 0.4), DARK, 0.5);
        block(
            &mut a,
            v(-0.53, 1.115, 0.0),
            v(0.46, 0.1, 0.46),
            RUBBER,
            1.0,
        );
        part(
            &mut a,
            Primitive::CustomAG,
            v(-0.8, 1.39, 0.0),
            v(0.1, 0.5, 0.44),
            Quaternion::from_rotation_z(0.16),
            RUBBER,
            1.0,
        );
        block(
            &mut a,
            v(0.37, 0.845, 0.0),
            v(0.33, 0.59, 0.7),
            YELLOW,
            0.85,
        );
        part(
            &mut a,
            Primitive::CustomAG,
            v(0.253, 1.082, 0.0),
            v(0.012, 0.13, 0.44),
            Quaternion::from_rotation_z(0.9273),
            DARK,
            0.45,
        );
        rod(
            &mut a,
            v(0.3, 1.1, 0.04),
            v(0.1, 1.31, 0.04),
            0.024,
            DARK,
            0.5,
        );
        let steering = Matrix4x4::from_rotation_translation(
            Quaternion::from_rotation_z(0.21_f32.atan2(-0.2)),
            v(0.1, 1.31, 0.04),
        );
        let mut wheel = GeneratedAsset::default();
        part(
            &mut wheel,
            Primitive::CustomAK,
            Vector3::ZERO,
            Vector3::ONE,
            Quaternion::IDENTITY,
            RUBBER,
            1.0,
        );
        for k in 0..3 {
            let t = k as f32 * TAU / 3.0 + 0.5;
            rod(
                &mut wheel,
                v(-0.01, 0.0, 0.0),
                v(0.0, t.cos() * 0.16, t.sin() * 0.16),
                0.009,
                DARK,
                0.5,
            );
        }
        a.append(&wheel, steering);
        for k in 0..3 {
            let z = -0.2 - k as f32 * 0.055;
            let end = v(0.25 - k as f32 * 0.012, 1.3 - k as f32 * 0.01, z - 0.01);
            rod(&mut a, v(0.33, 1.12, z), end, 0.007, BARE, 0.8);
            part(
                &mut a,
                Primitive::Sphere,
                end,
                Vector3::splat(0.04),
                Quaternion::IDENTITY,
                RUBBER,
                1.0,
            );
        }
        // Open overhead protection: sloped uprights and eight narrow slats.
        let z = GUARD_TOP_Y;
        for side in [-1.0, 1.0] {
            beam(
                &mut a,
                v(0.47, 1.08, side * 0.4),
                v(0.27, z, side * 0.46),
                0.06,
                0.05,
                DARK,
            );
            beam(
                &mut a,
                v(-1.0, 1.0, side * 0.44),
                v(-0.95, z, side * 0.46),
                0.06,
                0.05,
                DARK,
            );
            beam(
                &mut a,
                v(0.3, z, side * 0.46),
                v(-0.98, z, side * 0.46),
                0.05,
                0.06,
                DARK,
            );
            block(
                &mut a,
                v(0.405, 1.66, side * 0.47),
                v(0.085, 0.1, 0.13),
                DARK,
                0.45,
            );
            a.emissive(
                Primitive::CustomAG,
                v(0.449, 1.66, side * 0.47),
                v(0.006, 0.075, 0.105),
                Color::srgb_hex(0xfff0d2),
                0.7,
            );
            rod(
                &mut a,
                v(0.385, 1.5, side * 0.42),
                v(0.42, 1.52, side * 0.57),
                0.008,
                DARK,
                0.5,
            );
            block(
                &mut a,
                v(0.42, 1.52, side * 0.573),
                v(0.022, 0.17, 0.1),
                DARK,
                0.5,
            );
            block(
                &mut a,
                v(0.408, 1.52, side * 0.57),
                v(0.002, 0.15, 0.084),
                BARE,
                1.0,
            );
        }
        for x in [0.28, -0.96] {
            block(&mut a, v(x, z, 0.0), v(0.05, 0.06, 0.92), DARK, 0.8);
        }
        for k in 0..8 {
            block(
                &mut a,
                v(-0.83 + k as f32 * 0.139, z + 0.012, 0.0),
                v(0.03, 0.028, 0.9),
                DARK,
                0.8,
            );
        }
        part(
            &mut a,
            Primitive::Cylinder,
            v(-0.86, z + 0.045, 0.3),
            v(0.09, 0.03, 0.09),
            Quaternion::IDENTITY,
            DARK,
            0.5,
        );
        a.emissive(
            Primitive::Sphere,
            v(-0.86, z + 0.105, 0.3),
            v(0.08, 0.09, 0.08),
            Color::srgb_hex(0xff8812),
            0.9,
        );
        // Rear LPG cylinder and two retaining belts. Rounded caps meet the body.
        let tank = v(-1.4, 1.435, 0.0);
        part(
            &mut a,
            Primitive::Cylinder,
            tank,
            v(0.31, 0.54, 0.31),
            Quaternion::from_rotation_x(FRAC_PI_2),
            GALV,
            0.8,
        );
        for side in [-1.0, 1.0] {
            part(
                &mut a,
                Primitive::Sphere,
                tank + Vector3::Z * side * 0.27,
                v(0.31, 0.31, 0.20),
                Quaternion::IDENTITY,
                GALV,
                0.8,
            );
            part(
                &mut a,
                Primitive::Cylinder,
                tank + Vector3::Z * side * 0.2,
                v(2.0 * 0.159, 0.035, 2.0 * 0.159),
                Quaternion::from_rotation_x(FRAC_PI_2),
                DARK,
                0.35,
            );
            block(
                &mut a,
                v(-1.4, 1.262, side * 0.2),
                v(0.3, 0.07, 0.04),
                DARK,
                0.5,
            );
        }
        rod(
            &mut a,
            tank + Vector3::Z * 0.36,
            tank + Vector3::Z * 0.425,
            0.09,
            GALV,
            0.7,
        );
        line(
            &mut a,
            &[
                tank + Vector3::Z * 0.41,
                v(-1.35, 1.415, 0.46),
                v(-1.2, 1.285, 0.44),
                v(-1.07, 1.1, 0.38),
                v(-1.0, 0.98, 0.36),
            ],
            0.012,
            RUBBER,
        );
        // U-shaped mast channels, telescopic carriage, hydraulic cylinders, lift chains.
        for side in [-1.0, 1.0] {
            let z = side * 0.375;
            for x in [0.607, 0.723] {
                block(
                    &mut a,
                    v(x, 1.05, z - side * 0.0325),
                    v(0.014, 1.94, 0.065),
                    DARK,
                    0.75,
                );
            }
            block(&mut a, v(MAST_X, 1.05, z), v(0.13, 1.94, 0.014), DARK, 0.75);
            block(
                &mut a,
                v(MAST_X, 1.06 + r, side * 0.335),
                v(0.085, 1.86, 0.036),
                BARE,
                0.95,
            );
            rod(
                &mut a,
                v(0.36, 0.66, side * 0.3),
                v(0.5, 0.777, side * 0.317),
                0.034,
                DARK,
                0.55,
            );
            rod(
                &mut a,
                v(0.5, 0.777, side * 0.317),
                v(0.6, 0.86, side * 0.33),
                0.018,
                BARE,
                1.0,
            );
            let z = side * 0.13;
            let top = 1.9 + r;
            part(
                &mut a,
                Primitive::Cylinder,
                v(0.67, top, z),
                v(0.098, 0.04, 0.098),
                Quaternion::from_rotation_x(FRAC_PI_2),
                DARK,
                0.7,
            );
            for x in [0.725, 0.615] {
                rod(
                    &mut a,
                    v(x, if x > 0.7 { 0.5 + o } else { 1.0 }, z),
                    v(x, top, z),
                    0.008,
                    WORN,
                    0.75,
                );
                if ctx.quality != Quality::Low {
                    let y0 = if x > 0.7 { 0.5 + o } else { 1.0 };
                    let n = ((top - y0) / 0.058).round() as usize;
                    for k in 0..n {
                        let y = y0 + (k as f32 + 0.5) * (top - y0) / n as f32;
                        block(
                            &mut a,
                            v(x, y, z),
                            v(0.011, 0.05, if k % 2 == 0 { 0.022 } else { 0.034 }),
                            WORN,
                            if k % 2 == 0 { 0.75 } else { 0.55 },
                        );
                    }
                }
            }
            line(
                &mut a,
                &[
                    v(0.6, 1.25, side * 0.22),
                    v(0.59, 1.65 + r * 0.6, side * 0.22),
                    v(0.655, 1.86 + r, side * 0.225),
                    v(0.735, 1.6 + r * 1.2, side * 0.22),
                    v(0.74, 0.56 + o, side * 0.22),
                ],
                0.011,
                RUBBER,
            );
        }
        for (y, w) in [(1.96, 0.78), (0.42, 0.78), (1.99 + r, 0.66)] {
            block(&mut a, v(0.60, y, 0.0), v(0.04, 0.09, w), DARK, 0.8);
        }
        rod(
            &mut a,
            v(0.645, 0.145, 0.0),
            v(0.645, 1.295, 0.0),
            0.048,
            DARK,
            0.6,
        );
        rod(
            &mut a,
            v(0.645, 1.31, 0.0),
            v(0.645, 1.95 + r, 0.0),
            0.027,
            BARE,
            1.0,
        );
        let mut carriage = GeneratedAsset::default();
        for y in [0.18, 0.56] {
            block(
                &mut carriage,
                v(0.755, y, 0.0),
                v(0.04, 0.1, 1.02),
                DARK,
                0.8,
            );
        }
        for side in [-1.0, 1.0] {
            block(
                &mut carriage,
                v(0.745, 0.37, side * 0.3),
                v(0.03, 0.5, 0.06),
                DARK,
                0.8,
            );
            block(
                &mut carriage,
                v(0.755, 1.0, side * 0.5),
                v(0.03, 0.78, 0.04),
                DARK,
                0.8,
            );
            part(
                &mut carriage,
                Primitive::CustomAJ,
                v(0.0, 0.0, side * 0.26),
                Vector3::ONE,
                Quaternion::IDENTITY,
                WORN,
                0.8,
            );
            block(
                &mut carriage,
                v(0.772, 0.635, side * 0.26),
                v(0.075, 0.05, 0.112),
                DARK,
                0.55,
            );
        }
        for y in [1.39, 1.0] {
            block(
                &mut carriage,
                v(0.755, y, 0.0),
                v(0.03, 0.04, 1.04),
                DARK,
                0.8,
            );
        }
        for k in -2..=2 {
            block(
                &mut carriage,
                v(0.755, 1.0, k as f32 * 0.165),
                v(0.02, 0.76, 0.02),
                DARK,
                0.8,
            );
        }
        a.append(&carriage, Matrix4x4::from_translation(Vector3::Y * o));
        // ID numbers use source stencil glyphs on the actual side/rear surfaces.
        let text = format!("{:02}", self.number);
        for side in [-1.0, 1.0] {
            let mut decal = GeneratedAsset::default();
            label(&mut decal, &text, 0.30, 0.19);
            a.append(
                &decal,
                Matrix4x4::from_rotation_translation(
                    Quaternion::from_rotation_y(if side > 0.0 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    }),
                    v(-0.84, 0.8, side * 0.4715),
                ),
            );
            let mut decal = GeneratedAsset::default();
            label(&mut decal, "SALTLINE", 0.42, 0.085);
            a.append(
                &decal,
                Matrix4x4::from_rotation_translation(
                    Quaternion::from_rotation_y(if side > 0.0 {
                        0.0
                    } else {
                        std::f32::consts::PI
                    }),
                    v(-1.39, 0.99, side * 0.5625),
                ),
            );
        }
        a
    }
}

fn label(a: &mut GeneratedAsset, text: &str, width: f32, height: f32) {
    let dx = width / (6 * text.len()) as f32;
    let dy = height / 7.0;
    for (i, ch) in text.chars().enumerate() {
        let Some(rows) = super::stencil::glyph(ch) else {
            continue;
        };
        for (y, &row) in rows.iter().enumerate() {
            let mut x = 0;
            while x < 5 {
                if row & (1 << (4 - x)) == 0 {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < 5 && row & (1 << (4 - x)) != 0 {
                    x += 1;
                }
                a.material_box(
                    v(
                        (i * 6) as f32 * dx + (start + x) as f32 * dx * 0.5 - width * 0.5,
                        height * 0.5 - (y as f32 + 0.5) * dy,
                        0.0,
                    ),
                    v((x - start) as f32 * dx, dy, 0.0007),
                    Color::rgb(0.012, 0.012, 0.012),
                    Surface::PAINTED_METAL,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    #[test]
    fn source_forklift_geometry_and_raised_forks() {
        let low = generate(&Forklift::YARD, 6, Quality::Low);
        let high = generate(&Forklift::YARD, 6, Quality::High);
        assert!(high.len() > low.len() && high.len() < 550);
        assert_eq!(
            low.parts
                .iter()
                .filter(|p| matches!(p.shape, Primitive::CustomAH | Primitive::CustomAI))
                .count(),
            4
        );
        assert_eq!(
            low.parts
                .iter()
                .filter(|p| p.shape == Primitive::CustomAJ && p.transform.w_axis.y == YARD_LIFT)
                .count(),
            2
        );
        assert!(low.parts.iter().any(|p| p.shape == Primitive::CustomAK));
        assert!(low.parts.iter().any(|p| p.surface == material(TIRE)));
        for m in [
            rounded_box(),
            tire(true),
            tire(false),
            fork_tine(),
            steering_ring(),
            fender(),
        ] {
            assert!(
                !m.vertices.is_empty()
                    && m.indices.iter().all(|&i| (i as usize) < m.vertices.len())
            );
            assert!(
                m.vertices
                    .iter()
                    .all(|v| Vector3::from_array(v.normal).is_normalized())
            );
        }
    }
}
