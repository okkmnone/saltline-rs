//! Bounded HDR bloom pyramid, composited before tone mapping.
use wgpu::util::DeviceExt;

struct Step {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    up: bool,
}
pub(super) struct Bloom {
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    steps: Vec<Step>,
}
impl Bloom {
    pub fn new(
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        size: (u32, u32),
        mix: f32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HDR bloom filters"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/bloom.wgsl").into()),
        });
        let pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("HDR bloom pyramid"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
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
        };
        let down = pipeline("fs_down");
        let up = pipeline("fs_up");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sizes: Vec<_> = (1..=6)
            .map(|level| ((size.0 >> level).max(1), (size.1 >> level).max(1)))
            .collect();
        let downs: Vec<_> = sizes.iter().map(|&s| target(device, s)).collect();
        let ups: Vec<_> = sizes[..5].iter().map(|&s| target(device, s)).collect();
        let mut steps = Vec::new();
        for i in 0..6 {
            let low = if i == 0 { source } else { &downs[i - 1] };
            let params = [if i == 0 { 1.0 } else { 0.0 }, mix, 0.0, 0.0];
            steps.push(Step {
                view: downs[i].clone(),
                bind: binding(device, &down, low, low, &sampler, params),
                up: false,
            });
        }
        for i in (0..5).rev() {
            let low = if i == 4 { &downs[5] } else { &ups[i + 1] };
            steps.push(Step {
                view: ups[i].clone(),
                bind: binding(device, &up, low, &downs[i], &sampler, [0.0, mix, 0.0, 0.0]),
                up: true,
            });
        }
        Self { down, up, steps }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.steps.last().expect("bloom pyramid").view
    }

    pub fn streak_source(&self) -> &wgpu::TextureView {
        &self.steps[2].view
    }

    pub fn metering_view(&self) -> &wgpu::TextureView {
        &self.steps[5].view
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder) {
        for step in &self.steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("HDR bloom filter"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &step.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(if step.up { &self.up } else { &self.down });
            pass.set_bind_group(0, &step.bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
fn target(device: &wgpu::Device, size: (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("HDR bloom level"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}
fn binding(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    low: &wgpu::TextureView,
    high: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    params: [f32; 4],
) -> wgpu::BindGroup {
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("bloom filter parameters"),
        contents: bytemuck::cast_slice(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bloom sources"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(low),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(high),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: uniform.as_entire_binding(),
            },
        ],
    })
}
