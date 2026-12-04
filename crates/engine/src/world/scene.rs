//! Lightweight instance-based scene description, independent of the graphics backend.
use crate::math::{Matrix4x4, Quaternion, Vector3, Vector4};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Primitive {
    Box,
    Cylinder,
    Sphere,
    /// Game-supplied indexed static mesh slot A.
    CustomA,
    /// Game-supplied indexed static mesh slot B.
    CustomB,
    /// Game-supplied curve-deformed mesh with four control points.
    DeformedTube,
    /// Game-supplied indexed static mesh slot D for large authored structures.
    CustomD,
    /// Additional game-supplied static mesh slot E, independent of topology.
    CustomE,
    /// Additional game-provided static indexed mesh slot F.
    CustomF,
    /// Additional game-provided static indexed mesh slot G.
    CustomG,
    /// Game-authored indexed receiver barrel and muzzle mesh.
    CustomH,
    /// Additional game-authored indexed rail and mechanical detail mesh.
    CustomI,
    /// Optional game-authored indexed particle/ribbon effect geometry.
    CustomJ,
    /// Game-provided indexed environment terrain/structure slot K.
    CustomK,
    /// Additional game-authored indexed accessory/model slot L.
    CustomL,
    /// Source accessory rails and rear optic hardware.
    CustomM,
    /// First-person wrist cuff shaped from the browser Vv() rings.
    CustomN,
    /// First-person glove strap and pull-tab panels.
    CustomO,
    /// Source underbarrel polymer profiles (forward and receiver).
    CustomP,
    CustomQ,
    /// Source harbour boat hull shell.
    CustomR,
    /// Additional game-provided static indexed mesh slot S.
    CustomS,
    /// Additional game-supplied indexed mesh slot T.
    CustomT,
    /// Game-authored static indexed slot U (e.g. a source-profile cargo shell).
    CustomU,
    /// Game-authored static indexed slot V (e.g. a longer cargo shell).
    CustomV,
    /// Game-authored alternate indexed container shell with an open end.
    CustomW,
    /// Game-authored indexed folding ISO door leaf.
    CustomX,
    /// Game-authored indexed concrete road barrier with source silhouette.
    CustomY,
    /// Additional game-supplied indexed static mesh slot Z.
    CustomZ,
    /// Additional game-authored indexed mesh slot AA.
    CustomAA,
    /// Additional game-authored indexed mesh slot AB.
    CustomAB,
    /// Additional game-authored indexed mesh slot AC.
    CustomAC,
    /// Additional game-authored indexed mesh slot AD.
    CustomAD,
    /// Additional game-authored indexed mesh slot AE.
    CustomAE,
    /// Additional game-authored indexed mesh slot AF.
    CustomAF,
    CustomAG,
    CustomAH,
    CustomAI,
    CustomAJ,
    CustomAK,
    CustomAL,
    CustomAM,
    CustomAN,
    CustomAO,
    CustomAP,
    CustomAQ,
    CustomAR,
}

impl Primitive {
    pub const CUSTOM_COUNT: usize = 44;
    pub const COUNT: usize = Self::CUSTOM_COUNT + 3;
    pub const fn index(self) -> usize {
        match self {
            Self::Box => 0,
            Self::Cylinder => 1,
            Self::Sphere => 2,
            Self::CustomA => 3,
            Self::CustomB => 4,
            Self::DeformedTube => 5,
            Self::CustomD => 6,
            Self::CustomE => 7,
            Self::CustomF => 8,
            Self::CustomG => 9,
            Self::CustomH => 10,
            Self::CustomI => 11,
            Self::CustomJ => 12,
            Self::CustomK => 13,
            Self::CustomL => 14,
            Self::CustomM => 15,
            Self::CustomN => 16,
            Self::CustomO => 17,
            Self::CustomP => 18,
            Self::CustomQ => 19,
            Self::CustomR => 20,
            Self::CustomS => 21,
            Self::CustomT => 22,
            Self::CustomU => 23,
            Self::CustomV => 24,
            Self::CustomW => 25,
            Self::CustomX => 26,
            Self::CustomY => 27,
            Self::CustomZ => 28,
            Self::CustomAA => 29,
            Self::CustomAB => 30,
            Self::CustomAC => 31,
            Self::CustomAD => 32,
            Self::CustomAE => 33,
            Self::CustomAF => 34,
            Self::CustomAG => 35,
            Self::CustomAH => 36,
            Self::CustomAI => 37,
            Self::CustomAJ => 38,
            Self::CustomAK => 39,
            Self::CustomAL => 40,
            Self::CustomAM => 41,
            Self::CustomAN => 42,
            Self::CustomAO => 43,
            Self::CustomAP => 44,
            Self::CustomAQ => 45,
            Self::CustomAR => 46,
        }
    }
}

