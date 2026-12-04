//! Generic, optional low-resolution planar reflection color target.
//!
//! The game supplies only a world-space horizontal plane height. The engine
//! mirrors a normal camera and renders the existing meshes into a sampled
//! color target, without shipping any authored water materials or coordinates.

use super::{
    environment::EnvironmentLighting,
    graphics::{CameraUniform, ProceduralMaterialGpu},
};
use crate::world::scene::Camera;
use glam::{Mat4, Vec3};
use std::{borrow::Cow, mem::size_of};
use wgpu::util::DeviceExt;

struct ReflectionMip {
    level: u32,
    target: wgpu::TextureView,
    bind: wgpu::BindGroup,
}
struct ReflectionTargets {
    size: (u32, u32),
    source_texture: wgpu::Texture,
    scratch_texture: wgpu::Texture,
    color: wgpu::TextureView,
    color_all_mips: wgpu::TextureView,
    mips: Vec<ReflectionMip>,
    depth: wgpu::TextureView,
    linear_depth: wgpu::TextureView,
}

/// One generic planar world-only reflection, reused by any wet surface shader.
pub(super) struct PlanarReflection {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    pub disabled_bind: wgpu::BindGroup,
    pub camera_bind: wgpu::BindGroup,
    material_view: wgpu::TextureView,
    material_sampler: wgpu::Sampler,
    detail_view: wgpu::TextureView,
    detail_sampler: wgpu::Sampler,
    normal_view: wgpu::TextureView,
    material_layer0_view: wgpu::TextureView,
    material_layer1_view: wgpu::TextureView,
    environment_specular_view: wgpu::TextureView,
    environment_diffuse_view: wgpu::TextureView,
    environment_sampler: wgpu::Sampler,
    ground_detail_view: wgpu::TextureView,
    ground_detail_normal_view: wgpu::TextureView,
    mark_view: wgpu::TextureView,
    decal_view: wgpu::TextureView,
    ground_repeat_sampler: wgpu::Sampler,
    procedural_material_buffer: wgpu::Buffer,
    fallback_view: wgpu::TextureView,
    camera_buffer: wgpu::Buffer,
    enabled_uniform: wgpu::Buffer,
    disabled_uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    mipmap_layout: wgpu::BindGroupLayout,
    mipmap_pipeline: wgpu::RenderPipeline,
    targets: Option<ReflectionTargets>,
    active: bool,
}

struct ReflectionInit {
    sampler: wgpu::Sampler,
    ground_repeat_sampler: wgpu::Sampler,
    enabled_uniform: wgpu::Buffer,
    disabled_uniform: wgpu::Buffer,
    fallback: wgpu::TextureView,
}

/// Source reflection dimensions: scale once, then round to 16x8 blocks.
fn reflection_size(width: u32, height: u32, scale: f32) -> (u32, u32) {
    (
        ((width as f32 * scale / 16.0).round() * 16.0).max(64.0) as u32,
        ((height as f32 * scale / 8.0).round() * 8.0).max(32.0) as u32,
    )
}

