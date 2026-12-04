//! Native GameObject-owned Gull bolts, matching the source's traveling projectiles.
//! Hounds continue to use hitscan; no ECS or script VM is involved.
use crate::mission::behaviours::{PlayerPosition, SimulationPhase, StaticPhysics};
use engine::{
    math::{Quaternion, Vector3},
    world::{
        objects::{BehaviourContext, GameObjectId, NativeBehaviour},
        physics::CollisionWorld,
        scene::Surface,
    },
};
use std::sync::Arc;

pub const BOLT_SPEED: f32 = 70.0;
pub const BOLT_LIFETIME: f32 = 1.3;
pub const BOLT_RADIUS: f32 = 0.36;
pub const MAX_BOLTS: usize = 32;
pub const MAX_SHELL_CASINGS: usize = 20;
pub const SHELL_CASING_LIFETIME: f32 = 2.5;

/// The native projectile's movement, hit radius and expiration are object-local.
pub struct GullBolt {
    pub position: Vector3,
    pub previous: Vector3,
    pub direction: Vector3,
    pub damage: f32,
    pub life: f32,
    pub whizzed: bool,
}
impl GullBolt {
    /// Construct a finite, normalized, player-dodgeable projectile.
    ///
    /// # Panics
    /// Panics for invalid positions, directions or damage.
    pub fn new(origin: Vector3, aim: Vector3, damage: f32) -> Self {
        assert!(origin.is_finite() && aim.is_finite() && damage.is_finite() && damage > 0.0);
        let forward = (aim - origin).normalize_or_zero();
        assert!(
            forward.length_squared() > 0.5,
            "bolt requires a valid direction"
        );
        Self {
            position: origin,
            previous: origin,
            direction: forward,
            damage,
            life: BOLT_LIFETIME,
            whizzed: false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoltImpactKind {
    Player,
    Cover,
}
/// Exactly-once projectile collision event delivered to the mission director.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltImpact {
    pub owner: GameObjectId,
    pub position: Vector3,
    pub damage: f32,
    pub kind: BoltImpactKind,
    pub surface: Surface,
}
/// Exactly-once near-miss event for a Gull bolt passing close to the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltWhiz {
    pub owner: GameObjectId,
    pub position: Vector3,
    pub gain: f32,
}
/// Height of the actual player's exposed vertical capsule in this fixed-step.
#[derive(Clone, Copy, Debug)]
pub struct PlayerBoltTarget {
    pub crouching: bool,
    pub alive: bool,
}

/// Lightweight ejected brass component, bounded independently of projectiles.
#[derive(Clone, Copy, Debug)]
pub struct ShellCasing {
    pub velocity: Vector3,
    pub life: f32,
    pub bounced: bool,
    pub metal_surface: bool,
}
impl ShellCasing {
    pub fn new(velocity: Vector3, metal_surface: bool) -> Self {
        Self {
            velocity,
            life: SHELL_CASING_LIFETIME,
            bounced: false,
            metal_surface,
        }
    }
}

/// Exactly-once first casing contact, positioned for the world audio bus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellBounce {
    pub owner: GameObjectId,
    pub position: Vector3,
    pub metal_surface: bool,
}

fn raycast_with_normal(
    world: &CollisionWorld,
    origin: Vector3,
    direction: Vector3,
    max_distance: f32,
) -> Option<(f32, Vector3)> {
    let mut closest = None;
    for bounds in &world.boxes {
        let mut near = 0.0_f32;
        let mut far = max_distance;
        let mut normal = Vector3::ZERO;
        let mut intersects = true;
        for axis in 0..3 {
            let component = direction[axis];
            if component.abs() < 1e-6 {
                if origin[axis] < bounds.min[axis] || origin[axis] > bounds.max[axis] {
                    intersects = false;
                    break;
                }
                continue;
            }
            let mut first = (bounds.min[axis] - origin[axis]) / component;
            let mut second = (bounds.max[axis] - origin[axis]) / component;
            let mut face = Vector3::ZERO;
            face[axis] = -component.signum();
            if first > second {
                std::mem::swap(&mut first, &mut second);
                face[axis] = component.signum();
            }
            if first > near {
                near = first;
                normal = face;
            }
            far = far.min(second);
            if near > far {
                intersects = false;
                break;
            }
        }
        if intersects
            && near >= 0.0
            && near <= max_distance
            && normal.length_squared() > 0.5
            && closest.is_none_or(|(distance, _): (f32, Vector3)| near < distance)
        {
            closest = Some((near, normal));
        }
    }
    closest
}

