//! Prefilter an application sky into a right-handed cube-UV radiance atlas.

use std::{mem::size_of, num::NonZeroU64};

use wgpu::util::DeviceExt;

use super::graphics::CameraUniform;

const FACE_SIZE: u32 = 256;
const MAX_MIP: i32 = 8;
const MIN_MIP: i32 = -2;
const MIN_FACE_MIP: i32 = 4;
const UBO_STRIDE: u32 = 256;
const MAX_TAPS: usize = 20;
const SPECULAR_MIPS: u32 = 10;
const FILTER_PASSES: u32 = (SIGMAS.len() as u32 - 1) * 2;
const SIGMAS: [f32; 11] = [
    0.0,
    1.0 / 128.0,
    1.0 / 64.0,
    1.0 / 32.0,
    1.0 / 16.0,
    0.125,
    0.215,
    0.350,
    0.446,
    0.526,
    0.582,
];

pub(super) const CUBE_UV_WGSL: &str = include_str!("../shaders/environment_cube_uv.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GaussianPass {
    region: [f32; 4],
    pole_angle: [f32; 4],
    taps: [u32; 4],
    weights: [[f32; 4]; 5],
}

pub(super) struct EnvironmentLighting {
    pub(super) specular_view: wgpu::TextureView,
    pub(super) diffuse_view: wgpu::TextureView,
    specular_texture: wgpu::Texture,
    pub(super) sampling_sampler: wgpu::Sampler,
    prefilter_pipeline: wgpu::RenderPipeline,
    repack_pipeline: wgpu::RenderPipeline,
    filter_layout: wgpu::BindGroupLayout,
    filter_sampler: wgpu::Sampler,
    filter_params: wgpu::Buffer,
    capture_camera_buffer: wgpu::Buffer,
    capture_camera_bind: wgpu::BindGroup,
}

#[derive(Clone, Copy)]
struct Tile {
    x: u32,
    y: u32,
    size: u32,
}

impl Tile {
    fn at(mip: i32) -> Self {
        let size = 1 << mip.max(MIN_FACE_MIP);
        let extra = (MIN_FACE_MIP - mip).max(0) as u32;
        Self {
            x: extra * 48,
            y: 4 * (FACE_SIZE - size),
            size,
        }
    }

    fn viewport(self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_viewport(
            self.x as f32,
            self.y as f32,
            (self.size * 3) as f32,
            (self.size * 2) as f32,
            0.0,
            1.0,
        );
    }
}

fn hdr_texture(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    mips: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn filter_parameters(level: usize, latitudinal: bool) -> GaussianPass {
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let inverse = 1.0 / phi;
    let poles = [
        [-phi, inverse, 0.0],
        [phi, inverse, 0.0],
        [-inverse, 0.0, phi],
        [inverse, 0.0, phi],
        [0.0, phi, -inverse],
        [0.0, phi, inverse],
        [-1.0, 1.0, -1.0],
        [1.0, 1.0, -1.0],
        [-1.0, 1.0, 1.0],
        [1.0, 1.0, 1.0],
    ];
    let pole = poles[(SIGMAS.len() - level - 1) % poles.len()];
    let mip = MAX_MIP - level as i32;
    let target = Tile::at(mip);
    let source_mip = if latitudinal { mip + 1 } else { mip };
    let delta = std::f32::consts::FRAC_PI_2 / (Tile::at(source_mip).size - 1) as f32;
    let sigma = (SIGMAS[level].powi(2) - SIGMAS[level - 1].powi(2)).sqrt() / delta;
    let count = (1 + (sigma * 3.0).floor() as usize).min(MAX_TAPS);
    let mut weights = [0.0; MAX_TAPS];
    for (index, value) in weights.iter_mut().take(count).enumerate() {
        *value = (-0.5 * (index as f32 / sigma).powi(2)).exp();
    }
    let sum = weights.iter().sum::<f32>() * 2.0 - weights[0];
    GaussianPass {
        region: [
            target.x as f32,
            target.y as f32,
            target.size as f32,
            source_mip as f32,
        ],
        pole_angle: [pole[0], pole[1], pole[2], delta],
        taps: [count as u32, u32::from(latitudinal), 0, 0],
        weights: std::array::from_fn(|group| std::array::from_fn(|i| weights[group * 4 + i] / sum)),
    }
}

fn create_prefilter_pipeline(
    device: &wgpu::Device,
) -> (
    wgpu::BindGroupLayout,
    wgpu::RenderPipeline,
    wgpu::RenderPipeline,
) {
    let prefilter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cube-UV Gaussian convolution inputs"),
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
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(size_of::<GaussianPass>() as u64),
                },
                count: None,
            },
        ],
    });
    let prefilter_pipeline_layout =
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("procedural PMREM prefilter pipeline layout"),
            bind_group_layouts: &[Some(&prefilter_layout)],
            immediate_size: 0,
        });
    let prefilter_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("spherical Gaussian environment convolution"),
        source: wgpu::ShaderSource::Wgsl(
            concat!(
                include_str!("../shaders/environment_cube_uv.wgsl"),
                include_str!("../shaders/environment_prefilter.wgsl")
            )
            .into(),
        ),
    });
    let pipeline = |entry_point| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("spherical Gaussian environment filter"),
            layout: Some(&prefilter_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &prefilter_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &prefilter_shader,
                entry_point: Some(entry_point),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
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
        })
    };

    (prefilter_layout, pipeline("fs_main"), pipeline("fs_repack"))
}

