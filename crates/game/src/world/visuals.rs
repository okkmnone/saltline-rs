//! Saltline-specific GPU content: authored mesh profiles, material mask and shaders.
//! This module owns the original source profiles. The renderer sees only generic
//! immutable mesh/texture sources and programmable shader passes.
use std::sync::{Arc, OnceLock};

use engine::{
    GraphicQuality,
    math::Vector3,
    world::scene::{
        Color, ColorGrade, MeshSource, MeshVertex as Vertex, TextureSource, VisualAssets,
    },
};

// Browser PAC-9 Vv()/EC()/C_() vertex-color multipliers. These values are
// intentionally greater than one: the source multiplies them by the
// linearized 0x23262a glove_fabric base color in Three.js.
const FINGER_TOP: [f32; 3] = [31.0, 21.5, 12.5];
const FINGER_SIDE: [f32; 3] = [16.0, 11.0, 6.6];
const FINGER_PAD: [f32; 3] = [12.5, 10.0, 7.6];
const STITCH: [f32; 3] = [36.0, 27.0, 16.0];
const GUARD: [f32; 3] = [3.2, 3.1, 3.0];
const BAR: [f32; 3] = [5.6, 5.3, 5.0];
const CUFF_DARK: [f32; 3] = [4.8, 4.5, 4.2];
const CUFF_MID: [f32; 3] = [20.0, 14.0, 8.4];
const SLEEVE_BASE: [f32; 3] = [5.0, 6.9, 9.0];
const SLEEVE_SEAM: [f32; 3] = [30.0, 9.5, 2.2];
const SLEEVE_LIGHT: [f32; 3] = [26.0, 26.0, 25.0];
const PULL_TAB: [f32; 3] = [30.0, 9.5, 2.2];

fn source_color(palette: [f32; 3], multiplier: f32) -> [f32; 3] {
    palette.map(|channel| channel * multiplier)
}

fn source_hash(index: usize) -> f32 {
    let value = (index as f64 * 127.1 + 311.7).sin() * 43_758.545_3;
    (value - value.floor()) as f32
}

/// Browser Oy(): exact 256x256 xorshift noise texture used by H6()/n2().
/// It deliberately has no mip chain and is sampled with nearest filtering.
fn source_sky_noise() -> TextureSource {
    let mut state = 2_654_435_769_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 24) as u8
    };
    let mut pixels = vec![0_u8; 256 * 256 * 4];
    for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
        pixel[0] = next();
        pixel[1] = next();
        pixel[2] = next();
        pixel[3] = 255;
    }
    TextureSource {
        width: 256,
        height: 256,
        pixels,
    }
}

#[allow(dead_code)] // Kept for existing game content pack and independent fixtures.
pub fn shared() -> Arc<VisualAssets> {
    shared_for_quality(GraphicQuality::default())
}

/// Cache each source texel budget independently. The GPU keeps one pack
/// active per game; materials, source meshes and shader passes remain game-owned.
pub fn shared_for_quality(quality: GraphicQuality) -> Arc<VisualAssets> {
    static TEST: OnceLock<Arc<VisualAssets>> = OnceLock::new();
    static LOW: OnceLock<Arc<VisualAssets>> = OnceLock::new();
    static MEDIUM: OnceLock<Arc<VisualAssets>> = OnceLock::new();
    static HIGH: OnceLock<Arc<VisualAssets>> = OnceLock::new();
    static ULTRA: OnceLock<Arc<VisualAssets>> = OnceLock::new();
    let cache = match quality {
        GraphicQuality::Test => &TEST,
        GraphicQuality::Low => &LOW,
        GraphicQuality::Medium => &MEDIUM,
        GraphicQuality::High => &HIGH,
        GraphicQuality::Ultra => &ULTRA,
    };
    cache
        .get_or_init(|| {
            let wrap = |(vertices, indices): (Vec<Vertex>, Vec<u16>)| {
                Some(MeshSource { vertices, indices })
            };
            let relief_atlas =
                super::texture_atlas::generate_at_resolution(quality.preset().texture_resolution);
            let normal_atlas = super::texture_atlas::normal_map(&relief_atlas);
            let (source_paint, source_paint_pbr) =
                super::source_paint::generate_at_resolution(quality.preset().texture_resolution);
            let ground_textures =
                super::source_ground::generate(quality.preset().texture_resolution >= 1024);
            let sun_direction = Vector3::new(0.916, 0.225, 0.331).normalize();
            let source = VisualAssets {
                custom_meshes: [
                    wrap(sleeve()),
                    wrap(glove_palm()),
                    wrap(skinned_finger()),
                    Some(super::ship_hull::mesh(false)),
                    Some(super::ship_hull::mesh(true)),
                    Some(crate::weapon::pac9_mesh::receiver()),
                    Some(crate::weapon::pac9_mesh::optic()),
                    Some(crate::weapon::pac9_hardware::barrel()),
                    Some(crate::weapon::pac9_hardware::rail()),
                    wrap(fpp_cuff(true)),
                    Some(super::terrain_mesh::mesh()),
                    Some(crate::weapon::pac9_mesh::grip()),
                    Some(crate::weapon::pac9_hardware::accessory_rails()),
                    wrap(fpp_cuff(false)),
                    wrap(source_glove_details()),
                    Some(crate::weapon::pac9_hardware::underbarrel_profiles()),
                    Some(crate::weapon::pac9_magazine::mesh()),
                    Some(super::boat_pcg::hull_mesh()),
                    Some(crate::weapon::pac9_hardware::phosphate_hardware()),
                    Some(crate::weapon::pac9_accessories::plain_hardware()),
                    Some(super::container_mesh::shell_20()),
                    Some(super::container_mesh::shell_40()),
                    Some(super::container_mesh::shell_20_open()),
                    Some(super::container_mesh::door_leaf()),
                    Some(super::jersey_mesh::source()),
                    Some(super::warehouse_gable::mesh()),
                    Some(super::cone_mesh::source(false)),
                    Some(super::cone_mesh::source(true)),
                    Some(super::light_mast::mesh()),
                    Some(super::perimeter_pcg::fence_lattice_mesh()),
                    Some(super::yard_props::workshop_label_mesh()),
                    Some(super::yard_props::wheel_chock_mesh()),
                    Some(super::forklift_pcg::rounded_box()),
                    Some(super::forklift_pcg::tire(true)),
                    Some(super::forklift_pcg::tire(false)),
                    Some(super::forklift_pcg::fork_tine()),
                    Some(super::forklift_pcg::steering_ring()),
                    Some(super::forklift_pcg::fender()),
                    Some(super::yard_props::sandbag_mesh()),
                    Some(super::yard_props::dumpster_mesh()),
                    Some(super::yard_props::pallet_mesh()),
                    Some(super::yard_props::crate_mesh()),
                    Some(super::yard_props::tarp_mesh()),
                    Some(super::yard_props::cardboard_mesh()),
                ],
                translucent_mesh: Some(crate::weapon::pac9_hologram::window_mesh()),
                world_effect_mesh: Some(super::rain::mesh()),
                world_alpha_mesh: Some(super::rain::mesh()),
                viewmodel_effect_mesh: Some(crate::weapon::muzzle_flash::muzzle_mesh()),
                world_shader: concat!(
                    include_str!("../shaders/saltline_world.wgsl"),
                    include_str!("../shaders/saltline_rain.wgsl"),
                    include_str!("../shaders/saltline_impact.wgsl"),
                    include_str!("../shaders/saltline_muzzle.wgsl")
                ),
                sky_shader: include_str!("../shaders/saltline_sky.wgsl"),
                material_texture: Some(ground_textures.mask),
                detail_texture: Some(relief_atlas),
                normal_texture: Some(normal_atlas),
                material_layer0: Some(source_paint),
                material_layer1: Some(source_paint_pbr),
                ground_detail_texture: Some(ground_textures.detail),
                ground_detail_normal_texture: Some(ground_textures.detail_normal),
                mark_texture: Some(ground_textures.marks),
                decal_texture: Some(super::container_marks::atlas()),
                procedural_materials: Some(super::source_materials::load()),
                sky_noise_texture: Some(source_sky_noise()),
                sun_direction,
                fog_color: Color::rgb(0.42, 0.47, 0.52),
                // Browser Hg()/j(): the scene is rendered at exposure 1.0
                // with tone mapping disabled, then the authored post chain
                // applies its own exposure and grade. Do not add an invented
                // pre-composite darkening/contrast curve here.
                color_grade: ColorGrade {
                    exposure: 1.0,
                    contrast: 1.0,
                    // Browser post pass: key=.12, min=.6, max=2, exponent=.85.
                    // This acts on the measured HDR scene before filmic grading.
                    auto_exposure: true,
                    exposure_key: 0.12,
                    min_exposure: 0.6,
                    max_exposure: 2.0,
                    adaptation_tau: 1.5,
                    bloom_strength: 0.065,
                    sun_color: [1.0, 0.72, 0.42],
                    sun_flare_strength: 0.16,
                    ao_radius: 0.9,
                    ao_intensity: 1.6,
                    ao_strength: 0.95,
                    volume_density: 0.0034,
                    volume_sun: 9.0 * 0.85,
                    dust_min: [-16.0, 0.0, -28.0],
                    dust_max: [12.0, 9.5, -11.0],
                    dust_strength: 6.0,
                    lens_dirt: 0.1,
                    lens_streak: 0.03,
                    film_grain: 0.02,
                    sharpen: 0.3,
                },
                viewmodel_fov: 54.0,
                shadow_half_extent: 62.0,
                shadow_view_projection: Some(super::sun_shadow::projection(sun_direction)),
            };
            assert!(source.validate(), "Saltline visual assets are invalid");
            Arc::new(source)
        })
        .clone()
}

