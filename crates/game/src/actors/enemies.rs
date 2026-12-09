//! Gull aerial sentries and Hound walking drones; deterministic, cover-aware combat.
use std::sync::Arc;

use engine::{
    assets::pcg::{GeneratedAsset, Quality, generate},
    math::{Matrix4x4, Quaternion, Vector3},
    world::{
        navigation::NavigationGrid,
        objects::{GameObjectId, Hurtbox},
        physics::CollisionWorld,
        scene::{Color, Instance, Primitive, Scene, Surface},
    },
};

use super::{
    aiming::{GullAim, PlayerMotion},
    attack_cycle::{AttackCycle, AttackStage, random_fraction},
    awareness::{Awareness, EnemyMode},
    gull_flight::{FlightFrame, GullFlight},
    hound_melee::{
        HoundMelee, MeleeStage, MeleeStep, RECOVERY_SECONDS, STRIKE_DAMAGE, WINDUP_SECONDS,
    },
    hound_volley::HoundVolley,
    positioning::{FirePosition, HoundPatrol},
    pursuit::PursuitRoute,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnemyKind {
    Gull,
    Hound,
}
impl EnemyKind {
    pub fn hurtbox(self) -> Hurtbox {
        use super::enemy_visual::{gull, hound};
        match self {
            Self::Gull => {
                let mut body = Hurtbox::sphere(Vector3::ZERO, 0.14);
                for z in [-0.18, 0.18] {
                    body = body.with_body(Vector3::Z * z, 0.12);
                }
                for (side, fore) in hound::LEGS {
                    body = body.with_body(
                        Vector3::new(side * gull::ROTOR_X, gull::ROTOR_Y, fore * gull::ROTOR_Z),
                        0.18,
                    );
                }
                body.with_critical(gull::GIMBAL_POSITION + gull::OPTIC, 0.09, 2.2)
            }
            Self::Hound => {
                let mut body = Hurtbox::sphere(Vector3::Y * hound::STAND_Y, 0.18);
                for z in [-0.40, -0.22, 0.21, 0.41] {
                    body = body.with_body(Vector3::new(0.0, hound::STAND_Y, z), 0.18);
                }
                body.with_body(hound::TURRET_ORIGIN + Vector3::Y * 0.05, 0.15)
                    .with_body(hound::OPTIC - Vector3::Z * 0.11, 0.105)
                    .with_critical(hound::OPTIC, 0.097, 2.2)
            }
        }
    }

    /// Reference-authored durability for the original two enemy classes.
    pub const fn health(self) -> f32 {
        match self {
            Self::Gull => 45.0,
            Self::Hound => 140.0,
        }
    }

    pub const fn shot_damage(self) -> f32 {
        match self {
            Self::Gull => 7.0,
            Self::Hound => 5.0,
        }
    }

    /// Source death behavior: Hounds remain as wrecks longer than fallen Gulls.
    pub const fn wreck_duration(self) -> f32 {
        match self {
            Self::Gull => 5.0,
            Self::Hound => 6.5,
        }
    }
}

#[derive(Clone)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vector3,
    pub age: f32,
    pub death_age: f32,
    pub gait: super::enemy_visual::hound::Gait,
    pub muzzle_flash: f32,
    pub cooldown: f32,
    pub phase: f32,
    pub awareness: Awareness,
    pub attack: AttackCycle,
    pub melee: HoundMelee,
    pub volley: HoundVolley,
    pub pursuit: PursuitRoute,
    pub positioning: FirePosition,
    patrol: HoundPatrol,
    pub aiming: GullAim,
    pub flight: Option<GullFlight>,
}

/// Immutable inputs for one owned Enemy's native fixed-step update.
/// Bundling context keeps the NativeBehaviour boundary explicit and testable.
pub struct EnemyFrame<'a> {
    pub player: Vector3,
    pub world: &'a CollisionWorld,
    pub navigation: Option<&'a NavigationGrid>,
    pub motion: PlayerMotion,
    pub delta_time: f32,
    pub alive: bool,
}

pub enum AttackKind {
    GullBolt,
    GullCrash,
    HoundHitscan,
    HoundMelee,
}
/// Enemy shot request: Gull projectiles travel; Hound shots resolve instantly.
pub struct Attack {
    pub start: Vector3,
    pub end: Vector3,
    pub damage: f32,
    pub kind: AttackKind,
}

/// Exactly-once native Hound footfall, emitted after a source-sized stride.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyStep {
    pub owner: GameObjectId,
    pub position: Vector3,
    pub speed: f32,
}

pub struct Impact {
    pub point: Vector3,
    pub weak: bool,
    pub killed: bool,
    pub kind: EnemyKind,
}

/// Shared deterministic combat RNG; the owning world stores it as a typed resource.
#[derive(Clone, Copy, Debug)]
pub struct CombatRng(pub u32);
impl Default for CombatRng {
    fn default() -> Self {
        Self(9001)
    }
}
impl CombatRng {
    pub fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
}

/// Immutable PCG visual prefabs shared by the Enemy Director GameObject.
pub struct EnemyModels {
    visuals: [Arc<GeneratedAsset>; 2],
}
impl EnemyModels {
    pub fn new(quality: Quality) -> Self {
        Self {
            visuals: std::array::from_fn(|index| {
                let kind = if index == 0 {
                    EnemyKind::Gull
                } else {
                    EnemyKind::Hound
                };
                Arc::new(generate(
                    &crate::actors::enemy_visual::EnemyVisual { kind },
                    1307 + index as u64,
                    quality,
                ))
            }),
        }
    }

    pub fn prefab(&self, kind: EnemyKind) -> EnemySkin {
        let index = if kind == EnemyKind::Gull { 0 } else { 1 };
        EnemySkin {
            model: Arc::clone(&self.visuals[index]),
        }
    }
}

