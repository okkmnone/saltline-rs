//! Common PCG starter shapes and seeded scatter composition.
//! A game's authored prefabs can implement the same GenerateAsset trait.
use glam::{Mat4, Quat, Vec2, Vec3};

use super::{GenerateAsset, GeneratedAsset, GenerationContext, Quality, materials::CommonMaterial};
use crate::world::scene::Primitive;

/// Reusable primitive-based starters with no mission, map or gameplay meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasicShape {
    Block,
    Column,
    Boulder,
}

/// A complete material and dimensions specification for simple PCG props.
#[derive(Clone, Copy, Debug)]
pub struct BasicPrefab {
    pub shape: BasicShape,
    pub size: Vec3,
    pub material: CommonMaterial,
}

impl GenerateAsset for BasicPrefab {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut result = GeneratedAsset::default();
        if !self.size.is_finite() || self.size.min_element() <= 0.0 {
            return result;
        }
        let material = self.material.sample();
        let shape = match self.shape {
            BasicShape::Block => Primitive::Box,
            BasicShape::Column => Primitive::Cylinder,
            BasicShape::Boulder => Primitive::Sphere,
        };
        result.add_surface(
            shape,
            Vec3::ZERO,
            self.size,
            Quat::IDENTITY,
            material.color,
            material.surface,
        );
        if matches!(self.shape, BasicShape::Boulder) && ctx.quality != Quality::Low {
            for _ in 0..ctx.quality.detail() {
                let dir = Vec3::new(ctx.f32(-1.0, 1.0), ctx.f32(-1.0, 1.0), ctx.f32(-1.0, 1.0))
                    .normalize_or_zero();
                let position = dir * self.size * 0.32;
                result.add_surface(
                    Primitive::Sphere,
                    position,
                    self.size * ctx.f32(0.19, 0.28),
                    Quat::IDENTITY,
                    material.color,
                    material.surface,
                );
            }
        }
        result
    }
}

/// A bounded, deterministic scatter of any author-supplied GenerateAsset prefab.
#[derive(Clone, Copy, Debug)]
pub struct ScatterRegion {
    pub center: Vec3,
    pub half_extents: Vec2,
    pub instances: u32,
    pub min_scale: f32,
    pub max_scale: f32,
}

impl ScatterRegion {
    /// Generate at most 1024 transforms and 16,384 parts, with no map assumptions.
    pub fn generate<G: GenerateAsset>(
        self,
        prefab: &G,
        seed: u64,
        quality: Quality,
    ) -> GeneratedAsset {
        let mut result = GeneratedAsset::default();
        if !self.center.is_finite()
            || !self.half_extents.is_finite()
            || self.half_extents.min_element() < 0.0
            || !self.min_scale.is_finite()
            || !self.max_scale.is_finite()
            || self.min_scale <= 0.0
            || self.min_scale > self.max_scale
            || self.max_scale > 100.0
        {
            return result;
        }
        let mut ctx = GenerationContext::seeded(seed, quality);
        let source = prefab.generate(&mut ctx.fork());
        if source.is_empty() {
            return result;
        }
        let capacity = self.instances.min(1024).min((16_384 / source.len()) as u32);
        for _ in 0..capacity {
            let x = if self.half_extents.x == 0.0 {
                0.0
            } else {
                ctx.f32(-self.half_extents.x, self.half_extents.x)
            };
            let z = if self.half_extents.y == 0.0 {
                0.0
            } else {
                ctx.f32(-self.half_extents.y, self.half_extents.y)
            };
            let scale = if self.min_scale == self.max_scale {
                self.min_scale
            } else {
                ctx.f32(self.min_scale, self.max_scale)
            };
            let rotation = Quat::from_rotation_y(ctx.f32(0.0, std::f32::consts::TAU));
            let transform = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                rotation,
                self.center + Vec3::new(x, 0.0, z),
            );
            result.append(&source, transform);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_shapes_and_quality_tiers_are_reusable() {
        for shape in [BasicShape::Block, BasicShape::Column, BasicShape::Boulder] {
            let prefab = BasicPrefab {
                shape,
                size: Vec3::splat(2.0),
                material: CommonMaterial::Stone,
            };
            let model = super::super::generate(&prefab, 17, Quality::Low);
            assert_eq!(model.len(), 1);
            assert_eq!(model.parts[0].surface.pattern, 0.0);
        }
    }

    #[test]
    fn scatter_uses_seed_and_stays_inside_bounded_region() {
        let prefab = BasicPrefab {
            shape: BasicShape::Block,
            size: Vec3::splat(1.0),
            material: CommonMaterial::Wood,
        };
        let region = ScatterRegion {
            center: Vec3::new(5.0, 0.0, 7.0),
            half_extents: Vec2::new(2.0, 3.0),
            instances: 15,
            min_scale: 0.8,
            max_scale: 1.2,
        };
        let a = region.generate(&prefab, 123, Quality::Low);
        let b = region.generate(&prefab, 123, Quality::Low);
        let c = region.generate(&prefab, 124, Quality::Low);
        assert_eq!(a.len(), 15);
        assert_eq!(a.parts[0].transform, b.parts[0].transform);
        assert_ne!(a.parts[0].transform, c.parts[0].transform);
        for part in a.parts {
            let pos = part.transform.w_axis.truncate();
            assert!((3.0..=7.0).contains(&pos.x));
            assert!((4.0..=10.0).contains(&pos.z));
        }
    }
}
