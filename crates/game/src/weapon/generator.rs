//! Procedural weapon receivers, barrels, optics and furniture generated from class specs.
use super::spec::WeaponKind;
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub struct WeaponGenerator {
    pub kind: WeaponKind,
}

impl WeaponGenerator {
    pub const fn muzzle_z(kind: WeaponKind) -> f32 {
        match kind {
            WeaponKind::Smg => super::pac9_geometry::MUZZLE_Z,
            WeaponKind::Rifle => -0.76,
            WeaponKind::Shotgun => -0.80,
            WeaponKind::Dmr => -0.94,
            WeaponKind::Sniper => -1.16,
        }
    }
}

impl GenerateAsset for WeaponGenerator {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        if self.kind == WeaponKind::Smg {
            return super::pac9_geometry::build(ctx);
        }
        let mut model = GeneratedAsset::default();
        let length = -Self::muzzle_z(self.kind);
        let receiver = Color::rgb(0.060, 0.071, 0.078);
        let blued = Color::rgb(0.028, 0.035, 0.041);
        let polymer = Color::rgb(0.105, 0.116, 0.119);
        let metal = Color::rgb(0.19, 0.21, 0.21);
        let tan = Color::rgb(0.37, 0.29, 0.19);
        let brass = Color::rgb(0.68, 0.48, 0.22);
        let optic_glass = Color::rgb(0.10, 0.19, 0.22);
        let is_smg = self.kind == WeaponKind::Smg;
        let is_shotgun = self.kind == WeaponKind::Shotgun;
        let scoped = matches!(self.kind, WeaponKind::Dmr | WeaponKind::Sniper);
        let long = matches!(self.kind, WeaponKind::Dmr | WeaponKind::Sniper);
        let body_len = if is_smg {
            0.39
        } else if is_shotgun {
            0.43
        } else {
            0.50
        };
        model.box_at(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(0.064, 0.075, body_len),
            receiver,
        );
        model.box_at(
            Vector3::new(0.0, 0.042, -0.095),
            Vector3::new(0.052, 0.020, body_len * 0.63),
            blued,
        );
        // Match the post-dm() PAC-9 grip datum and squeezed dimensions. The
        // shared right glove is not moved or rescaled for the optional classes.
        model.add_surface(
            Primitive::CustomL,
            Vector3::new(0.0, -0.104, 0.073),
            Vector3::new(0.02838, 0.108, 0.068),
            Quaternion::from_rotation_x(-0.16),
            super::pac9_materials::POLYMER,
            super::pac9_materials::POLYMER_FINISH,
        );
        // A narrow cylindrical buffer tube, not the oversized rectangular
        // block that previously swallowed the receiver/stock silhouette.
        model.add(
            Primitive::Cylinder,
            Vector3::new(0.0, -0.065, 0.16),
            Vector3::new(0.027, 0.17, 0.027),
            Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
            blued,
        );
        model.box_at(
            Vector3::new(0.0, -0.11, -0.03),
            Vector3::new(0.056, 0.15, 0.075),
            polymer,
        );
        let barrel_start = -body_len * 0.4;
        let barrel_end = -length;
        let barrel_diameter = match self.kind {
            WeaponKind::Shotgun => 0.030,
            WeaponKind::Sniper => 0.026,
            WeaponKind::Dmr => 0.024,
            _ => 0.022,
        };
        model.add(
            Primitive::Cylinder,
            Vector3::new(0.0, 0.0, (barrel_start + barrel_end) * 0.5),
            Vector3::new(barrel_diameter, barrel_start - barrel_end, barrel_diameter),
            Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
            blued,
        );
        model.add(
            Primitive::Cylinder,
            Vector3::new(0.0, 0.0, barrel_end + 0.018),
            Vector3::new(
                if self.kind == WeaponKind::Sniper {
                    0.040
                } else {
                    0.032
                },
                0.055,
                if self.kind == WeaponKind::Sniper {
                    0.040
                } else {
                    0.032
                },
            ),
            Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
            metal,
        );
        for side in [-1.0_f32, 1.0] {
            model.box_at(
                Vector3::new(side * barrel_diameter * 0.55, 0.0, barrel_end + 0.018),
                Vector3::new(0.008, 0.018, 0.024),
                blued,
            );
        }
        // Every class meets the shared support glove at the source PAC-9
        // fore-end datum (-0.236m). Longer rifles extend the forend forward,
        // rather than pushing the arm deeper into perspective.
        let hand_length = (length - 0.236).clamp(0.10, 1.0);
        model.box_at(
            Vector3::new(0.0, 0.014, barrel_end + hand_length * 0.5),
            Vector3::new(
                if is_shotgun {
                    0.060
                } else if self.kind == WeaponKind::Sniper {
                    0.062
                } else {
                    0.058
                },
                0.060,
                hand_length,
            ),
            if matches!(self.kind, WeaponKind::Sniper | WeaponKind::Shotgun) {
                tan
            } else {
                polymer
            },
        );
        if is_shotgun {
            model.add(
                Primitive::Cylinder,
                Vector3::new(0.0, -0.052, -0.45),
                Vector3::new(0.022, 0.48, 0.022),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                blued,
            );
            model.box_at(
                Vector3::new(0.0, -0.052, -0.42),
                Vector3::new(0.060, 0.060, 0.22),
                tan,
            );
            for i in 0..8 {
                model.box_at(
                    Vector3::new(0.0, -0.018, -0.51 + i as f32 * 0.025),
                    Vector3::new(0.063, 0.006, 0.009),
                    receiver,
                );
            }
            // Loading/ejection port and front bead make the pump action legible.
            model.box_at(
                Vector3::new(0.034, 0.015, -0.055),
                Vector3::new(0.006, 0.028, 0.095),
                blued,
            );
            model.add(
                Primitive::Sphere,
                Vector3::new(0.0, 0.043, barrel_end + 0.10),
                Vector3::splat(0.008),
                Quaternion::IDENTITY,
                brass,
            );
        } else if !is_smg {
            let mag_size = if long {
                Vector3::new(0.032, 0.145, 0.068)
            } else {
                Vector3::new(0.032, 0.185, 0.064)
            };
            model.box_at(Vector3::new(0.0, -0.14, -0.066), mag_size, blued);
            model.box_at(
                Vector3::new(0.0, -0.215, -0.065),
                Vector3::new(0.036, 0.012, 0.068),
                metal,
            );
        }
        let stock = if is_smg {
            0.23
        } else if is_shotgun {
            0.36
        } else {
            0.40
        };
        model.box_at(
            Vector3::new(0.0, -0.055, stock * 0.65),
            Vector3::new(0.060, 0.074, stock),
            if long { tan } else { polymer },
        );
        if !is_smg {
            model.box_at(
                Vector3::new(0.0, -0.055, stock + 0.025),
                Vector3::new(0.066, 0.090, 0.025),
                blued,
            );
            for side in [-1.0_f32, 1.0] {
                model.box_at(
                    Vector3::new(side * 0.031, -0.052, stock * 0.55),
                    Vector3::new(0.004, 0.028, stock * 0.48),
                    receiver,
                );
            }
        }
        model.box_at(
            Vector3::new(0.0, 0.09, 0.04),
            Vector3::new(0.062, 0.015, 0.07),
            metal,
        );
        let rail_segments = if ctx.quality == Quality::Low { 5 } else { 16 };
        for i in 0..rail_segments {
            let t = i as f32 / (rail_segments - 1) as f32;
            model.box_at(
                Vector3::new(0.0, 0.073, -0.10 - t * (length - 0.15)),
                Vector3::new(0.050, 0.009, 0.008),
                metal,
            );
        }
        if scoped {
            let optic_length = if self.kind == WeaponKind::Sniper {
                0.29
            } else {
                0.20
            };
            let optic_diameter = if self.kind == WeaponKind::Sniper {
                0.058
            } else {
                0.052
            };
            let optic_pos = Vector3::new(0.0, 0.125, -0.075);
            model.add(
                Primitive::Cylinder,
                optic_pos,
                Vector3::new(optic_diameter, optic_length, optic_diameter),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                receiver,
            );
            for dz in [-optic_length * 0.5, optic_length * 0.5] {
                model.add(
                    Primitive::Cylinder,
                    optic_pos + Vector3::new(0.0, 0.0, dz),
                    Vector3::new(optic_diameter + 0.012, 0.026, optic_diameter + 0.012),
                    Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                    blued,
                );
            }
            for dz in [-optic_length * 0.52, optic_length * 0.52] {
                model.add_surface(
                    Primitive::Cylinder,
                    optic_pos + Vector3::new(0.0, 0.0, dz),
                    Vector3::new(optic_diameter * 0.88, 0.006, optic_diameter * 0.88),
                    Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                    optic_glass,
                    Surface::OPTIC,
                );
            }
            model.emissive(
                Primitive::Box,
                optic_pos + Vector3::new(0.0, 0.0, -optic_length * 0.54),
                Vector3::new(0.018, 0.018, 0.004),
                Color::rgb(0.3, 0.02, 0.01),
                0.35,
            );
            for dz in [-optic_length * 0.30, optic_length * 0.30] {
                model.add(
                    Primitive::Cylinder,
                    optic_pos + Vector3::new(0.0, -0.043, dz),
                    Vector3::new(0.064, 0.018, 0.064),
                    Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                    metal,
                );
            }
            model.box_at(
                Vector3::new(0.0, 0.083, -0.075),
                Vector3::new(0.038, 0.055, 0.19),
                blued,
            );
            model.add(
                Primitive::Cylinder,
                optic_pos + Vector3::new(0.0, 0.045, 0.0),
                Vector3::new(0.025, 0.028, 0.025),
                Quaternion::IDENTITY,
                metal,
            );
            model.add(
                Primitive::Cylinder,
                optic_pos + Vector3::new(0.042, 0.0, 0.0),
                Vector3::new(0.020, 0.026, 0.020),
                Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                metal,
            );
        } else {
            model.box_at(
                Vector3::new(0.0, 0.091, 0.12),
                Vector3::new(0.058, 0.092, 0.04),
                metal,
            );
            model.emissive(
                Primitive::Box,
                Vector3::new(0.0, 0.102, 0.096),
                Vector3::new(0.013, 0.013, 0.007),
                brass,
                0.3,
            );
        }
        if self.kind == WeaponKind::Rifle {
            model.box_at(
                Vector3::new(0.034, 0.010, -0.065),
                Vector3::new(0.006, 0.026, 0.095),
                blued,
            );
            model.add(
                Primitive::Cylinder,
                Vector3::new(0.0, 0.043, barrel_end + 0.11),
                Vector3::new(0.006, 0.018, 0.006),
                Quaternion::IDENTITY,
                brass,
            );
        }
        if self.kind == WeaponKind::Dmr {
            for side in [-1.0_f32, 1.0] {
                model.beam(
                    Vector3::new(side * 0.035, -0.025, -0.70),
                    Vector3::new(side * 0.105, -0.34, -0.82),
                    0.012,
                    blued,
                );
                model.box_at(
                    Vector3::new(side * 0.105, -0.35, -0.82),
                    Vector3::new(0.035, 0.018, 0.065),
                    metal,
                );
            }
        }
        if self.kind == WeaponKind::Sniper {
            // Bolt handle on the receiver's right side.
            model.beam(
                Vector3::new(0.034, 0.018, 0.045),
                Vector3::new(0.074, -0.018, 0.045),
                0.009,
                metal,
            );
            model.add(
                Primitive::Sphere,
                Vector3::new(0.078, -0.020, 0.045),
                Vector3::splat(0.018),
                Quaternion::IDENTITY,
                blued,
            );
            model.box_at(
                Vector3::new(-0.039, 0.01, 0.09),
                Vector3::new(0.10, 0.013, 0.095),
                metal,
            );
            for side in [-1.0_f32, 1.0] {
                model.beam(
                    Vector3::new(side * 0.055, -0.015, -0.84),
                    Vector3::new(side * 0.125, -0.36, -0.97),
                    0.014,
                    blued,
                );
                model.box_at(
                    Vector3::new(side * 0.125, -0.37, -0.97),
                    Vector3::new(0.034, 0.018, 0.075),
                    metal,
                );
            }
        }
        if ctx.quality != Quality::Low {
            let count = (ctx.quality.detail() * 8) as usize;
            for _ in 0..count {
                let z = ctx.f32(-0.16, 0.13);
                let y = ctx.f32(-0.04, 0.04);
                let side = if ctx.chance(0.5) { -1.0 } else { 1.0 };
                model.box_at(
                    Vector3::new(side * 0.034, y, z),
                    Vector3::new(0.002, 0.002, ctx.f32(0.003, 0.014)),
                    if ctx.chance(0.4) { brass } else { metal },
                );
            }
        }
        for part in &mut model.parts {
            part.surface = if part.shape == Primitive::CustomL {
                super::pac9_materials::POLYMER_FINISH
            } else if part.color.0[0] < 0.10 {
                Surface::STEEL
            } else {
                Surface::PAINTED_METAL
            };
        }
        super::detail::finish(&mut model, self.kind, length, ctx);
        model
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::assets::pcg::generate;
    #[test]
    fn each_class_generates_reusable_geometry() {
        for kind in WeaponKind::ALL {
            let first = generate(&WeaponGenerator { kind }, 42, Quality::Medium);
            let again = generate(&WeaponGenerator { kind }, 42, Quality::Medium);
            assert!(first.len() >= 25);
            assert_eq!(first.parts[0].transform, again.parts[0].transform);
        }
    }
    #[test]
    fn all_five_grips_share_the_source_pac9_hand_contact_and_polymer_finish() {
        for kind in WeaponKind::ALL {
            let model = generate(&WeaponGenerator { kind }, 42, Quality::Low);
            let grip = model
                .parts
                .iter()
                .find(|part| part.shape == Primitive::CustomL)
                .expect("every firearm has one shared anatomical pistol grip");
            let (scale, rotation, center) = grip.transform.to_scale_rotation_translation();
            assert!(
                (center - Vector3::new(0.0, -0.104, 0.073)).length() < 1e-6,
                "{kind:?}"
            );
            assert!(
                (scale - Vector3::new(0.02838, 0.108, 0.068)).length() < 1e-6,
                "{kind:?}"
            );
            assert!(
                (rotation * Vector3::Y - Quaternion::from_rotation_x(-0.16) * Vector3::Y).length()
                    < 1e-6
            );
            assert_eq!(grip.surface, super::super::pac9_materials::POLYMER_FINISH);
        }
    }

    #[test]
    fn every_non_pac9_forend_reaches_the_shared_support_hand_datum() {
        for kind in [
            WeaponKind::Rifle,
            WeaponKind::Shotgun,
            WeaponKind::Dmr,
            WeaponKind::Sniper,
        ] {
            let model = generate(&WeaponGenerator { kind }, 42, Quality::Low);
            let length = -WeaponGenerator::muzzle_z(kind);
            let hand_length = (length - 0.236).clamp(0.10, 1.0);
            let expected_z = -length + hand_length * 0.5;
            assert!(
                model.parts.iter().any(|part| {
                    if part.shape != Primitive::Box {
                        return false;
                    }
                    let (size, _, center) = part.transform.to_scale_rotation_translation();
                    (center.z - expected_z).abs() < 1e-6 && (size.z - hand_length).abs() < 1e-6
                }),
                "{kind:?} forend must end at z=-0.236m"
            );
        }
    }
}
