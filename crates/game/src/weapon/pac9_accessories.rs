//! Source-coded PAC-9 illumination-device and rail-attachment geometry.
//! Browser `w_()` arrays `a[]` and `f[]` are separate phosphate and matte
//! source material groups; their procedural meshes must not share a finish.

use engine::{
    math::{Quaternion, Vector2, Vector3},
    world::scene::{MeshSource, MeshVertex},
};

use super::pac9_hardware::{
    SourcePaint, SourcePose, append_fi, append_lathe_profile, append_oriented_lathe_profile,
    append_rounded_box,
};

pub(super) const DEVICE_X: f32 = -0.0267;
pub(super) const DEVICE_Y: f32 = 0.0267;
const PHOSPHATE: [f32; 3] = [1.0, 1.0, 1.0];
const METAL_SCREW: [f32; 3] = [5.5, 5.5, 5.7];
const MATTE: [f32; 3] = [0.022, 0.022, 0.023];
const METAL: SourcePaint = SourcePaint {
    tint: PHOSPHATE,
    wear_strength: 5.0,
};

fn phosphate_box(
    mesh: &mut MeshSource,
    size: Vector3,
    center: Vector3,
    bevel: f32,
    rotation: Quaternion,
) {
    append_rounded_box(
        mesh,
        size,
        center,
        bevel,
        PHOSPHATE,
        5.0,
        SourcePose::unsqueezed(rotation),
    );
}

/// Original two independent source rail assemblies:
/// `for([F,X] of [[-.03,1],[.372,-1]])`.
fn rail_clamps(mesh: &mut MeshSource) {
    for (source_z, sign) in [(-0.030_f32, 1.0_f32), (0.372, -1.0)] {
        phosphate_box(
            mesh,
            Vector3::new(0.021, 0.0075, 0.030),
            Vector3::new(0.0, 0.0472, -source_z),
            0.0015,
            Quaternion::IDENTITY,
        );
        phosphate_box(
            mesh,
            Vector3::new(0.0125, 0.004, 0.036),
            Vector3::new(0.0, 0.0527, -source_z - sign * 0.004),
            0.001,
            Quaternion::IDENTITY,
        );
        append_fi(
            mesh,
            0.0028,
            0.024,
            Vector3::new(0.0, 0.0505, -source_z + sign * 0.013),
            8,
            METAL,
            false,
        );
        phosphate_box(
            mesh,
            Vector3::splat(0.006),
            Vector3::new(sign * 0.0125, 0.0475, -source_z),
            0.001,
            Quaternion::IDENTITY,
        );
        append_fi(
            mesh,
            0.0042,
            0.0045,
            Vector3::new(-0.0125, 0.0475, -source_z - 0.006),
            8,
            SourcePaint {
                tint: METAL_SCREW,
                wear_strength: 0.0,
            },
            false,
        );
    }

    const SIGHT_ADJUSTMENT: [(f32, f32); 7] = [
        (-0.0012, 0.0016),
        (-0.0012, 0.0034),
        (-0.0008, 0.0038),
        (0.0008, 0.0038),
        (0.0012, 0.0034),
        (0.0012, 0.0016),
        (-0.0012, 0.0016),
    ];
    append_oriented_lathe_profile(
        mesh,
        &SIGHT_ADJUSTMENT,
        12,
        Vector3::new(0.0, 0.0553, 0.016),
        PHOSPHATE,
        5.0,
        SourcePose::unsqueezed(Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2)),
    );
    append_fi(
        mesh,
        0.0048,
        0.005,
        Vector3::new(0.015, 0.049, 0.036),
        12,
        METAL,
        false,
    );
    for index in 0..6 {
        let angle = index as f32 * 1.047;
        phosphate_box(
            mesh,
            Vector3::new(0.0044, 0.001, 0.001),
            Vector3::new(
                0.015,
                0.049 + angle.sin() * 0.0046,
                0.036 - angle.cos() * 0.0046,
            ),
            0.0003,
            Quaternion::IDENTITY,
        );
    }
}

