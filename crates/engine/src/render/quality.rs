//! Browser-derived graphics quality presets, owned by the engine.
//!
//! Saltline's source includes {test, low, medium, high, ultra}. MSAA is negotiated
//! with the adapter; camera motion blur follows the source quality presets.
use serde::Deserialize;

/// Five quality levels offered to games and tooling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicQuality {
    /// Source screenshot/testing preset, independent of build profile.
    Test,
    /// Scaled world rendering, reduced rain and reduced environmental work.
    Low,
    /// Balanced native effects, mid-resolution world.
    Medium,
    /// Full-sized world, source-grade shadow texture target.
    #[default]
    High,
    /// Highest source texture/atmosphere budgets.
    Ultra,
}

/// Numeric settings taken from the browser's Pr presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphicQualityPreset {
    pub render_scale: f32,
    pub msaa_samples: u32,
    pub shadow_resolution: u32,
    pub texture_resolution: u32,
    pub volumetric_steps: u32,
    pub ambient_occlusion: bool,
    pub planar_reflection_scale: f32,
    pub bloom: bool,
    pub motion_blur: bool,
    pub rain_density: f32,
}

impl GraphicQuality {
    pub const ALL: [Self; 5] = [Self::Test, Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Test => "test",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    /// Source zy(): select medium for software and non-Arc Intel renderers;
    /// mobile/touch-sized devices select low. Explicit settings win.
    pub fn automatic_for_renderer(name: &str, mobile: bool) -> Self {
        if mobile {
            return Self::Low;
        }
        let name = name.to_ascii_lowercase();
        if [
            "swiftshader",
            "llvmpipe",
            "software",
            "mali",
            "adreno",
            "powervr",
        ]
        .iter()
        .any(|tag| name.contains(tag))
            || (name.contains("intel") && !name.contains("arc"))
        {
            Self::Medium
        } else {
            Self::High
        }
    }

    /// Probe a native adapter before game asset generation; no logical device
    /// or textures are allocated here. Keep the deterministic desktop fallback.
    pub fn detect_native() -> Self {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }));
        adapter.map_or(Self::High, |a| {
            let info = a.get_info();
            if info.device_type == wgpu::DeviceType::Cpu {
                Self::Medium
            } else {
                Self::automatic_for_renderer(
                    &info.name,
                    cfg!(any(target_os = "android", target_os = "ios")),
                )
            }
        })
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Test => 0,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::Ultra => 4,
        }
    }

    /// All five source quality presets render linear HDR before post-processing.
    pub const fn hdr_scene(self) -> bool {
        true
    }

    /// Source spiral SSAO sample budget; Low's AO pass is disabled.
    pub const fn ao_taps(self) -> u32 {
        match self {
            Self::Test | Self::Low => 8,
            Self::Medium | Self::High => 12,
            Self::Ultra => 16,
        }
    }

    /// Browser qy() uses ten filter taps only at Low and sixteen otherwise.
    pub const fn shadow_filter_taps(self) -> u32 {
        match self {
            Self::Low => 10,
            _ => 16,
        }
    }

    /// Source internal-render pixel caps, applied to physical drawable pixels.
    pub const fn pixel_budget(self) -> u32 {
        match self {
            Self::Low => 1_000_000,
            Self::Medium => 1_500_000,
            Self::Test | Self::High => 2_300_000,
            Self::Ultra => 3_700_000,
        }
    }

    pub const fn preset(self) -> GraphicQualityPreset {
        match self {
            Self::Test => GraphicQualityPreset {
                render_scale: 1.0,
                msaa_samples: 0,
                shadow_resolution: 1024,
                texture_resolution: 256,
                volumetric_steps: 10,
                ambient_occlusion: true,
                planar_reflection_scale: 0.5,
                bloom: true,
                motion_blur: false,
                rain_density: 0.4,
            },
            Self::Low => GraphicQualityPreset {
                render_scale: 0.70,
                msaa_samples: 0,
                shadow_resolution: 2048,
                texture_resolution: 512,
                volumetric_steps: 12,
                ambient_occlusion: false,
                planar_reflection_scale: 0.0,
                bloom: true,
                motion_blur: false,
                rain_density: 0.5,
            },
            Self::Medium => GraphicQualityPreset {
                render_scale: 0.85,
                msaa_samples: 2,
                shadow_resolution: 2048,
                texture_resolution: 1024,
                volumetric_steps: 16,
                ambient_occlusion: true,
                planar_reflection_scale: 0.5,
                bloom: true,
                motion_blur: false,
                rain_density: 0.8,
            },
            Self::High => GraphicQualityPreset {
                render_scale: 1.0,
                msaa_samples: 4,
                shadow_resolution: 4096,
                texture_resolution: 1024,
                volumetric_steps: 24,
                ambient_occlusion: true,
                planar_reflection_scale: 0.5,
                bloom: true,
                motion_blur: true,
                rain_density: 1.0,
            },
            Self::Ultra => GraphicQualityPreset {
                render_scale: 1.0,
                msaa_samples: 4,
                shadow_resolution: 4096,
                texture_resolution: 2048,
                volumetric_steps: 40,
                ambient_occlusion: true,
                planar_reflection_scale: 1.0,
                bloom: true,
                motion_blur: true,
                rain_density: 1.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_quality_presets_are_five_distinct_tiers() {
        assert_eq!(GraphicQuality::default(), GraphicQuality::High);
        assert_eq!(GraphicQuality::ALL.len(), 5);
        assert_eq!(GraphicQuality::Low.preset().render_scale, 0.70);
        assert_eq!(GraphicQuality::Medium.preset().msaa_samples, 2);
        assert_eq!(GraphicQuality::High.preset().shadow_resolution, 4096);
        assert_eq!(GraphicQuality::Ultra.preset().texture_resolution, 2048);
        assert_eq!(GraphicQuality::Ultra.preset().volumetric_steps, 40);
        assert_eq!(
            GraphicQuality::ALL.map(GraphicQuality::ao_taps),
            [8, 8, 12, 12, 16]
        );
        assert!(GraphicQuality::Low.hdr_scene());
        assert!(GraphicQuality::Medium.hdr_scene());
        assert!(GraphicQuality::High.hdr_scene());
        assert!(GraphicQuality::Ultra.hdr_scene());
        assert_eq!(GraphicQuality::Low.preset().planar_reflection_scale, 0.0);
        assert_eq!(GraphicQuality::Ultra.preset().planar_reflection_scale, 1.0);
    }
    #[test]
    fn exact_source_pr_table_and_default_selection() {
        let expected = [
            (1.0, 0, 1024, 256, 10, true, 0.5, true, false, 0.4),
            (0.7, 0, 2048, 512, 12, false, 0.0, true, false, 0.5),
            (0.85, 2, 2048, 1024, 16, true, 0.5, true, false, 0.8),
            (1.0, 4, 4096, 1024, 24, true, 0.5, true, true, 1.0),
            (1.0, 4, 4096, 2048, 40, true, 1.0, true, true, 1.0),
        ];
        for (q, e) in GraphicQuality::ALL.into_iter().zip(expected) {
            let p = q.preset();
            assert_eq!(
                (
                    p.render_scale,
                    p.msaa_samples,
                    p.shadow_resolution,
                    p.texture_resolution,
                    p.volumetric_steps,
                    p.ambient_occlusion,
                    p.planar_reflection_scale,
                    p.bloom,
                    p.motion_blur,
                    p.rain_density
                ),
                e
            );
        }
        assert_eq!(
            GraphicQuality::automatic_for_renderer("Intel UHD", false),
            GraphicQuality::Medium
        );
        assert_eq!(
            GraphicQuality::automatic_for_renderer("Intel Arc A770", false),
            GraphicQuality::High
        );
        assert_eq!(
            GraphicQuality::automatic_for_renderer("llvmpipe", false),
            GraphicQuality::Medium
        );
        assert_eq!(
            GraphicQuality::automatic_for_renderer("RTX 2060", false),
            GraphicQuality::High
        );
        assert_eq!(
            GraphicQuality::automatic_for_renderer("RTX 2060", true),
            GraphicQuality::Low
        );
        assert_eq!(GraphicQuality::Test.pixel_budget(), 2_300_000);
    }
    #[test]
    fn deserialize_source_spelling() {
        for (name, expected) in [
            ("\"test\"", GraphicQuality::Test),
            ("\"low\"", GraphicQuality::Low),
            ("\"medium\"", GraphicQuality::Medium),
            ("\"high\"", GraphicQuality::High),
            ("\"ultra\"", GraphicQuality::Ultra),
        ] {
            assert_eq!(
                serde_json::from_str::<GraphicQuality>(name)
                    .expect("valid quality preset spelling"),
                expected
            );
        }
    }
}