/// One vertex in a game-provided custom mesh (format independent of WGPU).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB vertex multiplier. Non-authored meshes use white.
    pub color: [f32; 3],
    /// Authored material coordinates. Defaults to the origin for untextured meshes.
    pub uv: [f32; 2],
}
impl MeshVertex {
    pub const fn new(position: [f32; 3], normal: [f32; 3]) -> Self {
        Self {
            position,
            normal,
            color: [1.0; 3],
            uv: [0.0; 2],
        }
    }

    pub const fn with_color(position: [f32; 3], normal: [f32; 3], color: [f32; 3]) -> Self {
        Self {
            position,
            normal,
            color,
            uv: [0.0; 2],
        }
    }

    pub const fn with_uv(mut self, uv: [f32; 2]) -> Self {
        self.uv = uv;
        self
    }
}

/// Indexed mesh supplied by a game; the engine only uploads this geometry.
#[derive(Clone, Debug)]
pub struct MeshSource {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u16>,
}

/// Optional linear-color RGBA8 data supplied by a game for material sampling.
#[derive(Clone, Debug)]
pub struct TextureSource {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
impl TextureSource {
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= 2048
            && self.height <= 2048
            && self.pixels.len() == self.width as usize * self.height as usize * 4
    }
}

/// Game-provided procedural material parameters. Surface detail is synthesized
/// by the injected game shader; this table contains no image or external-asset data.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ProceduralMaterialDefinition {
    pub color: [f32; 4],
    pub wet: [f32; 4],
    pub macro_params: [f32; 4],
    /// Game-shader texture/detail parameter vector, forwarded unchanged.
    pub texture_params: [f32; 4],
    /// Game-shader PBR/generator parameter vector, forwarded unchanged.
    pub pbr_params: [f32; 4],
    /// Opaque game-shader flags. The engine does not interpret their values.
    pub flags: [u32; 4],
}

/// Game-injected procedural material parameters; no image files or runtime paths.
#[derive(Clone, Debug)]
pub struct ProceduralMaterialPack {
    pub definitions: Vec<ProceduralMaterialDefinition>,
}
impl ProceduralMaterialPack {
    pub fn is_valid(&self) -> bool {
        !self.definitions.is_empty()
            && self.definitions.len() <= 256
            && self.definitions.iter().all(|material| {
                material
                    .color
                    .iter()
                    .chain(material.wet.iter())
                    .chain(material.macro_params.iter())
                    .chain(material.texture_params.iter())
                    .chain(material.pbr_params.iter())
                    .all(|value| value.is_finite())
            })
    }
}

/// Generic post-composite exposure and filmic midtone contrast.
/// Applied before full-resolution HUD/UI, so game interfaces stay readable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorGrade {
    pub exposure: f32,
    /// 1.0 is neutral; >1.0 selectively deepens shadowed midtones.
    pub contrast: f32,
    /// If enabled, the engine meters logarithmic HDR luminance and applies
    /// camera-style automatic exposure. All tuning is supplied by the game.
    pub auto_exposure: bool,
    pub exposure_key: f32,
    pub min_exposure: f32,
    pub max_exposure: f32,
    /// Seconds required for stable eye adaptation; game-authored.
    pub adaptation_tau: f32,
    /// Source energy-conserving bloom mix, applied before filmic tone mapping.
    pub bloom_strength: f32,
    /// Game-authored linear sun tint and pre-tone-map flare strength.
    pub sun_color: [f32; 3],
    pub sun_flare_strength: f32,
    /// World-space ambient occlusion radius, intensity and composite strength.
    pub ao_radius: f32,
    pub ao_intensity: f32,
    pub ao_strength: f32,
    pub volume_density: f32,
    pub volume_sun: f32,
    pub dust_min: [f32; 3],
    pub dust_max: [f32; 3],
    pub dust_strength: f32,
    pub lens_dirt: f32,
    pub lens_streak: f32,
    /// Display-space finishing after FXAA.
    pub film_grain: f32,
    pub sharpen: f32,
}
impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            contrast: 1.0,
            auto_exposure: false,
            exposure_key: 0.18,
            min_exposure: 0.5,
            max_exposure: 2.0,
            adaptation_tau: 1.5,
            bloom_strength: 0.0,
            sun_color: [1.0; 3],
            sun_flare_strength: 0.0,
            ao_radius: 0.9,
            ao_intensity: 1.6,
            ao_strength: 0.0,
            volume_density: 0.0,
            volume_sun: 0.0,
            dust_min: [0.0; 3],
            dust_max: [0.0; 3],
            dust_strength: 0.0,
            lens_dirt: 0.0,
            lens_streak: 0.0,
            film_grain: 0.0,
            sharpen: 0.3,
        }
    }
}

