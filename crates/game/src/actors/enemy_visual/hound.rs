//! Source-proportioned four-legged Hound: narrow armored chassis and articulated stance.
use engine::{
    assets::pcg::{GeneratedAsset, GenerationContext, Quality},
    math::{Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

pub(crate) const HIP_X: f32 = 0.165;
pub(crate) const HIP_Z: f32 = 0.40;
pub(crate) const FOOT_X: f32 = 0.275;
pub(crate) const STAND_Y: f32 = 0.72;
pub(crate) const FRONT_FOOT_Z: f32 = 0.37;
pub(crate) const REAR_FOOT_Z: f32 = -0.42;
pub(crate) const THIGH_LENGTH: f32 = 0.40;
pub(crate) const SHIN_LENGTH: f32 = 0.42;
pub(crate) const TURRET_ORIGIN: Vector3 = Vector3::new(0.0, STAND_Y + 0.152, -0.03);
pub(crate) const MUZZLE: Vector3 = Vector3::new(0.0, 0.095, 0.45);
pub(crate) const OPTIC: Vector3 = Vector3::new(0.0, STAND_Y + 0.196, 0.7445);
pub(crate) const LEGS: [(f32, f32); 4] = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
const PAIRS: [[usize; 2]; 2] = [[0, 3], [1, 2]];

fn resting_ankle(side: f32, fore: f32) -> Vector3 {
    let z = if fore > 0.0 {
        FRONT_FOOT_Z
    } else {
        REAR_FOOT_Z
    };
    Vector3::new(side * FOOT_X, 0.047, z)
}

#[derive(Clone)]
struct Swing {
    pair: usize,
    elapsed: f32,
    duration: f32,
    lift: f32,
    from: [Vector3; 2],
    goal: [Vector3; 2],
}

/// World-space foot anchors. One diagonal pair swings while the other stays planted.
#[derive(Clone)]
pub(crate) struct Gait {
    pub feet: [Vector3; 4],
    swing: Option<Swing>,
    last_pair: usize,
}

impl Gait {
    pub fn new(pos: Vector3, phase: f32) -> Self {
        let yaw = phase.cos().atan2(phase.sin());
        Self {
            feet: Self::stance(pos, yaw),
            swing: None,
            last_pair: 1,
        }
    }

    fn stance(pos: Vector3, yaw: f32) -> [Vector3; 4] {
        let facing = Quaternion::from_rotation_y(yaw);
        LEGS.map(|(side, fore)| pos + facing * resting_ankle(side, fore))
    }

    pub fn advance(
        &mut self,
        pos: Vector3,
        facing: Vector3,
        velocity: Vector3,
        dt: f32,
    ) -> Option<Vector3> {
        if let Some(swing) = &mut self.swing {
            swing.elapsed += dt;
            let t = (swing.elapsed / swing.duration).min(1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            for (i, foot) in PAIRS[swing.pair].into_iter().enumerate() {
                self.feet[foot] = swing.from[i].lerp(swing.goal[i], ease)
                    + Vector3::Y * (std::f32::consts::PI * t).sin() * swing.lift;
            }
            if t < 1.0 {
                return None;
            }
            self.last_pair = swing.pair;
            self.swing = None;
            return Some(self.feet[PAIRS[self.last_pair][0]]);
        }

        let yaw = facing.x.atan2(facing.z);
        let rest = Self::stance(pos, yaw);
        let speed = velocity.length();
        if self.feet[0].distance_squared(rest[0]) > 2.25 {
            self.feet = rest;
            return None;
        }
        let duration = (0.27 - speed * 0.026).clamp(0.14, 0.27);
        let predicted = Self::stance(pos + velocity * duration * 0.65, yaw);
        let error = PAIRS.map(|pair| {
            pair.into_iter()
                .map(|foot| self.feet[foot].distance(predicted[foot]))
                .fold(0.0_f32, f32::max)
        });
        let next = 1 - self.last_pair;
        let pair = if error[next] * 1.25 >= error[self.last_pair] {
            next
        } else {
            self.last_pair
        };
        let threshold = if speed > 0.15 { 0.09 } else { 0.10 };
        if error[pair] > threshold {
            self.swing = Some(Swing {
                pair,
                elapsed: 0.0,
                duration,
                lift: 0.065 + (speed * 0.02).min(0.09),
                from: PAIRS[pair].map(|foot| self.feet[foot]),
                goal: PAIRS[pair].map(|foot| predicted[foot]),
            });
        }
        None
    }
}

/// Rotate the original Hound chassis toward its awareness bearing, while the
/// weapon turret independently aims toward an already remembered target.
pub(crate) fn body_and_turret_pose(
    facing: Vector3,
    position: Vector3,
    target: Vector3,
) -> (Quaternion, Quaternion) {
    let yaw = if facing.x * facing.x + facing.z * facing.z > 1e-5 {
        facing.x.atan2(facing.z)
    } else {
        0.0
    };
    let body = Quaternion::from_rotation_y(yaw);
    let to_target = body.inverse() * (target - (position + body * TURRET_ORIGIN));
    let traverse = to_target.x.atan2(to_target.z).clamp(-1.2, 1.2);
    let elevation = (-to_target.y)
        .atan2(to_target.x.hypot(to_target.z))
        .clamp(-0.6, 0.5);
    (
        body,
        body * Quaternion::from_rotation_y(traverse) * Quaternion::from_rotation_x(elevation),
    )
}
pub(crate) const ABDUCT_LENGTH: f32 = 0.075;

/// Actor-local source-like IK anchors for a foot's two-link articulated limb.
/// The lateral abductor is independent of the thigh and shin.
#[cfg(test)]
fn leg_chain(side: f32, fore: f32, stride: f32, lift: f32) -> [Vector3; 4] {
    leg_chain_to(
        side,
        fore,
        resting_ankle(side, fore) + Vector3::new(0.0, lift, stride),
    )
}

pub(crate) fn leg_chain_to(side: f32, fore: f32, ankle: Vector3) -> [Vector3; 4] {
    let hip = Vector3::new(side * HIP_X, STAND_Y - 0.01, fore * HIP_Z);
    let pivot = hip + Vector3::X * side * ABDUCT_LENGTH;
    let offset = ankle - pivot;
    let direction = offset.try_normalize().unwrap_or(Vector3::NEG_Y);
    let distance = offset
        .length()
        .clamp(0.021, THIGH_LENGTH + SHIN_LENGTH - 0.0001);
    let ankle = pivot + direction * distance;
    let along = (THIGH_LENGTH * THIGH_LENGTH - SHIN_LENGTH * SHIN_LENGTH + distance * distance)
        / (2.0 * distance);
    let bend = (THIGH_LENGTH * THIGH_LENGTH - along * along)
        .max(0.0)
        .sqrt();
    let bend_axis = (Vector3::Z - direction * direction.z)
        .try_normalize()
        .unwrap_or(Vector3::Y);
    let knee = pivot + direction * along + bend_axis * bend * fore;
    [hip, pivot, knee, ankle]
}

const ARMOR: Color = Color::rgb(0.68, 0.71, 0.73);
const LIGHT: Color = Color::rgb(0.81, 0.84, 0.85);
const DARK: Color = Color::rgb(0.09, 0.105, 0.118);
const IRON: Color = Color::rgb(0.25, 0.29, 0.31);
const ORANGE: Color = Color::rgb(0.77, 0.34, 0.12);
const LENS: Color = Color::rgb(0.95, 0.27, 0.10);

fn member(asset: &mut GeneratedAsset, from: Vector3, to: Vector3, thickness: f32, color: Color) {
    let segment = to - from;
    let length = segment.length();
    if length > 1e-6 {
        asset.add_surface(
            Primitive::Cylinder,
            (from + to) * 0.5,
            Vector3::new(thickness, length, thickness),
            Quaternion::from_rotation_arc(Vector3::Y, segment / length),
            color,
            Surface::STEEL,
        );
    }
}

pub(super) fn build(asset: &mut GeneratedAsset, ctx: &mut GenerationContext) {
    // Browser Hound stand=.72, chassis length=.98 and hip pairs at z=+/-.4.
    asset.material_box(
        Vector3::new(0.0, STAND_Y - 0.010, 0.0),
        Vector3::new(0.27, 0.20, 0.98),
        DARK,
        Surface::STEEL,
    );
    asset.material_box(
        Vector3::new(0.0, STAND_Y - 0.145, 0.0),
        Vector3::new(0.24, 0.095, 0.56),
        IRON,
        Surface::STEEL,
    );
    for (z, depth) in [(0.33, 0.30), (-0.012, 0.36)] {
        asset.material_box(
            Vector3::new(0.0, STAND_Y + 0.125, z),
            Vector3::new(0.35, 0.050, depth),
            LIGHT,
            Surface::PAINTED_METAL,
        );
    }
    asset.material_box(
        Vector3::new(0.0, STAND_Y + 0.126, -0.012),
        Vector3::new(0.10, 0.052, 0.36),
        ARMOR,
        Surface::PAINTED_METAL,
    );
    asset.material_box(
        Vector3::new(0.0, STAND_Y + 0.112, -0.335),
        Vector3::new(0.31, 0.03, 0.25),
        IRON,
        Surface::STEEL,
    );
    for slot in 0..5 {
        asset.material_box(
            Vector3::new(-0.112 + slot as f32 * 0.056, STAND_Y + 0.155, -0.335),
            Vector3::new(0.007, 0.062, 0.225),
            DARK,
            Surface::STEEL,
        );
    }
    for side in [-1.0, 1.0] {
        asset.material_box(
            Vector3::new(side * 0.150, STAND_Y + 0.022, -0.075),
            Vector3::new(0.032, 0.15, 0.31),
            ARMOR,
            Surface::PAINTED_METAL,
        );
        asset.material_box(
            Vector3::new(side * 0.150, STAND_Y + 0.022, 0.1625),
            Vector3::new(0.032, 0.15, 0.135),
            LIGHT,
            Surface::PAINTED_METAL,
        );
        asset.material_box(
            Vector3::new(side * 0.151, STAND_Y - 0.078, 0.0),
            Vector3::new(0.034, 0.042, 0.46),
            ARMOR,
            Surface::PAINTED_METAL,
        );
        asset.material_box(
            Vector3::new(side * 0.146, STAND_Y + 0.010, 0.305),
            Vector3::new(0.028, 0.10, 0.11),
            ORANGE,
            Surface::PAINTED_METAL,
        );
        asset.material_cylinder(
            Vector3::new(side * 0.135, STAND_Y + 0.178, -0.29),
            0.017,
            0.030,
            IRON,
            Surface::STEEL,
        );
    }
    // Head/neck/optics and forward-facing gun are separate authored silhouettes.
    member(
        asset,
        Vector3::new(0.0, STAND_Y + 0.06, 0.42),
        Vector3::new(0.0, STAND_Y + 0.19, 0.61),
        0.09,
        IRON,
    );
    asset.add_surface(
        Primitive::Sphere,
        Vector3::new(0.0, STAND_Y + 0.19, 0.61),
        Vector3::new(0.19, 0.118, 0.25),
        Quaternion::IDENTITY,
        LIGHT,
        Surface::PAINTED_METAL,
    );
    asset.material_box(
        Vector3::new(0.0, STAND_Y + 0.186, 0.728),
        Vector3::new(0.168, 0.074, 0.03),
        DARK,
        Surface::STEEL,
    );
    asset.emissive(
        Primitive::Box,
        OPTIC,
        Vector3::new(0.128, 0.024, 0.006),
        LENS,
        1.5,
    );
    asset.material_cylinder(TURRET_ORIGIN, 0.115, 0.055, IRON, Surface::STEEL);
    // Four mechanically separated hip joints; moving shins/feet draw with the actor.
    for side in [-1.0, 1.0] {
        for fore in [-1.0, 1.0] {
            let hip = Vector3::new(side * HIP_X, STAND_Y - 0.01, fore * HIP_Z);
            asset.add_surface(
                Primitive::Sphere,
                hip,
                Vector3::splat(0.12),
                Quaternion::IDENTITY,
                IRON,
                Surface::STEEL,
            );
            asset.material_box(
                hip + Vector3::new(side * 0.035, 0.06, 0.0),
                Vector3::new(0.14, 0.08, 0.17),
                ARMOR,
                Surface::PAINTED_METAL,
            );
        }
    }
    if ctx.quality != Quality::Low {
        for side in [-1.0, 1.0] {
            for z in [-0.38, -0.17, 0.10, 0.36] {
                asset.material_box(
                    Vector3::new(side * 0.218, STAND_Y + 0.018, z),
                    Vector3::new(0.010, 0.019, 0.105),
                    DARK,
                    Surface::STEEL,
                );
            }
            for z in [-0.29, 0.19] {
                asset.material_cylinder(
                    Vector3::new(side * 0.225, STAND_Y - 0.035, z),
                    0.017,
                    0.015,
                    IRON,
                    Surface::STEEL,
                );
            }
        }
        for i in 0..8 {
            let z = -0.31 + i as f32 * 0.085;
            asset.material_box(
                Vector3::new(0.0, STAND_Y + 0.152, z),
                Vector3::new(0.14, 0.007, 0.019),
                DARK,
                Surface::STEEL,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;
    use crate::actors::{enemies::EnemyKind, enemy_visual::EnemyVisual};

    #[test]
    fn source_hound_hull_panels_and_head_lens_have_browser_proportions() {
        let low = generate(
            &EnemyVisual {
                kind: EnemyKind::Hound,
            },
            1308,
            Quality::Low,
        );
        let has_box = |position: Vector3, size: Vector3| {
            low.parts.iter().any(|part| {
                let model = part.transform;
                part.shape == Primitive::Box
                    && model.w_axis.truncate().distance(position) < 1e-5
                    && (Vector3::new(
                        model.x_axis.length(),
                        model.y_axis.length(),
                        model.z_axis.length(),
                    ) - size)
                        .length()
                        < 1e-5
            })
        };
        assert!(has_box(
            Vector3::new(0.0, STAND_Y - 0.010, 0.0),
            Vector3::new(0.27, 0.20, 0.98),
        ));
        assert!(has_box(
            Vector3::new(0.0, STAND_Y + 0.125, 0.33),
            Vector3::new(0.35, 0.05, 0.30),
        ));
        assert!(has_box(
            Vector3::new(0.0, STAND_Y + 0.125, -0.012),
            Vector3::new(0.35, 0.05, 0.36),
        ));
        assert!(has_box(
            Vector3::new(0.0, STAND_Y + 0.196, 0.7445),
            Vector3::new(0.128, 0.024, 0.006),
        ));
    }

    #[test]
    fn hound_body_faces_patrol_bearing_while_turret_pans_to_remembered_target() {
        let pos = Vector3::new(3.0, 0.0, 5.0);
        let (body, turret) =
            body_and_turret_pose(Vector3::X, pos, pos + Vector3::new(0.0, 1.3, 9.0));
        assert!((body * Vector3::Z).distance(Vector3::X) < 1e-5);
        assert!(turret.is_finite());
        assert!((turret * Vector3::Z).z > 0.1);
        let (_, right) = body_and_turret_pose(Vector3::Z, pos, pos + Vector3::new(5.0, 1.5, 5.0));
        assert!((right * Vector3::Z).x > 0.3);
    }

    #[test]
    fn hound_two_link_ik_reaches_each_source_foot_without_exceeding_bone_lengths() {
        for side in [-1.0, 1.0] {
            for fore in [-1.0, 1.0] {
                for stride in [-0.08, 0.0, 0.08] {
                    let [hip, pivot, knee, ankle] = leg_chain(side, fore, stride, 0.035);
                    assert!((hip.x - side * HIP_X).abs() < 1e-6);
                    assert!((pivot.distance(hip) - ABDUCT_LENGTH).abs() < 1e-5);
                    assert!((knee.distance(pivot) - THIGH_LENGTH).abs() < 0.004);
                    assert!((ankle.distance(knee) - SHIN_LENGTH).abs() < 0.008);
                    assert!(knee.is_finite() && ankle.is_finite());
                    assert!(knee.z.is_sign_positive() == (fore > 0.0));
                }
            }
        }
    }

    #[test]
    fn source_hound_hips_match_quadruped_reference_coordinates() {
        let low = generate(
            &EnemyVisual {
                kind: EnemyKind::Hound,
            },
            1308,
            Quality::Low,
        );
        let hi = generate(
            &EnemyVisual {
                kind: EnemyKind::Hound,
            },
            1308,
            Quality::High,
        );
        assert!((20..100).contains(&low.len()));
        assert!(hi.len() > low.len());
        for side in [-1.0, 1.0] {
            for fore in [-1.0, 1.0] {
                let expected = Vector3::new(side * HIP_X, STAND_Y - 0.01, fore * HIP_Z);
                assert!(low.parts.iter().any(|part| {
                    part.shape == Primitive::Sphere
                        && part.transform.w_axis.truncate().distance(expected) < 1e-5
                }));
            }
        }
        assert!(low.parts.iter().all(|part| part.transform.is_finite()));
    }
}
