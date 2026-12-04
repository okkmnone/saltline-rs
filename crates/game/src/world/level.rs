//! Saltline Terminal: procedural port geometry authored as reusable engine primitives.
use engine::{
    assets::pcg::{Quality, generate},
    math::{Matrix4x4, Quaternion, Vector3},
    world::{
        objects::Collider,
        physics::{Aabb, CollisionWorld},
        scene::{Color, Primitive, Scene, Surface},
    },
};
use std::sync::Arc;

pub const RELAY_POSITIONS: [Vector3; 3] = [
    Vector3::new(1.5, 0.0, 7.5),
    Vector3::new(-2.0, 0.0, -19.5),
    Vector3::new(23.0, 0.0, 0.0),
];
pub const EXTRACTION: Vector3 = Vector3::new(30.0, 0.0, 20.0);
pub const START: Vector3 = Vector3::new(-32.0, 0.0, 6.0);
/// The original playable yard has one forklift at (-8.6, 4.5). The second
/// native-only forklift at (21.2, 14.4) had no source counterpart.
pub const FORKLIFT_POSITIONS: [Vector3; 1] = [Vector3::new(-8.6, 0.0, 4.5)];
/// Browser Eb() instantiates the primary z1() gantry at the quay, x=23.5,
/// z=0. The +66m z offset belongs only to the separate distant-port copy.
pub const CRANE_SITES: [(Vector3, f32); 1] = [(Vector3::new(23.5, 0.0, 0.0), 1.0)];

const ASPHALT: Color = Color::rgb(0.125, 0.125, 0.130);
const STEEL: Color = Color::rgb(0.30, 0.345, 0.375);
const DARK: Color = Color::rgb(0.11, 0.15, 0.17);
const WHITE: Color = Color::rgb(0.72, 0.73, 0.69);
const YELLOW: Color = Color::rgb(0.94, 0.56, 0.14);

pub struct Level {
    pub geometry: Scene,
    pub backdrop: Arc<Scene>,
    pub boat: Arc<Scene>,
    pub collision: CollisionWorld,
    pub spawns: Vec<(Vector3, bool)>,
    pub cargo_visuals: Vec<CargoVisual>,
    metal_footprints: Vec<[f32; 4]>,
    pcg_quality: Quality,
}
/// Renderable cargo prefab and transform, separate from the static physics world.
pub struct CargoVisual {
    pub origin: Vector3,
    pub geometry: Arc<Scene>,
    pub collider: Collider,
    pub detail_parts: usize,
}

#[derive(Clone, Copy)]
struct ContainerLayer {
    length: f32,
    height: f32,
    tone: u32,
    doors: f32,
    reefer: bool,
    flip: bool,
    dx: f32,
}
const fn c20(tone: u32) -> ContainerLayer {
    ContainerLayer {
        length: 6.06,
        height: 2.59,
        tone,
        doors: 0.0,
        reefer: false,
        flip: false,
        dx: 0.0,
    }
}
const fn c20_options(tone: u32, doors: f32, reefer: bool, flip: bool, dx: f32) -> ContainerLayer {
    ContainerLayer {
        length: 6.06,
        height: 2.59,
        tone,
        doors,
        reefer,
        flip,
        dx,
    }
}
const fn c40(tone: u32) -> ContainerLayer {
    ContainerLayer {
        length: 12.19,
        height: 2.59,
        tone,
        doors: 0.0,
        reefer: false,
        flip: false,
        dx: 0.0,
    }
}
const fn hc(tone: u32) -> ContainerLayer {
    ContainerLayer {
        length: 12.19,
        height: 2.90,
        tone,
        doors: 0.0,
        reefer: false,
        flip: false,
        dx: 0.0,
    }
}
#[derive(Clone, Copy)]
struct ContainerStack {
    x: f32,
    z: f32,
    yaw: f32,
    jitter: f32,
    layers: &'static [ContainerLayer],
}
const fn stack(
    x: f32,
    z: f32,
    yaw: f32,
    jitter: f32,
    layers: &'static [ContainerLayer],
) -> ContainerStack {
    ContainerStack {
        x,
        z,
        yaw,
        jitter,
        layers,
    }
}

