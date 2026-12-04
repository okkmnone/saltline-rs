//! Real indexed PAC-9 receiver and open sight-housing meshes.
//!
//! Game-owned authored cross-sections replace the former square receiver core
//! and six disconnected box edges. The engine uploads these only as generic
//! indexed meshes and never contains weapon-specific geometry.
use engine::{
    math::{Vector2, Vector3},
    world::scene::{MeshSource, MeshVertex},
};

fn mesh() -> MeshSource {
    MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    }
}

fn triangle(out: &mut MeshSource, a: Vector3, b: Vector3, c: Vector3, exterior: Vector3) {
    let unflipped = (b - a).cross(c - a);
    if unflipped.length_squared() < 1.0e-18 {
        return;
    }
    let swapped = unflipped.dot(exterior) < 0.0;
    let normal = if swapped { -unflipped } else { unflipped }.normalize();
    let start = out.vertices.len() as u16;
    for point in [a, b, c] {
        out.vertices
            .push(MeshVertex::new(point.to_array(), normal.to_array()));
    }
    if swapped {
        out.indices
            .extend_from_slice(&[start, start + 2, start + 1]);
    } else {
        out.indices
            .extend_from_slice(&[start, start + 1, start + 2]);
    }
}
fn quad(out: &mut MeshSource, corners: [Vector3; 4], normal: Vector3) {
    triangle(out, corners[0], corners[1], corners[2], normal);
    triangle(out, corners[0], corners[2], corners[3], normal);
}

const SOURCE_RECEIVER_OUTLINE: [Vector2; 6] = [
    Vector2::new(-0.100, -0.020),
    Vector2::new(0.100, -0.020),
    Vector2::new(0.100, 0.027),
    Vector2::new(0.093, 0.034),
    Vector2::new(-0.088, 0.034),
    Vector2::new(-0.100, 0.024),
];

