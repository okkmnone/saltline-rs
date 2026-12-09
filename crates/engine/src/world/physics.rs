//! Deterministic AABB broad-phase for characters, hitscan and cover.
use glam::Vec3;

use super::scene::Surface;

#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
    pub surface: Surface,
}

/// Entry distance, face normal and material of a static collider.
#[derive(Debug, Clone, Copy)]
pub struct RayContact {
    pub distance: f32,
    pub normal: Vec3,
    pub surface: Surface,
}

impl Aabb {
    pub fn center_size(center: Vec3, size: Vec3) -> Self {
        Self {
            min: center - size * 0.5,
            max: center + size * 0.5,
            surface: Surface::DEFAULT,
        }
    }

    pub fn intersects_circle_xz(&self, center: Vec3, radius: f32, y0: f32, y1: f32) -> bool {
        if y1 <= self.min.y || y0 >= self.max.y {
            return false;
        }
        let x = center.x.clamp(self.min.x, self.max.x);
        let z = center.z.clamp(self.min.z, self.max.z);
        (center.x - x).powi(2) + (center.z - z).powi(2) < radius.powi(2)
    }

    pub fn ray(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<f32> {
        self.ray_contact(origin, direction, max_distance)
            .map(|hit| hit.distance)
    }

    /// Find the entry face of this box. Rays starting inside have a zero normal.
    pub fn ray_contact(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
    ) -> Option<RayContact> {
        let mut near: f32 = 0.0;
        let mut far = max_distance;
        let mut normal = Vec3::ZERO;
        for axis in 0..3 {
            let d = direction[axis];
            if d.abs() < 1e-6 {
                if origin[axis] < self.min[axis] || origin[axis] > self.max[axis] {
                    return None;
                }
            } else {
                let a = (self.min[axis] - origin[axis]) / d;
                let b = (self.max[axis] - origin[axis]) / d;
                let entry = a.min(b);
                if entry > near {
                    near = entry;
                    normal = Vec3::ZERO;
                    normal[axis] = -d.signum();
                }
                far = far.min(a.max(b));
                if near > far {
                    return None;
                }
            }
        }
        Some(RayContact {
            distance: near,
            normal,
            surface: self.surface,
        })
    }
}

/// Contact and corrected velocity from a fixed-step, upright character capsule.
#[derive(Debug, Clone, Copy)]
pub struct CharacterMotion {
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub hit_wall: bool,
    pub hit_ceiling: bool,
}

/// Fallback ground level and maximum grounded step rise.
#[derive(Clone, Copy)]
pub struct CharacterTerrain {
    pub ground_y: f32,
    pub step_height: f32,
}

#[derive(Debug, Default, Clone)]
pub struct CollisionWorld {
    pub boxes: Vec<Aabb>,
    pub ray_surfaces: Vec<Aabb>,
}

impl CollisionWorld {
    pub fn add(&mut self, center: Vec3, size: Vec3) {
        self.add_surface(center, size, Surface::DEFAULT);
    }

    /// Register a solid with a surface response shared by static ray queries.
    pub fn add_surface(&mut self, center: Vec3, size: Vec3, surface: Surface) {
        self.boxes.push(Aabb {
            surface,
            ..Aabb::center_size(center, size)
        });
    }