/// Match Three.js BufferGeometry.computeVertexNormals() for the source's indexed
/// cross-section meshes. Open ring boundaries remain open; no end disks are added.
/// Browser yl.collapse(): smooth the vertex normals around one open end ring.
fn seal_ring(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    ring_start: usize,
    sectors: usize,
    outward: Vector3,
    forward: bool,
) {
    let center = (0..sectors)
        .map(|offset| Vector3::from_array(vertices[ring_start + offset].position))
        .sum::<Vector3>()
        / sectors as f32;
    let center_color = (0..sectors)
        .map(|offset| Vector3::from_array(vertices[ring_start + offset].color))
        .sum::<Vector3>()
        / sectors as f32;
    let center_id = vertices.len() as u16;
    vertices.push(Vertex::with_color(
        center.to_array(),
        outward.to_array(),
        center_color.to_array(),
    ));
    let rim_id = vertices.len() as u16;
    for offset in 0..sectors {
        vertices.push(Vertex::with_color(
            vertices[ring_start + offset].position,
            outward.to_array(),
            vertices[ring_start + offset].color,
        ));
    }
    for offset in 0..sectors {
        let first = rim_id + offset as u16;
        let second = rim_id + ((offset + 1) % sectors) as u16;
        if forward {
            indices.extend_from_slice(&[center_id, first, second]);
        } else {
            indices.extend_from_slice(&[center_id, second, first]);
        }
    }
}

/// Source C_()/z_() vertex palette: dorsal warp, side panels, darker
/// fingertip pads and seam-edge attenuation follow the original 16 angles.
fn source_finger_color(ring: usize, side: usize) -> [f32; 3] {
    let segment_t = ring as f32 / 8.0;
    let segment = (segment_t.floor() as usize).min(2);
    let within = segment_t.fract();
    let ao = if segment == 0 {
        0.62 + 0.30 * within
    } else {
        1.0
    };
    let ao_pad = if (1..=7).contains(&side) {
        1.0
    } else if side >= 9 {
        if (0.25..=0.75).contains(&within) {
            0.55
        } else {
            0.8
        }
    } else {
        1.0
    };
    let edge = if matches!(side, 0 | 8 | 9 | 15) {
        0.72
    } else {
        1.0
    };
    let palette = if (1..=7).contains(&side) {
        FINGER_TOP
    } else if (10..=14).contains(&side) {
        FINGER_PAD
    } else {
        FINGER_SIDE
    };
    source_color(palette, ao * ao_pad * edge)
}