fn source_rounded_rectangle(
    x_min: f32,
    y_min: f32,
    x_max: f32,
    y_max: f32,
    radius: f32,
    segments: usize,
) -> Vec<Vector2> {
    let mut points = Vec::with_capacity(segments * 4);
    for (center, start) in [
        (
            Vector2::new(x_max - radius, y_min + radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (Vector2::new(x_max - radius, y_max - radius), 0.0),
        (
            Vector2::new(x_min + radius, y_max - radius),
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Vector2::new(x_min + radius, y_min + radius),
            std::f32::consts::PI,
        ),
    ] {
        for step in 0..=segments {
            let angle = start + step as f32 / segments as f32 * std::f32::consts::FRAC_PI_2;
            points.push(center + Vector2::new(angle.cos(), angle.sin()) * radius);
        }
    }
    points
}

/// Browser fC(): eight-point 3mm corner-radius receiver service aperture.
fn source_service_aperture() -> Vec<Vector2> {
    source_rounded_rectangle(-0.012, -0.010, 0.060, 0.012, 0.003, 1)
}

/// Browser Dv(): the opposite 112 x 7.5mm rounded charging/ejection slot.
fn source_bolt_aperture() -> Vec<Vector2> {
    let length = 0.112_f32;
    let width = 0.0075_f32;
    let radius = width * 0.5;
    let center = 0.032_f32;
    let half_straight = length * 0.5 - radius;
    let mut points = Vec::with_capacity(10);
    for step in 0..=4 {
        let angle = -std::f32::consts::FRAC_PI_2 + step as f32 / 4.0 * std::f32::consts::PI;
        points.push(Vector2::new(
            center + half_straight + angle.cos() * radius,
            angle.sin() * radius + 0.007,
        ));
    }
    for step in 0..=4 {
        let angle = std::f32::consts::FRAC_PI_2 + step as f32 / 4.0 * std::f32::consts::PI;
        points.push(Vector2::new(
            center - half_straight + angle.cos() * radius,
            angle.sin() * radius + 0.007,
        ));
    }
    points
}

fn receiver_point(point: Vector2, x: f32) -> Vector3 {
    Vector3::new(x, point.y, -point.x)
}

/// Browser xr(): one extruded receiver half-shell with a real through-aperture.
/// The bridge is intentionally duplicated at both ends of the hole contour so
/// the deterministic ear clipper can triangulate the weakly-simple cap.
fn extruded_receiver_half(
    out: &mut MeshSource,
    outline: &[Vector2],
    hole: &[Vector2],
    x_min: f32,
    x_max: f32,
    bridge_outer: usize,
    bridge_hole: usize,
) {
    let side = |point: Vector2, x: f32| receiver_point(point, x);
    for edge in 0..outline.len() {
        let next = (edge + 1) % outline.len();
        let a = outline[edge];
        let b = outline[next];
        let normal = Vector3::new(0.0, -(b.x - a.x), -(b.y - a.y)).normalize_or_zero();
        quad(
            out,
            [
                side(a, x_min),
                side(a, x_max),
                side(b, x_max),
                side(b, x_min),
            ],
            normal,
        );
    }
    for edge in 0..hole.len() {
        let next = (edge + 1) % hole.len();
        let a = hole[edge];
        let b = hole[next];
        let normal = Vector3::new(0.0, -(b.x - a.x), -(b.y - a.y)).normalize_or_zero();
        quad(
            out,
            [
                side(a, x_min),
                side(a, x_max),
                side(b, x_max),
                side(b, x_min),
            ],
            -normal,
        );
    }

    let mut cap = outline[..=bridge_outer].to_vec();
    cap.push(hole[bridge_hole]);
    for offset in 1..hole.len() {
        cap.push(hole[(bridge_hole + hole.len() - offset) % hole.len()]);
    }
    cap.push(hole[bridge_hole]);
    cap.push(outline[bridge_outer]);
    cap.extend_from_slice(&outline[bridge_outer + 1..]);
    let cap_points = cap
        .iter()
        .map(|point| receiver_point(*point, 0.0))
        .collect::<Vec<_>>();
    for [a, b, c] in super::pac9_hardware::triangulate_yz(&cap_points) {
        triangle(
            out,
            receiver_point(cap[a], x_min),
            receiver_point(cap[b], x_min),
            receiver_point(cap[c], x_min),
            Vector3::NEG_X,
        );
        triangle(
            out,
            receiver_point(cap[a], x_max),
            receiver_point(cap[c], x_max),
            receiver_point(cap[b], x_max),
            Vector3::X,
        );
    }
}

fn inset_corner(contour: &[Vector2], index: usize, inset: f32) -> Vector2 {
    let point = contour[index];
    let incoming = (point - contour[(index + contour.len() - 1) % contour.len()]).normalize();
    let outgoing = (contour[(index + 1) % contour.len()] - point).normalize();
    (incoming.perp() + outgoing.perp()) * (inset / (1.0 + incoming.dot(outgoing))) + point
}

fn optic_wall(out: &mut MeshSource, contour: &[Vector2], front: f32, rear: f32, bevel: f32) {
    for i in 0..contour.len() {
        let j = (i + 1) % contour.len();
        let outside = -(contour[j] - contour[i]).perp().extend(0.0);
        let a = inset_corner(contour, i, bevel);
        let b = inset_corner(contour, j, bevel);
        let rim = |index: usize, z: f32| contour[index].extend(z);
        let front_wall = front + bevel;
        let rear_wall = rear - bevel;
        quad(
            out,
            [
                rim(i, front_wall),
                rim(i, rear_wall),
                rim(j, rear_wall),
                rim(j, front_wall),
            ],
            outside,
        );
        if bevel > 0.0 {
            quad(
                out,
                [
                    a.extend(front),
                    rim(i, front_wall),
                    rim(j, front_wall),
                    b.extend(front),
                ],
                outside,
            );
            quad(
                out,
                [
                    rim(i, rear_wall),
                    a.extend(rear),
                    b.extend(rear),
                    rim(j, rear_wall),
                ],
                outside,
            );
        }
    }
}

fn optic_bezel(out: &mut MeshSource, outline: &[Vector2], front: f32, rear: f32, bevel: f32) {
    let source_points = outline
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let point = inset_corner(outline, i, bevel);
            Vector3::new(0.0, point.x, point.y)
        })
        .collect::<Vec<_>>();
    let at_depth = |index: usize, z: f32| {
        let point = source_points[index];
        Vector3::new(point.y, point.z, z)
    };
    for [a, b, c] in super::pac9_hardware::triangulate_yz(&source_points) {
        triangle(
            out,
            at_depth(a, front),
            at_depth(b, front),
            at_depth(c, front),
            Vector3::NEG_Z,
        );
        triangle(
            out,
            at_depth(a, rear),
            at_depth(b, rear),
            at_depth(c, rear),
            Vector3::Z,
        );
    }
    optic_wall(out, outline, front, rear, bevel);
}