    pub fn raycast(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<f32> {
        self.boxes
            .iter()
            .filter_map(|b| b.ray(origin, direction, max_distance))
            .reduce(f32::min)
    }

    /// Find the closest solid face and its surface response.
    pub fn raycast_contact(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
    ) -> Option<RayContact> {
        self.boxes
            .iter()
            .chain(&self.ray_surfaces)
            .filter_map(|b| b.ray_contact(origin, direction, max_distance))
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    /// Return whether an unobstructed straight segment connects two points.
    /// This is shared by combat perception, future bots, and gameplay validation.
    pub fn line_of_sight(&self, from: Vec3, to: Vec3) -> bool {
        let displacement = to - from;
        let distance = displacement.length();
        if distance <= 1e-4 {
            return true;
        }
        self.raycast(from, displacement / distance, (distance - 0.05).max(0.0))
            .is_none()
    }

    pub fn blocked(&self, at: Vec3, radius: f32, height: f32) -> bool {
        self.boxes
            .iter()
            .any(|b| b.intersects_circle_xz(at, radius, at.y + 0.05, at.y + height))
    }

    /// Check whether a crouched character can extend to its standing height
    /// without intersecting any authored overhead AABB.
    pub fn has_headroom(
        &self,
        at: Vec3,
        radius: f32,
        crouch_height: f32,
        standing_height: f32,
    ) -> bool {
        if !at.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
            || !crouch_height.is_finite()
            || !standing_height.is_finite()
            || standing_height <= crouch_height
        {
            return false;
        }
        let xz_margin = radius * 0.9;
        let top = at.y + standing_height;
        let bottom = at.y + crouch_height - 0.05;
        self.boxes.iter().all(|wall| {
            !(at.x + xz_margin > wall.min.x
                && at.x - xz_margin < wall.max.x
                && at.z + xz_margin > wall.min.z
                && at.z - xz_margin < wall.max.z
                && wall.min.y < top
                && wall.max.y > bottom)
        })
    }

    /// Source-inspired upright capsule movement, without a physics engine or ECS.
    /// Horizontal movement is substepped and slid against static cover; vertical
    /// contact lands on solid box tops or stops against solid overhead faces.
    pub fn move_character(
        &self,
        from: Vec3,
        velocity: Vec3,
        dt: f32,
        radius: f32,
        height: f32,
    ) -> CharacterMotion {
        self.move_character_on_terrain(
            from,
            velocity,
            dt,
            radius,
            height,
            CharacterTerrain {
                ground_y: 0.0,
                step_height: 0.0,
            },
        )
    }

    /// Move over low steps with headroom and use the supplied fallback ground level.
    pub fn move_character_on_terrain(
        &self,
        from: Vec3,
        velocity: Vec3,
        dt: f32,
        radius: f32,
        height: f32,
        terrain: CharacterTerrain,
    ) -> CharacterMotion {
        let mut contact = CharacterMotion {
            position: from,
            velocity,
            grounded: false,
            hit_wall: false,
            hit_ceiling: false,
        };
        if !from.is_finite()
            || !velocity.is_finite()
            || !dt.is_finite()
            || dt <= 0.0
            || !radius.is_finite()
            || radius <= 0.0
            || !height.is_finite()
            || height <= 0.0
        {
            return contact;
        }
        let horizontal = Vec3::new(velocity.x * dt, 0.0, velocity.z * dt);
        let steps = ((horizontal.length() / (radius * 0.6)).ceil() as usize).max(1);
        let delta = horizontal / steps as f32;
        for _ in 0..steps {
            for axis in [0, 2] {
                let mut candidate = contact.position;
                candidate[axis] += delta[axis];
                if self.blocked(candidate, radius, height)
                    && !self.try_step(&mut candidate, radius, height, terrain.step_height)
                {
                    contact.hit_wall = true;
                    contact.velocity[axis] = 0.0;
                } else {
                    contact.position = candidate;
                }
            }
        }

        let mut ground = terrain.ground_y;
        let old_y = contact.position.y;
        let support_radius = radius * if terrain.step_height > 0.0 { 1.0 } else { 0.7 };
        let mut ceiling = f32::INFINITY;
        for wall in &self.boxes {
            let expanded = support_radius;
            let overlapping = contact.position.x + expanded >= wall.min.x
                && contact.position.x - expanded <= wall.max.x
                && contact.position.z + expanded >= wall.min.z
                && contact.position.z - expanded <= wall.max.z;
            if !overlapping {
                continue;
            }
            if wall.max.y <= old_y + 0.081 {
                ground = ground.max(wall.max.y);
            }
            if wall.min.y >= old_y + height - 0.05 {
                ceiling = ceiling.min(wall.min.y);
            }
        }
        let next_y = old_y + velocity.y * dt;
        if velocity.y > 0.0 && next_y + height > ceiling {
            contact.position.y = ceiling - height;
            contact.velocity.y = 0.0;
            contact.hit_ceiling = true;
        } else if velocity.y <= 0.0 && next_y <= ground + 0.04 {
            contact.position.y = ground;
            contact.velocity.y = 0.0;
            contact.grounded = true;
        } else {
            contact.position.y = next_y;
        }
        contact
    }

    fn try_step(&self, at: &mut Vec3, radius: f32, height: f32, step_height: f32) -> bool {
        if step_height <= 0.0 {
            return false;
        }
        let top = self
            .boxes
            .iter()
            .filter(|bounds| bounds.intersects_circle_xz(*at, radius, at.y + 0.05, at.y + height))
            .map(|bounds| bounds.max.y)
            .fold(at.y, f32::max);
        let raised = Vec3::new(at.x, top, at.z);
        if top - at.y > step_height || self.blocked(raised, radius, height) {
            return false;
        }
        *at = raised;
        true
    }

    pub fn move_with_slide(&self, from: Vec3, delta: Vec3, radius: f32, height: f32) -> Vec3 {
        let mut p = from;
        for (axis, step) in [(0, delta.x), (2, delta.z)] {
            let mut target = p;
            target[axis] += step;
            if !self.blocked(target, radius, height) {
                p = target;
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ray_hits_container() {
        let box_ = Aabb::center_size(Vec3::new(4.0, 1.0, 0.0), Vec3::new(2.0, 2.0, 2.0));
        assert_eq!(box_.ray(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 50.0), Some(3.0));
    }
    #[test]
    fn line_of_sight_checks_cover_and_ignores_obstacles_beyond_the_target() {
        let mut world = CollisionWorld::default();
        let origin = Vec3::new(0.0, 1.0, 0.0);
        let target = Vec3::new(0.0, 1.0, 4.0);
        assert!(world.line_of_sight(origin, target));
        world.add(Vec3::new(0.0, 1.0, 6.0), Vec3::new(2.0, 2.0, 1.0));
        assert!(world.line_of_sight(origin, target));
        world.add(Vec3::new(0.0, 1.0, 2.0), Vec3::new(2.0, 2.0, 0.5));
        assert!(!world.line_of_sight(origin, target));
        assert!(world.line_of_sight(origin, origin));
    }
    #[test]
    fn character_lands_on_elevated_crate_then_can_walk_off() {
        let mut world = CollisionWorld::default();
        world.add(Vec3::new(0.0, 1.0, 0.0), Vec3::new(4.0, 2.0, 4.0));
        let mut pos = Vec3::new(0.0, 4.0, 0.0);
        let mut vel = Vec3::ZERO;
        let mut landed = false;
        for _ in 0..80 {
            vel.y -= 21.0 / 60.0;
            let result = world.move_character(pos, vel, 1.0 / 60.0, 0.32, 1.8);
            pos = result.position;
            vel = result.velocity;
            if result.grounded {
                landed = true;
                break;
            }
        }
        assert!(landed);
        assert!((pos.y - 2.0).abs() < 0.0001);
        let off = world.move_character(pos, Vec3::new(12.0, 0.0, 0.0), 0.25, 0.32, 1.8);
        assert!(
            !off.grounded,
            "leaving a crate must not remain on a phantom platform"
        );
        assert!(off.position.x > 2.0);
        let next = world.move_character(
            off.position,
            Vec3::new(0.0, -2.0, 0.0),
            1.0 / 60.0,
            0.32,
            1.8,
        );
        assert!(next.position.y < pos.y);
    }

    #[test]
    fn character_head_stops_at_overhead_cover_without_tunneling() {
        let mut world = CollisionWorld::default();
        world.add(Vec3::new(0.0, 2.3, 0.0), Vec3::new(5.0, 0.5, 5.0));
        let contact = world.move_character(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 30.0, 0.0),
            0.1,
            0.32,
            1.8,
        );
        assert!(contact.hit_ceiling);
        assert!(contact.position.y < 0.26);
        assert_eq!(contact.velocity.y, 0.0);
    }

    #[test]
    fn character_horizontal_sweep_blocks_thin_container_and_slides() {
        let mut world = CollisionWorld::default();
        world.add(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.1, 2.0, 3.0));
        let result = world.move_character(
            Vec3::new(-3.0, 0.0, 0.0),
            Vec3::new(18.0, 0.0, 3.0),
            0.25,
            0.32,
            1.8,
        );
        assert!(result.hit_wall);
        assert!(result.position.x < -0.25);
        assert!(result.position.z > 0.0);
        assert_eq!(result.velocity.x, 0.0);
    }

    #[test]
    fn crouched_character_cannot_stand_or_jump_inside_low_overhead_cover() {
        let mut world = CollisionWorld::default();
        world.add(Vec3::new(0.0, 1.6, 0.0), Vec3::new(4.0, 0.5, 4.0));
        assert!(!world.has_headroom(Vec3::ZERO, 0.32, 1.15, 1.8));
        assert!(world.has_headroom(Vec3::new(4.0, 0.0, 0.0), 0.32, 1.15, 1.8));
        assert!(!world.has_headroom(Vec3::ZERO, 0.0, 1.15, 1.8));
    }

    #[test]
    fn character_ground_plane_and_invalid_time_are_safe() {
        let world = CollisionWorld::default();
        let from = Vec3::new(0.0, 0.0, 0.0);
        assert_eq!(
            world
                .move_character(from, Vec3::ZERO, 0.0, 0.32, 1.8)
                .position,
            from
        );
        let landed = world.move_character(from, Vec3::new(0.0, -4.0, 0.0), 1.0 / 60.0, 0.32, 1.8);
        assert!(landed.grounded);
        assert_eq!(landed.position.y, 0.0);
    }

    #[test]
    fn slide_prevents_entering_cover() {
        let mut w = CollisionWorld::default();
        w.add(Vec3::new(2.0, 1.0, 0.0), Vec3::new(2.0, 2.0, 2.0));
        assert_eq!(
            w.move_with_slide(Vec3::ZERO, Vec3::new(1.5, 0.0, 2.0), 0.32, 1.8)
                .x,
            0.0
        );
    }
}
