//! Portable multisampled render attachments and explicit, non-averaging depth resolution.
//!
//! The caller owns the scene vertex/fragment pipelines and supplies a depth-only
//! replay when the selected strategy requires it. No camera conventions or game
//! types are part of this module.

/// The formats used by every multisampled geometry pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formats {
    pub color: wgpu::TextureFormat,
    pub depth: wgpu::TextureFormat,
    /// Floating-point auxiliary depth or other scalar per-fragment data.
    pub linear: wgpu::TextureFormat,
}
impl Formats {
    pub const fn new(color: wgpu::TextureFormat) -> Self {
        Self {
            color,
            depth: wgpu::TextureFormat::Depth24Plus,
            linear: wgpu::TextureFormat::R16Float,
        }
    }
}

/// Select direct sample reads or caller-provided single-sample depth replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepthStrategy {
    Direct,
    Replay,
}

/// Negotiated sample count and depth strategy. Query before creating pipelines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampling {
    pub samples: u32,
    pub depth_strategy: DepthStrategy,
}
impl Sampling {
    pub const SINGLE: Self = Self {
        samples: 1,
        depth_strategy: DepthStrategy::Direct,
    };
    pub fn for_adapter(adapter: &wgpu::Adapter, formats: Formats, requested: u32) -> Self {
        let count = select_count(requested, |n| {
            [formats.color, formats.depth, formats.linear]
                .into_iter()
                .all(|f| {
                    let caps = adapter.get_texture_format_features(f);
                    caps.allowed_usages
                        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                        && caps.flags.sample_count_supported(n)
                })
                && (n == 1
                    || adapter
                        .get_texture_format_features(formats.color)
                        .flags
                        .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE))
        });
        // Conservatively avoid multisampled texture reads on the GL backend:
        // advertised attachment support does not guarantee shader support.
        let readable = [formats.depth, formats.linear].into_iter().all(|f| {
            adapter
                .get_texture_format_features(f)
                .allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING)
        });
        let replay = count > 1 && (adapter.get_info().backend == wgpu::Backend::Gl || !readable);
        Self {
            samples: count,
            depth_strategy: if replay {
                DepthStrategy::Replay
            } else {
                DepthStrategy::Direct
            },
        }
    }
    /// Consumers may force the conservative path after a driver-specific failure.
    pub const fn with_depth_replay(self) -> Self {
        Self {
            depth_strategy: if self.samples > 1 {
                DepthStrategy::Replay
            } else {
                DepthStrategy::Direct
            },
            ..self
        }
    }
    pub const fn replay_depth(self) -> bool {
        matches!(self.depth_strategy, DepthStrategy::Replay)
    }
}
fn select_count(requested: u32, supported: impl Fn(u32) -> bool) -> u32 {
    [16, 8, 4, 2, 1]
        .into_iter()
        .find(|&n| n <= requested.max(1) && supported(n))
        .unwrap_or(1)
}

/// Device feature required to use adapter-specific sample counts such as 2x.
pub fn required_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
}

/// Request the source's maximum, or ordinary trilinear sampling on backends
/// that cannot promise anisotropic filtering.
pub fn anisotropy(adapter: &wgpu::Adapter, requested: u16) -> u16 {
    if adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING)
    {
        requested.clamp(1, 16)
    } else {
        1
    }
}

fn attachment(
    device: &wgpu::Device,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    count: u32,
    label: &str,
    sampleable: bool,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if sampleable {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

struct DepthResolve {
    linear_pipeline: wgpu::RenderPipeline,
    linear_bind: wgpu::BindGroup,
    depth_pipeline: wgpu::RenderPipeline,
    depth_bind: wgpu::BindGroup,
}
pub struct Multisampled {
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub overlay_depth: wgpu::TextureView,
    pub linear: wgpu::TextureView,
    resolve: Option<DepthResolve>,
}
impl Multisampled {
    pub fn new(
        device: &wgpu::Device,
        size: (u32, u32),
        formats: Formats,
        sampling: Sampling,
    ) -> Self {
        let count = sampling.samples;
        assert!(
            count > 1,
            "multisampled attachments require at least two samples"
        );
        let direct = !sampling.replay_depth();
        let color = attachment(device, size, formats.color, count, "MSAA color", false);
        let depth = attachment(device, size, formats.depth, count, "MSAA depth", direct);
        let overlay_depth = attachment(
            device,
            size,
            formats.depth,
            count,
            "MSAA overlay depth",
            false,
        );
        let linear = attachment(
            device,
            size,
            formats.linear,
            count,
            "MSAA linear depth",
            direct,
        );
        let resolve = direct.then(|| Self::depth_resolve(device, formats, &linear, &depth));
        Self {
            color,
            depth,
            overlay_depth,
            linear,
            resolve,
        }
    }
    fn depth_resolve(
        device: &wgpu::Device,
        formats: Formats,
        linear: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) -> DepthResolve {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("separate MSAA depth resolve"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/msaa_resolve.wgsl").into()),
        });
        let linear_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("MSAA scalar resolve"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_linear"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: formats.linear,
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
        });
        let linear_bind = texture_bind(device, &linear_pipeline, 0, linear);
        let depth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("resolve hardware depth"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_hardware_depth"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: formats.depth,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let depth_bind = texture_bind(device, &depth_pipeline, 1, depth);
        DepthResolve {
            linear_pipeline,
            linear_bind,
            depth_pipeline,
            depth_bind,
        }
    }
    /// Resolve the original hardware depth before optional overlay geometry.
    /// Returns false when the caller must replay depth instead.
    pub fn resolve_depth(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
    ) -> bool {
        let Some(resolve) = &self.resolve else {
            return false;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("MSAA hardware depth resolve"),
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
        pass.set_pipeline(&resolve.depth_pipeline);
        pass.set_bind_group(0, &resolve.depth_bind, &[]);
        pass.draw(0..3, 0..1);
        true
    }
    /// Resolve color by hardware averaging, and scalar depth by sample zero.
    /// Returns false if the scalar depth must be supplied by caller replay.
    pub fn resolve_scene(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        linear: &wgpu::TextureView,
    ) -> bool {
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hardware MSAA color resolve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color,
                    resolve_target: Some(color),
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                ..Default::default()
            });
        }
        let Some(resolve) = &self.resolve else {
            return false;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("MSAA scalar depth resolve"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: linear,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&resolve.linear_pipeline);
        pass.set_bind_group(0, &resolve.linear_bind, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}
fn texture_bind(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    binding: u32,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("MSAA resolve input"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

#[cfg(test)]
#[path = "msaa_tests.rs"]
mod tests;
