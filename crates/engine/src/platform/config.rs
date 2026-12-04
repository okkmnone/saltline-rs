use crate::{GraphicQuality, error::Result};

#[macro_export]
macro_rules! default_config_file {
    () => {
        "config.json"
    };
}

/// Window presentation modes supported by the engine; exclusive fullscreen is absent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Windowed,
    FullscreenBorderless,
}

/// Window and performance settings.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct Config {
    pub window_mode: WindowMode,
    pub width: u32,
    pub height: u32,
    pub render_scale: f32,
    /// Adapt the internal scene size to live frame time (never the OS window).
    pub dynamic_resolution: bool,
    /// Browser-compatible five-tier WGPU graphic quality.
    pub graphic_quality: GraphicQuality,
    /// Allow camera motion blur on quality tiers that support it.
    pub motion_blur: bool,
    pub title: String,
    pub vsync: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            window_mode: WindowMode::default(),
            width: 1280,
            height: 720,
            graphic_quality: GraphicQuality::default(),
            motion_blur: GraphicQuality::default().preset().motion_blur,
            render_scale: 1.0,
            dynamic_resolution: true,
            title: "WGPU Application".into(),
            vsync: true,
        }
    }
}

impl Config {
    /// Apply a selected preset consistently to both render and game content.
    pub fn select_quality(&mut self, quality: GraphicQuality) {
        self.graphic_quality = quality;
        self.render_scale = quality.preset().render_scale;
        self.motion_blur = quality.preset().motion_blur;
    }

    /// Native interactive launch: choose from adapter info if no quality is
    /// explicitly supplied. Preserve explicit per-setting overrides.
    pub fn for_native_launch(content: &str) -> Result<Self> {
        let explicit = serde_json::from_str::<serde_json::Value>(content)?;
        let mut config = Self::new(content)?;
        if explicit.get("graphic_quality").is_none() {
            let previous = config.clone();
            config.select_quality(GraphicQuality::detect_native());
            if explicit.get("render_scale").is_some() {
                config.render_scale = previous.render_scale;
            }
            if explicit.get("motion_blur").is_some() {
                config.motion_blur = previous.motion_blur;
            }
        }
        Ok(config)
    }

    pub fn new(content: &str) -> Result<Self> {
        let explicit = serde_json::from_str::<serde_json::Value>(content)?;
        let explicit_render_scale = explicit.get("render_scale").is_some();
        let mut config: Self = serde_json::from_str(content)?;
        if !explicit_render_scale {
            config.render_scale = config.graphic_quality.preset().render_scale;
        }
        if explicit.get("motion_blur").is_none() {
            config.motion_blur = config.graphic_quality.preset().motion_blur;
        }
        config.width = config.width.clamp(320, 7680);
        config.height = config.height.clamp(240, 4320);
        config.render_scale = config.render_scale.clamp(0.5, 1.0);
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_blur_can_be_disabled_independently_of_quality() {
        let config = Config::new(r#"{ "graphic_quality":"high", "motion_blur":false }"#)
            .expect("valid motion blur configuration");
        assert!(!config.motion_blur);
        assert_eq!(config.graphic_quality, GraphicQuality::High);
        assert!(Config::default().motion_blur);
    }
    #[test]
    fn source_quality_name_selects_actual_world_render_scale() {
        for (quality, scale) in [
            ("test", 1.0),
            ("low", 0.70),
            ("medium", 0.85),
            ("high", 1.0),
            ("ultra", 1.0),
        ] {
            let raw = format!(r#"{{"graphic_quality":"{quality}"}}"#);
            let config = Config::new(&raw).expect("quality preset must parse");
            assert!((config.render_scale - scale).abs() < 0.001);
        }
        let override_scale = Config::new(r#"{"graphic_quality":"ultra","render_scale":0.78}"#)
            .expect("explicit scale override");
        assert_eq!(override_scale.render_scale, 0.78);
    }
    #[test]
    fn debug_and_release_default_viewports_use_high_graphics() {
        let cfg = Config::default();
        assert_eq!((cfg.width, cfg.height), (1280, 720));
        assert_eq!(cfg.window_mode, WindowMode::Windowed);
        assert_eq!(
            Config::new("{}")
                .expect("default configuration")
                .window_mode,
            WindowMode::Windowed
        );
        assert_eq!(
            Config::new(r#"{"window_mode":"fullscreen_borderless"}"#)
                .expect("borderless configuration")
                .window_mode,
            WindowMode::FullscreenBorderless
        );
        assert_eq!(cfg.graphic_quality, GraphicQuality::High);
        assert!(cfg.vsync);
        assert_eq!(cfg.render_scale, 1.0);
    }
}
