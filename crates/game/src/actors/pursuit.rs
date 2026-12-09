//! Deterministic per-Hound cached walking route around authored static cover.
//! This is an ordinary field on an Enemy component, not an ECS navigation agent.
use engine::{
    math::Vector3,
    world::{navigation::NavigationGrid, physics::CollisionWorld},
};

/// Path state privately owned by one walking opponent.
#[derive(Debug, Clone, Default)]
pub struct PursuitRoute {
    waypoints: Vec<Vector3>,
    next: usize,
    target: Vector3,
    refresh_in: f32,
}

impl PursuitRoute {
    pub fn clear(&mut self) {
        self.waypoints.clear();
        self.next = 0;
        self.refresh_in = 0.0;
    }

    /// Return a ground-plane unit vector toward a reachable waypoint or goal.
    /// Navigation is consulted only if direct pursuit is obstructed.
    pub fn heading(
        &mut self,
        current: Vector3,
        goal: Vector3,
        physics: &CollisionWorld,
        grid: Option<&NavigationGrid>,
        dt: f32,
    ) -> Vector3 {
        let direct = Vector3::new(goal.x - current.x, 0.0, goal.z - current.z);
        if physics.line_of_sight(current + Vector3::Y * 0.85, goal + Vector3::Y * 0.85) {
            self.clear();
            return direct.normalize_or_zero();
        }
        let Some(grid) = grid else {
            return direct.normalize_or_zero();
        };
        self.refresh_in -= dt;
        if self.refresh_in <= 0.0 || (self.target - goal).length_squared() > 4.0 {
            self.waypoints = grid
                .find_route(physics, current, goal, 1.0)
                .unwrap_or_default();
            self.next = 0;
            self.target = goal;
            self.refresh_in = 1.25;
        }
        while let Some(next) = self.waypoints.get(self.next) {
            let to_waypoint = Vector3::new(next.x - current.x, 0.0, next.z - current.z);
            if to_waypoint.length_squared() >= 0.32_f32.powi(2) {
                return to_waypoint.normalize_or_zero();
            }
            self.next += 1;
        }
        direct.normalize_or_zero()
    }

    /// Force an early route refresh if the continuous collision controller stalled.
    pub fn note_blocked(&mut self) {
        self.refresh_in = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use engine::{math::Vector2, world::navigation::GridBounds};

    use super::*;

    fn wall_fixture() -> (CollisionWorld, NavigationGrid) {
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(1.0, 2.0, 8.0));
        let grid = NavigationGrid::new(
            &physics,
            GridBounds {
                min: Vector2::new(-7.0, -7.0),
                max: Vector2::new(7.0, 7.0),
                cell_size: 0.55,
            },
            0.48,
            1.25,
        );
        (physics, grid)
    }

    #[test]
    fn route_goes_around_wall_and_reaches_target_without_crossing_cover() {
        let (physics, grid) = wall_fixture();
        let mut route = PursuitRoute::default();
        let start = Vector3::new(-4.0, 0.0, 0.0);
        let goal = Vector3::new(4.0, 0.0, 0.0);
        let mut at = start;
        let mut furthest = 0.0_f32;
        for _ in 0..1100 {
            let heading = route.heading(at, goal, &physics, Some(&grid), 1.0 / 60.0);
            let next = physics.move_with_slide(at, heading * (2.5 / 60.0), 0.48, 1.25);
            assert!(!physics.blocked(next, 0.48, 1.25));
            at = next;
            furthest = furthest.max(at.z.abs());
            if (goal - at).length_squared() < 0.8 * 0.8 {
                break;
            }
        }
        assert!(
            furthest > 4.0,
            "must steer around the cover end, got {furthest}"
        );
        assert!(
            at.distance(goal) < 0.8,
            "hound should get around obstacle, ended {at:?}"
        );
        assert!(at.distance(goal) < start.distance(goal));
    }

    #[test]
    fn visible_target_avoids_cached_path_and_missing_grid_uses_direct_fallback() {
        let (physics, grid) = wall_fixture();
        let mut route = PursuitRoute::default();
        let start = Vector3::new(-4.0, 0.0, 0.0);
        let goal = Vector3::new(4.0, 0.0, 0.0);
        let heading = route.heading(start, goal, &physics, Some(&grid), 1.0 / 60.0);
        assert_ne!(heading, Vector3::X);
        assert!(route.next < route.waypoints.len());
        let above = Vector3::new(-4.0, 0.0, 6.0);
        let target = Vector3::new(4.0, 0.0, 6.0);
        assert_eq!(
            route.heading(above, target, &physics, Some(&grid), 1.0 / 60.0),
            Vector3::X
        );
        assert!(route.waypoints.is_empty());
        assert_eq!(
            route.heading(start, goal, &physics, None, 1.0 / 60.0),
            Vector3::X
        );
    }
}