fn filter_uniforms(device: &wgpu::Device) -> wgpu::Buffer {
    let mut bytes = vec![0_u8; ((FILTER_PASSES + SPECULAR_MIPS) * UBO_STRIDE) as usize];
    for level in 1..SIGMAS.len() {
        let passes = [
            filter_parameters(level, true),
            filter_parameters(level, false),
        ];
        for (index, parameters) in passes.iter().enumerate() {
            let offset = ((level - 1) * 2 + index) * UBO_STRIDE as usize;
            bytes[offset..offset + size_of::<GaussianPass>()]
                .copy_from_slice(bytemuck::bytes_of(parameters));
        }
    }
    for mip in 0..SPECULAR_MIPS {
        let parameters = GaussianPass {
            region: [0.0, 0.0, 0.0, mip as f32 / (SPECULAR_MIPS - 1) as f32],
            pole_angle: [0.0; 4],
            taps: [0; 4],
            weights: [[0.0; 4]; 5],
        };
        let offset = ((FILTER_PASSES + mip) * UBO_STRIDE) as usize;
        bytes[offset..offset + size_of::<GaussianPass>()]
            .copy_from_slice(bytemuck::bytes_of(&parameters));
    }
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("cube-UV filter parameters"),
        contents: &bytes,
        usage: wgpu::BufferUsages::UNIFORM,
    })
}

fn filter_bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    params: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cube-UV convolution inputs"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: params,
                    offset: 0,
                    size: NonZeroU64::new(size_of::<GaussianPass>() as u64),
                }),
            },
        ],
    })
}

