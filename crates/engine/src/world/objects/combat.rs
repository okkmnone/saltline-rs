//! Native GameObject-owned combat components, with no ECS or scripting.
use glam::{Mat4, Vec3};

/// Non-negative health and optional delayed automatic regeneration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    current: f32,
    maximum: f32,
    since_damage: f32,
    recovery: Option<Recovery>,
}

/// A first-person recovery rule, only applied after damage has stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recovery {
    pub delay_seconds: f32,
    pub units_per_second: f32,
}

/// Result from one valid hit. Killing an already defeated object is impossible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DamageResult {
    pub applied: f32,
    pub remaining: f32,
    pub killed: bool,
}
impl Health {
    /// Construct a full-health component with no regeneration.
    ///
    /// # Panics
    /// Panics if maximum health is not positive or finite.
    pub fn new(maximum: f32) -> Self {
        assert!(
            maximum.is_finite() && maximum > 0.0,
            "health maximum must be finite and positive"
        );
        Self {
            current: maximum,
            maximum,
            since_damage: 999.0,
            recovery: None,
        }
    }

    /// Enable standard regenerating FPS player health.
    ///
    /// # Panics
    /// Panics on negative or non-finite recovery parameters.
    pub fn with_recovery(mut self, recovery: Recovery) -> Self {
        assert!(recovery.delay_seconds.is_finite() && recovery.delay_seconds >= 0.0);
        assert!(recovery.units_per_second.is_finite() && recovery.units_per_second >= 0.0);
        self.recovery = Some(recovery);
        self
    }

    pub const fn current(&self) -> f32 {
        self.current
    }

    pub const fn maximum(&self) -> f32 {
        self.maximum
    }

    pub fn alive(&self) -> bool {
        self.current > 0.0
    }

    pub fn damage(&mut self, amount: f32) -> DamageResult {
        if !amount.is_finite() || amount <= 0.0 || !self.alive() {
            return DamageResult {
                applied: 0.0,
                remaining: self.current,
                killed: false,
            };
        }
        let applied = amount.min(self.current);
        self.current -= applied;
        self.since_damage = 0.0;
        DamageResult {
            applied,
            remaining: self.current,
            killed: self.current == 0.0,
        }
    }

    /// Regenerate after the configured delay; defeating a component is final until reset.
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || !self.alive() {
            return;
        }
        self.since_damage += dt;
        if let Some(rule) = self.recovery
            && self.since_damage > rule.delay_seconds
        {
            self.current = (self.current + rule.units_per_second * dt).min(self.maximum);
        }
    }

    /// Reset an object for a new mission or reusable pool.
    pub fn restore_full(&mut self) {
        self.current = self.maximum;
        self.since_damage = 999.0;
    }

    /// Set health explicitly for game fixtures and scripted recovery.
    ///
    /// # Panics
    /// Panics on a non-finite new amount.
    pub fn set_current(&mut self, amount: f32) {
        assert!(amount.is_finite(), "health override must be finite");
        self.current = amount.clamp(0.0, self.maximum);
        self.since_damage = 999.0;
    }
}

/// Sphere hit region relative to one GameObject transform, not an ECS collider row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitSphere {
    pub offset: Vec3,
    pub radius: f32,
}

/// Gameplay hit-test result, with optional critical/weakpoint damage multiplier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitRegion {
    pub distance: f32,
    pub critical: bool,
    pub multiplier: f32,
}
/// Reusable body regions and an optional critical weak point.
#[derive(Clone, Debug, PartialEq)]
pub struct Hurtbox {
    body: Vec<HitSphere>,
    critical: Option<(HitSphere, f32)>,
}
impl Hurtbox {
    /// Create a body hit region.
    ///
    /// # Panics
    /// Panics unless the local position is finite and radius is positive.
    pub fn sphere(offset: Vec3, radius: f32) -> Self {
        Self::validate(offset, radius);
        Self {
            body: vec![HitSphere { offset, radius }],
            critical: None,
        }
    }

    /// Add a body region using the same local coordinates as the first sphere.
    ///
    /// # Panics
    /// Panics unless the region is finite and its radius is positive.
    pub fn with_body(mut self, offset: Vec3, radius: f32) -> Self {
        Self::validate(offset, radius);
        self.body.push(HitSphere { offset, radius });
        self
    }

