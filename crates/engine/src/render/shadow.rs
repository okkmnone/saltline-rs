//! Generic low-cost directional shadow map for scene-supplied sun vectors.
//! Renders opaque world geometry only; first-person arms never cast into the map.
use std::{borrow::Cow, mem::size_of};

use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use super::mesh::{GpuMesh, Vertex};
use crate::world::scene::{Camera, Scene};

/// Keep the orthographic sun map's sampling grid fixed in world space.
/// Without light-space texel quantization, even sub-centimeter camera
/// movement shifts every shadow edge and causes visible crawling/jitter.
fn stable_shadow_center(eye: Vec3, resolution: u32, sun: Vec3, extent: f32) -> Vec3 {
    let sun = sun.normalize();
    let reference = if sun.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    let right = reference.cross(sun).normalize();
    let up = sun.cross(right);
    let center = Vec3::new(eye.x, 0.0, eye.z);
    let world_texel = 2.0 * extent / resolution as f32;
    let rx = right.dot(center);
    let uy = up.dot(center);
    center
        + right * ((rx / world_texel).round() * world_texel - rx)
        + up * ((uy / world_texel).round() * world_texel - uy)
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowUniform {
    view_proj: [[f32; 4]; 4],
    params: [f32; 4],
}

pub(super) struct ShadowPass {
    texture_view: wgpu::TextureView,
    raw_view: wgpu::TextureView,
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    depth_pipeline: wgpu::RenderPipeline,
    depth_bind: wgpu::BindGroup,
    resolution: u32,
    enabled: bool,
    filter_taps: u32,
}

impl ShadowPass {
    #[allow(dead_code, clippy::too_many_lines)]
    pub fn new(device: &wgpu::Device, high_quality: bool, enabled: bool) -> Self {
        Self::with_resolution(device, if high_quality { 1024 } else { 512 }, enabled)
    }

    #[allow(clippy::too_many_lines)]
    pub fn with_resolution(device: &wgpu::Device, requested: u32, enabled: bool) -> Self {
        let resolution = requested.clamp(256, device.limits().max_texture_dimension_2d);
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow atlas depth"),
            size: wgpu::Extent3d {
                width: resolution,
                height: resolution,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let texture_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let raw_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("raw sun blocker depth"),
                size: depth_texture.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun shadow depth comparison"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sun shadow world-to-light matrix"),
            contents: bytemuck::bytes_of(&ShadowUniform {
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                params: [resolution as f32, 1.0 / resolution as f32, 1.0, 16.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shadow depth sampling layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun shadow texture, compare sampler and matrix"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&raw_view),
                },
            ],
        });
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun depth-only uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let depth_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun depth-only matrix bind"),
            layout: &light_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sun shadow depth-only shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/shadow.wgsl"))),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sun shadow depth-only pipeline layout"),
            bind_group_layouts: &[Some(&light_layout)],
            immediate_size: 0,
        });
        let depth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("directional world sun shadow casters"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<crate::world::scene::Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4],
                    }),
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_depth"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::R32Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::RED,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            texture_view,
            raw_view,
            layout,
            bind,
            uniform,
            depth_pipeline,
            depth_bind,
            resolution,
            enabled,
            filter_taps: 16,
        }
    }

    pub fn set_filter_taps(&mut self, taps: u32) {
        self.filter_taps = taps.clamp(1, 16);
    }

    pub fn update(
        &self,
        queue: &wgpu::Queue,
        camera: Camera,
        sun: Vec3,
        extent: f32,
        world_projection: Option<Mat4>,
    ) {
        let view_proj = world_projection.unwrap_or_else(|| self.follow_camera(camera, sun, extent));
        let uniform = ShadowUniform {
            view_proj: view_proj.to_cols_array_2d(),
            params: [
                self.resolution as f32,
                1.0 / self.resolution as f32,
                if self.enabled { 1.0 } else { 0.0 },
                self.filter_taps as f32,
            ],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    fn follow_camera(&self, camera: Camera, sun: Vec3, extent: f32) -> Mat4 {
        let sun = sun.normalize();
        let center = stable_shadow_center(camera.eye, self.resolution, sun, extent);
        let eye = center + sun * 104.0;
        let back = (eye - center).normalize();
        let reference = if back.y.abs() > 0.99 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let right = reference.cross(back).normalize();
        let up = back.cross(right);
        let light_view = Mat4::from_cols(
            Vec4::new(right.x, up.x, back.x, 0.0),
            Vec4::new(right.y, up.y, back.y, 0.0),
            Vec4::new(right.z, up.z, back.z, 0.0),
            Vec4::new(-right.dot(eye), -up.dot(eye), -back.dot(eye), 1.0),
        );
        let near = 0.1;
        let far = 235.0;
        let projection = Mat4::from_cols(
            Vec4::new(1.0 / extent, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / extent, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0 / (far - near), 0.0),
            Vec4::new(0.0, 0.0, -near / (far - near), 1.0),
        );
        projection * light_view
    }

    #[cfg(test)]
    pub(super) fn clear_test_depth(&self, encoder: &mut wgpu::CommandEncoder, depth: f32) {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("synthetic test sun depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.raw_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(depth),
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.texture_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(depth),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
    }

    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        meshes: &[GpuMesh; crate::world::scene::Primitive::COUNT],
        scene: &Scene,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun directional shadow map"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.raw_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.texture_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.depth_pipeline);
        pass.set_bind_group(0, &self.depth_bind, &[]);
        for (i, (mesh, instances)) in meshes.iter().zip(&scene.instances).enumerate() {
            if instances.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, mesh.vertex.slice(..));
            pass.set_vertex_buffer(1, mesh.instance.slice(..));
            pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint16);
            if let Some(r) = &scene.viewmodel_ranges[i] {
                if r.start > 0 {
                    pass.draw_indexed(0..mesh.indices, 0, 0..r.start as u32);
                }
                if r.end < instances.len() {
                    pass.draw_indexed(0..mesh.indices, 0, r.end as u32..instances.len() as u32);
                }
            } else {
                pass.draw_indexed(0..mesh.indices, 0, 0..instances.len() as u32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtexel_camera_motion_keeps_sun_shadow_xy_projection_fixed() {
        let sun = Vec3::new(0.7, 0.3, 0.6).normalize();
        let right = Vec3::Y.cross(sun).normalize();
        let up = sun.cross(right);
        for resolution in [512, 1024] {
            let a = stable_shadow_center(Vec3::ZERO, resolution, sun, 64.0);
            let b = stable_shadow_center(Vec3::new(0.006, 0.0, 0.007), resolution, sun, 64.0);
            assert!(
                (right.dot(a - b)).abs() < 1e-5,
                "shadow map shimmers in light-space X"
            );
            assert!(
                (up.dot(a - b)).abs() < 1e-5,
                "shadow map shimmers in light-space Y"
            );
            let far = stable_shadow_center(Vec3::new(0.7, 0.0, 0.8), resolution, sun, 64.0);
            assert!((right.dot(far - a)).abs() > 0.1 || (up.dot(far - a)).abs() > 0.1);
            assert!(far.is_finite());
        }
    }
}