/// A procedurally generated visual component owned by an individual enemy.
/// Models of the same class share allocation, but each actor owns its attachment.
pub struct EnemySkin {
    pub model: Arc<GeneratedAsset>,
}
impl EnemySkin {
    pub fn draw(&self, enemy: &Enemy, alive: bool, scene: &mut Scene) {
        let exposed = Color::rgb(0.10, 0.12, 0.13);
        let coating = Color::rgb(0.34, 0.38, 0.36);
        let sole = Color::rgb(0.046, 0.052, 0.056);
        // The browser never replaces a killed enemy with a rectangular block.
        // Gulls spin and fall; Hounds lose their stance before sinking. Keep the
        // original modeled skin and articulate its existing parts during death.
        let fall = enemy.death_age;
        let pos = if alive || enemy.kind == EnemyKind::Gull {
            enemy.model_origin()
        } else {
            let collapse = (fall / 0.54).clamp(0.0, 1.0);
            let sink = (fall - 3.3).max(0.0) * 0.22;
            enemy.pos - Vector3::Y * (0.50 * collapse * collapse + sink)
        };
        let (base, aim) = enemy.model_pose();
        let hull_rotation = if alive {
            base
        } else if enemy.kind == EnemyKind::Gull {
            let spin = (5.0 + fall * 3.5) * fall * enemy.phase.sin().signum();
            Quaternion::from_rotation_y(spin)
                * Quaternion::from_rotation_z(spin * 0.35)
                * Quaternion::from_rotation_x(fall * 0.9)
                * base
        } else {
            Quaternion::from_rotation_z((fall * 1.8).min(1.0) * 0.39)
                * Quaternion::from_rotation_x((fall * 2.0).min(1.0) * -0.22)
                * base
        };
        let optic_rotation = hull_rotation * base.inverse() * aim;
        let transform = Matrix4x4::from_rotation_translation(hull_rotation, pos);
        if alive {
            self.model.instance(scene, transform);
        } else {
            // Preserve the entire original chassis while powering down wreck
            // beacon and status LEDs, exactly as on the browser death path.
            for part in &self.model.parts {
                scene.instances[part.shape.index()].push(Instance::with_surface(
                    transform * part.transform,
                    part.color,
                    0.0,
                    part.surface,
                ));
            }
        }
        if alive && (enemy.attack.is_telegraphing() || enemy.melee.is_winding_up()) {
            let pulse = 0.06 + ((enemy.age * 13.0).sin() * 0.5 + 0.5) * 0.018;
            scene.emissive(
                Primitive::Sphere,
                enemy.optic_point(hull_rotation, optic_rotation),
                Vector3::splat(pulse),
                Color::rgb(1.0, 0.37, 0.12),
                2.0,
            );
        }
        if enemy.kind == EnemyKind::Hound {
            use super::enemy_visual::hound::{LEGS, MUZZLE, TURRET_ORIGIN, leg_chain_to};
            let turret = pos + hull_rotation * TURRET_ORIGIN;
            scene.add_surface(
                Primitive::Box,
                turret + optic_rotation * Vector3::new(0.0, 0.050, -0.045),
                Vector3::new(0.20, 0.12, 0.26),
                optic_rotation,
                Color::rgb(0.81, 0.84, 0.85),
                Surface::PAINTED_METAL,
            );
            let breech = turret + optic_rotation * Vector3::new(0.0, MUZZLE.y, 0.02);
            let muzzle = turret + optic_rotation * MUZZLE;
            scene.beam(breech, muzzle, 0.054, exposed);
            scene.add_surface(
                Primitive::Cylinder,
                muzzle,
                Vector3::new(0.050, 0.05, 0.050),
                optic_rotation * Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                coating,
                Surface::STEEL,
            );
            for (index, (side, fore)) in LEGS.into_iter().enumerate() {
                let foot = if alive && enemy.age > 0.0 {
                    enemy.gait.feet[index]
                } else {
                    enemy.gait.feet[index]
                        + Vector3::new(side * 0.21, 0.0, fore * 0.085) * (fall * 1.7).min(1.0)
                        - Vector3::Y * ((fall - 3.3).max(0.0) * 0.22)
                };
                let [hip, abductor, knee, ankle] =
                    leg_chain_to(side, fore, hull_rotation.inverse() * (foot - pos))
                        .map(|point| pos + hull_rotation * point);
                scene.beam(hip, abductor, 0.085, exposed);
                scene.beam(abductor, knee, 0.077, coating);
                scene.beam(knee, ankle, 0.068, exposed);
                scene.add_surface(
                    Primitive::Cylinder,
                    knee,
                    Vector3::new(0.09, 0.085, 0.09),
                    hull_rotation * Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    coating,
                    Surface::STEEL,
                );
                scene.add_surface(
                    Primitive::Box,
                    ankle - Vector3::Y * 0.022,
                    Vector3::new(0.116, 0.05, 0.148),
                    Quaternion::from_rotation_y(
                        enemy.awareness.facing.x.atan2(enemy.awareness.facing.z),
                    ),
                    sole,
                    Surface::RUBBER,
                );
            }
        } else {
            use super::enemy_visual::gull::{
                GIMBAL_POSITION, GUN_BASE, LENS, MUZZLE, OPTIC, ROTOR_BLADE_LENGTH, ROTOR_X,
                ROTOR_Y, ROTOR_Z, blade_pose,
            };
            let gun_base = pos + hull_rotation * GUN_BASE;
            let muzzle = gun_base + optic_rotation * (MUZZLE - GUN_BASE);
            scene.beam(gun_base, muzzle, 0.036, exposed);
            scene.add_surface(
                Primitive::Cylinder,
                muzzle,
                Vector3::new(0.051, 0.036, 0.051),
                Quaternion::from_rotation_arc(Vector3::Y, (muzzle - gun_base).normalize()),
                coating,
                Surface::STEEL,
            );
            let eye = pos + hull_rotation * GIMBAL_POSITION;
            scene.add_surface(
                Primitive::Sphere,
                eye,
                Vector3::new(0.16, 0.15, 0.16),
                optic_rotation,
                exposed,
                Surface::STEEL,
            );
            scene.add_surface(
                Primitive::Box,
                eye + optic_rotation * Vector3::new(0.0, -0.005, 0.095),
                Vector3::new(0.11, 0.055, 0.045),
                optic_rotation,
                Color::rgb(0.82, 0.85, 0.86),
                Surface::PAINTED_METAL,
            );
            let optic = eye + optic_rotation * OPTIC;
            if alive {
                scene.emissive(
                    Primitive::Sphere,
                    optic,
                    Vector3::new(0.098, 0.06, 0.020),
                    LENS,
                    1.35,
                );
            } else {
                scene.add_surface(
                    Primitive::Sphere,
                    optic,
                    Vector3::new(0.098, 0.06, 0.020),
                    optic_rotation,
                    Color::rgb(0.08, 0.095, 0.11),
                    Surface::OPTIC,
                );
            }
            for (index, (side, fore)) in super::enemy_visual::hound::LEGS.into_iter().enumerate() {
                if !alive && index == ((enemy.phase * 4.0) as usize % 4) {
                    continue;
                }
                let phase = if alive {
                    enemy.age * 36.0 * side * fore + enemy.phase
                } else {
                    enemy.phase + fall * 17.0 * side * fore
                };
                let mount = pos
                    + hull_rotation * Vector3::new(side * ROTOR_X, ROTOR_Y + 0.008, fore * ROTOR_Z);
                for sign in [-1.0, 1.0] {
                    let (offset, blade_rotation) = blade_pose(sign, phase);
                    scene.add_surface(
                        Primitive::Box,
                        mount + hull_rotation * offset,
                        Vector3::new(ROTOR_BLADE_LENGTH, 0.0035, 0.030),
                        hull_rotation * blade_rotation,
                        Color::rgb(0.31, 0.35, 0.36),
                        Surface::STEEL,
                    );
                }
            }
        }
        if alive && enemy.muzzle_flash > 0.0 {
            let point = enemy.muzzle_point();
            let pulse = enemy.muzzle_flash / 0.05;
            let warm = Color::rgb(1.0, 0.62, 0.23);
            scene.emissive(
                Primitive::Sphere,
                point,
                Vector3::splat(0.13 * pulse),
                warm,
                4.0 * pulse,
            );
            scene.add_point_light(point, 3.0, warm, 3.2 * pulse);
        }
    }
}

impl Enemy {
    pub fn model_pose(&self) -> (Quaternion, Quaternion) {
        use super::enemy_visual::{gull, hound};
        let facing = self.awareness.facing;
        let target = if self.awareness.may_pursue() {
            self.awareness.last_known + Vector3::Y
        } else {
            self.pos + facing * 8.0
        };
        match self.kind {
            EnemyKind::Gull => {
                let flight = self.flight.as_ref().expect("Gull flight state");
                gull::model_and_gimbal_rotation(
                    flight.velocity,
                    flight.acceleration,
                    facing,
                    self.pos,
                    target,
                    self.awareness.may_attack(),
                )
            }
            EnemyKind::Hound => {
                let (body, aim) = hound::body_and_turret_pose(facing, self.model_origin(), target);
                (body * Quaternion::from_rotation_x(self.melee_pose().1), aim)
            }
        }
    }

    pub fn muzzle_point(&self) -> Vector3 {
        use super::enemy_visual::{gull, hound};
        let (body, aim) = self.model_pose();
        self.model_origin()
            + match self.kind {
                EnemyKind::Gull => body * gull::GUN_BASE + aim * (gull::MUZZLE - gull::GUN_BASE),
                EnemyKind::Hound => body * hound::TURRET_ORIGIN + aim * hound::MUZZLE,
            }
    }

    pub fn optic_point(&self, body: Quaternion, aim: Quaternion) -> Vector3 {
        use super::enemy_visual::{gull, hound};
        self.model_origin()
            + match self.kind {
                EnemyKind::Gull => body * gull::GIMBAL_POSITION + aim * gull::OPTIC,
                EnemyKind::Hound => body * hound::OPTIC,
            }
    }

    pub fn model_origin(&self) -> Vector3 {
        self.pos + Vector3::Y * self.melee_pose().0
    }

    fn melee_pose(&self) -> (f32, f32) {
        match self.melee.stage {
            MeleeStage::Ready => (0.0, 0.0),
            MeleeStage::Windup { remaining } => {
                let weight = 1.0 - remaining / WINDUP_SECONDS;
                (-0.13 * weight, -0.24 * weight)
            }
            MeleeStage::Lunging { .. } => (0.04, 0.25),
            MeleeStage::Recovery { remaining } => {
                let weight = remaining / RECOVERY_SECONDS;
                (-0.07 * weight, 0.17 * weight)
            }
        }
    }

    pub fn new(kind: EnemyKind, at: Vector3, shift: f32, cooldown: f32) -> Self {
        Self {
            kind,
            pos: at,
            age: 0.0,
            death_age: 0.0,
            gait: super::enemy_visual::hound::Gait::new(at, shift),
            muzzle_flash: 0.0,
            cooldown,
            phase: shift,
            awareness: Awareness::new(at, Vector3::new(shift.cos(), 0.0, shift.sin())),
            attack: AttackCycle::default(),
            melee: HoundMelee::default(),
            volley: HoundVolley::default(),
            pursuit: PursuitRoute::default(),
            positioning: FirePosition::default(),
            patrol: HoundPatrol::new(at, shift),
            aiming: GullAim::default(),
            flight: (kind == EnemyKind::Gull).then(|| GullFlight::new(at, shift)),
        }
    }

    /// Advance the Hound's presentation gait and emit audio on a planted step.
    pub fn take_step_event(
        &mut self,
        owner: GameObjectId,
        previous: Vector3,
        dt: f32,
        alive: bool,
    ) -> Option<EnemyStep> {
        if !alive || self.kind != EnemyKind::Hound || !dt.is_finite() || dt <= 0.0 {
            return None;
        }
        let velocity = (self.pos - previous).with_y(0.0) / dt;
        self.gait
            .advance(self.pos, self.awareness.facing, velocity, dt)
            .map(|position| EnemyStep {
                owner,
                position,
                speed: velocity.length(),
            })
    }