fn optic_ring(
    out: &mut MeshSource,
    outer: [Vector2; 6],
    inner: [Vector2; 6],
    front: f32,
    rear: f32,
    bevel: f32,
) {
    optic_wall(out, &outer, front, rear, bevel);
    let mut aperture = inner;
    aperture.reverse();
    optic_wall(out, &aperture, front, rear, bevel);
    for (z, normal) in [(front, Vector3::NEG_Z), (rear, Vector3::Z)] {
        for i in 0..outer.len() {
            let j = (i + 1) % outer.len();
            quad(
                out,
                [
                    inset_corner(&outer, i, bevel).extend(z),
                    inset_corner(&outer, j, bevel).extend(z),
                    inset_corner(&inner, j, -bevel).extend(z),
                    inset_corner(&inner, i, -bevel).extend(z),
                ],
                normal,
            );
        }
    }
}

/// Browser w_()/xr(): two independently extruded, squeezed receiver shells.
/// The positive-X shell has the rounded service recess; the negative-X shell
/// has the long rounded bolt/ejection aperture. No filled decal substitutes
/// for either opening.
pub(crate) fn receiver_shells() -> MeshSource {
    let mut result = mesh();
    let service = source_service_aperture();
    let bolt = source_bolt_aperture();
    extruded_receiver_half(
        &mut result,
        &SOURCE_RECEIVER_OUTLINE,
        &service,
        0.0,
        0.0205,
        1,
        1,
    );
    extruded_receiver_half(
        &mut result,
        &SOURCE_RECEIVER_OUTLINE,
        &bolt,
        -0.0205,
        0.0,
        1,
        1,
    );

    // Browser xr() applies sm(...,9) before dm() squeezes this mesh.
    super::pac9_hardware::apply_source_vertex_colors(&mut result, 9.0);
    super::pac9_hardware::apply_source_squeeze(&mut result);
    result
}

pub(crate) fn receiver() -> MeshSource {
    let mut result = receiver_shells();

    // The stock tube is part of the same anodized browser group as the
    // receiver shells, so merge it into CustomF instead of adding a new bind.
    let stock = super::pac9_hardware::stock_tube();
    let offset = result.vertices.len() as u16;
    result.vertices.extend(stock.vertices);
    result
        .indices
        .extend(stock.indices.into_iter().map(|index| index + offset));
    super::pac9_hardware::append_anodized_receiver_details(&mut result);
    result
}