// Direct port of browser hR()/cb() container placements. Each story keeps
// its own ISO length, paint, reefer state, door angle and authored offset.
const SOURCE_CONTAINER_STACKS: [ContainerStack; 26] = [
    stack(
        -19.45,
        -5.12,
        0.0,
        1.0,
        &[c20(0x2c5a44), c20(0x5a6068), c20(0xb3521a)],
    ),
    stack(
        -13.30,
        -5.12,
        0.0,
        1.0,
        &[c20_options(0xb9bbb6, 0.0, true, true, 0.0)],
    ),
    stack(
        3.70,
        -5.12,
        0.0,
        1.0,
        &[c20_options(0x1f3f66, 0.8, false, true, 0.0), c20(0xb9bbb6)],
    ),
    stack(13.53, -5.12, 0.0, 1.0, &[c20(0x1f5d63), c20(0x5a6068)]),
    stack(-19.45, 2.08, 0.0, 1.0, &[c20(0x1f3f66)]),
    stack(-13.35, 2.08, 0.0, 1.0, &[c20(0x7d2219)]),
    stack(
        0.8,
        2.08,
        0.0,
        1.0,
        &[
            c40(0xb3521a),
            c40(0x1f5d63),
            c20_options(0x1f3f66, 0.0, false, false, 3.0),
        ],
    ),
    stack(12.3, 2.08, 0.0, 1.0, &[c20(0x7d2219), c20(0xb98a1c)]),
    stack(-21.1, 9.92, 0.0, 0.3, &[c20(0xb98a1c)]),
    stack(
        -13.6,
        9.92,
        0.0,
        0.3,
        &[c20(0x2c5a44), c20(0x1f3f66), c20(0xb3521a)],
    ),
    stack(
        -21.6,
        12.42,
        0.0,
        0.3,
        &[c20(0x7d2219), c20(0xb9bbb6), c20(0x1f5d63)],
    ),
    stack(
        -15.4,
        12.42,
        0.0,
        0.3,
        &[c20_options(0x5a6068, 0.6, false, false, 0.0)],
    ),
    stack(4.43, 12.42, 0.0, 0.0, &[c20(0x1f3f66)]),
    stack(13.53, 12.42, 0.0, 0.0, &[c20(0x2c5a44)]),
    stack(-16.4, 20.12, 0.0, 1.0, &[c40(0x5a6068), c40(0x2c5a44)]),
    stack(-2.25, 20.12, 0.0, 1.0, &[c20(0x7d2219)]),
    stack(3.85, 20.12, 0.0, 1.0, &[c20(0xb9bbb6), c20(0x1f3f66)]),
    stack(
        13.53,
        20.12,
        0.0,
        1.0,
        &[c20(0xb3521a), c20(0x1f5d63), c20(0x7d2219)],
    ),
    stack(
        -16.4,
        22.62,
        0.0,
        1.0,
        &[hc(0x1f5d63), c40(0xb98a1c), c40(0x1f3f66)],
    ),
    stack(0.8, 22.62, 0.0, 1.0, &[c40(0x2c5a44), hc(0xb3521a)]),
    stack(
        13.53,
        22.62,
        0.0,
        1.0,
        &[c20_options(0x5a6068, 0.4, false, false, 0.0)],
    ),
    stack(
        -22.6,
        -19.2,
        std::f32::consts::FRAC_PI_2,
        1.0,
        &[c40(0x7d2219), c40(0xb9bbb6)],
    ),
    stack(
        -30.2,
        -18.4,
        0.35,
        0.0,
        &[c20_options(0xb98a1c, 0.5, false, false, 0.0)],
    ),
    stack(-31.2, 24.7, 0.0, 1.0, &[c40(0x1f5d63), c40(0xb3521a)]),
    stack(
        23.2,
        -28.6,
        0.0,
        1.0,
        &[
            c20_options(0xb9bbb6, 0.0, true, false, 0.0),
            c20_options(0xb9bbb6, 0.0, true, false, 0.0),
        ],
    ),
    stack(
        23.0,
        -25.95,
        0.0,
        1.0,
        &[c20_options(0x5a6068, 0.0, true, false, 0.0)],
    ),
];

fn container_pose(
    stack: ContainerStack,
    layer: ContainerLayer,
    row: usize,
    random: &mut super::source_random::SourceRandom,
) -> (Vector3, f32, u32) {
    let variation = f64::from(stack.jitter);
    let (x, z, yaw_scale) = if row == 0 {
        (0.0, 0.0, 1.0)
    } else {
        (random.range(-0.05, 0.05), random.range(-0.04, 0.04), 0.6)
    };
    let yaw = f64::from(stack.yaw)
        + random.range(-1.0, 1.0) * 0.022 * variation * yaw_scale
        + if layer.flip {
            std::f64::consts::PI
        } else {
            0.0
        };
    let seed = random.range(1.0, 99_999.0).floor() as u32;
    let _wear = random.range(0.2, 0.85);
    let offset = Vector3::new(
        layer.dx + (x * variation) as f32,
        0.0,
        (z * variation) as f32,
    );
    (offset, yaw as f32, seed)
}

impl Level {
    pub fn new() -> Self {
        Self::with_graphic_quality(engine::GraphicQuality::High)
    }

    pub fn with_graphic_quality(graphics: engine::GraphicQuality) -> Self {
        let detail = super::SOURCE_GEOMETRY_QUALITY;
        let mut level = Self {
            geometry: Scene::default(),
            backdrop: Arc::default(),
            boat: Arc::default(),
            collision: CollisionWorld::default(),
            spawns: Vec::new(),
            cargo_visuals: Vec::new(),
            metal_footprints: Vec::new(),
            pcg_quality: detail,
        };
        level.geometry.visual_assets = Some(super::visuals::shared_for_quality(graphics));
        level.terrain();
        let scatter = generate(&crate::world::pcg::YardDetails, 4207, detail);
        scatter.instance(&mut level.geometry, Matrix4x4::IDENTITY);
        level.fence();
        level.containers();
        level.warehouse();
        level.quay();
        level.props();
        // Browser Mb(): far cargo port, off-map gantries and harbor skyline.
        // These are visual-only and never enter the playable collision map.
        let mut backdrop = Scene::default();
        generate(&super::distant_port::DistantHarbor, 90417, detail)
            .instance(&mut backdrop, Matrix4x4::IDENTITY);
        level.backdrop = Arc::new(backdrop);
        level.spawn_points();
        level
    }

    /// Browser level uses 2D container footprints to distinguish metallic
    /// walking surfaces from the default concrete terminal floor.
    pub fn is_metal_footing(&self, x: f32, z: f32) -> bool {
        x.is_finite()
            && z.is_finite()
            && self
                .metal_footprints
                .iter()
                .any(|bounds| x >= bounds[0] && x <= bounds[2] && z >= bounds[1] && z <= bounds[3])
    }

