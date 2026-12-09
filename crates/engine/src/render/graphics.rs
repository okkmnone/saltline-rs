//! Shared graphics backend used by the native window and GPU screenshot harness.
use std::{borrow::Cow, mem::size_of, sync::Arc};

use wgpu::util::DeviceExt;

use super::{
    environment::{CUBE_UV_WGSL, EnvironmentLighting},
    graph::{RenderGraph, Stage},
    lights::LightSystem,
    mesh::{GpuMesh, Vertex},
    msaa,
    profile::{RenderFeatures, RenderProfile},
    quality::GraphicQuality,
    reflection::PlanarReflection,
    resolution::ResolutionPass,
    shadow::ShadowPass,
    text::FontRenderer,
};
use crate::{
    assets::pcg::textures::TextureRecipe,
    presentation::ui::{Ui, UiVertex},
    world::scene::{
        Camera, ProceduralMaterialDefinition, ProceduralMaterialPack, Scene, TextureSource,
        VisualAssets,
    },
};

/// One generic shader program per pass, reused for initialization and fallback.
const DEFAULT_WORLD_SHADER: &str = include_str!("../shaders/world.wgsl");
const DEFAULT_SKY_SHADER: &str = include_str!("../shaders/sky.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub fog: [f32; 4],
    pub sun: [f32; 4],
    pub inverse_view_proj: [[f32; 4]; 4],
    pub viewport: [f32; 4],
}

pub(super) struct ProceduralMaterialGpu {
    pub(super) buffer: wgpu::Buffer,
}

pub(super) struct Graphics {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    world_pipeline: wgpu::RenderPipeline,
    reflection_world_pipeline: Option<wgpu::RenderPipeline>,
    reflection_sky_pipeline: Option<wgpu::RenderPipeline>,
    samples: u32,
    material_anisotropy: u16,
    depth_replay_pipeline: Option<wgpu::RenderPipeline>,
    translucent_pipeline: wgpu::RenderPipeline,
    translucent_mesh: Option<GpuMesh>,
    world_effects: Option<(wgpu::RenderPipeline, GpuMesh)>,
    world_alpha_effects: Option<(wgpu::RenderPipeline, GpuMesh)>,
    viewmodel_effects: Option<(wgpu::RenderPipeline, GpuMesh)>,
    sky_pipeline: Option<wgpu::RenderPipeline>,
    ui_pipeline: wgpu::RenderPipeline,
    font_renderer: FontRenderer,
    resolution: ResolutionPass,
    format: wgpu::TextureFormat,
    world_format: wgpu::TextureFormat,
    camera_buffer: wgpu::Buffer,
    camera_bind: wgpu::BindGroup,
    camera_layout: wgpu::BindGroupLayout,
    sky_noise_layout: wgpu::BindGroupLayout,
    sky_noise_bind: wgpu::BindGroup,
    environment: EnvironmentLighting,
    render_features: RenderFeatures,
    planar_quality: f32,
    loaded_assets: Option<Arc<VisualAssets>>,
    shadow: ShadowPass,
    point_lights: LightSystem,
    reflection: PlanarReflection,
    viewmodel_camera_buffer: wgpu::Buffer,
    viewmodel_camera_bind: wgpu::BindGroup,
    meshes: [GpuMesh; crate::world::scene::Primitive::COUNT],
    ui_buffer: wgpu::Buffer,
    ui_capacity: usize,
    pub graph: RenderGraph,
}

impl Graphics {
    pub fn set_motion_blur(&mut self, enabled: bool) {
        self.resolution.set_motion_blur(enabled);
    }

