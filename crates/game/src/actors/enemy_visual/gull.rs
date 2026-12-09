//! Source-sized Gull quadrotor chassis, gimbal and four motor/rotor mounts.
use engine::{
    assets::pcg::{GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub(crate) const ROTOR_X: f32 = 0.33;
pub(crate) const ROTOR_Z: f32 = 0.30;
pub(crate) const ROTOR_Y: f32 = 0.035;
pub(crate) const GIMBAL_POSITION: Vector3 = Vector3::new(0.0, -0.095, 0.275);
pub(crate) const GUN_BASE: Vector3 = Vector3::new(0.0, -0.085, -0.10);
pub(crate) const MUZZLE: Vector3 = Vector3::new(0.0, -0.032, 0.27);
pub(crate) const OPTIC: Vector3 = Vector3::new(0.0, 0.0, 0.128);
pub(crate) const ROTOR_RING_RADIUS: f32 = 0.196;
pub(crate) const ROTOR_BLADE_LENGTH: f32 = 0.158;
pub(crate) const ROTOR_BLADE_OFFSET: f32 = 0.088;

/// A pair of opposed blades shares the source Gull's four rotor shafts.
pub(crate) fn blade_pose(sign: f32, phase: f32) -> (Vector3, Quaternion) {
    let rotation = Quaternion::from_rotation_y(phase);
    (
        rotation * Vector3::new(sign * ROTOR_BLADE_OFFSET, 0.0, 0.0),
        rotation * Quaternion::from_rotation_x(sign * 0.22),
    )
}

/// The browser Gull body follows flight while the optic pans and tilts
/// independently toward the last confirmed target or a patrol bearing.
pub(crate) fn model_and_gimbal_rotation(
    velocity: Vector3,
    acceleration: Vector3,
    facing: Vector3,
    position: Vector3,
    target: Vector3,
    tracking: bool,
) -> (Quaternion, Quaternion) {
    let planar = Vector3::new(velocity.x, 0.0, velocity.z);
    let desired = if !tracking && planar.length_squared() > 0.25 {
        planar
    } else {
        Vector3::new(facing.x, 0.0, facing.z)
    };
    let yaw = if desired.length_squared() > 1e-5 {
        desired.x.atan2(desired.z)
    } else {
        0.0
    };
    let heading = Quaternion::from_rotation_y(yaw);
    let travel = heading.inverse() * velocity;
    let bank = (-(heading.inverse() * acceleration).x * 0.045).clamp(-0.45, 0.45);
    let pitch = (travel.z * 0.032 - travel.y * 0.018).clamp(-0.27, 0.27);
    let hull = heading * Quaternion::from_rotation_z(bank) * Quaternion::from_rotation_x(pitch);
    let eye = position + hull * GIMBAL_POSITION;
    let toward = hull.inverse() * (target - eye);
    let pan = toward.x.atan2(toward.z).clamp(-1.4, 1.4);
    let tilt = (-toward.y).atan2(toward.x.hypot(toward.z)).clamp(-0.5, 1.5);
    (
        hull,
        hull * Quaternion::from_rotation_y(pan) * Quaternion::from_rotation_x(tilt),
    )
}

const ARMOR: Color = Color::rgb(0.69, 0.72, 0.74);
const PALE: Color = Color::rgb(0.82, 0.85, 0.86);
const DARK: Color = Color::rgb(0.08, 0.10, 0.11);
const STEEL: Color = Color::rgb(0.26, 0.30, 0.32);
const ORANGE: Color = Color::rgb(0.89, 0.36, 0.13);
pub(crate) const LENS: Color = Color::rgb(0.97, 0.69, 0.14);

fn member(asset: &mut GeneratedAsset, from: Vector3, to: Vector3, diameter: f32, color: Color) {
    let difference = to - from;
    let length = difference.length();
    if length > 1e-5 {
        asset.add_surface(
            Primitive::Cylinder,
            (from + to) * 0.5,
            Vector3::new(diameter, length, diameter),
            Quaternion::from_rotation_arc(Vector3::Y, difference / length),
            color,
            Surface::STEEL,
        );
    }
}

pub(super) fn build(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    // Browser Gull uses central ellipsoid half-axes (.118,.074,.27), not a wide gunship.
    asset.add_surface(
        Primitive::Sphere,
        Vector3::new(0.0, 0.02, 0.0),
        Vector3::new(0.236, 0.148, 0.54),
        Quaternion::IDENTITY,
        ARMOR,
        Surface::PAINTED_METAL,
    );
    asset.material_box(
        Vector3::new(0.0, -0.042, -0.005),
        Vector3::new(0.35, 0.072, 0.38),
        STEEL,
        Surface::STEEL,
    );
    asset.material_box(
        Vector3::new(0.0, 0.085, -0.015),
        Vector3::new(0.20, 0.017, 0.39),
        PALE,
        Surface::PAINTED_METAL,
    );
    asset.material_box(
        Vector3::new(0.0, -0.007, 0.30),
        Vector3::new(0.20, 0.085, 0.11),
        ARMOR,
        Surface::PAINTED_METAL,
    );
    for side in [-1.0, 1.0] {
        asset.material_box(
            Vector3::new(side * 0.11, -0.03, 0.065),
            Vector3::new(0.028, 0.042, 0.25),
            DARK,
            Surface::STEEL,
        );
        asset.emissive(
            Primitive::Sphere,
            Vector3::new(side * 0.072, -0.014, 0.312),
            Vector3::splat(0.027),
            ORANGE,
            0.7,
        );
    }
    // Source front-lower gimbal axis and optic ball are independent of the hull.
    member(
        asset,
        GIMBAL_POSITION,
        Vector3::new(0.0, -0.072, 0.0),
        0.055,
        STEEL,
    );
    // The ventral mount is fixed. The barrel follows the actor's aiming pose.
    asset.material_box(
        Vector3::new(0.0, -0.092, -0.075),
        Vector3::new(0.13, 0.067, 0.24),
        DARK,
        Surface::STEEL,
    );
    // True quadrotor layout: four mounts instead of two oversized flying discs.
    for side in [-1.0, 1.0] {
        for fore in [-1.0, 1.0] {
            let motor = Vector3::new(side * ROTOR_X, ROTOR_Y, fore * ROTOR_Z);
            member(
                asset,
                Vector3::new(side * 0.075, -0.006, fore * 0.13),
                motor,
                0.040,
                STEEL,
            );
            asset.add_surface(
                Primitive::Cylinder,
                motor,
                Vector3::new(0.12, 0.080, 0.12),
                Quaternion::IDENTITY,
                DARK,
                Surface::STEEL,
            );
            asset.material_cylinder(
                motor + Vector3::Y * 0.050,
                0.075,
                0.022,
                ARMOR,
                Surface::PAINTED_METAL,
            );
            asset.material_cylinder(
                motor + Vector3::Y * 0.074,
                0.036,
                0.021,
                STEEL,
                Surface::STEEL,
            );
            asset.material_cylinder(
                motor - Vector3::Y * 0.045,
                0.035,
                0.035,
                STEEL,
                Surface::STEEL,
            );
            // The browser uses an open toroidal guard (radius .196), not an
            // opaque disc that masks the moving blades. Eight cheap segments
            // approximate the ring in the fast debug PCG quality tier.
            for segment in 0..8 {
                let angle = (segment as f32 + 0.5) * std::f32::consts::TAU / 8.0;
                let center = motor
                    + Vector3::new(
                        angle.cos() * ROTOR_RING_RADIUS,
                        0.036,
                        angle.sin() * ROTOR_RING_RADIUS,
                    );
                asset.add_surface(
                    Primitive::Box,
                    center,
                    Vector3::new(0.150, 0.012, 0.012),
                    Quaternion::from_rotation_y(-angle - std::f32::consts::FRAC_PI_2),
                    DARK,
                    Surface::PAINTED_METAL,
                );
            }
        }
    }
    asset.emissive(
        Primitive::Sphere,
        Vector3::new(0.0, 0.102, -0.24),
        Vector3::splat(0.031),
        ORANGE,
        1.1,
    );
    if ctx.quality != Quality::Low {
        for side in [-1.0, 1.0] {
            for z in [-0.19, -0.08, 0.025, 0.13] {
                asset.material_box(
                    Vector3::new(side * 0.118, 0.0, z),
                    Vector3::new(0.006, 0.032, 0.028),
                    DARK,
                    Surface::STEEL,
                );
            }
            for z in [-0.19, 0.13] {
                asset.material_cylinder(
                    Vector3::new(side * 0.10, 0.092, z),
                    0.009,
                    0.007,
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
        for fore in [-1.0, 1.0] {
            for side in [-1.0, 1.0] {
                member(
                    asset,
                    Vector3::new(side * 0.10, -0.035, fore * 0.18),
                    Vector3::new(side * ROTOR_X, -0.03, fore * ROTOR_Z),
                    0.012,
                    STEEL,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    use crate::actors::{enemies::EnemyKind, enemy_visual::EnemyVisual};

    #[test]
    fn hull_tracks_flight_while_gimbal_tracks_independent_target() {
        let pos = Vector3::new(10.0, 6.0, 5.0);
        let (hull, aiming) = model_and_gimbal_rotation(
            Vector3::new(4.0, 0.0, 0.0),
            Vector3::Z * 3.0,
            Vector3::Z,
            pos,
            pos + Vector3::new(0.0, -2.0, 12.0),
            false,
        );
        assert!((hull * Vector3::Z).with_y(0.0).normalize().x > 0.999);
        assert!((hull * Vector3::Y).z.abs() > 0.07);
        assert!(aiming.is_finite());
        assert!((aiming * Vector3::Z).z > 0.0);
        let (standing, look) = model_and_gimbal_rotation(
            Vector3::ZERO,
            Vector3::ZERO,
            Vector3::Z,
            pos,
            pos + Vector3::new(6.0, 0.0, 6.0),
            false,
        );
        assert!((standing * Vector3::Z).distance(Vector3::Z) < 1e-5);
        assert!((look * Vector3::Z).x > 0.2);
    }

    #[test]
    fn source_gull_rotor_guard_is_open_and_blades_are_opposed() {
        let low = generate(
            &EnemyVisual {
                kind: EnemyKind::Gull,
            },
            1307,
            Quality::Low,
        );
        let guard_y = ROTOR_Y + 0.036;
        let guards = low
            .parts
            .iter()
            .filter(|part| {
                let center = part.transform.w_axis.truncate();
                (center.y - guard_y).abs() < 1e-5
                    && part.shape == Primitive::Box
                    && part.surface == Surface::PAINTED_METAL
                    && (center.x.abs() - ROTOR_X).abs() < 0.23
            })
            .count();
        assert!(
            guards >= 32,
            "four guards must each contain eight segments: {guards}"
        );
        let (one, first) = blade_pose(1.0, 0.6);
        let (other, second) = blade_pose(-1.0, 0.6);
        assert!((one + other).length() < 1e-5);
        assert!((one.length() - ROTOR_BLADE_OFFSET).abs() < 1e-6);
        assert!(first.is_finite() && second.is_finite());
    }

    #[test]
    fn source_gull_uses_four_rotors_at_authored_coordinates() {
        let low = generate(
            &EnemyVisual {
                kind: EnemyKind::Gull,
            },
            1307,
            Quality::Low,
        );
        let high = generate(
            &EnemyVisual {
                kind: EnemyKind::Gull,
            },
            1307,
            Quality::High,
        );
        assert!(low.len() > 35 && low.len() < 90);
        assert!(high.len() > low.len());
        for side in [-1.0, 1.0] {
            for fore in [-1.0, 1.0] {
                let center = Vector3::new(side * ROTOR_X, ROTOR_Y, fore * ROTOR_Z);
                assert!(low.parts.iter().any(|part| {
                    part.shape == Primitive::Cylinder
                        && part.transform.w_axis.truncate().distance(center) < 1e-6
                }));
            }
        }
        assert!(low.parts.iter().all(|part| part.transform.is_finite()));
    }
}
