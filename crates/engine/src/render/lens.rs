//! Source lens dirt generated once, and two separable anamorphic filters.
use std::cell::Cell;

use wgpu::util::DeviceExt;

use super::{
    atmosphere::{bind, buf, draw, pipeline, target, tex},
    bloom::Bloom,
};
pub(super) struct Lens {
    pub dirt: wgpu::TextureView,
    pub streak: wgpu::TextureView,
    scratch: wgpu::TextureView,
    dirt_pipeline: wgpu::RenderPipeline,
    dirt_bind: wgpu::BindGroup,
    streak_pipeline: wgpu::RenderPipeline,
    first: [wgpu::BindGroup; 2],
    second: [wgpu::BindGroup; 2],
    generated: Cell<bool>,
}
fn noise_table() -> Vec<u32> {
    let mut state = 2654435769_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (0..256 * 256)
        .map(|_| {
            let red = next() >> 24;
            next();
            next();
            red
        })
        .collect()
}
impl Lens {
    pub fn new(
        device: &wgpu::Device,
        bloom: &Bloom,
        exposure: &[wgpu::TextureView; 2],
        post: &wgpu::Buffer,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("source lens filters"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/lens.wgsl").into()),
        });
        let hdr = wgpu::TextureFormat::Rgba16Float;
        let dirt = target(
            device,
            (512, 288),
            wgpu::TextureFormat::Rgba8Unorm,
            "procedural lens dirt",
        );
        let source = bloom.streak_source();
        let size = (source.texture().width(), source.texture().height());
        let scratch = target(device, size, hdr, "streak A");
        let streak = target(device, size, hdr, "streak B");
        let dirt_pipeline = pipeline(
            device,
            &shader,
            "fs_dirt",
            wgpu::TextureFormat::Rgba8Unorm,
            None,
        );
        let noise = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("source Oy xorshift red noise"),
            contents: bytemuck::cast_slice(&noise_table()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let dirt_bind = bind(device, &dirt_pipeline, &[buf(5, &noise)]);
        let streak_pipeline = pipeline(device, &shader, "fs_streak", hdr, None);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let make = |input: &wgpu::TextureView, axis: [f32; 4]| {
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("streak direction and cutoff"),
                contents: bytemuck::cast_slice(&axis),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            std::array::from_fn(|i| {
                bind(
                    device,
                    &streak_pipeline,
                    &[
                        tex(0, input),
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        tex(2, &exposure[i]),
                        buf(3, post),
                        buf(4, &uniform),
                    ],
                )
            })
        };
        let first = make(source, [1.5 / size.0 as f32, 2.2, 0.0, 0.0]);
        let second = make(&scratch, [5.0 / size.0 as f32, 0.0, 0.0, 0.0]);
        Self {
            dirt,
            streak,
            scratch,
            dirt_pipeline,
            dirt_bind,
            streak_pipeline,
            first,
            second,
            generated: Cell::new(false),
        }
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, previous: usize) {
        if !self.generated.replace(true) {
            draw(
                encoder,
                &self.dirt_pipeline,
                &self.dirt_bind,
                &self.dirt,
                None,
            );
        }
        draw(
            encoder,
            &self.streak_pipeline,
            &self.first[previous],
            &self.scratch,
            None,
        );
        draw(
            encoder,
            &self.streak_pipeline,
            &self.second[previous],
            &self.streak,
            None,
        );
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn source_noise_is_deterministic() {
        let a = super::noise_table();
        assert_eq!(a.len(), 65536);
        assert_eq!(a, super::noise_table());
        assert!(a.iter().all(|&x| x <= 255));
    }
}