    #[allow(dead_code)] // Generic renderer compatibility constructor.
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        render_scale: f32,
    ) -> Self {
        Self::with_features(
            device,
            queue,
            format,
            render_scale,
            RenderFeatures::for_profile(RenderProfile::default()),
        )
    }

    pub fn with_features(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        render_scale: f32,
        features: RenderFeatures,
    ) -> Self {
        let shadow_resolution = if render_scale >= 0.95 { 1024 } else { 512 };
        Self::with_features_and_shadow_resolution(
            device,
            queue,
            format,
            render_scale,
            features,
            shadow_resolution,
            0.5,
            false,
            format,
            0,
            msaa::Sampling::SINGLE,
            1,
            false,
            false,
        )
    }

    /// Apply browser-derived WGPU quality passes with negotiated MSAA.
    pub fn with_graphic_quality(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        render_scale: f32,
        quality: GraphicQuality,
        sampling: msaa::Sampling,
        material_anisotropy: u16,
    ) -> Self {
        let bloom_enabled = quality.preset().bloom;
        Self::with_graphic_quality_bloom(
            device,
            queue,
            format,
            render_scale,
            quality,
            bloom_enabled,
            sampling,
            material_anisotropy,
        )
    }

    /// Preserve identical quality settings when benchmarking the bloom pass.
    pub(crate) fn with_graphic_quality_bloom(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        render_scale: f32,
        quality: GraphicQuality,
        bloom_enabled: bool,
        sampling: msaa::Sampling,
        material_anisotropy: u16,
    ) -> Self {
        let preset = quality.preset();
        let mut features = RenderFeatures::for_profile(RenderProfile::Quality);
        features.ambient_occlusion = preset.ambient_occlusion;
        let mut graphics = Self::with_features_and_shadow_resolution(
            device,
            queue,
            format,
            render_scale,
            features,
            preset.shadow_resolution,
            preset.planar_reflection_scale,
            bloom_enabled && preset.bloom,
            wgpu::TextureFormat::Rgba16Float,
            preset.volumetric_steps,
            sampling,
            material_anisotropy,
            preset.motion_blur,
            true,
        );
        graphics.resolution.set_pixel_budget(quality.pixel_budget());
        graphics.resolution.set_ao_taps(quality.ao_taps());
        graphics
            .shadow
            .set_filter_taps(quality.shadow_filter_taps());
        graphics
    }

    #[allow(clippy::too_many_lines)] // Keep attachment and pipeline layout construction together.
    fn with_features_and_shadow_resolution(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        render_scale: f32,
        features: RenderFeatures,
        shadow_resolution: u32,
        planar_quality: f32,
        bloom_enabled: bool,
        world_format: wgpu::TextureFormat,
        volume_steps: u32,
        sampling: msaa::Sampling,
        material_anisotropy: u16,
        motion_blur: bool,
        source_aa: bool,
    ) -> Self {
        features.validate();
        let samples = sampling.samples;
        let (camera_buffer, camera_bind, camera_layout) = camera_resources(&device);
        let (viewmodel_camera_buffer, viewmodel_camera_bind) =
            viewmodel_camera_resources(&device, &camera_layout);
        let sky_noise_layout = sky_noise_layout(&device);
        let sky_noise_bind = sky_noise_bind_group(&device, &queue, &sky_noise_layout, None);
        let environment = EnvironmentLighting::new(&device, &camera_layout);
        let procedural_material_gpu = procedural_material_gpu(&device, None);
        let starter_texture = TextureRecipe::checkerboard()
            .generate()
            .expect("built-in starter texture recipe must be valid");
        let (material_view, material_sampler) =
            ground_mask_resources(&device, &queue, Some(&starter_texture), material_anisotropy);
        let (detail_view, detail_sampler) =
            ground_mask_resources(&device, &queue, None, material_anisotropy);
        let (normal_view, _) = ground_mask_resources(&device, &queue, None, material_anisotropy);
        let shadow = ShadowPass::with_resolution(&device, shadow_resolution, features.shadow_maps);
        let point_lights = LightSystem::new(&device);
        let reflection = PlanarReflection::new(
            &device,
            &camera_layout,
            world_format,
            material_view,
            material_sampler,
            detail_view,
            detail_sampler,
            normal_view,
            procedural_material_gpu,
            &environment,
            material_anisotropy,
        );
        let world_pipeline = create_world_pipeline(
            &device,
            world_format,
            &camera_layout,
            &reflection.layout,
            &shadow.layout,
            &point_lights.layout,
            DEFAULT_WORLD_SHADER,
            samples,
        );
        let translucent_pipeline = create_translucent_pipeline(
            &device,
            world_format,
            &camera_layout,
            &reflection.layout,
            &shadow.layout,
            &point_lights.layout,
            DEFAULT_WORLD_SHADER,
            samples,
            EffectPass::ViewmodelAlpha,
        );
        let (sky_pipeline, ui_pipeline) = create_screen_pipelines(
            &device,
            world_format,
            format,
            features,
            &camera_layout,
            &sky_noise_layout,
            DEFAULT_SKY_SHADER,
            samples,
        );
        let reflection_world_pipeline = (samples > 1).then(|| {
            create_world_pipeline(
                &device,
                world_format,
                &camera_layout,
                &reflection.layout,
                &shadow.layout,
                &point_lights.layout,
                DEFAULT_WORLD_SHADER,
                1,
            )
        });
        let reflection_sky_pipeline = if samples > 1 {
            create_screen_pipelines(
                &device,
                world_format,
                format,
                features,
                &camera_layout,
                &sky_noise_layout,
                DEFAULT_SKY_SHADER,
                1,
            )
            .0
        } else {
            None
        };
        let depth_replay_pipeline = sampling.replay_depth().then(|| {
            create_world_pipeline(
                &device,
                world_format,
                &camera_layout,
                &reflection.layout,
                &shadow.layout,
                &point_lights.layout,
                DEFAULT_WORLD_SHADER,
                0,
            )
        });
        let font_renderer = FontRenderer::new(&device, format);
        let mut resolution = ResolutionPass::new(
            &device,
            format,
            render_scale,
            features.anti_aliasing,
            features.ambient_occlusion,
            bloom_enabled,
        );
        resolution.configure_atmosphere(&device, &shadow.layout, volume_steps);
        resolution.configure_sampling(&device, format, sampling, motion_blur, source_aa);
        let meshes = std::array::from_fn(|id| GpuMesh::new(&device, id, None));
        let ui_capacity = 4096;
        let ui_buffer = allocate_ui_buffer(&device, ui_capacity);

        Self {
            device,
            queue,
            world_pipeline,
            reflection_world_pipeline,
            reflection_sky_pipeline,
            samples,
            material_anisotropy,
            depth_replay_pipeline,
            translucent_pipeline,
            translucent_mesh: None,
            world_effects: None,
            world_alpha_effects: None,
            viewmodel_effects: None,
            sky_pipeline,
            ui_pipeline,
            font_renderer,
            resolution,
            format,
            world_format,
            camera_buffer,
            camera_bind,
            camera_layout,
            sky_noise_layout,
            sky_noise_bind,
            environment,
            render_features: features,
            planar_quality,
            loaded_assets: None,
            shadow,
            point_lights,
            reflection,
            viewmodel_camera_buffer,
            viewmodel_camera_bind,
            meshes,
            ui_buffer,
            ui_capacity,
            graph: RenderGraph::for_features(features),
        }
    }

    pub fn render_scale(&self, width: u32, height: u32) -> f32 {
        self.resolution.effective_scale(width, height)
    }

    pub fn set_drawable_dpi(&mut self, dpi: f64) {
        self.resolution.set_drawable_dpi(dpi);
    }

    pub fn set_dynamic_scale(&mut self, scale: f32) {
        self.resolution.set_dynamic_scale(scale);
    }

    /// Switch between game-defined visuals and out-of-the-box PCG defaults.
    /// Content is cached by shared pack identity; neither path knows gameplay.
    fn ensure_visual_assets(&mut self, scene: &Scene) {
        match (&self.loaded_assets, &scene.visual_assets) {
            (None, None) => return,
            (Some(previous), Some(next)) if Arc::ptr_eq(previous, next) => return,
            _ => {}
        }
        let assets = scene.visual_assets.as_deref();
        if let Some(assets) = assets {
            assert!(
                assets.validate(),
                "Application supplied invalid visual resources"
            );
        }
        let starter_texture = if assets.is_none() {
            Some(
                TextureRecipe::checkerboard()
                    .generate()
                    .expect("built-in starter texture recipe must be valid"),
            )
        } else {
            None
        };
        let material_texture = assets
            .and_then(|pack| pack.material_texture.as_ref())
            .or(starter_texture.as_ref());
        let (view, sampler) = ground_mask_resources(
            &self.device,
            &self.queue,
            material_texture,
            self.material_anisotropy,
        );
        let detail_texture = assets.and_then(|pack| pack.detail_texture.as_ref());
        let (detail_view, detail_sampler) = ground_mask_resources(
            &self.device,
            &self.queue,
            detail_texture,
            self.material_anisotropy,
        );
        let normal_texture = assets.and_then(|pack| pack.normal_texture.as_ref());
        let (normal_view, _) = ground_mask_resources(
            &self.device,
            &self.queue,
            normal_texture,
            self.material_anisotropy,
        );
        let [layer0_view, layer1_view, decal_view] =
            material_layer_views(&self.device, &self.queue, assets, self.material_anisotropy);
        let ground_detail = assets.and_then(|pack| pack.ground_detail_texture.as_ref());
        let (ground_detail_view, _) = ground_mask_resources(
            &self.device,
            &self.queue,
            ground_detail,
            self.material_anisotropy,
        );
        let ground_normal = assets.and_then(|pack| pack.ground_detail_normal_texture.as_ref());
        let (ground_normal_view, _) = ground_mask_resources(
            &self.device,
            &self.queue,
            ground_normal,
            self.material_anisotropy,
        );
        let ground_marks = assets.and_then(|pack| pack.mark_texture.as_ref());
        let (mark_view, _) = ground_mask_resources(
            &self.device,
            &self.queue,
            ground_marks,
            self.material_anisotropy,
        );
        self.capture_procedural_sky_environment(assets);
        let procedural_material_gpu = procedural_material_gpu(
            &self.device,
            assets.and_then(|pack| pack.procedural_materials.as_ref()),
        );
        self.reflection.replace_material(
            &self.device,
            view,
            sampler,
            detail_view,
            detail_sampler,
            normal_view,
            layer0_view,
            layer1_view,
            ground_detail_view,
            ground_normal_view,
            mark_view,
            decal_view,
            procedural_material_gpu,
        );
        self.reload_material_pipelines(assets);
        self.meshes = std::array::from_fn(|i| {
            let custom = i
                .checked_sub(3)
                .and_then(|slot| assets.and_then(|pack| pack.custom_meshes.get(slot)))
                .and_then(Option::as_ref);
            GpuMesh::new(&self.device, i, custom)
        });
        self.loaded_assets = scene.visual_assets.clone();
    }

    fn reload_additive_effects(
        &mut self,
        assets: Option<&VisualAssets>,
        world_shader: &'static str,
    ) {
        self.world_effects =
            assets
                .and_then(|pack| pack.world_effect_mesh.as_ref())
                .map(|source| {
                    let pipeline = create_translucent_pipeline(
                        &self.device,
                        self.world_format,
                        &self.camera_layout,
                        &self.reflection.layout,
                        &self.shadow.layout,
                        &self.point_lights.layout,
                        world_shader,
                        self.samples,
                        EffectPass::WorldAdditive,
                    );
                    (
                        pipeline,
                        GpuMesh::new(
                            &self.device,
                            crate::world::scene::Primitive::CustomA.index(),
                            Some(source),
                        ),
                    )
                });
    }

    fn reload_viewmodel_effects(
        &mut self,
        assets: Option<&VisualAssets>,
        world_shader: &'static str,
    ) {
        self.viewmodel_effects = assets
            .and_then(|pack| pack.viewmodel_effect_mesh.as_ref())
            .map(|source| {
                let pipeline = create_translucent_pipeline(
                    &self.device,
                    self.world_format,
                    &self.camera_layout,
                    &self.reflection.layout,
                    &self.shadow.layout,
                    &self.point_lights.layout,
                    world_shader,
                    self.samples,
                    EffectPass::ViewmodelAdditive,
                );
                (
                    pipeline,
                    GpuMesh::new(
                        &self.device,
                        crate::world::scene::Primitive::CustomA.index(),
                        Some(source),
                    ),
                )
            });
    }

    fn reload_world_alpha(&mut self, assets: Option<&VisualAssets>, world_shader: &'static str) {
        self.world_alpha_effects =
            assets
                .and_then(|pack| pack.world_alpha_mesh.as_ref())
                .map(|source| {
                    let pipeline = create_translucent_pipeline(
                        &self.device,
                        self.world_format,
                        &self.camera_layout,
                        &self.reflection.layout,
                        &self.shadow.layout,
                        &self.point_lights.layout,
                        world_shader,
                        self.samples,
                        EffectPass::WorldAlpha,
                    );
                    (
                        pipeline,
                        GpuMesh::new(
                            &self.device,
                            crate::world::scene::Primitive::CustomA.index(),
                            Some(source),
                        ),
                    )
                });
    }

    fn reload_material_pipelines(&mut self, assets: Option<&VisualAssets>) {
        let world_shader = assets.map_or(DEFAULT_WORLD_SHADER, |pack| pack.world_shader);
        self.world_pipeline = create_world_pipeline(
            &self.device,
            self.world_format,
            &self.camera_layout,
            &self.reflection.layout,
            &self.shadow.layout,
            &self.point_lights.layout,
            world_shader,
            self.samples,
        );
        self.translucent_pipeline = create_translucent_pipeline(
            &self.device,
            self.world_format,
            &self.camera_layout,
            &self.reflection.layout,
            &self.shadow.layout,
            &self.point_lights.layout,
            world_shader,
            self.samples,
            EffectPass::ViewmodelAlpha,
        );
        self.translucent_mesh = assets
            .and_then(|pack| pack.translucent_mesh.as_ref())
            .map(|mesh| GpuMesh::new(&self.device, 19, Some(mesh)));
        let (sky, ui) = create_screen_pipelines(
            &self.device,
            self.world_format,
            self.format,
            self.render_features,
            &self.camera_layout,
            &self.sky_noise_layout,
            assets.map_or(DEFAULT_SKY_SHADER, |pack| pack.sky_shader),
            self.samples,
        );
        self.reload_additive_effects(assets, world_shader);
        self.reload_world_alpha(assets, world_shader);
        self.reload_viewmodel_effects(assets, world_shader);
        self.reflection_world_pipeline = (self.samples > 1).then(|| {
            create_world_pipeline(
                &self.device,
                self.world_format,
                &self.camera_layout,
                &self.reflection.layout,
                &self.shadow.layout,
                &self.point_lights.layout,
                world_shader,
                1,
            )
        });
        self.reflection_sky_pipeline = if self.samples > 1 {
            create_screen_pipelines(
                &self.device,
                self.world_format,
                self.format,
                self.render_features,
                &self.camera_layout,
                &self.sky_noise_layout,
                assets.map_or(DEFAULT_SKY_SHADER, |p| p.sky_shader),
                1,
            )
            .0
        } else {
            None
        };
        if self.depth_replay_pipeline.is_some() {
            self.depth_replay_pipeline = Some(create_world_pipeline(
                &self.device,
                self.world_format,
                &self.camera_layout,
                &self.reflection.layout,
                &self.shadow.layout,
                &self.point_lights.layout,
                world_shader,
                0,
            ));
        }
        self.sky_pipeline = sky;
        self.ui_pipeline = ui;
    }

    /// Capture one game-defined procedural environment whenever its asset pack
    /// changes, not once per frame.
    fn capture_procedural_sky_environment(&mut self, assets: Option<&VisualAssets>) {
        let sky_noise_texture = assets.and_then(|pack| pack.sky_noise_texture.as_ref());
        self.sky_noise_bind = sky_noise_bind_group(
            &self.device,
            &self.queue,
            &self.sky_noise_layout,
            sky_noise_texture,
        );
        if let Some(pack) = assets.filter(|pack| pack.sky_shader.contains("fs_environment")) {
            let environment_pipeline = create_environment_capture_pipeline(
                &self.device,
                &self.camera_layout,
                &self.sky_noise_layout,
                pack.sky_shader,
            );
            self.environment.capture(
                &self.device,
                &self.queue,
                &environment_pipeline,
                &self.sky_noise_bind,
                pack.sun_direction,
            );
        }
    }

    fn update_post_camera(
        &self,
        camera: Camera,
        sun: glam::Vec3,
        aspect: f32,
        fog: [f32; 3],
        grade: crate::world::scene::ColorGrade,
    ) {
        self.resolution.set_sun(
            &self.queue,
            camera,
            sun,
            aspect,
            grade,
            self.world_format == wgpu::TextureFormat::Rgba16Float,
        );
        self.resolution
            .set_atmosphere(&self.queue, camera, aspect, sun, fog, grade);
    }

    fn upload_scene_lights(&mut self, scene: &Scene, camera: Camera, sun: glam::Vec3) {
        let (shadow_extent, shadow_view_projection) =
            scene.visual_assets.as_ref().map_or((64.0, None), |assets| {
                (assets.shadow_half_extent, assets.shadow_view_projection)
            });
        self.shadow.update(
            &self.queue,
            camera,
            sun,
            shadow_extent,
            shadow_view_projection,
        );
        self.point_lights.update(&self.queue, scene, camera);
    }

    fn upload_translucent_meshes(&mut self, scene: &Scene) {
        if let Some(mesh) = &mut self.translucent_mesh {
            mesh.upload(&self.device, &self.queue, &scene.translucent_instances);
        } else {
            assert!(
                scene.translucent_instances.is_empty(),
                "scene submitted translucent instances without a translucent mesh asset"
            );
        }
        if let Some((_, mesh)) = &mut self.viewmodel_effects {
            mesh.upload(&self.device, &self.queue, &scene.viewmodel_effects);
        } else {
            assert!(
                scene.viewmodel_effects.is_empty(),
                "scene submitted viewmodel effects without a mesh"
            );
        }
        if let Some((_, mesh)) = &mut self.world_alpha_effects {
            mesh.upload(&self.device, &self.queue, &scene.world_alpha_effects);
        } else {
            assert!(
                scene.world_alpha_effects.is_empty(),
                "scene submitted alpha effects without a mesh"
            );
        }
        if let Some((_, mesh)) = &mut self.world_effects {
            mesh.upload(&self.device, &self.queue, &scene.world_effects);
        } else {
            assert!(
                scene.world_effects.is_empty(),
                "scene submitted world effects without a mesh"
            );
        }
    }

    fn upload_frame(
        &mut self,
        scene: &Scene,
        camera: Camera,
        ui: &Ui,
        width: u32,
        height: u32,
    ) -> u32 {
        self.ensure_visual_assets(scene);
        let grade = scene
            .visual_assets
            .as_ref()
            .map_or(crate::world::scene::ColorGrade::default(), |a| {
                a.color_grade
            });
        self.resolution
            .set_color_grade(&self.queue, grade, scene.environment_seconds, height);
        let aspect = width as f32 / height.max(1) as f32;
        let (fog, sun, weapon_fov) = scene.visual_assets.as_ref().map_or(
            ([0.40, 0.45, 0.50], glam::Vec3::Y, camera.fov),
            |assets| {
                (
                    assets.fog_color.0,
                    assets.sun_direction,
                    assets.viewmodel_fov,
                )
            },
        );
        self.update_post_camera(camera, sun, aspect, fog, grade);
        let resolution_scale = self.resolution.effective_scale(width, height);
        let uniform = CameraUniform {
            view_proj: camera.view_projection(aspect).to_cols_array_2d(),
            eye: [
                camera.eye.x,
                camera.eye.y,
                camera.eye.z,
                if self.world_format == wgpu::TextureFormat::Rgba16Float {
                    2.0
                } else {
                    1.0
                },
            ],
            fog: [fog[0], fog[1], fog[2], scene.environment_seconds],
            sun: [sun.x, sun.y, sun.z, 0.0],
            inverse_view_proj: camera.view_projection(aspect).inverse().to_cols_array_2d(),
            viewport: [
                (width as f32 * resolution_scale).round().max(1.0),
                (height as f32 * resolution_scale).round().max(1.0),
                0.0,
                0.0,
            ],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        self.reflection.prepare(
            &self.device,
            &self.queue,
            self.world_format,
            camera,
            uniform,
            scene
                .reflection_plane_y
                .filter(|_| self.planar_quality > 0.0),
            width,
            height,
            resolution_scale * self.planar_quality,
        );
        let view_camera = Camera {
            fov: weapon_fov,
            ..camera
        };
        let viewmodel_uniform = CameraUniform {
            sun: [sun.x, sun.y, sun.z, 1.0],
            view_proj: view_camera
                .view_projection_clipped(aspect, 0.01, 10.0)
                .to_cols_array_2d(),
            inverse_view_proj: view_camera
                .view_projection_clipped(aspect, 0.01, 10.0)
                .inverse()
                .to_cols_array_2d(),
            ..uniform
        };
        self.queue.write_buffer(
            &self.viewmodel_camera_buffer,
            0,
            bytemuck::bytes_of(&viewmodel_uniform),
        );
        self.upload_scene_lights(scene, camera, sun);
        for (gpu, batch) in self.meshes.iter_mut().zip(&scene.instances) {
            gpu.upload(&self.device, &self.queue, batch);
        }
        self.upload_translucent_meshes(scene);
        if ui.vertices.len() > self.ui_capacity {
            self.ui_capacity = ui.vertices.len().next_power_of_two();
            self.ui_buffer = allocate_ui_buffer(&self.device, self.ui_capacity);
        }
        if !ui.vertices.is_empty() {
            self.queue
                .write_buffer(&self.ui_buffer, 0, bytemuck::cast_slice(&ui.vertices));
        }
        self.font_renderer.prepare(&self.device, &self.queue, ui)
    }

    fn draw_sky(&self, encoder: &mut wgpu::CommandEncoder, world_view: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: world_view,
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
        let pipeline = self
            .sky_pipeline
            .as_ref()
            .expect("Sky stage requires the procedural sky feature");
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera_bind, &[]);
        pass.set_bind_group(1, &self.sky_noise_bind, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Render only the world from the camera mirrored through a game-selected
    /// horizontal plane. The sampling bind here is intentionally disabled:
    /// sampling the texture while writing it would create a GPU feedback loop.
    fn draw_reflection_sky(&self, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView) {
        if let Some(sky) = self
            .reflection_sky_pipeline
            .as_ref()
            .or(self.sky_pipeline.as_ref())
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reflected sky"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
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
            pass.set_pipeline(sky);
            pass.set_bind_group(0, &self.reflection.camera_bind, &[]);
            pass.set_bind_group(1, &self.sky_noise_bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw_reflection(&self, encoder: &mut wgpu::CommandEncoder, scene: &Scene) {
        let Some((color, depth, linear_depth)) = self.reflection.views() else {
            return;
        };
        self.draw_reflection_sky(encoder, color);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mirrored opaque world without foreground weapon"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if self.sky_pipeline.is_some() {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.16,
                                g: 0.22,
                                b: 0.30,
                                a: 1.0,
                            })
                        },
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: linear_depth,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 60.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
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
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_pipeline(
            self.reflection_world_pipeline
                .as_ref()
                .unwrap_or(&self.world_pipeline),
        );
        pass.set_bind_group(0, &self.reflection.camera_bind, &[]);
        pass.set_bind_group(1, &self.reflection.disabled_bind, &[]);
        pass.set_bind_group(2, &self.shadow.bind, &[]);
        pass.set_bind_group(3, &self.point_lights.bind, &[]);

        for (index, (gpu, batch)) in self.meshes.iter().zip(&scene.instances).enumerate() {
            if batch.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, gpu.vertex.slice(..));
            pass.set_vertex_buffer(1, gpu.instance.slice(..));
            pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint16);
            if let Some(range) = &scene.viewmodel_ranges[index] {
                if range.start > 0 {
                    pass.draw_indexed(0..gpu.indices, 0, 0..range.start as u32);
                }
                if range.end < batch.len() {
                    pass.draw_indexed(0..gpu.indices, 0, range.end as u32..batch.len() as u32);
                }
            } else {
                pass.draw_indexed(0..gpu.indices, 0, 0..batch.len() as u32);
            }
        }
    }

    fn draw_world(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        world_view: Option<&wgpu::TextureView>,
        world_depth: &wgpu::TextureView,
        linear_depth: &wgpu::TextureView,
        scene: &Scene,
    ) {
        let color = world_view.map(|world_view| wgpu::RenderPassColorAttachment {
            view: world_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if self.sky_pipeline.is_some() {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.16,
                        g: 0.22,
                        b: 0.30,
                        a: 1.0,
                    })
                },
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        });
        let linear = Some(wgpu::RenderPassColorAttachment {
            view: linear_depth,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: if self.world_format == wgpu::TextureFormat::Rgba16Float {
                        900.0
                    } else {
                        60.0
                    },
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        });
        // The GL depth replay must clear its sole target at draw-buffer zero.
        // A hole at location zero leaves stale auxiliary depth on some drivers.
        let attachments = if world_view.is_some() {
            [color, linear]
        } else {
            [linear, None]
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("opaque world"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: world_depth,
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
        pass.set_pipeline(if world_view.is_some() {
            &self.world_pipeline
        } else {
            self.depth_replay_pipeline
                .as_ref()
                .expect("depth replay pipeline")
        });
        pass.set_bind_group(0, &self.camera_bind, &[]);
        pass.set_bind_group(
            1,
            if self.reflection.views().is_some() {
                &self.reflection.bind
            } else {
                &self.reflection.disabled_bind
            },
            &[],
        );
        pass.set_bind_group(2, &self.shadow.bind, &[]);
        pass.set_bind_group(3, &self.point_lights.bind, &[]);

        for (index, (gpu, batch)) in self.meshes.iter().zip(&scene.instances).enumerate() {
            if batch.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, gpu.vertex.slice(..));
            pass.set_vertex_buffer(1, gpu.instance.slice(..));
            pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint16);
            if let Some(weapon) = &scene.viewmodel_ranges[index] {
                if weapon.start > 0 {
                    pass.draw_indexed(0..gpu.indices, 0, 0..weapon.start as u32);
                }
                if weapon.end < batch.len() {
                    pass.draw_indexed(0..gpu.indices, 0, weapon.end as u32..batch.len() as u32);
                }
            } else {
                pass.draw_indexed(0..gpu.indices, 0, 0..batch.len() as u32);
            }
        }
    }

    fn draw_viewmodel(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        world_view: Option<&wgpu::TextureView>,
        world_depth: &wgpu::TextureView,
        linear_depth: &wgpu::TextureView,
        scene: &Scene,
    ) {
        if scene.viewmodel_ranges.iter().all(Option::is_none) {
            return;
        }
        let color = world_view.map(|world_view| wgpu::RenderPassColorAttachment {
            view: world_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        });
        let linear = Some(wgpu::RenderPassColorAttachment {
            view: linear_depth,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        });
        // The GL depth replay must clear its sole target at draw-buffer zero.
        // A hole at location zero leaves stale auxiliary depth on some drivers.
        let attachments = if world_view.is_some() {
            [color, linear]
        } else {
            [linear, None]
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("independent viewmodel pass"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: world_depth,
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
        pass.set_pipeline(if world_view.is_some() {
            &self.world_pipeline
        } else {
            self.depth_replay_pipeline
                .as_ref()
                .expect("depth replay pipeline")
        });
        pass.set_bind_group(0, &self.viewmodel_camera_bind, &[]);
        pass.set_bind_group(1, &self.reflection.disabled_bind, &[]);
        pass.set_bind_group(2, &self.shadow.bind, &[]);
        pass.set_bind_group(3, &self.point_lights.bind, &[]);

        for (index, gpu) in self.meshes.iter().enumerate() {
            if let Some(weapon) = &scene.viewmodel_ranges[index] {
                pass.set_vertex_buffer(0, gpu.vertex.slice(..));
                pass.set_vertex_buffer(1, gpu.instance.slice(..));
                pass.set_index_buffer(gpu.index.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.indices, 0, weapon.start as u32..weapon.end as u32);
            }
        }
    }

    fn draw_translucent(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        world_view: &wgpu::TextureView,
        world_depth: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        mesh: &GpuMesh,
        camera: &wgpu::BindGroup,
        count: usize,
    ) {
        if count == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("depth-tested translucent geometry"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: world_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
                None,
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: world_depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.reflection.disabled_bind, &[]);
        pass.set_bind_group(2, &self.shadow.bind, &[]);
        pass.set_bind_group(3, &self.point_lights.bind, &[]);
        pass.set_vertex_buffer(0, mesh.vertex.slice(..));
        pass.set_vertex_buffer(1, mesh.instance.slice(..));
        pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..mesh.indices, 0, 0..count as u32);
    }

    fn draw_overlay(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        ui: &Ui,
        glyph_vertices: u32,
    ) {
        if ui.vertices.is_empty() && glyph_vertices == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hud"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        if !ui.vertices.is_empty() {
            pass.set_pipeline(&self.ui_pipeline);
            pass.set_vertex_buffer(0, self.ui_buffer.slice(..));
            pass.draw(0..ui.vertices.len() as u32, 0..1);
        }
        self.font_renderer.draw(&mut pass, glyph_vertices);
    }

    pub fn encode(
        &mut self,
        scene: &Scene,
        camera: Camera,
        ui: &Ui,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> wgpu::CommandBuffer {
        let glyph_vertices = self.upload_frame(scene, camera, ui, width, height);
        self.resolution
            .ensure(&self.device, self.world_format, width, height);
        self.resolution.update_motion(
            &self.queue,
            camera,
            width as f32 / height.max(1) as f32,
            scene.environment_seconds,
        );
        let (world_view, world_depth, linear_depth) = self.resolution.views(view, depth);
        let viewmodel_depth = self.resolution.viewmodel_depth(world_depth);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        for stage in self.graph.stages() {
            match stage {
                Stage::Sky => self.draw_sky(&mut encoder, world_view),
                Stage::Shadows => self.shadow.draw(&mut encoder, &self.meshes, scene),
                Stage::Reflections => {
                    self.draw_reflection(&mut encoder, scene);
                    self.reflection.encode_mipmaps(&mut encoder);
                }
                Stage::OpaqueWorld => self.draw_world(
                    &mut encoder,
                    Some(world_view),
                    world_depth,
                    linear_depth,
                    scene,
                ),
                Stage::Viewmodel => {
                    if let Some((pipeline, mesh)) = &self.world_alpha_effects {
                        self.draw_translucent(
                            &mut encoder,
                            world_view,
                            world_depth,
                            pipeline,
                            mesh,
                            &self.camera_bind,
                            scene.world_alpha_effects.len(),
                        );
                    }
                    if let Some((pipeline, mesh)) = &self.world_effects {
                        self.draw_translucent(
                            &mut encoder,
                            world_view,
                            world_depth,
                            pipeline,
                            mesh,
                            &self.camera_bind,
                            scene.world_effects.len(),
                        );
                    }
                    self.resolution.resolve_world_depth(&mut encoder);
                    self.draw_viewmodel(
                        &mut encoder,
                        Some(world_view),
                        viewmodel_depth,
                        linear_depth,
                        scene,
                    );
                    if let Some(mesh) = &self.translucent_mesh {
                        self.draw_translucent(
                            &mut encoder,
                            world_view,
                            viewmodel_depth,
                            &self.translucent_pipeline,
                            mesh,
                            &self.viewmodel_camera_bind,
                            scene.translucent_instances.len(),
                        );
                    }
                    if let Some((pipeline, mesh)) = &self.viewmodel_effects {
                        self.draw_translucent(
                            &mut encoder,
                            world_view,
                            viewmodel_depth,
                            pipeline,
                            mesh,
                            &self.viewmodel_camera_bind,
                            scene.viewmodel_effects.len(),
                        );
                    }
                }
                Stage::CompositeWorld => {
                    if let Some((depth, weapon_depth, linear)) =
                        self.resolution.replay_depth_views()
                    {
                        self.draw_world(&mut encoder, None, depth, linear, scene);
                        self.draw_viewmodel(&mut encoder, None, weapon_depth, linear, scene);
                    }
                    self.resolution.resolve_scene(&mut encoder);
                    self.resolution.draw_atmosphere(&mut encoder, &self.shadow);
                    self.resolution.composite(&mut encoder, view, &self.queue);
                }
                Stage::Overlay => self.draw_overlay(&mut encoder, view, ui, glyph_vertices),
            }
        }
        encoder.finish()
    }
}