    fn decorative(&mut self, center: Vector3, size: Vector3, color: Color) {
        self.geometry.cuboid(center, size, color);
    }
    fn material_decorative(
        &mut self,
        center: Vector3,
        size: Vector3,
        color: Color,
        surface: Surface,
    ) {
        self.geometry.material_box(center, size, color, surface);
    }
    fn material_solid(&mut self, center: Vector3, size: Vector3, color: Color, surface: Surface) {
        self.geometry.material_box(center, size, color, surface);
        self.collision.add_surface(center, size, surface);
    }
    fn contact_shadow(&mut self, center: Vector3, span: Vector3) {
        self.geometry.add_surface(
            Primitive::Sphere,
            Vector3::new(center.x + 0.14, 0.012, center.z + 0.17),
            Vector3::new(span.x, 0.013, span.z),
            Quaternion::IDENTITY,
            Color::rgb(0.065, 0.073, 0.080),
            Surface::ASPHALT,
        );
    }
    fn terrain(&mut self) {
        self.geometry.add_surface(
            Primitive::CustomK,
            Vector3::ZERO,
            Vector3::ONE,
            Quaternion::IDENTITY,
            ASPHALT,
            crate::world::wetness::WET_APRON_SURFACE,
        );
        self.collision.ray_surfaces.push(Aabb {
            min: super::terrain_mesh::MIN - Vector3::Y * 0.01,
            max: super::terrain_mesh::MAX,
            surface: crate::world::wetness::WET_APRON_SURFACE,
        });
        // A static, camera-visible sea extends beyond the eastern quay in
        // both render profiles. Animated waves and water reflection passes
        // are intentionally deferred; the sea cannot alter playable collision.
        let sea_center = Vector3::new(95.0, -1.72, -25.0);
        let sea_size = Vector3::new(132.0, 0.06, 240.0);
        self.material_decorative(
            sea_center,
            sea_size,
            Color::rgb(0.034, 0.081, 0.099),
            Surface::WATER,
        );
        self.collision.ray_surfaces.push(Aabb {
            surface: Surface::WATER,
            ..Aabb::center_size(sea_center, sea_size)
        });
        // Authored source painted lane lines and pedestrian striping are
        // emitted by YardDetails, not duplicated by terrain primitives.
    }
    fn fence(&mut self) {
        use super::perimeter_pcg::{FENCE_RUNS, fence_panel};
        use Quaternion;
        let ordinary = fence_panel(false);
        let end = fence_panel(true);
        for (a, b) in FENCE_RUNS {
            let start = Vector3::new(a[0], 0.0, a[1]);
            let finish = Vector3::new(b[0], 0.0, b[1]);
            let delta = finish - start;
            let count = (delta.length() / 3.35).round().max(1.0) as usize;
            let scale = delta.length() / (count as f32 * 3.0);
            let rotation = if delta.x.abs() > delta.z.abs() {
                Quaternion::IDENTITY
            } else {
                Quaternion::from_rotation_y(-std::f32::consts::FRAC_PI_2)
            };
            for i in 0..count {
                let center = start + delta * ((i as f32 + 0.5) / count as f32);
                let panel = if i + 1 == count { &end } else { &ordinary };
                panel.instance(
                    &mut self.geometry,
                    Matrix4x4::from_scale_rotation_translation(
                        Vector3::new(scale, 1.0, 1.0),
                        rotation,
                        center,
                    ),
                );
            }
            let size = delta.abs() + Vector3::new(0.10, 2.4, 0.10);
            self.collision.add_surface(
                (start + finish) * 0.5 + Vector3::Y * 1.2,
                size,
                Surface::STEEL,
            );
        }
        // Source sliding gate is offset from the opening on the north side.
        let gate_center = Vector3::new(-37.72, 0.0, 11.3);
        for offset in [-1.5, 1.5] {
            end.instance(
                &mut self.geometry,
                Matrix4x4::from_rotation_translation(
                    Quaternion::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                    gate_center + Vector3::Z * offset,
                ),
            );
        }
    }

    fn containers(&mut self) {
        let mut random = super::source_random::SourceRandom::new(4207);
        let mut random = super::source_random::SourceRandom::new(random.next_bits());
        for stack in SOURCE_CONTAINER_STACKS.iter().copied() {
            let origin = Vector3::new(stack.x, 0.0, stack.z);
            let original = std::mem::take(&mut self.geometry);
            let first_box = self.collision.boxes.len();
            let detail_parts = self.container(stack, &mut random);
            let mut shapes = self.collision.boxes.split_off(first_box);
            for bounds in &mut shapes {
                bounds.min -= origin;
                bounds.max -= origin;
            }
            let mut visual = std::mem::replace(&mut self.geometry, original);
            let inverse = Matrix4x4::from_translation(-origin);
            for instance in visual.instances.iter_mut().flatten() {
                let model = Matrix4x4::from_cols_array_2d(&instance.model);
                instance.model = (inverse * model).to_cols_array_2d();
            }
            self.cargo_visuals.push(CargoVisual {
                origin,
                geometry: Arc::new(visual),
                collider: Collider {
                    shapes,
                    ..Collider::default()
                },
                detail_parts,
            });
        }
    }

