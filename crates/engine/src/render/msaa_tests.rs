use super::*;
fn test_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    readback: bool,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("4x4 resolve regression target"),
            size: wgpu::Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | if readback {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::TEXTURE_BINDING
                },
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

fn draw_triangle(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    linear: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    formats: Formats,
    samples: u32,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("partial coverage regression"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
                @vertex fn vs_main(@builtin(vertex_index) id:u32)->@builtin(position) vec4<f32>{
                    let p=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(1.0,-1.0),vec2<f32>(-1.0,1.0))[id];
                    return vec4<f32>(p,0.25,1.0);
                }
                struct Out {@location(0) color:vec4<f32>,@location(1) linear:f32};
                @fragment fn fs_main()->Out{return Out(vec4<f32>(1.0),0.25);}
            "#
            .into(),
        ),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("partial coverage pipeline"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format: formats.color,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
                Some(wgpu::ColorTargetState {
                    format: formats.linear,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                }),
            ],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: formats.depth,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("MSAA test triangle"),
        color_attachments: &[
            Some(wgpu::RenderPassColorAttachment {
                view: color,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            }),
            Some(wgpu::RenderPassColorAttachment {
                view: linear,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            }),
        ],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    pass.draw(0..3, 0..1);
}

fn copy_target(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("4x4 readback"),
        size: 1024,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: view.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(4),
            },
        },
        wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
    );
    buffer
}
fn readback(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Vec<u8> {
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .expect("GPU completion");
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .expect("readback callback")
        .expect("mapped");
    let data = slice.get_mapped_range().expect("mapped bytes").to_vec();
    buffer.unmap();
    data
}

#[test]
#[ignore = "bounded 4x4 native GPU coverage/resolve validation"]
fn native_color_coverage_and_nonaveraged_scalar_depth() {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .expect("GPU adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: required_features(&adapter),
        ..Default::default()
    }))
    .expect("GPU device");
    let formats = Formats::new(wgpu::TextureFormat::Rgba8Unorm);
    let sampling = Sampling::for_adapter(&adapter, formats, 4);
    assert!(
        sampling.samples > 1,
        "GPU must provide actual MSAA for this regression"
    );
    let ms = Multisampled::new(&device, (4, 4), formats, sampling);
    let color = test_target(&device, formats.color, true);
    let scalar = test_target(&device, formats.linear, true);
    let depth = test_target(&device, formats.depth, false);
    let mut encoder = device.create_command_encoder(&Default::default());
    draw_triangle(
        &device,
        &mut encoder,
        &ms.color,
        &ms.linear,
        &ms.depth,
        formats,
        sampling.samples,
    );
    assert_eq!(
        ms.resolve_depth(&mut encoder, &depth),
        !sampling.replay_depth()
    );
    assert_eq!(
        ms.resolve_scene(&mut encoder, &color, &scalar),
        !sampling.replay_depth()
    );
    if sampling.replay_depth() {
        let scratch = test_target(&device, formats.color, false);
        draw_triangle(&device, &mut encoder, &scratch, &scalar, &depth, formats, 1);
    }
    let cb = copy_target(&device, &mut encoder, &color);
    let db = copy_target(&device, &mut encoder, &scalar);
    queue.submit([encoder.finish()]);
    let pixels = readback(&device, &cb);
    let depths = readback(&device, &db);
    let mut partial = 0;
    for y in 0..4 {
        for x in 0..4 {
            let c = pixels[y * 256 + x * 4];
            if c > 0 && c < 255 {
                partial += 1;
            }
            let i = y * 256 + x * 2;
            let d = u16::from_le_bytes([depths[i], depths[i + 1]]);
            assert!(
                d == 0x3400 || d == 0x3c00,
                "depth must be .25 or 1, not a fractional coverage average: {d:x}"
            );
        }
    }
    assert!(
        partial > 0,
        "diagonal edge must have actual fractional coverage"
    );
    println!(
        "{:?}: {:?}, {} partially covered pixels",
        adapter.get_info().backend,
        sampling,
        partial
    );
}

#[test]
fn selection_does_not_increase_requested_sample_count() {
    assert_eq!(select_count(0, |_| true), 1);
    assert_eq!(select_count(2, |n| n == 1 || n == 4), 1);
    assert_eq!(select_count(4, |n| n <= 2), 2);
    assert_eq!(select_count(4, |_| true), 4);
}
#[test]
fn resolve_wgsl_is_valid() {
    let module = naga::front::wgsl::parse_str(include_str!("../shaders/msaa_resolve.wgsl"))
        .expect("parse resolve shader");
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("validate resolve shader");
}