/// Allocate the fixed-size camera uniform and its bind group.
fn camera_resources(
    device: &wgpu::Device,
) -> (wgpu::Buffer, wgpu::BindGroup, wgpu::BindGroupLayout) {
    let camera_data = CameraUniform {
        view_proj: [[0.0; 4]; 4],
        eye: [0.0; 4],
        fog: [0.31, 0.38, 0.43, 1.0],
        sun: [0.0, 1.0, 0.0, 0.0],
        inverse_view_proj: [[0.0; 4]; 4],
        viewport: [0.0; 4],
    };
    let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("camera uniform"),
        contents: bytemuck::bytes_of(&camera_data),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("camera layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let camera_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("camera bind"),
        layout: &camera_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: camera_buffer.as_entire_binding(),
        }],
    });
    (camera_buffer, camera_bind, camera_layout)
}

/// Share the world's camera layout while giving the viewmodel an independent
/// projection buffer and bind group.
fn viewmodel_camera_resources(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("viewmodel camera uniform"),
        size: size_of::<CameraUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewmodel camera bind"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    (buffer, bind)
}

/// Upload game-provided procedural material parameters. No images or
/// texture resources are created by this generic renderer path.
fn procedural_material_gpu(
    device: &wgpu::Device,
    pack: Option<&ProceduralMaterialPack>,
) -> ProceduralMaterialGpu {
    let fallback_definition = [ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0; 4],
        macro_params: [0.0; 4],
        texture_params: [1.0, 1.0, 0.0, 1.0],
        pbr_params: [1.0, 0.0, 1.0, 0.0],
        flags: [0, 0, 0, 0],
    }];
    let definitions = pack.map_or(fallback_definition.as_slice(), |pack| {
        pack.definitions.as_slice()
    });
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("procedural material parameter table"),
        contents: bytemuck::cast_slice(definitions),
        usage: wgpu::BufferUsages::STORAGE,
    });
    ProceduralMaterialGpu { buffer }
}