/// Browser `C_()/z_()` fingers use 16 intentionally nonuniform angular
/// divisions. One static tube is bent along four posed joints in the GPU,
/// eliminating the visible joins between three separate cylinder phalanges.
fn skinned_finger() -> (Vec<Vertex>, Vec<u16>) {
    const SOURCE_ANGLES: [f32; 16] = [
        12.0, 34.0, 44.0, 68.0, 90.0, 112.0, 136.0, 146.0, 168.0, 192.0, 220.0, 245.0, 270.0,
        295.0, 320.0, 348.0,
    ];
    const SLICES: usize = 16;
    const RINGS: usize = 24;
    let mut vertices = Vec::with_capacity((RINGS + 1) * (SLICES + 1));
    for ring in 0..=RINGS {
        let segment_t = ring as f32 / 8.0; // 0-3, one continuous 3-bone tube
        for side in 0..=SLICES {
            let deg = SOURCE_ANGLES[side % SLICES] + if side == SLICES { 360.0 } else { 0.0 };
            let a = deg.to_radians();
            let x = a.cos();
            let z = a.sin();
            let pad = if (2..=6).contains(&(side % SLICES)) {
                1.085
            } else {
                1.0
            };
            let cross_x = x.signum() * x.abs().powf(0.88) * pad;
            let cross_z = z.signum() * z.abs().powf(0.90);
            vertices.push(Vertex::with_color(
                [cross_x, segment_t, cross_z],
                Vector3::new(cross_x, 0.0, cross_z).normalize().to_array(),
                source_finger_color(ring, side % SLICES),
            ));
        }
    }
    let mut indices = Vec::with_capacity(RINGS * SLICES * 6);
    for ring in 0..RINGS {
        for side in 0..SLICES {
            let a = (ring * (SLICES + 1) + side) as u16;
            let b = a + (SLICES + 1) as u16;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    seal_ring(&mut vertices, &mut indices, 0, SLICES, Vector3::NEG_Y, true);
    seal_ring(
        &mut vertices,
        &mut indices,
        RINGS * (SLICES + 1),
        SLICES,
        Vector3::Y,
        false,
    );
    (vertices, indices)
}

/// Browser EC(): 24-sided and 12-section glove palm using its actual
/// longitudinal radii/cross-sections. The mesh is centered about the palm
/// attachment and animated rigidly by each hand's existing pose quaternion.
fn glove_palm() -> (Vec<Vertex>, Vec<u16>) {
    const SLICES: usize = 24;
    let stations = [
        (0.0, 0.0, 1.0, 1.0),
        (0.10, 0.0, 1.0, 1.0),
        (0.22, 0.0, 1.0, 1.0),
        (0.36, 0.0, 1.0, 1.0),
        (0.50, 0.0, 1.0, 1.0),
        (0.64, 0.0, 1.0, 1.0),
        (0.77, 0.0, 1.0, 1.0),
        (0.89, 0.0, 1.0, 1.0),
        (1.0, 0.0, 1.0, 1.0),
        (1.0, -0.005, 0.8, 1.0),
        (1.0, -0.009, 0.45, 0.985),
        (1.0, -0.0105, 0.04, 0.97),
    ];
    let mut positions = Vec::with_capacity(stations.len() * (SLICES + 1));
    for (t, offset, radial, width) in stations {
        let half_width = (0.029 + 0.014 * smooth_source(0.05, 0.85, t)) * width;
        let above = (0.0185 - 0.0065 * smooth_source(0.1, 1.0, t)) * radial;
        let below = (0.0185 + 0.003 * (std::f32::consts::PI * (t * 1.6).clamp(0.0, 1.0)).sin()
            - 0.0055 * smooth_source(0.3, 1.0, t))
            * radial;
        for segment in 0..=SLICES {
            let angle = (segment as f32 + 0.5) * std::f32::consts::TAU / SLICES as f32;
            let c = angle.cos();
            let sn = angle.sin();
            let x = half_width * c.signum() * c.abs().powf(0.8);
            let y = if sn >= 0.0 {
                above * sn.powf(0.8)
            } else {
                below
                    * -(-sn).powf(0.8)
                    * (1.0
                        + 0.14
                            * (x / half_width.max(0.0001)).max(0.0)
                            * (std::f32::consts::PI * t).sin())
            };
            let bottom = -0.0975 + 0.0125 * ((x + 0.008) / 0.04).powi(2) + 0.006;
            let z = 0.006 + (bottom - 0.006) * t + offset;
            positions.push(Vector3::new(x, y, z));
        }
    }
    let mut vertices = Vec::with_capacity(positions.len());
    for ring in 0..stations.len() {
        for i in 0..=SLICES {
            let at = ring * (SLICES + 1) + i;
            let left = ring * (SLICES + 1) + (i + SLICES - 1) % SLICES;
            let right = ring * (SLICES + 1) + (i + 1) % SLICES;
            let prior = ring.saturating_sub(1) * (SLICES + 1) + i;
            let next = (ring + 1).min(stations.len() - 1) * (SLICES + 1) + i;
            let tangent = positions[next] - positions[prior];
            let round = positions[right] - positions[left];
            let mut normal = tangent.cross(round).normalize_or_zero();
            if normal.length_squared() < 0.5 {
                normal = Vector3::new(positions[at].x, positions[at].y, 0.01).normalize();
            }
            let angle = ((i % SLICES) as f32 + 0.5) * std::f32::consts::TAU / SLICES as f32;
            let dorsal = angle.sin();
            let mut palette = if dorsal > 0.3 {
                FINGER_TOP
            } else if dorsal < -0.3 {
                FINGER_PAD
            } else {
                FINGER_SIDE
            };
            let mut multiplier = 1.0;
            if (stations[ring].0 - 0.1).abs() < 1e-6 && dorsal > 0.3 {
                palette = STITCH;
                multiplier = 0.75;
            }
            if stations[ring].1 < 0.0 {
                palette = FINGER_SIDE;
                multiplier = 0.7 + stations[ring].1 * 30.0;
            }
            if dorsal < -0.3 {
                multiplier *= 0.82 + 0.18 * angle.cos().abs();
            }
            vertices.push(Vertex::with_color(
                positions[at].to_array(),
                normal.to_array(),
                source_color(palette, multiplier),
            ));
        }
    }
    let mut indices = Vec::with_capacity((stations.len() - 1) * SLICES * 6);
    for ring in 0..stations.len() - 1 {
        for segment in 0..SLICES {
            let a = (ring * (SLICES + 1) + segment) as u16;
            let b = a + (SLICES + 1) as u16;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    seal_ring(&mut vertices, &mut indices, 0, SLICES, Vector3::Z, true);
    seal_ring(
        &mut vertices,
        &mut indices,
        (stations.len() - 1) * (SLICES + 1),
        SLICES,
        Vector3::NEG_Z,
        false,
    );
    (vertices, indices)
}
fn smooth_source(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Faithful Vv() sleeve source geometry: 24 base angles plus the four
/// additional seam-angle samples (71.5°, 78.5°, 251.5°, 258.5°).
/// The native mesh keeps the browser's local +Z axis and bakes the source
/// forearm-pivot rotation into vertices, exactly as Vv() does.
const SLEEVE_ANGLES: usize = 28;

fn source_sleeve_angles() -> [f32; SLEEVE_ANGLES] {
    let mut out = [0.0; SLEEVE_ANGLES];
    let mut angles = (0..24).map(|i| i as f32 * 15.0).collect::<Vec<_>>();
    angles.extend([71.5, 78.5, 251.5, 258.5]);
    angles.sort_by(f32::total_cmp);
    out.copy_from_slice(&angles);
    out
}

fn source_sleeve_stations() -> Vec<(f32, u8)> {
    let sleeve = crate::weapon::pac9_forearm::SLEEVE_LENGTH;
    let end = 0.04 + sleeve;
    let mut stations = vec![
        (0.0415, 0),
        (0.0400, 1),
        (0.0440, 2),
        (0.0490, 3),
        (0.0550, 3),
        (0.0610, 3),
        (0.0655, 4),
        (0.0685, 5),
    ];
    let creases = [
        0.1415_f32, 0.143, 0.157, 0.1582, 0.1662, 0.1674, 0.181, 0.1825,
    ];
    let mut others = creases.to_vec();
    let subdivisions = ((end - 0.074) / 0.0052).ceil() as usize;
    for i in 0..=subdivisions {
        let z = 0.074 + (end - 0.074) * i as f32 / subdivisions as f32;
        if !creases.iter().any(|crease| (crease - z).abs() < 0.0016) {
            others.push(z);
        }
    }
    others.sort_by(f32::total_cmp);
    for z in others {
        stations.push((z, 6));
    }
    stations
}

/// Original Vv() cloth radius and its signed longitudinal fold field.
/// The polygonal 75°/255° stitch landmarks and distinct ring profiles
/// replace an invented spiral-tube approximation.
fn source_sleeve_radius(z: f32, kind: u8, angle: f32, seam: bool) -> f32 {
    let radius = match kind {
        0 => 0.0292,
        1 => 0.0372,
        2 => 0.0377,
        3 => 0.0368 + 0.0012 * (angle * 12.0).cos(),
        4 => 0.0356,
        5 => 0.038,
        _ => {
            let progress = ((z - 0.0685)
                / (0.04 + crate::weapon::pac9_forearm::SLEEVE_LENGTH - 0.0685))
                .clamp(0.0, 1.0);
            let wrist_pleat = 0.0048 * (-((progress - 0.13) / 0.11).powi(2)).exp();
            let elbow_pleat = 0.0048 * smooth_source(0.62, 0.85, progress);
            let n = (std::f32::consts::PI * z / 0.027
                + 1.7 * (angle + 0.5).sin()
                + 0.8 * (2.0 * angle + 1.3).sin())
            .sin()
            .abs()
            .powf(0.6)
                * 2.0
                - 1.25;
            let q = (std::f32::consts::PI * z / 0.034
                + 1.9 * (angle - 0.8).sin()
                + 0.7 * (2.0 * angle).sin())
            .sin()
            .abs()
            .powf(0.6)
                * 2.0
                - 1.25;
            let k = (z * 40.0 + 2.0 * (2.0 * angle + 1.0).sin()).sin()
                + 0.6 * (3.0 * angle + z * 25.0).sin();
            0.0405
                + 0.012 * progress.powf(0.85)
                + 0.0025 * (-((z - 0.082) / 0.012).powi(2)).exp()
                + wrist_pleat * n
                + elbow_pleat * q
                + 0.0016 * k
        }
    };
    if kind > 0 && seam {
        radius + 0.0019
    } else {
        radius // Source adjusts adjacent stitch *color*, not geometry.
    }
}

fn source_sleeve_point(z: f32, kind: u8, angle: f32, seam: bool) -> Vector3 {
    let radius = source_sleeve_radius(z, kind, angle, seam);
    Vector3::new(angle.cos() * radius, angle.sin() * radius * 0.84, z)
}

fn source_sleeve_color(
    z: f32,
    kind: u8,
    angle: f32,
    vertex_index: usize,
    seam: bool,
    seam_adjacent: bool,
) -> [f32; 3] {
    let mut palette = SLEEVE_BASE;
    let mut brightness = match kind {
        0 => 0.4,
        1 => 1.15,
        2 => 1.1,
        3 => 0.62 + 0.26 * (angle * 12.0).cos(),
        4 => 0.55,
        5 => 0.9,
        _ => {
            let progress =
                (z - 0.0685) / (0.04 + crate::weapon::pac9_forearm::SLEEVE_LENGTH - 0.0685);
            let wrist = 0.0048 * (-((progress - 0.13) / 0.11).powi(2)).exp();
            let elbow = 0.0048 * smooth_source(0.62, 0.85, progress);
            let n = (std::f32::consts::PI * z / 0.027
                + 1.7 * (angle + 0.5).sin()
                + 0.8 * (2.0 * angle + 1.3).sin())
            .sin()
            .abs()
            .powf(0.6)
                * 2.0
                - 1.25;
            let q = (std::f32::consts::PI * z / 0.034
                + 1.9 * (angle - 0.8).sin()
                + 0.7 * (2.0 * angle).sin())
            .sin()
            .abs()
            .powf(0.6)
                * 2.0
                - 1.25;
            let k = (z * 40.0 + 2.0 * (2.0 * angle + 1.0).sin()).sin()
                + 0.6 * (3.0 * angle + z * 25.0).sin();
            let fold = (wrist * n + elbow * q) / (wrist + elbow + 0.0008);
            let mut value = 0.78 + 0.26 * smooth_source(-1.1, 0.5, fold) + 0.04 * k;
            let variation = source_hash(vertex_index);
            if z > 0.1575 && z < 0.167 {
                palette = SLEEVE_LIGHT;
                value *= 0.85 + 0.25 * variation;
            } else if z > 0.1425 && z < 0.1815 {
                palette = SLEEVE_SEAM;
                value *= 0.78 + 0.3 * variation;
            }
            value
        }
    };
    if kind > 0 && seam {
        brightness *= 1.3;
    } else if kind > 0 && seam_adjacent {
        brightness *= 0.52;
    }
    source_color(palette, brightness)
}

fn sleeve() -> (Vec<Vertex>, Vec<u16>) {
    let angles = source_sleeve_angles();
    let stations = source_sleeve_stations();
    let sides = angles.len();
    let mut vertices = Vec::with_capacity(stations.len() * sides);
    let mut indices = Vec::with_capacity((stations.len() - 1) * sides * 6 + sides * 6);
    for (ring, &(z, kind)) in stations.iter().enumerate() {
        for (side, deg) in angles.into_iter().enumerate() {
            let angle = deg.to_radians();
            let seam = matches!(deg, 75.0 | 255.0);
            let seam_adjacent = (deg - 75.0).abs() < 4.0 || (deg - 255.0).abs() < 4.0;
            let position = source_sleeve_point(z, kind, angle, seam);
            vertices.push(Vertex::with_color(
                position.to_array(),
                [0.0; 3],
                source_sleeve_color(z, kind, angle, ring * sides + side, seam, seam_adjacent),
            ));
        }
    }
    for ring in 0..stations.len() - 1 {
        for side in 0..sides {
            let a = (ring * sides + side) as u16;
            let next = (ring * sides + (side + 1) % sides) as u16;
            let b = a + sides as u16;
            let next_b = next + sides as u16;
            indices.extend_from_slice(&[a, next, b, next, next_b, b]);
        }
    }
    // Browser yl.geo(true) shares ring seam vertices and sums area-weighted face normals.
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let [a, b, c] = [a, b, c].map(usize::from);
        let [pa, pb, pc] = [a, b, c].map(|i| Vector3::from_array(vertices[i].position));
        let normal = (pb - pa).cross(pc - pa);
        for i in [a, b, c] {
            vertices[i].normal = (Vector3::from_array(vertices[i].normal) + normal).to_array();
        }
    }
    for vertex in &mut vertices {
        vertex.normal = Vector3::from_array(vertex.normal).normalize().to_array();
    }
    // The sleeve is constructed on +Z; cap normals must align with its
    // axis, not Y (which is the axis for the separate cuff mesh).
    seal_ring(&mut vertices, &mut indices, 0, sides, Vector3::NEG_Z, false);
    seal_ring(
        &mut vertices,
        &mut indices,
        (stations.len() - 1) * sides,
        sides,
        Vector3::Z,
        true,
    );
    (vertices, indices)
}

/// Browser Vv() cuff: 13 authored cross-sections, not a cylinder wrapped
/// over the arm. It includes widened neoprene bands and recessed cloth seams.
/// The source's material color is supplied by the separate CUFF finish.
fn fpp_cuff(left: bool) -> (Vec<Vertex>, Vec<u16>) {
    const SECTORS: usize = 24;
    use crate::weapon::pac9_forearm::bend_wrist;
    let source_rings = [
        (-0.0085, -0.0015, CUFF_DARK, 0.6),
        (-0.009, 0.0022, CUFF_DARK, 1.3),
        (-0.006, 0.0026, CUFF_DARK, 1.3),
        (-0.0052, 0.0020, CUFF_MID, 0.75),
        (0.004, 0.0014, CUFF_MID, 1.0),
        (0.011, 0.0016, CUFF_MID, 0.7),
        (0.0122, 0.0030, CUFF_DARK, 1.2),
        (0.0305, 0.0032, CUFF_DARK, 1.2),
        (0.0317, 0.0018, CUFF_MID, 0.7),
        (0.040, 0.0020, CUFF_MID, 1.0),
        (0.054, 0.0024, CUFF_MID, 1.0),
        (0.058, 0.0026, STITCH, 0.7),
        (0.058, -0.0040, CUFF_MID, 0.4),
    ];
    let mut vertices = Vec::with_capacity(source_rings.len() * (SECTORS + 1));
    let mut indices = Vec::with_capacity((source_rings.len() - 1) * SECTORS * 6);
    for &(source_z, add_radius, palette, brightness) in &source_rings {
        for k in 0..SECTORS {
            let a = (k as f32 + 0.5) * std::f32::consts::TAU / SECTORS as f32;
            let sin = a.sin();
            let cos = a.cos();
            let shape = |value: f32| value.signum() * value.abs().powf(0.8);
            let x = (0.0296 + add_radius) * shape(cos);
            let y = (if sin >= 0.0 {
                0.0185 + add_radius
            } else {
                0.0204 + add_radius
            }) * shape(sin);
            let p = bend_wrist(Vector3::new(x, y, source_z), left);
            vertices.push(Vertex::with_color(
                p.to_array(),
                [0.0; 3],
                source_color(palette, brightness),
            ));
        }
    }
    for ring in 0..source_rings.len() - 1 {
        for k in 0..SECTORS {
            let a = (ring * SECTORS + k) as u16;
            let b = a + SECTORS as u16;
            let next = (ring * SECTORS + (k + 1) % SECTORS) as u16;
            let next_b = next + SECTORS as u16;
            indices.extend_from_slice(&[a, next, b, next, next_b, b]);
        }
    }
    // Source cuff is a folded shell, not a capped cylinder across the wrist.
    append_wrist_tabs(&mut vertices, &mut indices, left);
    append_thumb_web(&mut vertices, &mut indices, left);
    recalculate_normals(&mut vertices, &indices);
    (vertices, indices)
}

/// Recompute smooth normals from the actual bent surface, including the wrist folds.
fn recalculate_normals(vertices: &mut [Vertex], indices: &[u16]) {
    let mut normals = vec![Vector3::ZERO; vertices.len()];
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let [a, b, c] = [a, b, c].map(usize::from);
        let [p, q, r] = [a, b, c].map(|i| Vector3::from_array(vertices[i].position));
        let n = (q - p).cross(r - p);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    for (v, n) in vertices.iter_mut().zip(normals) {
        v.normal = n
            .try_normalize()
            .unwrap_or(Vector3::from_array(v.normal).normalize_or(Vector3::Y))
            .to_array();
    }
}

fn append_wrist_tabs(vertices: &mut Vec<Vertex>, indices: &mut Vec<u16>, left: bool) {
    use crate::weapon::pac9_forearm::bend_wrist;
    const UV: [f32; 7] = [-1.0, -0.9, -0.5, 0.0, 0.5, 0.9, 1.0];
    let cm = |v: f32| {
        if v.abs() > 0.95 {
            -1.0
        } else if v.abs() > 0.8 {
            0.82
        } else {
            1.0_f32
        }
    };
    for lower in [false, true] {
        let start = vertices.len() as u16;
        for v in UV {
            for u in UV {
                let (x, z, base, relief, palette, mul) = if lower {
                    (
                        0.003 + u * 0.0065,
                        0.004 + v * 0.0115,
                        0.022,
                        0.0022,
                        PULL_TAB,
                        1.0,
                    )
                } else {
                    let x = 0.009 + u * 0.0135;
                    (
                        x,
                        0.0215 - v * 0.0076,
                        0.0217 * (1.0 - (x / 0.0328).abs().min(0.999).powf(2.5)).powf(0.4),
                        0.0017,
                        if u > 0.55 { STITCH } else { [9.0, 9.0, 9.6] },
                        if u > 0.55 { 0.75 } else { 1.0 },
                    )
                };
                let edge = cm(u).min(cm(v));
                let y = base + if edge < 0.0 { -0.0022 } else { relief * edge };
                let p = bend_wrist(Vector3::new(x, if lower { -y } else { y }, z), left);
                let shade = if edge < 0.0 {
                    0.5
                } else if edge < 1.0 {
                    0.8
                } else {
                    1.0
                };
                vertices.push(Vertex::with_color(
                    p.to_array(),
                    [0.0; 3],
                    source_color(palette, mul * shade),
                ));
            }
        }
        for row in 0..6 {
            for col in 0..6 {
                let a = start + row * 7 + col;
                let b = a + 1;
                let c = a + 7;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
    }
}

/// Source SC(): the small fabric bridge between thumb root and palm.
fn append_thumb_web(vertices: &mut Vec<Vertex>, indices: &mut Vec<u16>, left: bool) {
    const SIDES: usize = 12;
    const STATIONS: [f32; 7] = [-0.12, 0.0, 0.2, 0.4, 0.6, 0.78, 0.9];

    let dir = crate::weapon::pac9_forearm::thumb_directions(left)[0];
    let axis = (dir - Vector3::Z).normalize();
    let start = vertices.len();
    for (i, t) in STATIONS.into_iter().enumerate() {
        let thumb = Vector3::new(-0.028, -0.007, -0.014) + dir * (0.044 * t);
        let palm = Vector3::new(-0.03, -0.003, -0.022 - 0.06 * t);
        let r = thumb - palm;
        let across = r.normalize();
        let up = across.cross(axis).normalize();
        let collapsed = i == 0 || i == STATIONS.len() - 1;
        let thick = if collapsed {
            1e-5
        } else {
            0.0085 * (1.0 - 0.55 * t)
        };
        let width = if collapsed {
            1e-5
        } else {
            (r.length() * 0.5 + 0.005) * (1.0 - 0.3 * t * t)
        };
        for k in 0..SIDES {
            let a = (k as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU;
            let q = (thumb + palm) * 0.5 + across * a.cos() * width + up * a.sin() * thick;
            let underside = up.y * a.sin() < 0.0;
            vertices.push(Vertex::with_color(
                q.to_array(),
                [0.0; 3],
                source_color(
                    if underside { FINGER_PAD } else { FINGER_TOP },
                    if underside { 0.85 } else { 0.92 },
                ),
            ));
        }
    }
    let first = indices.len();
    for ring in 0..STATIONS.len() - 1 {
        for k in 0..SIDES {
            let a = (start + ring * SIDES + k) as u16;
            let b = (start + ring * SIDES + (k + 1) % SIDES) as u16;
            let c = a + SIDES as u16;
            let d = b + SIDES as u16;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let volume: f32 = indices[first..]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|i| Vector3::from_array(vertices[i as usize].position));
            a.dot(b.cross(c))
        })
        .sum();
    if volume < 0.0 {
        for tri in indices[first..].as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
}

/// Source EC()/Vv() glove guard, three bars, seam and heel pad in the palm frame.
/// Wrist tabs are built with the bent cuff instead.
fn source_glove_details() -> (Vec<Vertex>, Vec<u16>) {
    const UV: [f32; 7] = [-1.0, -0.9, -0.5, 0.0, 0.5, 0.9, 1.0];
    let cm = |value: f32| -> f32 {
        if value.abs() > 0.95 {
            -1.0
        } else if value.abs() > 0.8 {
            0.82
        } else {
            1.0
        }
    };
    let d = |x: f32| -0.0975 + 0.0125 * ((x + 0.008) / 0.04).powi(2);
    let ov = |x: f32| d(x) + 0.006;
    let hv = |t: f32| 0.029 + 0.014 * smooth_source(0.05, 0.85, t);
    let up = |t: f32| 0.0185 - 0.0065 * smooth_source(0.1, 1.0, t);
    let down = |t: f32| {
        0.0185 + 0.003 * (std::f32::consts::PI * (t * 1.6).clamp(0.0, 1.0)).sin()
            - 0.0055 * smooth_source(0.3, 1.0, t)
    };
    let kv = |x: f32, z: f32| {
        let t = ((0.006 - z) / (0.006 - ov(x))).clamp(0.0, 1.0);
        let n = (x / hv(t)).abs().min(0.999);
        up(t) * (1.0 - n.powf(2.5)).powf(0.4)
    };
    let wc = |x: f32, z: f32| {
        let t = ((0.006 - z) / (0.006 - ov(x))).clamp(0.0, 1.0);
        let n = (x / hv(t)).abs().min(0.999);
        down(t)
            * (1.0 - n.powf(2.5)).powf(0.4)
            * (1.0 + 0.14 * (x / hv(t)).max(0.0) * (std::f32::consts::PI * t).sin())
    };
    let knuckle_weight = |x: f32, v: f32| {
        let mut weight = 0.0_f32;
        for (index, base) in [-0.031_f32, -0.0105, 0.0105, 0.03].into_iter().enumerate() {
            let offset = (x - base) / 0.0058;
            weight += if index == 3 { 0.8 } else { 1.0 } * (-offset * offset).exp();
        }
        weight.min(1.0) * (1.0 - 0.55 * v * v)
    };
    let panel_edge = |u: f32, v: f32| {
        let factor = cm(u).min(cm(v));
        if factor < 0.0 {
            0.5
        } else if factor < 1.0 {
            0.8
        } else {
            1.0
        }
    };
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    // Browser I_() grid index order: h,f,p ; f,d,p. For top-facing
    // panels, increasing column X and decreasing row Z points upward.
    let mut add_grid = |u: &[f32],
                        v: &[f32],
                        position: &mut dyn FnMut(f32, f32) -> Vector3,
                        color: &mut dyn FnMut(f32, f32) -> [f32; 3],
                        down_facing: bool| {
        let offset = vertices.len();
        for &row in v {
            for &column in u {
                let p = position(column, row);
                vertices.push(Vertex::with_color(
                    p.to_array(),
                    if down_facing {
                        [0.0, -1.0, 0.0]
                    } else {
                        [0.0, 1.0, 0.0]
                    },
                    color(column, row),
                ));
            }
        }
        for row in 0..v.len() - 1 {
            for col in 0..u.len() - 1 {
                let h = (offset + row * u.len() + col) as u16;
                let f = h + 1;
                let next = h + u.len() as u16;
                let diagonal = next + 1;
                indices.extend_from_slice(&[h, f, next, f, diagonal, next]);
            }
        }
    };
    // Browser Vv() guard: 31 x 7 samples shaped by finger knuckle spread.
    let guard_u = (0..=30).map(|i| -1.0 + i as f32 / 15.0).collect::<Vec<_>>();
    add_grid(
        &guard_u,
        &UV,
        &mut |u, v| {
            let x = -0.0005 + u * 0.0405;
            let z = d(x) + 0.0045 - v * 0.011;
            let knuckle = knuckle_weight(x, v);
            let factor = cm(u).min(cm(v));
            let height = kv(x, z)
                + if factor < 0.0 {
                    if v > 0.95 { -0.008 } else { -0.003 }
                } else {
                    (0.0016 + 0.006 * knuckle) * factor
                };
            Vector3::new(x, height, z)
        },
        &mut |u, v| {
            let x = -0.0005 + u * 0.0405;
            source_color(
                GUARD,
                if cm(u).min(cm(v)) < 0.0 {
                    0.6
                } else {
                    0.85 + 1.3 * knuckle_weight(x, v)
                },
            )
        },
        false,
    );
    let mut lf = |center_x: f32,
                  center_z: f32,
                  dx: f32,
                  dz: f32,
                  relief: f32,
                  lower: bool,
                  rows: &[f32],
                  is_heel: bool,
                  color: &mut dyn FnMut(f32, f32) -> [f32; 3]| {
        add_grid(
            &UV,
            rows,
            &mut |u, v| {
                let x = center_x + u * dx;
                let z = center_z + (if lower { v } else { -v }) * dz;
                let factor = cm(u).min(cm(v));
                let base = if is_heel {
                    wc(x, z)
                } else if lower {
                    0.022
                } else {
                    kv(x, z)
                };
                let protrusion = base
                    + if factor < 0.0 {
                        -0.0022
                    } else {
                        relief * factor
                    };
                Vector3::new(x, if lower { -protrusion } else { protrusion }, z)
            },
            color,
            lower,
        );
    };
    let mut bar_color = |u, v| source_color(BAR, panel_edge(u, v));
    for d in 0..3 {
        lf(
            0.001,
            -0.034 - d as f32 * 0.015,
            0.023 + d as f32 * 0.0025,
            0.0052,
            0.0019,
            false,
            &UV,
            false,
            &mut bar_color,
        );
    }
    let mut seam_color = |u, v| source_color(STITCH, 0.8 * panel_edge(u, v));
    lf(
        0.0,
        -0.0225,
        0.027,
        0.0013,
        0.0009,
        false,
        &[-0.9, 0.0, 0.9],
        false,
        &mut seam_color,
    );
    let mut heel_color = |u, v| source_color(BAR, panel_edge(u, v));
    lf(
        0.013,
        -0.03,
        0.0135,
        0.017,
        0.0017,
        true,
        &UV,
        true,
        &mut heel_color,
    );
    recalculate_normals(&mut vertices, &indices);
    (vertices, indices)
}

#[cfg(test)]
mod source_geometry_tests {
    use engine::math::Matrix4x4;

    use super::*;
    #[test]
    fn sky_noise_matches_the_browser_texture_shape_and_is_deterministic() {
        let a = source_sky_noise();
        let b = source_sky_noise();
        assert_eq!((a.width, a.height), (256, 256));
        assert_eq!(a.pixels, b.pixels);
        let pixels = a.pixels.as_chunks::<4>().0;
        assert!(pixels.iter().all(|pixel| pixel[3] == 255));
        assert!(
            pixels
                .iter()
                .map(|pixel| pixel[0])
                .collect::<std::collections::HashSet<_>>()
                .len()
                > 240
        );
    }

    #[test]
    fn each_custom_fpp_mesh_has_two_flat_outward_facing_end_surfaces() {
        for (vertices, indices, sides, start_normal, end_normal) in [
            (
                skinned_finger().0,
                skinned_finger().1,
                16,
                Vector3::NEG_Y,
                Vector3::Y,
            ),
            (
                glove_palm().0,
                glove_palm().1,
                24,
                Vector3::Z,
                Vector3::NEG_Z,
            ),
            (sleeve().0, sleeve().1, 28, Vector3::NEG_Z, Vector3::Z),
        ] {
            let start_center = vertices.len() - 2 * (sides + 1);
            let end_center = vertices.len() - (sides + 1);
            for (index, normal) in [(start_center, start_normal), (end_center, end_normal)] {
                assert_eq!(Vector3::from_array(vertices[index].normal), normal);
            }
            let cap_faces = &indices[indices.len() - 2 * sides * 3..];
            assert_eq!(cap_faces.len(), 2 * sides * 3);
            for (i, normal) in [(0, start_normal), (1, end_normal)] {
                let triangle = &cap_faces[i * sides * 3..i * sides * 3 + 3];
                let from = Vector3::from_array(vertices[triangle[0] as usize].position);
                let to = Vector3::from_array(vertices[triangle[1] as usize].position);
                let next = Vector3::from_array(vertices[triangle[2] as usize].position);
                assert!((to - from).cross(next - from).dot(normal) > 0.0);
            }
        }
    }

    #[test]
    fn source_skinned_finger_is_one_closed_16_angular_three_bone_tube() {
        let (vertices, indices) = skinned_finger();
        assert_eq!(vertices.len(), 25 * 17 + 2 * 17);
        assert_eq!(indices.len(), 24 * 16 * 6 + 2 * 16 * 3);
        assert!(
            indices
                .iter()
                .all(|&index| usize::from(index) < vertices.len())
        );
        for (ring, position) in [(0, 0.0_f32), (8, 1.0), (16, 2.0), (24, 3.0)] {
            let begin = vertices[ring * 17];
            let end = vertices[ring * 17 + 16];
            assert_eq!(begin.position[1], position);
            assert!((end.position[0] - begin.position[0]).abs() < 1e-5);
            assert!((end.position[2] - begin.position[2]).abs() < 1e-5);
        }
        assert!(vertices.iter().all(|v| {
            v.position.iter().all(|axis| axis.is_finite())
                && v.normal.iter().all(|axis| axis.is_finite())
                && v.color.iter().all(|axis| axis.is_finite() && *axis >= 0.0)
        }));
    }

    #[test]
    fn source_glove_palm_uses_twelve_smooth_cross_sections_not_a_sphere() {
        let (vertices, indices) = glove_palm();
        assert_eq!(vertices.len(), 12 * 25 + 2 * 25);
        assert_eq!(indices.len(), 11 * 24 * 6 + 2 * 24 * 3);
        assert!(indices.iter().all(|&i| usize::from(i) < vertices.len()));
        assert!(vertices.iter().all(|v| {
            v.position.iter().all(|x| x.is_finite())
                && v.normal.iter().all(|x| x.is_finite())
                && v.color.iter().all(|x| x.is_finite() && *x >= 0.0)
        }));
        let forward = vertices[0].position[2];
        let back = vertices[8 * 25].position[2];
        assert!(
            forward > back + 0.06,
            "palm body must taper toward the wrist"
        );
        let widest = vertices
            .iter()
            .map(|v| v.position[0].abs())
            .fold(0.0_f32, f32::max);
        assert!(widest > 0.037 && widest < 0.050);
    }

    #[test]
    fn wrist_mesh_starts_at_palm_and_curves_into_both_forearms() {
        use Vector3;

        use crate::weapon::pac9_forearm::bend_wrist;
        let (palm, _) = glove_palm();
        assert!(
            palm[..25]
                .iter()
                .all(|v| (v.position[2] - 0.006).abs() < 1e-6),
            "palm must not be translated into the cuff or sleeve"
        );
        for left in [false, true] {
            let (cuff, indices) = fpp_cuff(left);
            assert!(indices.iter().all(|&i| usize::from(i) < cuff.len()));
            for k in 0..24 {
                let a = (k as f32 + 0.5) / 24.0 * std::f32::consts::TAU;
                let pow = |v: f32| v.signum() * v.abs().powf(0.8);
                let start = Vector3::new(
                    (0.0296 - 0.0015) * pow(a.cos()),
                    (if a.sin() >= 0.0 {
                        0.0185 - 0.0015
                    } else {
                        0.0204 - 0.0015
                    }) * pow(a.sin()),
                    -0.0085,
                );
                assert!(Vector3::from_array(cuff[k].position).abs_diff_eq(start, 1e-6));
                let rear = Vector3::new(
                    (0.0296 - 0.004) * pow(a.cos()),
                    (if a.sin() >= 0.0 {
                        0.0185 - 0.004
                    } else {
                        0.0204 - 0.004
                    }) * pow(a.sin()),
                    0.058,
                );
                assert!(
                    Vector3::from_array(cuff[12 * 24 + k].position)
                        .abs_diff_eq(bend_wrist(rear, left), 1e-6)
                );
            }
            assert!(
                cuff.iter()
                    .all(|v| Vector3::from_array(v.normal).is_normalized())
            );
        }
        let (right, _) = fpp_cuff(false);
        let (left, _) = fpp_cuff(true);
        assert_eq!(right[0].position, left[0].position);
        assert_ne!(right[12 * 24].position, left[12 * 24].position);
    }

    #[test]
    fn source_glove_has_separate_cuff_and_both_curved_wrist_tabs() {
        let (cuff, cuff_faces) = fpp_cuff(false);
        assert_eq!(cuff.len(), 13 * 24 + 2 * 49 + 7 * 12);
        assert_eq!(cuff_faces.len(), 12 * 24 * 6 + 2 * 6 * 6 * 6 + 6 * 12 * 6);
        let (tabs, tab_faces) = source_glove_details();
        // Vv() guard 31x7; 3 bars 7x7; seam 7x3;
        // heelPad, strapTab, pullTab each 7x7.
        assert_eq!(tabs.len(), 31 * 7 + 3 * 49 + 21 + 49);
        assert_eq!(
            tab_faces.len(),
            30 * 6 * 6 + 3 * 6 * 6 * 6 + 6 * 2 * 6 + 6 * 6 * 6
        );
        assert!(tabs.iter().any(|v| v.position[2] < -0.018));
        assert!(cuff.iter().any(|v| v.position[2] > 0.017));
    }
    #[test]
    fn source_support_forearm_projects_inside_the_first_person_camera() {
        let camera = crate::actors::player::Player::new().camera();
        let weapon = crate::weapon::Weapon::new();
        let mut scene = engine::world::scene::Scene::default();
        weapon.draw(&mut scene, camera, 0.0, false);
        let view_camera = engine::world::scene::Camera {
            fov: 54.0,
            ..camera
        };
        let projection = view_camera.view_projection_clipped(1000.0 / 450.0, 0.01, 10.0);
        let (vertices, _) = sleeve();
        let sleeves = &scene.instances[engine::world::scene::Primitive::CustomA.index()];
        assert_eq!(sleeves.len(), 2);
        for (side, instance) in sleeves.iter().enumerate() {
            let transform = Matrix4x4::from_cols_array_2d(&instance.model);
            let mut in_view = 0_usize;
            let mut in_front = 0_usize;
            let mut w_min = f32::INFINITY;
            let mut w_max = f32::NEG_INFINITY;
            let mut x_min = f32::INFINITY;
            let mut x_max = f32::NEG_INFINITY;
            let mut y_min = f32::INFINITY;
            let mut y_max = f32::NEG_INFINITY;
            for vertex in &vertices {
                let clip =
                    projection * transform * Vector3::from_array(vertex.position).extend(1.0);
                w_min = w_min.min(clip.w);
                w_max = w_max.max(clip.w);
                if clip.w > 0.01 {
                    in_front += 1;
                    let x = clip.x / clip.w;
                    let y = clip.y / clip.w;
                    x_min = x_min.min(x);
                    x_max = x_max.max(x);
                    y_min = y_min.min(y);
                    y_max = y_max.max(y);
                    if x.abs() < 1.0 && y.abs() < 1.0 && clip.z >= 0.0 && clip.z <= clip.w {
                        in_view += 1;
                    }
                }
            }
            let palm = &scene.instances[engine::world::scene::Primitive::CustomB.index()][side];
            let palm_world = Matrix4x4::from_cols_array_2d(&palm.model).w_axis;
            let palm_clip = projection * palm_world;
            let palm_ndc = palm_clip.truncate() / palm_clip.w;
            if side == 0 {
                // The trigger-hand sleeve sits behind the camera at rest,
                // just as its palm is offscreen; the SUPPORT forearm must
                // remain visible next to the receiver at the source idle pose.
                continue;
            }
            assert!(
                in_view >= 30,
                "source side {side} sleeve invisible: in_view={in_view} in_front={in_front} w={w_min:.3}..{w_max:.3}; sleeve origin={:?}; palm camera w={:.3} ndc={:?}; visible x={x_min:.2}..{x_max:.2} y={y_min:.2}..{y_max:.2}",
                transform.w_axis,
                palm_clip.w,
                palm_ndc
            );
        }
    }

    #[test]
    fn continuous_sleeve_has_indexed_manifold_profile_and_finite_normals() {
        let (vertices, indices) = sleeve();
        let sample = &vertices[(source_sleeve_stations().len() / 2) * SLEEVE_ANGLES];
        let position = Vector3::from_array(sample.position);
        let normal = Vector3::from_array(sample.normal);
        let radial = Vector3::new(position.x, position.y, 0.0).normalize();
        assert!(
            normal.dot(radial) > 0.6,
            "sleeve outward normal points into the cloth"
        );
        let rings = source_sleeve_stations().len();
        assert_eq!(source_sleeve_angles().len(), 28);
        assert_eq!(vertices.len(), rings * 28 + 2 * 29);
        assert_eq!(indices.len(), (rings - 1) * 28 * 6 + 2 * 28 * 3);
        assert!(indices.iter().all(|&i| usize::from(i) < vertices.len()));
        for vertex in &vertices {
            assert!(vertex.position.iter().all(|x| x.is_finite()));
            assert!(vertex.color.iter().all(|x| x.is_finite() && *x >= 0.0));
            let length = vertex.normal.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 1e-5);
        }
        assert_eq!(indices[27 * 6..28 * 6], [27, 0, 55, 0, 28, 55]);
        let near = vertices[0].position[0];
        let far = vertices[(rings - 1) * 28].position[0];
        assert!(near > 0.027 && near < 0.037);
        assert!(far > near + 0.006);
    }

    #[test]
    fn pac9_fpp_meshes_carry_the_source_vertex_color_palettes() {
        let finger = skinned_finger().0;
        let palm = glove_palm().0;
        let sleeve = sleeve().0;
        let cuff = fpp_cuff(false).0;
        let details = source_glove_details().0;

        assert_eq!(finger[1].color, source_color(FINGER_TOP, 0.62));
        assert!(palm.iter().any(|vertex| vertex.color == FINGER_TOP));
        assert!(
            palm.iter()
                .any(|vertex| vertex.color == source_color(STITCH, 0.75))
        );
        assert_eq!(sleeve[0].color, source_color(SLEEVE_BASE, 0.4));
        assert_eq!(cuff[0].color, source_color(CUFF_DARK, 0.6));
        assert!(
            cuff.iter()
                .any(|vertex| vertex.color[0] > 20.0 && vertex.color[1] > 15.0),
            "authored strap/stitch vertex colors must survive mesh construction"
        );

        for vertices in [&finger, &palm, &sleeve, &cuff, &details] {
            assert!(vertices.iter().all(|vertex| {
                vertex
                    .color
                    .iter()
                    .all(|channel| channel.is_finite() && *channel >= 0.0)
            }));
        }
    }

    #[test]
    fn source_flashlight_muzzle_rail_and_plain_cable_reach_gpu_meshes() {
        let assets = shared_for_quality(GraphicQuality::Low);
        let phosphate_slot = engine::world::scene::Primitive::CustomS.index() - 3;
        let matte_slot = engine::world::scene::Primitive::CustomT.index() - 3;
        let phosphate = assets.custom_meshes[phosphate_slot]
            .as_ref()
            .expect("source PAC-9 metal attachments slot");
        let matte = assets.custom_meshes[matte_slot]
            .as_ref()
            .expect("source PAC-9 separate matte cable slot");
        assert_eq!(matte_slot, 19);
        assert!(
            phosphate.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.382).abs() < 1e-5
                    && ((vertex.position[0] + 0.0267).powi(2)
                        + (vertex.position[1] - 0.0267).powi(2))
                    .sqrt()
                        > 0.013
                    && ((vertex.position[0] + 0.0267).powi(2)
                        + (vertex.position[1] - 0.0267).powi(2))
                    .sqrt()
                        < 0.015
            }),
            "source left muzzle flashlight must be in GPU CustomS"
        );
        assert!(
            matte.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.214).abs() < 0.036
                    && vertex.position[1] > 0.042
                    && vertex.color[0] > 0.020
                    && vertex.color[0] < 0.024
            }),
            "source front rail matte gasket must be in GPU CustomT"
        );
        assert!(
            matte.vertices.iter().any(|vertex| {
                (vertex.position[2] + 0.280).abs() < 0.005 && vertex.position[0] < -0.020
            }),
            "left muzzle cable must keep its retaining clip"
        );
        for mesh in [phosphate, matte] {
            assert!(
                mesh.indices
                    .iter()
                    .all(|&index| usize::from(index) < mesh.vertices.len())
            );
        }
    }

    #[test]
    fn source_trigger_guard_is_registered_in_custom_slot_s() {
        let assets = shared_for_quality(GraphicQuality::Low);
        let expected = crate::weapon::pac9_hardware::trigger_guard();
        let slot = engine::world::scene::Primitive::CustomS.index() - 3;
        assert_eq!(
            assets.custom_meshes.len(),
            engine::world::scene::Primitive::CUSTOM_COUNT
        );
        let actual = assets.custom_meshes[slot]
            .as_ref()
            .expect("source trigger guard GPU mesh slot");
        assert!(actual.vertices.len() > expected.vertices.len());
        assert!(actual.indices.len() > expected.indices.len());
        assert_eq!(
            &actual.indices[..expected.indices.len()],
            expected.indices.as_slice(),
            "the original source trigger-guard topology must remain the first submesh"
        );
        assert!(
            actual.vertices[..expected.vertices.len()]
                .iter()
                .zip(&expected.vertices)
                .all(|(a, b)| a.position == b.position
                    && a.normal == b.normal
                    && a.color == b.color),
            "phosphate hardware must extend, not replace, the source trigger guard"
        );
        assert!(
            actual
                .indices
                .iter()
                .all(|&index| usize::from(index) < actual.vertices.len())
        );
    }
}
