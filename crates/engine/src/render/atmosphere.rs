//! Optional source-style half-resolution shadowed scattering, before bloom.
use wgpu::util::DeviceExt;

use super::shadow::ShadowPass;
use crate::world::scene::{Camera, ColorGrade};

pub(super) fn target(
    device: &wgpu::Device,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::TextureView {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    #[cfg(test)]
    let usage = usage | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}
pub(super) fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
    layout: Option<&wgpu::PipelineLayout>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
pub(super) fn tex(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}
pub(super) fn buf(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}
pub(super) fn bind(
    device: &wgpu::Device,
    p: &wgpu::RenderPipeline,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("postprocess sources"),
        layout: &p.get_bind_group_layout(0),
        entries,
    })
}
pub(super) fn draw(
    encoder: &mut wgpu::CommandEncoder,
    p: &wgpu::RenderPipeline,
    b: &wgpu::BindGroup,
    view: &wgpu::TextureView,
    shadow: Option<&wgpu::BindGroup>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("postprocess filter"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(p);
    pass.set_bind_group(0, b, &[]);
    if let Some(s) = shadow {
        pass.set_bind_group(1, s, &[]);
    }
    pass.draw(0..3, 0..1);
}
struct Stage {
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    view: wgpu::TextureView,
}
fn bilateral_stages(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    depth: &wgpu::TextureView,
    a: &wgpu::TextureView,
    b: &wgpu::TextureView,
    tolerance: f32,
) -> [Stage; 2] {
    [
        (a, b, [1.0_f32, 0.0, tolerance, 0.0]),
        (b, a, [0.0, 1.0, tolerance, 0.0]),
    ]
    .map(|(input, output, dir)| {
        let pipeline = pipeline(
            device,
            shader,
            "fs_blur",
            wgpu::TextureFormat::Rgba16Float,
            None,
        );
        let uniforms = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bilateral axis"),
            contents: bytemuck::cast_slice(&dir),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind = bind(
            device,
            &pipeline,
            &[tex(0, input), tex(1, depth), buf(3, &uniforms)],
        );
        Stage {
            pipeline,
            bind,
            view: output.clone(),
        }
    })
}
fn volume_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    shadow: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let volume_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("volume sources"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 8,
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
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("world shadow volume"),
        bind_group_layouts: &[Some(&volume_layout), Some(shadow)],
        immediate_size: 0,
    });
    pipeline(
        device,
        shader,
        "fs_volume",
        wgpu::TextureFormat::Rgba16Float,
        Some(&layout),
    )
}
pub(super) struct Atmosphere {
    pub output: wgpu::TextureView,
    stages: Vec<Stage>,
    composite: wgpu::RenderPipeline,
    composite_binds: [wgpu::BindGroup; 2],
}
impl Atmosphere {
    pub fn new(
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        uniform: &wgpu::Buffer,
        shadow: &wgpu::BindGroupLayout,
        history: &[wgpu::TextureView; 2],
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("source atmosphere"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/atmosphere.wgsl").into()),
        });
        let hdr = wgpu::TextureFormat::Rgba16Float;
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let z = target(
            device,
            half,
            wgpu::TextureFormat::R16Float,
            "half scene depth",
        );
        let ao_a = target(device, half, hdr, "ambient occlusion A");
        let ao_b = target(device, half, hdr, "ambient occlusion B");
        let a = target(device, half, hdr, "volume A");
        let b = target(device, half, hdr, "volume B");
        let output = target(device, size, hdr, "atmospheric HDR scene");
        let down = pipeline(
            device,
            &shader,
            "fs_depth",
            wgpu::TextureFormat::R16Float,
            None,
        );
        let db = bind(device, &down, &[tex(1, depth)]);
        let volume = volume_pipeline(device, &shader, shadow);
        let vb = bind(
            device,
            &volume,
            &[tex(1, &z), buf(2, uniform), tex(8, depth)],
        );
        let mut stages = vec![
            Stage {
                pipeline: down,
                bind: db,
                view: z.clone(),
            },
            Stage {
                pipeline: volume,
                bind: vb,
                view: a.clone(),
            },
        ];
        let ao_pipeline = pipeline(device, &shader, "fs_ao", hdr, None);
        let ao_bind = bind(
            device,
            &ao_pipeline,
            &[tex(1, &z), buf(2, uniform), tex(8, depth)],
        );
        stages.push(Stage {
            pipeline: ao_pipeline,
            bind: ao_bind,
            view: ao_a.clone(),
        });
        stages.extend(bilateral_stages(device, &shader, &z, &a, &b, 0.30));
        stages.extend(bilateral_stages(device, &shader, &z, &ao_a, &ao_b, 0.04));
        let composite = pipeline(device, &shader, "fs_composite", hdr, None);
        let composite_binds = std::array::from_fn(|i| {
            bind(
                device,
                &composite,
                &[
                    tex(0, &a),
                    tex(1, depth),
                    buf(2, uniform),
                    tex(4, source),
                    tex(5, &z),
                    tex(6, &ao_a),
                    tex(7, &history[i]),
                ],
            )
        });
        Self {
            output,
            stages,
            composite,
            composite_binds,
        }
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, shadow: &ShadowPass, previous: usize) {
        for (i, s) in self.stages.iter().enumerate() {
            draw(
                encoder,
                &s.pipeline,
                &s.bind,
                &s.view,
                (i == 1).then_some(&shadow.bind),
            );
        }
        draw(
            encoder,
            &self.composite,
            &self.composite_binds[previous],
            &self.output,
            None,
        );
    }
}
pub(super) struct AtmosphereSettings {
    pub uniform: wgpu::Buffer,
    pub shadow_layout: wgpu::BindGroupLayout,
    steps: u32,
    pub ao_taps: u32,
}
impl AtmosphereSettings {
    pub fn new(device: &wgpu::Device, shadow: &wgpu::BindGroupLayout, steps: u32) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atmosphere camera and medium"),
            size: 224,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            uniform,
            shadow_layout: shadow.clone(),
            steps,
            ao_taps: 12,
        }
    }

    pub fn update(
        &self,
        queue: &wgpu::Queue,
        camera: Camera,
        aspect: f32,
        sun: glam::Vec3,
        fog: [f32; 3],
        grade: ColorGrade,
    ) {
        let mut data = Vec::with_capacity(56);
        data.extend(camera.view_projection(aspect).inverse().to_cols_array());
        data.extend(camera.eye.extend(self.steps as f32).to_array());
        data.extend(camera.forward().extend(0.0).to_array());
        data.extend(sun.extend(grade.volume_density).to_array());
        data.extend([
            grade.sun_color[0] * grade.volume_sun,
            grade.sun_color[1] * grade.volume_sun,
            grade.sun_color[2] * grade.volume_sun,
            0.0,
        ]);
        data.extend([fog[0] * 0.2, fog[1] * 0.2, fog[2] * 0.2, 0.0]);
        data.extend([
            grade.dust_min[0],
            grade.dust_min[1],
            grade.dust_min[2],
            grade.dust_strength,
        ]);
        data.extend([grade.dust_max[0], grade.dust_max[1], grade.dust_max[2], 0.0]);
        let tan = (camera.fov.to_radians() * 0.5).tan();
        data.extend([
            tan * aspect.max(0.1),
            tan,
            grade.ao_radius.max(0.001),
            grade.ao_intensity.max(0.0),
        ]);
        data.extend([
            grade.ao_strength.clamp(0.0, 1.0),
            grade.exposure.clamp(0.1, 2.0),
            grade.exposure_key.max(0.0001),
            if grade.auto_exposure { 1.0 } else { 0.0 },
        ]);
        data.extend([
            grade.min_exposure,
            grade.max_exposure,
            self.ao_taps as f32,
            0.0,
        ]);
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    pub(in crate::render) fn test_device() -> (wgpu::Device, wgpu::Queue) {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("native test adapter");
        pollster::block_on(adapter.request_device(&Default::default())).expect("native test device")
    }
    pub(in crate::render) fn clear(
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        value: f64,
    ) {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("synthetic test color"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: value,
                        g: value,
                        b: value,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
    pub(in crate::render) fn pixel(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        x: u32,
        y: u32,
    ) -> [u8; 8] {
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("postprocess regression readback"),
            size: 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: view.texture(),
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = staging.slice(..);
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(15)),
            })
            .expect("GPU readback");
        recv.recv_timeout(std::time::Duration::from_secs(2))
            .expect("readback callback")
            .expect("mapped");
        let mapped = slice.get_mapped_range().expect("pixel bytes");
        let mut result = [0u8; 8];
        result.copy_from_slice(&mapped[..8]);
        drop(mapped);
        staging.unmap();
        result
    }

    #[test]
    #[ignore = "bounded 64x32 native WGPU source SSAO regression"]
    fn source_ao_darkens_contact_preserves_flat_surfaces() {
        let (device, queue) = test_device();
        let shadow = ShadowPass::with_resolution(&device, 256, true);
        let settings = AtmosphereSettings::new(&device, &shadow.layout, 24);
        let size = (64, 32);
        let source = target(
            &device,
            size,
            wgpu::TextureFormat::Rgba16Float,
            "test AO scene",
        );
        let depth = target(
            &device,
            size,
            wgpu::TextureFormat::R16Float,
            "test AO depth",
        );
        let history = std::array::from_fn(|_| {
            target(
                &device,
                (1, 1),
                wgpu::TextureFormat::Rgba16Float,
                "test AO meter",
            )
        });
        let volume = Atmosphere::new(
            &device,
            &source,
            &depth,
            size,
            &settings.uniform,
            &settings.shadow_layout,
            &history,
        );
        let camera = Camera {
            eye: glam::Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let sun = camera.forward();
        shadow.update(&queue, camera, sun, 32.0, None);
        // A plane at 2m meets a nearer 1.75m occluder. R16Float is little-endian binary16.
        let pixels: Vec<u16> = (0..size.1)
            .flat_map(|_| (0..size.0).map(|x| if x < 32 { 0x3f00_u16 } else { 0x4000_u16 }))
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: depth.texture(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&pixels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * 2),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        let mut samples = Vec::new();
        for (strength, x) in [(0.0, 34), (0.95, 34), (0.95, 56)] {
            let grade = ColorGrade {
                ao_strength: strength,
                ..Default::default()
            };
            settings.update(&queue, camera, 2.0, sun, [0.0; 3], grade);
            let mut enc = device.create_command_encoder(&Default::default());
            clear(&mut enc, &source, 0.125);
            shadow.clear_test_depth(&mut enc, 1.0);
            volume.draw(&mut enc, &shadow, 0);
            let bytes = pixel(&device, &queue, enc, &volume.output, x, 16);
            samples.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        }
        println!(
            "AO red f16: disabled={:#06x} contact={:#06x} flat={:#06x}",
            samples[0], samples[1], samples[2]
        );
        assert!(samples[0].abs_diff(0x3000) <= 1);
        assert!(
            samples[1] < samples[0],
            "nearby depth occluder should darken contact"
        );
        assert!(
            samples[2].abs_diff(samples[0]) <= 1,
            "flat depth plane should not self-occlude"
        );
    }

    #[test]
    #[ignore = "bounded 64x32 native WGPU shadow/volume/filter regression"]
    fn volumetric_scattering_respects_shadow_and_dust() {
        let (device, queue) = test_device();
        let shadow = ShadowPass::with_resolution(&device, 256, true);
        let settings = AtmosphereSettings::new(&device, &shadow.layout, 24);
        let size = (64, 32);
        let source = target(
            &device,
            size,
            wgpu::TextureFormat::Rgba16Float,
            "test black scene",
        );
        let depth = target(&device, size, wgpu::TextureFormat::R16Float, "test depth");
        let history = std::array::from_fn(|_| {
            target(
                &device,
                (1, 1),
                wgpu::TextureFormat::Rgba16Float,
                "test exposure history",
            )
        });
        let volume = Atmosphere::new(
            &device,
            &source,
            &depth,
            size,
            &settings.uniform,
            &settings.shadow_layout,
            &history,
        );
        let camera = Camera {
            eye: glam::Vec3::new(0.0, 1.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let sun = camera.forward();
        shadow.update(&queue, camera, sun, 32.0, None);
        let mut values = Vec::new();
        for (shadow_clear, dust, z) in [
            (1.0, 0.0, 10.0),
            (0.0, 0.0, 10.0),
            (1.0, 6.0, 10.0),
            (1.0, 6.0, 0.0),
        ] {
            let grade = ColorGrade {
                volume_density: 0.0034,
                volume_sun: 7.65,
                dust_min: [-32.0; 3],
                dust_max: [32.0; 3],
                dust_strength: dust,
                ..Default::default()
            };
            settings.update(&queue, camera, 2.0, sun, [0.0; 3], grade);
            let mut enc = device.create_command_encoder(&Default::default());
            clear(&mut enc, &source, 0.0);
            clear(&mut enc, &depth, z);
            shadow.clear_test_depth(&mut enc, shadow_clear);
            volume.draw(&mut enc, &shadow, 0);
            let bytes = pixel(&device, &queue, enc, &volume.output, 32, 16);
            values.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        }
        println!(
            "volume red f16: open={:#06x} shadow={:#06x} dust={:#06x} foreground={:#06x}",
            values[0], values[1], values[2], values[3]
        );
        assert!(values[0] > 0, "unblocked sun must scatter");
        assert_eq!(
            values[1], 0,
            "shadowed sun must not scatter without ambient"
        );
        assert!(values[2] > values[0], "dust must strengthen visible shafts");
        assert_eq!(values[3], 0, "near viewmodel must bypass atmosphere");
    }
    #[test]
    #[ignore = "bounded native WGPU procedural dirt and streak cutoff regression"]
    fn lens_streak_threshold_and_dirt_are_real_gpu_outputs() {
        use super::super::{bloom::Bloom, lens::Lens};
        let (device, queue) = test_device();
        let size = (64, 32);
        let source = target(
            &device,
            size,
            wgpu::TextureFormat::Rgba16Float,
            "test lens scene",
        );
        let bloom = Bloom::new(&device, &source, size, 0.62);
        let history = std::array::from_fn(|_| {
            target(
                &device,
                (1, 1),
                wgpu::TextureFormat::Rgba16Float,
                "test exposure history",
            )
        });
        let post = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("test fixed exposure"),
            contents: bytemuck::cast_slice(&[
                0.0_f32, 0.0, 1.0, 1.0, 0.12, 0.6, 2.0, 0.0, 0.065, 0.1, 0.03, 0.0,
            ]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let lens = Lens::new(&device, &bloom, &history, &post);
        let mut red = Vec::new();
        for value in [1.0, 4.0] {
            let mut enc = device.create_command_encoder(&Default::default());
            clear(&mut enc, &source, value);
            clear(&mut enc, &history[0], 0.12);
            bloom.draw(&mut enc);
            lens.draw(&mut enc, 0);
            let bytes = pixel(&device, &queue, enc, &lens.streak, 2, 1);
            red.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        }
        let dirt = pixel(
            &device,
            &queue,
            device.create_command_encoder(&Default::default()),
            &lens.dirt,
            256,
            144,
        );
        println!(
            "streak f16 below={:#06x} above={:#06x}; dirt center RGB8={:?}",
            red[0],
            red[1],
            &dirt[..3]
        );
        assert_eq!(red[0], 0);
        assert!(
            red[1] > 0x3c00,
            "4.0 scene should preserve >1.0 after threshold"
        );
        assert!(
            dirt[0] > 0 && dirt[2] > 0,
            "procedural dirt must be nonempty"
        );
    }
}
