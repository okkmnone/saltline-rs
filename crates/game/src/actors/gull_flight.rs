//! Native Gull flight, patrol, search and combat orbit around last seen targets.
//! State is directly owned by one Enemy GameObject, not an ECS navigation system.
use engine::{math::Vector3, world::physics::CollisionWorld};

use super::{attack_cycle::AttackStage, awareness::EnemyMode};

pub const RANGE_MIN: f32 = 12.0;
pub const RANGE_MAX: f32 = 25.0;
pub const ALTITUDE_MIN: f32 = 4.0;
pub const ALTITUDE_MAX: f32 = 8.0;
pub const MAX_SPEED: f32 = 8.0;
pub const PATROL_SPEED: f32 = 3.0;
pub const SEARCH_SPEED: f32 = 5.5;
pub const ACCELERATION: f32 = 11.0;
pub(crate) const CRASH_RADIUS: f32 = 3.0;
pub(crate) const CRASH_DAMAGE: f32 = 30.0;

/// Inputs from an owning Gull GameObject's fixed Enemies phase.
pub struct FlightFrame<'a> {
    pub mode: EnemyMode,
    pub has_sight: bool,
    pub last_known: Vector3,
    pub player: Vector3,
    pub attack: AttackStage,
    pub world: &'a CollisionWorld,
    pub dt: f32,
}

/// Individual Gull's velocity and its deterministic orbit preferences.
#[derive(Clone, Debug)]
pub struct GullFlight {
    pub velocity: Vector3,
    pub acceleration: Vector3,
    pub orbit_radius: f32,
    pub altitude: f32,
    pub orbit_angle: f32,
    pub orbit_direction: f32,
    pub home: Vector3,
    pub phase: f32,
    turn_in: f32,
}
impl GullFlight {
    pub fn new(home: Vector3, seed_angle: f32) -> Self {
        let phase = seed_angle.rem_euclid(std::f32::consts::TAU);
        let fraction = phase / std::f32::consts::TAU;
        Self {
            velocity: Vector3::ZERO,
            acceleration: Vector3::ZERO,
            orbit_radius: RANGE_MIN + 2.0 + fraction * (RANGE_MAX - RANGE_MIN - 5.0),
            altitude: ALTITUDE_MIN + 0.8 + fraction * (ALTITUDE_MAX - ALTITUDE_MIN - 1.6),
            orbit_angle: phase,
            orbit_direction: if phase.sin() >= 0.0 { 1.0 } else { -1.0 },
            home,
            phase,
            turn_in: 3.0 + fraction * 5.0,
        }
    }

    /// Keep the last flight momentum and sweep for the first wreck contact.
    pub fn fall(&mut self, position: &mut Vector3, dt: f32, world: &CollisionWorld) -> bool {
        self.velocity.y -= 9.5 * dt;
        self.velocity.x *= 1.0 - 0.4 * dt;
        self.velocity.z *= 1.0 - 0.4 * dt;
        let delta = self.velocity * dt;
        if let Some(direction) = delta.try_normalize()
            && let Some(hit) = world.raycast_contact(*position, direction, delta.length() + 0.22)
        {
            *position += direction * hit.distance + hit.normal * 0.20;
            return true;
        }
        *position += delta;
        position.y < -3.0
    }

