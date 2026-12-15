//! WGPU surface presentation; shared world and HUD passes reside in graphics.rs.
use std::sync::Arc;

use winit::window::Window;

use super::{
    dynamic_resolution::DynamicResolution,
    graphics::{Graphics, make_depth},
    msaa,
};
use crate::{
    error::{EngineError, Result},
    platform::config::Config,
    presentation::ui::Ui,
    world::scene::{Camera, Scene},
};

/// Windowed rendering frontend. The same GPU passes are used for headless screenshots.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    depth: wgpu::TextureView,
    graphics: Graphics,
    dynamic_resolution: DynamicResolution,
    dynamic_resolution_config: bool,
    dynamic_resolution_allowed: bool,
}

impl Renderer {
    pub async fn new(window: Arc<Window>, settings: &Config) -> Result<Self> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| EngineError::Gpu(e.to_string()))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| EngineError::Gpu(e.to_string()))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: msaa::required_features(&adapter),
                ..Default::default()
            })
            .await
            .map_err(|e| EngineError::Gpu(e.to_string()))?;
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if settings.vsync {
                wgpu::PresentMode::Fifo
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let depth = make_depth(&device, config.width, config.height);
        let quality = settings.graphic_quality;
        let sampling = msaa::Sampling::for_adapter(
            &adapter,
            msaa::Formats::new(wgpu::TextureFormat::Rgba16Float),
            quality.preset().msaa_samples,
        );
        if sampling.samples != quality.preset().msaa_samples.max(1) {
            log::error!(
                "MSAA requested {}, actual {}",
                quality.preset().msaa_samples,
                sampling.samples
            );
        }
        let mut graphics = Graphics::with_graphic_quality(
            device,
            queue,
            surface_format,
            settings.render_scale,
            settings.graphic_quality,
            sampling,
            msaa::anisotropy(&adapter, 8),
        );
        graphics.set_motion_blur(settings.motion_blur);
        Ok(Self {
            surface,
            config,
            depth,
            graphics,
            dynamic_resolution: DynamicResolution::new(settings.dynamic_resolution),
            dynamic_resolution_config: settings.dynamic_resolution,
            dynamic_resolution_allowed: true,
        })
    }

    pub fn set_drawable_dpi(&mut self, dpi: f64) {
        self.graphics.set_drawable_dpi(dpi);
    }

    pub fn allow_dynamic_resolution(&mut self, allowed: bool) {
        if self.dynamic_resolution_allowed != allowed {
            self.dynamic_resolution_allowed = allowed;
            self.dynamic_resolution =
                DynamicResolution::new(self.dynamic_resolution_config && allowed);
            self.graphics.set_dynamic_scale(1.0);
        }
    }

    pub fn observe_frame_time(&mut self, seconds: f32) {
        if let Some(scale) = self.dynamic_resolution.observe(seconds) {
            self.graphics.set_dynamic_scale(scale);
        }
    }

    pub fn render_scale(&self) -> f32 {
        self.graphics
            .render_scale(self.config.width, self.config.height)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.graphics.device, &self.config);
        self.depth = make_depth(&self.graphics.device, width, height);
    }

    pub fn render(&mut self, scene: &Scene, camera: Camera, ui: &Ui) -> Result<()> {
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(o)
            | wgpu::CurrentSurfaceTexture::Suboptimal(o) => o,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.resize(self.config.width, self.config.height);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(EngineError::GeneralError("surface validation"));
            }
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let command = self.graphics.encode(
            scene,
            camera,
            ui,
            &view,
            &self.depth,
            self.config.width,
            self.config.height,
        );
        self.graphics.queue.submit([command]);
        self.graphics.queue.present(output);
        Ok(())
    }
}
