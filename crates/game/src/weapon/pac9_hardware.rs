//! PAC-9 Longshore game-owned open-ended barrel lathe and continuous
//! 49-tooth Picatinny rail. These are *indexed mesh geometry* instead of
//! cuboids and disconnected primitive-cylinder plugs.
//!
//! Source: docs/saltline/index.html w_(), Cn() source lathe stations and
//! qo(x,z0,z1) original 49 rail-tooth cross-sections. All distances are metres.
use engine::{
    math::{Quaternion, Vector2, Vector3},
    world::scene::{MeshSource, MeshVertex},
};

const BARREL_SECTORS: usize = 20;
const BARREL_STATIONS: &[(f32, f32)] = &[
    // Browser main Cn() barrel ends at the 459mm shoulder. The muzzle
    // collar, inner tube, three retaining rings and open crown are distinct
    // source lathe draws below, not one over-smoothed tube.
    (0.0950, 0.0115),
    (0.1500, 0.0115),
    (0.1530, 0.0095),
    (0.2850, 0.0095),
    (0.2880, 0.0090),
    (0.3220, 0.0090),
    (0.3260, 0.0086),
    (0.4350, 0.0086),
    (0.4370, 0.0092),
    (0.4530, 0.0092),
    (0.4550, 0.0075),
    (0.4590, 0.0075),
];

