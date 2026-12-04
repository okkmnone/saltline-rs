//! Browser zA()/Uc() ISO container shell profiles, with dimensions in metres.
//! The two fixed-length meshes are instanced by the game, not the renderer.
use engine::{
    math::Vector3,
    world::scene::{MeshSource, MeshVertex},
};

const WIDTH: f32 = 2.438;
const NOMINAL_HEIGHT: f32 = 2.59;

/// Closed-shell body of the 6.06 m container; source side/roof corrugations.
pub fn shell_20() -> MeshSource {
    shell(6.06, true)
}

/// Open-ended browser 20-foot container body: the doors are separate leaves.
pub fn shell_20_open() -> MeshSource {
    shell(6.06, false)
}

/// Closed-shell body of the 12.19 m container; source side/roof corrugations.
pub fn shell_40() -> MeshSource {
    shell(12.19, true)
}

const DOOR_HALF_WIDTH: f32 = 1.157 * 0.5;

/// Browser zA() door panel geometry: six horizontal trapezoid folds between
/// the 0.175 m sill and the 0.124 m head clearance.
pub fn door_leaf() -> MeshSource {
    let mut mesh = MeshBuilder {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let sill = 0.175_f32;
    let head = NOMINAL_HEIGHT - 0.124;
    let inner_start = sill + 0.085;
    let inner_end = head - 0.085;
    let count = 6;
    let pitch = (inner_end - inner_start) / count as f32;
    let mut fold = vec![(sill, 0.019), (inner_start, 0.019)];
    for row in 0..count {
        let y = inner_start + row as f32 * pitch;
        fold.extend_from_slice(&[
            (y + 0.022, 0.019),
            (y + 0.050, 0.031),
            (y + pitch - 0.050, 0.031),
            (y + pitch - 0.022, 0.019),
            (y + pitch, 0.019),
        ]);
    }
    fold.push((head, 0.019));
    mesh.swept(
        &fold,
        &[-DOOR_HALF_WIDTH, DOOR_HALF_WIDTH],
        Vector3::X,
        |(y, fold), z| Vector3::new(fold - 0.002, y - NOMINAL_HEIGHT * 0.5 - 0.0255, z),
    );
    let upper = head - NOMINAL_HEIGHT * 0.5 - 0.0255;
    let lower = sill - NOMINAL_HEIGHT * 0.5 - 0.0255;
    mesh.quad(
        [
            Vector3::new(-0.017, lower, -DOOR_HALF_WIDTH),
            Vector3::new(-0.017, upper, -DOOR_HALF_WIDTH),
            Vector3::new(-0.017, upper, DOOR_HALF_WIDTH),
            Vector3::new(-0.017, lower, DOOR_HALF_WIDTH),
        ],
        -Vector3::X,
    );
    for side in [-1.0_f32, 1.0] {
        let z = side * DOOR_HALF_WIDTH;
        mesh.quad(
            [
                Vector3::new(-0.017, lower, z),
                Vector3::new(0.017, lower, z),
                Vector3::new(0.017, upper, z),
                Vector3::new(-0.017, upper, z),
            ],
            Vector3::Z * side,
        );
    }
    mesh.finish()
}

struct MeshBuilder {
    vertices: Vec<MeshVertex>,
    indices: Vec<u16>,
}

impl MeshBuilder {
    fn quad(&mut self, corners: [Vector3; 4], expected: Vector3) {
        let coordinates = corners.map(|p| {
            if expected.x.abs() > 0.5 {
                [p.z, p.y]
            } else if expected.y.abs() > 0.5 {
                [p.x, p.z]
            } else {
                [p.x, p.y]
            }
        });
        self.face(corners, expected, coordinates);
    }

    fn face(&mut self, corners: [Vector3; 4], expected: Vector3, coordinates: [[f32; 2]; 4]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or_zero();
        if normal.length_squared() < 0.5 {
            return;
        }
        let start = u16::try_from(self.vertices.len()).expect("source ISO mesh vertex budget");
        for (corner, uv) in corners.into_iter().zip(coordinates) {
            self.vertices.push(
                MeshVertex::with_color(
                    corner.to_array(),
                    (normal * normal.dot(expected).signum()).to_array(),
                    source_paint_vertex_color(corner),
                )
                .with_uv(uv),
            );
        }
        let winding = if normal.dot(expected) > 0.0 {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        for index in winding {
            self.indices.push(start + index);
        }
    }

    /// Browser la() unwraps the sweep by physical arc length along the folds.
    fn swept(
        &mut self,
        profile: &[(f32, f32)],
        stops: &[f32],
        normal: Vector3,
        position: impl Fn((f32, f32), f32) -> Vector3,
    ) {
        let mut start = 0.0;
        for pair in profile.windows(2) {
            let end = start + (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
            for stop in stops.windows(2) {
                self.face(
                    [
                        position(pair[0], stop[0]),
                        position(pair[1], stop[0]),
                        position(pair[1], stop[1]),
                        position(pair[0], stop[1]),
                    ],
                    normal,
                    [
                        [start, stop[0]],
                        [end, stop[0]],
                        [end, stop[1]],
                        [start, stop[1]],
                    ],
                );
            }
            start = end;
        }
    }

    fn cuboid(&mut self, center: Vector3, size: Vector3) {
        let h = size * 0.5;
        for axis in 0..3 {
            for sign in [-1.0_f32, 1.0] {
                let mut face = [Vector3::ZERO; 4];
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                for (i, (su, sv)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .into_iter()
                    .enumerate()
                {
                    face[i][axis] = center[axis] + h[axis] * sign;
                    face[i][u] = center[u] + h[u] * su;
                    face[i][v] = center[v] + h[v] * sv;
                }
                let mut expected = Vector3::ZERO;
                expected[axis] = sign;
                self.quad(face, expected);
            }
        }
    }

    fn finish(self) -> MeshSource {
        MeshSource {
            vertices: self.vertices,
            indices: self.indices,
        }
    }
}

/// Direct translation of browser CA(): trapezoid with source groove depth.
fn folded_depth(distance: f32, period: f32, depth: f32, flat: f32, slope: f32) -> f32 {
    let x = distance.rem_euclid(period);
    let recessed = period - slope;
    if x <= flat {
        0.0
    } else if x < flat + slope {
        -depth * (x - flat) / slope
    } else if x <= recessed {
        -depth
    } else {
        -depth * (1.0 - (x - recessed) / slope)
    }
}

/// Direct translation of browser Uc(): insert every actual fold and flat edge.
fn folded_profile(
    begin: f32,
    end: f32,
    period: f32,
    depth: f32,
    flat: f32,
    slope: f32,
    origin: f32,
) -> Vec<(f32, f32)> {
    let stops = [0.0, flat, flat + slope, period - slope];
    let mut coordinates = vec![begin, end];
    let first = ((begin - origin) / period).floor() as i32 - 1;
    let last = ((end - origin) / period).ceil() as i32 + 1;
    for cycle in first..=last {
        for stop in stops {
            let point = origin + cycle as f32 * period + stop;
            if point > begin + 1e-4 && point < end - 1e-4 {
                coordinates.push(point);
            }
        }
    }
    coordinates.sort_by(f32::total_cmp);
    coordinates.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    coordinates
        .into_iter()
        .map(|point| {
            (
                point,
                folded_depth(point - origin, period, depth, flat, slope),
            )
        })
        .collect()
}

fn source_hash(x: f32, y: f32) -> f32 {
    let value = (x * 127.1 + y * 311.7).sin() * 43_758.547;
    value - value.floor()
}

/// Browser ri(): smooth two-dimensional seeded value field used by zA()
/// for metal colour wear rather than the invented per-frame hash streak.
pub(super) fn source_noise(x: f32, y: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let sx = (x - ix).powi(2) * (3.0 - 2.0 * (x - ix));
    let sy = (y - iy).powi(2) * (3.0 - 2.0 * (y - iy));
    let a = source_hash(ix, iy);
    let b = source_hash(ix + 1.0, iy);
    let c = source_hash(ix, iy + 1.0);
    let d = source_hash(ix + 1.0, iy + 1.0);
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

fn source_smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Browser zA().z(): source neutral vertex-color weathering with default wear
/// 0.5. The source also varies this by one of six cached seeds per container.
fn source_paint_vertex_color(point: Vector3) -> [f32; 3] {
    let x = point.x;
    let y = point.y + NOMINAL_HEIGHT * 0.5;
    let z = point.z;
    let wear = 0.5_f32;
    let mut variation =
        1.0 + (source_noise(x * 0.9, y * 1.7 + z * 0.4) - 0.5) * 0.16 * (0.5 + wear);
    variation *= 0.94 + 0.06 * source_noise(x * 6.1 + z * 3.3, y * 5.0);
    let rust = (source_smoothstep(0.62, 0.02, y)
        * (0.45 + 0.5 * wear)
        * (0.75 + 0.5 * source_noise(x * 2.3 + z, 0.0)))
    .min(1.0);
    [
        variation * (1.0 - 0.50 * rust),
        variation * (1.0 - 0.56 * rust),
        variation * (1.0 - 0.62 * rust),
    ]
}

fn shell(length: f32, closed_end: bool) -> MeshSource {
    let p = length * 0.5;
    let f = WIDTH * 0.5;
    let d = f - 0.012;
    let half_height = NOMINAL_HEIGHT * 0.5;
    let mut mesh = MeshBuilder {
        vertices: Vec::new(),
        indices: Vec::new(),
    };

    // Browser zA(): the eight castings and four upright end-posts fill the
    // real, structural gaps between roof, corrugated sides and end doors.
    // y3=0.178, bf=0.118, b3=0.162 in the original.
    for end in [-1.0_f32, 1.0] {
        for side in [-1.0_f32, 1.0] {
            for top in [false, true] {
                mesh.cuboid(
                    Vector3::new(
                        end * (p - 0.178 * 0.5),
                        if top {
                            half_height - 0.118 * 0.5
                        } else {
                            -half_height + 0.118 * 0.5
                        },
                        side * (f - 0.162 * 0.5),
                    ),
                    Vector3::new(0.178, 0.118, 0.162),
                );
            }
            let (x, width, depth) = if end < 0.0 {
                (-p + 0.0465, 0.085, 0.15)
            } else {
                (p - 0.074, 0.14, 0.056)
            };
            mesh.cuboid(
                Vector3::new(x, 0.0, side * if end < 0.0 { f - 0.079 } else { f - 0.032 }),
                Vector3::new(width, NOMINAL_HEIGHT - 2.0 * 0.118 + 0.01, depth),
            );
        }
    }
    // Browser zA() longitudinal roof/sill rails and end header/sill join the
    // castings. Without them a hole stays visible at each roof-side corner.
    for side in [-1.0_f32, 1.0] {
        mesh.cuboid(
            Vector3::new(-0.02, half_height - 0.031, side * (f - 0.035)),
            Vector3::new(length - 0.2, 0.062, 0.062),
        );
        mesh.cuboid(
            Vector3::new(-0.02, -half_height + 0.091, side * (f - 0.029)),
            Vector3::new(length - 0.2, 0.158, 0.05),
        );
    }
    mesh.cuboid(
        Vector3::new(-p + 0.035, half_height - 0.031, 0.0),
        Vector3::new(0.062, 0.062, WIDTH - 0.2),
    );
    mesh.cuboid(
        Vector3::new(p - 0.072, half_height - 0.06, 0.0),
        Vector3::new(0.13, 0.12, WIDTH - 0.12),
    );
    mesh.cuboid(
        Vector3::new(-p + 0.029, -half_height + 0.091, 0.0),
        Vector3::new(0.05, 0.158, WIDTH - 0.2),
    );
    mesh.cuboid(
        Vector3::new(p - 0.072, -half_height + 0.091, 0.0),
        Vector3::new(0.13, 0.158, WIDTH - 0.12),
    );

    // Browser zA(): 0.278 m side-wall repeat, 0.036 m fold depth,
    // 0.072 m flats and 0.068 m folded shoulders.
    let x0 = -p + 0.085;
    let x1 = p - 0.135;
    let side = folded_profile(x0, x1, 0.278, 0.036, 0.072, 0.068, x0 + 0.02);
    let height_stops = [
        0.167,
        0.44,
        1.25,
        NOMINAL_HEIGHT - 0.5,
        NOMINAL_HEIGHT - 0.06,
    ];
    for sign in [-1.0_f32, 1.0] {
        let first = mesh.vertices.len();
        mesh.swept(&side, &height_stops, Vector3::Z * sign, |(x, fold), y| {
            Vector3::new(x, y - half_height, sign * (d + fold))
        });
        for vertex in &mut mesh.vertices[first..] {
            let recess = source_smoothstep(0.008, 0.034, d - vertex.position[2].abs());
            for (channel, attenuation) in vertex.color.iter_mut().zip([0.17, 0.18, 0.18]) {
                *channel *= 1.0 - attenuation * recess;
            }
        }
    }

    // Browser zA(): roof folds along the length at 0.209 m spacing.
    let roof = folded_profile(-p + 0.07, p - 0.13, 0.209, 0.02, 0.09, 0.03, -p + 0.10);
    let roof_z = [-f + 0.066, 0.0, f - 0.066];
    mesh.swept(&roof, &roof_z, Vector3::Y, |(x, fold), z| {
        Vector3::new(
            x,
            NOMINAL_HEIGHT - 0.008 + fold + if z.abs() < 0.01 { 0.006 } else { 0.0 } - half_height,
            z,
        )
    });

    // Browser zA(): 0.25 m end-wall profile on the non-door end.
    let rear = folded_profile(-f + 0.155, f - 0.155, 0.25, 0.042, 0.07, 0.06, -f + 0.185);
    let rear_heights = [0.167, 1.25, NOMINAL_HEIGHT - 0.06];
    mesh.swept(&rear, &rear_heights, -Vector3::X, |(z, fold), y| {
        Vector3::new(-(p - 0.014 + fold), y - half_height, z)
    });

    // Default closed twin-leaf end: browser source keeps independently folded
    // panels; open-door articulation is tracked as a separate remaining gap.
    if closed_end {
        for side_sign in [-1.0_f32, 1.0] {
            let z_range = if side_sign < 0.0 {
                [-f + 0.058, 0.0]
            } else {
                [0.0, f - 0.058]
            };
            let y_profile = folded_profile(
                0.175,
                NOMINAL_HEIGHT - 0.124,
                (NOMINAL_HEIGHT - 0.30) / 6.0,
                0.012,
                0.065,
                0.050,
                0.175,
            );
            mesh.swept(&y_profile, &z_range, Vector3::X, |(y, fold), z| {
                Vector3::new(p - 0.014 - fold, y - half_height, z)
            });
        }
    }
    mesh.quad(
        [
            Vector3::new(-p + 0.085, -half_height + 0.018, -d),
            Vector3::new(p - 0.135, -half_height + 0.018, -d),
            Vector3::new(p - 0.135, -half_height + 0.018, d),
            Vector3::new(-p + 0.085, -half_height + 0.018, d),
        ],
        -Vector3::Y,
    );
    mesh.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_source_corner_castings_have_real_exterior_faces() {
        for mesh in [shell_20(), shell_20_open(), shell_40()] {
            let length = mesh
                .vertices
                .iter()
                .map(|v| v.position[0].abs())
                .fold(0.0_f32, f32::max)
                * 2.0;
            let half = length * 0.5;
            for end in [-1.0_f32, 1.0] {
                for side in [-1.0_f32, 1.0] {
                    for top in [-1.0_f32, 1.0] {
                        let corner = Vector3::new(
                            end * half,
                            top * NOMINAL_HEIGHT * 0.5,
                            side * WIDTH * 0.5,
                        );
                        let near: Vec<_> = mesh
                            .vertices
                            .iter()
                            .filter(|v| (Vector3::from_array(v.position) - corner).length() < 0.003)
                            .collect();
                        assert!(
                            near.len() >= 3,
                            "source ISO casting must close corner {corner:?}"
                        );
                        assert!(near.iter().any(|v| v.normal[0] * end > 0.8));
                        assert!(near.iter().any(|v| v.normal[1] * top > 0.8));
                        assert!(near.iter().any(|v| v.normal[2] * side > 0.8));
                    }
                }
            }
        }
    }

    #[test]
    fn open_source_end_has_separate_trapezoid_doors_and_no_hidden_closed_panel() {
        let closed = shell_20();
        let opened = shell_20_open();
        let door = door_leaf();
        assert!(opened.indices.len() + 120 < closed.indices.len());
        assert!(door.indices.len() > 100);
        assert!(door.vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .chain(vertex.normal.iter())
                .all(|value| value.is_finite())
        }));
        assert!(door.vertices.iter().any(|v| v.normal[0] > 0.6));
        assert!(door.vertices.iter().any(|v| v.normal[0] < -0.6));
    }

    #[test]
    fn source_container_vertex_wear_is_lower_edge_biased() {
        let bottom = source_paint_vertex_color(Vector3::new(0.0, -1.0, 1.2));
        let upper = source_paint_vertex_color(Vector3::new(0.0, 1.0, 1.2));
        assert!(bottom[0] < upper[0]);
        assert!(bottom[1] < upper[1]);
        assert!(bottom[2] < upper[2]);
        assert!(bottom.into_iter().all(|value| (0.0..=1.2).contains(&value)));
    }

    #[test]
    fn painted_strip_uv_follows_the_fold_length() {
        let mut mesh = MeshBuilder {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        mesh.swept(
            &[(0.0, 0.0), (0.03, -0.04), (0.10, -0.04)],
            &[0.167, 0.44],
            Vector3::Z,
            |(x, depth), y| Vector3::new(x, y, depth),
        );
        assert_eq!(mesh.vertices[0].uv, [0.0, 0.167]);
        assert!((mesh.vertices[1].uv[0] - 0.05).abs() < 1e-6);
        assert_eq!(mesh.vertices[1].uv, mesh.vertices[4].uv);
        assert!((mesh.vertices[5].uv[0] - 0.12).abs() < 1e-6);
    }

    #[test]
    fn exact_source_fold_period_and_depth_are_preserved() {
        for (period, depth, flat, slope) in [
            (0.278_f32, 0.036, 0.072, 0.068),
            (0.209, 0.020, 0.090, 0.030),
            (0.250, 0.042, 0.070, 0.060),
        ] {
            let phase = flat + slope + 0.013;
            assert!((folded_depth(phase, period, depth, flat, slope) + depth).abs() < 1e-6);
            assert!(
                (folded_depth(phase + period, period, depth, flat, slope) + depth).abs() < 1e-5
            );
        }
    }

    #[test]
    fn source_shells_contain_real_faceted_side_wall_normals_and_roof_ridges() {
        let small = shell_20();
        let large = shell_40();
        for (mesh, length) in [(small, 6.06_f32), (large, 12.19)] {
            assert!(mesh.indices.len() > 2000);
            assert!(mesh.indices.len() < u16::MAX as usize);
            assert!(mesh.vertices.len() < u16::MAX as usize);
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| usize::from(i) < mesh.vertices.len())
            );
            assert!(mesh.vertices.iter().all(|v| {
                v.position
                    .iter()
                    .chain(v.normal.iter())
                    .all(|n| n.is_finite())
            }));
            let near_side = mesh.vertices.iter().filter(|v| v.position[2].abs() > 1.17);
            let side_faces: Vec<_> = near_side.filter(|v| v.normal[2].abs() > 0.70).collect();
            assert!(side_faces.len() > 300);
            assert!(side_faces.iter().any(|v| v.normal[0].abs() > 0.15));
            assert!(side_faces.iter().any(|v| v.normal[0].abs() < 0.05));
            let max_x = mesh
                .vertices
                .iter()
                .map(|v| v.position[0])
                .fold(f32::MIN, f32::max);
            assert!(max_x < length * 0.5 + 0.01);
        }
    }
}
