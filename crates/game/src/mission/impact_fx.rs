//! Short-lived, material-specific particles at the actual shot contact.
use engine::{
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Instance, Primitive, Scene, Surface},
};

use crate::{
    audio::SoundCue,
    world::{container_pcg::SOURCE_CONTAINER_SURFACE, source_materials},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImpactSurface {
    Metal,
    Concrete,
    Wood,
    Rubber,
    Glass,
    Water,
    Enemy,
}

impl ImpactSurface {
    pub fn from_surface(surface: Surface) -> Self {
        if surface == Surface::OPTIC {
            Self::Glass
        } else if surface == Surface::RUBBER {
            Self::Rubber
        } else if surface.pattern < 0.0 {
            match (-surface.pattern - 1.0) as u32 {
                16 | 17 => Self::Glass,
                source_materials::RUBBER_ID | 44 => Self::Rubber,
                45 => Self::Water,
                46 | 47 => Self::Wood,
                0 | 1 | 5 | 9 | 13 | 14 | 19..=30 | 38..=42 => Self::Metal,
                _ => Self::Concrete,
            }
        } else if surface.pattern == Surface::WATER.pattern {
            Self::Water
        } else if [6.0, 15.0].contains(&surface.pattern) {
            Self::Wood
        } else if surface.metallic >= 0.3 || surface == SOURCE_CONTAINER_SURFACE {
            Self::Metal
        } else {
            Self::Concrete
        }
    }

    pub fn sound(self) -> SoundCue {
        match self {
            Self::Metal => SoundCue::ImpactMetal,
            Self::Concrete => SoundCue::ImpactConcrete,
            Self::Wood | Self::Rubber => SoundCue::ImpactWood,
            Self::Glass => SoundCue::ImpactGlass,
            Self::Water => SoundCue::ImpactWater,
            Self::Enemy => SoundCue::ImpactEnemy,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ImpactParticle {
    pub at: Vector3,
    pub velocity: Vector3,
    pub age: f32,
    pub life: f32,
    pub intensity: f32,
    surface: ImpactSurface,
    flash: u8,
}

fn hash(mut state: u32) -> f32 {
    state ^= state >> 16;
    state = state.wrapping_mul(0x7feb_352d);
    state ^= state >> 15;
    state = state.wrapping_mul(0x846c_a68b);
    state ^= state >> 16;
    (state as f32 / u32::MAX as f32).clamp(0.0, 1.0)
}

/// Eject fragments into the hemisphere outside the struck face.
pub(super) fn burst(
    at: Vector3,
    normal: Vector3,
    incoming: Vector3,
    seed: u32,
    surface: ImpactSurface,
) -> impl Iterator<Item = ImpactParticle> {
    let metallic = matches!(surface, ImpactSurface::Metal | ImpactSurface::Enemy);
    let reflected = incoming - normal * (2.0 * incoming.dot(normal));
    let away = if metallic {
        (reflected + normal * 0.6).normalize_or_zero()
    } else {
        (normal - incoming * 0.35).normalize_or_zero()
    };
    let tangent = away.cross(Vector3::Y).normalize_or_zero();
    let tangent = if tangent.length_squared() < 0.001 {
        Vector3::X
    } else {
        tangent
    };
    let up = tangent.cross(away).normalize_or_zero();
    let (count, speed, duration) = match surface {
        ImpactSurface::Metal => (22 + seed % 2, 24.0, 0.38),
        ImpactSurface::Enemy => (17, 20.0, 0.45),
        ImpactSurface::Concrete => (13, 2.8, 0.35),
        ImpactSurface::Wood => (8, 3.8, 0.32),
        ImpactSurface::Rubber => (5, 1.8, 0.25),
        ImpactSurface::Glass => (12, 4.1, 0.36),
        ImpactSurface::Water => (15, 3.1, 0.38),
    };
    (0..count).map(move |i| {
        let x = hash(seed.wrapping_add(i * 347).wrapping_add(190)) * 2.0 - 1.0;
        let y = hash(seed.wrapping_add(i * 1787).wrapping_add(910)) * 2.0 - 1.0;
        let spread = 0.42 + hash(seed.wrapping_add(i * 7919)) * 0.83;
        let direction = (away * spread + tangent * x * 0.75 + up * y * 0.75 + Vector3::Y * 0.24)
            .normalize_or_zero();
        let random = hash(seed.wrapping_add(i * 683));
        let short_count = if surface == ImpactSurface::Metal {
            18
        } else {
            13
        };
        let flash = if metallic && i >= count - 2 {
            (i - (count - 2) + 1) as u8
        } else {
            0
        };
        let long = metallic && i >= short_count;
        let velocity = if metallic {
            let cone = if long { 0.9 } else { 0.55 };
            let dir = (away + tangent * x * cone + up * y * cone).normalize_or_zero();
            dir * (if long {
                9.0 + 9.0 * random
            } else {
                6.0 + (speed - 6.0) * random
            }) * (0.35 + 0.65 * hash(seed.wrapping_add(i * 1471)))
        } else {
            direction * speed * (0.45 + random)
        };
        let r = hash(seed.wrapping_add(i * 941));
        let life = if flash != 0 {
            if flash == 1 { 0.05 } else { 0.04 }
        } else if metallic {
            if long {
                0.7 + r * 0.6
            } else {
                0.10 + r * (duration - 0.10)
            }
        } else {
            duration * (0.5 + r * 0.5)
        };
        ImpactParticle {
            at: at + normal * if flash != 0 { 0.03 } else { 0.012 },
            velocity: velocity - normal * velocity.dot(normal).min(0.0),
            age: 0.0,
            life,
            intensity: 0.35 + hash(seed.wrapping_add(i * 1223)) * 0.65,
            surface,
            flash,
        }
    })
}

impl ImpactParticle {
    pub fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.age += dt;
        }
    }

    pub fn alive(self) -> bool {
        self.age < self.life
    }

    fn draw_metal(self, scene: &mut Scene, t: f32) {
        // Source E()/M(): additive stretched sprites, air drag and gravity.
        let fade = ((1.0 - t) / 0.55).clamp(0.0, 1.0);
        let drag = (-0.9 * self.age).exp();
        let position = self.at + self.velocity * ((1.0 - drag) / 0.9)
            - Vector3::Y * (9.81 * (self.age / 0.9 - (1.0 - drag) / 0.81));
        let velocity = self.velocity * drag - Vector3::Y * (9.81 * (1.0 - drag) / 0.9);
        let (p, axis, width, length, color, kind) = if self.flash != 0 {
            let size = if self.flash == 1 {
                0.25 + 0.20 * t
            } else {
                0.35 + 0.15 * t
            };
            let color = if self.flash == 1 {
                Color::rgb(16.0, 11.0, 5.5)
            } else {
                Color::rgb(9.0, 6.0, 2.6)
            };
            if self.flash == 1 {
                scene.add_point_light(self.at, 5.0, Color::srgb_hex(0xffc070), 10.0 * (1.0 - t));
            }
            (self.at, Vector3::Y, size, size, color, 4.0)
        } else {
            let width = 0.01 + self.intensity * 0.01;
            (
                position,
                velocity.normalize_or_zero(),
                width,
                width + velocity.length() * 0.03,
                Color::rgb(24.0 * self.intensity, 15.0 * self.intensity, 6.3),
                3.0,
            )
        };
        let model = Matrix4x4::from_cols(
            Vector3::new(width, length, 0.0).extend(0.0),
            axis.extend(0.0),
            Vector3::Z.extend(0.0),
            p.extend(1.0),
        );
        scene.world_effects.push(Instance::with_surface(
            model,
            color,
            if self.flash != 0 {
                ((1.0 - t) / 0.2).clamp(0.0, 1.0)
            } else {
                fade
            },
            Surface::new(0.0, 0.0, 0.0, kind),
        ));
    }

    pub fn draw(self, scene: &mut Scene) {
        if !self.alive() {
            return;
        }
        let life_t = (self.age / self.life).clamp(0.0, 1.0);
        if matches!(self.surface, ImpactSurface::Metal | ImpactSurface::Enemy) {
            self.draw_metal(scene, life_t);
            return;
        }
        let p = self.at + self.velocity * self.age - Vector3::Y * (self.age * self.age * 5.0);
        let faded = (1.0 - life_t).powi(2);
        let away = self.velocity.try_normalize().unwrap_or(Vector3::Y);
        let (primitive, size, color, surface, emission) = match self.surface {
            ImpactSurface::Metal | ImpactSurface::Enemy => (
                Primitive::Cylinder,
                Vector3::new(0.0028, 0.015 + self.intensity * 0.065 * faded, 0.0028),
                Color::rgb(1.0, 0.52, 0.16),
                Surface::STEEL,
                3.6 * faded,
            ),
            ImpactSurface::Concrete => (
                Primitive::Sphere,
                Vector3::splat(0.036),
                Color::rgb(0.49, 0.46, 0.39),
                Surface::CONCRETE,
                0.0,
            ),
            ImpactSurface::Wood => (
                Primitive::Box,
                Vector3::new(0.011, 0.062, 0.015),
                Color::rgb(0.55, 0.29, 0.12),
                Surface::DEFAULT,
                0.0,
            ),
            ImpactSurface::Rubber => (
                Primitive::Box,
                Vector3::splat(0.024),
                Color::rgb(0.10, 0.11, 0.12),
                Surface::RUBBER,
                0.0,
            ),
            ImpactSurface::Glass => (
                Primitive::Box,
                Vector3::new(0.016, 0.052, 0.004),
                Color::rgb(0.54, 0.77, 0.84),
                Surface::OPTIC,
                0.55 * faded,
            ),
            ImpactSurface::Water => (
                Primitive::Sphere,
                Vector3::new(0.014, 0.051, 0.014),
                Color::rgb(0.35, 0.58, 0.64),
                Surface::OPTIC,
                0.36 * faded,
            ),
        };
        scene.add_surface(
            primitive,
            p,
            size * self.intensity * (1.0 - life_t),
            Quaternion::from_rotation_arc(Vector3::Y, away),
            color,
            surface,
        );
        if let Some(particle) = scene.instances[primitive.index()].last_mut() {
            particle.tint[3] = emission;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metal_impact_uses_source_additive_streaks_and_contact_flash() {
        let sparks: Vec<_> = burst(
            Vector3::new(2.0, 1.0, 1.0),
            Vector3::Z,
            Vector3::NEG_Z,
            417,
            ImpactSurface::Metal,
        )
        .collect();
        assert_eq!(sparks.len(), 23);
        assert_eq!(sparks.iter().filter(|s| s.flash != 0).count(), 2);
        assert!(
            sparks
                .iter()
                .all(|s| s.velocity.is_finite() && s.velocity.z >= 0.0)
        );
        assert!(sparks.iter().any(|s| s.life > 0.7));
        let mut scene = Scene::default();
        for mut spark in sparks {
            spark.advance(0.016);
            spark.draw(&mut scene);
        }
        assert_eq!(scene.world_effects.len(), 23);
        assert_eq!(
            scene
                .world_effects
                .iter()
                .filter(|s| s.surface[3] == 4.0)
                .count(),
            2
        );
        assert!(scene.instances.iter().all(Vec::is_empty));
    }
    #[test]
    fn impacts_eject_and_expire_deterministically() {
        let mut a: Vec<_> = burst(
            Vector3::ZERO,
            Vector3::X,
            Vector3::NEG_X,
            3,
            ImpactSurface::Concrete,
        )
        .collect();
        let b: Vec<_> = burst(
            Vector3::ZERO,
            Vector3::X,
            Vector3::NEG_X,
            3,
            ImpactSurface::Concrete,
        )
        .collect();
        assert_eq!(a[0].velocity, b[0].velocity);
        for s in &mut a {
            s.advance(0.4);
        }
        let mut scene = Scene::default();
        for s in a {
            s.draw(&mut scene);
        }
        assert_eq!(scene.count(), 0);
    }
}