fn vertex(p: Vector3, n: Vector3) -> MeshVertex {
    MeshVertex::new(p.to_array(), n.to_array())
}
fn tri(mesh: &mut MeshSource, a: Vector3, b: Vector3, c: Vector3, out: Vector3) {
    let cross = (b - a).cross(c - a);
    if cross.length_squared() < 1.0e-17 {
        return;
    }
    let flip = cross.dot(out) < 0.0;
    let n = if flip { -cross } else { cross }.normalize();
    let base = mesh.vertices.len() as u16;
    mesh.vertices.push(vertex(a, n));
    mesh.vertices.push(vertex(b, n));
    mesh.vertices.push(vertex(c, n));
    if flip {
        mesh.indices.extend_from_slice(&[base, base + 2, base + 1]);
    } else {
        mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
}
fn quad(mesh: &mut MeshSource, a: Vector3, b: Vector3, c: Vector3, d: Vector3, out: Vector3) {
    tri(mesh, a, b, c, out);
    tri(mesh, a, c, d, out);
}
fn source_im(x: f32, y: f32, z: f32) -> f32 {
    let phase = f64::from(x) * 12.9898 + f64::from(y) * 78.233 + f64::from(z) * 37.719;
    let value = phase.sin() * 43_758.545_3;
    (value - value.floor()) as f32
}

/// Browser sm(): source vertex-color microvariation and edge-wear multiplier.
pub(crate) fn apply_source_vertex_colors(mesh: &mut MeshSource, wear_strength: f32) {
    for vertex in &mut mesh.vertices {
        let position = Vector3::from_array(vertex.position);
        let normal = Vector3::from_array(vertex.normal).normalize_or_zero();
        let mut multiplier = 0.9
            + 0.2
                * source_im(
                    (position.x * 70.0).round(),
                    (position.y * 70.0).round(),
                    (position.z * 70.0).round(),
                );
        if wear_strength > 0.0 && normal.abs().max_element() < 0.95 {
            let wear = source_im(
                (position.x * 300.0).round(),
                (position.y * 300.0).round(),
                (position.z * 300.0).round(),
            );
            let edge = ((wear - 0.84) / 0.16).max(0.0);
            multiplier *= 1.0 + wear_strength * 1.6 * edge * edge;
        }
        vertex.color = [multiplier; 3];
    }
}

/// Browser dm(): apply the source position-based squeeze to a generated mesh.
pub(crate) fn apply_source_squeeze(mesh: &mut MeshSource) {
    for vertex in &mut mesh.vertices {
        if vertex.position[2] > -0.1002 && vertex.position[1] < 0.0341 {
            vertex.position[0] *= 0.86;
            vertex.normal[0] /= 0.86;
            vertex.normal = Vector3::from_array(vertex.normal)
                .normalize_or_zero()
                .to_array();
        }
    }
}

fn source_lathe_noise(
    z: f32,
    angle: f32,
    segment: usize,
    sector: usize,
    radial_normal: f32,
    axial_normal: f32,
    wear_strength: f32,
) -> f32 {
    let mut multiplier =
        0.9 + 0.2 * source_im((z * 150.0).round(), (angle * 3.0).round(), segment as f32);
    if radial_normal.abs() > 0.25 && axial_normal.abs() > 0.25 {
        let wear = source_im(sector as f32 * 7.1, segment as f32 * 3.3, z * 100.0);
        let edge = ((wear - 0.84) / 0.16).max(0.0);
        multiplier *= 1.0 + wear_strength * 1.6 * edge * edge;
    }
    multiplier
}

/// Shader tint and source edge-wear strength for a generated submesh.
#[derive(Clone, Copy)]
pub(super) struct SourcePaint {
    pub(super) tint: [f32; 3],
    pub(super) wear_strength: f32,
}

/// Browser rotation and receiver-region squeeze for a generated submesh.
#[derive(Clone, Copy)]
pub(super) struct SourcePose {
    rotation: Quaternion,
    squeeze: bool,
}

impl SourcePose {
    pub(super) const fn squeezed(rotation: Quaternion) -> Self {
        Self {
            rotation,
            squeeze: true,
        }
    }
    pub(super) const fn unsqueezed(rotation: Quaternion) -> Self {
        Self {
            rotation,
            squeeze: false,
        }
    }
}

/// Browser Wi(): rounded BoxGeometry(3,3,3), including the source bevel
/// clamp, spherical edge normals and sm() vertex-color noise.
pub(super) fn append_rounded_box(
    mesh: &mut MeshSource,
    size: Vector3,
    center: Vector3,
    bevel: f32,
    tint: [f32; 3],
    wear_strength: f32,
    pose: SourcePose,
) {
    let half = size * 0.5;
    let bevel = bevel.max(0.0).min((half.min_element() - 1e-4).max(0.0));
    let segments = [-1.0_f32, -1.0 / 3.0, 1.0 / 3.0, 1.0];
    let faces = [
        (Vector3::X, Vector3::Y, Vector3::Z, half.x),
        (Vector3::NEG_X, Vector3::NEG_Y, Vector3::Z, half.x),
        (Vector3::Y, Vector3::Z, Vector3::X, half.y),
        (Vector3::NEG_Y, Vector3::NEG_Z, Vector3::X, half.y),
        (Vector3::Z, Vector3::X, Vector3::Y, half.z),
        (Vector3::NEG_Z, Vector3::NEG_X, Vector3::Y, half.z),
    ];
    for (face_normal, u_axis, v_axis, face_extent) in faces {
        let u_extent = half.dot(u_axis.abs());
        let v_extent = half.dot(v_axis.abs());
        let base = mesh.vertices.len() as u16;
        for v_index in 0..4 {
            for u_index in 0..4 {
                let local = face_normal * face_extent
                    + u_axis * (segments[u_index] * u_extent)
                    + v_axis * (segments[v_index] * v_extent);
                let clamped =
                    local.clamp(-half + Vector3::splat(bevel), half - Vector3::splat(bevel));
                let delta = local - clamped;
                let boundary_count = [
                    local.x.abs() >= half.x - 1e-5,
                    local.y.abs() >= half.y - 1e-5,
                    local.z.abs() >= half.z - 1e-5,
                ]
                .into_iter()
                .filter(|is_boundary| *is_boundary)
                .count();
                let mut rounded_position = local;
                let mut normal = face_normal;
                if delta.length_squared() > 1e-10 && boundary_count >= 2 {
                    normal = delta.normalize();
                    rounded_position = clamped + normal * bevel;
                }

                let mut multiplier = 0.9
                    + 0.2
                        * source_im(
                            (rounded_position.x * 70.0).round(),
                            (rounded_position.y * 70.0).round(),
                            (rounded_position.z * 70.0).round(),
                        );
                if wear_strength > 0.0 && normal.abs().max_element() < 0.95 {
                    let wear = source_im(
                        (rounded_position.x * 300.0).round(),
                        (rounded_position.y * 300.0).round(),
                        (rounded_position.z * 300.0).round(),
                    );
                    let edge = ((wear - 0.84) / 0.16).max(0.0);
                    multiplier *= 1.0 + wear_strength * 1.6 * edge * edge;
                }

                let mut position = center + pose.rotation * rounded_position;
                let mut world_normal = pose.rotation * normal;
                if pose.squeeze && position.z > -0.1002 && position.y < 0.0341 {
                    position.x *= 0.86;
                    world_normal.x /= 0.86;
                    world_normal = world_normal.normalize();
                }
                mesh.vertices.push(MeshVertex::with_color(
                    position.to_array(),
                    world_normal.to_array(),
                    tint.map(|channel| channel * multiplier),
                ));
            }
        }
        for v_index in 0..3_u16 {
            for u_index in 0..3_u16 {
                let a = base + v_index * 4 + u_index;
                let b = a + 1;
                let d = a + 4;
                let c = d + 1;
                mesh.indices.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
    }
}

pub(super) fn append_oriented_lathe_profile(
    mesh: &mut MeshSource,
    stations: &[(f32, f32)],
    sectors: usize,
    center: Vector3,
    tint: [f32; 3],
    wear_strength: f32,
    pose: SourcePose,
) {
    let mut part = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    append_lathe_profile(
        &mut part,
        stations,
        sectors,
        Vector2::ZERO,
        tint,
        wear_strength,
        None,
    );
    for vertex in &mut part.vertices {
        let mut position = center + pose.rotation * Vector3::from_array(vertex.position);
        let mut normal = pose.rotation * Vector3::from_array(vertex.normal);
        if pose.squeeze && position.z > -0.1002 && position.y < 0.0341 {
            position.x *= 0.86;
            normal.x /= 0.86;
            normal = normal.normalize();
        }
        vertex.position = position.to_array();
        vertex.normal = normal.to_array();
    }
    let offset = mesh.vertices.len() as u16;
    mesh.vertices.extend(part.vertices);
    mesh.indices
        .extend(part.indices.into_iter().map(|index| index + offset));
}

/// Browser Fi(): a beveled cylinder whose axis is local X after rotateY(PI/2).
pub(super) fn append_fi(
    mesh: &mut MeshSource,
    radius: f32,
    length: f32,
    center: Vector3,
    sectors: usize,
    paint: SourcePaint,
    source_squeeze: bool,
) {
    let bevel = (radius * 0.25).min(length * 0.25);
    let half = length * 0.5;
    let stations = [
        (-half, 0.0),
        (-half, radius - bevel),
        (-half + bevel, radius),
        (half - bevel, radius),
        (half, radius - bevel),
        (half, 0.0),
    ];
    append_oriented_lathe_profile(
        mesh,
        &stations,
        sectors,
        center,
        paint.tint,
        paint.wear_strength,
        if source_squeeze {
            SourcePose::squeezed(Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2))
        } else {
            SourcePose::unsqueezed(Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2))
        },
    );
}

/// Source phosphate receiver/selector/muzzle/rear-sight hardware and trigger guard.
pub(crate) fn phosphate_hardware() -> MeshSource {
    let mut mesh = trigger_guard();
    let phosphate_tint = [0.4, 0.4, 0.42];
    for (center, size) in [
        (
            Vector3::new(-0.0135, 0.006, 0.0),
            Vector3::new(0.004, 0.036, 0.190),
        ),
        (
            Vector3::new(0.0145, 0.022, 0.0),
            Vector3::new(0.004, 0.012, 0.190),
        ),
        (
            Vector3::new(0.0145, -0.014, 0.0),
            Vector3::new(0.004, 0.008, 0.190),
        ),
    ] {
        append_rounded_box(
            &mut mesh,
            size,
            center,
            0.0005,
            phosphate_tint,
            0.0,
            SourcePose::squeezed(Quaternion::IDENTITY),
        );
    }

    for (radius, length, center, sectors, tint, wear) in [
        (
            0.0038,
            0.0396,
            Vector3::new(0.0, -0.031, 0.086),
            12,
            [5.5, 5.5, 5.7],
            0.0,
        ),
        (
            0.0038,
            0.0396,
            Vector3::new(0.0, -0.029, -0.087),
            12,
            [5.5, 5.5, 5.7],
            0.0,
        ),
        (
            0.0022,
            0.0392,
            Vector3::new(0.0, -0.040, 0.012),
            8,
            [5.5, 5.5, 5.7],
            0.0,
        ),
        (
            0.0022,
            0.0392,
            Vector3::new(0.0, -0.032, 0.032),
            8,
            [5.5, 5.5, 5.7],
            0.0,
        ),
        (
            0.0068,
            0.0040,
            Vector3::new(-0.0205, -0.036, 0.048),
            14,
            [1.0, 1.0, 1.0],
            5.0,
        ),
        (
            0.0068,
            0.0040,
            Vector3::new(0.0205, -0.036, 0.048),
            14,
            [1.0, 1.0, 1.0],
            5.0,
        ),
        (
            0.0058,
            0.0050,
            Vector3::new(0.0205, -0.042, -0.016),
            12,
            [1.0, 1.0, 1.0],
            5.0,
        ),
    ] {
        append_fi(
            &mut mesh,
            radius,
            length,
            center,
            sectors,
            SourcePaint {
                tint,
                wear_strength: wear,
            },
            true,
        );
    }

    append_rounded_box(
        &mut mesh,
        Vector3::new(0.0045, 0.024, 0.013),
        Vector3::new(-0.0212, -0.030, -0.022),
        0.0015,
        [1.0, 1.0, 1.0],
        5.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
    for index in 0..4 {
        append_rounded_box(
            &mut mesh,
            Vector3::new(0.0012, 0.002, 0.012),
            Vector3::new(-0.0238, -0.021 - index as f32 * 0.0045, -0.022),
            0.0005,
            [1.0, 1.0, 1.0],
            5.0,
            SourcePose::squeezed(Quaternion::IDENTITY),
        );
    }
    for side in [-1.0_f32, 1.0] {
        append_rounded_box(
            &mut mesh,
            Vector3::new(0.004, 0.006, 0.024),
            Vector3::new(side * 0.0228, -0.036, 0.036),
            0.0015,
            [1.0, 1.0, 1.0],
            5.0,
            SourcePose::squeezed(Quaternion::from_rotation_x(0.5)),
        );
    }

    // Browser a[] optic mounting screws: two independently faceted X-axis
    // pairs, whose 6/10-sector cross-sections are not generic cylinders.
    for z in [0.009_f32, 0.033] {
        append_fi(
            &mut mesh,
            0.004,
            0.0042,
            Vector3::new(-0.020, 0.0452, -z),
            6,
            SourcePaint {
                tint: [5.5, 5.5, 5.7],
                wear_strength: 0.0,
            },
            false,
        );
        append_fi(
            &mut mesh,
            0.003,
            0.0022,
            Vector3::new(0.016, 0.0452, -z),
            10,
            SourcePaint {
                tint: [5.5, 5.5, 5.7],
                wear_strength: 0.0,
            },
            false,
        );
    }

    // Browser w_() optic side dial, four side pins and top adjustment knob.
    const OPTIC_SIDE_DIAL: [(f32, f32); 6] = [
        (-0.0060, 0.0),
        (-0.0060, 0.0052),
        (-0.0054, 0.0058),
        (0.0036, 0.0058),
        (0.0042, 0.0052),
        (0.0042, 0.0),
    ];
    append_oriented_lathe_profile(
        &mut mesh,
        &OPTIC_SIDE_DIAL,
        14,
        Vector3::new(0.0222, 0.0625, -0.021),
        [1.0, 1.0, 1.0],
        5.0,
        SourcePose::unsqueezed(Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2)),
    );
    for z in [0.012, 0.030] {
        for side in [-1.0_f32, 1.0] {
            append_fi(
                &mut mesh,
                0.0016,
                0.0012,
                Vector3::new(side * 0.0195, 0.0555, -z),
                8,
                SourcePaint {
                    tint: [5.5, 5.5, 5.7],
                    wear_strength: 0.0,
                },
                false,
            );
        }
    }
    append_fi(
        &mut mesh,
        0.0030,
        0.0022,
        Vector3::new(0.009, 0.0842, -0.014),
        12,
        SourcePaint {
            tint: [5.5, 5.5, 5.7],
            wear_strength: 0.0,
        },
        false,
    );

    append_rounded_box(
        &mut mesh,
        Vector3::new(0.010, 0.003, 0.008),
        Vector3::new(0.0, 0.0392, 0.0985),
        0.0008,
        [1.0, 1.0, 1.0],
        5.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
    for index in 0..4 {
        append_rounded_box(
            &mut mesh,
            Vector3::new(0.0092, 0.0008, 0.001),
            Vector3::new(0.0, 0.0409, 0.0958 + index as f32 * 0.0018),
            0.0003,
            [1.0, 1.0, 1.0],
            5.0,
            SourcePose::squeezed(Quaternion::IDENTITY),
        );
    }
    for side in [-1.0_f32, 1.0] {
        append_rounded_box(
            &mut mesh,
            Vector3::new(0.0125, 0.0042, 0.042),
            Vector3::new(0.0, side * 0.0096, -0.496),
            0.0012,
            [1.0, 1.0, 1.0],
            5.0,
            SourcePose::squeezed(Quaternion::IDENTITY),
        );
    }
    append_rounded_box(
        &mut mesh,
        Vector3::new(0.014, 0.009, 0.030),
        Vector3::new(0.0, 0.0145, -0.302),
        0.002,
        [1.0, 1.0, 1.0],
        5.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
    super::pac9_accessories::append_phosphate(&mut mesh);
    mesh
}

/// Browser Cn(): append one source lathe profile, preserving its independent
/// sector count, center, vertex palette and edge-wear mask.
pub(super) fn append_lathe_profile(
    mesh: &mut MeshSource,
    stations: &[(f32, f32)],
    sectors: usize,
    center: Vector2,
    tint: [f32; 3],
    wear_strength: f32,
    dark_bore_below: Option<f32>,
) {
    for (segment, pair) in stations.windows(2).enumerate() {
        let [(z0, r0), (z1, r1)] = [pair[0], pair[1]];
        let radial = (z1 - z0).hypot(r1 - r0).max(1e-8);
        let radial_normal = (z1 - z0) / radial;
        let axial_normal = (r1 - r0) / radial;
        let base = mesh.vertices.len() as u16;

        for sector in 0..=sectors {
            let angle = sector as f32 * std::f32::consts::TAU / sectors as f32;
            let (sin, cos) = angle.sin_cos();
            for (z, radius) in [(z0, r0), (z1, r1)] {
                let normal = Vector3::new(radial_normal * cos, radial_normal * sin, axial_normal);
                let mut multiplier = source_lathe_noise(
                    z,
                    angle,
                    segment,
                    sector,
                    radial_normal,
                    axial_normal,
                    wear_strength,
                );
                if dark_bore_below.is_some_and(|threshold| radius < threshold) {
                    multiplier *= 0.25;
                }
                mesh.vertices.push(MeshVertex::with_color(
                    [center.x + radius * cos, center.y + radius * sin, -z],
                    normal.to_array(),
                    tint.map(|channel| channel * multiplier),
                ));
            }
        }

        for sector in 0..sectors {
            let first = base + (sector * 2) as u16;
            mesh.indices.extend_from_slice(&[
                first,
                first + 1,
                first + 2,
                first + 2,
                first + 1,
                first + 3,
            ]);
        }
    }
}

/// Browser Cn() source group a: the main barrel, separate support collar,
/// inner sleeve, stepped muzzle shroud, three retention rings and open crown.
pub(crate) fn barrel() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    append_lathe_profile(
        &mut mesh,
        BARREL_STATIONS,
        BARREL_SECTORS,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        5.0,
        None,
    );

    const SUPPORT_COLLAR: [(f32, f32); 6] = [
        (0.2860, 0.0092),
        (0.2860, 0.0135),
        (0.2875, 0.0142),
        (0.3165, 0.0142),
        (318.0_f32 / 1000.0, 0.0135),
        (318.0_f32 / 1000.0, 0.0092),
    ];
    append_lathe_profile(
        &mut mesh,
        &SUPPORT_COLLAR,
        16,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        5.0,
        None,
    );

    const INNER_SLEEVE: [(f32, f32); 4] = [
        (0.1000, 0.0),
        (0.1000, 0.0026),
        (0.3000, 0.0026),
        (0.3000, 0.0),
    ];
    append_lathe_profile(
        &mut mesh,
        &INNER_SLEEVE,
        8,
        Vector2::new(0.0, 0.0172),
        [5.5, 5.5, 5.7],
        0.0,
        None,
    );

    const MUZZLE_COLLAR: [(f32, f32); 6] = [
        (0.4590, 0.0075),
        (0.4590, 0.0108),
        (0.4605, 0.0116),
        (0.4770, 0.0116),
        (0.4780, 0.0110),
        (0.4780, 0.0052),
    ];
    append_lathe_profile(
        &mut mesh,
        &MUZZLE_COLLAR,
        20,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        5.0,
        None,
    );

    const MUZZLE_INNER_TUBE: [(f32, f32); 2] = [(0.4770, 0.0052), (0.5170, 0.0052)];
    append_lathe_profile(
        &mut mesh,
        &MUZZLE_INNER_TUBE,
        12,
        Vector2::ZERO,
        [0.4, 0.4, 0.42],
        0.0,
        None,
    );

    for z in [0.4865_f32, 0.4965, 0.5065] {
        let ring = [
            (z - 0.0019, 0.0052),
            (z - 0.0019, 0.0110),
            (z - 0.0012, 0.0116),
            (z + 0.0012, 0.0116),
            (z + 0.0019, 0.0110),
            (z + 0.0019, 0.0052),
        ];
        append_lathe_profile(
            &mut mesh,
            &ring,
            20,
            Vector2::ZERO,
            [1.0, 1.0, 1.0],
            5.0,
            None,
        );
    }

    const MUZZLE_CROWN: [(f32, f32); 8] = [
        (0.5145, 0.0052),
        (0.5145, 0.0110),
        (0.5155, 0.0116),
        (0.5270, 0.0116),
        (0.5305, 0.0102),
        (0.5305, 0.0048),
        (0.5260, 0.0036),
        (0.4950, 0.0036),
    ];
    append_lathe_profile(
        &mut mesh,
        &MUZZLE_CROWN,
        20,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        5.0,
        Some(0.0047),
    );

    apply_source_squeeze(&mut mesh);
    mesh
}

/// Browser Cn() stock tube in the anodized group, including its 1.5mm
/// shoulder step and six-sided receiver-end collar.
pub(crate) fn stock_tube() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    const STOCK_TUBE: [(f32, f32); 4] = [
        (-0.2920, 0.0),
        (-0.2920, 0.0142),
        (-0.2905, 0.0148),
        (-0.1000, 0.0148),
    ];
    append_lathe_profile(
        &mut mesh,
        &STOCK_TUBE,
        20,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        9.0,
        None,
    );
    const STOCK_COLLAR: [(f32, f32); 6] = [
        (-0.1220, 0.0148),
        (-0.1220, 0.0185),
        (-0.1205, 0.0195),
        (-0.1115, 0.0195),
        (-0.1100, 0.0185),
        (-0.1100, 0.0148),
    ];
    append_lathe_profile(
        &mut mesh,
        &STOCK_COLLAR,
        12,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        13.5,
        None,
    );

    // Browser dm() squeezes all positive-Z receiver/stock vertices in the
    // same y range, preserving the elliptical cross-section.
    for vertex in &mut mesh.vertices {
        if vertex.position[2] > -0.1002 && vertex.position[1] < 0.0341 {
            vertex.position[0] *= 0.86;
            vertex.normal[0] /= 0.86;
            vertex.normal = Vector3::from_array(vertex.normal).normalize().to_array();
        }
    }
    mesh
}

/// Remaining browser r[] rounded receiver covers/side rails, merged into the
/// anodized CustomF mesh so the source material and squeeze stay identical.
pub(crate) fn append_anodized_receiver_details(mesh: &mut MeshSource) {
    append_rounded_box(
        mesh,
        Vector3::new(0.009, 0.020, 0.018),
        Vector3::new(0.0225, 0.004, -0.026),
        0.003,
        [1.0, 1.0, 1.0],
        9.0,
        SourcePose::squeezed(Quaternion::from_rotation_y(-0.35)),
    );
    append_rounded_box(
        mesh,
        Vector3::new(0.004, 0.012, 0.050),
        Vector3::new(-0.0212, -0.006, 0.055),
        0.0015,
        [1.0, 1.0, 1.0],
        9.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
    append_rounded_box(
        mesh,
        Vector3::new(0.004, 0.006, 0.150),
        Vector3::new(-0.0212, 0.0215, -0.012),
        0.0015,
        [1.0, 1.0, 1.0],
        9.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
    append_rounded_box(
        mesh,
        Vector3::new(0.003, 0.010, 0.030),
        Vector3::new(0.0212, 0.022, -0.075),
        0.001,
        [1.0, 1.0, 1.0],
        9.0,
        SourcePose::squeezed(Quaternion::IDENTITY),
    );
}

fn prism(mesh: &mut MeshSource, outline: &[Vector2], zmin: f32, zmax: f32) {
    assert!(outline.len() >= 3);
    let center = outline.iter().copied().sum::<Vector2>() / outline.len() as f32;
    for edge in 0..outline.len() {
        let next = (edge + 1) % outline.len();
        let a = outline[edge];
        let b = outline[next];
        let tangent = b - a;
        let outward = Vector3::new(tangent.y, -tangent.x, 0.0).normalize_or_zero();
        let p = |v: Vector2, z: f32| Vector3::new(v.x, v.y, z);
        quad(
            mesh,
            p(a, zmin),
            p(a, zmax),
            p(b, zmax),
            p(b, zmin),
            outward,
        );
        tri(
            mesh,
            p(center, zmin),
            p(b, zmin),
            p(a, zmin),
            Vector3::NEG_Z,
        );
        tri(mesh, p(center, zmax), p(a, zmax), p(b, zmax), Vector3::Z);
    }
}

fn cross2(a: Vector2, b: Vector2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// Offset a convex source polygon inward by the bevel width, matching the
/// browser ExtrudeGeometry bevelOffset=-bevelSize behavior.
fn inset_convex_polygon(outline: &[Vector2], bevel: f32) -> Vec<Vector2> {
    let area = outline
        .iter()
        .enumerate()
        .map(|(index, point)| cross2(*point, outline[(index + 1) % outline.len()]))
        .sum::<f32>();
    let orientation = area.signum();
    (0..outline.len())
        .map(|index| {
            let previous = outline[(index + outline.len() - 1) % outline.len()];
            let current = outline[index];
            let next = outline[(index + 1) % outline.len()];
            let incoming = (current - previous).normalize();
            let outgoing = (next - current).normalize();
            let inward_a = Vector2::new(-incoming.y, incoming.x) * orientation;
            let inward_b = Vector2::new(-outgoing.y, outgoing.x) * orientation;
            let a = current + inward_a * bevel;
            let b = current + inward_b * bevel;
            let denominator = cross2(incoming, outgoing);
            if denominator.abs() < 1e-6 {
                current + (inward_a + inward_b).normalize_or_zero() * bevel
            } else {
                a + incoming * (cross2(b - a, outgoing) / denominator)
            }
        })
        .collect()
}

/// Browser qo()/xr() beveled extrusion for convex profiles. It retains the
/// original outer dimensions while creating the source 0.5--1.2mm chamfers
/// around both end faces instead of the former hard square rail edges.
fn beveled_prism(mesh: &mut MeshSource, outline: &[Vector2], z_min: f32, z_max: f32, bevel: f32) {
    assert!(outline.len() >= 3);
    let bevel = bevel.max(0.0).min((z_max - z_min).max(0.0) * 0.45);
    if bevel <= 1e-7 {
        prism(mesh, outline, z_min, z_max);
        return;
    }
    let inset = inset_convex_polygon(outline, bevel);
    assert_eq!(inset.len(), outline.len());
    let bottom_shoulder = z_min + bevel;
    let top_shoulder = z_max - bevel;
    let center = inset.iter().copied().sum::<Vector2>() / inset.len() as f32;
    let point = |p: Vector2, z: f32| Vector3::new(p.x, p.y, z);

    for edge in 0..outline.len() {
        let next = (edge + 1) % outline.len();
        let tangent = outline[next] - outline[edge];
        let outward = Vector3::new(tangent.y, -tangent.x, 0.0).normalize_or_zero();
        quad(
            mesh,
            point(inset[edge], z_min),
            point(inset[next], z_min),
            point(outline[next], bottom_shoulder),
            point(outline[edge], bottom_shoulder),
            outward + Vector3::NEG_Z,
        );
        quad(
            mesh,
            point(outline[edge], top_shoulder),
            point(outline[next], top_shoulder),
            point(inset[next], z_max),
            point(inset[edge], z_max),
            outward + Vector3::Z,
        );
        quad(
            mesh,
            point(outline[edge], bottom_shoulder),
            point(outline[next], bottom_shoulder),
            point(outline[next], top_shoulder),
            point(outline[edge], top_shoulder),
            outward,
        );
        tri(
            mesh,
            point(center, z_min),
            point(inset[next], z_min),
            point(inset[edge], z_min),
            Vector3::NEG_Z,
        );
        tri(
            mesh,
            point(center, z_max),
            point(inset[edge], z_max),
            point(inset[next], z_max),
            Vector3::Z,
        );
    }
}

/// Machined continuous rail spine, not 49 independently floating cuboids.
/// Source 49 actual .010m-pitch dovetail teeth follow the exact 6-point
/// rail shoulder profile measured in w_().
pub(crate) fn rail() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let spine = [
        Vector2::new(-0.0078, 0.0335),
        Vector2::new(0.0078, 0.0335),
        Vector2::new(0.0106, 0.0402),
        Vector2::new(-0.0106, 0.0402),
    ];
    beveled_prism(&mut mesh, &spine, -0.397, 0.096, 0.0005);
    let tooth = [
        Vector2::new(-0.0102, 0.0398),
        Vector2::new(0.0102, 0.0398),
        Vector2::new(0.0106, 0.0408),
        Vector2::new(0.0084, 0.0435),
        Vector2::new(-0.0084, 0.0435),
        Vector2::new(-0.0106, 0.0408),
    ];
    debug_assert!((tooth[3].y - super::pac9_geometry::RAIL_Y).abs() < 0.000001);
    for index in 0..49 {
        let z = 0.094 - index as f32 * 0.010;
        beveled_prism(&mut mesh, &tooth, z - 0.0048, z, 0.0008);
    }
    // The same source CustomI draw contains the eight perforated guard
    // panels and their rods; merge them into one indexed mesh instead of
    // emitting 77 independent boxes and eight cylinders at runtime.
    let handguard = super::pac9_mesh::handguard();
    let vertex_offset = mesh.vertices.len() as u16;
    mesh.vertices.extend(handguard.vertices);
    mesh.indices.extend(
        handguard
            .indices
            .into_iter()
            .map(|index| index + vertex_offset),
    );
    apply_source_vertex_colors(&mut mesh, 9.0);
    apply_source_squeeze(&mut mesh);
    mesh
}

/// The source w_() does not end at the long 49-tooth top rail: it adds
/// a forward 45° accessory rail, a short downward-facing rail, and the
/// small rear index block behind the holographic sight. These pieces were
/// missing from the native model even though their source dimensions
/// and transforms are explicit in the browser implementation.
#[allow(clippy::approx_constant)] // Source w_() rail starts at 318.0_f32 / 1000.0m, not 1/PI.
pub(crate) fn accessory_rails() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let base = [
        Vector2::new(-0.0078, 0.0206),
        Vector2::new(0.0078, 0.0206),
        Vector2::new(0.0106, 0.0242),
        Vector2::new(-0.0106, 0.0242),
    ];
    let tooth = [
        Vector2::new(-0.0102, 0.0238),
        Vector2::new(0.0102, 0.0238),
        Vector2::new(0.0106, 0.0248),
        Vector2::new(0.0084, 0.0275),
        Vector2::new(-0.0084, 0.0275),
        Vector2::new(-0.0106, 0.0248),
    ];
    let rail_at = |mesh: &mut MeshSource, profile: &[Vector2], z0: f32, z1: f32, angle: f32| {
        let ca = angle.cos();
        let sa = angle.sin();
        let rotated = profile
            .iter()
            .map(|p| Vector2::new(p.x * ca - p.y * sa, p.x * sa + p.y * ca))
            .collect::<Vec<_>>();
        beveled_prism(mesh, &rotated, -z1, -z0, 0.0005);
    };
    rail_at(
        &mut mesh,
        &base,
        318.0_f32 / 1000.0,
        0.396,
        std::f32::consts::FRAC_PI_4,
    );
    for i in 0..8 {
        let z = 0.319 + i as f32 * 0.010;
        rail_at(
            &mut mesh,
            &tooth,
            z,
            z + 0.0048,
            std::f32::consts::FRAC_PI_4,
        );
    }
    // Opposite short underside / side accessory row (source rotates π).
    rail_at(&mut mesh, &base, 0.35, 0.392, std::f32::consts::PI);
    for i in 0..4 {
        let z = 0.352 + i as f32 * 0.010;
        rail_at(&mut mesh, &tooth, z, z + 0.0048, std::f32::consts::PI);
    }
    // Browser w_() side/top rail that bridges the handguard panels to the
    // receiver rail. This long qo() was absent from the Rust mesh and left a
    // visible gap between the front barrel assembly and the upper rail.
    let handguard_bridge = [
        Vector2::new(-0.0088, 0.0200),
        Vector2::new(0.0088, 0.0200),
        Vector2::new(0.0106, 0.0290),
        Vector2::new(0.0082, 0.0338),
        Vector2::new(-0.0082, 0.0338),
        Vector2::new(-0.0106, 0.0290),
    ];
    beveled_prism(&mut mesh, &handguard_bridge, -0.3978, -0.1012, 0.0012);

    // Browser r[] Cn() collars at the handguard/receiver seam and the
    // forward handguard lip. These close the two axial mesh junctions.
    const RECEIVER_COLLAR: [(f32, f32); 6] = [
        (0.0960, 0.0160),
        (0.0960, 0.0238),
        (0.0966, 0.0243),
        (0.1060, 0.0243),
        (0.1075, 0.0232),
        (0.1075, 0.0160),
    ];
    append_lathe_profile(
        &mut mesh,
        &RECEIVER_COLLAR,
        24,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        9.0,
        None,
    );
    const HANDGUARD_FRONT_LIP: [(f32, f32); 6] = [
        (0.3985, 0.0180),
        (0.3985, 0.0224),
        (0.4003, 0.0224),
        (0.4010, 0.0218),
        (0.4010, 0.0180),
        (0.3985, 0.0180),
    ];
    append_lathe_profile(
        &mut mesh,
        &HANDGUARD_FRONT_LIP,
        8,
        Vector2::ZERO,
        [1.0, 1.0, 1.0],
        9.0,
        None,
    );

    // Explicit source Rt(.016,.005,.02,.0012,0,.0355,-.098),
    // a sight-rear locking block missing from the first implementation.
    let chamfer = 0.0012_f32;
    let half = Vector2::new(0.008, 0.0025);
    let pos = Vector2::new(0.0, 0.0355);
    let outline = [
        Vector2::new(-half.x + chamfer, -half.y),
        Vector2::new(half.x - chamfer, -half.y),
        Vector2::new(half.x, -half.y + chamfer),
        Vector2::new(half.x, half.y - chamfer),
        Vector2::new(half.x - chamfer, half.y),
        Vector2::new(-half.x + chamfer, half.y),
        Vector2::new(-half.x, half.y - chamfer),
        Vector2::new(-half.x, -half.y + chamfer),
    ]
    .map(|p| p + pos);
    beveled_prism(&mut mesh, &outline, 0.088, 0.108, chamfer);

    apply_source_vertex_colors(&mut mesh, 9.0);
    apply_source_squeeze(&mut mesh);
    mesh
}

fn trigger_guard_vertex(position: Vector3, normal: Vector3) -> MeshVertex {
    // xr() calls sm() before translating the extruded Z axis and rotating it
    // onto world X. Recover those original object coordinates for its exact
    // 5.5/5.5/5.7 vertex-color palette and deterministic 70x noise.
    let source_x = -position.z;
    let source_y = position.y;
    let source_z = position.x + 0.0024;
    let variation = 0.9
        + 0.2
            * source_im(
                (source_x * 70.0).round(),
                (source_y * 70.0).round(),
                (source_z * 70.0).round(),
            );
    MeshVertex::with_color(
        position.to_array(),
        normal.to_array(),
        [5.5 * variation, 5.5 * variation, 5.7 * variation],
    )
}

fn trigger_guard_tri(mesh: &mut MeshSource, a: Vector3, b: Vector3, c: Vector3, outward: Vector3) {
    let cross = (b - a).cross(c - a);
    if cross.length_squared() < 1.0e-17 {
        return;
    }
    let flip = cross.dot(outward) < 0.0;
    let normal = if flip { -cross } else { cross }.normalize();
    let base = mesh.vertices.len() as u16;
    mesh.vertices.push(trigger_guard_vertex(a, normal));
    mesh.vertices.push(trigger_guard_vertex(b, normal));
    mesh.vertices.push(trigger_guard_vertex(c, normal));
    if flip {
        mesh.indices.extend_from_slice(&[base, base + 2, base + 1]);
    } else {
        mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

fn trigger_guard_quad(
    mesh: &mut MeshSource,
    a: Vector3,
    b: Vector3,
    c: Vector3,
    d: Vector3,
    outward: Vector3,
) {
    trigger_guard_tri(mesh, a, b, c, outward);
    trigger_guard_tri(mesh, a, c, d, outward);
}

/// Browser w_() trigger guard from the phosphate `gun` group, kept separate
/// from the anodized accessory rails so each source material remains intact.
pub(crate) fn trigger_guard() -> MeshSource {
    let outline = [
        (-0.006, -0.057),
        (0.004, -0.057),
        (0.003, -0.069),
        (0.0065, -0.079),
        (0.010, -0.086),
        (0.0065, -0.088),
        (0.001, -0.081),
        (-0.004, -0.070),
    ];
    let points = outline
        .iter()
        .map(|&(z, y)| Vector3::new(0.0, y, -z))
        .collect::<Vec<_>>();
    let half_width = 0.0032_f32;
    let side = |point: Vector3, sign: f32| Vector3::new(sign * half_width, point.y, point.z);
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for edge in 0..points.len() {
        let next = (edge + 1) % points.len();
        let a = points[edge];
        let b = points[next];
        let normal = Vector3::new(0.0, b.z - a.z, -(b.y - a.y)).normalize_or_zero();
        trigger_guard_quad(
            &mut mesh,
            side(a, -1.0),
            side(a, 1.0),
            side(b, 1.0),
            side(b, -1.0),
            normal,
        );
    }
    for [a, b, c] in triangulate_yz(&points) {
        trigger_guard_tri(
            &mut mesh,
            side(points[a], -1.0),
            side(points[b], -1.0),
            side(points[c], -1.0),
            Vector3::NEG_X,
        );
        trigger_guard_tri(
            &mut mesh,
            side(points[a], 1.0),
            side(points[c], 1.0),
            side(points[b], 1.0),
            Vector3::X,
        );
    }
    apply_source_squeeze(&mut mesh);
    mesh
}

/// The source browser's two extruded polymer Y/Z profiles just behind
/// the muzzle attachment and beneath the barrel. They are not a cubic
/// receiver and must not be replaced by a broad box occluding the barrel.
/// Polygon triangulation for source xr() contours, including the concave
/// lower polymer receiver. A center-fan cap incorrectly filled its recessed
/// corners and made hidden overlaps with neighboring geometry.
pub(crate) fn triangulate_yz(points: &[Vector3]) -> Vec<[usize; 3]> {
    assert!(points.len() >= 3);
    let cross =
        |a: Vector3, b: Vector3, c: Vector3| (b.z - a.z) * (c.y - a.y) - (b.y - a.y) * (c.z - a.z);
    let area = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let q = points[(i + 1) % points.len()];
            p.z * q.y - q.z * p.y
        })
        .sum::<f32>();
    assert!(area.abs() > 1e-7, "degenerate source polygon");
    let direction = area.signum();
    let mut remaining = (0..points.len()).collect::<Vec<_>>();
    let mut triangles = Vec::with_capacity(points.len() - 2);
    while remaining.len() > 3 {
        let mut clipped = false;
        for i in 0..remaining.len() {
            let a = remaining[(i + remaining.len() - 1) % remaining.len()];
            let b = remaining[i];
            let c = remaining[(i + 1) % remaining.len()];
            if cross(points[a], points[b], points[c]) * direction < 1e-8 {
                continue;
            }
            let contains = remaining.iter().copied().any(|p| {
                if p == a || p == b || p == c {
                    return false;
                }
                let w0 = cross(points[a], points[b], points[p]) * direction;
                let w1 = cross(points[b], points[c], points[p]) * direction;
                let w2 = cross(points[c], points[a], points[p]) * direction;
                w0 > 1e-8 && w1 > 1e-8 && w2 > 1e-8
            });
            if contains {
                continue;
            }
            triangles.push([a, b, c]);
            remaining.remove(i);
            clipped = true;
            break;
        }
        assert!(clipped, "source xr() polygon not triangulatable");
    }
    triangles.push([remaining[0], remaining[1], remaining[2]]);
    triangles
}

/// Extrude the browser stock contour while preserving its true through-cut
/// sling/shoulder relief. A dark decal on the outside is not an equivalent
/// silhouette or a physical opening.
fn extruded_profile_with_hole(
    mesh: &mut MeshSource,
    outer: &[Vector3],
    hole: &[Vector3],
    half_width: f32,
) {
    assert_eq!(outer.len(), 8, "source stock contour must stay eight-point");
    assert_eq!(hole.len(), 4, "source stock relief must stay four-point");
    let side = |point: Vector3, sign: f32| Vector3::new(sign * half_width, point.y, point.z);

    // Join the relief's forward-upper corner to its adjacent outside corner.
    // The doubled bridge forms a weakly-simple polygon for the existing ear
    // clipper while preserving the exact outer-minus-hole cap area.
    let mut cap = outer[..=6].to_vec();
    cap.extend([hole[0], hole[3], hole[2], hole[1], hole[0], outer[6]]);
    cap.extend_from_slice(&outer[7..]);

    for edge in 0..outer.len() {
        let a = outer[edge];
        let b = outer[(edge + 1) % outer.len()];
        let normal = Vector3::new(0.0, b.z - a.z, -(b.y - a.y)).normalize_or_zero();
        quad(
            mesh,
            side(a, -1.0),
            side(a, 1.0),
            side(b, 1.0),
            side(b, -1.0),
            normal,
        );
    }

    // Reverse the hole winding relative to the outside contour. These wall
    // faces point into the opening and connect both side faces through X.
    let hole_boundary = [hole[0], hole[3], hole[2], hole[1]];
    for edge in 0..hole_boundary.len() {
        let a = hole_boundary[edge];
        let b = hole_boundary[(edge + 1) % hole_boundary.len()];
        let normal = Vector3::new(0.0, b.z - a.z, -(b.y - a.y)).normalize_or_zero();
        quad(
            mesh,
            side(a, -1.0),
            side(a, 1.0),
            side(b, 1.0),
            side(b, -1.0),
            normal,
        );
    }

    for [a, b, c] in triangulate_yz(&cap) {
        tri(
            mesh,
            side(cap[a], -1.0),
            side(cap[b], -1.0),
            side(cap[c], -1.0),
            Vector3::NEG_X,
        );
        tri(
            mesh,
            side(cap[a], 1.0),
            side(cap[c], 1.0),
            side(cap[b], 1.0),
            Vector3::X,
        );
    }
}

pub(crate) fn underbarrel_profiles() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let source_bracket = [
        (0.350, -0.026),
        (0.392, -0.026),
        (0.388, -0.036),
        (0.372, -0.050),
        (0.362, -0.050),
        (0.354, -0.036),
    ];
    let source_grip = [
        (0.2395, -0.0215),
        (0.2725, -0.0215),
        (0.2725, -0.030),
        (0.270, -0.092),
        (0.2665, -0.0965),
        (0.2455, -0.0975),
        (0.242, -0.093),
        (0.2395, -0.030),
    ];
    // w_() polymer group: source l.push(xr(y,-.019,.019,.0014,..)).
    // xr() rotates the original 2D X coordinate into NEGATIVE gun Z.
    // The former Rust code reversed this and approximated it with 21 boxes.
    let source_receiver = [
        (-0.100, -0.021),
        (0.099, -0.021),
        (0.101, -0.030),
        (0.098, -0.088),
        (0.036, -0.082),
        (0.031, -0.058),
        (-0.030, -0.058),
        (-0.040, -0.066),
        (-0.078, -0.055),
        (-0.100, -0.044),
    ];
    // Browser w_() polymer stock shell. The source contour is 188mm long
    // and 125mm tall. Its relief is a Shape hole, not a dark surface patch.
    let source_stock = [
        (-0.146, 0.024),
        (-0.300, 0.024),
        (-0.331, 0.014),
        (-0.334, -0.086),
        (-318.0_f32 / 1000.0, -0.101),
        (-0.290, -0.096),
        (-0.232, -0.040),
        (-0.146, -0.024),
    ];
    let source_stock_relief = [
        (-0.262, -0.036),
        (-0.306, -0.036),
        (-0.306, -0.074),
        (-0.292, -0.074),
    ];
    for (shape, half_width, receiver) in [
        (&source_receiver[..], 0.019, true),
        (&source_bracket[..], 0.011, false),
        (&source_grip[..], 0.014, false),
    ] {
        let points = shape
            .iter()
            .map(|&(z, y)| Vector3::new(0.0, y, -z))
            .collect::<Vec<_>>();
        let side = |p: Vector3, sign: f32| {
            Vector3::new(
                sign * half_width
                    * if receiver && p.z > -0.1002 && p.y < 0.0341 {
                        0.86
                    } else {
                        1.0
                    },
                p.y,
                p.z,
            )
        };
        for edge in 0..points.len() {
            let following = (edge + 1) % points.len();
            let a = points[edge];
            let b = points[following];
            let normal = Vector3::new(0.0, b.z - a.z, -(b.y - a.y)).normalize_or_zero();
            quad(
                &mut mesh,
                side(a, -1.0),
                side(a, 1.0),
                side(b, 1.0),
                side(b, -1.0),
                normal,
            );
        }
        for [a, b, c] in triangulate_yz(&points) {
            tri(
                &mut mesh,
                side(points[a], -1.0),
                side(points[b], -1.0),
                side(points[c], -1.0),
                Vector3::NEG_X,
            );
            tri(
                &mut mesh,
                side(points[a], 1.0),
                side(points[c], 1.0),
                side(points[b], 1.0),
                Vector3::X,
            );
        }
    }
    let stock_outer = source_stock
        .iter()
        .map(|&(z, y)| Vector3::new(0.0, y, -z))
        .collect::<Vec<_>>();
    let stock_relief = source_stock_relief
        .iter()
        .map(|&(z, y)| Vector3::new(0.0, y, -z))
        .collect::<Vec<_>>();
    extruded_profile_with_hole(&mut mesh, &stock_outer, &stock_relief, 0.0165);

    // Browser l[] Rt(.033,.016,.118,.006,0,.031,-.232,s,v):
    // 6mm-rounded polymer cheek pad with partial dm() squeeze below y=.0341.
    // Its top corners stay full width, unlike an approximated uniformly
    // squeezed cuboid.
    append_rounded_box(
        &mut mesh,
        Vector3::new(0.033, 0.016, 0.118),
        Vector3::new(0.0, 0.031, 0.232),
        0.006,
        [1.0, 1.0, 1.0],
        0.0,
        SourcePose::squeezed(Quaternion::from_rotation_x(-0.095)),
    );
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_stock_shell_keeps_the_188mm_profile_and_real_through_relief() {
        let mesh = underbarrel_profiles();
        for (z, y) in [
            (0.146, 0.024),
            (0.300, 0.024),
            (0.331, 0.014),
            (0.334, -0.086),
            (318.0_f32 / 1000.0, -0.101),
            (0.290, -0.096),
            (0.232, -0.040),
            (0.146, -0.024),
        ] {
            assert!(
                mesh.vertices.iter().any(|vertex| {
                    (vertex.position[2] - z).abs() < 1e-6
                        && (vertex.position[1] - y).abs() < 1e-6
                        && (vertex.position[0].abs() - 0.0165).abs() < 1e-6
                }),
                "missing source stock contour point z={z} y={y}"
            );
        }
        assert!(mesh.vertices.iter().all(|vertex| {
            Vector3::from_array(vertex.position).is_finite()
                && Vector3::from_array(vertex.normal).is_finite()
        }));

        let relief = [
            Vector3::new(0.0, -0.036, 0.262),
            Vector3::new(0.0, -0.036, 0.306),
            Vector3::new(0.0, -0.074, 0.306),
            Vector3::new(0.0, -0.074, 0.292),
        ];
        let in_relief = |z: f32, y: f32| {
            let mut inside = false;
            for edge in 0..relief.len() {
                let a = relief[edge];
                let b = relief[(edge + 1) % relief.len()];
                if (a.y > y) != (b.y > y) && z < (b.z - a.z) * (y - a.y) / (b.y - a.y) + a.z {
                    inside = !inside;
                }
            }
            inside
        };
        let cap_area = |side: f32| {
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|triangle| {
                    let p = [triangle[0], triangle[1], triangle[2]].map(|index| {
                        Vector3::from_array(mesh.vertices[usize::from(index)].position)
                    });
                    if p.iter().all(|point| (point.x - side * 0.0165).abs() < 1e-6) {
                        let twice = (p[1].z - p[0].z) * (p[2].y - p[0].y)
                            - (p[1].y - p[0].y) * (p[2].z - p[0].z);
                        let center = (p[0] + p[1] + p[2]) / 3.0;
                        assert!(
                            !in_relief(center.z, center.y),
                            "stock cap triangle must not fill the source relief"
                        );
                        Some(twice.abs() * 0.5)
                    } else {
                        None
                    }
                })
                .sum::<f32>()
        };
        let polygon_area = |points: &[Vector3]| {
            points
                .iter()
                .enumerate()
                .map(|(index, point)| {
                    let next = points[(index + 1) % points.len()];
                    point.z * next.y - next.z * point.y
                })
                .sum::<f32>()
                .abs()
                * 0.5
        };
        let outer = [
            Vector3::new(0.0, 0.024, 0.146),
            Vector3::new(0.0, 0.024, 0.300),
            Vector3::new(0.0, 0.014, 0.331),
            Vector3::new(0.0, -0.086, 0.334),
            Vector3::new(0.0, -0.101, 318.0_f32 / 1000.0),
            Vector3::new(0.0, -0.096, 0.290),
            Vector3::new(0.0, -0.040, 0.232),
            Vector3::new(0.0, -0.024, 0.146),
        ];
        let expected = polygon_area(&outer) - polygon_area(&relief);
        for side in [-1.0, 1.0] {
            assert!(
                (cap_area(side) - expected).abs() < 1e-6,
                "each stock side must expose the same exact through-cut area"
            );
        }
        let wall_boundary = [relief[0], relief[3], relief[2], relief[1]];
        for edge in 0..wall_boundary.len() {
            let a = wall_boundary[edge];
            let b = wall_boundary[(edge + 1) % wall_boundary.len()];
            assert!(
                mesh.indices.as_chunks::<3>().0.iter().any(|triangle| {
                    let points = [triangle[0], triangle[1], triangle[2]].map(|index| {
                        Vector3::from_array(mesh.vertices[usize::from(index)].position)
                    });
                    points.iter().any(|point| {
                        (point.x.abs() - 0.0165).abs() < 1e-6
                            && (point.y - a.y).abs() < 1e-6
                            && (point.z - a.z).abs() < 1e-6
                    }) && points.iter().any(|point| {
                        (point.x.abs() - 0.0165).abs() < 1e-6
                            && (point.y - b.y).abs() < 1e-6
                            && (point.z - b.z).abs() < 1e-6
                    }) && points.iter().any(|point| point.x < -0.0164)
                        && points.iter().any(|point| point.x > 0.0164)
                }),
                "missing through-wall segment for source relief edge {edge}"
            );
        }
    }

    #[test]
    fn forward_picatinny_mounts_and_rear_optic_lock_match_w_source() {
        let m = accessory_rails();
        assert!(m.vertices.len() > 600);
        for z in [-0.319, -0.352, -0.396, 0.098] {
            assert!(
                m.vertices.iter().any(|v| (v.position[2] - z).abs() < 0.010),
                "missing source 45-degree/under-muzzle rail or optic rear detent at {z}"
            );
        }
        let props = underbarrel_profiles();
        assert!(
            props
                .vertices
                .iter()
                .any(|v| (v.position[1] + 0.0975).abs() < 0.0001),
            "source barrel underside hand-stop profile must extend to -97.5mm"
        );
        assert!(
            props
                .indices
                .iter()
                .all(|&idx| (idx as usize) < props.vertices.len())
        );
    }
    #[test]
    fn concave_source_receiver_caps_use_ear_clipping_not_center_fan() {
        let source = [
            Vector3::new(0.0, -0.021, 0.100),
            Vector3::new(0.0, -0.021, -0.099),
            Vector3::new(0.0, -0.030, -0.101),
            Vector3::new(0.0, -0.088, -0.098),
            Vector3::new(0.0, -0.082, -0.036),
            Vector3::new(0.0, -0.058, -0.031),
            Vector3::new(0.0, -0.058, 0.030),
            Vector3::new(0.0, -0.066, 0.040),
            Vector3::new(0.0, -0.055, 0.078),
            Vector3::new(0.0, -0.044, 0.100),
        ];
        let cap = triangulate_yz(&source);
        assert_eq!(cap.len(), 8);
        let signed_area = |p: Vector3, q: Vector3, r: Vector3| {
            ((q.z - p.z) * (r.y - p.y) - (q.y - p.y) * (r.z - p.z)).abs() * 0.5
        };
        let triangles = cap
            .iter()
            .map(|&[a, b, c]| signed_area(source[a], source[b], source[c]))
            .sum::<f32>();
        let polygon = source
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let q = source[(i + 1) % source.len()];
                p.z * q.y - q.z * p.y
            })
            .sum::<f32>()
            .abs()
            * 0.5;
        assert!(
            (triangles - polygon).abs() < 1e-6,
            "Source concave receiver recess must not be overfilled by cap fans"
        );
    }

    #[test]
    fn source_trigger_guard_is_a_closed_eight_point_extruded_mesh() {
        let mesh = trigger_guard();
        let outline = [
            (-0.006, -0.057),
            (0.004, -0.057),
            (0.003, -0.069),
            (0.0065, -0.079),
            (0.010, -0.086),
            (0.0065, -0.088),
            (0.001, -0.081),
            (-0.004, -0.070),
        ];
        for (z, y) in outline {
            assert!(
                mesh.vertices.iter().any(|vertex| {
                    (vertex.position[1] - y).abs() < 1e-6 && (vertex.position[2] + z).abs() < 1e-6
                }),
                "source trigger guard profile point is missing: {z}, {y}"
            );
        }
        assert!(
            mesh.vertices
                .iter()
                .any(|vertex| vertex.position[0] < -0.0032 * 0.86 + 1e-6)
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|vertex| vertex.position[0] > 0.0032 * 0.86 - 1e-6)
        );
        assert!(mesh.indices.len() > 80);
        assert!(mesh.vertices.iter().all(|vertex| {
            vertex.color[0] >= 4.95
                && vertex.color[0] <= 6.05
                && (vertex.color[2] / vertex.color[0] - 5.7 / 5.5).abs() < 1e-5
        }));
        assert!(
            mesh.indices
                .iter()
                .all(|&index| usize::from(index) < mesh.vertices.len())
        );
    }

    #[test]
    fn source_lower_receiver_is_extruded_profile_not_reversed_box_stairs() {
        let mesh = underbarrel_profiles();
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("reference file required");
        assert!(source.contains("l.push(xr(y,-.019,.019,.0014,s,v))"));
        for &(x, y) in &[
            (-0.100_f32, -0.021),
            (0.099, -0.021),
            (0.101, -0.030),
            (0.098, -0.088),
            (0.036, -0.082),
            (0.031, -0.058),
            (-0.030, -0.058),
            (-0.040, -0.066),
            (-0.078, -0.055),
            (-0.100, -0.044),
        ] {
            assert!(
                mesh.vertices
                    .iter()
                    .any(|vertex| (vertex.position[2] + x).abs() < 1e-6
                        && (vertex.position[1] - y).abs() < 1e-6),
                "missing exact browser xr() lower receiver vertex ({x},{y})"
            );
        }
        assert!(
            mesh.vertices
                .iter()
                .any(|v| (v.position[2] - 0.100).abs() < 1e-7),
            "browser xr() rotation must place negative polygon X at positive Z"
        );
    }

    #[test]
    fn barrel_matches_the_source_twenty_sector_open_lathe() {
        let m = barrel();
        let segments = BARREL_STATIONS.len() - 1;
        let main_vertices = segments * (BARREL_SECTORS + 1) * 2;
        assert!(
            m.vertices.len() > main_vertices,
            "source barrel attachments must remain separate lathe draws"
        );
        assert!(m.indices.len() > segments * BARREL_SECTORS * 6);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        assert!(m.vertices.iter().all(|v| {
            v.position
                .iter()
                .chain(v.normal.iter())
                .chain(v.color.iter())
                .all(|value| value.is_finite())
        }));
        assert_eq!(BARREL_SECTORS, 20);
        assert_eq!(BARREL_STATIONS[0], (0.0950, 0.0115));
        assert_eq!(*BARREL_STATIONS.last().unwrap(), (0.4590, 0.0075));

        let first = m.vertices[0];
        assert!((first.normal[0] - 1.0).abs() < 1e-6);
        assert!(first.normal[1].abs() < 1e-6);
        assert!(first.normal[2].abs() < 1e-6);
        assert_eq!(m.vertices[1].normal, first.normal);
        assert!((first.color[0] - 1.063_205).abs() < 1e-6);
        assert_eq!(first.color[0], first.color[1]);
        assert_eq!(first.color[1], first.color[2]);
        assert!(m.vertices.iter().any(|vertex| vertex.color[0] > 1.1));

        let muzzle = m
            .vertices
            .iter()
            .filter(|v| (v.position[2] + 0.5305).abs() < 1.0e-6)
            .collect::<Vec<_>>();
        assert!(muzzle.len() >= 2 * (BARREL_SECTORS + 1));
        assert!(muzzle.iter().any(|v| {
            (Vector2::new(v.position[0], v.position[1]).length() - 0.0102).abs() < 1e-5
        }));
        assert!(muzzle.iter().any(|v| {
            (Vector2::new(v.position[0], v.position[1]).length() - 0.0048).abs() < 1e-5
        }));
        let dark_bore = m
            .vertices
            .iter()
            .filter(|v| (Vector2::new(v.position[0], v.position[1]).length() - 0.0036).abs() < 1e-5)
            .all(|v| v.color[0] < 2.6);
        assert!(
            dark_bore,
            "source muzzle crown must retain its dark open bore"
        );

        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains("a.push(Cn([[.0115,.095],[.0115,.15],[.0095,.153]"));
        assert!(source.contains("function Cn(i,e,t,n=0,s=0,o=0,r=null)"));
        assert!(source.contains("for(let E=0;E<=e;E++)"));
        assert!(source.contains("for(let E=0;E<e;E++)"));
        assert!(source.contains("let C=.9+.2*im(Math.round(q*150),Math.round(w*3),p)"));
        assert!(source.contains("if(M&&n>0)"));
    }
    #[test]
    fn source_handguard_bridge_and_both_axial_collars_close_the_rail_connections() {
        let mesh = accessory_rails();
        assert!(
            mesh.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.1024).abs() < 1e-5
                    && (vertex.position[1] - 0.0338).abs() < 1e-5
            }),
            "missing the long upper handguard bridge rail"
        );
        assert!(
            mesh.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.0966).abs() < 1e-5
                    && (Vector2::new(vertex.position[0], vertex.position[1]).length() - 0.0243)
                        .abs()
                        < 1e-5
            }),
            "missing the receiver/handguard seam collar"
        );
        assert!(
            mesh.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.401).abs() < 1e-5
                    && (Vector2::new(vertex.position[0], vertex.position[1]).length() - 0.0218)
                        .abs()
                        < 1e-5
            }),
            "missing the forward handguard lip"
        );
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        for marker in [
            "r.push(qo([[-.0088,.02],[.0088,.02],[.0106,.029],[.0082,.0338],[-.0082,.0338],[-.0106,.029]],.1012,.3978,.0012,i,p))",
            "r.push(Cn([[.016,.096],[.0238,.096],[.0243,.0966],[.0243,.106],[.0232,.1075],[.016,.1075]],24,i,p))",
            "r.push(Cn([[.018,.3985],[.0224,.3985],[.0224,.4003],[.0218,.401],[.018,.401],[.018,.3985]],8,i,p))",
        ] {
            assert!(
                source.contains(marker),
                "missing browser rail-connection marker: {marker}"
            );
        }
    }

    #[test]
    fn source_muzzle_keeps_separate_support_rings_and_stock_tube_shoulder() {
        let barrel = barrel();
        for (z, radius) in [
            (-0.2875, 0.0142),
            (-318.0_f32 / 1000.0, 0.0135),
            (-0.459, 0.0108),
            (-0.478, 0.0110),
            (-0.4853, 0.0116),
            (-0.4953, 0.0116),
            (-0.5053, 0.0116),
        ] {
            assert!(
                barrel.vertices.iter().any(|vertex| {
                    (vertex.position[2] - z).abs() < 1e-5
                        && (Vector2::new(vertex.position[0], vertex.position[1]).length() - radius)
                            .abs()
                            < 1e-5
                }),
                "missing source Cn() barrel ring at z={z}, radius={radius}"
            );
        }

        let stock = stock_tube();
        assert!(stock.vertices.iter().any(|vertex| {
            (vertex.position[2] - 0.1205).abs() < 1e-6
                && (vertex.position[1].abs() - 0.0195).abs() < 1e-5
        }));
        assert!(stock.vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .chain(vertex.normal.iter())
                .all(|value| value.is_finite())
        }));
    }

    #[test]
    fn browser_wifi_rounded_boxes_keep_three_segment_bevels_and_source_squeeze() {
        let mut mesh = MeshSource {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        append_rounded_box(
            &mut mesh,
            Vector3::new(0.004, 0.036, 0.190),
            Vector3::new(-0.0135, 0.006, 0.0),
            0.0005,
            [0.4, 0.4, 0.42],
            0.0,
            SourcePose::squeezed(Quaternion::IDENTITY),
        );
        assert_eq!(mesh.vertices.len(), 96);
        assert_eq!(mesh.indices.len(), 324);
        assert!(
            mesh.indices
                .iter()
                .all(|&index| usize::from(index) < mesh.vertices.len())
        );
        let min_x = mesh
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = mesh
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((min_x - (-0.0155 * 0.86)).abs() < 1e-6);
        assert!((max_x - (-0.0115 * 0.86)).abs() < 1e-6);
        assert!(mesh.vertices.iter().all(|v| {
            v.color[0] >= 0.36 && v.color[0] <= 0.44 && v.normal.iter().all(|n| n.is_finite())
        }));
    }

    #[test]
    fn phosphate_hardware_contains_source_rails_selector_pins_rear_sight_and_muzzle_clamps() {
        let mesh = phosphate_hardware();
        let guard = trigger_guard();
        assert!(mesh.vertices.len() > guard.vertices.len() + 3 * 96 + 500);
        assert!(
            mesh.indices
                .iter()
                .all(|&index| usize::from(index) < mesh.vertices.len())
        );
        assert!(
            mesh.vertices.iter().any(|v| {
                (v.position[1] - 0.0392).abs() < 0.002 && (v.position[2] - 0.0985).abs() < 0.004
            }),
            "missing the rear sight index base behind the optic"
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|v| { (v.position[2] + 0.496).abs() < 0.022 && v.position[1].abs() > 0.009 }),
            "missing the two muzzle-side rail clamps"
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|v| { (v.position[2] + 0.087).abs() < 0.001 && v.position[1] < -0.025 }),
            "missing the source receiver cross pin"
        );
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        for marker in [
            "a.push(Rt(.004,.036,.19,5e-4,-.0135,.006,0,n))",
            "a.push(Rt(.004,.012,.19,5e-4,.0145,.022,0,n))",
            "a.push(Rt(.004,.008,.19,5e-4,.0145,-.014,0,n))",
            "a.push(Fi(.0068,.004,F*.0205,-.036,-.048,e,14,d))",
            "a.push(Rt(.01,.003,.008,8e-4,0,.0392,-.0985,e,d))",
            "a.push(Rt(.0125,.0042,.042,.0012,0,F*.0096,.496,e,d))",
        ] {
            assert!(
                source.contains(marker),
                "missing source hardware marker: {marker}"
            );
        }
    }

    #[test]
    fn rail_has_49_source_pitch_dovetails_without_missing_front_back() {
        let m = rail();
        assert!(m.vertices.len() > 1500);
        let y_max = m
            .vertices
            .iter()
            .map(|v| v.position[1])
            .fold(0.0_f32, f32::max);
        assert!((y_max - 0.0435).abs() < 1e-6);
        let front = m
            .vertices
            .iter()
            .map(|v| v.position[2])
            .fold(f32::NEG_INFINITY, f32::max);
        let back = m
            .vertices
            .iter()
            .map(|v| v.position[2])
            .fold(f32::INFINITY, f32::min);
        assert!(front > 0.095 && back < -0.39);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    }
}
