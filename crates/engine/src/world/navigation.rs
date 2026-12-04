//! Deterministic sampled ground navigation over authored static collision.
//! The same grid serves CPU connectivity and generic agent waypoint queries.
use crate::world::physics::CollisionWorld;
use glam::{Vec2, Vec3};
use std::collections::VecDeque;

/// Bounds and sampling resolution for collision-grid probes on the XZ plane.
#[derive(Debug, Clone, Copy)]
pub struct GridBounds {
    pub min: Vec2,
    pub max: Vec2,
    pub cell_size: f32,
}

/// A bounded probe that records how reachable a target is from an initial position.
#[derive(Debug, Clone, Copy)]
pub struct Reachability {
    /// Number of cell-to-cell steps along the shortest four-neighbor search.
    pub steps: u32,
    /// Grid-estimated walking distance; not an actual player travel time.
    pub distance: f32,
    /// Number of reachable cells explored before finding the target.
    pub explored: usize,
    /// Closest reached point within the target interaction radius.
    pub arrival: Vec3,
}

/// Static, sampled walkability. Does not replace continuous collision.
pub struct NavigationGrid {
    min: Vec2,
    cell_size: f32,
    width: usize,
    height: usize,
    blocked: Vec<bool>,
    actor_radius: f32,
    actor_height: f32,
}

impl NavigationGrid {
    /// Construct a deterministic occupancy grid from the engine's collision geometry.
    ///
    /// # Panics
    /// Panics when the resolution, bounds, or actor dimensions are invalid or too large.
    pub fn new(
        collision: &CollisionWorld,
        bounds: GridBounds,
        actor_radius: f32,
        actor_height: f32,
    ) -> Self {
        assert!(bounds.min.is_finite() && bounds.max.is_finite());
        assert!(bounds.max.cmpgt(bounds.min).all());
        assert!(bounds.cell_size.is_finite() && (0.2..=4.0).contains(&bounds.cell_size));
        assert!(actor_radius > 0.0 && actor_height > 0.0);
        let width = ((bounds.max.x - bounds.min.x) / bounds.cell_size).floor() as usize + 1;
        let height = ((bounds.max.y - bounds.min.y) / bounds.cell_size).floor() as usize + 1;
        assert!(
            width
                .checked_mul(height)
                .is_some_and(|cells| cells <= 1_000_000)
        );
        let mut blocked = Vec::with_capacity(width * height);
        for z in 0..height {
            for x in 0..width {
                let at = Vec3::new(
                    bounds.min.x + x as f32 * bounds.cell_size,
                    0.0,
                    bounds.min.y + z as f32 * bounds.cell_size,
                );
                blocked.push(collision.blocked(at, actor_radius, actor_height));
            }
        }
        Self {
            min: bounds.min,
            cell_size: bounds.cell_size,
            width,
            height,
            blocked,
            actor_radius,
            actor_height,
        }
    }

    fn point(&self, index: usize) -> Vec3 {
        let x = index % self.width;
        let z = index / self.width;
        Vec3::new(
            self.min.x + x as f32 * self.cell_size,
            0.0,
            self.min.y + z as f32 * self.cell_size,
        )
    }