/// Exact `Cn()` source flashlight cylinder, five raised grooves and lens.
/// The reference `q=-.0267,U=.0267` is the LEFT-front device datum.
fn side_device(mesh: &mut MeshSource) {
    const CASING: [(f32, f32); 15] = [
        (0.308, 0.0),
        (0.308, 0.0095),
        (0.3095, 0.0108),
        (0.322, 0.0108),
        (0.323, 0.0118),
        (0.378, 0.0118),
        (0.380, 0.0128),
        (0.382, 0.0142),
        (0.404, 0.0142),
        (0.406, 0.0136),
        (0.408, 0.0142),
        (0.412, 0.0142),
        (0.4135, 0.0128),
        (0.4135, 0.0118),
        (0.409, 0.0112),
    ];
    append_lathe_profile(
        mesh,
        &CASING,
        18,
        Vector2::new(DEVICE_X, DEVICE_Y),
        PHOSPHATE,
        5.0,
        None,
    );
    const LENS: [(f32, f32); 2] = [(0.409, 0.0112), (0.409, 0.0)];
    append_lathe_profile(
        mesh,
        &LENS,
        18,
        Vector2::new(DEVICE_X, DEVICE_Y),
        [0.35, 0.40, 0.45],
        0.0,
        None,
    );
    for index in 0..5 {
        let at = 0.330_f32 + index as f32 * 0.008;
        let ridge = [
            (at, 0.0118),
            (at + 0.0005, 0.0124),
            (at + 0.0035, 0.0124),
            (at + 0.004, 0.0118),
        ];
        append_lathe_profile(
            mesh,
            &ridge,
            18,
            Vector2::new(DEVICE_X, DEVICE_Y),
            PHOSPHATE,
            5.0,
            None,
        );
    }
    phosphate_box(
        mesh,
        Vector3::new(0.020, 0.008, 0.040),
        Vector3::new(0.0, 0.028, -0.352),
        0.0012,
        Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_4),
    );
    // Browser rotates the Fi() screw about Z AFTER its initial 90° Y axis turn.
    let screw_bevel = 0.001;
    let half_length = 0.003;
    let mounting_screw = [
        (-half_length, 0.0),
        (-half_length, 0.004 - screw_bevel),
        (-half_length + screw_bevel, 0.004),
        (half_length - screw_bevel, 0.004),
        (half_length, 0.004 - screw_bevel),
        (half_length, 0.0),
    ];
    append_oriented_lathe_profile(
        mesh,
        &mounting_screw,
        8,
        Vector3::new(0.0135, 0.028, -0.352),
        METAL_SCREW,
        0.0,
        SourcePose::unsqueezed(
            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_4)
                * Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ),
    );
    // Three little screws cross the main muzzle retaining collar.
    for index in 0..3 {
        append_fi(
            mesh,
            0.0016,
            0.0236,
            Vector3::new(0.0, 0.0, -(0.4675 + index as f32 * 0.0035)),
            6,
            SourcePaint {
                tint: [0.4, 0.4, 0.42],
                wear_strength: 0.0,
            },
            false,
        );
    }
}

/// All previously omitted `a[]` source phosphate hardware.
pub(super) fn append_phosphate(mesh: &mut MeshSource) {
    rail_clamps(mesh);
    side_device(mesh);
}

fn matte_box(
    mesh: &mut MeshSource,
    size: Vector3,
    center: Vector3,
    bevel: f32,
    rotation: Quaternion,
    tint: [f32; 3],
) {
    append_rounded_box(
        mesh,
        size,
        center,
        bevel,
        tint,
        0.0,
        SourcePose::unsqueezed(rotation),
    );
}

/// `Fn()` source's six-sector Catmull-Rom cable from the front accessory
/// housing back to the cable routing clip.
fn cable(mesh: &mut MeshSource) {
    let controls = [
        Vector3::new(DEVICE_X, DEVICE_Y, -0.308),
        Vector3::new(DEVICE_X - 0.001, DEVICE_Y + 0.002, -0.296),
        Vector3::new(-0.0265, 0.0235, -0.284),
        Vector3::new(-0.0255, 0.0215, -0.272),
        Vector3::new(-0.0235, 0.027, -0.262),
        Vector3::new(-0.016, 0.040, -0.256),
        Vector3::new(-0.007, 0.0465, -0.252),
        Vector3::new(-0.002, 0.047, -0.247),
    ];
    // The browser constructs a CatmullRomCurve3 with catmullrom tension=0.
    // Within each control interval this becomes smoothstep interpolation.
    let sample = |t: f32| {
        let f = t.clamp(0.0, 1.0) * (controls.len() - 1) as f32;
        let section = (f.floor() as usize).min(controls.len() - 2);
        let x = f - section as f32;
        let smoothed = x * x * (3.0 - 2.0 * x);
        controls[section].lerp(controls[section + 1], smoothed)
    };
    let total_length = (1..=112)
        .map(|i| sample(i as f32 / 112.0).distance(sample((i - 1) as f32 / 112.0)))
        .sum::<f32>();
    // Browser Fn(): max(2,ceil(length/max(.08,radius*3))) tubular segments.
    let steps = (total_length / 0.08).ceil().max(2.0) as usize;
    let mut positions = Vec::with_capacity(steps + 1);
    for index in 0..=steps {
        positions.push(sample(index as f32 / steps as f32));
    }
    for (step, pos) in positions.iter().enumerate() {
        let previous = positions[step.saturating_sub(1)];
        let next = positions[(step + 1).min(steps)];
        let tangent = (next - previous).normalize_or_zero();
        let reference = if tangent.y.abs() < 0.90 {
            Vector3::Y
        } else {
            Vector3::X
        };
        let u = tangent.cross(reference).normalize();
        let v = tangent.cross(u).normalize();
        let base = mesh.vertices.len() as u16;
        for ring_index in 0..6 {
            let angle = ring_index as f32 * std::f32::consts::TAU / 6.0;
            let normal = (u * angle.cos() + v * angle.sin()).normalize();
            let p = *pos + normal * 0.0018;
            mesh.vertices.push(MeshVertex::with_color(
                p.to_array(),
                normal.to_array(),
                MATTE,
            ));
        }
        if step != 0 {
            let previous_base = base - 6;
            for k in 0..6_u16 {
                let next = (k + 1) % 6;
                mesh.indices.extend_from_slice(&[
                    previous_base + k,
                    base + k,
                    previous_base + next,
                    previous_base + next,
                    base + k,
                    base + next,
                ]);
            }
        }
    }
}