    /// Reference-style target radius and velocity-limited steering. Only a
    /// confirmed Engage sight may use the player's current coordinates.
    pub fn tick(&mut self, position: &mut Vector3, frame: FlightFrame<'_>) {
        let FlightFrame {
            mode,
            has_sight,
            last_known,
            player,
            attack,
            world,
            dt,
        } = frame;
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }
        let (goal, max_speed) = match mode {
            EnemyMode::Engage => {
                self.turn_in -= dt;
                if self.turn_in <= 0.0 {
                    self.orbit_direction = -self.orbit_direction;
                    self.orbit_radius = (self.orbit_radius + self.phase.cos() * 2.5)
                        .clamp(RANGE_MIN + 1.0, RANGE_MAX - 2.0);
                    self.turn_in = 3.0 + (self.phase.sin().abs() * 5.0);
                }
                let target = if has_sight { player } else { last_known };
                let attacking = matches!(
                    attack,
                    AttackStage::Telegraph { .. } | AttackStage::Burst { .. }
                );
                let angular_speed = if attacking { 0.9 } else { 3.6 };
                self.orbit_angle += self.orbit_direction * angular_speed / self.orbit_radius * dt;
                let point = Vector3::new(
                    target.x + self.orbit_angle.cos() * self.orbit_radius,
                    target.y + self.altitude,
                    target.z + self.orbit_angle.sin() * self.orbit_radius,
                );
                (point, MAX_SPEED)
            }
            EnemyMode::Investigate | EnemyMode::Search => {
                self.orbit_angle += self.orbit_direction * 0.5 * dt;
                (
                    Vector3::new(
                        last_known.x + self.orbit_angle.cos() * 4.5,
                        last_known.y + self.altitude.min(5.5),
                        last_known.z + self.orbit_angle.sin() * 4.5,
                    ),
                    SEARCH_SPEED,
                )
            }
            EnemyMode::Patrol => {
                self.orbit_angle += self.orbit_direction * 0.28 * dt;
                let patrol_radius = 4.0 + self.phase.sin().abs() * 5.0;
                (
                    Vector3::new(
                        self.home.x + self.orbit_angle.cos() * patrol_radius,
                        self.home.y.max(ALTITUDE_MIN),
                        self.home.z + self.orbit_angle.sin() * patrol_radius,
                    ),
                    PATROL_SPEED,
                )
            }
        };
        let ceiling = world
            .raycast(*position, Vector3::Y, 4.0)
            .map_or(14.0, |hit| (position.y + hit - 1.3).max(2.2));
        let target = Vector3::new(
            goal.x.clamp(-36.5, 29.5),
            goal.y.min(ceiling).clamp(2.2, 14.0),
            goal.z.clamp(-27.5, 26.5),
        );
        let mut force = Vector3::new(
            (target.x - position.x) * 2.2 - self.velocity.x * 2.4,
            (target.y - position.y) * 5.0 - self.velocity.y * 3.6,
            (target.z - position.z) * 2.2 - self.velocity.z * 2.4,
        );

        // Local forward/downward feelers use the existing static collision rays.
        let horizontal = Vector3::new(self.velocity.x, 0.0, self.velocity.z);
        let speed = horizontal.length();
        if speed > 0.6 {
            let ray = horizontal / speed;
            if let Some(hit) = world.raycast(*position, ray, 2.2 + speed * 0.5) {
                let near = (1.0 - hit / (2.2 + speed * 0.5)).clamp(0.0, 1.0);
                force += Vector3::Y * (9.0 * near);
                force -= ray * (26.0 * near);
            }
        }
        if let Some(hit) = world.raycast(*position, -Vector3::Y, 2.4) {
            force.y += (2.4 - hit) * 10.0;
        }
        force = force.clamp_length_max(ACCELERATION);
        self.acceleration = force;
        self.velocity += force * dt;
        self.velocity = self.velocity.clamp_length_max(max_speed);

