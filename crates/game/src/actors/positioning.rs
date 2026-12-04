//! Source-informed Hound firing positions, owned by each Enemy Component.
//! Small deterministic choices reuse authored collision and the existing path follower.
use engine::{math::Vector3, world::physics::CollisionWorld};

/// Hounds in the reference seek roughly 8–18 world-unit gunfighting ranges.
pub const FIRE_RANGE_MIN: f32 = 8.0;
pub const FIRE_RANGE_MAX: f32 = 18.0;
pub const FIRE_RANGE_IDEAL: f32 = 12.0;
const REPLAN_INTERVAL: f32 = 1.4;
const TARGET_MOVED: f32 = 3.0;

/// A repeatable Hound patrol around its spawn, with pauses at waypoints.
#[derive(Clone)]
pub(crate) struct HoundPatrol {
    home: Vector3,
    heading: f32,
    destination: Option<Vector3>,
    wait: f32,
}

impl HoundPatrol {
    pub fn new(home: Vector3, heading: f32) -> Self {
        Self {
            home,
            heading,
            destination: None,
            wait: 1.5 + heading.sin().abs() * 3.0,
        }
    }

    pub fn goal(&mut self, at: Vector3, cover: &CollisionWorld, dt: f32) -> Option<Vector3> {
        if let Some(point) = self.destination {
            if at.distance_squared(point) > 0.25 {
                return Some(point);
            }
            self.destination = None;
            self.wait = 1.5 + self.heading.cos().abs() * 3.0;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        for _ in 0..8 {
            self.heading += std::f32::consts::FRAC_PI_4 * 1.33;
            let (sin, cos) = self.heading.sin_cos();
            let point = self.home + Vector3::new(sin, 0.0, cos) * (3.0 + sin.abs() * 2.0);
            if !cover.blocked(point, 0.48, 1.25)
                && cover.line_of_sight(at + Vector3::Y * 0.70, point + Vector3::Y * 0.70)
            {
                self.destination = Some(point);
                return self.destination;
            }
        }
        self.wait = 1.0;
        None
    }

    pub fn cancel_waypoint(&mut self) {
        self.destination = None;
    }
}

/// Only this Enemy owns the selected tactical destination and refresh timer.
#[derive(Debug, Clone, Default)]
pub struct FirePosition {
    target: Vector3,
    destination: Option<Vector3>,
    replan_in: f32,
    flank_requested: bool,
    flank_active: bool,
}
impl FirePosition {
    pub fn clear(&mut self) {
        self.destination = None;
        self.replan_in = 0.0;
        self.flank_requested = false;
        self.flank_active = false;
    }

    /// Request another unobstructed firing angle after a completed Hound volley.
    pub fn request_flank(&mut self) {
        self.flank_requested = true;
        self.flank_active = false;
        self.destination = None;
        self.replan_in = 0.0;
    }

    pub const fn is_relocating(&self) -> bool {
        self.flank_requested || self.flank_active
    }

