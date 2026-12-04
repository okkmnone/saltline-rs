//! Source-anchored PAC-9 Longshore silhouette, with no imported geometry or textures.
use super::pac9_materials as mat;
use engine::{
    assets::pcg::{GeneratedAsset, GenerationContext, Quality},
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Primitive, Scene},
};

pub(super) const MUZZLE_Z: f32 = -0.531;
pub(super) const RAIL_Y: f32 = 0.0435;
pub(super) const BOLT_HANDLE: Vector3 = Vector3::new(-0.031, 0.007, -0.078);
pub(super) const BOLT_TRAVEL: f32 = 0.062;

const SHELL: Color = mat::ANODIZED_TINT;
const POLYMER: Color = mat::POLYMER;
const STEEL: Color = mat::PHOSPHATE;
const DARK: Color = mat::RECESS;

/// Source dimensions: 0.041m wide receiver, slim 0.042m diameter forend,
/// integrated low-profile sight window, and muzzle at the original local z.
pub(super) fn build(ctx: &mut GenerationContext) -> GeneratedAsset {
    let mut model = GeneratedAsset::default();

    super::pac9_receiver::build(&mut model, ctx.quality);
    super::pac9_controls::build(&mut model, ctx.quality);
    // The perforated source handguard is merged into the indexed CustomI
    // rail mesh, so no panel boxes/cylinders are emitted for the viewmodel.
    // Browser Cn() assigns the 20-sector stepped barrel to the phosphate
    // `gun` material group. Its open-ended source lathe has no added brake
    // ports or separate bore mesh.
    model.add_surface(
        Primitive::CustomH,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        STEEL,
        mat::PHOSPHATE_FINISH,
    );
    // The source grip is ~33mm wide, 108mm tall: actual swept indexed
    // ergonomic geometry rather than a perfectly rectangular handler.
    model.add_surface(
        Primitive::CustomL,
        Vector3::new(0.0, -0.104, 0.073),
        Vector3::new(0.02838, 0.108, 0.068),
        Quaternion::from_rotation_x(-0.16),
        POLYMER,
        mat::POLYMER_FINISH,
    );
    for side in [-1.0, 1.0] {
        for i in 0..4 {
            model.material_box(
                Vector3::new(side * 0.01462, -0.10 - i as f32 * 0.015, 0.070),
                Vector3::new(0.00172, 0.006, 0.046),
                STEEL,
                mat::POLYMER_FINISH,
            );
        }
    }
    // The curved detachable magazine is drawn once by pac9_magazine.rs;
    // do not leave the old overlapping dark cuboid in the static asset.
    // The w_() receiver/forend rail is one machined CustomI mesh with 49
    // true 10mm-pitch six-vertex dovetail ridges, never 18 floating boxes.
    model.add_surface(
        Primitive::CustomI,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        SHELL,
        mat::METAL_FINISH,
    );
    // Source accessory rails, handguard/receiver collars and the rear
    // locking block remain a separate anodized draw from the primary rail.
    model.add_surface(
        Primitive::CustomM,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        SHELL,
        mat::METAL_FINISH,
    );
    // The source trigger guard belongs to the phosphate `gun` group, not
    // the anodized accessory-rail group above.
    model.add_surface(
        Primitive::CustomS,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        STEEL,
        mat::PHOSPHATE_FINISH,
    );
    // Authored source Y/Z underbarrel profiles: not cuboids.
    model.add_surface(
        Primitive::CustomP,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        POLYMER,
        mat::POLYMER_FINISH,
    );
    // Browser f[] independently shaded matte rail-cover, flashlight
    // attachment cable and retainer clips (all generated at runtime).
    model.add_surface(
        Primitive::CustomT,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        Color::rgb(1.0, 1.0, 1.0),
        mat::PLAIN_FINISH,
    );
    super::pac9_optic::build(&mut model, ctx.quality);
    super::pac9_markings::build(&mut model, ctx.quality);

    // Browser w_() cheek riser now belongs to the rounded CustomP polymer
    // mesh. The butt pad is a separate plain-material contact surface.
    model.add_surface(
        Primitive::Box,
        Vector3::new(0.0, -0.040, 0.3395),
        Vector3::new(0.03182, 0.12, 0.011),
        Quaternion::IDENTITY,
        mat::PLAIN,
        mat::PLAIN_FINISH,
    );
    // Browser f[] nine raised grip strips, uniformly dm()-squeezed in X.
    for index in 0..9 {
        model.material_box(
            Vector3::new(0.0, 0.004 - index as f32 * 0.011, 0.3455),
            Vector3::new(0.031 * 0.86, 0.004, 0.003),
            mat::PLAIN,
            mat::PLAIN_FINISH,
        );
    }
    // The stock relief is now a real hole in the indexed CustomP profile;
    // keep only the two source-positioned side fasteners around its butt end.
    if ctx.quality != Quality::Low {
        for side in [-1.0_f32, 1.0] {
            model.add_surface(
                Primitive::Cylinder,
                Vector3::new(side * 0.01677, -0.060, 318.0_f32 / 1000.0),
                Vector3::new(0.00559, 0.003, 0.0065),
                Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                STEEL,
                mat::PHOSPHATE_FINISH,
            );
        }
    }
    if ctx.quality != Quality::Low {
        for side in [-1.0, 1.0] {
            for z in [-0.079, 0.008, 0.082] {
                model.material_cylinder(
                    Vector3::new(side * 0.02064, -0.008, z),
                    0.00516,
                    0.003,
                    STEEL,
                    mat::PHOSPHATE_FINISH,
                );
            }
        }
        for z in [-0.335, -0.290, -0.240, -0.185] {
            model.material_box(
                Vector3::new(0.0, 0.023, z),
                Vector3::new(0.012, 0.003, 0.019),
                STEEL,
                mat::PHOSPHATE_FINISH,
            );
        }
    }
    model
}