    pub fn advance(&mut self, frame: EnemyFrame<'_>, rng: &mut u32) -> Option<Attack> {
        let EnemyFrame {
            player,
            world,
            navigation,
            motion,
            delta_time: dt,
            alive,
        } = frame;
        self.age += dt;
        self.muzzle_flash = (self.muzzle_flash - dt).max(0.0);
        if !alive {
            self.death_age += dt;
            self.attack.cancel();
            self.melee.cancel();
            self.volley.interrupt();
            self.pursuit.clear();
            self.positioning.clear();
            if let Some(flight) = self.flight.as_mut() {
                if self.death_age <= dt {
                    flight.velocity.y += 1.5;
                }
                if flight.fall(&mut self.pos, dt, world)
                    || self.death_age >= self.kind.wreck_duration()
                {
                    self.death_age = self.kind.wreck_duration();
                    return Some(Attack {
                        start: self.pos,
                        end: self.pos,
                        damage: super::gull_flight::CRASH_DAMAGE,
                        kind: AttackKind::GullCrash,
                    });
                }
            }
            return None;
        }
        let sensor = self.pos
            + Vector3::Y
                * if self.kind == EnemyKind::Gull {
                    0.0
                } else {
                    0.95
                };
        self.awareness
            .tick(sensor, player + Vector3::Y * 1.4, world, dt);
        if self.kind == EnemyKind::Hound && !self.awareness.may_attack() {
            self.volley.interrupt();
        }
        self.aiming.observe(self.awareness.has_sight, dt);
        self.cooldown -= dt;
        if self.kind == EnemyKind::Hound {
            let visible = self.awareness.may_attack()
                && world.line_of_sight(self.pos + Vector3::Y * 0.95, player + Vector3::Y * 0.95);
            match self.melee.tick(&mut self.pos, player, world, visible, dt) {
                MeleeStep::Hit => {
                    self.volley.interrupt();
                    self.attack.cancel();
                    return Some(Attack {
                        start: self.pos + Vector3::Y * 0.95,
                        end: player + Vector3::Y * 0.95,
                        damage: STRIKE_DAMAGE,
                        kind: AttackKind::HoundMelee,
                    });
                }
                MeleeStep::Active => {
                    self.volley.interrupt();
                    self.attack.cancel();
                    return None;
                }
                MeleeStep::Inactive => {}
            }
        }
        move_enemy(self, player, world, navigation, dt);
        let shot = try_fire(self, player, world, motion, rng, dt);
        if shot.is_some() {
            self.muzzle_flash = 0.05;
        }
        shot
    }
}
/// Movement can use the last confirmed position but never omniscient tracking.
pub(crate) fn move_enemy(
    enemy: &mut Enemy,
    player: Vector3,
    world: &CollisionWorld,
    navigation: Option<&NavigationGrid>,
    dt: f32,
) {
    let goal = if enemy.awareness.mode == EnemyMode::Engage && enemy.awareness.has_sight {
        player
    } else {
        enemy.awareness.last_known
    };
    if enemy.awareness.may_pursue() {
        enemy.awareness.face_toward(enemy.pos, goal);
    }
    match enemy.kind {
        EnemyKind::Gull => {
            enemy.flight.as_mut().expect("Gull owns flight state").tick(
                &mut enemy.pos,
                FlightFrame {
                    mode: enemy.awareness.mode,
                    has_sight: enemy.awareness.has_sight,
                    last_known: enemy.awareness.last_known,
                    player,
                    attack: enemy.attack.stage,
                    world,
                    dt,
                },
            );
        }
        EnemyKind::Hound => move_hound(enemy, goal, world, navigation, dt),
    }
}

fn move_hound(
    enemy: &mut Enemy,
    goal: Vector3,
    world: &CollisionWorld,
    navigation: Option<&NavigationGrid>,
    dt: f32,
) {
    if (enemy.volley.holding_for_followup() && enemy.awareness.may_attack())
        || matches!(
            enemy.attack.stage,
            AttackStage::Telegraph { .. } | AttackStage::Burst { .. }
        )
    {
        enemy.pursuit.clear();
        return;
    }
    let mode = enemy.awareness.mode;
    let visible = mode == EnemyMode::Engage && enemy.awareness.has_sight;
    let (destination, speed, arrival) = if mode == EnemyMode::Patrol {
        (enemy.patrol.goal(enemy.pos, world, dt), 1.5, 0.45)
    } else {
        enemy.patrol.cancel_waypoint();
        if visible {
            (
                enemy.positioning.goal(enemy.pos, goal, world, dt),
                4.5,
                0.45,
            )
        } else {
            enemy.positioning.clear();
            (Some(goal), 2.0, 2.7)
        }
    };
    let Some(destination) = destination
        .filter(|point| (*point - enemy.pos).with_y(0.0).length_squared() > arrival * arrival)
    else {
        enemy.pursuit.clear();
        return;
    };
    let heading = enemy
        .pursuit
        .heading(enemy.pos, destination, world, navigation, dt);
    if mode == EnemyMode::Patrol {
        let at = enemy.pos;
        enemy.awareness.face_toward(at, at + heading);
    }
    let next = world.move_with_slide(enemy.pos, heading * dt * speed, 0.48, 1.25);
    if (next - enemy.pos).length_squared() >= 1e-6 {
        enemy.pos = next;
    } else {
        enemy.pursuit.note_blocked();
        if mode == EnemyMode::Patrol {
            enemy.patrol.cancel_waypoint();
        } else if navigation.is_none() {
            let sidestep =
                Vector3::new(heading.z, 0.0, -heading.x) * dt * 2.0 * enemy.phase.sin().signum();
            enemy.pos = world.move_with_slide(enemy.pos, sidestep, 0.48, 1.25);
        }
    }
}