/// Layout for an optional repeatable, game-authored sky noise texture.
fn sky_noise_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("generic sky noise layout"),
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
    })
}

/// Upload a source 256x256 noise texture with nearest/repeat sampling.
/// The fallback is a neutral single texel for generic sky shaders.
fn sky_noise_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    source: Option<&TextureSource>,
) -> wgpu::BindGroup {
    let width = source.map_or(1, |image| image.width);
    let height = source.map_or(1, |image| image.height);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("game-authored sky noise"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let fallback = [128_u8, 128, 128, 255];
    let bytes = source.map_or(fallback.as_slice(), |image| image.pixels.as_slice());
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("source nearest/repeat sky noise sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        lod_min_clamp: 0.0,
        lod_max_clamp: 0.0,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("generic sky noise bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}

/// Generate linear RGBA mipmaps from game-provided procedural pixels. Browser
/// ground/detail/mark maps are explicitly trilinear filtered; a base level
/// alone aliases badly on high-frequency wet ground and repeated normal maps.
fn linear_rgba_mipmap(source: &[u8], width: u32, height: u32) -> Vec<u8> {
    let next_width = (width / 2).max(1);
    let next_height = (height / 2).max(1);
    let mut result = vec![0_u8; next_width as usize * next_height as usize * 4];
    for y in 0..next_height {
        for x in 0..next_width {
            let mut sum = [0_u32; 4];
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = (x * 2 + dx).min(width - 1);
                    let sy = (y * 2 + dy).min(height - 1);
                    let offset = ((sy * width + sx) * 4) as usize;
                    for channel in 0..4 {
                        sum[channel] += u32::from(source[offset + channel]);
                    }
                }
            }
            let out = ((y * next_width + x) * 4) as usize;
            for channel in 0..4 {
                result[out + channel] = ((sum[channel] + 2) / 4) as u8;
            }
        }
    }
    result
}

/// Upload a game-supplied optional RGBA material texture with actual mipmaps.
fn material_layer_views(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: Option<&VisualAssets>,
    anisotropy: u16,
) -> [wgpu::TextureView; 3] {
    let layers = assets.map_or([None; 3], |pack| {
        [
            pack.material_layer0.as_ref(),
            pack.material_layer1.as_ref(),
            pack.decal_texture.as_ref(),
        ]
    });
    layers.map(|source| ground_mask_resources(device, queue, source, anisotropy).0)
}

fn ground_mask_resources(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: Option<&TextureSource>,
    anisotropy: u16,
) -> (wgpu::TextureView, wgpu::Sampler) {
    let width = source.map_or(1, |m| m.width);
    let height = source.map_or(1, |m| m.height);
    let mip_count = 32 - width.max(height).leading_zeros();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("optional mipmapped RGBA procedural material data"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut current =
        source.map_or_else(|| vec![128_u8, 128, 128, 128], |image| image.pixels.clone());
    let mut mip_width = width;
    let mut mip_height = height;
    for mip in 0..mip_count {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &current,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(mip_width * 4),
                rows_per_image: Some(mip_height),
            },
            wgpu::Extent3d {
                width: mip_width,
                height: mip_height,
                depth_or_array_layers: 1,
            },
        );
        if mip + 1 < mip_count {
            current = linear_rgba_mipmap(&current, mip_width, mip_height);
            mip_width = (mip_width / 2).max(1);
            mip_height = (mip_height / 2).max(1);
        }
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("linear trilinear procedural material sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: anisotropy,
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        ..Default::default()
    });
    (view, sampler)
}

/// Select and compile one of the two material shaders, then create the world pipeline.
fn create_world_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    camera_layout: &wgpu::BindGroupLayout,
    ground_mask_layout: &wgpu::BindGroupLayout,
    shadow_layout: &wgpu::BindGroupLayout,
    point_light_layout: &wgpu::BindGroupLayout,
    shader_source: &'static str,
    samples: u32,
) -> wgpu::RenderPipeline {
    let world_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shared world materials"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(shader_source)),
    });
    let replay_shader = (samples == 0).then(|| {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lightweight linear depth replay"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!(
                "../shaders/depth_replay.wgsl"
            ))),
        })
    });
    let world_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("world pipeline layout"),
        bind_group_layouts: &[
            Some(camera_layout),
            Some(ground_mask_layout),
            Some(shadow_layout),
            Some(point_light_layout),
        ],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("opaque instanced world"), layout: Some(&world_layout),
            vertex: wgpu::VertexState {
                module: &world_shader, entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 9 => Float32x2],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<crate::world::scene::Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: replay_shader.as_ref().unwrap_or(&world_shader), entry_point: Some(if samples==0 {"fs_depth"}else{"fs_main"}), compilation_options: Default::default(),
                targets: &if samples==0 {
                    [Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R16Float, blend: None, write_mask: wgpu::ColorWrites::ALL }), None]
                } else {
                    [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }),
                    Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R16Float, blend: None, write_mask: wgpu::ColorWrites::ALL })]
                },
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus, depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {count:samples.max(1),..Default::default()}, multiview_mask: None, cache: None,
        })
}