impl PlanarReflection {
    pub fn new(
        device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        material_view: wgpu::TextureView,
        material_sampler: wgpu::Sampler,
        detail_view: wgpu::TextureView,
        detail_sampler: wgpu::Sampler,
        normal_view: wgpu::TextureView,
        procedural_material_gpu: ProceduralMaterialGpu,
        environment: &EnvironmentLighting,
        anisotropy: u16,
    ) -> Self {
        let layout = Self::material_layout(device);
        let (mipmap_layout, mipmap_pipeline) = Self::create_mipmap_pipeline(device, format);
        let ReflectionInit {
            sampler,
            ground_repeat_sampler,
            enabled_uniform,
            disabled_uniform,
            fallback,
        } = Self::create_reflection_init(device, format, anisotropy);
        let disabled_bind = Self::create_bind(
            device,
            &layout,
            &material_view,
            &material_sampler,
            &detail_view,
            &detail_sampler,
            &normal_view,
            &detail_view,
            &detail_view,
            &procedural_material_gpu.buffer,
            &environment.specular_view,
            &environment.diffuse_view,
            &environment.sampling_sampler,
            &detail_view,
            &normal_view,
            &material_view,
            &fallback,
            &ground_repeat_sampler,
            &sampler,
            &fallback,
            &disabled_uniform,
        );
        let bind = Self::create_bind(
            device,
            &layout,
            &material_view,
            &material_sampler,
            &detail_view,
            &detail_sampler,
            &normal_view,
            &detail_view,
            &detail_view,
            &procedural_material_gpu.buffer,
            &environment.specular_view,
            &environment.diffuse_view,
            &environment.sampling_sampler,
            &detail_view,
            &normal_view,
            &material_view,
            &fallback,
            &ground_repeat_sampler,
            &sampler,
            &fallback,
            &enabled_uniform,
        );
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mirror camera uniform"),
            size: size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror camera bind"),
            layout: camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        Self {
            layout,
            bind,
            disabled_bind,
            camera_bind,
            camera_buffer,
            material_view: material_view.clone(),
            material_sampler,
            detail_view: detail_view.clone(),
            detail_sampler,
            normal_view: normal_view.clone(),
            material_layer0_view: detail_view.clone(),
            material_layer1_view: detail_view.clone(),
            environment_specular_view: environment.specular_view.clone(),
            environment_diffuse_view: environment.diffuse_view.clone(),
            environment_sampler: environment.sampling_sampler.clone(),
            ground_detail_view: detail_view.clone(),
            ground_detail_normal_view: normal_view.clone(),
            mark_view: material_view.clone(),
            decal_view: fallback.clone(),
            ground_repeat_sampler,
            procedural_material_buffer: procedural_material_gpu.buffer,
            fallback_view: fallback,
            enabled_uniform,
            disabled_uniform,
            sampler,
            mipmap_layout,
            mipmap_pipeline,
            targets: None,
            active: false,
        }
    }