/// Browser `f[]`: source black rail pad/ribs, 6-sided cable and two clips.
pub(crate) fn plain_hardware() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    matte_box(
        &mut mesh,
        Vector3::new(0.0185, 0.0065, 0.070),
        Vector3::new(0.0, 0.0468, -0.214),
        0.0025,
        Quaternion::IDENTITY,
        MATTE,
    );
    for index in 0..6 {
        matte_box(
            &mut mesh,
            Vector3::new(0.014, 0.0012, 0.004),
            Vector3::new(0.0, 0.0503, -(0.192 + index as f32 * 0.009)),
            0.0005,
            Quaternion::IDENTITY,
            MATTE,
        );
    }
    cable(&mut mesh);
    for (x, y, z) in [(-0.0262, 0.0228, 0.280), (-0.0242, 0.0255, 0.265)] {
        matte_box(
            &mut mesh,
            Vector3::new(0.0065, 0.0026, 0.0035),
            Vector3::new(x, y, -z),
            0.0008,
            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_4),
            [0.03, 0.03, 0.03],
        );
    }
    super::pac9_mesh::append_optic_liner(&mut mesh);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_flashlight_has_actual_offset_18_sector_body_lens_and_five_rings() {
        let mut mesh = MeshSource {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        append_phosphate(&mut mesh);
        for (z, radius) in [(0.308_f32, 0.0095_f32), (0.382, 0.0142), (0.4135, 0.0128)] {
            assert!(
                mesh.vertices.iter().any(|v| {
                    (v.position[2] + z).abs() < 1e-6
                        && (Vector2::new(v.position[0] - DEVICE_X, v.position[1] - DEVICE_Y)
                            .length()
                            - radius)
                            .abs()
                            < 1e-5
                }),
                "missing reference flashlight profile: z={z}, r={radius}"
            );
        }
        for index in 0..5 {
            let at = 0.330 + index as f32 * 0.008 + 0.0005;
            assert!(
                mesh.vertices.iter().any(|v| {
                    (v.position[2] + at).abs() < 1e-5
                        && (Vector2::new(v.position[0] - DEVICE_X, v.position[1] - DEVICE_Y)
                            .length()
                            - 0.0124)
                            .abs()
                            < 1e-5
                }),
                "missing flashlight grip ring {index}"
            );
        }
        assert!(
            mesh.vertices.iter().any(|v| {
                (v.position[2] + 0.409).abs() < 1e-6 && v.color[2] > v.color[0] && v.color[0] < 0.45
            }),
            "missing brighter tinted flashlight front lens"
        );
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("read-only reference");
        for source_literal in [
            "let q=-.0267,U=.0267",
            "for(let F=0;F<5;F++)a.push(Cn([[.0118,.33+F*.008]",
            "for(let[F,X]of[[-.03,1],[.372,-1]])a.push(Rt(",
            "f.push(Rt(.0185,.0065,.07,.0025,0,.0468,.214,o,0))",
        ] {
            assert!(
                source.contains(source_literal),
                "missing source marker: {source_literal}"
            );
        }
    }

    #[test]
    fn both_source_rail_clamps_and_matte_cable_are_real_indexed_geometry() {
        let mut phosphate = MeshSource {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        append_phosphate(&mut phosphate);
        for z in [0.030_f32, -0.372] {
            assert!(
                phosphate.vertices.iter().any(|v| {
                    (v.position[2] - z).abs() < 0.016
                        && v.position[1] >= 0.050
                        && v.position[1] <= 0.058
                }),
                "missing source rail clamp at local z={z}"
            );
        }
        let matte = plain_hardware();
        assert!(
            matte
                .vertices
                .iter()
                .any(|v| { (v.position[2] + 0.247).abs() < 0.007 && v.position[0] < -0.001 }),
            "missing curved cable return to rail"
        );
        for z in [0.280_f32, 0.265] {
            assert!(
                matte
                    .vertices
                    .iter()
                    .any(|v| { (v.position[2] + z).abs() < 0.004 && v.position[0] < -0.02 }),
                "missing cable retainer at z={z}"
            );
        }
        assert_eq!(phosphate.indices.len() % 3, 0);
        assert_eq!(matte.indices.len() % 3, 0);
        for mesh in [&phosphate, &matte] {
            assert!(
                mesh.indices
                    .iter()
                    .all(|&index| usize::from(index) < mesh.vertices.len())
            );
            assert!(mesh.vertices.iter().all(|v| {
                v.position
                    .iter()
                    .chain(v.normal.iter())
                    .chain(v.color.iter())
                    .all(|x| x.is_finite())
            }));
        }
    }
}