    fn container(
        &mut self,
        stack: ContainerStack,
        random: &mut super::source_random::SourceRandom,
    ) -> usize {
        let mut story_y = 0.0;
        let mut detail_parts = 0usize;
        for (level, layer) in stack.layers.iter().copied().enumerate() {
            let (offset, yaw, seed) = container_pose(stack, layer, level, random);
            let rotation = Quaternion::from_rotation_y(yaw);
            let world_origin = Vector3::new(stack.x, story_y, stack.z) + offset;
            let center = world_origin + rotation * Vector3::new(0.0, layer.height * 0.5, 0.0);
            let body = Color::srgb_hex(layer.tone);
            // Browser zA()/Uc() uses real folded steel profiles. Select the
            // exact ISO length mesh and scale only the high-cube height.
            self.geometry.add_surface(
                if layer.length < 7.0 {
                    if layer.doors > 0.03 {
                        Primitive::CustomW
                    } else {
                        Primitive::CustomU
                    }
                } else {
                    Primitive::CustomV
                },
                center,
                Vector3::new(1.0, layer.height / 2.59, 1.0),
                rotation,
                body,
                super::container_pcg::painted_shell(layer.length, layer.height, seed),
            );
            let cos = yaw.cos().abs();
            let sin = yaw.sin().abs();
            let half_x = cos * layer.length * 0.5 + sin * 1.22;
            let half_z = sin * layer.length * 0.5 + cos * 1.22;
            if layer.length < 7.0 && layer.doors > 0.03 {
                self.open_container_collision(center, rotation, layer);
            } else {
                self.collision.add_surface(
                    center,
                    Vector3::new(half_x * 2.0, layer.height, half_z * 2.0),
                    Surface::STEEL,
                );
            }
            self.metal_footprints.push([
                center.x - half_x,
                center.z - half_z,
                center.x + half_x,
                center.z + half_z,
            ]);

            let details =
                super::container_pcg::cargo_fittings(layer.length, layer.height, body, layer.doors);
            detail_parts += details.len();
            details.instance(
                &mut self.geometry,
                Matrix4x4::from_rotation_translation(rotation, world_origin),
            );

            // The source options for reefer units and partly opened doors are
            // per-container, not inherited from the stack's bottom story.
            if layer.reefer {
                let end = -layer.length * 0.5 - 0.15;
                let unit = super::container_pcg::reefer_unit(layer.height);
                unit.instance(
                    &mut self.geometry,
                    Matrix4x4::from_rotation_translation(
                        rotation,
                        center + rotation * Vector3::new(end, -layer.height * 0.5, 0.0),
                    ),
                );
                detail_parts += 4;
            }
            if layer.doors > 0.03 {
                let panel_width = 2.438 * 0.5 - 0.058 - 0.004;
                for side in [1.0_f32, -1.0] {
                    let (mut local_hinge, local_rotation) =
                        super::container_pcg::door_hinge(layer.length, side, layer.doors);
                    local_hinge.y = layer.height * 0.5 + 0.0255;
                    let door_rotation = rotation * local_rotation;
                    let hinge = world_origin + rotation * local_hinge;
                    let panel_offset = Vector3::new(0.0, 0.0, -side * panel_width * 0.5);
                    let panel_center = hinge + door_rotation * panel_offset;
                    self.add_rotated_steel(
                        panel_center,
                        Vector3::new(0.06, layer.height - 0.105, panel_width),
                        door_rotation,
                    );
                    self.geometry.add_surface(
                        Primitive::CustomX,
                        panel_center,
                        Vector3::ONE,
                        door_rotation,
                        body,
                        super::container_pcg::painted_shell(1.0, layer.height, 0),
                    );
                    detail_parts += 1;
                }
            }
            story_y += layer.height;
        }
        if self.pcg_quality != Quality::Low {
            let max_length = stack
                .layers
                .iter()
                .map(|layer| layer.length)
                .fold(0.0_f32, f32::max);
            self.contact_shadow(
                Vector3::new(stack.x, 0.0, stack.z),
                Vector3::new(max_length + 1.1, 0.0, 3.3),
            );
        }
        detail_parts
    }

    fn open_container_collision(
        &mut self,
        center: Vector3,
        rotation: Quaternion,
        layer: ContainerLayer,
    ) {
        let width = 2.438;
        let wall = 0.12;
        for sign in [-1.0, 1.0] {
            self.add_rotated_steel(
                center + rotation * Vector3::Z * (sign * (width - wall) * 0.5),
                Vector3::new(layer.length, layer.height, wall),
                rotation,
            );
            self.add_rotated_steel(
                center + Vector3::Y * (sign * (layer.height - wall) * 0.5),
                Vector3::new(layer.length, wall, width),
                rotation,
            );
        }
        self.add_rotated_steel(
            center - rotation * Vector3::X * ((layer.length - wall) * 0.5),
            Vector3::new(wall, layer.height, width),
            rotation,
        );
    }

    fn add_rotated_steel(&mut self, center: Vector3, size: Vector3, rotation: Quaternion) {
        let x = (rotation * Vector3::X).abs() * size.x;
        let z = (rotation * Vector3::Z).abs() * size.z;
        self.collision
            .add_surface(center, x + z + Vector3::Y * size.y, Surface::STEEL);
    }
    fn warehouse(&mut self) {
        for (x, z) in [(-8.5, -15.4), (2.6, -15.4), (-3.5, -23.6), (8.6, -23.6)] {
            self.geometry.add_point_light(
                Vector3::new(x, 5.75, z),
                13.0,
                Color::srgb_hex(0xff_c4_8a),
                34.0,
            );
        }
        self.material_decorative(
            Vector3::new(-2.0, -0.11, -19.5),
            Vector3::new(28.0, 0.25, 17.0),
            Color::rgb(0.36, 0.38, 0.34),
            Surface::CONCRETE,
        );
        for x in [-16.0, -11.1, -6.2, -0.8, 5.6, 12.0] {
            for z in [-28.0, -11.0] {
                self.material_solid(
                    Vector3::new(x, 3.5, z),
                    Vector3::new(0.22, 7.0, 0.29),
                    STEEL,
                    Surface::STEEL,
                );
            }
            self.decorative(
                Vector3::new(x, 7.6, -19.5),
                Vector3::new(0.23, 1.8, 0.24),
                DARK,
            );
        }
        self.warehouse_west_skin();
        for (a, b) in [(-27.8, -22.0), (-17.0, -11.2)] {
            self.material_solid(
                Vector3::new(11.9, 3.6, (a + b) * 0.5),
                Vector3::new(0.27, 7.0, b - a),
                Color::rgb(0.36, 0.42, 0.44),
                super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
            );
            for z in (0..((b - a) as usize / 2)).map(|k| a + k as f32 * 2.0) {
                self.material_decorative(
                    Vector3::new(11.9, 3.9, z),
                    Vector3::new(0.032, 2.2, 1.4),
                    Color::rgb(0.26, 0.37, 0.39),
                    Surface::STEEL,
                );
            }
        }
        self.material_solid(
            Vector3::new(-2.0, 3.5, -28.0),
            Vector3::new(28.0, 7.0, 0.27),
            STEEL,
            super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
        );
        for (a, b) in [(-16.0, -6.0), (-1.0, 12.0)] {
            self.material_solid(
                Vector3::new((a + b) * 0.5, 3.6, -11.0),
                Vector3::new(b - a, 7.0, 0.25),
                STEEL,
                super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
            );
        }
        // Source ab(): z=-28/-11 eaves at y=7, central z=-19.5 RIDGE at y=9.5.
        // X-axis rotations are easy to reverse: for z<ridge the roof must RISE
        // toward positive z, so its rotation about X is NEGATIVE. The previous
        // signs made both inner ends lower, turning the gable upside down.
        const EAVE: f32 = 7.0;
        const RIDGE: f32 = 9.5;
        const Z_RIDGE: f32 = -19.5;
        const RUN: f32 = 8.5;
        generate(&super::warehouse_pcg::WarehouseRoof, 0, self.pcg_quality)
            .instance(&mut self.geometry, Matrix4x4::IDENTITY);
        self.geometry.add_surface(
            Primitive::CustomZ,
            Vector3::ZERO,
            Vector3::ONE,
            Quaternion::IDENTITY,
            Color::rgb(0.37, 0.43, 0.44),
            super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
        );
        // Galvanized ridge cap and rain gutters follow the correct slope.
        self.material_decorative(
            Vector3::new(-2.0, RIDGE + 0.04, Z_RIDGE),
            Vector3::new(28.8, 0.09, 0.21),
            Color::rgb(0.36, 0.43, 0.47),
            Surface::STEEL,
        );
        for z in [-28.0_f32, -11.0] {
            self.material_decorative(
                Vector3::new(-2.0, EAVE - 0.12, z),
                Vector3::new(28.8, 0.10, 0.16),
                Color::rgb(0.30, 0.34, 0.36),
                Surface::STEEL,
            );
        }
        // Longitudinal sheets have raised seams over the corrugated roof.
        for x_index in 0..24 {
            let x = -15.3 + x_index as f32 * 1.16;
            for sign in [-1.0_f32, 1.0] {
                let z_outer = Z_RIDGE + sign * RUN;
                let bottom = Vector3::new(x, EAVE + 0.08, z_outer);
                let top = Vector3::new(x, RIDGE + 0.08, Z_RIDGE);
                self.geometry
                    .beam(bottom, top, 0.021, Color::rgb(0.32, 0.40, 0.43));
            }
        }
        // Upper continuous daylight windows and thin mullions, visible from
        // the front approach, replace a featureless painted box facade.
        for (x0, x1) in [(-15.55_f32, -6.30), (-0.6, 11.5)] {
            self.material_decorative(
                Vector3::new((x0 + x1) * 0.5, 5.76, -10.89),
                Vector3::new(x1 - x0, 0.72, 0.035),
                Color::rgb(0.11, 0.17, 0.20),
                Surface::OPTIC,
            );
            for k in 0..((x1 - x0) / 1.40) as usize {
                self.material_decorative(
                    Vector3::new(x0 + k as f32 * 1.40, 5.76, -10.85),
                    Vector3::new(0.038, 0.78, 0.055),
                    STEEL,
                    Surface::STEEL,
                );
            }
        }
        for x in [-14.0, -8.0, 0.0, 8.0, 11.0] {
            self.decorative(
                Vector3::new(x, 0.06, -20.0),
                Vector3::new(0.1, 0.12, 12.0),
                YELLOW,
            );
        }
        let detail = self.pcg_quality;
        generate(&super::warehouse_pcg::WarehouseInterior, 1973, detail)
            .instance(&mut self.geometry, Matrix4x4::IDENTITY);
        for (at, size, surface) in super::warehouse_pcg::interior_colliders() {
            self.collision.add_surface(at, size, surface);
        }
    }

