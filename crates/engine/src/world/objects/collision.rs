//! Object-owned static collision geometry shared with native movement behaviours.
use super::super::{
    physics::{Aabb, CollisionWorld},
    scene::{Primitive, Scene, Surface},
};
use glam::{Mat4, Vec3};
use std::sync::Arc;

/// Share an immutable collision world across the scene and native behaviours.
///
/// This component is attached to the level GameObject, while scene resources
/// hold an Arc clone for read-only access during a fixed-step update.
#[derive(Clone)]
pub struct CollisionGeometry {
    pub world: Arc<CollisionWorld>,
}
impl CollisionGeometry {
    pub fn new(world: CollisionWorld) -> Self {
        Self {
            world: Arc::new(world),
        }
    }
    pub fn shared(world: Arc<CollisionWorld>) -> Self {
        Self { world }
    }
}

/// Object-owned mesh collision. Auto-derived from each attached SceneGeometry.
/// When a procedural asset changes, replacing its geometry regenerates these
/// bounds. Arbitrary world transforms are applied at the point of collision
/// world collection; there are no per-model hardcoded collision coordinates.
/// General-purpose coverage statistics for GameObject-owned static geometry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColliderCoverage {
    pub visual_objects: usize,
    pub generated_colliders: usize,
    pub shapes: usize,
    pub excluded_visual_only: usize,
    pub missing: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Collider {
    /// Immutable local-space primitive/mesh envelopes, **not** one giant
    /// object's bounding box (which would block passages between submeshes).
    pub shapes: Vec<Aabb>,
    pub ray_surfaces: Vec<Aabb>,
}

impl Collider {
    /// Build colliders from physically significant primitive envelopes.
    /// Tiny painted marks, fine rail ridges, water sheets and particles
    /// do not become physical walls. Game-authored solids can override the
    /// threshold by explicitly attaching their own Collider component.
    pub fn from_scene(scene: &Scene) -> Self {
        let mesh_bounds: [Option<Aabb>; Primitive::CUSTOM_COUNT] = std::array::from_fn(|i| {
            let Some(mesh) = scene
                .visual_assets
                .as_ref()
                .and_then(|assets| assets.custom_meshes.get(i))
                .and_then(Option::as_ref)
            else {
                return scene.custom_mesh_bounds[i];
            };
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = Vec3::splat(f32::NEG_INFINITY);
            for vert in &mesh.vertices {
                let p = Vec3::from_array(vert.position);
                if !p.is_finite() {
                    return None;
                }
                lo = lo.min(p);
                hi = hi.max(p);
            }
            (lo.is_finite() && hi.is_finite()).then_some(Aabb {
                min: lo,
                max: hi,
                surface: Surface::DEFAULT,
            })
        });
        let mut shapes = Vec::new();
        let mut ray_surfaces = Vec::new();
        for (index, instances) in scene.instances.iter().enumerate() {
            let mesh = if index <= Primitive::Sphere.index() {
                Some(Aabb::center_size(Vec3::ZERO, Vec3::ONE))
            } else {
                mesh_bounds.get(index - 3).copied().flatten()
            };
            let Some(mesh) = mesh else {
                continue;
            };
            for instance in instances {
                // UI, virtual FPP models, emission and particles belong to
                // rendering, not environment physics.
                let pattern = instance.surface[3];
                if (pattern - 5.0).abs() < 0.1 || (18.0..19.5).contains(&pattern) {
                    continue;
                }
                let mat = Mat4::from_cols_array_2d(&instance.model);
                let Some(bounds) = transform_bounds(mesh, mat) else {
                    continue;
                };
                let size = bounds.max - bounds.min;
                let [roughness, metallic, wetness, pattern] = instance.surface;
                let bounds = Aabb {
                    surface: Surface::new(roughness, metallic, wetness, pattern),
                    ..bounds
                };
                if bounds.surface == Surface::OPTIC {
                    ray_surfaces.push(bounds);
                    continue;
                }
                // Exclude decals/paper marks and hairline pipe ridges.
                if size.y < 0.18
                    || size.x < 0.10
                    || size.z < 0.10
                    || size.x * size.z < 0.04
                    || size.max_element() > 500.0
                {
                    continue;
                }
                shapes.push(bounds);
            }
        }
        Self {
            shapes,
            ray_surfaces,
        }
    }

    /// Append current-world-space AABBs. Rotation is conservatively handled
    /// by transforming eight corners, not by assuming a zero rotation.
    pub fn append_to_world(&self, matrix: Mat4, dst: &mut CollisionWorld) {
        for bound in &self.shapes {
            if let Some(world) = transform_bounds(*bound, matrix) {
                dst.boxes.push(world);
            }
        }
        dst.ray_surfaces.extend(
            self.ray_surfaces
                .iter()
                .filter_map(|bounds| transform_bounds(*bounds, matrix)),
        );
    }
}