/// Entirely game-defined content injected into generic render passes.
///
/// No GPU handle or specific gameplay concept is present here. Engines with
/// unrelated games use their own shaders/meshes/material texture, or defaults.
#[derive(Clone, Debug)]
pub struct VisualAssets {
    pub custom_meshes: [Option<MeshSource>; Primitive::CUSTOM_COUNT],
    /// Optional game-authored alpha-blended mesh used by the generic transparent pass.
    pub translucent_mesh: Option<MeshSource>,
    /// Optional instanced mesh for additive effects in world space.
    pub world_effect_mesh: Option<MeshSource>,
    /// Optional instanced mesh for alpha-blended world effects.
    pub world_alpha_mesh: Option<MeshSource>,
    /// Optional additive viewmodel effect mesh.
    pub viewmodel_effect_mesh: Option<MeshSource>,
    pub world_shader: &'static str,
    pub sky_shader: &'static str,
    pub material_texture: Option<TextureSource>,
    /// Optional second game-provided PBR detail/height atlas, independent of the ground mask.
    pub detail_texture: Option<TextureSource>,
    /// Optional tangent-space RGB normal atlas, independent of color/height.
    pub normal_texture: Option<TextureSource>,
    /// Optional extra game-authored surface map (e.g. procedural albedo/opacity).
    pub material_layer0: Option<TextureSource>,
    /// Optional extra game-authored surface map (e.g. procedural PBR/height).
    pub material_layer1: Option<TextureSource>,
    /// Browser Rb()/Cb()/Pb() ground mask, detail, normal and painted-mark data.
    pub ground_detail_texture: Option<TextureSource>,
    pub ground_detail_normal_texture: Option<TextureSource>,
    pub mark_texture: Option<TextureSource>,
    /// Optional game-supplied material decal atlas.
    pub decal_texture: Option<TextureSource>,
    /// Optional game-provided procedural material parameters for the injected world shader.
    pub procedural_materials: Option<ProceduralMaterialPack>,
    /// Optional repeatable game-authored noise texture for source sky shaders.
    pub sky_noise_texture: Option<TextureSource>,
    pub sun_direction: Vector3,
    pub fog_color: Color,
    pub color_grade: ColorGrade,
    pub viewmodel_fov: f32,
    /// Half-width in world units for the directional shadow coverage.
    pub shadow_half_extent: f32,
    /// Optional fixed orthographic shadow view-projection in WGPU clip space.
    pub shadow_view_projection: Option<Matrix4x4>,
}
impl VisualAssets {
    pub fn validate(&self) -> bool {
        let valid_mesh = |mesh: &MeshSource| {
            !mesh.vertices.is_empty()
                && !mesh.indices.is_empty()
                && mesh.vertices.len() <= u16::MAX as usize
                && mesh
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < mesh.vertices.len())
                && mesh.vertices.iter().all(|v| {
                    v.position
                        .iter()
                        .chain(v.normal.iter())
                        .chain(v.color.iter())
                        .chain(v.uv.iter())
                        .all(|x| x.is_finite())
                })
        };
        self.custom_meshes.iter().flatten().all(valid_mesh)
            && self.translucent_mesh.as_ref().is_none_or(valid_mesh)
            && self.world_effect_mesh.as_ref().is_none_or(valid_mesh)
            && self.world_alpha_mesh.as_ref().is_none_or(valid_mesh)
            && self.viewmodel_effect_mesh.as_ref().is_none_or(valid_mesh)
            && self
                .material_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .detail_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .normal_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .material_layer0
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .material_layer1
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .ground_detail_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .ground_detail_normal_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .mark_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .decal_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self
                .procedural_materials
                .as_ref()
                .is_none_or(ProceduralMaterialPack::is_valid)
            && self
                .sky_noise_texture
                .as_ref()
                .is_none_or(TextureSource::is_valid)
            && self.sun_direction.is_finite()
            && self.sun_direction.length_squared() > 0.1
            && self.fog_color.0.iter().all(|v| v.is_finite())
            && self.color_grade.exposure.is_finite()
            && (0.1..=2.0).contains(&self.color_grade.exposure)
            && self.color_grade.contrast.is_finite()
            && (0.5..=2.0).contains(&self.color_grade.contrast)
            && self.color_grade.exposure_key.is_finite()
            && (0.01..=1.0).contains(&self.color_grade.exposure_key)
            && self.color_grade.min_exposure.is_finite()
            && (0.05..=8.0).contains(&self.color_grade.min_exposure)
            && self.color_grade.max_exposure.is_finite()
            && (self.color_grade.min_exposure..=8.0).contains(&self.color_grade.max_exposure)
            && self.color_grade.adaptation_tau.is_finite()
            && (0.05..=30.0).contains(&self.color_grade.adaptation_tau)
            && self.viewmodel_fov.is_finite()
            && (10.0..=150.0).contains(&self.viewmodel_fov)
            && self.shadow_half_extent.is_finite()
            && (1.0..=10000.0).contains(&self.shadow_half_extent)
            && self
                .shadow_view_projection
                .is_none_or(|matrix| matrix.is_finite())
    }
}

