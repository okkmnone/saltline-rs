//! Tapered, three-piece galvanized apron light mast.

use engine::{
    assets::pcg::GeneratedAsset,
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, MeshSource, MeshVertex, Primitive, Surface},
};

const SECTIONS: [(f32, f32, f32); 3] =
    [(0.35, 4.75, 0.0), (4.60, 9.15, 0.007), (9.0, 13.30, 0.014)];
const SIDES: u16 = 8;

fn radius(y: f32) -> f32 {
    0.168 + (0.070 - 0.168) * (y - 0.35) / (13.30 - 0.35)
}

pub fn mesh() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for (section, (bottom, top, collar)) in SECTIONS.into_iter().enumerate() {
        for side in 0..SIDES {
            let position = |corner: u16, y| {
                let angle = (f32::from(corner) + 0.5) * std::f32::consts::FRAC_PI_4;
                Vector3::new(
                    angle.cos() * (radius(y) + collar),
                    y,
                    angle.sin() * (radius(y) + collar),
                )
            };
            let a = position(side, bottom);
            let b = position(side, top);
            let c = position(side + 1, top);
            let d = position(side + 1, bottom);
            let normal = (b - a).cross(c - a).normalize().to_array();
            let base = (section as u16 * SIDES + side) * 4;
            for point in [a, b, c, d] {
                mesh.vertices
                    .push(MeshVertex::new(point.to_array(), normal));
            }
            mesh.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    mesh
}

/// Source T3() mast flange, access pegs, wiring and tilted luminaire housings.
pub fn fittings() -> GeneratedAsset {
    let mut asset = GeneratedAsset::default();
    let white = Color::rgb(1.0, 1.0, 1.0);
    let dark = Color::srgb_hex(0x454e54);
    let galv = Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0);
    asset.material_box(
        Vector3::new(0.0, 0.16, 0.0),
        Vector3::new(0.8, 0.32, 0.8),
        white,
        Surface::source_material(super::source_materials::CONCRETE_ID, 1.0),
    );
    asset.material_box(
        Vector3::Y * 0.335,
        Vector3::new(0.50, 0.03, 0.50),
        white,
        galv,
    );
    asset.material_cylinder(Vector3::Y * 0.36, 0.20, 0.02, white, galv);
    asset.material_cylinder(Vector3::Y * 13.30, 0.09, 0.03, white, galv);
    for i in 0..8 {
        let angle = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        let anchor = Vector3::new(angle.cos(), 0.0, angle.sin()) * 0.215;
        asset.material_cylinder(anchor + Vector3::Y * 0.38, 0.014, 0.10, white, galv);
        asset.material_cylinder(anchor + Vector3::Y * 0.362, 0.027, 0.024, white, galv);
    }
    let hatch_z = radius(1.05) * 0.924;
    asset.material_box(
        Vector3::new(0.0, 1.05, hatch_z + 0.005),
        Vector3::new(0.13, 0.52, 0.012),
        white,
        galv,
    );
    asset.material_box(
        Vector3::new(0.04, 1.05, hatch_z + 0.013),
        Vector3::new(0.030, 0.045, 0.012),
        dark,
        Surface::STEEL,
    );
    for pair in [
        Vector3::new(-0.3, 0.30, 0.28),
        Vector3::new(-0.3, 0.52, 0.28),
        Vector3::new(-0.24, 0.72, 0.20),
        Vector3::new(-0.1, 0.80, 0.10),
    ]
    .windows(2)
    {
        rod(&mut asset, pair[0], pair[1], 0.024, dark, Surface::RUBBER);
    }
    asset.material_cylinder(Vector3::Y * 3.0, radius(3.0) + 0.012, 0.05, white, galv);
    for z in [-0.13, 0.13] {
        let tip = Vector3::new(0.42, 3.0, z);
        rod(
            &mut asset,
            Vector3::new(0.1, 3.0, z),
            tip,
            0.012,
            white,
            galv,
        );
        rod(&mut asset, tip, tip + Vector3::Y * 0.09, 0.012, white, galv);
    }
    rod(
        &mut asset,
        Vector3::new(0.42, 3.0, -0.16),
        Vector3::new(0.42, 3.0, 0.16),
        0.012,
        white,
        galv,
    );
    for i in 0..25 {
        let y = 3.45 + i as f32 * 0.38;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        rod(
            &mut asset,
            Vector3::new(0.0, y, side * radius(y) * 0.8),
            Vector3::new(0.0, y, side * (radius(y) + 0.15)),
            0.009,
            white,
            galv,
        );
    }
    const HEAD: f32 = 13.42;
    asset.material_box(Vector3::Y * HEAD, Vector3::new(0.1, 0.1, 1.9), white, galv);
    let mut lamp = GeneratedAsset::default();
    lamp.material_box(
        Vector3::new(0.09, 0.0, 0.0),
        Vector3::new(0.1, 0.34, 0.46),
        dark,
        Surface::STEEL,
    );
    lamp.emissive(
        Primitive::Box,
        Vector3::new(0.1415, 0.0, 0.0),
        Vector3::new(0.003, 0.28, 0.4),
        Color::srgb_hex(0xff_e3_bd),
        8.0 / 1.3,
    );
    for z in [-0.55, 0.55] {
        asset.material_box(
            Vector3::new(0.0, HEAD + 0.085, z),
            Vector3::new(0.50, 0.07, 0.07),
            white,
            galv,
        );
        for (x, yaw) in [(0.22, 0.0), (-0.22, std::f32::consts::PI)] {
            let position = Vector3::new(x, HEAD - 0.14, z);
            let rotation = Quaternion::from_rotation_y(yaw) * Quaternion::from_rotation_z(-0.62);
            asset.append(
                &lamp,
                Matrix4x4::from_rotation_translation(rotation, position),
            );
        }
    }
    asset
}

fn rod(
    asset: &mut GeneratedAsset,
    start: Vector3,
    end: Vector3,
    radius: f32,
    color: Color,
    surface: Surface,
) {
    let delta = end - start;
    asset.add_surface(
        Primitive::Cylinder,
        (start + end) * 0.5,
        Vector3::new(2.0 * radius, delta.length(), 2.0 * radius),
        Quaternion::from_rotation_arc(Vector3::Y, delta.normalize()),
        color,
        surface,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mast_has_three_octagonal_tapered_sections_with_outward_faces() {
        let mesh = mesh();
        assert_eq!(mesh.vertices.len(), 3 * 8 * 4);
        for vertex in &mesh.vertices {
            let [x, _, z] = vertex.position;
            assert!(vertex.normal[0] * x + vertex.normal[2] * z > 0.0);
        }
        let outer = |vertex: MeshVertex| vertex.position[0].hypot(vertex.position[2]);
        assert!((outer(mesh.vertices[0]) - 0.168).abs() < 1e-6);
        assert!((outer(mesh.vertices[65]) - 0.084).abs() < 1e-6);
    }
}