/// Persistent browser PAC-9 bolt and charging handle at rest, during
/// the 72 ms cycle and throughout last-round hold-open.
struct BoltDraw<'a> {
    scene: &'a mut Scene,
    weapon: Matrix4x4,
    rotation: Quaternion,
    offset: Vector3,
}

impl BoltDraw<'_> {
    fn cylinder(
        &mut self,
        center: Vector3,
        diameter: f32,
        length: f32,
        local_rotation: Quaternion,
    ) {
        self.scene.add_surface(
            Primitive::Cylinder,
            self.weapon.transform_point3(center + self.offset),
            Vector3::new(diameter, length, diameter),
            self.rotation * local_rotation,
            STEEL,
            mat::PHOSPHATE_FINISH,
        );
    }

    fn box_part(
        &mut self,
        center: Vector3,
        size: Vector3,
        local_rotation: Quaternion,
        color: Color,
    ) {
        self.scene.add_surface(
            Primitive::Box,
            self.weapon.transform_point3(center + self.offset),
            size,
            self.rotation * local_rotation,
            color,
            mat::PHOSPHATE_FINISH,
        );
    }
}

pub(super) fn draw_bolt(scene: &mut Scene, weapon: Matrix4x4, travel: f32) {
    let (_, rotation, _) = weapon.to_scale_rotation_translation();
    let offset = Vector3::Z * travel.clamp(0.0, BOLT_TRAVEL);
    let mut bolt = BoltDraw {
        scene,
        weapon,
        rotation,
        offset,
    };
    // Browser c[] bolt carrier: stepped 118mm axial profile, with a 62mm
    // reciprocating stroke. The long carrier sits behind the receiver slot.
    let axial = Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2);
    bolt.cylinder(Vector3::new(0.0, 0.0, -0.006), 0.0248, 0.104, axial);
    bolt.cylinder(Vector3::new(0.0, 0.0, 0.052), 0.0210, 0.008, axial);
    bolt.cylinder(Vector3::new(0.0, 0.0, 0.058), 0.0124, 0.004, axial);
    bolt.cylinder(
        BOLT_HANDLE,
        0.0112,
        0.018,
        Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
    );
    // Five source Cn() carrier ribs sit on the positive-X face at negative Z.
    for rib in 0..5 {
        bolt.box_part(
            Vector3::new(0.0122, 0.001, -0.010 - rib as f32 * 0.007),
            Vector3::new(0.0015, 0.008, 0.003),
            Quaternion::IDENTITY,
            STEEL,
        );
    }
    // Forward charging/retaining lug from the source bolt group.
    bolt.box_part(
        Vector3::new(-0.0165, 0.007, -0.078),
        Vector3::new(0.012, 0.0055, 0.014),
        Quaternion::IDENTITY,
        DARK,
    );
}

#[cfg(test)]
mod tests {
    use super::super::generator::WeaponGenerator;
    use super::super::spec::WeaponKind;
    use super::*;
    use engine::assets::pcg::generate;