    fn create_mipmap_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let mipmap_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("generic reflection mipmap source"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let mipmap_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("generic planar reflection mipmap generator"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!(
                "../shaders/reflection_mipmap.wgsl"
            ))),
        });
        let mipmap_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("planar reflection mipmap pipeline"),
                bind_group_layouts: &[Some(&mipmap_layout)],
                immediate_size: 0,
            });
        let mipmap_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("planar reflection trilinear mipmap downsample"),
            layout: Some(&mipmap_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &mipmap_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &mipmap_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        (mipmap_layout, mipmap_pipeline)
    }

    fn create_reflection_init(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        anisotropy: u16,
    ) -> ReflectionInit {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("planar reflection bilinear sampler"),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let ground_repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("repeatable browser ground detail and normal sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: anisotropy,
            ..Default::default()
        });
        let enabled_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planar reflection view/projection and plane"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let disabled_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("disabled reflection for recursive pass"),
            contents: bytemuck::cast_slice(&[0.0_f32; 20]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let fallback = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("planar reflection fallback"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        ReflectionInit {
            sampler,
            ground_repeat_sampler,
            enabled_uniform,
            disabled_uniform,
            fallback,
        }
    }

    fn material_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        // Every shader-visible binding is retained. Constructing it from a
        // compact table makes the texture/sampler/uniform roles auditable.
        let entries: Vec<_> = (0..=18)
            .map(|binding| {
                let ty = match binding {
                    1 | 3 | 6 | 10 | 15 => {
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
                    }
                    4 => wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    8 => wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    _ => wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                };
                wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: if binding < 2 {
                        wgpu::ShaderStages::VERTEX_FRAGMENT
                    } else {
                        wgpu::ShaderStages::FRAGMENT
                    },
                    ty,
                    count: None,
                }
            })
            .collect();
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planar reflection sampling layout"),
            entries: &entries,
        })
    }

    fn create_bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        material_view: &wgpu::TextureView,
        material_sampler: &wgpu::Sampler,
        detail_view: &wgpu::TextureView,
        detail_sampler: &wgpu::Sampler,
        normal_view: &wgpu::TextureView,
        layer0_view: &wgpu::TextureView,
        layer1_view: &wgpu::TextureView,
        procedural_material_buffer: &wgpu::Buffer,
        environment_specular_view: &wgpu::TextureView,
        environment_diffuse_view: &wgpu::TextureView,
        environment_sampler: &wgpu::Sampler,
        ground_detail_view: &wgpu::TextureView,
        ground_detail_normal_view: &wgpu::TextureView,
        mark_view: &wgpu::TextureView,
        decal_view: &wgpu::TextureView,
        ground_repeat_sampler: &wgpu::Sampler,
        sampler: &wgpu::Sampler,
        view: &wgpu::TextureView,
        uniform: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planar reflection sampling"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(material_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(material_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(detail_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(detail_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: procedural_material_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(environment_specular_view),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::Sampler(environment_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(environment_diffuse_view),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::TextureView(ground_detail_view),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::TextureView(ground_detail_normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(mark_view),
                },
                wgpu::BindGroupEntry {
                    binding: 15,
                    resource: wgpu::BindingResource::Sampler(ground_repeat_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: wgpu::BindingResource::TextureView(layer0_view),
                },
                wgpu::BindGroupEntry {
                    binding: 17,
                    resource: wgpu::BindingResource::TextureView(layer1_view),
                },
                wgpu::BindGroupEntry {
                    binding: 18,
                    resource: wgpu::BindingResource::TextureView(decal_view),
                },
            ],
        })
    }

    /// Rebind an injected procedural material without changing the reflection target.
    pub fn replace_material(
        &mut self,
        device: &wgpu::Device,
        view: wgpu::TextureView,
        sampler: wgpu::Sampler,
        detail_view: wgpu::TextureView,
        detail_sampler: wgpu::Sampler,
        normal_view: wgpu::TextureView,
        layer0_view: wgpu::TextureView,
        layer1_view: wgpu::TextureView,
        ground_detail_view: wgpu::TextureView,
        ground_detail_normal_view: wgpu::TextureView,
        mark_view: wgpu::TextureView,
        decal_view: wgpu::TextureView,
        procedural_material_gpu: ProceduralMaterialGpu,
    ) {
        self.material_view = view;
        self.material_sampler = sampler;
        self.detail_view = detail_view;
        self.detail_sampler = detail_sampler;
        self.normal_view = normal_view;
        self.material_layer0_view = layer0_view;
        self.material_layer1_view = layer1_view;
        self.ground_detail_view = ground_detail_view;
        self.ground_detail_normal_view = ground_detail_normal_view;
        self.mark_view = mark_view;
        self.decal_view = decal_view;
        self.procedural_material_buffer = procedural_material_gpu.buffer;
        self.rebind(device);
    }

    fn rebind(&mut self, device: &wgpu::Device) {
        let view = self
            .targets
            .as_ref()
            .map_or(&self.fallback_view, |target| &target.color_all_mips);
        self.bind = Self::create_bind(
            device,
            &self.layout,
            &self.material_view,
            &self.material_sampler,
            &self.detail_view,
            &self.detail_sampler,
            &self.normal_view,
            &self.material_layer0_view,
            &self.material_layer1_view,
            &self.procedural_material_buffer,
            &self.environment_specular_view,
            &self.environment_diffuse_view,
            &self.environment_sampler,
            &self.ground_detail_view,
            &self.ground_detail_normal_view,
            &self.mark_view,
            &self.decal_view,
            &self.ground_repeat_sampler,
            &self.sampler,
            view,
            &self.enabled_uniform,
        );
        self.disabled_bind = Self::create_bind(
            device,
            &self.layout,
            &self.material_view,
            &self.material_sampler,
            &self.detail_view,
            &self.detail_sampler,
            &self.normal_view,
            &self.material_layer0_view,
            &self.material_layer1_view,
            &self.procedural_material_buffer,
            &self.environment_specular_view,
            &self.environment_diffuse_view,
            &self.environment_sampler,
            &self.ground_detail_view,
            &self.ground_detail_normal_view,
            &self.mark_view,
            &self.decal_view,
            &self.ground_repeat_sampler,
            &self.sampler,
            &self.fallback_view,
            &self.disabled_uniform,
        );
    }

    /// Returns false if the game has not requested a valid reflection plane.
    fn create_mip_bindings(
        &self,
        device: &wgpu::Device,
        source_texture: &wgpu::Texture,
        scratch_texture: &wgpu::Texture,
        mip_count: u32,
    ) -> Vec<ReflectionMip> {
        let mut mips = Vec::new();
        for level in 1..mip_count {
            let input = source_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("reflection previous blur level"),
                base_mip_level: level - 1,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let target = scratch_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("reflection downsample target"),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("one reflection mip sample source"),
                layout: &self.mipmap_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&input),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            mips.push(ReflectionMip {
                level,
                target,
                bind,
            });
        }
        mips
    }

    fn ensure_reflection_targets(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) {
        if self
            .targets
            .as_ref()
            .is_none_or(|targets| targets.size != size)
        {
            let mip_count = 32 - size.0.max(size.1).leading_zeros();
            let source_texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("mipmapped mirrored world HDR color"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mip_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let scratch_texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("planar reflection mip downsample scratch"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mip_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let color = source_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("base mirror render mip 0"),
                base_mip_level: 0,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let color_all_mips =
                source_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mips =
                self.create_mip_bindings(device, &source_texture, &scratch_texture, mip_count);
            let depth = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("planar reflection depth"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth24Plus,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let linear_depth = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("planar reflection linear distance target"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            self.targets = Some(ReflectionTargets {
                size,
                source_texture,
                scratch_texture,
                color,
                color_all_mips,
                mips,
                depth,
                linear_depth,
            });
            self.rebind(device);
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        camera: Camera,
        base: CameraUniform,
        plane: Option<f32>,
        width: u32,
        height: u32,
        render_scale: f32,
    ) -> bool {
        self.active = plane.is_some_and(f32::is_finite);
        let Some(y) = plane.filter(|v| v.is_finite()) else {
            return false;
        };
        let size = reflection_size(width, height, render_scale);
        self.ensure_reflection_targets(device, format, size);
        let mirror = Mat4::from_translation(Vec3::new(0.0, 2.0 * y, 0.0))
            * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let reflected_vp = camera.view_projection(width as f32 / height.max(1) as f32) * mirror;
        let eye = mirror.transform_point3(camera.eye);
        let uniforms = CameraUniform {
            view_proj: reflected_vp.to_cols_array_2d(),
            inverse_view_proj: reflected_vp.inverse().to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, -1.0],
            viewport: [size.0 as f32, size.1 as f32, 0.0, 0.0],
            ..base
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniforms));
        let mut data = [0.0_f32; 20];
        data[..16].copy_from_slice(&reflected_vp.to_cols_array());
        data[16] = 1.0;
        data[17] = y;
        data[18] = 1.0 / size.0 as f32;
        data[19] = 1.0 / size.1 as f32;
        queue.write_buffer(&self.enabled_uniform, 0, bytemuck::cast_slice(&data));
        data[16] = 0.0;
        queue.write_buffer(&self.disabled_uniform, 0, bytemuck::cast_slice(&data));
        true
    }

    /// Populate the same trilinear mip chain as the browser's WebGL
    /// planar-reflection target before ground materials sample it.
    pub fn encode_mipmaps(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(targets) = self.targets.as_ref().filter(|_| self.active) else {
            return;
        };
        for mip in &targets.mips {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("downsample one planar reflection mip"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &mip.target,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.mipmap_pipeline);
                pass.set_bind_group(0, &mip.bind, &[]);
                pass.draw(0..3, 0..1);
            }
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &targets.scratch_texture,
                    mip_level: mip.level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &targets.source_texture,
                    mip_level: mip.level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: (targets.size.0 >> mip.level).max(1),
                    height: (targets.size.1 >> mip.level).max(1),
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    pub fn views(&self) -> Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::TextureView)> {
        let targets = self.targets.as_ref().filter(|_| self.active)?;
        Some((&targets.color, &targets.depth, &targets.linear_depth))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reflection_scale_is_applied_only_once() {
        assert_eq!(reflection_size(1280, 720, 0.5), (640, 360));
        assert_eq!(reflection_size(1280, 720, 1.0), (1280, 720));
        assert_eq!(reflection_size(1, 1, 0.5), (64, 32));
    }

    use super::*;
    #[test]
    fn mirror_projects_plane_points_to_original_camera_pixels() {
        let y = 0.03;
        let camera = Camera {
            eye: Vec3::new(-32.0, 1.7, 6.0),
            yaw: 0.7,
            pitch: -0.2,
            roll: 0.0,
            fov: 68.0,
        };
        let original = camera.view_projection(16.0 / 9.0);
        let mirror = Mat4::from_translation(Vec3::new(0.0, 2.0 * y, 0.0))
            * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let reflected = original * mirror;
        for point in [Vec3::new(-28.0, y, -5.0), Vec3::new(1.0, y, 8.0)] {
            let a = original.project_point3(point);
            let b = reflected.project_point3(point);
            assert!((a - b).length() < 0.0001);
        }
        assert!((mirror.transform_point3(camera.eye).y - (2.0 * y - camera.eye.y)).abs() < 0.0001);
    }
}