    /// A visible, unobstructed Hound holds favorable range; otherwise choose
    /// a local valid firing point and let the normal pursuit component route there.
    ///
    /// Returning None means no locomotion is needed. This routine is never
    /// called when the target is hidden; it cannot grant omniscient tracking.
    pub fn goal(
        &mut self,
        at: Vector3,
        target: Vector3,
        cover: &CollisionWorld,
        dt: f32,
    ) -> Option<Vector3> {
        let flat = Vector3::new(at.x - target.x, 0.0, at.z - target.z);
        let distance = flat.length();
        if distance <= 3.0 {
            self.clear();
            return None;
        }
        let clear = cover.line_of_sight(at + Vector3::Y * 0.95, target + Vector3::Y);
        if self.flank_requested {
            self.destination = choose_point(at, target, cover, true);
            self.target = target;
            self.flank_active = self.destination.is_some();
            self.flank_requested = false;
            self.replan_in = REPLAN_INTERVAL;
        }
        if self.flank_active {
            if self.target.distance_squared(target) > TARGET_MOVED * TARGET_MOVED {
                self.clear();
            } else if let Some(point) = self.destination {
                if point.distance_squared(at) > 0.9 * 0.9 {
                    return Some(point);
                }
                self.clear();
                return None;
            }
        }
        if (FIRE_RANGE_MIN..=FIRE_RANGE_MAX).contains(&distance) && clear {
            self.clear();
            return None;
        }
        self.replan_in -= dt;
        if self.replan_in <= 0.0
            || self.destination.is_none()
            || self.target.distance_squared(target) > TARGET_MOVED * TARGET_MOVED
        {
            self.destination = choose_point(at, target, cover, false);
            self.target = target;
            self.replan_in = REPLAN_INTERVAL;
        }
        self.destination.or(Some(target))
    }
}

/// Sample at most sixteen static candidate points around the target,
/// preferring near-term travel distance and a clear future firing lane.
fn choose_point(
    at: Vector3,
    target: Vector3,
    cover: &CollisionWorld,
    flank: bool,
) -> Option<Vector3> {
    let away = Vector3::new(at.x - target.x, 0.0, at.z - target.z).normalize_or_zero();
    let away = if away.length_squared() > 0.5 {
        away
    } else {
        Vector3::X
    };
    let side = Vector3::new(-away.z, 0.0, away.x);
    let mut best: Option<(f32, Vector3)> = None;
    for radius in [FIRE_RANGE_IDEAL, 16.0] {
        for (forward, lateral) in [
            (1.0, 0.0),
            (0.94, 0.34),
            (0.94, -0.34),
            (0.71, 0.71),
            (0.71, -0.71),
            (0.38, 0.92),
            (0.38, -0.92),
            (0.0, 1.0),
        ] {
            let lateral: f32 = lateral;
            if flank && lateral.abs() < 0.3 {
                continue;
            }
            let radial = (away * forward + side * lateral).normalize_or_zero();
            let point = Vector3::new(
                target.x + radial.x * radius,
                at.y,
                target.z + radial.z * radius,
            );
            if cover.blocked(point, 0.48, 1.25)
                || !cover.line_of_sight(point + Vector3::Y * 0.95, target + Vector3::Y)
            {
                continue;
            }
            let travel = (point - at).length();
            if flank && travel < 2.5 {
                continue;
            }
            let score = travel + (radius - FIRE_RANGE_IDEAL).abs() * 0.25;
            if best.is_none_or(|(old, _)| score < old) {
                best = Some((score, point));
            }
        }
    }
    best.map(|(_, point)| point)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_volley_selects_an_unoccluded_flank_and_avoids_early_refire() {
        let physics = CollisionWorld::default();
        let mut tact = FirePosition::default();
        let player = Vector3::ZERO;
        let start = Vector3::new(0.0, 0.0, 12.0);
        assert!(tact.goal(start, player, &physics, 1.0 / 60.0).is_none());
        tact.request_flank();
        assert!(tact.is_relocating());
        let destination = tact
            .goal(start, player, &physics, 1.0 / 60.0)
            .expect("flanking destination");
        assert!(destination.distance(start) > 2.5);
        assert!(physics.line_of_sight(destination + Vector3::Y * 0.95, player + Vector3::Y));
        assert!(tact.is_relocating());
        assert_eq!(
            tact.goal(start, player, &physics, 1.0 / 60.0),
            Some(destination)
        );
        assert!(
            tact.goal(destination, player, &physics, 1.0 / 60.0)
                .is_none()
        );
        assert!(!tact.is_relocating());
    }

    #[test]
    fn blocked_flank_cannot_create_a_through_cover_firing_position() {
        let mut world = CollisionWorld::default();
        world.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(40.0, 3.0, 40.0));
        let mut tact = FirePosition::default();
        tact.request_flank();
        let at = Vector3::new(0.0, 0.0, 12.0);
        let destination = tact.goal(at, Vector3::ZERO, &world, 1.0 / 60.0);
        assert!(destination.is_none() || destination == Some(Vector3::ZERO));
        assert!(!tact.is_relocating());
    }

    #[test]
    fn keeps_valid_firing_distance_and_does_not_advance_to_melee() {
        let physics = CollisionWorld::default();
        for range in [8.0, 12.0, 18.0] {
            let mut tact = FirePosition::default();
            assert!(
                tact.goal(
                    Vector3::new(0.0, 0.0, range),
                    Vector3::ZERO,
                    &physics,
                    1.0 / 60.0
                )
                .is_none()
            );
        }
        let mut tact = FirePosition::default();
        assert!(
            tact.goal(
                Vector3::new(0.0, 0.0, 25.0),
                Vector3::ZERO,
                &physics,
                1.0 / 60.0
            )
            .is_some_and(|goal| goal.z >= 8.0 && goal.z <= 18.0)
        );
        assert!(
            tact.goal(
                Vector3::new(0.0, 0.0, 5.0),
                Vector3::ZERO,
                &physics,
                1.0 / 60.0
            )
            .is_some_and(|goal| goal.z > 5.0)
        );
    }
    #[test]
    fn selected_position_respects_cover_and_uses_stable_cached_goal() {
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 11.0), Vector3::new(3.0, 2.0, 2.0));
        let mut tact = FirePosition::default();
        let at = Vector3::new(0.0, 0.0, 24.0);
        let target = Vector3::ZERO;
        let first = tact
            .goal(at, target, &physics, 1.0 / 60.0)
            .expect("cover-safe position");
        assert!(!physics.blocked(first, 0.48, 1.25));
        assert!(physics.line_of_sight(first + Vector3::Y * 0.95, target + Vector3::Y));
        for _ in 0..50 {
            assert_eq!(tact.goal(at, target, &physics, 1.0 / 60.0), Some(first));
        }
        tact.clear();
        assert!(tact.destination.is_none());
    }
    #[test]
    fn new_target_location_replans_instead_of_reusing_old_cover() {
        let physics = CollisionWorld::default();
        let mut tact = FirePosition::default();
        let at = Vector3::new(0.0, 0.0, 26.0);
        let initial = tact
            .goal(at, Vector3::ZERO, &physics, 1.0 / 60.0)
            .expect("initial point");
        let revised = tact
            .goal(at, Vector3::new(15.0, 0.0, 0.0), &physics, 1.0 / 60.0)
            .expect("replanned point");
        assert_ne!(initial, revised);
    }
}
