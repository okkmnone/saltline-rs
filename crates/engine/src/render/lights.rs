//! Bounded, scene-owned point-light uniform shared by all world material instances.
use crate::world::scene::{Camera, Scene};
#[cfg(test)]
use std::mem::size_of;
use wgpu::util::DeviceExt;

const MAX_LIGHTS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuLight {
    position_radius: [f32; 4],
    color_intensity: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuLights {
    lights: [GpuLight; MAX_LIGHTS],
    count: [u32; 4],
}

pub(super) struct LightSystem {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    buffer: wgpu::Buffer,
}
impl LightSystem {
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bounded scene point lights"),
            contents: bytemuck::bytes_of(&GpuLights::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("local-light uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene point-light bind"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            layout,
            bind,
            buffer,
        }
    }

    pub fn update(&self, queue: &wgpu::Queue, scene: &Scene, camera: Camera) {
        let mut lights = GpuLights::default();
        // Prefer the nearest visible fixtures for distant maps and determinism
        // without a costly GPU light-listing or clustered compute pipeline.
        let mut indexed: Vec<_> = scene.point_lights.iter().enumerate().collect();
        indexed.sort_by(|a, b| {
            let da = a.1.position.distance_squared(camera.eye);
            let db = b.1.position.distance_squared(camera.eye);
            da.total_cmp(&db).then_with(|| a.0.cmp(&b.0))
        });
        for (index, (_, light)) in indexed.into_iter().take(MAX_LIGHTS).enumerate() {
            lights.lights[index] = GpuLight {
                position_radius: [
                    light.position.x,
                    light.position.y,
                    light.position.z,
                    light.radius,
                ],
                color_intensity: [
                    light.color.0[0],
                    light.color.0[1],
                    light.color.0[2],
                    light.intensity,
                ],
            };
            lights.count[0] += 1;
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&lights));
    }

    #[cfg(test)]
    pub fn uniform_size() -> usize {
        size_of::<GpuLights>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn point_lights_fit_bounded_gpu_uniform() {
        assert_eq!(LightSystem::uniform_size(), 8 * 32 + 16);
    }
}