/// Material tint in linear RGB; emissive is encoded separately.
#[derive(Clone, Copy, Debug)]
pub struct Color(pub [f32; 3]);

impl Color {
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self([r, g, b])
    }
    pub const fn hex(rgb: u32) -> Self {
        Self([
            ((rgb >> 16) & 255) as f32 / 255.0,
            ((rgb >> 8) & 255) as f32 / 255.0,
            (rgb & 255) as f32 / 255.0,
        ])
    }
    /// Decode packed sRGB bytes to linear light for authored scene materials.
    pub fn srgb_hex(rgb: u32) -> Self {
        Self(Self::hex(rgb).0.map(|channel| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        }))
    }
    pub fn mix(self, other: Self, t: f32) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] * (1.0 - t) + other.0[i] * t
        }))
    }
}

/// Procedural surface response, independent of the GPU backend.
/// Pattern values select inexpensive authored-in-code microtextures, never external images.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub roughness: f32,
    pub metallic: f32,
    pub wetness: f32,
    pub pattern: f32,
}
impl Surface {
    pub const DEFAULT: Self = Self {
        roughness: 0.75,
        metallic: 0.05,
        wetness: 0.18,
        pattern: 0.0,
    };
    pub const ASPHALT: Self = Self {
        roughness: 0.79,
        metallic: 0.01,
        wetness: 0.62,
        pattern: 1.0,
    };
    pub const CONCRETE: Self = Self {
        roughness: 0.88,
        metallic: 0.02,
        wetness: 0.48,
        pattern: 2.0,
    };
    pub const STEEL: Self = Self {
        roughness: 0.48,
        metallic: 0.78,
        wetness: 0.52,
        pattern: 3.0,
    };
    pub const PAINTED_METAL: Self = Self {
        roughness: 0.59,
        metallic: 0.32,
        wetness: 0.38,
        pattern: 4.0,
    };
    pub const WATER: Self = Self {
        roughness: 0.08,
        metallic: 0.0,
        wetness: 0.98,
        pattern: 5.0,
    };
    pub const RUBBER: Self = Self {
        roughness: 0.92,
        metallic: 0.0,
        wetness: 0.25,
        pattern: 0.0,
    };
    pub const OPTIC: Self = Self {
        roughness: 0.07,
        metallic: 0.12,
        wetness: 0.12,
        pattern: 0.0,
    };
    /// Arbitrary artist-authored PBR parameters with a shader pattern index.
    pub const fn new(roughness: f32, metallic: f32, wetness: f32, pattern: f32) -> Self {
        Self {
            roughness,
            metallic,
            wetness,
            pattern,
        }
    }
    /// Encode a material-table index in the otherwise-positive procedural
    /// pattern channel. The roughness field carries the per-instance triplanar
    /// scale; source PBR values are read from the material table.
    pub const fn source_material(index: u32, triplanar_scale: f32) -> Self {
        Self {
            roughness: triplanar_scale,
            metallic: 0.0,
            wetness: 1.0,
            pattern: -((index as f32) + 1.0),
        }
    }
    pub const fn params(self) -> [f32; 4] {
        [self.roughness, self.metallic, self.wetness, self.pattern]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
    pub surface: [f32; 4],
}

impl Instance {
    pub fn new(model: Matrix4x4, color: Color, emissive: f32) -> Self {
        Self::with_surface(model, color, emissive, Surface::DEFAULT)
    }
    pub fn with_surface(model: Matrix4x4, color: Color, emissive: f32, surface: Surface) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            tint: [color.0[0], color.0[1], color.0[2], emissive],
            surface: surface.params(),
        }
    }
}

/// Real local illumination emitted by a scene fixture, not just glowing geometry.
#[derive(Clone, Copy, Debug)]
pub struct PointLight {
    pub position: Vector3,
    pub radius: f32,
    pub color: Color,
    pub intensity: f32,
}

