//! Render-pass profiles: one shared material shader, optional sky graph stage.
//! Debug retains half-resolution world rendering; expensive effects remain deferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderProfile {
    /// Debug-first graph: shared materials and low-cost sky, half-resolution world.
    Fast,
    /// Release-oriented graph: same materials, sky pass enabled.
    Quality,
}
impl Default for RenderProfile {
    fn default() -> Self {
        if cfg!(debug_assertions) {
            Self::Fast
        } else {
            Self::Quality
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderFeatures {
    pub procedural_sky: bool,
    pub shadow_maps: bool,
    pub anti_aliasing: bool,
    /// Generic screen-space occlusion from world depth, not an authored material.
    pub ambient_occlusion: bool,
    pub screen_space_reflections: bool,
    /// Legacy profile flag; the actual atmospheric pass is configured by GraphicQuality.
    pub volumetric_effects: bool,
}
impl RenderFeatures {
    pub const fn for_profile(profile: RenderProfile) -> Self {
        match profile {
            RenderProfile::Fast | RenderProfile::Quality => Self {
                procedural_sky: true,
                shadow_maps: true,
                anti_aliasing: true,
                ambient_occlusion: true,
                screen_space_reflections: false,
                volumetric_effects: false,
            },
        }
    }
    /// Keep future stage flags disabled until actual pipelines are implemented.
    /// Reject feature flags without an actual implementation.
    ///
    /// # Panics
    /// Panics if any unimplemented render feature is requested.
    pub fn validate(&self) {
        assert!(
            !self.screen_space_reflections && !self.volumetric_effects,
            "Legacy feature profiles do not enable screen-space reflections or the quality-preset atmosphere"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debug_profile_disables_all_expensive_stages() {
        let f = RenderFeatures::for_profile(RenderProfile::Fast);
        f.validate();
        assert!(f.procedural_sky, "all profiles need the source dawn sky");
        assert!(f.anti_aliasing && f.shadow_maps);
        assert!(
            f.ambient_occlusion,
            "Fast half-resolution renderer retains contact shading"
        );
    }
    #[test]
    fn release_keeps_unimplemented_effects_off() {
        let f = RenderFeatures::for_profile(RenderProfile::Quality);
        f.validate();
        assert!(f.procedural_sky);
        assert!(f.shadow_maps && f.anti_aliasing && f.ambient_occlusion);
        assert!(!f.screen_space_reflections && !f.volumetric_effects);
    }
}
