//! Source edge-directed final AA and stateless camera-motion reprojection.
use super::atmosphere::{bind, buf, draw, pipeline, target, tex};
use crate::world::scene::Camera;
use glam::Mat4;

fn shader(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("source camera blur and FXAA"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/post_aa.wgsl").into()),
    })
}
fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}
pub(super) struct MotionSettings {
    pub uniform: wgpu::Buffer,
    previous: Option<(Mat4, f32)>,
    pub enabled: bool,
}
impl MotionSettings {
    pub fn new(device: &wgpu::Device) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera motion matrices"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            uniform,
            previous: None,
            enabled: true,
        }
    }
    pub fn reset(&mut self) {
        self.previous = None;
    }
    pub fn update(&mut self, queue: &wgpu::Queue, camera: Camera, aspect: f32, time: f32) {
        let vp = camera.view_projection(aspect);
        let (previous, shutter) = self.previous.map_or((vp, 0.0), |(prev, t)| {
            let dt = time - t;
            (
                prev,
                if self.enabled && dt > 0.0 && dt < 0.25 {
                    (1.0 / 190.0 / dt.max(0.001)).min(0.5)
                } else {
                    0.0
                },
            )
        });
        let mut values = [0.0_f32; 36];
        values[..16].copy_from_slice(&vp.inverse().to_cols_array());
        values[16..32].copy_from_slice(&previous.to_cols_array());
        values[32] = shutter;
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&values));
        self.previous = Some((vp, time));
    }
}
pub(super) struct MotionPass {
    pub output: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
}
impl MotionPass {
    pub fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        source: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        uniform: &wgpu::Buffer,
    ) -> Self {
        let format = wgpu::TextureFormat::Rgba16Float;
        let output = target(device, size, format, "motion-blurred HDR");
        let pipeline = pipeline(device, &shader(device), "fs_motion", format, None);
        let sampler = sampler(device);
        let bind = bind(
            device,
            &pipeline,
            &[
                tex(0, source),
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                tex(2, depth),
                buf(3, uniform),
            ],
        );
        Self {
            output,
            pipeline,
            bind,
        }
    }
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder) {
        draw(encoder, &self.pipeline, &self.bind, &self.output, None);
    }
}
/// Display-space finishing parameters independent of render-target lifetime.
pub(super) struct PostAaSettings {
    pub uniform: wgpu::Buffer,
}
impl PostAaSettings {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("final AA grain and sharpening"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
    pub fn update(
        &self,
        queue: &wgpu::Queue,
        time: f32,
        grade: crate::world::scene::ColorGrade,
        height: u32,
    ) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&[
                time,
                grade.film_grain.max(0.0),
                grade.sharpen.max(0.0),
                height as f32,
            ]),
        );
    }
}
pub(super) struct PostAa {
    pub graded: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
}
impl PostAa {
    pub fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        format: wgpu::TextureFormat,
        uniform: &wgpu::Buffer,
    ) -> Self {
        let graded = target(
            device,
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            "encoded LDR and luma before FXAA",
        );
        let entry = if format.is_srgb() {
            "fs_fxaa_srgb"
        } else {
            "fs_fxaa_unorm"
        };
        let pipeline = pipeline(device, &shader(device), entry, format, None);
        let sampler = sampler(device);
        let bind = bind(
            device,
            &pipeline,
            &[
                tex(0, &graded),
                buf(4, uniform),
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        );
        Self {
            graded,
            pipeline,
            bind,
        }
    }
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
        draw(encoder, &self.pipeline, &self.bind, output, None);
    }
}

#[cfg(test)]
#[path = "post_aa_tests.rs"]
mod tests;