/// Scene geometry is batched by primitive, keeping draw calls independent of object count.
#[derive(Clone, Debug)]
pub struct Scene {
    /// Game content, shared across frames rather than copied as mutable state.
    pub visual_assets: Option<Arc<VisualAssets>>,
    pub instances: [Vec<Instance>; Primitive::COUNT],
    /// Optional local mesh envelopes when a prefab is constructed before its GPU assets.
    pub custom_mesh_bounds: [Option<crate::world::physics::Aabb>; Primitive::CUSTOM_COUNT],
    /// Alpha-blended viewmodel geometry, depth-tested after opaque viewmodel meshes.
    pub translucent_instances: Vec<Instance>,
    /// Additive world effects. They depth-test against the world and do not cast shadows.
    pub world_effects: Vec<Instance>,
    /// Alpha-blended world effects, without depth writes or shadow casters.
    pub world_alpha_effects: Vec<Instance>,
    /// Additive first-person effects, depth-tested against the weapon.
    pub viewmodel_effects: Vec<Instance>,
    /// Bounded scene local lights; GPU uses at most 8 per view.
    pub point_lights: Vec<PointLight>,
    /// Deterministic world simulation time for water ripples (seconds).
    pub environment_seconds: f32,
    /// Optional horizontal world-space mirror plane, rendering only when requested.
    pub reflection_plane_y: Option<f32>,
    /// The first-person weapon is drawn after the world with independent depth.
    pub viewmodel_ranges: [Option<Range<usize>>; Primitive::COUNT],
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            visual_assets: None,
            instances: std::array::from_fn(|_| Vec::new()),
            custom_mesh_bounds: std::array::from_fn(|_| None),
            translucent_instances: Vec::new(),
            world_effects: Vec::new(),
            world_alpha_effects: Vec::new(),
            viewmodel_effects: Vec::new(),
            point_lights: Vec::new(),
            environment_seconds: 0.0,
            reflection_plane_y: None,
            viewmodel_ranges: std::array::from_fn(|_| None),
        }
    }
}