/// Small ballistic casing; its first static/floor contact emits one bounce.
pub struct ShellCasingBehaviour;
impl NativeBehaviour for ShellCasingBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Projectiles) {
            return;
        }
        let Some(physics) = ctx
            .get_resource::<StaticPhysics>()
            .map(|resource| Arc::<CollisionWorld>::clone(&resource.0))
        else {
            return;
        };
        let dt = ctx.delta_time();
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let owner = ctx.owner();
        let mut position = ctx.transform().position;
        let mut rotation = ctx.transform().rotation;
        let Some(casing) = ctx.get_component_mut::<ShellCasing>() else {
            return;
        };
        let mut velocity = casing.velocity;
        velocity.y -= 9.81 * dt;
        let displacement = (casing.velocity + velocity) * (0.5 * dt);
        let distance = displacement.length();
        let mut bounce_position = None;
        if distance > 1e-5 {
            let direction = displacement / distance;
            if let Some((travel, normal)) =
                raycast_with_normal(&physics, position, direction, distance)
            {
                position += direction * travel + normal * 0.002;
                let normal_speed = velocity.dot(normal);
                if normal_speed < 0.0 {
                    velocity -= normal * (1.28 * normal_speed);
                }
                velocity *= 0.42;
                if !casing.bounced {
                    casing.bounced = true;
                    bounce_position = Some((position, casing.metal_surface));
                }
            } else {
                position += displacement;
            }
        } else {
            position += displacement;
        }
        if position.y <= 0.018 && velocity.y < 0.0 {
            position.y = 0.018;
            velocity.y = -velocity.y * 0.28;
            velocity.x *= 0.58;
            velocity.z *= 0.58;
            if !casing.bounced {
                casing.bounced = true;
                bounce_position = Some((position, casing.metal_surface));
            }
            if velocity.y < 0.35 {
                velocity.y = 0.0;
            }
        }
        casing.velocity = velocity;
        casing.life -= dt;
        let expired = casing.life <= 0.0;
        rotation = Quaternion::from_rotation_y(velocity.x * dt * 3.2)
            * Quaternion::from_rotation_x(velocity.z * dt * 3.2)
            * rotation;
        ctx.transform_mut().position = position;
        ctx.transform_mut().rotation = rotation;
        if let Some((position, metal_surface)) = bounce_position {
            ctx.emit(ShellBounce {
                owner,
                position,
                metal_surface,
            });
        }
        if expired {
            ctx.destroy_self();
        }
    }
}

/// Closest point on the movement segment to the player's vertical capsule.
/// Endpoints and swept segments prevent tunneling at 70m/s and 60Hz.
pub(crate) fn capsule_hit_fraction(
    from: Vector3,
    to: Vector3,
    player: Vector3,
    upper: f32,
) -> Option<f32> {
    let axis_start = player + Vector3::Y * 0.35;
    let axis_end = player + Vector3::Y * upper;
    let segment = to - from;
    let axis = axis_end - axis_start;
    let offset = from - axis_start;
    let a = segment.length_squared();
    let b = segment.dot(axis);
    let c = axis.length_squared();
    let d = segment.dot(offset);
    let e = axis.dot(offset);
    let denom = a * c - b * b;
    let mut sc = if denom > 1e-6 {
        (b * e - c * d) / denom
    } else {
        0.0
    };
    sc = sc.clamp(0.0, 1.0);
    let mut tc = ((b * sc + e) / c).clamp(0.0, 1.0);
    sc = ((b * tc - d) / a).clamp(0.0, 1.0);
    tc = ((b * sc + e) / c).clamp(0.0, 1.0);
    let distance = offset + segment * sc - axis * tc;
    (distance.length_squared() <= BOLT_RADIUS * BOLT_RADIUS).then_some(sc)
}