    fn nearby_open_cell(&self, at: Vec3, radius: f32) -> Option<usize> {
        self.blocked
            .iter()
            .enumerate()
            .filter(|(_, occupied)| !**occupied)
            .filter_map(|(index, _)| {
                let cell = self.point(index);
                let distance_sq = (cell.x - at.x).powi(2) + (cell.z - at.z).powi(2);
                (distance_sq <= radius * radius).then_some((index, distance_sq))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn neighbor_indices(&self, index: usize) -> impl Iterator<Item = usize> {
        let x = index % self.width;
        let z = index / self.width;
        [
            (x > 0).then_some(index.saturating_sub(1)),
            (x + 1 < self.width).then_some(index + 1),
            (z > 0).then_some(index.saturating_sub(self.width)),
            (z + 1 < self.height).then_some(index + self.width),
        ]
        .into_iter()
        .flatten()
    }

    /// Check that each sampled grid step avoids existing character collision.
    ///
    /// A successful probe is approximate reachability, not proof that every possible
    /// continuous player-control trajectory is valid.
    pub fn find_path(
        &self,
        collision: &CollisionWorld,
        start: Vec3,
        target: Vec3,
        target_radius: f32,
    ) -> Option<Reachability> {
        if !start.is_finite() || !target.is_finite() || target_radius < 0.0 {
            return None;
        }
        let origin = self.nearby_open_cell(start, self.cell_size * 1.5)?;
        let mut distances = vec![u32::MAX; self.blocked.len()];
        let mut queue = VecDeque::new();
        distances[origin] = 0;
        queue.push_back(origin);
        let mut explored = 0;
        while let Some(index) = queue.pop_front() {
            explored += 1;
            let point = self.point(index);
            if Vec2::new(point.x - target.x, point.z - target.z).length() <= target_radius {
                let steps = distances[index];
                return Some(Reachability {
                    steps,
                    distance: steps as f32 * self.cell_size,
                    explored,
                    arrival: point,
                });
            }
            for next in self.neighbor_indices(index) {
                if self.blocked[next] || distances[next] != u32::MAX {
                    continue;
                }
                let midpoint = (point + self.point(next)) * 0.5;
                if collision.blocked(midpoint, self.actor_radius, self.actor_height) {
                    continue;
                }
                distances[next] = distances[index] + 1;
                queue.push_back(next);
            }
        }
        None
    }

    /// Return deterministic, four-neighbor ground waypoints for an actual
    /// collision-aware follower, reusing the same occupancy data as map probes.
    ///
    /// The caller still checks continuous collisions while moving; sampled
    /// cells are planning hints, not permission to cross colliders.
    pub fn find_route(
        &self,
        collision: &CollisionWorld,
        start: Vec3,
        target: Vec3,
        arrival_radius: f32,
    ) -> Option<Vec<Vec3>> {
        if !start.is_finite()
            || !target.is_finite()
            || !arrival_radius.is_finite()
            || arrival_radius < 0.0
        {
            return None;
        }
        let origin = self.nearby_open_cell(start, self.cell_size * 1.5)?;
        let goal = self.nearby_open_cell(target, arrival_radius.max(self.cell_size * 1.5))?;
        let mut previous = vec![usize::MAX; self.blocked.len()];
        let mut queue = VecDeque::new();
        previous[origin] = origin;
        queue.push_back(origin);
        while let Some(index) = queue.pop_front() {
            if index == goal {
                let mut cursor = goal;
                let mut result = Vec::new();
                while cursor != origin {
                    result.push(self.point(cursor));
                    cursor = previous[cursor];
                    if result.len() > self.blocked.len() {
                        return None;
                    }
                }
                result.reverse();
                return Some(result);
            }
            for next in self.neighbor_indices(index) {
                if self.blocked[next] || previous[next] != usize::MAX {
                    continue;
                }
                let midpoint = (self.point(index) + self.point(next)) * 0.5;
                if collision.blocked(midpoint, self.actor_radius, self.actor_height) {
                    continue;
                }
                previous[next] = index;
                queue.push_back(next);
            }
        }
        None
    }

    pub fn cell_count(&self) -> usize {
        self.blocked.len()
    }

    pub fn open_count(&self) -> usize {
        self.blocked.iter().filter(|blocked| !**blocked).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walkable_gap_connects_two_sides_of_a_wall() {
        let bounds = GridBounds {
            min: Vec2::ZERO,
            max: Vec2::splat(6.0),
            cell_size: 0.5,
        };
        let mut world = CollisionWorld::default();
        world.add(Vec3::new(3.0, 1.0, 1.1), Vec3::new(0.3, 2.0, 2.2));
        world.add(Vec3::new(3.0, 1.0, 5.0), Vec3::new(0.3, 2.0, 2.0));
        let grid = NavigationGrid::new(&world, bounds, 0.2, 1.8);
        let path = grid.find_path(
            &world,
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(5.0, 0.0, 1.0),
            0.3,
        );
        assert!(path.is_some(), "The center gap should remain traversable");
        world.add(Vec3::new(3.0, 1.0, 3.0), Vec3::new(0.3, 2.0, 2.2));
        let closed = NavigationGrid::new(&world, bounds, 0.2, 1.8);
        assert!(
            closed
                .find_path(
                    &world,
                    Vec3::new(1.0, 0.0, 1.0),
                    Vec3::new(5.0, 0.0, 1.0),
                    0.3
                )
                .is_none()
        );
    }

    #[test]
    fn ground_route_contains_continuously_walkable_steps_around_wall() {
        let mut collision = CollisionWorld::default();
        collision.add(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 2.0, 8.0));
        let grid = NavigationGrid::new(
            &collision,
            GridBounds {
                min: Vec2::new(-7.0, -7.0),
                max: Vec2::new(7.0, 7.0),
                cell_size: 0.5,
            },
            0.48,
            1.25,
        );
        let start = Vec3::new(-4.0, 0.0, 0.0);
        let goal = Vec3::new(4.0, 0.0, 0.0);
        let route = grid
            .find_route(&collision, start, goal, 0.7)
            .expect("route around wall");
        let repeat = grid
            .find_route(&collision, start, goal, 0.7)
            .expect("deterministic route");
        assert_eq!(route, repeat);
        assert!(route.len() > 12);
        assert!(route.iter().any(|p| p.z.abs() > 4.0));
        assert!(route.last().is_some_and(|p| p.distance(goal) < 0.9));
        for waypoint in &route {
            assert!(!collision.blocked(*waypoint, 0.48, 1.25));
        }
        assert!(
            grid.find_route(&collision, Vec3::new(-60.0, 0.0, 0.0), goal, 0.7)
                .is_none()
        );
    }

    #[test]
    fn invalid_outside_start_is_not_treated_as_reachable() {
        let world = CollisionWorld::default();
        let grid = NavigationGrid::new(
            &world,
            GridBounds {
                min: Vec2::ZERO,
                max: Vec2::splat(4.0),
                cell_size: 0.5,
            },
            0.32,
            1.8,
        );
        assert_eq!(grid.cell_count(), 81);
        assert_eq!(grid.open_count(), 81);
        assert!(
            grid.find_path(&world, Vec3::new(-9.0, 0.0, -9.0), Vec3::ZERO, 1.0)
                .is_none()
        );
    }
}