impl Scene {
    pub fn clear(&mut self) {
        for batch in &mut self.instances {
            batch.clear();
        }
        self.viewmodel_ranges = std::array::from_fn(|_| None);
        self.translucent_instances.clear();
        self.world_effects.clear();
        self.world_alpha_effects.clear();
        self.viewmodel_effects.clear();
        self.point_lights.clear();
        // Keep immutable visual assets when clearing a scene for a camera-only fixture.
        self.environment_seconds = 0.0;
        self.reflection_plane_y = None;
    }
    /// Tag only the instances appended by the first-person weapon; later world
    /// objects still render with the environment camera.
    ///
    /// # Panics
    /// Panics if a second weapon is marked or the start exceeds a batch length.
    pub fn mark_viewmodel(&mut self, first: [usize; Primitive::COUNT]) {
        for ((batch, slot), begin) in self
            .instances
            .iter()
            .zip(&mut self.viewmodel_ranges)
            .zip(first)
        {
            assert!(slot.is_none(), "only one first-person viewmodel per scene");
            assert!(begin <= batch.len(), "invalid viewmodel start index");
            if begin < batch.len() {
                *slot = Some(begin..batch.len());
            }
        }
    }
    /// Append one scene, preserving any single marked viewmodel range.
    ///
    /// # Panics
    /// Panics if both scenes contain a viewmodel in the same primitive batch.
    pub fn extend(&mut self, other: &Self) {
        if self.visual_assets.is_none() {
            self.visual_assets = other.visual_assets.clone();
        }
        for (index, (dst, src)) in self.instances.iter_mut().zip(&other.instances).enumerate() {
            let offset = dst.len();
            if let Some(range) = &other.viewmodel_ranges[index] {
                assert!(
                    self.viewmodel_ranges[index].is_none(),
                    "cannot merge two first-person viewmodels"
                );
                self.viewmodel_ranges[index] = Some((range.start + offset)..(range.end + offset));
            }
            dst.extend_from_slice(src);
        }
        self.translucent_instances
            .extend_from_slice(&other.translucent_instances);
        self.world_effects.extend_from_slice(&other.world_effects);
        self.world_alpha_effects
            .extend_from_slice(&other.world_alpha_effects);
        self.viewmodel_effects
            .extend_from_slice(&other.viewmodel_effects);
        self.point_lights.extend_from_slice(&other.point_lights);
        if self.reflection_plane_y.is_none() {
            self.reflection_plane_y = other.reflection_plane_y;
        }
    }
    /// Register a bounded-radius physically located light, ignoring invalid values.
    pub fn add_point_light(
        &mut self,
        position: Vector3,
        radius: f32,
        color: Color,
        intensity: f32,
    ) {
        if position.is_finite()
            && radius.is_finite()
            && radius > 0.0
            && intensity.is_finite()
            && intensity > 0.0
            && color
                .0
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0)
        {
            self.point_lights.push(PointLight {
                position,
                radius,
                color,
                intensity,
            });
        }
    }
    /// Pack four control points and radii into one reusable GPU deformable tube.
    /// All points are world-space; the engine knows no hand or gameplay rules.
    /// Invalid inputs are ignored to avoid NaN normals in the GPU pipeline.
    pub fn deformed_tube(
        &mut self,
        joints: [Vector3; 4],
        radii: [f32; 4],
        color: Color,
        surface: Surface,
    ) {
        if !joints.iter().all(|joint| joint.is_finite())
            || !radii
                .iter()
                .all(|radius| radius.is_finite() && *radius > 0.0)
            || !joints
                .windows(2)
                .all(|pair| pair[0].distance_squared(pair[1]) > 1e-10)
            || !color.0.iter().all(|channel| channel.is_finite())
        {
            return;
        }
        let model = std::array::from_fn(|index| {
            [
                joints[index].x,
                joints[index].y,
                joints[index].z,
                radii[index],
            ]
        });
        self.instances[Primitive::DeformedTube.index()].push(Instance {
            model,
            tint: [color.0[0], color.0[1], color.0[2], 0.0],
            surface: surface.params(),
        });
    }
    /// Add game-authored transparent geometry to the dedicated alpha-blended mesh pass.
    pub fn translucent(&mut self, model: Matrix4x4, color: Color, power: f32, surface: Surface) {
        if model.is_finite()
            && power.is_finite()
            && color.0.iter().all(|channel| channel.is_finite())
        {
            self.translucent_instances
                .push(Instance::with_surface(model, color, power, surface));
        }
    }

    pub fn add(
        &mut self,
        primitive: Primitive,
        position: Vector3,
        scale: Vector3,
        rotation: Quaternion,
        color: Color,
    ) {
        let model = Matrix4x4::from_scale_rotation_translation(scale, rotation, position);
        self.instances[primitive.index()].push(Instance::new(model, color, 0.0));
    }
    pub fn emissive(
        &mut self,
        primitive: Primitive,
        position: Vector3,
        scale: Vector3,
        color: Color,
        glow: f32,
    ) {
        self.instances[primitive.index()].push(Instance::new(
            Matrix4x4::from_scale_rotation_translation(scale, Quaternion::IDENTITY, position),
            color,
            glow,
        ));
    }
    pub fn add_surface(
        &mut self,
        primitive: Primitive,
        position: Vector3,
        scale: Vector3,
        rotation: Quaternion,
        color: Color,
        surface: Surface,
    ) {
        let model = Matrix4x4::from_scale_rotation_translation(scale, rotation, position);
        self.instances[primitive.index()].push(Instance::with_surface(model, color, 0.0, surface));
    }
    pub fn material_box(&mut self, center: Vector3, size: Vector3, color: Color, surface: Surface) {
        self.add_surface(
            Primitive::Box,
            center,
            size,
            Quaternion::IDENTITY,
            color,
            surface,
        );
    }
    pub fn material_cylinder(
        &mut self,
        center: Vector3,
        radius: f32,
        height: f32,
        color: Color,
        surface: Surface,
    ) {
        self.add_surface(
            Primitive::Cylinder,
            center,
            Vector3::new(radius * 2.0, height, radius * 2.0),
            Quaternion::IDENTITY,
            color,
            surface,
        );
    }
    pub fn cuboid(&mut self, center: Vector3, size: Vector3, color: Color) {
        self.add(Primitive::Box, center, size, Quaternion::IDENTITY, color);
    }
    pub fn rotated_box(&mut self, center: Vector3, size: Vector3, yaw: f32, color: Color) {
        self.add(
            Primitive::Box,
            center,
            size,
            Quaternion::from_rotation_y(yaw),
            color,
        );
    }
    pub fn sphere(&mut self, center: Vector3, radius: f32, color: Color) {
        self.add(
            Primitive::Sphere,
            center,
            Vector3::splat(radius * 2.0),
            Quaternion::IDENTITY,
            color,
        );
    }
    pub fn cylinder(&mut self, center: Vector3, radius: f32, height: f32, color: Color) {
        self.add(
            Primitive::Cylinder,
            center,
            Vector3::new(radius * 2.0, height, radius * 2.0),
            Quaternion::IDENTITY,
            color,
        );
    }
    pub fn beam(&mut self, from: Vector3, to: Vector3, width: f32, color: Color) {
        let delta = to - from;
        let length = delta.length();
        if length < 0.0001 {
            return;
        }
        let rotation = Quaternion::from_rotation_arc(Vector3::Y, delta / length);
        self.add(
            Primitive::Cylinder,
            (from + to) * 0.5,
            Vector3::new(width, length, width),
            rotation,
            color,
        );
    }
    pub fn count(&self) -> usize {
        self.instances.iter().map(Vec::len).sum::<usize>()
            + self.translucent_instances.len()
            + self.world_effects.len()
            + self.world_alpha_effects.len()
            + self.viewmodel_effects.len()
    }
}

/// First-person perspective and aim vector.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vector3,
    pub yaw: f32,
    pub pitch: f32,
    /// Visual camera roll, independent of the forward aim vector.
    pub roll: f32,
    pub fov: f32,
}

