//! Low-cost world-only dynamic resolution; HUD remains full physical resolution.
use std::{borrow::Cow, cell::Cell};

use wgpu::util::DeviceExt;

use super::{
    atmosphere::{Atmosphere, AtmosphereSettings},
    bloom::Bloom,
    lens::Lens,
    msaa::{Formats, Multisampled, Sampling},
    post_aa::{MotionPass, MotionSettings, PostAa, PostAaSettings},
    shadow::ShadowPass,
};

/// Browser pixel budget, using physical drawable pixels rather than CSS pixels.
fn budgeted_scale(width: u32, height: u32, scale: f32, budget: Option<u32>) -> f32 {
    budget.map_or(scale, |limit| {
        let pixels = width.max(1) as f32 * height.max(1) as f32;
        scale.min((limit as f32 / pixels).sqrt())
    })
}

/// Returns an integer world target preserving the final output's aspect ratio.
pub fn scaled_size(width: u32, height: u32, scale: f32) -> (u32, u32) {
    let scale = scale.clamp(0.5, 1.0);
    (
        (width as f32 * scale).round().max(1.0) as u32,
        (height as f32 * scale).round().max(1.0) as u32,
    )
}

/// Generic exponential eye-response, with a game-authored time constant.
fn temporal_adaptation_rate(dt: f32, tau: f32, frames: u32) -> f32 {
    // The source initializes both adaptation targets before applying the
    // normal 1 - exp(-dt/tau) response from the third rendered frame.
    if frames < 2 {
        1.0
    } else {
        1.0 - (-dt.max(0.0) / tau.max(0.05)).exp()
    }
}

/// Browser jy(): screen-space sun projection with a 0.3-NDC edge fade.
/// WGSL texture coordinates are top-left, unlike the source GLSL.
fn projected_sun(
    camera: crate::world::scene::Camera,
    direction: glam::Vec3,
    aspect: f32,
) -> [f32; 3] {
    if camera.forward().dot(direction) <= 0.05 {
        return [0.5, 0.5, 0.0];
    }
    let clip = camera.view_projection(aspect) * (camera.eye + direction * 500.0).extend(1.0);
    if clip.w <= 0.0 {
        return [0.5, 0.5, 0.0];
    }
    let ndc = clip.truncate() / clip.w;
    let edge = ndc.x.abs().max(ndc.y.abs());
    [
        ndc.x * 0.5 + 0.5,
        0.5 - ndc.y * 0.5,
        1.0 - ((edge - 1.0) / 0.3).clamp(0.0, 1.0),
    ]
}

fn create_sun_uniform(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sun occlusion and flare parameters"),
        contents: bytemuck::cast_slice(&[0.5_f32, 0.5, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0]),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

fn sun_depth_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("nearest sun depth comparison"),
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    })
}

fn sun_layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn lens_texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn grade_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("world upscaling shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/upscale.wgsl"))),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("world upscale pipeline layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("linear world upscale to native-resolution HUD"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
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
    })
}

struct Targets {
    size: (u32, u32),
    view: wgpu::TextureView,
    depth: wgpu::TextureView,
    viewmodel_depth: Option<wgpu::TextureView>,
    linear_depth: wgpu::TextureView,
    exposure_views: [wgpu::TextureView; 2],
    exposure_binds: [wgpu::BindGroup; 2],
    composite_binds: [wgpu::BindGroup; 2],
    bloom: Option<Bloom>,
    atmosphere: Option<Atmosphere>,
    lens: Option<Lens>,
    msaa: Option<Multisampled>,
    motion: Option<MotionPass>,
    aa: Option<PostAa>,
}

/// Full-resolution world composite with restrained edge AA and filmic color.
/// HUD is drawn after this pass and remains sharp.
pub(super) struct ResolutionPass {
    scale: f32,
    dynamic_scale: f32,
    drawable_scale: f32,
    pixel_budget: Option<u32>,
    sampling: Sampling,
    output_format: wgpu::TextureFormat,
    source_aa: bool,
    motion_settings: Option<MotionSettings>,
    aa_settings: Option<PostAaSettings>,
    bloom_enabled: bool,
    atmosphere_settings: Option<AtmosphereSettings>,
    targets: Option<Targets>,
    pipeline: wgpu::RenderPipeline,
    exposure_pipeline: wgpu::RenderPipeline,
    exposure_layout: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    post_uniform: wgpu::Buffer,
    exposure_uniform: wgpu::Buffer,
    sun_uniform: wgpu::Buffer,
    sun_depth_sampler: wgpu::Sampler,
    visibility_rate: f32,
    flags: [f32; 2],
    last_scene_seconds: Option<f32>,
    exposure_rate: f32,
    adaptation_active: bool,
    adaptation_frames: Cell<u32>,
    current_adaptation: Cell<usize>,
}