    fn warehouse_west_skin(&mut self) {
        // Source ab() has a concrete plinth and separate interior and exterior sheets.
        for (x0, x1, y0, y1, surface) in [
            (
                -16.0,
                -15.875,
                -0.17,
                1.2,
                Surface::source_material(10, 1.0),
            ),
            (
                -15.875,
                -15.75,
                -0.17,
                1.2,
                Surface::source_material(12, 1.0),
            ),
            (
                -16.06,
                -16.02,
                1.17,
                7.0,
                super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
            ),
            (
                -15.90,
                -15.87,
                1.2,
                7.0,
                super::warehouse_pcg::CORRUGATED_WALL_SURFACE,
            ),
        ] {
            self.material_decorative(
                Vector3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, -19.5),
                Vector3::new(x1 - x0, y1 - y0, 17.0),
                Color::rgb(1.0, 1.0, 1.0),
                surface,
            );
        }
        self.collision.add_surface(
            Vector3::new(-15.90, 4.75, -19.5),
            Vector3::new(0.31, 9.5, 17.0),
            Surface::STEEL,
        );
    }
    fn quay(&mut self) {
        // Browser cb(): full quay deck, boat-station ladder, six mooring
        // bollards, longitudinal edge rails and timber/rubber wall fenders.
        // The old tall concrete cuboid was a visual placeholder, not source
        // geometry, and obscured the open waterline around the workboat.
        let quay = generate(&super::quay_pcg::SourceQuay, 6207, self.pcg_quality);
        quay.instance(&mut self.geometry, Matrix4x4::IDENTITY);
        for z in super::quay_pcg::SOURCE_MOORING_Z {
            self.collision.add_surface(
                Vector3::new(super::quay_pcg::SOURCE_QUAY_X - 0.8, 0.3, z),
                Vector3::new(0.6, 0.6, 0.44),
                Surface::STEEL,
            );
        }
        // Browser Eb()/xb(): complete workboat, not the old four-cuboid
        // placeholder. Preserve the source's local hull orientation and pose.
        let boat = generate(&super::boat_pcg::SourceBoat, 711, self.pcg_quality);
        let mut boat_scene = Scene::default();
        boat.instance(
            &mut boat_scene,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(super::boat_pcg::SOURCE_BOAT_YAW),
                super::boat_pcg::SOURCE_BOAT_ORIGIN,
            ),
        );
        self.boat = Arc::new(boat_scene);
        self.collision.add_surface(
            super::BOAT_DECK_CENTER,
            super::BOAT_DECK_SIZE,
            Surface::PAINTED_METAL,
        );
        self.geometry.emissive(
            Primitive::Box,
            EXTRACTION + Vector3::new(0.0, 0.12, 0.0),
            Vector3::new(2.4, 0.02, 2.4),
            Color::rgb(0.95, 0.75, 0.4),
            0.5,
        );
    }
    fn props(&mut self) {
        let mast_fittings = super::light_mast::fittings();
        // Source hR()/fR()/cb() author nine lamp masts at these exact anchors.
        for (x, z) in [
            (-23.4, 0.5),
            (-23.4, 21.4),
            (17.0, -8.7),
            (17.0, 18.6),
            (-20.6, -11.6),
            (-27.6, -0.9),
            (-36.3, 12.4),
            (26.6, -28.7),
            (26.6, 26.7),
        ] {
            self.light(x, z, &mast_fittings);
        }
        self.geometry.custom_mesh_bounds[Primitive::CustomY.index() - 3] =
            Some(engine::world::physics::Aabb::center_size(
                Vector3::new(0.0, 0.405, 0.0),
                Vector3::new(3.0, 0.81, 0.6),
            ));
        generate(&super::yard_props::SourceYardProps, 4207, self.pcg_quality)
            .instance(&mut self.geometry, Matrix4x4::IDENTITY);
        for (at, size, surface) in super::yard_props::yard_sandbag_dumpster_colliders() {
            self.collision.add_surface(at, size, surface);
        }

        for (center, size) in super::yard_props::sign_and_lamp_posts() {
            self.collision.add_surface(center, size, Surface::STEEL);
        }
        for position in super::yard_props::floodlight_sources() {
            // The native renderer has a bounded point-light list; approximate
            // the source D3 directional lamp with a warm local light.
            self.geometry
                .add_point_light(position, 6.0, Color::srgb_hex(0xfff1dc), 10.0);
        }
        // Source E()/Qa()/Ka()/av()/stairs()/catwalk() colliders and metal
        // footsteps for the newly restored yard structures.
        for (x, z, yaw) in [
            (-9.55, 9.3, 0.04),
            (9.9, 12.9, std::f32::consts::FRAC_PI_2),
            (16.0, 26.9, 0.1),
            (20.55, 1.35, 0.12),
            (26.6, 5.5, 0.1),
            (26.7, 6.45, -0.15),
        ] {
            self.source_prop_collision(
                Vector3::new(x, 0.375, z),
                Vector3::new(1.1, 0.75, 0.8),
                yaw,
                true,
            );
        }
        for (x, z, yaw) in [
            (-4.2, -3.2, 0.03),
            (-36.6, -26.0, std::f32::consts::FRAC_PI_2),
            (25.7, -3.3, 0.08),
            (27.0, -18.1, std::f32::consts::FRAC_PI_2 + 0.05),
            (20.6, 22.4, 0.04),
            (20.7, 24.2, -0.06),
        ] {
            self.source_prop_collision(
                Vector3::new(x, 0.625, z),
                Vector3::new(2.2, 1.25, 1.2),
                yaw,
                true,
            );
        }
        for (x, z) in [(-22.9, -3.62), (-22.95, 3.62), (-25.0, 14.0), (16.9, 9.5)] {
            self.source_prop_collision(
                Vector3::new(x, 1.6, z),
                Vector3::new(0.12, 3.2, 0.12),
                0.0,
                false,
            );
        }
        for (x, z) in [(23.3, -15.4), (23.7, 14.4)] {
            self.source_prop_collision(
                Vector3::new(x, 0.65, z),
                Vector3::new(10.4, 1.3, 4.2),
                std::f32::consts::FRAC_PI_2,
                true,
            );
        }
        for tread in super::yard_props::stair_treads() {
            let center = super::yard_props::YARD_STAIRS + tread;
            let top = center.y + 0.0275;
            self.source_prop_collision(
                Vector3::new(center.x, top * 0.5, center.z),
                Vector3::new(0.27, top, 0.9),
                0.0,
                true,
            );
        }
        self.source_prop_collision(
            super::yard_props::YARD_CATWALK + Vector3::Y * 0.01,
            Vector3::new(3.0, 0.08, 1.2),
            0.0,
            true,
        );
        for position in FORKLIFT_POSITIONS {
            self.forklift(position.x, position.z);
        }
        // Browser gate-control structure is at (-35.2, 0.35); the authored
        // booth and raised barrier are separate from the gate approach props.
        generate(&super::perimeter_pcg::GateControl, 1, self.pcg_quality)
            .instance(&mut self.geometry, Matrix4x4::IDENTITY);
    }
    fn source_prop_collision(
        &mut self,
        center: Vector3,
        size: Vector3,
        yaw: f32,
        metal_footstep: bool,
    ) {
        let cos = yaw.cos().abs();
        let sin = yaw.sin().abs();
        let half_x = (size.x * cos + size.z * sin) * 0.5;
        let half_z = (size.x * sin + size.z * cos) * 0.5;
        self.collision.add_surface(
            center,
            Vector3::new(half_x * 2.0, size.y, half_z * 2.0),
            if metal_footstep {
                Surface::STEEL
            } else {
                Surface::DEFAULT
            },
        );
        if metal_footstep {
            self.metal_footprints.push([
                center.x - half_x,
                center.z - half_z,
                center.x + half_x,
                center.z + half_z,
            ]);
        }
    }

    fn light(&mut self, x: f32, z: f32, fittings: &engine::assets::pcg::GeneratedAsset) {
        let base = Vector3::new(x, 0.0, z);
        fittings.instance(&mut self.geometry, Matrix4x4::from_translation(base));
        self.geometry.add_surface(
            Primitive::CustomAC,
            Vector3::new(x, 0.0, z),
            Vector3::ONE,
            Quaternion::IDENTITY,
            WHITE,
            Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0),
        );
        self.collision.add_surface(
            base + Vector3::Y * 0.16,
            Vector3::new(0.8, 0.32, 0.8),
            Surface::CONCRETE,
        );
        self.collision.add_surface(
            base + Vector3::Y * 7.16,
            Vector3::new(0.34, 13.68, 0.34),
            Surface::STEEL,
        );
    }
    /// Retain precisely the pre-V17 gameplay cover; visual machinery lives on GameObjects.
    fn forklift(&mut self, x: f32, z: f32) {
        use super::forklift_pcg::{YARD_LIFT, YARD_LOAD_Y, YARD_YAW};
        let rotation = Quaternion::from_rotation_y(YARD_YAW);
        let origin = Vector3::new(x, 0.0, z);
        for (lo, hi) in [
            ([-1.7, 0.0, -0.6], [0.58, 1.24, 0.6]),
            ([-1.56, 1.24, -0.4], [-1.22, 1.6, 0.4]),
            ([-0.88, 1.24, -0.24], [-0.7, 1.66, 0.24]),
            ([0.56, 0.0, -0.42], [0.78, 2.04 + YARD_LIFT * 0.5, 0.42]),
            ([0.72, YARD_LIFT, -0.53], [0.8, YARD_LIFT + 1.42, 0.53]),
            ([0.8, YARD_LIFT, -0.33], [1.7, YARD_LIFT + 0.1, 0.33]),
            ([-1.02, 2.0, -0.5], [0.32, 2.1, 0.5]),
            ([-1.03, 1.0, 0.41], [-0.92, 2.045, 0.5]),
            ([-1.03, 1.0, -0.5], [-0.92, 2.045, -0.41]),
            ([0.24, 1.08, 0.37], [0.5, 2.045, 0.5]),
            ([0.24, 1.08, -0.5], [0.5, 2.045, -0.37]),
        ] {
            let lo = Vector3::from_array(lo);
            let hi = Vector3::from_array(hi);
            self.source_prop_collision(
                origin + rotation * ((lo + hi) * 0.5),
                hi - lo,
                YARD_YAW,
                true,
            );
        }
        let load = origin + rotation * (Vector3::X * 1.42);
        self.collision.add_surface(
            load + Vector3::Y * (YARD_LOAD_Y + 0.525),
            Vector3::new(1.24, 1.25, 1.24),
            Surface::DEFAULT,
        );
    }
    fn spawn_points(&mut self) {
        let ground = [
            (-19.0, -1.4),
            (3.5, -1.6),
            (14.2, 16.4),
            (-3.2, 16.6),
            (-16.0, 26.0),
            (6.0, 26.0),
            (4.2, -5.12),
            (-7.8, 21.4),
            (-11.3, 12.5),
            (17.5, 22.2),
            (-12.4, -24.8),
            (9.6, -25.3),
            (-13.4, -19.6),
            (4.6, -13.8),
            (-21.0, -27.2),
            (13.6, -24.0),
            (27.7, -24.2),
            (18.3, -25.4),
            (27.2, 14.4),
            (20.6, 21.2),
            (27.4, 22.4),
            (25.6, 6.0),
        ];
        for (x, z) in ground {
            self.spawns.push((Vector3::new(x, 0.0, z), false));
        }
        for (x, y, z) in [
            (10.0, 11.0, 23.5),
            (2.0, 11.0, 21.5),
            (13.0, 9.0, 11.0),
            (-4.0, 12.5, -4.5),
            (-10.0, 12.0, 24.5),
            (-8.0, 5.4, -20.5),
            (5.0, 5.2, -18.0),
            (-20.0, 10.5, -20.0),
            (14.5, 10.0, -22.0),
        ] {
            self.spawns.push((Vector3::new(x, y, z), true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_shed_fixtures_emit_light_and_yard_masts_keep_emissive_heads() {
        let level = Level::new();
        assert_eq!(level.geometry.point_lights.len(), 6);
        for (light, (x, z)) in level.geometry.point_lights.iter().zip([
            (-8.5, -15.4),
            (2.6, -15.4),
            (-3.5, -23.6),
            (8.6, -23.6),
        ]) {
            assert_eq!(light.position, Vector3::new(x, 5.75, z));
            assert_eq!(light.radius, 13.0);
            assert_eq!(light.intensity, 34.0);
        }
        assert_eq!(
            level.geometry.instances[Primitive::CustomAC.index()].len(),
            9
        );
    }

    #[test]
    fn browser_primary_crane_occupies_the_visible_spawn_lane_not_the_distant_copy() {
        let position = CRANE_SITES[0].0;
        assert_eq!(position, Vector3::new(23.5, 0.0, 0.0));
        assert!(position.x > START.x + 50.0);
        assert!((position.z - START.z).abs() < 10.0);
    }

    #[test]
    fn iso_stacks_use_the_eight_browser_paint_colors_and_real_door_variants() {
        const SOURCE_PALETTE: [u32; 8] = [
            0x7d2219, 0x1f3f66, 0x2c5a44, 0xb98a1c, 0xb3521a, 0xb9bbb6, 0x5a6068, 0x1f5d63,
        ];
        let layers = SOURCE_CONTAINER_STACKS
            .iter()
            .flat_map(|stack| stack.layers.iter());
        let mut open = 0;
        let mut count = 0;
        for layer in layers {
            assert!(SOURCE_PALETTE.contains(&layer.tone));
            if layer.length < 7.0 {
                assert!((layer.length - 6.06).abs() < 1e-5);
            } else {
                assert!((layer.length - 12.19).abs() < 1e-5);
            }
            if layer.doors > 0.03 {
                open += 1;
            }
            count += 1;
        }
        assert_eq!(count, 47);
        assert!(open > 0);
    }

    #[test]
    fn first_stack_uses_the_source_fork_and_preserves_the_ground_anchor() {
        let mut seed = super::super::source_random::SourceRandom::new(4207);
        let mut random = super::super::source_random::SourceRandom::new(seed.next_bits());
        let stack = SOURCE_CONTAINER_STACKS[0];
        let (base, yaw, seed) = container_pose(stack, stack.layers[0], 0, &mut random);
        assert_eq!(base, Vector3::ZERO);
        assert!((yaw - 0.013_808_376).abs() < 1e-8);
        assert_eq!(seed, 10_894);
        let (top, yaw, seed) = container_pose(stack, stack.layers[1], 1, &mut random);
        assert!((top - Vector3::new(0.036_933_683, 0.0, -0.033_569_14)).length() < 1e-8);
        assert!((yaw + 0.006_144_501).abs() < 1e-8);
        assert_eq!(seed, 64_788);
    }

    #[test]
    fn source_container_footprints_classify_metal_without_changing_colliders() {
        let level = Level::new();
        assert_eq!(level.metal_footprints.len(), 84);
        assert!(level.is_metal_footing(-19.45, -5.12));
        assert!(level.is_metal_footing(-19.45 + 3.02, -5.12));
        assert!(!level.is_metal_footing(-19.45, -5.12 + 1.5));
        assert!(!level.is_metal_footing(START.x, START.z));
        assert!(!level.is_metal_footing(f32::NAN, 0.0));
        let container_pattern = crate::world::container_pcg::SOURCE_CONTAINER_SURFACE.pattern;
        let textured_shells = level
            .cargo_visuals
            .iter()
            .flat_map(|cargo| cargo.geometry.instances.iter().flatten())
            .filter(|part| part.surface[3] == container_pattern && part.surface[0] > 6.0)
            .count();
        assert!(
            textured_shells >= level.cargo_visuals.len(),
            "every source stack needs at least one corrugated shell"
        );
    }

    #[test]
    fn six_source_mooring_bollards_have_static_collision_at_exact_quay_anchors() {
        let level = Level::new();
        for z in crate::world::quay_pcg::SOURCE_MOORING_Z {
            assert!(
                level.collision.boxes.iter().any(|bounds| {
                    (bounds.min.x - 28.9).abs() < 1e-5
                        && (bounds.max.x - 29.5).abs() < 1e-5
                        && (bounds.min.y - 0.0).abs() < 1e-5
                        && (bounds.max.y - 0.6).abs() < 1e-5
                        && (bounds.min.z - (z - 0.22)).abs() < 1e-5
                        && (bounds.max.z - (z + 0.22)).abs() < 1e-5
                }),
                "missing mooring bollard collider at quay z={z}"
            );
        }
    }

    #[test]
    fn full_apron_has_continuous_water_material_without_old_puddle_geometry() {
        let level = Level::new();
        let ground = level.geometry.instances[Primitive::CustomK.index()]
            .iter()
            .filter(|part| part.surface == crate::world::wetness::WET_APRON_SURFACE.params())
            .collect::<Vec<_>>();
        assert_eq!(
            ground.len(),
            1,
            "one continuous apron mesh must cover the yard"
        );
        let model = Matrix4x4::from_cols_array_2d(&ground[0].model);
        assert_eq!(model, Matrix4x4::IDENTITY);
        assert!(
            level.geometry.instances[Primitive::Box.index()]
                .iter()
                .all(|part| part.surface != ground[0].surface)
        );
        let low = generate(&crate::world::pcg::YardDetails, 4207, Quality::Low);
        let high = generate(&crate::world::pcg::YardDetails, 4207, Quality::High);
        assert!(low.parts.iter().all(|p| p.surface != Surface::WATER));
        assert!(high.parts.iter().all(|p| p.surface != Surface::WATER));
    }

    #[test]
    fn every_submitted_custom_map_mesh_has_real_asset_geometry() {
        let level = Level::new();
        let assets = level
            .geometry
            .visual_assets
            .as_ref()
            .expect("map visual assets");
        for scene in std::iter::once(&level.geometry)
            .chain([level.backdrop.as_ref(), level.boat.as_ref()])
            .chain(level.cargo_visuals.iter().map(|c| c.geometry.as_ref()))
        {
            for (index, instances) in scene.instances.iter().enumerate().skip(3) {
                if !instances.is_empty() {
                    let mesh = assets.custom_meshes[index - 3]
                        .as_ref()
                        .expect("used custom slot must never render as a fallback cube");
                    assert!(!mesh.vertices.is_empty() && !mesh.indices.is_empty());
                }
            }
        }
        let panels = &level.geometry.instances[Primitive::CustomAD.index()];
        assert_eq!(
            panels
                .iter()
                .filter(|p| Matrix4x4::from_cols_array_2d(&p.model).y_axis.length() > 0.99)
                .count(),
            58
        );
        assert_eq!(panels.len(), 82);
    }

    #[test]
    fn debug_world_stays_inside_instance_budget() {
        let level = Level::new();
        let static_total = level.geometry.count()
            + level
                .cargo_visuals
                .iter()
                .map(|cargo| cargo.geometry.count())
                .sum::<usize>();
        assert!(
            static_total < 16500,
            "High quality scene should stay inside 16,500 static objects: {static_total}"
        );
        assert_eq!(
            level
                .geometry
                .instances
                .iter()
                .flatten()
                .filter(|v| v.surface == Surface::WATER.params())
                .count(),
            1,
            "Single static sea is always visible"
        );
    }
    #[test]
    fn cargo_prefabs_have_local_transforms_and_map_colliders_stay_static() {
        let level = Level::new();
        assert!(level.cargo_visuals.len() > 15);
        assert!(
            level
                .cargo_visuals
                .iter()
                .all(|cargo| cargo.detail_parts > 0)
        );
        for cargo in &level.cargo_visuals {
            assert!(cargo.geometry.count() > cargo.detail_parts);
            let near_origin = cargo.geometry.instances.iter().flatten().any(|part| {
                let model = Matrix4x4::from_cols_array_2d(&part.model);
                model.w_axis.x.abs() < 1.0 && model.w_axis.z.abs() < 1.0
            });
            assert!(near_origin, "cargo geometry must use local coordinates");
        }
    }

    #[test]
    fn port_has_objective_space_and_cover() {
        let level = Level::new();
        assert!(
            level.geometry.count()
                + level
                    .cargo_visuals
                    .iter()
                    .map(|c| c.geometry.count())
                    .sum::<usize>()
                > 1000
        );
        assert!(level.spawns.len() > 20);
        for p in RELAY_POSITIONS {
            let mut reachable = false;
            for i in 0..32 {
                let a = i as f32 * std::f32::consts::TAU / 32.0;
                if !level.collision.blocked(
                    p + Vector3::new(a.cos() * 1.7, 0.0, a.sin() * 1.7),
                    0.32,
                    1.8,
                ) {
                    reachable = true;
                }
            }
            assert!(reachable, "relay {p:?} has no reachable interaction point");
        }
    }
}