/// Create the generic alpha-blended mesh pass. Games supply the fragment entry
/// point in their visual pack; the engine only owns depth/blend scheduling.
#[derive(Clone, Copy)]
enum EffectPass {
    ViewmodelAlpha,
    WorldAdditive,
    WorldAlpha,
    ViewmodelAdditive,
}

fn create_translucent_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    camera_layout: &wgpu::BindGroupLayout,
    ground_mask_layout: &wgpu::BindGroupLayout,
    shadow_layout: &wgpu::BindGroupLayout,
    point_light_layout: &wgpu::BindGroupLayout,
    shader_source: &'static str,
    samples: u32,
    pass: EffectPass,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("game-authored translucent material"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(shader_source)),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("translucent mesh pipeline layout"),
        bind_group_layouts: &[
            Some(camera_layout),
            Some(ground_mask_layout),
            Some(shadow_layout),
            Some(point_light_layout),
        ],
        immediate_size: 0,
    });
    let additive = matches!(
        pass,
        EffectPass::WorldAdditive | EffectPass::ViewmodelAdditive
    );
    let (vertex, fragment) = match pass {
        EffectPass::ViewmodelAlpha => ("vs_main", "fs_translucent"),
        EffectPass::WorldAdditive => ("vs_effect", "fs_effect"),
        EffectPass::WorldAlpha => ("vs_world_alpha", "fs_world_alpha"),
        EffectPass::ViewmodelAdditive => ("vs_viewmodel_effect", "fs_viewmodel_effect"),
    };
    let blend = if additive {
        wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        }
    } else {
        wgpu::BlendState::ALPHA_BLENDING
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("depth-tested alpha-blended mesh"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 9 => Float32x2],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<crate::world::scene::Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4],
                }),
            ],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[
                Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: if additive {
                        wgpu::ColorWrites::COLOR
                    } else {
                        wgpu::ColorWrites::ALL
                    },
                }),
                None,
            ],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth24Plus,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {count:samples,..Default::default()},
        multiview_mask: None,
        cache: None,
    })
}