impl ResolutionPass {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scale: f32,
        post_enabled: bool,
        ambient_occlusion: bool,
        bloom_enabled: bool,
    ) -> Self {
        let layout = Self::texture_layout(device);
        let post_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("postprocess AA and restrained color parameters"),
            contents: bytemuck::cast_slice(&[
                if post_enabled { 1.0_f32 } else { 0.0 },
                if ambient_occlusion { 1.0 } else { 0.0 },
                1.0,
                1.0,
                0.18,
                0.5,
                2.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
            ]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let exposure_uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("temporal HDR exposure adaptation parameters"),
            contents: bytemuck::cast_slice(&[1.0_f32, 1.0, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sun_uniform = create_sun_uniform(device);
        let sun_depth_sampler = sun_depth_sampler(device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear upscale sampler"),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pipeline = grade_pipeline(device, &layout, format);
        let (exposure_layout, exposure_pipeline) = Self::exposure_pipeline(device);
        Self {
            scale: scale.clamp(0.5, 1.0),
            dynamic_scale: 1.0,
            drawable_scale: 1.0,
            pixel_budget: None,
            sampling: Sampling::SINGLE,
            output_format: format,
            source_aa: false,
            motion_settings: None,
            aa_settings: None,
            bloom_enabled,
            atmosphere_settings: None,
            targets: None,
            pipeline,
            exposure_pipeline,
            exposure_layout,
            layout,
            sampler,
            post_uniform,
            exposure_uniform,
            sun_uniform,
            sun_depth_sampler,
            visibility_rate: 1.0,
            last_scene_seconds: None,
            exposure_rate: 1.0,
            adaptation_active: false,
            adaptation_frames: Cell::new(0),
            current_adaptation: Cell::new(0),
            flags: [
                if post_enabled { 1.0 } else { 0.0 },
                if ambient_occlusion { 1.0 } else { 0.0 },
            ],
        }
    }

    fn exposure_pipeline(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
        let exposure_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HDR automatic exposure meter source layout"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                sun_layout_entry(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let exposure_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("center-weighted HDR scene luminance meter"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!(
                "../shaders/auto_exposure.wgsl"
            ))),
        });
        let exposure_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("HDR luminance metering pipeline layout"),
                bind_group_layouts: &[Some(&exposure_layout)],
                immediate_size: 0,
            });
        let exposure_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("log-average HDR scene eye-adaptation metering"),
            layout: Some(&exposure_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &exposure_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &exposure_shader,
                entry_point: Some("fs_main"),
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
        });
        (exposure_layout, exposure_pipeline)
    }

    fn texture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world resolution texture layout"),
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
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                sun_layout_entry(6),
                lens_texture_entry(7),
                lens_texture_entry(8),
            ],
        })
    }

    /// Apply game-provided generic color grade without rebuilding render
    /// pipelines, leaving HUD/UIs at native sharpness.
    pub fn set_color_grade(
        &mut self,
        queue: &wgpu::Queue,
        grade: crate::world::scene::ColorGrade,
        scene_seconds: f32,
        height: u32,
    ) {
        if let Some(settings) = &self.aa_settings {
            settings.update(queue, scene_seconds, grade, height);
        }
        // The browser stabilizes eye adaptation across moving-camera frames.
        let dt = self.last_scene_seconds.map_or(1.0 / 60.0, |previous| {
            if scene_seconds >= previous {
                (scene_seconds - previous).min(0.25)
            } else {
                if let Some(settings) = &mut self.motion_settings {
                    settings.reset();
                }
                self.adaptation_frames.set(0);
                1.0 / 60.0
            }
        });
        self.last_scene_seconds = Some(scene_seconds);
        if self.adaptation_active != grade.auto_exposure {
            self.adaptation_frames.set(0);
            self.adaptation_active = grade.auto_exposure;
        }
        self.exposure_rate =
            temporal_adaptation_rate(dt, grade.adaptation_tau, self.adaptation_frames.get());
        self.visibility_rate = temporal_adaptation_rate(dt, 0.12, self.adaptation_frames.get());
        queue.write_buffer(
            &self.post_uniform,
            0,
            bytemuck::cast_slice(&[
                if self.source_aa { 0.0 } else { self.flags[0] },
                if self.atmosphere_settings.is_some() {
                    0.0
                } else {
                    self.flags[1]
                },
                grade.exposure.clamp(0.1, 2.0),
                grade.contrast.clamp(0.5, 2.0),
                grade.exposure_key.clamp(0.01, 1.0),
                grade.min_exposure.clamp(0.05, 8.0),
                grade.max_exposure.clamp(grade.min_exposure, 8.0),
                if grade.auto_exposure { 1.0 } else { 0.0 },
                if self.bloom_enabled {
                    grade.bloom_strength.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                if self.bloom_enabled {
                    grade.lens_dirt.max(0.0)
                } else {
                    0.0
                },
                if self.bloom_enabled {
                    grade.lens_streak.max(0.0)
                } else {
                    0.0
                },
                if self.source_aa { 1.0 } else { 0.0 },
            ]),
        );
    }

    /// Project the game-owned sun into the world camera; the HDR effect is optional.
    pub fn set_sun(
        &self,
        queue: &wgpu::Queue,
        camera: crate::world::scene::Camera,
        direction: glam::Vec3,
        aspect: f32,
        grade: crate::world::scene::ColorGrade,
        enabled: bool,
    ) {
        let sun = projected_sun(camera, direction, aspect);
        let strength = if enabled {
            grade.sun_flare_strength.max(0.0)
        } else {
            0.0
        };
        queue.write_buffer(
            &self.sun_uniform,
            0,
            bytemuck::cast_slice(&[
                sun[0],
                sun[1],
                if strength > 0.0 { sun[2] } else { 0.0 },
                aspect.max(0.1),
                grade.sun_color[0],
                grade.sun_color[1],
                grade.sun_color[2],
                strength,
            ]),
        );
    }

    pub fn configure_sampling(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sampling: Sampling,
        motion: bool,
        source_aa: bool,
    ) {
        self.sampling = sampling;
        self.output_format = format;
        self.source_aa = source_aa;
        self.aa_settings = source_aa.then(|| PostAaSettings::new(device));
        if source_aa {
            self.pipeline = grade_pipeline(device, &self.layout, wgpu::TextureFormat::Rgba8Unorm);
        }
        self.motion_settings = motion.then(|| MotionSettings::new(device));
    }

    pub fn set_motion_blur(&mut self, enabled: bool) {
        if let Some(settings) = &mut self.motion_settings
            && settings.enabled != enabled
        {
            settings.enabled = enabled;
            settings.reset();
            self.targets = None;
        }
    }

    pub fn update_motion(
        &mut self,
        queue: &wgpu::Queue,
        camera: crate::world::scene::Camera,
        aspect: f32,
        time: f32,
    ) {
        if let Some(settings) = &mut self.motion_settings {
            settings.update(queue, camera, aspect, time);
        }
    }

    pub fn replay_depth_views(
        &self,
    ) -> Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::TextureView)> {
        let t = self.targets.as_ref()?;
        self.sampling.replay_depth().then(|| {
            (
                &t.depth,
                t.viewmodel_depth.as_ref().expect("foreground replay depth"),
                &t.linear_depth,
            )
        })
    }

    pub fn resolve_world_depth(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(t) = &self.targets
            && let Some(ms) = &t.msaa
        {
            ms.resolve_depth(encoder, &t.depth);
        }
    }

    pub fn resolve_scene(&self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(t) = &self.targets
            && let Some(ms) = &t.msaa
        {
            ms.resolve_scene(encoder, &t.view, &t.linear_depth);
        }
    }

    pub fn configure_atmosphere(
        &mut self,
        device: &wgpu::Device,
        shadow: &wgpu::BindGroupLayout,
        steps: u32,
    ) {
        self.atmosphere_settings =
            (steps > 0).then(|| AtmosphereSettings::new(device, shadow, steps));
    }

    pub fn set_ao_taps(&mut self, taps: u32) {
        if let Some(settings) = &mut self.atmosphere_settings {
            settings.ao_taps = taps;
        }
    }

    pub fn set_atmosphere(
        &self,
        queue: &wgpu::Queue,
        camera: crate::world::scene::Camera,
        aspect: f32,
        sun: glam::Vec3,
        fog: [f32; 3],
        grade: crate::world::scene::ColorGrade,
    ) {
        if let Some(settings) = &self.atmosphere_settings {
            let mut grade = grade;
            if self.flags[1] <= 0.5 {
                grade.ao_strength = 0.0;
            }
            settings.update(queue, camera, aspect, sun, fog, grade);
        }
    }

    pub fn draw_atmosphere(&self, encoder: &mut wgpu::CommandEncoder, shadow: &ShadowPass) {
        if let Some(atmosphere) = self.targets.as_ref().and_then(|t| t.atmosphere.as_ref()) {
            atmosphere.draw(encoder, shadow, self.current_adaptation.get());
        }
    }

    pub fn set_pixel_budget(&mut self, budget: u32) {
        self.pixel_budget = Some(budget);
    }

    pub fn set_dynamic_scale(&mut self, scale: f32) {
        self.dynamic_scale = scale.clamp(0.6, 1.0);
    }

    pub fn set_drawable_dpi(&mut self, dpi: f64) {
        self.drawable_scale = if dpi.is_finite() && dpi > 2.0 {
            (2.0 / dpi) as f32
        } else {
            1.0
        };
    }

    pub fn effective_scale(&self, width: u32, height: u32) -> f32 {
        budgeted_scale(
            width,
            height,
            self.scale * self.dynamic_scale * self.drawable_scale,
            self.pixel_budget,
        )
    }

    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) {
        // At scale=1 this remains a native-size world target: the single
        // composite is where post-processing happens before the sharp HUD.
        let effective = self.effective_scale(width, height);
        // Browser cap can legitimately reduce the internal scale below .5
        // on high-DPI/borderless displays. Generic legacy scaled_size stays unchanged.
        let size = (
            (width as f32 * effective).round().max(1.0) as u32,
            (height as f32 * effective).round().max(1.0) as u32,
        );
        if self
            .targets
            .as_ref()
            .is_some_and(|targets| targets.size == size)
        {
            return;
        }
        let view = super::atmosphere::target(device, size, format, "world-only render target");
        let depth = super::graphics::make_depth(device, size.0, size.1);
        let viewmodel_depth = (format == wgpu::TextureFormat::Rgba16Float
            || self.sampling.replay_depth())
        .then(|| super::graphics::make_depth(device, size.0, size.1));
        let linear_depth = super::atmosphere::target(
            device,
            size,
            wgpu::TextureFormat::R16Float,
            "screen space linear depth meters",
        );
        // Source resize preserves 1x1 eye adaptation; reallocating it would
        // make every dynamic-resolution step flash.
        let exposure_views = self.targets.as_ref().map_or_else(
            || std::array::from_fn(|_| Self::exposure_target(device)),
            |t| t.exposure_views.clone(),
        );
        let atmosphere = self.atmosphere_settings.as_ref().map(|settings| {
            Atmosphere::new(
                device,
                &view,
                &linear_depth,
                size,
                &settings.uniform,
                &settings.shadow_layout,
                &exposure_views,
            )
        });
        let msaa = (self.sampling.samples > 1)
            .then(|| Multisampled::new(device, size, Formats::new(format), self.sampling));
        let scene_view = atmosphere.as_ref().map_or(&view, |a| &a.output);
        let motion = self
            .motion_settings
            .as_ref()
            .filter(|settings| settings.enabled)
            .map(|settings| {
                MotionPass::new(device, size, scene_view, &linear_depth, &settings.uniform)
            });
        let scene_view = motion.as_ref().map_or(scene_view, |m| &m.output);
        let aa = self
            .aa_settings
            .as_ref()
            .map(|settings| PostAa::new(device, size, self.output_format, &settings.uniform));
        let bloom = self
            .bloom_enabled
            .then(|| Bloom::new(device, scene_view, size, 0.62));
        let lens = bloom
            .as_ref()
            .map(|b| Lens::new(device, b, &exposure_views, &self.post_uniform));
        let meter_view = bloom.as_ref().map_or(scene_view, Bloom::metering_view);
        let exposure_binds = self.exposure_bindings(device, meter_view, &depth, &exposure_views);
        let composite_binds = self.composite_bindings(
            device,
            scene_view,
            &linear_depth,
            &exposure_views,
            bloom.as_ref(),
            lens.as_ref(),
        );
        if let Some(settings) = &mut self.motion_settings {
            settings.reset();
        }
        self.targets = Some(Targets {
            size,
            view,
            depth,
            viewmodel_depth,
            linear_depth,
            exposure_views,
            exposure_binds,
            composite_binds,
            bloom,
            atmosphere,
            lens,
            msaa,
            motion,
            aa,
        });
    }

    fn composite_bindings(
        &self,
        device: &wgpu::Device,
        scene_view: &wgpu::TextureView,
        linear_depth: &wgpu::TextureView,
        exposure_views: &[wgpu::TextureView; 2],
        bloom: Option<&Bloom>,
        lens: Option<&Lens>,
    ) -> [wgpu::BindGroup; 2] {
        std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("world upscale with temporally stable HDR exposure"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(scene_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.post_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(linear_depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&exposure_views[i]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(
                            bloom.map_or(scene_view, Bloom::view),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: self.sun_uniform.as_entire_binding(),
                    },
                    super::atmosphere::tex(7, lens.map_or(scene_view, |l| &l.dirt)),
                    super::atmosphere::tex(8, lens.map_or(scene_view, |l| &l.streak)),
                ],
            })
        })
    }

    fn exposure_bindings(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        exposure_views: &[wgpu::TextureView; 2],
    ) -> [wgpu::BindGroup; 2] {
        std::array::from_fn(|i| {
            // This binding always samples the opposite target from the one
            // being rendered this frame: no GPU read/write feedback loop.
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("HDR scene with previous-frame eye adaptation"),
                layout: &self.exposure_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&exposure_views[i]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.exposure_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: self.sun_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(&self.sun_depth_sampler),
                    },
                ],
            })
        })
    }

    fn exposure_target(device: &wgpu::Device) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("metered HDR scene luminance"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default())
    }

    pub fn views<'a>(
        &'a self,
        full_color: &'a wgpu::TextureView,
        full_depth: &'a wgpu::TextureView,
    ) -> (
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
    ) {
        if let Some(target) = self.targets.as_ref() {
            if let Some(ms) = &target.msaa {
                (&ms.color, &ms.depth, &ms.linear)
            } else {
                (&target.view, &target.depth, &target.linear_depth)
            }
        } else {
            (full_color, full_depth, full_color)
        }
    }

    pub fn viewmodel_depth<'a>(&'a self, fallback: &'a wgpu::TextureView) -> &'a wgpu::TextureView {
        self.targets
            .as_ref()
            .and_then(|t| {
                t.msaa
                    .as_ref()
                    .map(|m| &m.overlay_depth)
                    .or(t.viewmodel_depth.as_ref())
            })
            .unwrap_or(fallback)
    }

    pub fn composite(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        queue: &wgpu::Queue,
    ) {
        let Some(target) = self.targets.as_ref() else {
            return;
        };
        if let Some(motion) = &target.motion {
            motion.draw(encoder);
        }
        if let Some(bloom) = &target.bloom {
            bloom.draw(encoder);
        }
        let previous = self.current_adaptation.get();
        if let Some(lens) = &target.lens {
            lens.draw(encoder, previous);
        }
        let output = 1 - previous;
        queue.write_buffer(
            &self.exposure_uniform,
            0,
            bytemuck::cast_slice(&[
                self.exposure_rate,
                if self.adaptation_frames.get() > 0 {
                    0.0
                } else {
                    1.0
                },
                if self.adaptation_frames.get() < 2 {
                    1.0
                } else {
                    self.visibility_rate
                },
                0.0,
            ]),
        );
        // Sample last frame's meter; write the other target before the grade.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("meter HDR scene luminance for game-owned eye adaptation"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.exposure_views[output],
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
            pass.set_pipeline(&self.exposure_pipeline);
            pass.set_bind_group(0, &target.exposure_binds[previous], &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("composite lower resolution world to native framebuffer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.aa.as_ref().map_or(view, |a| &a.graded),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &target.composite_binds[output], &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(aa) = &target.aa {
            aa.draw(encoder, view);
        }
        self.current_adaptation.set(output);
        self.adaptation_frames
            .set(self.adaptation_frames.get().saturating_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporal_adaptation_does_not_flash_with_each_camera_frame() {
        // Browser eA() uses adaptTau=1.5 seconds and an exponential rate.
        assert_eq!(temporal_adaptation_rate(1.0 / 60.0, 1.5, 0), 1.0);
        assert_eq!(temporal_adaptation_rate(1.0 / 60.0, 1.5, 1), 1.0);
        let rate = temporal_adaptation_rate(1.0 / 60.0, 1.5, 2);
        assert!((rate - 0.01105).abs() < 0.0001);
        assert_eq!(temporal_adaptation_rate(0.0, 1.5, 2), 0.0);
        assert!(temporal_adaptation_rate(0.5, 1.5, 3) < 0.3);
        // Sudden doubling of metered scene luminance must not halve exposure
        // on one walking frame. The old stateless meter did exactly that.
        let adapted = 0.12 + (0.24 - 0.12) * rate;
        let old_exposure = (0.12_f32 / 0.12).powf(0.85);
        let new_exposure = (0.12_f32 / adapted).powf(0.85);
        assert!((old_exposure - new_exposure).abs() < 0.02);
        let instant_exposure = (0.12_f32 / 0.24).powf(0.85);
        assert!((old_exposure - instant_exposure).abs() > 0.4);
    }

    fn meter_clear_color(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        world_format: wgpu::TextureFormat,
        bloom: bool,
        depth_clear: f32,
    ) -> [u16; 2] {
        let output_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut resolution = ResolutionPass::new(device, output_format, 1.0, false, false, bloom);
        resolution.ensure(device, world_format, 64, 32);
        let targets = resolution.targets.as_ref().expect("world targets");
        queue.write_buffer(
            &resolution.sun_uniform,
            0,
            bytemuck::cast_slice(&[0.5_f32, 0.5, 1.0, 2.0, 1.0, 0.72, 0.42, 0.16]),
        );
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HDR regression output"),
            size: wgpu::Extent3d {
                width: 64,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: output_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let output_view = output.create_view(&Default::default());
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HDR metering regression readback"),
            size: 8,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("constant overbright linear scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 4.0,
                            g: 4.0,
                            b: 4.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(depth_clear),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
        }
        resolution.composite(&mut encoder, &output_view, queue);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: targets.exposure_views[resolution.current_adaptation.get()].texture(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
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
        read_meter(device, &staging)
    }

    fn read_meter(device: &wgpu::Device, staging: &wgpu::Buffer) -> [u16; 2] {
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
            .expect("HDR meter GPU completion");
        recv.recv_timeout(std::time::Duration::from_secs(2))
            .expect("HDR meter readback callback")
            .expect("HDR meter buffer mapping");
        let mapped = slice.get_mapped_range().expect("HDR meter readback");
        let bits = [
            u16::from_le_bytes([mapped[0], mapped[1]]),
            u16::from_le_bytes([mapped[2], mapped[3]]),
        ];
        drop(mapped);
        staging.unmap();
        bits
    }

    #[test]
    #[ignore = "bounded 64x32 native GPU radiance regression"]
    fn hdr_meter_preserves_overbright_energy_through_bloom() {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("native test adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .expect("native test device");
        let [ldr, _] = meter_clear_color(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            false,
            1.0,
        );
        let [hdr, visible] = meter_clear_color(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba16Float,
            false,
            1.0,
        );
        let [bloom, blocked] =
            meter_clear_color(&device, &queue, wgpu::TextureFormat::Rgba16Float, true, 0.5);
        // Positive binary16 encodings are monotonic. Allow two half-float ULPs
        // for log/exp and the filter arithmetic; 1.0 = 0x3c00, 4.0 = 0x4400.
        assert!(ldr.abs_diff(0x3c00) <= 2, "LDR meter: {ldr:#06x}");
        assert!(hdr.abs_diff(0x4400) <= 2, "HDR meter: {hdr:#06x}");
        assert!(bloom.abs_diff(0x4400) <= 2, "HDR bloom meter: {bloom:#06x}");
        assert_eq!(visible, 0x3c00, "clear sky must be fully visible");
        assert_eq!(blocked, 0, "opaque depth must hide the sun");
        println!(
            "HDR meter: LDR={ldr:#06x}, HDR={hdr:#06x}, HDR bloom={bloom:#06x}; sun open={visible:#06x}, blocked={blocked:#06x}"
        );
    }

    #[test]
    fn sun_projection_and_temporal_visibility_match_source() {
        let camera = crate::world::scene::Camera {
            eye: glam::Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let centered = projected_sun(camera, camera.forward(), 16.0 / 9.0);
        assert!((centered[0] - 0.5).abs() < 1e-6);
        assert!((centered[1] - 0.5).abs() < 1e-6);
        assert_eq!(centered[2], 1.0);
        assert_eq!(projected_sun(camera, -camera.forward(), 16.0 / 9.0)[2], 0.0);
        let elevated = projected_sun(
            camera,
            (camera.forward() + glam::Vec3::Y * 0.25).normalize(),
            16.0 / 9.0,
        );
        assert!(elevated[1] < 0.5);
        assert_eq!(temporal_adaptation_rate(1.0 / 60.0, 0.12, 1), 1.0);
        assert!((temporal_adaptation_rate(1.0 / 60.0, 0.12, 2) - 0.129675).abs() < 0.00001);
    }

    #[test]
    #[ignore = "bounded native GPU resolution history regression"]
    fn scene_resize_keeps_exposure_history() {
        let (device, _) = crate::render::atmosphere::tests::test_device();
        let mut pass = ResolutionPass::new(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            1.0,
            false,
            false,
            false,
        );
        pass.ensure(&device, wgpu::TextureFormat::Rgba16Float, 32, 16);
        pass.set_drawable_dpi(3.0);
        assert!((pass.effective_scale(32, 16) - 2.0 / 3.0).abs() < 1e-6);
        pass.set_drawable_dpi(1.25);
        assert_eq!(pass.effective_scale(32, 16), 1.0);
        let before = pass
            .targets
            .as_ref()
            .expect("initial targets")
            .exposure_views
            .clone();
        pass.current_adaptation.set(1);
        pass.adaptation_frames.set(37);
        pass.set_dynamic_scale(0.8);
        pass.ensure(&device, wgpu::TextureFormat::Rgba16Float, 32, 16);
        let after = pass.targets.as_ref().expect("resized targets");
        assert_eq!(after.size, (26, 13));
        assert_eq!(before, after.exposure_views);
        assert_eq!(pass.current_adaptation.get(), 1);
        assert_eq!(pass.adaptation_frames.get(), 37);
    }
    #[test]
    fn source_pixel_caps_preserve_default_and_limit_large_drawables() {
        use crate::GraphicQuality;
        assert_eq!(
            budgeted_scale(1280, 720, 1.0, Some(GraphicQuality::High.pixel_budget())),
            1.0
        );
        let s = budgeted_scale(3840, 2160, 1.0, Some(GraphicQuality::High.pixel_budget()));
        assert!((s - 0.52659).abs() < 0.001);
        let s = budgeted_scale(7680, 4320, 1.0, Some(GraphicQuality::Low.pixel_budget()));
        assert!(s < 0.5);
        let low = budgeted_scale(
            1280,
            720,
            0.7 * 0.6,
            Some(GraphicQuality::Low.pixel_budget()),
        );
        assert!((low - 0.42).abs() < 0.00001);
    }
    #[test]
    fn scale_halves_only_world_target() {
        assert_eq!(scaled_size(1280, 720, 0.5), (640, 360));
        assert_eq!(scaled_size(1280, 720, 1.0), (1280, 720));
        assert_eq!(scaled_size(1, 1, 0.5), (1, 1));
        assert_eq!(scaled_size(100, 100, 0.25), (50, 50));
    }
}
