//! Source xb() harbour workboat, placed beside the quay at (31.5,-1.6,21)
//! and rotated -90 degrees about Y. The hull/cabin/rigging remain visual-only.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, MeshSource, MeshVertex, Primitive, Surface},
};

pub const SOURCE_BOAT_ORIGIN: Vector3 = Vector3::new(31.5, -1.6, 21.0);
pub const SOURCE_BOAT_YAW: f32 = -std::f32::consts::FRAC_PI_2;
pub const BOAT_DECK_CENTER: Vector3 =
    Vector3::new(SOURCE_BOAT_ORIGIN.x, -1.37, SOURCE_BOAT_ORIGIN.z - 0.64);
pub const BOAT_DECK_SIZE: Vector3 = Vector3::new(1.72, 0.06, 5.48);

pub struct SourceBoat;

const HULL: Color = Color::rgb(0.48, 0.51, 0.51);
const DECK: Color = Color::rgb(0.62, 0.64, 0.62);
const DARK: Color = Color::rgb(0.075, 0.095, 0.105);
const GLASS: Color = Color::rgb(0.13, 0.23, 0.27);
const ORANGE: Color = Color::rgb(0.78, 0.31, 0.10);
const STEEL: Color = Color::rgb(0.30, 0.35, 0.37);
const ROPE: Color = Color::rgb(0.22, 0.20, 0.16);

fn box_part(
    asset: &mut GeneratedAsset,
    at: Vector3,
    size: Vector3,
    color: Color,
    surface: Surface,
) {
    asset.material_box(at, size, color, surface);
}
fn beam(asset: &mut GeneratedAsset, a: Vector3, b: Vector3, r: f32, color: Color) {
    asset.beam(a, b, r, color);
}

fn push_hull_triangle(mesh: &mut MeshSource, a: Vector3, b: Vector3, c: Vector3, outward: Vector3) {
    let cross = (b - a).cross(c - a);
    if cross.length_squared() < 1.0e-12 {
        return;
    }
    let flipped = cross.dot(outward) < 0.0;
    let normal = if flipped { -cross } else { cross }.normalize();
    let start = mesh.vertices.len() as u16;
    for point in [a, b, c] {
        mesh.vertices
            .push(MeshVertex::new(point.to_array(), normal.to_array()));
    }
    if flipped {
        mesh.indices
            .extend_from_slice(&[start, start + 2, start + 1]);
    } else {
        mesh.indices
            .extend_from_slice(&[start, start + 1, start + 2]);
    }
}