impl EnvironmentLighting {
    pub(super) fn new(device: &wgpu::Device, camera_layout: &wgpu::BindGroupLayout) -> Self {
        let specular_texture = hdr_texture(
            device,
            "equirectangular specular levels",
            512,
            256,
            SPECULAR_MIPS,
        );
        let specular_view = specular_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let diffuse_view = hdr_texture(device, "equirectangular diffuse irradiance", 128, 64, 1)
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sampling_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear environment sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let filter_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cube-UV bilinear face sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (filter_layout, prefilter_pipeline, repack_pipeline) =
            create_prefilter_pipeline(device);
        let filter_params = filter_uniforms(device);
        let capture_camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("procedural sky environment camera"),
            size: size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capture_camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("procedural sky environment camera bind"),
            layout: camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: capture_camera_buffer.as_entire_binding(),
            }],
        });
        Self {
            specular_view,
            diffuse_view,
            specular_texture,
            repack_pipeline,
            sampling_sampler,
            prefilter_pipeline,
            filter_layout,
            filter_sampler,
            filter_params,
            capture_camera_buffer,
            capture_camera_bind,
        }
    }

    pub(super) fn capture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sky_capture_pipeline: &wgpu::RenderPipeline,
        sky_noise_bind: &wgpu::BindGroup,
        sun_direction: glam::Vec3,
    ) {
        let atlas_view = hdr_texture(
            device,
            "prefiltered cube-UV environment atlas",
            FACE_SIZE * 3,
            FACE_SIZE * 4,
            1,
        )
        .create_view(&wgpu::TextureViewDescriptor::default());
        let scratch_view = hdr_texture(
            device,
            "first-axis environment scratch",
            FACE_SIZE * 3,
            FACE_SIZE * 4,
            1,
        )
        .create_view(&wgpu::TextureViewDescriptor::default());
        let atlas_bind = filter_bind(
            device,
            &self.filter_layout,
            &atlas_view,
            &self.filter_sampler,
            &self.filter_params,
        );
        let scratch_bind = filter_bind(
            device,
            &self.filter_layout,
            &scratch_view,
            &self.filter_sampler,
            &self.filter_params,
        );
        let capture_camera = CameraUniform {
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            eye: [0.0, 0.0, 0.0, 1.0],
            fog: [0.0, 0.0, 0.0, 0.0],
            sun: [sun_direction.x, sun_direction.y, sun_direction.z, 2.0],
            inverse_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            viewport: [FACE_SIZE as f32, FACE_SIZE as f32, 0.0, 0.0],
        };
        queue.write_buffer(
            &self.capture_camera_buffer,
            0,
            bytemuck::bytes_of(&capture_camera),
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("capture and filter HDR environment"),
        });
        {
            let mut pass = color_pass(
                &mut encoder,
                &atlas_view,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            );
            Tile::at(MAX_MIP).viewport(&mut pass);
            pass.set_pipeline(sky_capture_pipeline);
            pass.set_bind_group(0, &self.capture_camera_bind, &[]);
            pass.set_bind_group(1, sky_noise_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        for (index, mip) in (MIN_MIP..MAX_MIP).rev().enumerate() {
            let tile = Tile::at(mip);
            let offset = index as u32 * 2 * UBO_STRIDE;
            {
                let mut pass = color_pass(
                    &mut encoder,
                    &scratch_view,
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                );
                tile.viewport(&mut pass);
                pass.set_pipeline(&self.prefilter_pipeline);
                pass.set_bind_group(0, &atlas_bind, &[offset]);
                pass.draw(0..3, 0..1);
            }
            {
                let mut pass = color_pass(&mut encoder, &atlas_view, wgpu::LoadOp::Load);
                tile.viewport(&mut pass);
                pass.set_pipeline(&self.prefilter_pipeline);
                pass.set_bind_group(0, &scratch_bind, &[offset + UBO_STRIDE]);
                pass.draw(0..3, 0..1);
            }
        }
        self.encode_equirectangular_sampling_views(&mut encoder, &atlas_bind);
        queue.submit([encoder.finish()]);
    }

    /// Keep the material shader's existing texture interface and sampling cost.
    fn encode_equirectangular_sampling_views(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        atlas_bind: &wgpu::BindGroup,
    ) {
        for mip in 0..SPECULAR_MIPS {
            let view = self
                .specular_texture
                .create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
            self.repack(encoder, &view, atlas_bind, mip);
        }
        self.repack(encoder, &self.diffuse_view, atlas_bind, SPECULAR_MIPS - 1);
    }

    fn repack(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        atlas_bind: &wgpu::BindGroup,
        mip: u32,
    ) {
        let mut pass = color_pass(encoder, view, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        pass.set_pipeline(&self.repack_pipeline);
        pass.set_bind_group(0, atlas_bind, &[(FILTER_PASSES + mip) * UBO_STRIDE]);
        pass.draw(0..3, 0..1);
    }
}

fn color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("one cube-UV radiance pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_uv_tiles_and_filter_weights_cover_every_roughness_level() {
        let mut atlas = vec![false; (FACE_SIZE * 3 * FACE_SIZE * 4) as usize];
        for mip in MIN_MIP..=MAX_MIP {
            let tile = Tile::at(mip);
            for y in tile.y..tile.y + tile.size * 2 {
                for x in tile.x..tile.x + tile.size * 3 {
                    let pixel = &mut atlas[(y * FACE_SIZE * 3 + x) as usize];
                    assert!(
                        !std::mem::replace(pixel, true),
                        "overlapping tile at mip {mip}"
                    );
                }
            }
        }
        for level in 1..SIGMAS.len() {
            for latitudinal in [false, true] {
                let pass = filter_parameters(level, latitudinal);
                assert!(pass.taps[0] > 1);
                let sum = pass.weights.iter().flatten().sum::<f32>() * 2.0 - pass.weights[0][0];
                assert!((sum - 1.0).abs() < 1e-6);
            }
        }
    }
}