/// Source anodized housing and open-bottom outer bezel.
pub(crate) fn optic() -> MeshSource {
    use super::pac9_optic::{
        HOUSING, OUTER_FRONT_Z, OUTER_HOUSING, OUTER_REAR_Z, WINDOW, WINDOW_FRONT_Z, WINDOW_REAR_Z,
    };
    let mut result = mesh();
    optic_ring(
        &mut result,
        HOUSING,
        WINDOW,
        WINDOW_FRONT_Z,
        WINDOW_REAR_Z,
        0.001,
    );
    let mut bezel = OUTER_HOUSING;
    bezel.reverse();
    optic_bezel(&mut result, &bezel, OUTER_FRONT_Z, OUTER_REAR_Z, 0.0003);
    super::pac9_hardware::apply_source_vertex_colors(&mut result, 9.0);
    super::pac9_hardware::apply_source_squeeze(&mut result);
    result
}

/// Source matte liner and separate lens seat. Both keep the center open.
pub(super) fn append_optic_liner(out: &mut MeshSource) {
    use super::pac9_optic::{SIGHT_Y, WINDOW};
    let center = Vector2::new(0.0, SIGHT_Y);
    let scaled = |factor| WINDOW.map(|point| center + (point - center) * factor);
    let mut liner = mesh();
    optic_ring(
        &mut liner,
        scaled(1.004),
        scaled(0.982),
        -0.0342,
        -0.0078,
        0.0,
    );
    optic_ring(&mut liner, WINDOW, scaled(0.955), -0.0318, -0.0304, 0.0);
    super::pac9_hardware::apply_source_vertex_colors(&mut liner, 0.0);
    for vertex in &mut liner.vertices {
        vertex.color = [0.012, 0.012, 0.013].map(|value| value * vertex.color[0]);
    }
    let offset = out.vertices.len() as u16;
    out.vertices.extend(liner.vertices);
    out.indices
        .extend(liner.indices.into_iter().map(|index| offset + index));
}

/// Closed, bevelled and swept pistol grip profile, reused by every firearm.
/// Local unit dimensions are scaled per weapon, while the mesh itself
/// supplies curved front/back, chamfered edges and an anatomical palm swell.
pub(crate) fn grip() -> MeshSource {
    const SIDES: usize = 20;
    const RINGS: usize = 12;
    let mut mesh = mesh();
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let width = 0.68 + 0.32 * (t * std::f32::consts::FRAC_PI_2).sin();
        let depth = 0.78 + 0.22 * (t * std::f32::consts::PI).sin();
        let curve = (1.0 - t).powi(2) * 0.11 - t * 0.035;
        for side in 0..=SIDES {
            let a = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            let x = 0.5 * a.cos().signum() * a.cos().abs().powf(0.72) * width;
            let z = 0.5 * a.sin().signum() * a.sin().abs().powf(0.70) * depth + curve;
            // Slight front-finger groove and smoothed pommel; no
            // six-faced cardboard-box handle.
            let finger = (a * 3.0 + t * 7.0).sin() * 0.007 * (t * (1.0 - t) * 4.0);
            let p = Vector3::new(x + finger, t - 0.5, z);
            let n = Vector3::new(
                a.cos() / width.max(0.01),
                -(width - 0.72) * 0.06 * (1.0 - t),
                a.sin() / depth.max(0.01),
            )
            .normalize();
            mesh.vertices
                .push(MeshVertex::new(p.to_array(), n.to_array()));
        }
    }
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let a = (ring * (SIDES + 1) + side) as u16;
            let b = a + (SIDES + 1) as u16;
            mesh.indices
                .extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    for (ring, normal, up) in [(0, Vector3::NEG_Y, false), (RINGS, Vector3::Y, true)] {
        let center_id = mesh.vertices.len() as u16;
        mesh.vertices.push(MeshVertex::new(
            [0.0, ring as f32 / RINGS as f32 - 0.5, 0.0],
            normal.to_array(),
        ));
        let start = mesh.vertices.len() as u16;
        for side in 0..SIDES {
            let pos = mesh.vertices[ring * (SIDES + 1) + side].position;
            mesh.vertices.push(MeshVertex::new(pos, normal.to_array()));
        }
        for side in 0..SIDES {
            let a = start + side as u16;
            let b = start + ((side + 1) % SIDES) as u16;
            if up {
                mesh.indices.extend_from_slice(&[center_id, b, a]);
            } else {
                mesh.indices.extend_from_slice(&[center_id, a, b]);
            }
        }
    }
    mesh
}