/// Browser xb() hull side shell. The seven original keel/chine/shear stations
/// are triangulated as a continuous double-sided loft, not a cuboid hull.
pub(crate) fn hull_mesh() -> MeshSource {
    const X: [f32; 7] = [-3.4, -2.0, -0.5, 1.0, 2.0, 2.8, 3.3];
    const BEAM: [f32; 7] = [0.90, 0.93, 0.93, 0.85, 0.62, 0.34, 0.08];
    const SHEER: [f32; 7] = [0.22, 0.22, 0.24, 0.30, 0.42, 0.56, 0.70];
    const KEEL: [f32; 7] = [-0.30, -0.32, -0.33, -0.30, -0.15, 0.15, 0.62];
    let mut mesh = MeshSource {
        vertices: Vec::with_capacity(168),
        indices: Vec::with_capacity(168),
    };
    for side in [-1.0_f32, 1.0] {
        for station in 0..X.len() - 1 {
            let a = Vector3::new(X[station], KEEL[station], 0.0);
            let b = Vector3::new(X[station + 1], KEEL[station + 1], 0.0);
            let c = Vector3::new(X[station], SHEER[station], side * BEAM[station]);
            let d = Vector3::new(X[station + 1], SHEER[station + 1], side * BEAM[station + 1]);
            let e = Vector3::new(
                X[station],
                0.5 + (SHEER[station] - 0.22).max(0.0) * 0.6,
                side * (BEAM[station] + 0.1),
            );
            let f = Vector3::new(
                X[station + 1],
                0.5 + (SHEER[station + 1] - 0.22).max(0.0) * 0.6,
                side * (BEAM[station + 1] + 0.1),
            );
            let outward = |center: Vector3| {
                if center.x.abs() > 3.39 {
                    Vector3::new(center.x, 0.0, 0.0)
                } else {
                    Vector3::new(0.0, center.y - 0.45, center.z)
                }
            };
            for [p, q, r] in [[a, b, d], [a, d, c], [c, d, f], [c, f, e]] {
                push_hull_triangle(&mut mesh, p, q, r, outward((p + q + r) / 3.0));
            }
        }
        let keel = Vector3::new(-3.4, KEEL[0], 0.0);
        let sheer = Vector3::new(-3.4, SHEER[0], side * BEAM[0]);
        let rail = Vector3::new(-3.4, 0.78, side * (BEAM[0] + 0.1));
        let center = Vector3::new(-3.4, 0.78, 0.0);
        push_hull_triangle(&mut mesh, keel, sheer, rail, Vector3::new(-1.0, 0.0, 0.0));
        push_hull_triangle(&mut mesh, keel, rail, center, Vector3::new(-1.0, 0.0, 0.0));
    }

    // Browser xb() also wraps the perimeter in a 60-segment, 12-sided
    // TubeGeometry with radius 0.27m. This rounded outer gunwale/rub rail
    // keeps the hull from reading as a set of flat triangular plates.
    const PATH: [Vector3; 13] = [
        Vector3::new(-3.35, 0.50, 1.03),
        Vector3::new(-1.60, 0.50, 1.06),
        Vector3::new(0.50, 0.52, 1.05),
        Vector3::new(1.80, 0.58, 0.93),
        Vector3::new(2.75, 0.68, 0.60),
        Vector3::new(3.30, 0.78, 0.22),
        Vector3::new(3.43, 0.80, 0.00),
        Vector3::new(3.30, 0.78, -0.22),
        Vector3::new(2.75, 0.68, -0.60),
        Vector3::new(1.80, 0.58, -0.93),
        Vector3::new(0.50, 0.52, -1.05),
        Vector3::new(-1.60, 0.50, -1.06),
        Vector3::new(-3.35, 0.50, -1.03),
    ];
    let curve = |parameter: f32| {
        let t = parameter.clamp(0.0, (PATH.len() - 1) as f32);
        let segment = (t.floor() as usize).min(PATH.len() - 2);
        let u = t - segment as f32;
        let p1 = PATH[segment];
        let p2 = PATH[segment + 1];
        let p0 = if segment == 0 {
            p1 * 2.0 - p2
        } else {
            PATH[segment - 1]
        };
        let p3 = if segment + 2 >= PATH.len() {
            p2 * 2.0 - p1
        } else {
            PATH[segment + 2]
        };
        let u2 = u * u;
        let u3 = u2 * u;
        (p1 * 2.0
            + (p2 - p0) * u
            + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * u2
            + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * u3)
            * 0.5
    };
    let mut arc = Vec::with_capacity(601);
    let mut arc_length = vec![0.0_f32; 601];
    for sample in 0..=600 {
        arc.push(curve((PATH.len() - 1) as f32 * sample as f32 / 600.0));
        if sample > 0 {
            arc_length[sample] = arc_length[sample - 1] + arc[sample].distance(arc[sample - 1]);
        }
    }
    let total_length = *arc_length.last().unwrap();
    let point_at = |fraction: f32| {
        let distance = fraction.clamp(0.0, 1.0) * total_length;
        let upper = arc_length
            .partition_point(|&value| value < distance)
            .min(600);
        if upper == 0 {
            return arc[0];
        }
        let lower = upper - 1;
        let span = (arc_length[upper] - arc_length[lower]).max(1e-6);
        arc[lower].lerp(arc[upper], (distance - arc_length[lower]) / span)
    };
    let mut rings = Vec::with_capacity(61);
    for ring in 0..=60 {
        let fraction = ring as f32 / 60.0;
        let center = point_at(fraction);
        let tangent = (point_at((fraction + 0.002).min(1.0))
            - point_at((fraction - 0.002).max(0.0)))
        .normalize();
        let mut normal = tangent.cross(Vector3::Y).normalize_or_zero();
        if normal.length_squared() < 0.5 {
            normal = tangent.cross(Vector3::Z).normalize();
        }
        let binormal = tangent.cross(normal).normalize();
        let mut section = [Vector3::ZERO; 12];
        for (side, vertex) in section.iter_mut().enumerate() {
            let angle = side as f32 * std::f32::consts::TAU / 12.0;
            let radial = normal * angle.cos() + binormal * angle.sin();
            *vertex = center + radial * 0.27;
        }
        rings.push(section);
    }
    for ring in 0..60 {
        for side in 0..12 {
            let next = (side + 1) % 12;
            let a = rings[ring][side];
            let b = rings[ring][next];
            let c = rings[ring + 1][next];
            let d = rings[ring + 1][side];
            let outward =
                ((a + b + c + d) * 0.25 - point_at((ring as f32 + 0.5) / 60.0)).normalize();
            push_hull_triangle(&mut mesh, a, b, c, outward);
            push_hull_triangle(&mut mesh, a, c, d, outward);
        }
    }
    mesh
}

