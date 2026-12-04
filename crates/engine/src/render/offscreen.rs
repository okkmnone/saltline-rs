//! Offscreen screenshot capture using the same WGPU passes as the game window.
//! Reads only our own render target; never captures the Windows desktop.
use super::{
    graphics::{Graphics, make_depth},
    msaa,
    profile::{RenderFeatures, RenderProfile},
    quality::GraphicQuality,
};
use crate::{
    presentation::ui::Ui,
    world::scene::{Camera, Scene},
};
use std::{fs, io::BufWriter, path::Path, time::Duration};

/// Native-resolution image capture without a window or desktop access.
pub struct ScreenshotRenderer {
    graphics: Graphics,
    color: wgpu::Texture,
    depth: wgpu::TextureView,
    width: u32,
    height: u32,
    adapter_name: String,
}

impl ScreenshotRenderer {
    pub async fn new(width: u32, height: u32) -> Result<Self, String> {
        Self::with_scale(
            width,
            height,
            crate::platform::config::Config::default().render_scale,
        )
        .await
    }
    /// Capture with an explicit world scale while retaining full-resolution text/UI.
    pub async fn with_scale(width: u32, height: u32, scale: f32) -> Result<Self, String> {
        Self::with_features(
            width,
            height,
            scale,
            RenderFeatures::for_profile(RenderProfile::default()),
        )
        .await
    }

    pub async fn with_features(
        width: u32,
        height: u32,
        scale: f32,
        features: RenderFeatures,
    ) -> Result<Self, String> {
        Self::build(width, height, scale, features, None).await
    }
    /// WGPU image capture using the same quality/preset path as the real window.
    pub async fn with_graphic_quality(
        width: u32,
        height: u32,
        quality: GraphicQuality,
    ) -> Result<Self, String> {
        let preset = quality.preset();
        let mut features = RenderFeatures::for_profile(RenderProfile::Quality);
        features.ambient_occlusion = preset.ambient_occlusion;
        Self::build(width, height, preset.render_scale, features, Some(quality)).await
    }
    /// Bounded diagnostic comparison of the same preset with bloom off/on.
    pub async fn with_graphic_quality_bloom(
        width: u32,
        height: u32,
        quality: GraphicQuality,
        bloom_enabled: bool,
    ) -> Result<Self, String> {
        let preset = quality.preset();
        let mut features = RenderFeatures::for_profile(RenderProfile::Quality);
        features.ambient_occlusion = preset.ambient_occlusion;
        Self::build_with_bloom(
            width,
            height,
            preset.render_scale,
            features,
            Some(quality),
            Some(bloom_enabled),
        )
        .await
    }

    async fn build(
        width: u32,
        height: u32,
        scale: f32,
        features: RenderFeatures,
        quality: Option<GraphicQuality>,
    ) -> Result<Self, String> {
        Self::build_with_bloom(width, height, scale, features, quality, None).await
    }

