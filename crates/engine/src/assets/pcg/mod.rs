//! Deterministic, composable procedural asset generation independent of WGPU.
//! A generated model can be instanced many times without rebuilding its geometry.
pub mod audio;
pub mod materials;
pub mod prefabs;
pub mod rain;
pub mod textures;

use crate::GraphicQuality;
use crate::world::scene::{Color, Instance, Primitive, Scene, Surface};
use glam::{Mat4, Quat, Vec3};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Limits complexity of a generated asset for different hardware targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
}

impl Quality {
    pub fn detail(self) -> u32 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        }
    }
}

impl From<GraphicQuality> for Quality {
    fn from(quality: GraphicQuality) -> Self {
        match quality {
            GraphicQuality::Test | GraphicQuality::Low => Self::Low,
            GraphicQuality::Medium => Self::Medium,
            GraphicQuality::High | GraphicQuality::Ultra => Self::High,
        }
    }
}

/// Stable seed and level of detail passed explicitly to every generator.
pub struct GenerationContext {
    rng: ChaCha8Rng,
    pub quality: Quality,
}

impl GenerationContext {
    pub fn seeded(seed: u64, quality: Quality) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            quality,
        }
    }
    pub fn f32(&mut self, min: f32, max: f32) -> f32 {
        self.rng.random_range(min..max)
    }
    pub fn usize(&mut self, min: usize, max_exclusive: usize) -> usize {
        self.rng.random_range(min..max_exclusive)
    }
    pub fn chance(&mut self, probability: f64) -> bool {
        self.rng.random_bool(probability.clamp(0.0, 1.0))
    }
    pub fn fork(&mut self) -> Self {
        Self::seeded(self.rng.random::<u64>(), self.quality)
    }
}

/// Local geometry and material data of a reusable procedural prefab.
#[derive(Debug, Clone)]
pub struct Part {
    pub shape: Primitive,
    pub transform: Mat4,
    pub color: Color,
    pub emissive: f32,
    pub surface: Surface,
}

#[derive(Debug, Clone, Default)]
pub struct GeneratedAsset {
    pub parts: Vec<Part>,
}

impl GeneratedAsset {
    pub fn add(
        &mut self,
        shape: Primitive,
        position: Vec3,
        size: Vec3,
        rotation: Quat,
        color: Color,
    ) {
        self.parts.push(Part {
            shape,
            transform: Mat4::from_scale_rotation_translation(size, rotation, position),
            color,
            emissive: 0.0,
            surface: Surface::DEFAULT,
        });
    }
    pub fn add_surface(
        &mut self,
        shape: Primitive,
        position: Vec3,
        size: Vec3,
        rotation: Quat,
        color: Color,
        surface: Surface,
    ) {
        self.add(shape, position, size, rotation, color);
        if let Some(part) = self.parts.last_mut() {
            part.surface = surface;
        }
    }
    pub fn box_at(&mut self, pos: Vec3, size: Vec3, color: Color) {
        self.add(Primitive::Box, pos, size, Quat::IDENTITY, color);
    }
    pub fn material_box(&mut self, pos: Vec3, size: Vec3, color: Color, surface: Surface) {
        self.box_at(pos, size, color);
        if let Some(part) = self.parts.last_mut() {
            part.surface = surface;
        }
    }
    pub fn material_cylinder(&mut self, pos: Vec3, r: f32, h: f32, color: Color, surface: Surface) {
        self.cylinder(pos, r, h, color);
        if let Some(part) = self.parts.last_mut() {
            part.surface = surface;
        }
    }
    pub fn cylinder(&mut self, pos: Vec3, r: f32, h: f32, color: Color) {
        self.add(
            Primitive::Cylinder,
            pos,
            Vec3::new(2.0 * r, h, 2.0 * r),
            Quat::IDENTITY,
            color,
        );
    }
    pub fn emissive(
        &mut self,
        shape: Primitive,
        pos: Vec3,
        size: Vec3,
        color: Color,
        intensity: f32,
    ) {
        self.parts.push(Part {
            shape,
            transform: Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, pos),
            color,
            emissive: intensity,
            surface: Surface::DEFAULT,
        });
    }
    pub fn beam(&mut self, start: Vec3, end: Vec3, width: f32, color: Color) {
        let delta = end - start;
        let len = delta.length();
        if len > 1e-5 {
            self.add(
                Primitive::Cylinder,
                (start + end) * 0.5,
                Vec3::new(width, len, width),
                Quat::from_rotation_arc(Vec3::Y, delta / len),
                color,
            );
        }
    }
    pub fn append(&mut self, other: &Self, local: Mat4) {
        self.parts
            .extend(other.parts.iter().cloned().map(|mut part| {
                part.transform = local * part.transform;
                part
            }));
    }
    pub fn instance(&self, scene: &mut Scene, world: Mat4) {
        for part in &self.parts {
            scene.instances[part.shape.index()].push(Instance::with_surface(
                world * part.transform,
                part.color,
                part.emissive,
                part.surface,
            ));
        }
    }
    pub fn len(&self) -> usize {
        self.parts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
}

/// Implement this in game crates to generate a procedural scene element, prop or weapon.
pub trait GenerateAsset {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset;
}

/// Stateless helper that turns any procedural definition into a reusable prefab.
pub fn generate<G: GenerateAsset>(source: &G, seed: u64, quality: Quality) -> GeneratedAsset {
    source.generate(&mut GenerationContext::seeded(seed, quality))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Example;
    impl GenerateAsset for Example {
        fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
            let mut asset = GeneratedAsset::default();
            for _ in 0..5 {
                asset.box_at(
                    Vec3::new(ctx.f32(-2.0, 2.0), 0.0, 0.0),
                    Vec3::ONE,
                    Color::hex(0xffaa22),
                );
            }
            asset
        }
    }
    #[test]
    fn same_seed_generates_same_prefab() {
        let a = generate(&Example, 73, Quality::Low);
        let b = generate(&Example, 73, Quality::Low);
        assert_eq!(a.parts.len(), 5);
        assert_eq!(a.parts[0].transform, b.parts[0].transform);
        assert_ne!(
            a.parts[0].transform,
            generate(&Example, 74, Quality::Low).parts[0].transform
        );
    }
    #[test]
    fn prefab_can_be_instanced_in_multiple_locations() {
        let model = generate(&Example, 1, Quality::Medium);
        let mut scene = Scene::default();
        model.instance(&mut scene, Mat4::IDENTITY);
        model.instance(&mut scene, Mat4::from_translation(Vec3::X));
        assert_eq!(scene.count(), 10);
    }
}