/// Browser w_()/xr()/Dv(): one indexed, hollow octagonal PAC-9 handguard
/// with the source 21mm envelope, 2.8mm wall, rounded-slot layout and eight
/// longitudinal corner rods. The openings are real gaps through the shell;
/// the barrel and short inner sleeve remain visible behind them.
fn handguard_panel_patch(
    out: &mut MeshSource,
    angle: f32,
    tangent_min: f32,
    tangent_max: f32,
    z_min: f32,
    z_max: f32,
) {
    let normal = Vector3::new(angle.cos(), angle.sin(), 0.0);
    let tangent = Vector3::new(-angle.sin(), angle.cos(), 0.0);
    let point =
        |radius: f32, across: f32, z: f32| normal * radius + tangent * across + Vector3::Z * z;
    let outer_radius = 0.021_f32;
    let inner_radius = outer_radius - 0.0028;
    let outer = [
        point(outer_radius, tangent_min, z_min),
        point(outer_radius, tangent_max, z_min),
        point(outer_radius, tangent_max, z_max),
        point(outer_radius, tangent_min, z_max),
    ];
    let inner = [
        point(inner_radius, tangent_min, z_min),
        point(inner_radius, tangent_max, z_min),
        point(inner_radius, tangent_max, z_max),
        point(inner_radius, tangent_min, z_max),
    ];
    quad(out, outer, normal);
    quad(out, inner, -normal);
    quad(out, [outer[0], outer[3], inner[3], inner[0]], -tangent);
    quad(out, [outer[1], inner[1], inner[2], outer[2]], tangent);
    quad(
        out,
        [outer[0], inner[0], inner[1], outer[1]],
        Vector3::NEG_Z,
    );
    quad(out, [outer[3], outer[2], inner[2], inner[3]], Vector3::Z);
}

fn handguard_rod(out: &mut MeshSource, angle: f32) {
    const SIDES: usize = 8;
    let center = Vector3::new(angle.cos(), angle.sin(), 0.0) * 0.0197;
    let point = |side: usize, z: f32| {
        let phase = side as f32 * std::f32::consts::TAU / SIDES as f32;
        center + Vector3::new(phase.cos(), phase.sin(), 0.0) * 0.003 + Vector3::Z * z
    };
    let z_min = -0.398_f32;
    let z_max = -0.101_f32;
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        let a = point(side, z_min);
        let b = point(next, z_min);
        let c = point(next, z_max);
        let d = point(side, z_max);
        let normal = ((a + b) * 0.5 - center).normalize();
        quad(out, [a, b, c, d], normal);
        triangle(
            out,
            Vector3::new(center.x, center.y, z_min),
            b,
            a,
            Vector3::NEG_Z,
        );
        triangle(
            out,
            Vector3::new(center.x, center.y, z_max),
            d,
            c,
            Vector3::Z,
        );
    }
}