/// Advance a reference-authored telegraph/burst sequence using the enemy's
/// own AttackCycle. An emitted Gull shot becomes a traveling projectile;
/// Hound shots remain hitscan. Every shot rechecks static cover.
pub(crate) fn try_fire(
    enemy: &mut Enemy,
    player: Vector3,
    world: &CollisionWorld,
    motion: PlayerMotion,
    rng: &mut u32,
    dt: f32,
) -> Option<Attack> {
    let muzzle = enemy.muzzle_point();
    let target = player + Vector3::Y * 1.0;
    let distance = muzzle.distance(target);
    // Hounds prefer melee at close range and do not fire distant hitscan
    // volleys beyond their original 8-18 m preferred fighting distance.
    let in_range = if enemy.kind == EnemyKind::Hound {
        (5.0..=20.0).contains(&distance)
    } else {
        distance < 42.0
    };
    let visible = enemy.awareness.may_attack()
        && in_range
        && (enemy.kind != EnemyKind::Hound || !enemy.positioning.is_relocating())
        && world.line_of_sight(muzzle, target);
    let previous = enemy.attack.stage;
    if !visible && enemy.kind == EnemyKind::Hound {
        enemy.volley.interrupt();
    }
    let fired = enemy
        .attack
        .tick(enemy.kind, visible, dt, &mut enemy.cooldown, rng);
    if enemy.kind == EnemyKind::Gull
        && matches!(previous, AttackStage::Telegraph { .. })
        && matches!(enemy.attack.stage, AttackStage::Burst { .. })
    {
        enemy.aiming.begin_burst(rng);
    }
    if enemy.kind == EnemyKind::Hound
        && matches!(previous, AttackStage::Telegraph { .. })
        && matches!(enemy.attack.stage, AttackStage::Burst { .. })
    {
        enemy.volley.started_burst();
    }
    if !fired {
        return None;
    }
    if enemy.kind == EnemyKind::Gull {
        let direction = enemy.aiming.shot_direction(muzzle, player, motion, rng);
        Some(Attack {
            start: muzzle,
            end: muzzle + direction * distance,
            damage: enemy.kind.shot_damage(),
            kind: AttackKind::GullBolt,
        })
    } else {
        let spread =
            (0.12 + (0.045 - 0.12) * enemy.aiming.exposure) * (1.0 + motion.smoothed_speed * 0.3);
        let error = Vector3::from_array(std::array::from_fn(|_| random_fraction(rng) * 2.0 - 1.0));
        let direction =
            ((target - muzzle).normalize_or_zero() + error * spread).normalize_or_zero();
        let shot = Attack {
            start: muzzle,
            end: muzzle + direction * 90.0,
            damage: enemy.kind.shot_damage(),
            kind: AttackKind::HoundHitscan,
        };
        if matches!(previous, AttackStage::Burst { shots_left: 1, .. })
            && matches!(enemy.attack.stage, AttackStage::Ready)
            && enemy.volley.completed_burst(rng)
        {
            enemy.positioning.request_flank();
        }
        Some(shot)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use engine::math::Vector2;

    use super::*;
    use crate::{
        mission::{
            behaviours::{SimulationPhase, StaticPhysics},
            objects::MissionObjects,
        },
        world::Level,
    };

    fn fixture() -> MissionObjects {
        MissionObjects::new(&Level::new())
    }
    fn advance_test(
        enemy: &mut Enemy,
        player: Vector3,
        world: &CollisionWorld,
        rng: &mut u32,
        alive: bool,
    ) -> Option<Attack> {
        enemy.advance(
            EnemyFrame {
                player,
                world,
                navigation: None,
                motion: PlayerMotion::default(),
                delta_time: 1.0 / 60.0,
                alive,
            },
            rng,
        )
    }
    fn step(
        scene: &mut MissionObjects,
        player: Vector3,
        collision: &CollisionWorld,
    ) -> Vec<Attack> {
        scene
            .world
            .insert_resource(StaticPhysics(Arc::new(collision.clone())));
        scene.update_enemy_position(player);
        scene.tick_phase(SimulationPhase::Enemies, 1.0 / 60.0);
        scene.take_attacks()
    }

    #[test]
    fn hound_footfalls_follow_diagonal_planting_and_stop_at_rest() {
        let id = fixture()
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .unwrap();
        let mut hound = Enemy::new(
            EnemyKind::Hound,
            Vector3::ZERO,
            std::f32::consts::FRAC_PI_2,
            0.0,
        );
        hound.awareness.facing = Vector3::Z;
        let dt = 1.0 / 60.0;
        let mut plants = Vec::new();
        for _ in 0..120 {
            let previous = hound.pos;
            hound.pos.z += 1.5 * dt;
            let old_feet = hound.gait.feet;
            if let Some(step) = hound.take_step_event(id, previous, dt, true) {
                assert_eq!(step.owner, id);
                assert!(hound.gait.feet.contains(&step.position));
                plants.push(step.position);
            }
            let moved = old_feet
                .iter()
                .zip(hound.gait.feet)
                .filter(|(before, after)| before.distance(*after) > 1e-6)
                .count();
            assert!(moved <= 2, "the supporting pair stays planted");
        }
        assert!(plants.len() >= 4);
        for _ in 0..100 {
            hound.take_step_event(id, hound.pos, dt, true);
        }
        let settled = hound.gait.feet;
        for _ in 0..100 {
            assert!(hound.take_step_event(id, hound.pos, dt, true).is_none());
        }
        assert_eq!(hound.gait.feet, settled);
    }

    #[test]
    fn native_gull_gameobject_patrols_around_home_then_orbits_visible_target() {
        let run = || {
            let mut scene = fixture();
            let start = Vector3::new(-20.0, 6.0, -15.0);
            let player = Vector3::new(-9.0, 0.0, -4.0);
            let id = scene.spawn_enemy(EnemyKind::Gull, start).expect("Gull");
            let empty = CollisionWorld::default();
            let mut positions = Vec::new();
            for frame in 0..420 {
                if frame == 150 {
                    let gull = scene.enemy_mut(id).expect("Gull Component");
                    gull.awareness.mode = EnemyMode::Engage;
                    gull.awareness.facing = (player - gull.pos).normalize_or_zero();
                }
                step(&mut scene, player, &empty);
                let gull = scene.enemy(id).expect("Gull");
                let flight = gull.flight.as_ref().expect("owned aerial state");
                assert!(flight.velocity.length() <= 8.0001);
                assert!((2.2..=14.0).contains(&gull.pos.y));
                assert_eq!(
                    scene
                        .world
                        .get(id)
                        .expect("Gull GameObject")
                        .transform
                        .position,
                    gull.pos
                );
                if frame % 20 == 0 {
                    positions.push(gull.pos);
                }
            }
            positions
        };
        let path = run();
        assert_eq!(
            path,
            run(),
            "same scene seed and player yields identical flight"
        );
        assert!(
            path[0].distance(path[5]) > 0.6,
            "Gull must patrol around spawn when player is not yet detected"
        );
        assert!(
            path[10].distance(path[16]) > 1.5,
            "Engaged Gull must move around the visible player instead of hovering"
        );
    }

    #[test]
    fn dead_gull_keeps_momentum_and_crashes_once_on_cover() {
        let mut scene = fixture();
        let start = Vector3::new(-19.0, 5.0, -14.0);
        let id = scene.spawn_enemy(EnemyKind::Gull, start).expect("Gull");
        let player = Vector3::new(-10.0, 0.0, -6.0);
        let mut physics = CollisionWorld::default();
        physics.add(
            Vector3::new(-19.0, 0.0, -14.0),
            Vector3::new(20.0, 2.0, 20.0),
        );
        scene
            .enemy_mut(id)
            .unwrap()
            .flight
            .as_mut()
            .unwrap()
            .velocity = Vector3::X * 2.0;
        scene.damage_enemy(id, 1000.0, 1.0, player);
        let mut crashes = Vec::new();
        for _ in 0..120 {
            for attack in step(&mut scene, player, &physics) {
                assert!(matches!(attack.kind, AttackKind::GullCrash));
                crashes.push(attack.start);
            }
            if let Some(gull) = scene.enemy(id) {
                assert!(gull.pos.x > start.x);
                assert_eq!(gull.attack.stage, AttackStage::Ready);
            }
        }
        assert_eq!(crashes.len(), 1);
        assert!((crashes[0].y - 1.20).abs() < 0.001);
        assert!(scene.enemy(id).is_none());
    }

    #[test]
    fn real_gull_gameobject_leads_observed_movement_while_preserving_burst_count() {
        use crate::actors::aiming::PlayerMotion;
        let run = |motion: PlayerMotion| {
            let mut scene = fixture();
            scene.world.insert_resource(motion);
            let player = Vector3::ZERO;
            let id = scene
                .spawn_enemy(EnemyKind::Gull, Vector3::new(0.0, 5.0, -22.0))
                .expect("Gull GameObject");
            {
                let gull = scene.enemy_mut(id).expect("Enemy Component");
                gull.awareness.mode = EnemyMode::Engage;
                gull.awareness.facing = Vector3::Z;
                gull.cooldown = 0.0;
            }
            let mut shots = Vec::new();
            let clear = CollisionWorld::default();
            for _ in 0..85 {
                for attack in step(&mut scene, player, &clear) {
                    assert!(matches!(attack.kind, AttackKind::GullBolt));
                    shots.push((attack.end - attack.start).normalize_or_zero());
                }
            }
            let factor = scene.enemy(id).expect("Gull").aiming.lead;
            (shots, factor)
        };
        let standing = run(PlayerMotion::default());
        let walking = run(PlayerMotion {
            velocity: Vector3::X * 5.0,
            smoothed_speed: 0.0,
        });
        assert_eq!(standing, run(PlayerMotion::default()));
        assert_eq!(
            walking,
            run(PlayerMotion {
                velocity: Vector3::X * 5.0,
                smoothed_speed: 0.0,
            })
        );
        assert_eq!(standing.0.len(), 3);
        assert_eq!(walking.0.len(), 3);
        assert!((0.2..=0.85).contains(&walking.1));
        assert_eq!(standing.1, walking.1);
        assert!(
            walking
                .0
                .iter()
                .zip(&standing.0)
                .all(|(moving, idle)| moving.x > idle.x + 0.01),
            "Gull bolts must lead observed lateral motion throughout the burst"
        );
    }

    #[test]
    fn moving_player_prediction_never_fires_gull_bolts_through_cover() {
        use crate::actors::aiming::PlayerMotion;
        let mut scene = fixture();
        scene.world.insert_resource(PlayerMotion {
            velocity: Vector3::X * 5.0,
            smoothed_speed: 5.0,
        });
        let player = Vector3::ZERO;
        let id = scene
            .spawn_enemy(EnemyKind::Gull, Vector3::new(0.0, 5.0, -20.0))
            .expect("Gull GameObject");
        {
            let gull = scene.enemy_mut(id).expect("Enemy Component");
            gull.awareness.mode = EnemyMode::Engage;
            gull.awareness.facing = Vector3::Z;
            gull.cooldown = 0.0;
        }
        let mut cover = CollisionWorld::default();
        cover.add(Vector3::new(0.0, 2.5, -10.0), Vector3::new(12.0, 8.0, 1.0));
        for _ in 0..90 {
            assert!(step(&mut scene, player, &cover).is_empty());
        }
        assert_eq!(scene.enemy(id).expect("Gull").aiming.exposure, 0.0);
        let clear = CollisionWorld::default();
        let mut bolts = 0;
        for _ in 0..110 {
            bolts += step(&mut scene, player, &clear).len();
        }
        assert_eq!(
            bolts, 3,
            "visible player motion may change aim, but cover must prevent all launches"
        );
    }

    #[test]
    fn player_movement_behaviour_updates_observed_motion_without_teleport_spikes() {
        use engine::platform::input::Input;
        use winit::keyboard::KeyCode;

        use crate::actors::aiming::PlayerMotion;
        let mut scene = fixture();
        scene
            .world
            .insert_resource(StaticPhysics(Arc::new(CollisionWorld::default())));
        let mut forward = Input::default();
        forward.set_key(KeyCode::KeyW, true);
        for _ in 0..30 {
            scene.prepare_frame(&forward);
            scene.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        }
        let moving = *scene
            .world
            .get_resource::<PlayerMotion>()
            .expect("movement resource");
        assert!(moving.velocity.x > 0.2);
        assert!(moving.smoothed_speed > 0.2);
        for _ in 0..45 {
            scene.prepare_frame(&Input::default());
            scene.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        }
        let resting = *scene
            .world
            .get_resource::<PlayerMotion>()
            .expect("motion after release");
        assert!(resting.velocity.length() < 0.1);
        assert!(resting.smoothed_speed < moving.smoothed_speed);
        scene.reset();
        assert_eq!(
            *scene
                .world
                .get_resource::<PlayerMotion>()
                .expect("reset motion"),
            PlayerMotion::default()
        );
    }

    #[test]
    fn killed_enemy_retains_its_original_model_and_changes_pose_not_to_a_box() {
        let models = EnemyModels::new(Quality::High);
        for kind in [EnemyKind::Gull, EnemyKind::Hound] {
            let skin = models.prefab(kind);
            let mut enemy = Enemy::new(kind, Vector3::new(2.0, 4.0, -6.0), 0.2, 0.5);
            let mut alive = Scene::default();
            skin.draw(&enemy, true, &mut alive);
            enemy.death_age = 1.25;
            let mut dead = Scene::default();
            skin.draw(&enemy, false, &mut dead);
            assert!(
                dead.count() > 20,
                "dead enemy must retain articulated parts"
            );
            assert_eq!(
                dead.count(),
                alive.count() - usize::from(kind == EnemyKind::Gull) * 2,
                "the Gull wreck loses only one rotor's blades"
            );
            let old = &alive.instances[Primitive::Box.index()][0].model;
            let new = &dead.instances[Primitive::Box.index()][0].model;
            assert_ne!(old, new, "fall/collapse must animate the existing rig");
        }
        assert_eq!(EnemyKind::Gull.wreck_duration(), 5.0);
        assert_eq!(EnemyKind::Hound.wreck_duration(), 6.5);
    }

    #[test]
    fn original_enemy_vitality_and_shot_damage_are_authored_per_class() {
        assert_eq!(EnemyKind::Gull.health(), 45.0);
        assert_eq!(EnemyKind::Gull.shot_damage(), 7.0);
        assert_eq!(EnemyKind::Hound.health(), 140.0);
        assert_eq!(EnemyKind::Hound.shot_damage(), 5.0);
    }

    #[test]
    fn killing_a_winding_up_hound_cancels_melee_and_clears_its_warning() {
        use crate::actors::hound_melee::MeleeStage;
        let mut hound = Enemy::new(EnemyKind::Hound, Vector3::ZERO, 0.0, 0.0);
        hound.awareness.mode = EnemyMode::Engage;
        hound.awareness.facing = Vector3::Z;
        let player = Vector3::new(0.0, 0.0, 2.6);
        let clear = CollisionWorld::default();
        let mut rng = 9001;
        for _ in 0..6 {
            assert!(advance_test(&mut hound, player, &clear, &mut rng, true).is_none());
        }
        assert!(hound.melee.is_winding_up());
        let skin = EnemyModels::new(Quality::High).prefab(EnemyKind::Hound);
        let mut regular = Scene::default();
        let mut with_warning = Scene::default();
        let mut neutral = hound.clone();
        neutral.melee.cancel();
        skin.draw(&neutral, true, &mut regular);
        skin.draw(&hound, true, &mut with_warning);
        assert_eq!(
            with_warning.count(),
            regular.count() + 1,
            "melee windup has one cheap glowing visual warning"
        );
        assert!(advance_test(&mut hound, player, &clear, &mut rng, false).is_none());
        assert_eq!(hound.melee.stage, MeleeStage::Ready);
        let mut after_death = Scene::default();
        skin.draw(&hound, false, &mut after_death);
        assert_eq!(
            after_death.count(),
            regular.count(),
            "dead Hounds retain their original articulated skin"
        );
        assert!(
            after_death.instances[Primitive::Box.index()].len() > 1,
            "no single replacement corpse cube"
        );
    }

    #[test]
    fn hound_gameobject_lunges_after_warning_and_emits_exactly_one_melee_hit() {
        let mut scene = fixture();
        let id = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let player = Vector3::new(0.0, 0.0, 2.65);
        let hound = scene.enemy_mut(id).expect("Hound Component");
        hound.awareness.mode = EnemyMode::Engage;
        hound.awareness.facing = Vector3::Z;
        hound.cooldown = 0.0;
        let clear = CollisionWorld::default();
        let mut hit_frames = Vec::new();
        let mut warning = false;
        let mut advancing = false;
        for frame in 0..120 {
            for attack in step(&mut scene, player, &clear) {
                assert!(matches!(attack.kind, AttackKind::HoundMelee));
                assert_eq!(attack.damage, STRIKE_DAMAGE);
                hit_frames.push(frame);
            }
            let enemy = scene.enemy(id).expect("Hound Component");
            warning |= enemy.melee.is_winding_up();
            advancing |= enemy.pos.z > 0.1;
            assert_eq!(
                scene
                    .world
                    .get(id)
                    .expect("Hound GameObject")
                    .transform
                    .position,
                enemy.pos
            );
        }
        assert!(warning && advancing);
        assert_eq!(
            hit_frames.len(),
            1,
            "close-range attacks must not double-hit"
        );
        assert!(hit_frames[0] >= 18, "must warn before closing distance");
        assert!(scene.enemy(id).expect("hound").melee.cooldown > 0.0);
    }

    #[test]
    fn close_hound_never_lunges_through_newly_placed_cover() {
        let mut scene = fixture();
        let id = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let player = Vector3::new(0.0, 0.0, 2.65);
        let hound = scene.enemy_mut(id).expect("Hound Component");
        hound.awareness.mode = EnemyMode::Engage;
        hound.awareness.facing = Vector3::Z;
        let empty = CollisionWorld::default();
        for _ in 0..8 {
            assert!(step(&mut scene, player, &empty).is_empty());
        }
        assert!(scene.enemy(id).expect("hound").melee.is_winding_up());
        let mut cover = CollisionWorld::default();
        cover.add(Vector3::new(0.0, 1.0, 1.4), Vector3::new(5.0, 2.0, 0.2));
        for _ in 0..60 {
            assert!(step(&mut scene, player, &cover).is_empty());
        }
        assert!(!scene.enemy(id).expect("hound").melee.is_winding_up());
        assert!(scene.enemy(id).expect("hound").pos.z < 0.85);
    }

    #[test]
    fn native_enemy_gameobjects_serialize_telegraphs_with_shared_permissions() {
        use crate::actors::combat_tokens::{CombatTokens, MIN_GRANT_GAP_SECONDS};
        let simulate = || {
            let mut scene = fixture();
            let target = Vector3::new(0.0, 0.0, 17.0);
            let participants = [
                scene
                    .spawn_enemy(EnemyKind::Gull, Vector3::new(-5.0, 5.0, 0.0))
                    .expect("gull"),
                scene
                    .spawn_enemy(EnemyKind::Hound, Vector3::new(4.0, 0.0, 0.0))
                    .expect("hound"),
                scene
                    .spawn_enemy(EnemyKind::Gull, Vector3::new(6.0, 5.0, 0.0))
                    .expect("other gull"),
            ];
            for &id in &participants {
                let enemy = scene.enemy_mut(id).expect("enemy");
                enemy.awareness.mode = EnemyMode::Engage;
                enemy.awareness.facing = (target - enemy.pos).normalize_or_zero();
                enemy.cooldown = 0.0;
            }
            let clear = CollisionWorld::default();
            let mut starts = Vec::new();
            let mut active_max = 0;
            for frame in 0..240 {
                let previous =
                    participants.map(|id| scene.enemy(id).expect("enemy").attack.is_telegraphing());
                step(&mut scene, target, &clear);
                for (index, &id) in participants.iter().enumerate() {
                    if scene.enemy(id).expect("enemy").attack.is_telegraphing() && !previous[index]
                    {
                        starts.push((frame, index));
                    }
                }
                let active = scene
                    .world
                    .get_resource::<CombatTokens>()
                    .expect("scene permission resource")
                    .active_count();
                active_max = active_max.max(active);
                assert!(active <= 2);
            }
            (starts, active_max)
        };
        let (starts, active_max) = simulate();
        assert_eq!((starts.clone(), active_max), simulate());
        assert!(
            starts.len() >= 3,
            "each of the three GameObjects must eventually receive an attack turn: {starts:?}"
        );
        for pair in starts.windows(2) {
            let gap = (pair[1].0 - pair[0].0) as f32 / 60.0;
            assert!(
                gap + 0.0001 >= MIN_GRANT_GAP_SECONDS,
                "separate enemy telegraphs must respect the global start gap: {starts:?}"
            );
        }
        assert!(active_max >= 1);
    }

    #[test]
    fn cover_death_and_destroy_release_real_gameobject_attack_tokens() {
        use crate::actors::combat_tokens::CombatTokens;
        let mut scene = fixture();
        let target = Vector3::new(0.0, 0.0, 17.0);
        let first = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        {
            let enemy = scene.enemy_mut(first).expect("hound");
            enemy.awareness.mode = EnemyMode::Engage;
            enemy.awareness.facing = Vector3::Z;
            enemy.cooldown = 0.0;
        }
        let clear = CollisionWorld::default();
        step(&mut scene, target, &clear);
        assert!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .holds(first)
        );
        let mut wall = CollisionWorld::default();
        wall.add(Vector3::new(0.0, 1.0, 8.0), Vector3::new(80.0, 4.0, 0.4));
        step(&mut scene, target, &wall);
        assert!(
            !scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .holds(first)
        );
        assert!(!scene.enemy(first).expect("hound").attack.is_telegraphing());
        for _ in 0..90 {
            step(&mut scene, target, &clear);
        }
        assert!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .holds(first)
                || scene.enemy(first).expect("hound").cooldown > 0.0
        );
        assert!(scene.world.destroy(first));
        assert!(
            !scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .holds(first)
        );
        assert_eq!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .active_count(),
            0
        );
        scene.reset();
        assert_eq!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("token resource")
                .active_count(),
            0
        );
        assert!(!scene.world.contains(first));
    }

    #[test]
    fn disabled_and_dead_enemy_gameobjects_release_granted_attack_tokens() {
        use crate::actors::combat_tokens::CombatTokens;
        let mut scene = fixture();
        let player = Vector3::new(0.0, 0.0, 17.0);
        let id = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let enemy = scene.enemy_mut(id).expect("hound");
        enemy.awareness.mode = EnemyMode::Engage;
        enemy.awareness.facing = Vector3::Z;
        enemy.cooldown = 0.0;
        let clear = CollisionWorld::default();
        step(&mut scene, player, &clear);
        assert!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("tokens")
                .holds(id)
        );
        scene.world.set_active(id, false).expect("disable hound");
        step(&mut scene, player, &clear);
        assert!(
            !scene
                .world
                .get_resource::<CombatTokens>()
                .expect("tokens")
                .holds(id)
        );
        assert_eq!(
            scene.enemy(id).expect("hound").attack.stage,
            crate::actors::attack_cycle::AttackStage::Ready
        );
        scene.world.set_active(id, true).expect("enable hound");
        for _ in 0..90 {
            step(&mut scene, player, &clear);
        }
        assert!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("tokens")
                .holds(id)
                || scene.enemy(id).expect("hound").cooldown > 0.0
        );
        scene.damage_enemy(id, 999.0, 1.0, player);
        step(&mut scene, player, &clear);
        assert!(
            !scene
                .world
                .get_resource::<CombatTokens>()
                .expect("tokens")
                .holds(id)
        );
        assert_eq!(
            scene
                .world
                .get_resource::<CombatTokens>()
                .expect("tokens")
                .active_count(),
            0
        );
    }

    #[test]
    fn native_hounds_deterministically_choose_single_or_second_token_gated_volley() {
        use crate::actors::combat_tokens::CombatTokens;
        let experiment = |seed| {
            let mut scene = fixture();
            let player = Vector3::new(0.0, 0.0, 16.0);
            let id = scene
                .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
                .expect("Hound");
            {
                let hound = scene.enemy_mut(id).expect("Hound Component");
                hound.awareness.mode = EnemyMode::Engage;
                hound.awareness.facing = Vector3::Z;
                hound.cooldown = 0.0;
            }
            scene.world.insert_resource(CombatRng(seed));
            let clear = CollisionWorld::default();
            let mut frames = Vec::new();
            let mut first_decision = None;
            let mut released = false;
            for frame in 0..320 {
                for attack in step(&mut scene, player, &clear) {
                    assert!(matches!(attack.kind, AttackKind::HoundHitscan));
                    frames.push(frame);
                }
                if frames.len() >= 4 && first_decision.is_none() {
                    let hound = scene.enemy(id).expect("Hound");
                    let pending = hound.volley.holding_for_followup();
                    let flank = hound.positioning.is_relocating();
                    assert!(
                        pending || flank,
                        "first burst must either schedule a second or reposition"
                    );
                    first_decision = Some(pending);
                    released = scene
                        .world
                        .get_resource::<CombatTokens>()
                        .expect("tokens")
                        .active_count()
                        == 0;
                }
                assert!(
                    scene
                        .world
                        .get_resource::<CombatTokens>()
                        .expect("tokens")
                        .active_count()
                        <= 2
                );
            }
            (
                frames,
                first_decision.expect("first 4-shot burst"),
                released,
            )
        };
        let mut found_followup = false;
        let mut found_reposition = false;
        for seed in 1..60 {
            let (shots, followup, released) = experiment(seed);
            assert_eq!((shots.clone(), followup, released), experiment(seed));
            assert!(
                released,
                "a completed volley must return its token before another telegraph"
            );
            if followup {
                found_followup = true;
                assert!(
                    shots.len() >= 8,
                    "pending Hound followup must fire a second four-shot burst: {shots:?}"
                );
                for pair in shots[..8].windows(2).filter(|p| p[1] - p[0] < 25) {
                    assert!((6..=9).contains(&(pair[1] - pair[0])));
                }
            } else {
                found_reposition = true;
            }
            if found_followup && found_reposition {
                break;
            }
        }
        assert!(
            found_followup && found_reposition,
            "the seeded native Hound must produce both reference combat outcomes"
        );
    }

    #[test]
    fn cover_appearing_during_hound_followup_cancels_it_and_frees_token() {
        use crate::actors::combat_tokens::CombatTokens;
        let clear = CollisionWorld::default();
        let player = Vector3::new(0.0, 0.0, 16.0);
        let mut found = false;
        for seed in 1..90 {
            let mut scene = fixture();
            let id = scene
                .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
                .expect("Hound");
            {
                let hound = scene.enemy_mut(id).expect("Hound");
                hound.awareness.mode = EnemyMode::Engage;
                hound.awareness.facing = Vector3::Z;
                hound.cooldown = 0.0;
            }
            scene.world.insert_resource(CombatRng(seed));
            let mut shot_count = 0;
            for _ in 0..70 {
                shot_count += step(&mut scene, player, &clear).len();
                if shot_count == 4 {
                    break;
                }
            }
            if !scene
                .enemy(id)
                .expect("Hound")
                .volley
                .holding_for_followup()
            {
                continue;
            }
            found = true;
            assert_eq!(shot_count, 4);
            assert_eq!(
                scene
                    .world
                    .get_resource::<CombatTokens>()
                    .expect("tokens")
                    .active_count(),
                0
            );
            let mut wall = CollisionWorld::default();
            wall.add(Vector3::new(0.0, 1.0, 8.0), Vector3::new(30.0, 3.0, 0.8));
            for _ in 0..155 {
                assert!(step(&mut scene, player, &wall).is_empty());
            }
            assert!(
                !scene
                    .enemy(id)
                    .expect("Hound")
                    .volley
                    .holding_for_followup()
            );
            assert_eq!(
                scene
                    .world
                    .get_resource::<CombatTokens>()
                    .expect("tokens")
                    .active_count(),
                0
            );
            break;
        }
        assert!(found, "must find a deterministic pending second volley");
    }

    #[test]
    fn hound_gameobject_holds_good_firing_distance_and_does_not_charge_into_melee() {
        let mut mission = fixture();
        let player = Vector3::new(0.0, 0.0, 16.0);
        let id = mission
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("Hound");
        {
            let hound = mission.enemy_mut(id).expect("Enemy Component");
            hound.awareness.mode = EnemyMode::Engage;
            hound.awareness.facing = Vector3::Z;
            hound.cooldown = 0.0;
        }
        let physics = CollisionWorld::default();
        let mut warned = false;
        for _ in 0..85 {
            step(&mut mission, player, &physics);
            let enemy = mission.enemy(id).expect("Enemy Component");
            warned |= enemy.attack.is_telegraphing();
            if matches!(
                enemy.attack.stage,
                AttackStage::Telegraph { .. } | AttackStage::Burst { .. }
            ) {
                assert!(
                    enemy.pos.length() < 0.01,
                    "Hound must hold a stable firing position during its volley"
                );
            }
            assert!(
                enemy.pos.distance(player) >= 7.5,
                "a ranged Hound must not charge into point-blank melee"
            );
        }
        assert!(warned);
    }

    #[test]
    fn hound_gameobject_approaches_and_stabilizes_at_source_ranged_distance() {
        let mut mission = fixture();
        let player = Vector3::new(0.0, 0.0, 30.0);
        let id = mission
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("Hound");
        {
            let hound = mission.enemy_mut(id).expect("Enemy Component");
            hound.awareness.mode = EnemyMode::Engage;
            hound.awareness.facing = Vector3::Z;
            hound.cooldown = 10.0;
        }
        let physics = CollisionWorld::default();
        for _ in 0..190 {
            step(&mut mission, player, &physics);
        }
        let enemy = mission.enemy(id).expect("Hound");
        let distance = enemy.pos.distance(player);
        assert!(
            (8.0..=18.1).contains(&distance),
            "hound should stop to fire at range, distance was {distance}"
        );
        assert!(enemy.pos.z > 12.0);
        assert_eq!(
            mission
                .world
                .get(id)
                .expect("GameObject")
                .transform
                .position,
            enemy.pos
        );
    }

    #[test]
    fn close_but_outside_melee_hound_repositions_before_firing() {
        let mut mission = fixture();
        let player = Vector3::new(0.0, 0.0, 5.0);
        let id = mission
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("Hound");
        {
            let hound = mission.enemy_mut(id).expect("Enemy Component");
            hound.awareness.mode = EnemyMode::Engage;
            hound.awareness.facing = Vector3::Z;
            hound.cooldown = 10.0;
        }
        let physics = CollisionWorld::default();
        for _ in 0..85 {
            step(&mut mission, player, &physics);
        }
        let enemy = mission.enemy(id).expect("Hound");
        assert!(
            enemy.pos.z < -2.0,
            "hound should back out of point-blank gunfighting without a melee lunge"
        );
        assert!(enemy.melee.cooldown <= 0.0);
    }

    #[test]
    fn native_enemy_gameobjects_emit_spaced_source_bursts_after_warning() {
        for (kind, start, expected) in [
            (EnemyKind::Gull, Vector3::new(0.0, 5.0, 0.0), 3),
            (EnemyKind::Hound, Vector3::ZERO, 4),
        ] {
            let mut objects = fixture();
            let player = Vector3::new(0.0, 0.0, 12.0);
            let id = objects.spawn_enemy(kind, start).expect("enemy GameObject");
            let enemy = objects.enemy_mut(id).expect("enemy");
            enemy.awareness.mode = EnemyMode::Engage;
            enemy.awareness.facing = Vector3::Z;
            enemy.cooldown = 0.0;
            let clear = CollisionWorld::default();
            let mut shots = Vec::new();
            let mut saw_warning = false;
            for frame in 0..85 {
                for shot in step(&mut objects, player, &clear) {
                    assert_eq!(
                        matches!(shot.kind, AttackKind::GullBolt),
                        kind == EnemyKind::Gull,
                    );
                    shots.push(frame);
                }
                saw_warning |= objects.enemy(id).expect("enemy").attack.is_telegraphing();
            }
            assert!(saw_warning, "enemy must visually telegraph before firing");
            assert_eq!(shots.len(), expected, "one native burst per enemy");
            assert!(shots[0] >= if kind == EnemyKind::Gull { 33 } else { 30 });
            for pair in shots.windows(2) {
                let gap = pair[1] - pair[0];
                assert!(
                    (6..=9).contains(&gap),
                    "burst shots must be spaced: {shots:?}"
                );
            }
            assert!(objects.enemy(id).expect("enemy").cooldown > 0.0);
        }
    }

    #[test]
    fn a_new_wall_aborts_a_live_telegraph_and_remaining_burst() {
        let mut objects = fixture();
        let id = objects
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let player = Vector3::new(0.0, 0.0, 10.0);
        let enemy = objects.enemy_mut(id).expect("hound");
        enemy.awareness.mode = EnemyMode::Engage;
        enemy.awareness.facing = Vector3::Z;
        enemy.cooldown = 0.0;
        let empty = CollisionWorld::default();
        for _ in 0..8 {
            assert!(step(&mut objects, player, &empty).is_empty());
        }
        assert!(objects.enemy(id).expect("hound").attack.is_telegraphing());
        let mut wall = CollisionWorld::default();
        wall.add(Vector3::new(0.0, 1.0, 4.2), Vector3::new(100.0, 3.0, 0.8));
        for _ in 0..70 {
            assert!(step(&mut objects, player, &wall).is_empty());
        }
        assert_eq!(
            objects.enemy(id).expect("hound").attack.stage,
            crate::actors::attack_cycle::AttackStage::Ready,
        );
    }

    #[test]
    fn obstructing_mid_burst_cancels_followup_shots_without_cover_damage() {
        let mut objects = fixture();
        let player = Vector3::new(0.0, 0.0, 10.0);
        let id = objects
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let enemy = objects.enemy_mut(id).expect("hound");
        enemy.awareness.mode = EnemyMode::Engage;
        enemy.awareness.facing = Vector3::Z;
        enemy.cooldown = 0.0;
        let empty = CollisionWorld::default();
        let mut reached_first_shot = false;
        for _ in 0..80 {
            if !step(&mut objects, player, &empty).is_empty() {
                reached_first_shot = true;
                break;
            }
        }
        assert!(reached_first_shot);
        assert!(matches!(
            objects.enemy(id).expect("hound").attack.stage,
            crate::actors::attack_cycle::AttackStage::Burst { .. }
        ));
        let hound_z = objects.enemy(id).expect("hound").pos.z;
        let mut blocked = CollisionWorld::default();
        blocked.add(
            Vector3::new(0.0, 1.0, (hound_z + player.z) * 0.5),
            Vector3::new(100.0, 3.0, 0.8),
        );
        for _ in 0..90 {
            assert!(step(&mut objects, player, &blocked).is_empty());
        }
        assert_eq!(
            objects.enemy(id).expect("hound").attack.stage,
            crate::actors::attack_cycle::AttackStage::Ready,
        );
    }

    #[test]
    fn death_during_charge_stops_the_owned_weapon_sequence() {
        let mut enemy = Enemy::new(EnemyKind::Gull, Vector3::new(0.0, 5.0, 0.0), 0.0, 0.0);
        enemy.awareness.mode = EnemyMode::Engage;
        enemy.awareness.facing = Vector3::Z;
        let clear = CollisionWorld::default();
        let mut rng = 9001;
        for _ in 0..5 {
            assert!(
                advance_test(
                    &mut enemy,
                    Vector3::new(0.0, 0.0, 10.0),
                    &clear,
                    &mut rng,
                    true
                )
                .is_none()
            );
        }
        assert!(enemy.attack.is_telegraphing());
        assert!(
            advance_test(
                &mut enemy,
                Vector3::new(0.0, 0.0, 10.0),
                &clear,
                &mut rng,
                false
            )
            .is_none()
        );
        assert_eq!(
            enemy.attack.stage,
            crate::actors::attack_cycle::AttackStage::Ready
        );
    }

    #[test]
    fn only_the_telegraph_stage_adds_an_enemy_warning_light() {
        let models = EnemyModels::new(Quality::High);
        for kind in [EnemyKind::Gull, EnemyKind::Hound] {
            let mut enemy = Enemy::new(kind, Vector3::new(0.0, 3.0, 0.0), 0.0, 0.0);
            let skin = models.prefab(kind);
            let mut idle = Scene::default();
            skin.draw(&enemy, true, &mut idle);
            enemy.attack.stage = crate::actors::attack_cycle::AttackStage::Telegraph {
                remaining: kind.attack_pattern().telegraph,
            };
            let mut warned = Scene::default();
            skin.draw(&enemy, true, &mut warned);
            assert_eq!(warned.count(), idle.count() + 1);
            enemy.attack.cancel();
            let mut cancelled = Scene::default();
            skin.draw(&enemy, true, &mut cancelled);
            assert_eq!(cancelled.count(), idle.count());
        }
    }

    #[test]
    fn hitscan_weakpoint_kills_object_owned_enemy() {
        let mut scene = fixture();
        let id = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let hound = scene.enemy_mut(id).unwrap();
        hound.awareness.facing = Vector3::X;
        let (body, aim) = hound.model_pose();
        let optic = hound.optic_point(body, aim);
        let origin = optic + Vector3::X * 4.0 + Vector3::Y * 0.15;
        let direction = (optic - origin).normalize();
        assert!(scene.hit_enemy(origin, direction, 3.0, 70.0).is_none());
        assert!(
            scene
                .hit_enemy(origin + Vector3::Y * 0.45, direction, 10.0, 70.0)
                .is_none()
        );
        let hit = scene.hit_enemy(origin, direction, 10.0, 70.0);
        assert!(hit.is_some_and(|impact| {
            impact.weak && impact.killed && impact.kind == EnemyKind::Hound
        }));
        assert!(
            !scene
                .world
                .get_component::<engine::world::objects::Health>(id)
                .expect("health component")
                .alive()
        );
        assert_eq!(scene.enemy_count(), 0);
    }

    #[test]
    fn hound_routes_around_wall_to_clear_firing_position() {
        use engine::world::navigation::{GridBounds, NavigationGrid};

        use crate::mission::behaviours::StaticNavigation;
        let mut scene = fixture();
        let start = Vector3::new(-4.0, 0.0, 0.0);
        let target = Vector3::new(4.0, 0.0, 0.0);
        let id = scene
            .spawn_enemy(EnemyKind::Hound, start)
            .expect("Hound GameObject");
        scene
            .enemy_mut(id)
            .expect("Hound")
            .awareness
            .hear(start, target);
        let mut cover = CollisionWorld::default();
        cover.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(1.0, 2.0, 8.0));
        let grid = NavigationGrid::new(
            &cover,
            GridBounds {
                min: Vector2::new(-7.0, -7.0),
                max: Vector2::new(7.0, 7.0),
                cell_size: 0.55,
            },
            0.48,
            1.25,
        );
        scene
            .world
            .insert_resource(StaticNavigation(Arc::new(grid)));
        let mut turned = 0.0_f32;
        let mut reached_firing_position = false;
        for _ in 0..650 {
            step(&mut scene, target, &cover);
            let enemy = scene.enemy(id).expect("Hound Component");
            turned = turned.max(enemy.pos.z.abs());
            assert!(!cover.blocked(enemy.pos, 0.48, 1.25));
            assert_eq!(
                scene
                    .world
                    .get(id)
                    .expect("Hound GameObject")
                    .transform
                    .position,
                enemy.pos
            );
            if enemy.awareness.may_attack()
                && (8.0..=18.0).contains(&enemy.pos.distance(target))
                && cover.line_of_sight(enemy.pos + Vector3::Y * 0.95, target + Vector3::Y)
            {
                reached_firing_position = true;
                break;
            }
        }
        assert!(
            turned > 4.0,
            "enemy must travel around a wall, not stay trapped"
        );
        assert!(
            reached_firing_position,
            "Hound failed to route around cover and regain a firing lane: {:?}",
            scene.enemy(id).expect("Hound").pos
        );
    }

    #[test]
    fn search_goal_is_last_known_location_not_unseen_player() {
        let mut enemy = Enemy::new(EnemyKind::Hound, Vector3::ZERO, 0.0, 0.0);
        let reported = Vector3::new(0.0, 0.0, 15.0);
        enemy.awareness.hear(Vector3::ZERO, reported);
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 6.0), Vector3::new(4.0, 2.0, 0.8));
        let unseen_player = Vector3::new(12.0, 0.0, -6.0);
        for _ in 0..45 {
            move_enemy(&mut enemy, unseen_player, &physics, None, 1.0 / 60.0);
        }
        assert!(
            enemy.pos.z >= 0.0,
            "enemy pursuit must use the heard last-known target, not player omniscience"
        );
    }

    #[test]
    fn distant_reinforcement_owns_search_intent() {
        let mut scene = fixture();
        let id = scene
            .spawn_reinforcement(EnemyKind::Gull, Vector3::new(65.0, 7.0, 0.0), Vector3::ZERO)
            .expect("gull");
        assert_eq!(scene.enemy_mode_counts(), [0, 1, 0, 0]);
        assert_eq!(
            scene.enemy(id).expect("gull").awareness.last_known,
            Vector3::ZERO
        );
        let empty = CollisionWorld::default();
        for _ in 0..120 {
            assert!(step(&mut scene, Vector3::ZERO, &empty).is_empty());
        }
        assert!(scene.enemy(id).expect("gull").pos.x < 65.0);
        assert_eq!(scene.enemy_mode_counts(), [0, 1, 0, 0]);
    }

    #[test]
    fn cover_prevents_attacks_but_visibility_restores_them() {
        let mut scene = fixture();
        let id = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let player = Vector3::new(0.0, 0.0, 9.0);
        let mut wall = CollisionWorld::default();
        wall.add(Vector3::new(0.0, 1.0, 4.2), Vector3::new(200.0, 2.0, 0.8));
        scene.alert_enemies(player, 40.0);
        scene.enemy_mut(id).expect("hound").cooldown = 0.0;
        for _ in 0..120 {
            assert!(step(&mut scene, player, &wall).is_empty());
        }
        assert_eq!(scene.enemy_mode_counts(), [0, 1, 0, 0]);
        let clear = CollisionWorld::default();
        let mut attacks = 0;
        for _ in 0..120 {
            attacks += step(&mut scene, player, &clear).len();
        }
        assert!(attacks > 0);
        assert_eq!(scene.enemy_mode_counts(), [0, 0, 1, 0]);
    }

    #[test]
    fn identical_per_object_aware_behaviours_are_deterministic() {
        let simulate = || {
            let mut scene = fixture();
            let first = scene
                .spawn_enemy(EnemyKind::Gull, Vector3::new(-2.0, 5.0, 1.0))
                .expect("gull");
            let second = scene
                .spawn_enemy(EnemyKind::Hound, Vector3::new(3.0, 0.0, 1.0))
                .expect("hound");
            let player = Vector3::new(0.0, 0.0, 11.0);
            scene.alert_enemies(player, 40.0);
            let collision = CollisionWorld::default();
            let mut attacks = Vec::new();
            for frame in 0..360 {
                if frame == 180 {
                    scene.alert_enemies(player, 40.0);
                }
                attacks.extend(
                    step(&mut scene, player, &collision)
                        .into_iter()
                        .map(|attack| (attack.start.to_array(), attack.damage)),
                );
            }
            let modes = scene.enemy_mode_counts();
            let positions = [first, second]
                .into_iter()
                .map(|id| scene.enemy(id).expect("actor").pos.to_array())
                .collect::<Vec<_>>();
            (modes, positions, attacks)
        };
        assert_eq!(simulate(), simulate());
    }

    #[test]
    fn wave_population_is_capped_without_central_enemy_storage() {
        let mut scene = fixture();
        for _ in 0..15 {
            scene.spawn_enemy(EnemyKind::Gull, Vector3::ZERO);
        }
        assert_eq!(scene.enemy_count(), 9);
        assert_eq!(scene.enemy_ids().len(), 9);
    }

    #[test]
    fn enemy_children_own_shared_prefabs_and_reset_invalidates_old_ids() {
        let mut scene = fixture();
        let a = scene
            .spawn_enemy(EnemyKind::Gull, Vector3::new(-2.0, 5.0, 0.0))
            .expect("first gull");
        let b = scene
            .spawn_enemy(EnemyKind::Gull, Vector3::new(2.0, 5.0, 0.0))
            .expect("second gull");
        let h = scene
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        let skin_a = scene
            .world
            .get_component::<EnemySkin>(a)
            .expect("gull visual");
        let skin_b = scene
            .world
            .get_component::<EnemySkin>(b)
            .expect("shared gull visual");
        let skin_h = scene
            .world
            .get_component::<EnemySkin>(h)
            .expect("hound visual");
        assert!(
            Arc::ptr_eq(&skin_a.model, &skin_b.model),
            "Same-class prefabs must share their procedural geometry allocation"
        );
        assert!(
            !Arc::ptr_eq(&skin_a.model, &skin_h.model),
            "Distinct classes require distinct models"
        );
        let parent = scene.world.get(a).expect("gull").parent();
        assert_eq!(parent, scene.world.get(h).expect("hound").parent());
        assert_eq!(scene.enemy_count(), 3);
        scene.reset();
        assert_eq!(scene.enemy_ids().len(), 0);
        for id in [a, b, h] {
            assert!(!scene.world.contains(id));
            assert!(scene.enemy(id).is_none());
        }
        let next = scene
            .spawn_enemy(EnemyKind::Gull, Vector3::ZERO)
            .expect("new gull");
        assert_ne!(next, a, "Generational IDs must reject a stale enemy handle");
        assert_eq!(scene.enemy_count(), 1);
    }

    #[test]
    fn dead_enemy_is_removed_after_its_native_lifecycle() {
        let mut scene = fixture();
        let id = scene
            .spawn_enemy(EnemyKind::Gull, Vector3::new(0.0, 5.0, 0.0))
            .expect("gull");
        assert!(scene.damage_enemy(id, 200.0, 1.0, Vector3::ZERO));
        let empty = CollisionWorld::default();
        for _ in 0..245 {
            step(&mut scene, Vector3::new(0.0, 0.0, 10.0), &empty);
        }
        assert!(scene.enemy(id).is_none());
        assert!(!scene.world.contains(id));
        assert_eq!(scene.enemy_ids().len(), 0);
    }
}