/// Behavior runs exactly once per fixed Projectiles phase and destroys itself
/// when intercepted by cover, a player capsule, or lifetime expiry.
pub struct GullBoltBehaviour;
impl NativeBehaviour for GullBoltBehaviour {
    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        if ctx.get_resource::<SimulationPhase>() != Some(&SimulationPhase::Projectiles) {
            return;
        }
        let Some(player) = ctx.get_resource::<PlayerPosition>().copied() else {
            return;
        };
        let Some(target) = ctx.get_resource::<PlayerBoltTarget>().copied() else {
            return;
        };
        let Some(physics) = ctx
            .get_resource::<StaticPhysics>()
            .map(|resource| Arc::<CollisionWorld>::clone(&resource.0))
        else {
            return;
        };
        let dt = ctx.delta_time();
        let owner = ctx.owner();
        let Some(bolt) = ctx.get_component_mut::<GullBolt>() else {
            return;
        };
        let step = (BOLT_SPEED * dt).min(BOLT_SPEED * bolt.life);
        let ray_start = bolt.position;
        let cover = physics.raycast_contact(ray_start, bolt.direction, step);
        let clipped = ray_start + bolt.direction * cover.map_or(step, |hit| hit.distance);
        let player_fraction = target
            .alive
            .then(|| {
                capsule_hit_fraction(
                    ray_start,
                    clipped,
                    player.0,
                    if target.crouching { 1.0 } else { 1.5 },
                )
            })
            .flatten();
        let collided = if let Some(fraction) = player_fraction {
            Some((
                BoltImpactKind::Player,
                ray_start + (clipped - ray_start) * fraction,
            ))
        } else {
            cover.map(|_| (BoltImpactKind::Cover, clipped))
        };
        let mut whiz_position = None;
        let predicted_end = ray_start + bolt.direction * (BOLT_SPEED * bolt.life);
        let eventual_player_hit = target.alive
            && capsule_hit_fraction(
                ray_start,
                predicted_end,
                player.0,
                if target.crouching { 1.0 } else { 1.5 },
            )
            .is_some();
        if collided.is_none() && !bolt.whizzed && !eventual_player_hit {
            let segment = clipped - ray_start;
            let fraction =
                ((player.0 - ray_start).dot(segment) / segment.length_squared()).clamp(0.0, 1.0);
            let closest = ray_start + segment * fraction;
            let distance = closest.distance(player.0);
            if distance <= 3.2 {
                bolt.whizzed = true;
                whiz_position = Some((closest, (1.15 - distance / 3.5).clamp(0.3, 1.0)));
            }
        }
        bolt.previous = bolt.position;
        bolt.position = collided.map_or(clipped, |(_, at)| at);
        bolt.life -= dt;
        let damage = bolt.damage;
        let position = bolt.position;
        let expired = bolt.life <= 0.0;
        ctx.transform_mut().position = position;
        if let Some((position, gain)) = whiz_position {
            ctx.emit(BoltWhiz {
                owner,
                position,
                gain,
            });
        }
        if let Some((kind, position)) = collided {
            ctx.emit(BoltImpact {
                owner,
                position,
                damage,
                kind,
                surface: cover.map_or(Surface::DEFAULT, |hit| hit.surface),
            });
            ctx.destroy_self();
        } else if expired {
            ctx.destroy_self();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mission::objects::MissionObjects;
    use crate::world::Level;

    #[test]
    fn swept_capsule_accounts_for_dodging_crouch_and_tunneling() {
        let base = Vector3::ZERO;
        assert!(
            capsule_hit_fraction(
                Vector3::new(-2.0, 1.0, 0.0),
                Vector3::new(2.0, 1.0, 0.0),
                base,
                1.5
            )
            .is_some()
        );
        assert!(
            capsule_hit_fraction(
                Vector3::new(-2.0, 1.4, 0.0),
                Vector3::new(2.0, 1.4, 0.0),
                base,
                1.0
            )
            .is_none()
        );
        assert!(
            capsule_hit_fraction(
                Vector3::new(-2.0, 1.0, 0.8),
                Vector3::new(2.0, 1.0, 0.8),
                base,
                1.5
            )
            .is_none()
        );
    }

    #[test]
    fn bolt_gameobjects_hit_player_after_flight_not_at_fire_time() {
        let mut mission = MissionObjects::new(&Level::new());
        let origin = mission.player().pos + Vector3::new(0.0, 1.1, 7.0);
        let aim = mission.player().pos + Vector3::Y * 1.1;
        let id = mission.spawn_gull_bolt(origin, aim, 7.0).expect("bolt");
        assert_eq!(mission.bolt_ids(), vec![id]);
        assert!(mission.take_bolt_impacts().is_empty());
        for _ in 0..3 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        assert!(mission.world.contains(id));
        assert!(mission.take_bolt_impacts().is_empty());
        for _ in 0..12 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        let impacts = mission.take_bolt_impacts();
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].kind, BoltImpactKind::Player);
        assert_eq!(impacts[0].damage, 7.0);
        assert!(
            mission.take_bolt_whizzes().is_empty(),
            "a direct hit is not a near-miss"
        );
        assert!(mission.bolt_ids().is_empty());
        assert!(mission.take_bolt_impacts().is_empty());
    }

    #[test]
    fn gull_bolt_near_miss_emits_one_world_positioned_whiz() {
        let mut mission = MissionObjects::new(&Level::new());
        let player = mission.player().pos;
        let origin = player + Vector3::new(0.0, 1.1, 7.0);
        let aim = player + Vector3::new(1.3, 1.1, 0.0);
        mission.set_projectile_collision_for_test(CollisionWorld::default());
        mission
            .spawn_gull_bolt(origin, aim, 7.0)
            .expect("near-miss bolt");
        for _ in 0..24 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        let whizzes = mission.take_bolt_whizzes();
        assert_eq!(whizzes.len(), 1);
        assert!(whizzes[0].position.is_finite());
        assert!(whizzes[0].position.distance(player) <= 3.2);
        assert!((0.3..=1.0).contains(&whizzes[0].gain));
        assert!(
            mission.take_bolt_whizzes().is_empty(),
            "whiz events drain once"
        );
        assert!(
            mission.take_bolt_impacts().is_empty(),
            "the bolt misses the player"
        );
    }

    #[test]
    fn shell_casing_emits_one_spatial_bounce_and_expires() {
        let mut mission = MissionObjects::new(&Level::new());
        let player = mission.player().pos;
        mission.set_projectile_collision_for_test(CollisionWorld::default());
        let id = mission
            .spawn_shell_casing(
                player + Vector3::Y * 0.10,
                Vector3::new(1.0, -1.0, 0.0),
                true,
            )
            .expect("spent casing");
        assert_eq!(mission.shell_ids(), vec![id]);
        for _ in 0..12 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        let bounces = mission.take_shell_bounces();
        assert_eq!(bounces.len(), 1);
        assert_eq!(bounces[0].owner, id);
        assert!(bounces[0].position.is_finite());
        assert!(bounces[0].metal_surface);
        assert!(
            mission.take_shell_bounces().is_empty(),
            "bounce event drains once"
        );
        assert!(mission.world.contains(id));
        for _ in 0..150 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        assert!(
            !mission.world.contains(id),
            "casings have a bounded lifetime"
        );
    }

    #[test]
    fn shell_casing_pool_is_bounded_and_reset_clears_owned_objects() {
        let mut mission = MissionObjects::new(&Level::new());
        let player = mission.player().pos;
        let mut spawned = Vec::new();
        for index in 0..=MAX_SHELL_CASINGS {
            spawned.push(
                mission
                    .spawn_shell_casing(
                        player + Vector3::new(0.0, 1.0 + index as f32 * 0.01, 0.0),
                        Vector3::new(1.0, 2.0, 0.0),
                        false,
                    )
                    .expect("bounded casing pool accepts the newest casing"),
            );
        }
        assert_eq!(mission.shell_ids().len(), MAX_SHELL_CASINGS);
        assert!(
            !mission.world.contains(spawned[0]),
            "oldest casing is retired first"
        );
        mission.reset();
        assert!(mission.shell_ids().is_empty());
        assert!(spawned.iter().all(|id| !mission.world.contains(*id)));
        assert!(mission.take_shell_bounces().is_empty());
    }

    #[test]
    fn moving_player_dodges_a_bolt_already_in_flight() {
        let mut mission = MissionObjects::new(&Level::new());
        let start = mission.player().pos;
        let origin = start + Vector3::new(0.0, 1.1, 7.0);
        let id = mission
            .spawn_gull_bolt(origin, start + Vector3::Y * 1.1, 7.0)
            .expect("bolt");
        mission.tick_projectiles(1.0 / 60.0);
        assert!(mission.world.contains(id));
        mission.player_mut().pos.x += 3.0;
        for _ in 0..90 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        assert!(
            mission
                .take_bolt_impacts()
                .iter()
                .all(|impact| impact.kind != BoltImpactKind::Player)
        );
        assert!(mission.bolt_ids().is_empty());
    }

    #[test]
    fn bolt_pool_has_reference_cap_and_expires_without_a_hit() {
        let mut mission = MissionObjects::new(&Level::new());
        let player = mission.player().pos;
        for n in 0..MAX_BOLTS {
            let origin = player + Vector3::new(0.0, 8.0, 5.0 + n as f32 * 0.1);
            assert!(
                mission
                    .spawn_gull_bolt(origin, origin + Vector3::X * 40.0, 7.0)
                    .is_some()
            );
        }
        assert!(
            mission
                .spawn_gull_bolt(player + Vector3::Y * 5.0, player + Vector3::Y * 6.0, 7.0)
                .is_none(),
            "unbounded projectile growth would harm determinism"
        );
        for _ in 0..85 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        assert!(mission.bolt_ids().is_empty());
        assert!(
            mission
                .take_bolt_impacts()
                .iter()
                .all(|impact| impact.kind != BoltImpactKind::Player)
        );
    }

    #[test]
    fn static_cover_intercepts_bolts_and_mission_reset_releases_them() {
        let mut mission = MissionObjects::new(&Level::new());
        let origin = mission.player().pos + Vector3::new(0.0, 1.1, 7.0);
        let aim = mission.player().pos + Vector3::Y * 1.1;
        let id = mission.spawn_gull_bolt(origin, aim, 7.0).expect("bolt");
        let mut wall = CollisionWorld::default();
        wall.add(
            mission.player().pos + Vector3::new(0.0, 1.0, 3.0),
            Vector3::new(4.0, 2.4, 0.4),
        );
        mission.set_projectile_collision_for_test(wall);
        for _ in 0..12 {
            mission.tick_projectiles(1.0 / 60.0);
        }
        let impacts = mission.take_bolt_impacts();
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].kind, BoltImpactKind::Cover);
        assert!(!mission.world.contains(id));
        let another = mission
            .spawn_gull_bolt(origin, aim, 7.0)
            .expect("another bolt");
        mission.reset();
        assert!(!mission.world.contains(another));
        assert!(mission.take_bolt_impacts().is_empty());
    }
}