    #[test]
    fn source_barrel_and_trigger_guard_use_the_phosphate_mesh_group() {
        let mut ctx = GenerationContext::seeded(1000, Quality::Low);
        let model = build(&mut ctx);
        for (shape, message) in [
            (Primitive::CustomH, "source Cn() barrel"),
            (Primitive::CustomS, "source trigger guard"),
        ] {
            let part = model
                .parts
                .iter()
                .find(|part| part.shape == shape)
                .unwrap_or_else(|| panic!("missing {message}"));
            assert_eq!(part.surface, mat::PHOSPHATE_FINISH, "{message} finish");
            assert_eq!(part.color.0, STEEL.0, "{message} base tint");
        }

        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains(
            "ie={ano:Ii(r),gun:Ii(a),poly:Ii(l),plain:Ii(f),bolt:Ii(c),mag:Ii(u),round:Ii(h)}"
        ));
        assert!(source.contains("l.name=\"pac9_phosphate\",Bf(l,1)"));
        assert!(source.contains("a.push(Cn([[.0115,.095]"));
        assert!(source.contains("a.push(xr([[-.006,-.057]"));
    }

    #[test]
    fn source_inner_handguard_sleeve_is_a_5_2mm_barrel_support_tube() {
        let mesh = super::super::pac9_hardware::barrel();
        assert!(
            mesh.vertices.iter().any(|vertex| {
                (vertex.position[1] - 0.0198).abs() < 1e-5
                    && (vertex.position[2] + 0.300).abs() < 1e-5
                    && (Vector3::new(vertex.position[0], vertex.position[1] - 0.0172, 0.0).length()
                        - 0.0026)
                        .abs()
                        < 1e-5
            }),
            "the source Cn() 5.2mm inner support tube must sit inside the handguard"
        );
        let mut context = GenerationContext::seeded(1000, Quality::Low);
        let generated = build(&mut context);
        assert!(
            !generated.parts.iter().any(|part| {
                part.shape == Primitive::Cylinder
                    && (part.transform.to_scale_rotation_translation().2.z + 0.196).abs() < 1e-5
            }),
            "the invented 29.6mm solid cylinder inside the handguard must not return"
        );
    }

    #[test]
    fn source_stock_riser_buttpad_and_both_side_reliefs_keep_browser_datums() {
        let mut ctx = GenerationContext::seeded(1000, Quality::High);
        let model = build(&mut ctx);
        let part_at = |at: Vector3, size: Vector3| {
            model.parts.iter().any(|part| {
                if part.shape != Primitive::Box {
                    return false;
                }
                let (actual_size, _, center) = part.transform.to_scale_rotation_translation();
                (center - at).length() < 1e-6 && (actual_size - size).length() < 1e-6
            })
        };
        let polymer = super::super::pac9_hardware::underbarrel_profiles();
        assert!(
            polymer.vertices.iter().any(|v| {
                v.position[1] > 0.0341
                    && v.position[0] > 0.010
                    && (v.position[2] - 0.232).abs() < 0.06
            }),
            "source stock cheek riser must retain its full-width upper shoulder"
        );
        assert!(
            polymer.vertices.iter().any(|v| {
                v.position[1] < 0.0341
                    && v.position[0] > 0.008
                    && v.position[0] < 0.0145
                    && (v.position[2] - 0.232).abs() < 0.06
            }),
            "source cheek riser must receive the conditional lower-width squeeze"
        );
        assert!(
            !part_at(
                Vector3::new(0.0, 0.031, 0.232),
                Vector3::new(0.030, 0.016, 0.118)
            ),
            "the old non-beveled cheek riser box must not return"
        );
        assert!(part_at(
            Vector3::new(0.0, -0.040, 0.3395),
            Vector3::new(0.03182, 0.12, 0.011)
        ));
        for index in 0..9 {
            assert!(
                part_at(
                    Vector3::new(0.0, 0.004 - index as f32 * 0.011, 0.3455),
                    Vector3::new(0.031 * 0.86, 0.004, 0.003)
                ),
                "source buttpad grip strip {index} missing"
            );
        }
        assert!(
            model
                .parts
                .iter()
                .filter(|part| {
                    part.surface == mat::PLAIN_FINISH && part.color.0 == mat::PLAIN.0
                })
                .count()
                >= 10
        );

        for side in [-1.0_f32, 1.0] {
            assert!(
                !part_at(
                    Vector3::new(side * 0.0167, -0.055, 0.284),
                    Vector3::new(0.0012, 0.038, 0.044)
                ),
                "a dark overlay must not be used to fake the source through-cut"
            );
            assert!(
                model.parts.iter().any(|part| {
                    if part.shape != Primitive::Cylinder {
                        return false;
                    }
                    let (size, _, center) = part.transform.to_scale_rotation_translation();
                    (center - Vector3::new(side * 0.01677, -0.060, 318.0_f32 / 1000.0)).length()
                        < 1e-6
                        && (size - Vector3::new(0.00559, 0.003, 0.0065)).length() < 1e-6
                }),
                "source stock side fastener must remain at its browser datum"
            );
        }
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("reference source");
        assert!(source.contains("l.push(Rt(.033,.016,.118,.006,0,.031,-.232,s,v))"));
        assert!(source.contains("f.push(Rt(.037,.12,.011,.004,0,-.04,-.3395,o,0))"));
        assert!(source.contains(
            "for(let F=0;F<9;F++)f.push(Rt(.031,.004,.003,.001,0,.004-F*.011,-.3455,o,0))"
        ));
        assert!(model.parts.iter().all(|part| part.transform.is_finite()));
    }

    #[test]
    fn source_fluted_forend_is_a_single_perforated_indexed_mesh() {
        let handguard = super::super::pac9_mesh::handguard();
        assert!(handguard.vertices.len() > 2_000);
        assert!(handguard.indices.len() > 2_000);
        assert_eq!(handguard.indices.len() % 3, 0);
        assert!(
            handguard
                .indices
                .iter()
                .all(|&index| usize::from(index) < handguard.vertices.len())
        );
        assert!(handguard.vertices.iter().all(|vertex| {
            Vector3::from_array(vertex.position).is_finite()
                && Vector3::from_array(vertex.normal).is_finite()
        }));
        let z_min = handguard
            .vertices
            .iter()
            .map(|vertex| vertex.position[2])
            .fold(f32::INFINITY, f32::min);
        let z_max = handguard
            .vertices
            .iter()
            .map(|vertex| vertex.position[2])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((z_min + 0.398).abs() < 1e-5);
        assert!((z_max + 0.101).abs() < 1e-5);

        let mut slot_face_triangles = 0;
        let mut solid_face_triangles = 0;
        for triangle in handguard.indices.as_chunks::<3>().0 {
            let a = handguard.vertices[usize::from(triangle[0])];
            let b = handguard.vertices[usize::from(triangle[1])];
            let c = handguard.vertices[usize::from(triangle[2])];
            let center = (Vector3::from_array(a.position)
                + Vector3::from_array(b.position)
                + Vector3::from_array(c.position))
                / 3.0;
            let normal = (Vector3::from_array(a.normal)
                + Vector3::from_array(b.normal)
                + Vector3::from_array(c.normal))
            .normalize();
            if normal.dot(Vector3::X) > 0.99
                && (center.x - 0.021).abs() < 0.0001
                && center.y.abs() < 0.0035
                && (center.z + 0.130).abs() < 0.015
            {
                slot_face_triangles += 1;
            }
            if normal.dot(Vector3::Y) > 0.99
                && (center.y - 0.021).abs() < 0.0001
                && center.z < -0.20
                && center.z > -0.30
            {
                solid_face_triangles += 1;
            }
        }
        assert_eq!(
            slot_face_triangles, 0,
            "source Dv() slot must be a real opening"
        );
        assert!(
            solid_face_triangles > 0,
            "the source solid face remains intact"
        );

        let mut ctx = GenerationContext::seeded(1000, Quality::Low);
        let model = build(&mut ctx);
        assert!(
            model
                .parts
                .iter()
                .any(|part| part.shape == Primitive::CustomI),
            "the full indexed handguard is merged into the source rail draw"
        );
    }

    #[test]
    fn persistent_pac9_bolt_tracks_source_62mm_and_ejection_cover_is_in_anodized_mesh() {
        let world = Matrix4x4::from_translation(Vector3::new(1.0, 2.0, 3.0));
        let mut seated = Scene::default();
        let mut recoiled = Scene::default();
        draw_bolt(&mut seated, world, 0.0);
        draw_bolt(&mut recoiled, world, BOLT_TRAVEL);
        let cylinders = Primitive::Cylinder.index();
        assert_eq!(seated.instances[cylinders].len(), 4);
        assert_eq!(recoiled.instances[cylinders].len(), 4);
        let home = Matrix4x4::from_cols_array_2d(&seated.instances[cylinders][3].model)
            .w_axis
            .truncate();
        let open = Matrix4x4::from_cols_array_2d(&recoiled.instances[cylinders][3].model)
            .w_axis
            .truncate();
        assert!((home - (Vector3::new(1.0, 2.0, 3.0) + BOLT_HANDLE)).length() < 1e-6);
        assert!(((open - home).z - BOLT_TRAVEL).abs() < 1e-6);
        assert_eq!(
            seated.instances[Primitive::Box.index()].len(),
            6,
            "five source carrier ribs and one forward charging lug remain attached to the bolt"
        );
        let static_asset = generate(
            &WeaponGenerator {
                kind: WeaponKind::Smg,
            },
            1000,
            Quality::Low,
        );
        let receiver = static_asset
            .parts
            .iter()
            .find(|part| part.shape == Primitive::CustomF)
            .expect("source receiver and ejection-cover mesh");
        assert_eq!(receiver.surface, mat::METAL_FINISH);
        assert_eq!(receiver.color.0, mat::ANODIZED_TINT.0);
        let mesh = super::super::pac9_mesh::receiver();
        assert!(
            mesh.vertices.iter().any(|vertex| {
                vertex.position[0] > 0.014
                    && vertex.position[0] < 0.024
                    && vertex.position[1] > -0.008
                    && vertex.position[1] < 0.016
                    && vertex.position[2] > -0.040
                    && vertex.position[2] < -0.012
            }),
            "source rounded ejection cover must be part of the anodized receiver mesh"
        );
    }

    #[test]
    fn pac9_source_anchors_and_quality_budget_are_stable() {
        let generated = generate(
            &WeaponGenerator {
                kind: WeaponKind::Smg,
            },
            1000,
            Quality::Low,
        );
        let repeated = generate(
            &WeaponGenerator {
                kind: WeaponKind::Smg,
            },
            1000,
            Quality::Low,
        );
        let detailed = generate(
            &WeaponGenerator {
                kind: WeaponKind::Smg,
            },
            1000,
            Quality::High,
        );
        assert_eq!(generated.len(), repeated.len());
        assert!((85..350).contains(&generated.len()));
        assert_eq!(generated.parts[0].shape, Primitive::CustomF);
        assert_eq!(generated.parts[0].transform, Matrix4x4::IDENTITY);
        assert!(super::super::pac9_mesh::receiver().vertices.len() > 450);
        assert!(
            generated
                .parts
                .iter()
                .any(|part| part.shape == Primitive::CustomG)
        );
        assert!(
            generated
                .parts
                .iter()
                .any(|part| part.shape == Primitive::CustomF)
        );
        assert!(
            super::super::pac9_mesh::receiver()
                .vertices
                .iter()
                .any(|vertex| {
                    (vertex.position[2] - 0.2905).abs() < 0.001
                        && (vertex.position[1].abs() - 0.0148).abs() < 0.001
                }),
            "source anodized stock tube must be merged into the receiver mesh"
        );
        assert!(detailed.len() > generated.len());
        assert_eq!(WeaponGenerator::muzzle_z(WeaponKind::Smg), MUZZLE_Z);
        assert_eq!(
            super::super::pac9_hologram::LENS_LOCAL,
            Vector3::new(0.0, super::super::pac9_optic::SIGHT_Y, -0.031)
        );
        assert!(
            !generated.parts.iter().any(|part| {
                let center = part.transform.w_axis.truncate();
                part.shape == Primitive::Sphere
                    && (center.y - super::super::pac9_optic::SIGHT_Y).abs() < 0.001
                    && (center.z + 0.031).abs() < 0.001
            }),
            "holographic aiming pip must be in SurfaceGui, not an opaque sphere"
        );
        assert!(
            generated
                .parts
                .iter()
                .any(|part| part.shape == Primitive::CustomH)
        );
        assert!(
            generated
                .parts
                .iter()
                .any(|part| part.shape == Primitive::CustomI)
        );
        assert!(
            (super::super::pac9_hardware::rail()
                .vertices
                .iter()
                .map(|v| v.position[1])
                .fold(0.0f32, f32::max)
                - RAIL_Y)
                .abs()
                < 0.00001
        );
        assert!(
            generated
                .parts
                .iter()
                .all(|part| part.transform.is_finite())
        );
        assert!(
            generated
                .parts
                .iter()
                .all(|part| part.transform.w_axis.is_finite())
        );
    }
}
