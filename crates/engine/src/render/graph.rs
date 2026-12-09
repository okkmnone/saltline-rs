//! Profile-based ordering of sky, world, upscale and HUD graph nodes.
use super::profile::{RenderFeatures, RenderProfile};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Sky,
    Shadows,
    Reflections,
    OpaqueWorld,
    Viewmodel,
    CompositeWorld,
    Overlay,
}

#[derive(Clone, Debug)]
pub struct RenderGraph {
    stages: Vec<Stage>,
}

impl Default for RenderGraph {
    fn default() -> Self {
        Self::for_features(RenderFeatures::for_profile(RenderProfile::default()))
    }
}

impl RenderGraph {
    pub fn for_features(features: RenderFeatures) -> Self {
        features.validate();
        let mut stages = Vec::with_capacity(7);
        if features.procedural_sky {
            stages.push(Stage::Sky);
        }
        if features.shadow_maps {
            stages.push(Stage::Shadows);
        }
        stages.extend([
            Stage::Reflections,
            Stage::OpaqueWorld,
            Stage::Viewmodel,
            Stage::CompositeWorld,
            Stage::Overlay,
        ]);
        Self { stages }
    }

    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }

    /// Replace graph ordering while preserving all required passes.
    ///
    /// # Panics
    /// Panics if a required pass is missing or if stages are in an invalid order.
    pub fn set_stages(&mut self, stages: Vec<Stage>) {
        assert!(stages.contains(&Stage::OpaqueWorld));
        assert!(stages.contains(&Stage::Viewmodel));
        assert!(stages.contains(&Stage::CompositeWorld));
        assert!(stages.contains(&Stage::Overlay));
        let world = stages
            .iter()
            .position(|x| *x == Stage::OpaqueWorld)
            .expect("world stage");
        let viewmodel = stages
            .iter()
            .position(|x| *x == Stage::Viewmodel)
            .expect("viewmodel stage");
        let composite = stages
            .iter()
            .position(|x| *x == Stage::CompositeWorld)
            .expect("composite stage");
        let overlay = stages
            .iter()
            .position(|x| *x == Stage::Overlay)
            .expect("overlay stage");
        assert!(world < viewmodel && viewmodel < composite && composite < overlay);
        if let Some(sky) = stages.iter().position(|x| *x == Stage::Sky) {
            assert!(sky < world, "Sky must be before opaque world");
        }
        if let Some(reflect) = stages.iter().position(|x| *x == Stage::Reflections) {
            assert!(
                reflect < world,
                "Reflected scene must be drawn before the main world"
            );
        }
        if let Some(shadow) = stages.iter().position(|x| *x == Stage::Shadows) {
            assert!(
                shadow < world,
                "Shadow depth map must exist before world shading"
            );
        }
        self.stages = stages;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_profiles_order_sky_shadow_world_post_and_overlay() {
        let fast = RenderGraph::for_features(RenderFeatures::for_profile(RenderProfile::Fast));
        let quality =
            RenderGraph::for_features(RenderFeatures::for_profile(RenderProfile::Quality));
        assert_eq!(
            fast.stages(),
            &[
                Stage::Sky,
                Stage::Shadows,
                Stage::Reflections,
                Stage::OpaqueWorld,
                Stage::Viewmodel,
                Stage::CompositeWorld,
                Stage::Overlay
            ]
        );
        assert_eq!(
            quality.stages(),
            &[
                Stage::Sky,
                Stage::Shadows,
                Stage::Reflections,
                Stage::OpaqueWorld,
                Stage::Viewmodel,
                Stage::CompositeWorld,
                Stage::Overlay
            ]
        );
    }
}