/// Compile optional sky and native-resolution 2D HUD pipelines.
fn create_environment_capture_pipeline(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    sky_noise_layout: &wgpu::BindGroupLayout,
    sky_source: &'static str,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("source procedural sky environment capture shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{CUBE_UV_WGSL}\n{sky_source}"))),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("source sky environment capture layout"),
        bind_group_layouts: &[Some(camera_layout), Some(sky_noise_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("procedural six-face environment radiance capture"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_environment"),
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
}

fn create_screen_pipelines(
    device: &wgpu::Device,
    world_format: wgpu::TextureFormat,
    output_format: wgpu::TextureFormat,
    features: RenderFeatures,
    camera_layout: &wgpu::BindGroupLayout,
    sky_noise_layout: &wgpu::BindGroupLayout,
    sky_source: &'static str,
    samples: u32,
) -> (Option<wgpu::RenderPipeline>, wgpu::RenderPipeline) {
    let sky_shader = features.procedural_sky.then(|| {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("optional procedural sky"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{CUBE_UV_WGSL}\n{sky_source}"))),
        })
    });
    let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("overlay shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../shaders/overlay.wgsl"))),
    });
    let screen_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("screen pipeline layout"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sky camera and noise pipeline layout"),
        bind_group_layouts: &[Some(camera_layout), Some(sky_noise_layout)],
        immediate_size: 0,
    });
    let make_screen = |shader: &wgpu::ShaderModule,
                       label: &str,
                       layout: &wgpu::PipelineLayout,
                       vertex_buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                       format,
                       blend,
                       count| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                buffers: vertex_buffers,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
    };
    let sky_pipeline = sky_shader.as_ref().map(|shader| {
        make_screen(
            shader,
            "procedural dawn sky",
            &sky_layout,
            &[],
            world_format,
            None,
            samples,
        )
    });
    let ui_pipeline = make_screen(
        &ui_shader,
        "ui layer",
        &screen_layout,
        &[Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<UiVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
        })],
        output_format,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        1,
    );
    (sky_pipeline, ui_pipeline)
}

pub(super) fn make_depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("scene depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth24Plus,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn allocate_ui_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dynamic overlay vertices"),
        size: (capacity * size_of::<UiVertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
