//! Scene attachments are owned by game objects but batched by the existing renderer.
use super::{super::scene::Scene, hierarchy::ObjectWorld};
use glam::Mat4;
use std::sync::Arc;

/// Immutable, reusable procedural geometry owned by a game object.
///
/// Sharing via Arc avoids replicating generated vertex/instance data when
/// multiple objects use the same asset. The renderer remains unaware of
/// object ownership, and can still batch by primitive type.
#[derive(Clone)]
pub struct SceneGeometry {
    pub geometry: Arc<Scene>,
    /// Turn off auto-generated *physical* colliders for non-solid overlays.
    pub collision_enabled: bool,
}
impl SceneGeometry {
    pub fn new(geometry: Scene) -> Self {
        Self {
            geometry: Arc::new(geometry),
            collision_enabled: true,
        }
    }
    pub fn shared(geometry: Arc<Scene>) -> Self {
        Self {
            geometry,
            collision_enabled: true,
        }
    }
    /// Non-solid backdrop, VFX, decals and water remain visible but intangible.
    pub fn visual_only(mut self) -> Self {
        self.collision_enabled = false;
        self
    }
}
impl ObjectWorld {
    pub fn render_into(&self, output: &mut Scene) {
        for (id, object) in &self.objects {
            if self.active_in_hierarchy(id) != Some(true) {
                continue;
            }
            let Some(geometry) = object.get_component::<SceneGeometry>() else {
                continue;
            };
            let Some(matrix) = self.world_matrix(id) else {
                continue;
            };
            if output.visual_assets.is_none() {
                output.visual_assets = geometry.geometry.visual_assets.clone();
            }
            if matrix == Mat4::IDENTITY {
                output.extend(&geometry.geometry);
            } else {
                for (dst, batch) in output
                    .instances
                    .iter_mut()
                    .zip(&geometry.geometry.instances)
                {
                    dst.reserve(batch.len());
                    for instance in batch {
                        let mut transformed = *instance;
                        transformed.model =
                            (matrix * Mat4::from_cols_array_2d(&instance.model)).to_cols_array_2d();
                        dst.push(transformed);
                    }
                }
                output
                    .point_lights
                    .extend(geometry.geometry.point_lights.iter().map(|light| {
                        let mut copied = *light;
                        copied.position = matrix.transform_point3(light.position);
                        copied
                    }));
            }
        }
    }
}