    async fn build_with_bloom(
        width: u32,
        height: u32,
        scale: f32,
        features: RenderFeatures,
        quality: Option<GraphicQuality>,
        bloom_enabled: Option<bool>,
    ) -> Result<Self, String> {
        features.validate();
        if width == 0 || height == 0 || width > 7680 || height > 4320 {
            return Err("Unsupported screenshot size".into());
        }
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| format!("No GPU adapter: {e}"))?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: msaa::required_features(&adapter),
                ..Default::default()
            })
            .await
            .map_err(|e| format!("GPU device: {e}"))?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Agent harness offscreen screenshot"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = make_depth(&device, width, height);
        let sampling = quality.map_or(msaa::Sampling::SINGLE, |q| {
            msaa::Sampling::for_adapter(
                &adapter,
                msaa::Formats::new(wgpu::TextureFormat::Rgba16Float),
                q.preset().msaa_samples,
            )
        });
        if let Some(q) = quality {
            println!(
                "MSAA requested {}, actual {}, depth replay {}, anisotropy {}",
                q.preset().msaa_samples,
                sampling.samples,
                sampling.replay_depth(),
                msaa::anisotropy(&adapter, 8)
            );
        }
        let graphics = match quality {
            Some(q) => Graphics::with_graphic_quality_bloom(
                device,
                queue,
                format,
                scale,
                q,
                bloom_enabled.unwrap_or(q.preset().bloom),
                sampling,
                msaa::anisotropy(&adapter, 8),
            ),
            None => Graphics::with_features(device, queue, format, scale, features),
        };
        Ok(Self {
            graphics,
            color,
            depth,
            width,
            height,
            adapter_name,
        })
    }

    /// Use the same independent motion switch as the desktop renderer.
    pub fn set_motion_blur(&mut self, enabled: bool) {
        self.graphics.set_motion_blur(enabled);
    }
    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }
    pub const fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Advance the offscreen render's temporal state without saving pixels.
    pub fn render_frame(&mut self, scene: &Scene, camera: Camera, ui: &Ui) -> Result<(), String> {
        if ui.width as u32 != self.width || ui.height as u32 != self.height {
            return Err("HUD size and screenshot target differ".into());
        }
        let view = self
            .color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let command = self.graphics.encode(
            scene,
            camera,
            ui,
            &view,
            &self.depth,
            self.width,
            self.height,
        );
        let submission = self.graphics.queue.submit([command]);
        self.graphics
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(15)),
            })
            .map_err(|e| format!("GPU screenshot poll: {e}"))?;
        Ok(())
    }

    /// Measures synchronous frame submission and GPU completion, without PNG readback.
    /// Includes CPU instance uploads and WGPU driver overhead, not shader-only GPU time.
    pub fn benchmark_frames(
        &mut self,
        scene: &Scene,
        camera: Camera,
        ui: &Ui,
        frames: u32,
    ) -> Result<Duration, String> {
        if frames == 0 || frames > 120 {
            return Err("Benchmark frames must be 1..=120".into());
        }
        if ui.width as u32 != self.width || ui.height as u32 != self.height {
            return Err("Benchmark HUD dimensions must match the render target".into());
        }
        let view = self
            .color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let start = std::time::Instant::now();
        for _ in 0..frames {
            let command = self.graphics.encode(
                scene,
                camera,
                ui,
                &view,
                &self.depth,
                self.width,
                self.height,
            );
            self.graphics.queue.submit([command]);
            self.graphics
                .device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(15)),
                })
                .map_err(|e| format!("GPU benchmark poll: {e}"))?;
        }
        Ok(start.elapsed())
    }

    /// Render geometry + actual text/HUD to a PNG without creating a native window.
    pub fn capture_png(
        &mut self,
        scene: &Scene,
        camera: Camera,
        ui: &Ui,
        path: &Path,
    ) -> Result<(), String> {
        if ui.width as u32 != self.width || ui.height as u32 != self.height {
            return Err("HUD size and screenshot target differ".into());
        }
        let texture_view = self
            .color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let draw = self.graphics.encode(
            scene,
            camera,
            ui,
            &texture_view,
            &self.depth,
            self.width,
            self.height,
        );
        let bytes_per_row = self.width * 4;
        let alignment = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let aligned_row = bytes_per_row.div_ceil(alignment) * alignment;
        let buffer_size = u64::from(aligned_row) * u64::from(self.height);
        let staging = self.graphics.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Offscreen pixel readback, never desktop memory"),
            size: buffer_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut copier =
            self.graphics
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Readback screenshot pixels"),
                });
        copier.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(aligned_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.graphics.queue.submit([draw, copier.finish()]);
        let slice = staging.slice(..);
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        slice.map_async(wgpu::MapMode::Read, move |status| {
            let _ = send.send(status.map_err(|e| e.to_string()));
        });
        self.graphics
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(15)),
            })
            .map_err(|e| format!("GPU readback wait: {e}"))?;
        recv.recv_timeout(Duration::from_secs(2))
            .map_err(|e| format!("GPU readback channel: {e}"))?
            .map_err(|e| format!("GPU mapping failed: {e}"))?;
        let mapped = slice.get_mapped_range().map_err(|e| e.to_string())?;
        let mut raw = vec![0u8; (u64::from(bytes_per_row) * u64::from(self.height)) as usize];
        for row in 0..self.height as usize {
            let src = row * aligned_row as usize;
            let dst = row * bytes_per_row as usize;
            raw[dst..dst + bytes_per_row as usize]
                .copy_from_slice(&mapped[src..src + bytes_per_row as usize]);
        }
        drop(mapped);
        staging.unmap();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Create screenshot directory: {e}"))?;
        }
        let writer =
            BufWriter::new(fs::File::create(path).map_err(|e| format!("Create screenshot: {e}"))?);
        let mut encoder = png::Encoder::new(writer, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut png = encoder
            .write_header()
            .map_err(|e| format!("PNG header: {e}"))?;
        png.write_image_data(&raw)
            .map_err(|e| format!("PNG data: {e}"))?;
        Ok(())
    }
}