        // Collision-check each axis with the same authored AABBs used by bullets.
        // No discrete step is permitted to pass through a solid container.
        for axis in [0, 1, 2] {
            let component = self.velocity[axis];
            if component.abs() < 0.02 {
                continue;
            }
            let mut direction = Vector3::ZERO;
            direction[axis] = component.signum();
            let radius = if axis == 1 { 0.35 } else { 0.62 };
            if world
                .raycast(*position, direction, component.abs() * dt + radius)
                .is_some()
            {
                self.velocity[axis] = -component * 0.25;
            }
        }
        let delta = self.velocity * dt;
        for axis in [0, 1, 2] {
            let mut step = Vector3::ZERO;
            step[axis] = delta[axis];
            let next = *position + step;
            if world.line_of_sight(*position, next) {
                *position = next;
            } else {
                self.velocity[axis] = 0.0;
            }
        }
        position.y = position.y.clamp(2.2, 14.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(flight: &mut GullFlight, pos: &mut Vector3, mode: EnemyMode, dt: f32) {
        flight.tick(
            pos,
            FlightFrame {
                mode,
                has_sight: true,
                last_known: Vector3::ZERO,
                player: Vector3::ZERO,
                attack: AttackStage::Ready,
                world: &CollisionWorld::default(),
                dt,
            },
        );
    }

    #[test]
    fn source_flight_parameters_and_initial_orbits_are_bounded() {
        assert_eq!(
            (
                RANGE_MIN,
                RANGE_MAX,
                ALTITUDE_MIN,
                ALTITUDE_MAX,
                MAX_SPEED,
                PATROL_SPEED,
                ACCELERATION
            ),
            (12.0, 25.0, 4.0, 8.0, 8.0, 3.0, 11.0),
        );
        for i in 0..50 {
            let flight = GullFlight::new(Vector3::new(1.0, 5.0, 1.0), i as f32 * 0.13);
            assert!((RANGE_MIN..=RANGE_MAX).contains(&flight.orbit_radius));
            assert!((ALTITUDE_MIN..=ALTITUDE_MAX).contains(&flight.altitude));
            assert!(flight.orbit_direction.abs() == 1.0);
            assert_eq!(flight.velocity, Vector3::ZERO);
        }
    }

    #[test]
    fn flight_velocities_are_acceleration_and_speed_limited() {
        let mut flight = GullFlight::new(Vector3::new(-20.0, 5.0, -12.0), 0.4);
        let mut pos = flight.home;
        let mut previous = flight.velocity;
        for _ in 0..500 {
            advance(&mut flight, &mut pos, EnemyMode::Engage, 1.0 / 60.0);
            assert!(flight.velocity.length() <= MAX_SPEED + 1e-5);
            assert!((flight.velocity - previous).length() <= ACCELERATION / 60.0 + 1e-5);
            assert!((2.2..=14.0).contains(&pos.y));
            previous = flight.velocity;
        }
        assert!(pos.distance(flight.home) > 2.0);
    }

    #[test]
    fn patrol_is_slower_than_combat_and_orbits_spawn_home() {
        let mut patrol = GullFlight::new(Vector3::new(0.0, 5.0, 0.0), 0.7);
        let mut combat = patrol.clone();
        let mut patrol_pos = patrol.home;
        let mut combat_pos = combat.home;
        for _ in 0..250 {
            advance(&mut patrol, &mut patrol_pos, EnemyMode::Patrol, 1.0 / 60.0);
            advance(&mut combat, &mut combat_pos, EnemyMode::Engage, 1.0 / 60.0);
            assert!(patrol.velocity.length() <= PATROL_SPEED + 1e-5);
        }
        assert!(patrol_pos.distance(patrol.home) > 1.0);
        assert!(combat.velocity.length() <= MAX_SPEED + 1e-5);
    }

    #[test]
    fn hidden_player_location_is_not_used_for_search() {
        let test = |player: Vector3| {
            let mut flight = GullFlight::new(Vector3::new(0.0, 5.0, -5.0), 0.25);
            let mut pos = flight.home;
            for _ in 0..250 {
                flight.tick(
                    &mut pos,
                    FlightFrame {
                        mode: EnemyMode::Search,
                        has_sight: false,
                        last_known: Vector3::new(8.0, 0.0, 4.0),
                        player,
                        attack: AttackStage::Ready,
                        world: &CollisionWorld::default(),
                        dt: 1.0 / 60.0,
                    },
                );
            }
            (pos, flight.velocity)
        };
        assert_eq!(
            test(Vector3::new(-70.0, 0.0, 30.0)),
            test(Vector3::new(100.0, 0.0, -22.0))
        );
    }

    #[test]
    fn static_wall_prevents_tunneling_during_flight() {
        let mut collision = CollisionWorld::default();
        collision.add(Vector3::new(0.0, 7.0, 0.0), Vector3::new(1.0, 14.0, 12.0));
        let mut flight = GullFlight::new(Vector3::new(-4.0, 5.0, 0.0), 0.75);
        let mut pos = flight.home;
        for _ in 0..600 {
            flight.tick(
                &mut pos,
                FlightFrame {
                    mode: EnemyMode::Engage,
                    has_sight: true,
                    last_known: Vector3::ZERO,
                    player: Vector3::ZERO,
                    attack: AttackStage::Ready,
                    world: &collision,
                    dt: 1.0 / 60.0,
                },
            );
            assert!(
                pos.x < -0.45 || pos.z.abs() > 6.0 || pos.y > 13.9,
                "flight must not enter solid wall: {pos:?}"
            );
        }
    }

    #[test]
    fn each_run_with_identical_seed_produces_identical_trajectory() {
        let run = || {
            let mut flight = GullFlight::new(Vector3::new(0.0, 6.0, -20.0), 1.7);
            let mut pos = flight.home;
            let mut path = Vec::new();
            for frame in 0..360 {
                advance(&mut flight, &mut pos, EnemyMode::Engage, 1.0 / 60.0);
                if frame % 12 == 0 {
                    path.push(pos);
                }
            }
            path
        };
        assert_eq!(run(), run());
    }
}