fn transform_bounds(bounds: Aabb, matrix: Mat4) -> Option<Aabb> {
    if !matrix.is_finite() {
        return None;
    }
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for x in [bounds.min.x, bounds.max.x] {
        for y in [bounds.min.y, bounds.max.y] {
            for z in [bounds.min.z, bounds.max.z] {
                let pos = matrix.transform_point3(Vec3::new(x, y, z));
                if !pos.is_finite() {
                    return None;
                }
                lo = lo.min(pos);
                hi = hi.max(pos);
            }
        }
    }
    Some(Aabb {
        min: lo,
        max: hi,
        surface: bounds.surface,
    })
}

#[cfg(test)]
mod collider_tests {
    use super::*;
    use crate::world::scene::{Color, Surface};
    use glam::Quat;

    #[test]
    fn from_scene_uses_each_primitive_not_a_single_blocking_bounds() {
        let mut scene = Scene::default();
        scene.cuboid(
            Vec3::new(-4.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 2.0),
            Color::hex(0xaaaaaa),
        );
        scene.cuboid(
            Vec3::new(4.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 2.0),
            Color::hex(0xaaaaaa),
        );
        scene.add_surface(
            Primitive::Box,
            Vec3::ZERO,
            Vec3::new(20.0, 0.02, 20.0),
            Quat::IDENTITY,
            Color::hex(0xffffff),
            Surface::ASPHALT,
        );
        scene.add_surface(
            Primitive::Box,
            Vec3::new(0.0, 1.0, 4.0),
            Vec3::splat(2.0),
            Quat::IDENTITY,
            Color::hex(0x456a70),
            Surface::new(0.66, 0.22, 0.68, 20.0),
        );
        let collider = Collider::from_scene(&scene);
        assert_eq!(collider.shapes.len(), 3);
        let mut world = CollisionWorld::default();
        collider.append_to_world(Mat4::IDENTITY, &mut world);
        assert!(!world.blocked(Vec3::ZERO, 0.32, 1.8));
        assert!(world.blocked(Vec3::new(4.0, 0.0, 0.0), 0.32, 1.8));
        assert!(world.blocked(Vec3::new(0.0, 0.0, 4.0), 0.32, 1.8));
    }
    #[test]
    fn scene_geometry_attach_generates_colliders_unless_visual_only() {
        use crate::world::objects::{ObjectWorld, SceneGeometry};
        let mut objects = ObjectWorld::new();
        let id = objects.spawn("Solid test prop");
        let mut scene = Scene::default();
        scene.cuboid(
            Vec3::new(2.0, 1.0, 0.0),
            Vec3::splat(1.0),
            Color::hex(0xdddddd),
        );
        objects
            .get_mut(id)
            .expect("prop")
            .add_component(SceneGeometry::new(scene.clone()));
        assert_eq!(
            objects
                .get_component::<Collider>(id)
                .expect("auto collider")
                .shapes
                .len(),
            1
        );
        let mut physics = objects.bake_colliders(&CollisionWorld::default());
        assert!(physics.blocked(Vec3::new(2.0, 0.0, 0.0), 0.3, 1.8));
        objects.get_mut(id).expect("prop").transform.position += Vec3::X * 10.0;
        physics = objects.bake_colliders(&CollisionWorld::default());
        assert!(!physics.blocked(Vec3::new(2.0, 0.0, 0.0), 0.3, 1.8));
        assert!(physics.blocked(Vec3::new(12.0, 0.0, 0.0), 0.3, 1.8));
        objects
            .get_mut(id)
            .expect("prop")
            .add_component(SceneGeometry::new(scene).visual_only());
        assert!(objects.get_component::<Collider>(id).is_none());
        assert!(
            objects
                .bake_colliders(&CollisionWorld::default())
                .boxes
                .is_empty()
        );
    }

    #[test]
    fn transformed_colliders_follow_model_rotation_and_translation() {
        let mut scene = Scene::default();
        scene.cuboid(Vec3::ZERO, Vec3::new(2.0, 2.0, 1.0), Color::hex(0xffffff));
        let collider = Collider::from_scene(&scene);
        let mut world = CollisionWorld::default();
        let transform = Mat4::from_rotation_translation(
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(5.0, 1.0, -3.0),
        );
        collider.append_to_world(transform, &mut world);
        assert!(world.blocked(Vec3::new(5.0, 0.0, -3.0), 0.25, 1.8));
        assert!(!world.blocked(Vec3::ZERO, 0.25, 1.8));
    }
}