pub(crate) fn handguard() -> MeshSource {
    const WIDTH: f32 = 0.0177;
    const Z_MIN: f32 = -0.398;
    const Z_MAX: f32 = -0.101;
    let mut out = mesh();
    for side in 0..8 {
        let angle = side as f32 * std::f32::consts::TAU / 8.0;
        let (centers, slot_length, slot_width): (Vec<f32>, f32, f32) = match side {
            0 | 4 | 6 => (
                vec![0.130, 0.177, 0.224, 0.271, 318.0_f32 / 1000.0, 0.365],
                0.032,
                0.007,
            ),
            3 => (
                vec![0.124, 0.151, 0.178, 0.205, 0.232, 0.259, 0.286],
                0.013,
                0.0052,
            ),
            2 => (Vec::new(), 0.0, 0.0),
            _ => (
                vec![
                    0.124, 0.151, 0.178, 0.205, 0.232, 0.259, 0.286, 0.313, 0.340, 0.367,
                ],
                0.013,
                0.0052,
            ),
        };
        if centers.is_empty() {
            handguard_panel_patch(&mut out, angle, -WIDTH * 0.5, WIDTH * 0.5, Z_MIN, Z_MAX);
            continue;
        }
        let lip = (WIDTH - slot_width) * 0.5;
        handguard_panel_patch(
            &mut out,
            angle,
            -WIDTH * 0.5,
            -slot_width * 0.5,
            Z_MIN,
            Z_MAX,
        );
        handguard_panel_patch(&mut out, angle, slot_width * 0.5, WIDTH * 0.5, Z_MIN, Z_MAX);
        let mut holes = centers
            .into_iter()
            .map(|center| {
                let center_z = -center;
                (center_z - slot_length * 0.5, center_z + slot_length * 0.5)
            })
            .collect::<Vec<_>>();
        holes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cursor = Z_MIN;
        for (start, end) in holes {
            if start > cursor {
                handguard_panel_patch(&mut out, angle, -WIDTH * 0.5, WIDTH * 0.5, cursor, start);
            }
            cursor = cursor.max(end);
        }
        if cursor < Z_MAX {
            handguard_panel_patch(&mut out, angle, -WIDTH * 0.5, WIDTH * 0.5, cursor, Z_MAX);
        }
        // Preserve the source's narrow side lips around each rounded slot.
        debug_assert!(lip > slot_width * 0.5);
    }
    for side in 0..8 {
        handguard_rod(&mut out, (side as f32 + 0.5) * std::f32::consts::TAU / 8.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anatomically_swept_pistol_grip_is_closed_indexed_not_a_cube() {
        let shape = grip();
        assert_eq!(shape.indices.len(), 12 * 20 * 6 + 2 * 20 * 3);
        assert!(shape.vertices.len() > 250);
        assert!(
            shape
                .vertices
                .iter()
                .all(|v| v.position.iter().all(|f| f.is_finite()))
        );
        let bottom = shape.vertices[0].position;
        let top = shape.vertices[12 * 21].position;
        assert!(
            (bottom[0] - top[0]).abs() > 0.1,
            "the hand-grip silhouette must visibly taper towards the heel"
        );
    }
    #[test]
    fn receiver_is_two_source_extrusions_with_valid_indexed_apertures() {
        let m = receiver_shells();
        assert!(m.vertices.len() > 180);
        assert!(m.indices.len().is_multiple_of(3));
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        assert!(
            m.vertices
                .iter()
                .all(|v| v.normal.iter().all(|x| x.is_finite()))
        );
        let right_edge = m
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(0.0_f32, f32::max);
        assert!((right_edge - 0.0205 * 0.86).abs() < 1e-6);
    }
    #[test]
    fn optic_is_one_hollow_indexed_mesh_not_a_filled_cube() {
        let m = optic();
        assert!(m.vertices.len() >= 170);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        assert!(
            m.vertices
                .iter()
                .all(|v| v.normal.iter().all(|x| x.is_finite()))
        );
        let aperture_center = Vector2::new(0.0, 0.069);
        // No triangle inside the original clear aperture at the front face.
        for triangle in m.indices.as_chunks::<3>().0 {
            let a = Vector3::from_array(m.vertices[triangle[0] as usize].position);
            let b = Vector3::from_array(m.vertices[triangle[1] as usize].position);
            let c = Vector3::from_array(m.vertices[triangle[2] as usize].position);
            let midpoint = (a + b + c) / 3.0;
            assert!(
                !(midpoint.truncate().distance(aperture_center) < 0.004
                    && (midpoint.z - super::super::pac9_optic::WINDOW_FRONT_Z).abs() < 0.004),
                "optic center must remain transparent and open"
            );
        }
    }
}