impl GenerateAsset for SourceBoat {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        // Browser xb(): the hull shell is an authored indexed mesh with
        // source keel, chine and flared sheer stations. The source deck is
        // offset aft; the old full-length grey box incorrectly filled the bow.
        asset.add_surface(
            Primitive::CustomR,
            Vector3::ZERO,
            Vector3::ONE,
            Quaternion::IDENTITY,
            HULL,
            Surface::new(0.48, 0.32, 0.0, 6.0),
        );
        box_part(
            &mut asset,
            Vector3::new(-0.64, 0.23, 0.0),
            Vector3::new(5.48, 0.06, 1.72),
            DECK,
            Surface::new(0.72, 0.08, 0.0, 4.0),
        );
        box_part(
            &mut asset,
            Vector3::new(2.425, 0.41, 0.0),
            Vector3::new(0.85, 0.30, 1.24),
            HULL,
            Surface::PAINTED_METAL,
        );
        box_part(
            &mut asset,
            Vector3::new(-3.40, 0.45, 0.0),
            Vector3::new(0.12, 0.70, 1.84),
            HULL,
            Surface::PAINTED_METAL,
        );
        for z in [-0.93, 0.93] {
            beam(
                &mut asset,
                Vector3::new(-3.25, 0.58, z * 0.88),
                Vector3::new(2.75, 0.70, z * 0.28),
                0.045,
                DARK,
            );
        }
        // Browser xb(): open speedboat helm, not an enclosed wheelhouse.
        box_part(
            &mut asset,
            Vector3::new(0.65, 0.69, 0.0),
            Vector3::new(0.70, 0.86, 0.80),
            ORANGE,
            Surface::PAINTED_METAL,
        );
        beam(
            &mut asset,
            Vector3::new(0.28, 1.14, 0.0),
            Vector3::new(0.86, 1.30, 0.0),
            0.05,
            DARK,
        );
        asset.add_surface(
            Primitive::Box,
            Vector3::new(0.95, 1.20, 0.0),
            Vector3::new(0.024, 0.50, 0.84),
            Quaternion::from_rotation_z(0.42),
            GLASS,
            Surface::OPTIC,
        );
        let screen_top = Vector3::new(
            0.95 - 0.42_f32.sin() * 0.52,
            1.20 + 0.42_f32.cos() * 0.52,
            0.0,
        );
        for z in [-0.43, 0.43] {
            beam(
                &mut asset,
                Vector3::new(0.95, 1.20, z),
                Vector3::new(screen_top.x, screen_top.y, z),
                0.016,
                STEEL,
            );
        }
        // Six-spoke helm and its short angled support.
        beam(
            &mut asset,
            Vector3::new(0.20, 1.12, -0.12),
            Vector3::new(0.36, 1.03, -0.12),
            0.02,
            STEEL,
        );
        for spoke in 0..6 {
            let angle = spoke as f32 * std::f32::consts::TAU / 6.0;
            beam(
                &mut asset,
                Vector3::new(0.20, 1.12, -0.12),
                Vector3::new(0.20 + angle.cos() * 0.17, 1.12 + angle.sin() * 0.17, -0.12),
                0.01,
                STEEL,
            );
        }
        // Browser xb() source seats: two low orange cushions, black backs
        // and exposed tubular side supports on the open deck.
        for x in [-1.75_f32, -0.75] {
            box_part(
                &mut asset,
                Vector3::new(x, 0.54, 0.0),
                Vector3::new(0.56, 0.56, 0.40),
                ORANGE,
                Surface::PAINTED_METAL,
            );
            box_part(
                &mut asset,
                Vector3::new(x, 0.875, 0.0),
                Vector3::new(0.60, 0.11, 0.44),
                DARK,
                Surface::RUBBER,
            );
            box_part(
                &mut asset,
                Vector3::new(x - 0.30, 1.065, 0.0),
                Vector3::new(0.08, 0.27, 0.40),
                DARK,
                Surface::RUBBER,
            );
            for z in [-0.22, 0.22] {
                beam(
                    &mut asset,
                    Vector3::new(x + 0.30, 0.60, z),
                    Vector3::new(x + 0.30, 1.02, 0.0),
                    0.014,
                    STEEL,
                );
            }
        }
        // Browser xb(): the orange aft fender is localised, not a long
        // invented safety stripe across both sides of the hull.
        box_part(
            &mut asset,
            Vector3::new(-2.675, 0.42, 0.0),
            Vector3::new(0.45, 0.32, 0.60),
            ORANGE,
            Surface::PAINTED_METAL,
        );
        // Source mast, antenna and crossbar are mounted at the aft end.
        beam(
            &mut asset,
            Vector3::new(-2.75, 2.0, -0.55),
            Vector3::new(-2.75, 2.0, 0.55),
            0.03,
            STEEL,
        );
        beam(
            &mut asset,
            Vector3::new(-2.75, 2.0, 0.42),
            Vector3::new(-2.90, 3.70, 0.46),
            0.011,
            STEEL,
        );
        beam(
            &mut asset,
            Vector3::new(-2.75, 2.0, 0.0),
            Vector3::new(-2.75, 2.12, 0.0),
            0.05,
            DARK,
        );
        asset.emissive(
            Primitive::Sphere,
            Vector3::new(-2.75, 2.10, -0.36),
            Vector3::splat(0.07),
            Color::rgb(0.92, 0.15, 0.08),
            0.7,
        );
        // Source grab rails frame only the open helm station.
        for z in [-0.46, 0.46] {
            beam(
                &mut asset,
                Vector3::new(0.35, 0.30, z),
                Vector3::new(0.35, 1.0, z),
                0.02,
                STEEL,
            );
            beam(
                &mut asset,
                Vector3::new(0.35, 1.0, z),
                Vector3::new(0.95, 1.0, z),
                0.02,
                STEEL,
            );
        }
        // Source mooring lines extend from the bow and port quarter.
        for (a, b) in [
            (Vector3::new(3.2, 0.95, 0.05), Vector3::new(4.6, 2.12, 2.3)),
            (
                Vector3::new(-3.25, 0.82, 0.95),
                Vector3::new(-4.6, 2.12, 2.3),
            ),
        ] {
            beam(&mut asset, a, b, 0.025, ROPE);
        }
        // Life ring, cleats, fenders and hull scuppers.
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(1.02, 0.72, 0.0),
            Vector3::new(0.52, 0.14, 0.52),
            Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2),
            ORANGE,
            Surface::PAINTED_METAL,
        );
        for z in [-0.36, 0.36] {
            box_part(
                &mut asset,
                Vector3::new(-3.52, 0.60, z),
                Vector3::new(0.16, 0.36, 0.32),
                STEEL,
                Surface::RUBBER,
            );
            box_part(
                &mut asset,
                Vector3::new(-3.79, 1.09, z),
                Vector3::new(0.62, 0.62, 0.46),
                DARK,
                Surface::RUBBER,
            );
            beam(
                &mut asset,
                Vector3::new(-3.92, 0.0, z),
                Vector3::new(-3.92, 0.75, z),
                0.03,
                DARK,
            );
        }
        for x in [-1.8, -0.9, 0.0, 0.9, 1.8] {
            for z in [-0.89, 0.89] {
                box_part(
                    &mut asset,
                    Vector3::new(x, 0.66, z),
                    Vector3::new(0.11, 0.08, 0.03),
                    DARK,
                    Surface::STEEL,
                );
            }
        }
        if ctx.quality != Quality::Low {
            for z in [-0.76, 0.76] {
                for x in [-2.2, -1.7, -1.2, 1.4, 1.9, 2.4] {
                    box_part(
                        &mut asset,
                        Vector3::new(x, 1.36, z),
                        Vector3::new(0.04, 0.04, 0.04),
                        DARK,
                        Surface::STEEL,
                    );
                }
            }
            for x in [-0.65, -0.35, 0.0, 0.35, 0.65] {
                box_part(
                    &mut asset,
                    Vector3::new(x, 1.28, -0.42),
                    Vector3::new(0.18, 0.025, 0.025),
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
        asset
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;

    #[test]
    fn source_boat_hull_is_a_curved_mesh_and_the_helm_is_open() {
        let hull = hull_mesh();
        assert!(hull.vertices.len() > 4_000);
        assert!(hull.indices.len() > 4_000);
        assert_eq!(hull.indices.len() % 3, 0);
        assert!(
            hull.indices
                .iter()
                .all(|&i| usize::from(i) < hull.vertices.len())
        );
        assert!(hull.vertices.iter().all(|vertex| {
            Vector3::from_array(vertex.position).is_finite()
                && Vector3::from_array(vertex.normal).is_finite()
        }));
        let min_x = hull
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = hull
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_z = hull
            .vertices
            .iter()
            .map(|v| v.position[2])
            .fold(f32::INFINITY, f32::min);
        let max_z = hull
            .vertices
            .iter()
            .map(|v| v.position[2])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(min_x < -3.34);
        assert!(max_x > 3.42);
        assert!(min_z < -1.3);
        assert!(max_z > 1.3);

        let low = generate(&SourceBoat, 711, Quality::Low);
        let high = generate(&SourceBoat, 711, Quality::High);
        assert!(low.len() > 35 && low.len() < 180);
        assert!(high.len() > low.len());
        assert!(low.parts.iter().any(|p| p.shape == Primitive::CustomR));
        assert!(low.parts.iter().any(|p| p.surface == Surface::OPTIC));
        assert!(low.parts.iter().any(|p| p.surface == Surface::RUBBER));
        assert!(
            !low.parts.iter().any(|part| {
                part.shape == Primitive::Box
                    && (part.transform.w_axis.y - 2.02).abs() < 0.01
                    && part.transform.x_axis.length() > 2.0
            }),
            "the source boat has an open helm, not a large enclosed wheelhouse"
        );
        let world = Matrix4x4::from_rotation_translation(
            Quaternion::from_rotation_y(SOURCE_BOAT_YAW),
            SOURCE_BOAT_ORIGIN,
        );
        let transformed = world.transform_point3(Vector3::new(3.2, 0.95, 0.05));
        assert!((transformed.x - 31.45).abs() < 1e-4);
        assert!((transformed.z - 24.2).abs() < 1e-4);
    }
}