    /// Add a distinct weak-point region; bodies take ordinary damage.
    ///
    /// # Panics
    /// Panics unless the region is finite, positive and has positive multiplier.
    pub fn with_critical(mut self, offset: Vec3, radius: f32, multiplier: f32) -> Self {
        Self::validate(offset, radius);
        assert!(multiplier.is_finite() && multiplier > 0.0);
        self.critical = Some((HitSphere { offset, radius }, multiplier));
        self
    }

    fn validate(offset: Vec3, radius: f32) {
        assert!(offset.is_finite() && radius.is_finite() && radius > 0.0);
    }

    /// Raycast this object's local regions, bounded by the nearer world occluder.
    ///
    /// The reported contact is the closest region. A weak point counts only
    /// when the ray can reach it before the world occluder.
    pub fn raycast(
        &self,
        origin: Vec3,
        dir: Vec3,
        object_position: Vec3,
        occluder: f32,
    ) -> Option<HitRegion> {
        self.raycast_posed(
            origin,
            dir,
            Mat4::from_translation(object_position),
            None,
            occluder,
        )
    }

    /// Raycast regions in a rigid model pose. A world-space critical center may
    /// override the default position for independently articulated weak points.
    pub fn raycast_posed(
        &self,
        origin: Vec3,
        dir: Vec3,
        pose: Mat4,
        critical_center: Option<Vec3>,
        occluder: f32,
    ) -> Option<HitRegion> {
        if !occluder.is_finite() || occluder <= 0.0 {
            return None;
        }
        let body = self
            .body
            .iter()
            .filter_map(|region| {
                ray_sphere(
                    origin,
                    dir,
                    pose.transform_point3(region.offset),
                    region.radius,
                )
            })
            .reduce(f32::min);
        let weak = self.critical.and_then(|(region, _)| {
            let center = critical_center.unwrap_or_else(|| pose.transform_point3(region.offset));
            ray_sphere(origin, dir, center, region.radius)
        });
        let distance = match (body, weak) {
            (Some(body), Some(weak)) => body.min(weak),
            (body, weak) => body.or(weak)?,
        };
        if distance >= occluder {
            return None;
        }
        let critical = weak.is_some_and(|weak_distance| weak_distance < occluder);
        let multiplier = if critical {
            self.critical.map_or(1.0, |(_, multiplier)| multiplier)
        } else {
            1.0
        };
        Some(HitRegion {
            distance,
            critical,
            multiplier,
        })
    }
}
fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let offset = origin - center;
    let b = offset.dot(dir);
    let c = offset.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let entry = -b - disc.sqrt();
    if entry > 0.0 {
        Some(entry)
    } else {
        let exit = -b + disc.sqrt();
        (exit > 0.0).then_some(exit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn health_damage_recovery_and_reset_are_bounded() {
        let mut health = Health::new(100.0).with_recovery(Recovery {
            delay_seconds: 4.0,
            units_per_second: 25.0,
        });
        assert_eq!(health.damage(20.0).remaining, 80.0);
        health.tick(3.9);
        assert_eq!(health.current(), 80.0);
        health.tick(0.2);
        assert_eq!(health.current(), 85.0);
        assert!(health.damage(200.0).killed);
        health.tick(100.0);
        assert_eq!(health.current(), 0.0);
        assert_eq!(health.damage(5.0).applied, 0.0);
        health.restore_full();
        assert_eq!(health.current(), 100.0);
    }
    #[test]
    fn weakpoint_and_obstruction_match_native_hit_semantics() {
        let box_shape = Hurtbox::sphere(Vec3::Y * 0.75, 0.76).with_critical(
            Vec3::new(0.0, 1.10, 0.20),
            0.25,
            2.2,
        );
        let origin = Vec3::new(0.0, 1.85, 4.0);
        let dir = (Vec3::new(0.0, 1.10, 0.45) - origin).normalize();
        let impact = box_shape
            .raycast(origin, dir, Vec3::ZERO, 10.0)
            .expect("body hit");
        assert!(impact.critical);
        assert_eq!(impact.multiplier, 2.2);
        assert!(box_shape.raycast(origin, dir, Vec3::ZERO, 0.4).is_none());
    }
    #[test]
    fn damage_rejects_invalid_values_without_poisoning_health() {
        let mut hp = Health::new(10.0);
        assert_eq!(hp.damage(f32::NAN).applied, 0.0);
        assert_eq!(hp.damage(-2.0).applied, 0.0);
        assert!(hp.alive());
        hp.set_current(25.0);
        assert_eq!(hp.current(), 10.0);
    }
}