impl Camera {
    pub fn forward(&self) -> Vector3 {
        Vector3::new(
            -self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }
    pub fn view_projection(&self, aspect: f32) -> Matrix4x4 {
        self.view_projection_clipped(aspect, 0.06, 900.0)
    }
    /// Project a camera with explicit clipping planes, used by the short-near
    /// any independently projected foreground model while the world retains its own range.
    ///
    /// # Panics
    /// Panics if the clipping range is invalid.
    pub fn view_projection_clipped(&self, aspect: f32, near: f32, far: f32) -> Matrix4x4 {
        assert!(near > 0.0 && far > near);
        let f = 1.0 / (self.fov.to_radians() * 0.5).tan();
        let projection = Matrix4x4::from_cols(
            Vector4::new(f / aspect.max(0.1), 0.0, 0.0, 0.0),
            Vector4::new(0.0, f, 0.0, 0.0),
            Vector4::new(0.0, 0.0, far / (near - far), -1.0),
            Vector4::new(0.0, 0.0, near * far / (near - far), 0.0),
        );
        let backward = -self.forward();
        let base_right = Vector3::Y.cross(backward).normalize();
        let base_up = backward.cross(base_right);
        let (sin_roll, cos_roll) = self.roll.sin_cos();
        let right = base_right * cos_roll + base_up * sin_roll;
        let up = base_up * cos_roll - base_right * sin_roll;
        let view = Matrix4x4::from_cols(
            Vector4::new(right.x, up.x, backward.x, 0.0),
            Vector4::new(right.y, up.y, backward.y, 0.0),
            Vector4::new(right.z, up.z, backward.z, 0.0),
            Vector4::new(
                -right.dot(self.eye),
                -up.dot(self.eye),
                -backward.dot(self.eye),
                1.0,
            ),
        );
        projection * view
    }
    pub fn project(&self, p: Vector3, width: f32, height: f32) -> Option<(f32, f32)> {
        let v = self.view_projection(width / height.max(1.0)) * p.extend(1.0);
        if v.w <= 0.05 {
            return None;
        }
        let n = v.truncate() / v.w;
        if n.z < 0.0 || n.z > 1.0 {
            return None;
        }
        Some(((n.x + 1.0) * width * 0.5, (1.0 - n.y) * height * 0.5))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_material_pack_forwards_opaque_shader_flags() {
        let definition = ProceduralMaterialDefinition {
            color: [1.0; 4],
            wet: [0.0; 4],
            macro_params: [0.0; 4],
            texture_params: [-1.0, 0.0, -2.0, -3.0],
            pbr_params: [-4.0; 4],
            flags: [u32::MAX; 4],
        };
        let pack = ProceduralMaterialPack {
            definitions: vec![definition],
        };
        assert!(
            pack.is_valid(),
            "the generic engine must not interpret game-shader parameters or flags"
        );

        let mut invalid = pack;
        invalid.definitions[0].color[0] = f32::NAN;
        assert!(
            !invalid.is_valid(),
            "non-finite values must not reach the GPU"
        );
    }

    #[test]
    fn generic_deformed_tube_packs_four_control_points_and_isolates_viewmodel() {
        let mut scene = Scene::default();
        let joints = [
            Vector3::new(0.01, 0.02, -0.1),
            Vector3::new(0.02, 0.01, -0.12),
            Vector3::new(0.03, -0.01, -0.14),
            Vector3::new(0.03, -0.02, -0.16),
        ];
        let radii = [0.0096, 0.009, 0.0083, 0.0076];
        scene.deformed_tube(joints, radii, Color::rgb(0.08, 0.09, 0.1), Surface::DEFAULT);
        scene.deformed_tube(
            joints,
            [0.0; 4],
            Color::rgb(0.08, 0.09, 0.1),
            Surface::DEFAULT,
        );
        assert_eq!(scene.count(), 1, "invalid skin radii may not enter the GPU");
        let skin = &scene.instances[Primitive::DeformedTube.index()][0];
        for index in 0..4 {
            assert_eq!(
                skin.model[index],
                [
                    joints[index].x,
                    joints[index].y,
                    joints[index].z,
                    radii[index]
                ]
            );
        }
        assert_eq!(skin.surface, Surface::DEFAULT.params());
        let before = std::array::from_fn(|i| {
            if i == Primitive::DeformedTube.index() {
                0
            } else {
                scene.instances[i].len()
            }
        });
        scene.mark_viewmodel(before);
        assert_eq!(
            scene.viewmodel_ranges[Primitive::DeformedTube.index()],
            Some(0..1)
        );
        scene.clear();
        assert_eq!(scene.count(), 0);
    }

    #[test]
    fn translucent_instances_extend_count_and_clear_with_the_scene() {
        let mut scene = Scene::default();
        scene.translucent(
            Matrix4x4::IDENTITY,
            Color::rgb(1.0, 1.0, 1.0),
            0.5,
            Surface::new(0.07, 0.12, 0.12, 20.0),
        );
        assert_eq!(scene.count(), 1);
        assert_eq!(scene.translucent_instances.len(), 1);
        let mut other = Scene::default();
        other.translucent(
            Matrix4x4::from_translation(Vector3::X),
            Color::rgb(0.8, 0.9, 1.0),
            1.0,
            Surface::new(0.07, 0.12, 0.12, 20.0),
        );
        scene.extend(&other);
        assert_eq!(scene.count(), 2);
        scene.clear();
        assert_eq!(scene.count(), 0);
        assert!(scene.translucent_instances.is_empty());
    }

    #[test]
    fn environment_ripple_clock_is_finite_and_resets_with_scene() {
        let mut scene = Scene::default();
        assert_eq!(scene.environment_seconds, 0.0);
        scene.environment_seconds = 2.75;
        scene.cuboid(Vector3::ZERO, Vector3::ONE, Color::rgb(0.1, 0.2, 0.3));
        assert_eq!(scene.environment_seconds, 2.75);
        scene.clear();
        assert_eq!(scene.environment_seconds, 0.0);
        assert_eq!(scene.count(), 0);
    }

    #[test]
    fn camera_faces_east_at_spawn() {
        let camera = Camera {
            eye: Vector3::ZERO,
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        assert!((camera.forward().x - 1.0).abs() < 1e-5);
    }
    #[test]
    fn camera_roll_tilts_projection_without_changing_aim() {
        let mut camera = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let target = Vector3::new(1.0, 0.0, -5.0);
        let level = camera.project(target, 1280.0, 720.0).expect("visible");
        camera.roll = 0.02;
        let tilted = camera.project(target, 1280.0, 720.0).expect("visible");
        assert_eq!(camera.forward(), Vector3::NEG_Z);
        assert!(
            tilted.1 > level.1,
            "positive roll should tilt right-side scenery downward"
        );
        assert!(tilted.0 < level.0);
    }

    #[test]
    fn viewmodel_ranges_exclude_world_geometry_before_and_after_weapon() {
        let mut scene = Scene::default();
        scene.cuboid(
            Vector3::new(0.0, 0.0, -2.0),
            Vector3::ONE,
            Color::rgb(0.3, 0.3, 0.3),
        );
        let first = std::array::from_fn(|index| scene.instances[index].len());
        scene.sphere(
            Vector3::new(0.0, 0.0, -0.2),
            0.03,
            Color::rgb(0.2, 0.2, 0.2),
        );
        scene.cuboid(
            Vector3::new(0.0, 0.0, -0.3),
            Vector3::splat(0.04),
            Color::rgb(0.2, 0.2, 0.2),
        );
        scene.mark_viewmodel(first);
        scene.cuboid(
            Vector3::new(0.0, 0.0, -3.0),
            Vector3::ONE,
            Color::rgb(0.4, 0.4, 0.4),
        );
        assert_eq!(scene.viewmodel_ranges[Primitive::Box.index()], Some(1..2));
        assert_eq!(
            scene.viewmodel_ranges[Primitive::Sphere.index()],
            Some(0..1)
        );
        assert_eq!(scene.viewmodel_ranges[Primitive::Cylinder.index()], None);
        assert_eq!(scene.count(), 4);
        let mut combined = Scene::default();
        combined.cuboid(Vector3::ZERO, Vector3::ONE, Color::rgb(0.5, 0.5, 0.5));
        combined.extend(&scene);
        assert_eq!(
            combined.viewmodel_ranges[Primitive::Box.index()],
            Some(2..3)
        );
        assert_eq!(
            combined.viewmodel_ranges[Primitive::Sphere.index()],
            Some(0..1)
        );
        combined.clear();
        assert_eq!(combined.viewmodel_ranges, std::array::from_fn(|_| None));
        assert_eq!(combined.count(), 0);
    }

    #[test]
    fn source_viewmodel_near_clip_is_independent_from_world_projection() {
        let world = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let view_camera = Camera { fov: 54.0, ..world };
        let close_point = Vector3::new(0.0, 0.0, -0.025);
        assert_eq!(world.project(close_point, 1280.0, 720.0), None);
        let clip = view_camera.view_projection_clipped(1280.0 / 720.0, 0.01, 10.0)
            * close_point.extend(1.0);
        assert!(clip.w > 0.0);
        let depth = clip.z / clip.w;
        assert!((0.0..=1.0).contains(&depth));
        let behind_weapon_near = view_camera.view_projection_clipped(16.0 / 9.0, 0.01, 10.0)
            * Vector3::new(0.0, 0.0, -0.005).extend(1.0);
        assert!(behind_weapon_near.z / behind_weapon_near.w < 0.0);
    }

    #[test]
    fn mesh_vertex_color_defaults_white_and_preserves_authored_multipliers() {
        let neutral = MeshVertex::new([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(neutral.color, [1.0, 1.0, 1.0]);
        let authored = MeshVertex::with_color([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [31.0, 21.5, 12.5]);
        assert_eq!(authored.color, [31.0, 21.5, 12.5]);
    }

    #[test]
    fn beam_counts_one_primitive() {
        let mut scene = Scene::default();
        scene.beam(Vector3::ZERO, Vector3::Y, 0.2, Color::hex(0xffffff));
        assert_eq!(scene.count(), 1);
    }
}
