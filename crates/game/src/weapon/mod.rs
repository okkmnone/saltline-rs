//! Source PAC-9 remains slot 1; four game-owned extra weapons occupy slots 2â€“5.
mod arm_rig;
mod detail;
mod generator;
mod manual_inspect;
pub(crate) mod muzzle_flash;
pub(crate) mod pac9_accessories;
mod pac9_arm;
mod pac9_controls;
mod pac9_fingers;
pub(crate) mod pac9_forearm;
mod pac9_geometry;
mod pac9_hands;
pub(crate) mod pac9_hardware;
pub(crate) mod pac9_hologram;
pub(crate) mod pac9_magazine;
mod pac9_markings;
mod pac9_materials;
pub(crate) mod pac9_mesh;
mod pac9_motion;
mod pac9_optic;
mod pac9_receiver;
mod pac9_view;
mod spec;

#[cfg(test)]
use engine::world::scene::{Color, Primitive};
use engine::{
    assets::pcg::{GeneratedAsset, Quality, generate},
    math::{Matrix4x4, Quaternion, Vector3},
    platform::input::Input,
    world::scene::{Camera, Scene},
};
use generator::WeaponGenerator;
use manual_inspect::ManualInspect;
use pac9_motion::{
    BoltMotion, EMPTY_BOLT_RELEASE_SECONDS, InspectMotion, JumpMotion, LookSway, ReloadPose,
    ShotKick, muzzle_flash_duration, reload_pose,
};
pub use spec::{WEAPON_SPECS, WeaponKind, WeaponSpec};
use winit::keyboard::KeyCode;

const PAC9_EMPTY_RELOAD_SECONDS: f32 = 2.72;
const PAC9_AUTO_RELOAD_DELAY: f32 = 0.32;
const PAC9_ADS_SECONDS: f32 = 0.18;
const PAC9_MAG_INSERT_SECONDS: f32 = 1.345;
const PAC9_MAG_OUT_SECONDS: f32 = 0.47;

/// Browser PAC-9 audio milestones; kept separate from deterministic gameplay events.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum WeaponCue {
    DryFire,
    ReloadStart,
    ReloadMagOut,
    ReloadMagIn,
    ReloadBolt,
}

#[derive(Debug, Clone, Copy)]
struct Magazine {
    rounds: u32,
    reserve: u32,
    cooldown: f32,
    reload_timer: f32,
    reload_total: f32,
    mag_inserted: bool,
    auto_reload_timer: Option<f32>,
    dry_latched: bool,
}

impl Magazine {
    fn new(spec: &WeaponSpec) -> Self {
        Self {
            rounds: spec.magazine,
            reserve: spec.reserve,
            cooldown: 0.0,
            reload_timer: 0.0,
            reload_total: 0.0,
            mag_inserted: false,
            auto_reload_timer: None,
            dry_latched: false,
        }
    }
}

/// Weapon state is stored per class so switching does not refill magazines.
pub struct Weapon {
    selected: WeaponKind,
    expanded_weapons: bool,
    audio_cues: Vec<WeaponCue>,
    magazines: [Magazine; 5],
    models: [GeneratedAsset; 5],
    /// One source PAC-9 right-arm asset, instanced unchanged for all five guns.
    right_arm: GeneratedAsset,
    pub shots: u32,
    pub hits: u32,
    pub kills: u32,
    pub flash: f32,
    pub shot_bloom: f32,
    pac9_heat: f32,
    pac9_flash_duration: f32,
    pac9_burst: u32,
    since_shot: f32,
    trigger_finger: f32,
    pac9_spread: f32,
    pac9_sprint: f32,
    pac9_ads_linear: f32,
    pac9_ads_eased: f32,
    pac9_bob_phase: f32,
    pac9_bob_amplitude: f32,
    pac9_move_axes: Vector3,
    pac9_view_time: f32,
    pac9_bolt: BoltMotion,
    pac9_look_sway: LookSway,
    pac9_jump: JumpMotion,
    pac9_kick: ShotKick,
    pac9_inspect: InspectMotion,
    manual_inspect: ManualInspect,
}

impl Weapon {
    pub fn new() -> Self {
        Self::with_quality(Quality::High)
    }

    pub fn with_quality(quality: Quality) -> Self {
        let magazines = std::array::from_fn(|i| Magazine::new(&WEAPON_SPECS[i]));
        let models = std::array::from_fn(|i| {
            let kind = WeaponKind::ALL[i];
            debug_assert_eq!(WEAPON_SPECS[i].kind, kind);
            generate(&WeaponGenerator { kind }, 1000 + i as u64 * 37, quality)
        });
        let right_arm = arm_rig::right_arm(quality);
        Self {
            selected: WeaponKind::Smg,
            expanded_weapons: false,
            audio_cues: Vec::new(),
            magazines,
            models,
            right_arm,
            shots: 0,
            hits: 0,
            kills: 0,
            flash: 0.0,
            shot_bloom: 0.0,
            pac9_heat: 0.0,
            pac9_flash_duration: 0.0,
            pac9_burst: 0,
            since_shot: 1.0,
            trigger_finger: 0.0,
            pac9_spread: 0.0125,
            pac9_sprint: 0.0,
            pac9_ads_linear: 0.0,
            pac9_ads_eased: 0.0,
            pac9_bob_phase: 0.0,
            pac9_bob_amplitude: 0.0,
            pac9_move_axes: Vector3::ZERO,
            pac9_view_time: 0.0,
            pac9_bolt: BoltMotion::new(),
            pac9_look_sway: LookSway::default(),
            pac9_jump: JumpMotion::new(),
            pac9_kick: ShotKick::default(),
            pac9_inspect: InspectMotion::default(),
            manual_inspect: ManualInspect::default(),
        }
    }

    /// Enable the optional extra archetypes; the playable Saltline app enables all five.
    #[cfg(test)]
    pub(crate) fn model_complexity(&self) -> usize {
        self.models[self.selected.index()].len()
    }

    pub fn enable_expanded_weapons(&mut self) {
        self.expanded_weapons = true;
    }

    pub fn expanded_weapons(&self) -> bool {
        self.expanded_weapons
    }

    pub fn take_audio_cues(&mut self) -> Vec<WeaponCue> {
        std::mem::take(&mut self.audio_cues)
    }

    pub fn selected(&self) -> WeaponKind {
        self.selected
    }

    pub fn spec(&self) -> &'static WeaponSpec {
        WeaponSpec::for_kind(self.selected)
    }

    fn active(&self) -> &Magazine {
        &self.magazines[self.selected.index()]
    }

    fn active_mut(&mut self) -> &mut Magazine {
        &mut self.magazines[self.selected.index()]
    }

    pub fn ammo(&self) -> u32 {
        self.active().rounds
    }

    pub fn reserve(&self) -> u32 {
        self.active().reserve
    }

    pub fn reload_timer(&self) -> f32 {
        self.active().reload_timer
    }

    pub fn is_reloading(&self) -> bool {
        self.reload_timer() > 0.0
    }

    pub fn select(&mut self, kind: WeaponKind) -> bool {
        if kind == self.selected || (!self.expanded_weapons && kind != WeaponKind::Smg) {
            return false;
        }
        self.manual_inspect.cancel();
        self.selected = kind;
        self.flash = 0.0;
        self.shot_bloom = 0.0;
        self.since_shot = 1.0;
        self.trigger_finger = 0.0;
        if kind == WeaponKind::Smg {
            self.pac9_spread = 0.0125;
            self.pac9_heat = 0.0;
            self.pac9_flash_duration = 0.0;
            self.pac9_burst = 0;
            self.pac9_sprint = 0.0;
            self.pac9_ads_linear = 0.0;
            self.pac9_ads_eased = 0.0;
            self.pac9_bob_phase = 0.0;
            self.pac9_bob_amplitude = 0.0;
            self.pac9_move_axes = Vector3::ZERO;
            self.pac9_view_time = 0.0;
            self.pac9_look_sway = LookSway::default();
            self.pac9_jump = JumpMotion::new();
            self.pac9_kick = ShotKick::default();
            self.pac9_inspect = InspectMotion::default();
        }
        true
    }

    /// Advance source PAC-9 sprint readiness and its 0.18-second smoothstep sight transition.
    pub fn update_pac9_stance(&mut self, input: &Input, sprinting: bool, dt: f32) {
        if self.selected != WeaponKind::Smg || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let x = i32::from(input.held(KeyCode::KeyD)) - i32::from(input.held(KeyCode::KeyA));
        let y = i32::from(input.held(KeyCode::KeyW)) - i32::from(input.held(KeyCode::KeyS));
        self.pac9_move_axes = Vector3::new(x as f32, y as f32, 0.0).clamp_length_max(1.0);
        let wants_sprint = sprinting && !input.primary && !input.secondary && !self.is_reloading();
        let target = if wants_sprint { 1.0 } else { 0.0 };
        self.pac9_sprint = target + (self.pac9_sprint - target) * (-9.0 * dt).exp();
        let wants_ads = input.secondary && !self.is_reloading() && self.pac9_sprint < 0.35;
        let ads_step = if wants_ads { dt } else { -dt };
        self.pac9_ads_linear = (self.pac9_ads_linear + ads_step / PAC9_ADS_SECONDS).clamp(0.0, 1.0);
        let x = self.pac9_ads_linear;
        self.pac9_ads_eased = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        self.pac9_look_sway
            .update(input.look, self.pac9_ads_eased, dt);
        self.pac9_kick.advance(dt);
    }

    /// Return source PAC-9 weapon sight progress; other classes use Player ADS unchanged.
    pub fn aim_fraction(&self, player_ads: f32) -> f32 {
        if self.selected == WeaponKind::Smg {
            self.pac9_ads_eased
        } else {
            player_ads
        }
    }

    /// Advance camera-local breathing even while the deploy card blocks weapon input.
    pub fn advance_pac9_view_time(&mut self, dt: f32) {
        if self.selected == WeaponKind::Smg && dt.is_finite() && dt > 0.0 {
            self.pac9_view_time += dt;
        }
    }

    /// Animate the original PAC-9's first-person motion without shifting gameplay aim.
    pub fn update_pac9_view_bob(&mut self, speed: f32, grounded: bool, dt: f32) {
        if self.selected != WeaponKind::Smg || !dt.is_finite() || dt <= 0.0 || !speed.is_finite() {
            return;
        }
        let target = if grounded {
            (speed / 3.6).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.pac9_bob_amplitude = target + (self.pac9_bob_amplitude - target) * (-8.0 * dt).exp();
        if grounded && speed > 0.3 {
            self.pac9_bob_phase += dt * (5.2 + speed * 1.55);
        }
    }

    fn pac9_view_bob(&self) -> (f32, f32) {
        if self.selected != WeaponKind::Smg {
            return (0.0, 0.0);
        }
        let phase = self.pac9_bob_phase;
        let factor = self.pac9_bob_amplitude
            * (1.0 - self.pac9_ads_eased * 0.88)
            * (1.0 + self.pac9_sprint * 1.4);
        let lateral = phase.sin() * 0.006 * factor;
        let vertical = ((2.0 * phase).sin() * 0.0042
            - (0.5 + 0.5 * (2.0 * phase + 0.6).cos()).powi(4) * 0.0048)
            * factor;
        (lateral, vertical)
    }

    /// Source dm() couples translational gait with small pitch/yaw/roll.
    fn pac9_gait_pose(&self, ads: f32) -> ReloadPose {
        if self.selected != WeaponKind::Smg {
            return ReloadPose::default();
        }
        let phase = self.pac9_bob_phase;
        let amplitude =
            self.pac9_bob_amplitude * (1.0 - ads * 0.88) * (1.0 + self.pac9_sprint * 1.4);
        let x = self.pac9_move_axes.x * (1.0 - ads);
        let forward = self.pac9_move_axes.y * (1.0 - ads) * (1.0 - self.pac9_sprint);
        ReloadPose {
            translation: Vector3::new(-x * 0.004, 0.0, forward * 0.004),
            rotation: Vector3::new(
                (2.0 * phase + 0.5).sin() * 0.008 * amplitude,
                phase.sin() * 0.01 * amplitude,
                phase.sin() * 0.014 * amplitude - x * 0.035,
            ),
        }
    }

    /// Apply source launch and impact camera-independent inertia to the PAC-9 only.
    pub fn update_pac9_jump(&mut self, vertical_velocity: f32, grounded: bool, dt: f32) {
        if self.selected == WeaponKind::Smg {
            self.pac9_jump.update(vertical_velocity, grounded, dt);
        }
    }

    /// Add a view-only firing kick, without spending combat RNG or changing authoritative aim.
    pub fn record_pac9_firing_kick(&mut self, ads: f32, crouching: bool) {
        if self.selected == WeaponKind::Smg {
            self.pac9_kick.on_shot(ads, crouching, self.shots);
        }
    }

    /// Advance source idle inspection unchanged unless the optional G action
    /// is requested. Manual inspection is shared by every weapon archetype.
    pub fn update_pac9_inspection(&mut self, input: &Input, speed: f32, dt: f32) {
        if !speed.is_finite() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let combat = Self::manual_inspect_blocked(input)
            || self.is_reloading()
            || self.flash > 0.0
            || speed > 0.2
            || (self.selected == WeaponKind::Smg
                && (self.pac9_sprint > 0.1 || self.pac9_ads_linear > 0.02));
        if combat {
            self.manual_inspect.cancel();
        } else if input.pressed(KeyCode::KeyG) && !self.manual_inspect.active() {
            let from = if self.selected == WeaponKind::Smg {
                let pose = self.pac9_inspect.pose();
                self.pac9_inspect = InspectMotion::default();
                pose
            } else {
                ReloadPose::default()
            };
            self.manual_inspect.start(from);
        } else {
            self.manual_inspect.advance(dt);
        }
        if self.selected == WeaponKind::Smg {
            let busy = input.primary
                || input.secondary
                || self.is_reloading()
                || speed > 0.2
                || (input.look.0.abs() + input.look.1.abs()) * 0.0022 > 0.002
                || self.pac9_sprint > 0.1;
            self.pac9_inspect
                .advance(dt, busy || self.manual_inspect.active());
        }
    }

    /// Cancel only the extension, preserving all source view and combat state.
    pub(crate) fn cancel_manual_inspection(&mut self) {
        self.manual_inspect.cancel();
    }

    #[cfg(test)]
    pub(crate) fn is_manually_inspecting(&self) -> bool {
        self.manual_inspect.active()
    }

    fn manual_inspect_blocked(input: &Input) -> bool {
        input.primary
            || input.primary_pressed
            || input.secondary
            || input.pressed(KeyCode::KeyR)
            || input.pressed(KeyCode::KeyP)
            || [
                KeyCode::KeyW,
                KeyCode::KeyA,
                KeyCode::KeyS,
                KeyCode::KeyD,
                KeyCode::Space,
                KeyCode::ShiftLeft,
                KeyCode::ShiftRight,
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
                KeyCode::Escape,
            ]
            .into_iter()
            .any(|key| input.held(key) || input.pressed(key))
            || [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
                KeyCode::Digit5,
                KeyCode::Numpad1,
                KeyCode::Numpad2,
                KeyCode::Numpad3,
                KeyCode::Numpad4,
                KeyCode::Numpad5,
            ]
            .into_iter()
            .any(|key| input.pressed(key))
    }

    /// Advance the original PAC-9's movement, ADS and bloom spread cone.
    pub fn update_spread(
        &mut self,
        ads: f32,
        speed: f32,
        grounded: bool,
        crouching: bool,
        dt: f32,
    ) {
        if self.selected != WeaponKind::Smg || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let ads = ads.clamp(0.0, 1.0);
        let blend = |hip: f32, aimed: f32| hip + (aimed - hip) * ads;
        let motion = (speed / 6.0).clamp(0.0, 1.0);
        let target = blend(0.0125, 0.0012)
            + motion * blend(0.013, 0.004)
            + self.shot_bloom * blend(0.0065, 0.0022)
            + if grounded { 0.0 } else { 0.022 }
            - if crouching { 0.002 * (1.0 - ads) } else { 0.0 };
        self.pac9_spread = target + (self.pac9_spread - target) * (-18.0 * dt).exp();
    }

    /// The PAC-9 uses its own smoothed cone; optional weapon classes keep their tuning.
    pub fn shot_spread(&self, ads: f32) -> f32 {
        if self.selected == WeaponKind::Smg {
            self.pac9_spread
        } else {
            self.spec().spread * (1.0 + self.shot_bloom * 0.9) * (1.0 - ads * 0.75)
        }
    }

    /// Sample the source PAC-9's uniform-area circular cone using two deterministic draws.
    pub fn shot_offsets(&self, angle_sample: f32, radius_sample: f32, ads: f32) -> (f32, f32) {
        let spread = self.shot_spread(ads);
        if self.selected == WeaponKind::Smg {
            let angle = angle_sample * std::f32::consts::TAU;
            let radius = spread.tan() * radius_sample.sqrt();
            (angle.cos() * radius, angle.sin() * radius)
        } else {
            (
                (angle_sample - 0.5) * spread,
                (radius_sample - 0.5) * spread,
            )
        }
    }

    /// Source PAC-9 burst recoil drops after nine shots, with ADS and crouch damping.
    pub fn recoil_impulse(&self, ads: f32, crouching: bool) -> f32 {
        if self.selected != WeaponKind::Smg {
            return self.spec().recoil * (1.0 - ads * 0.45);
        }
        let stance = (1.0 - ads.clamp(0.0, 1.0) * 0.45) * if crouching { 0.85 } else { 1.0 };
        let burst = if self.pac9_burst <= 9 { 1.0 } else { 0.38 };
        0.0068 * stance * burst
    }

    /// View-only firing shake; direction and collision aim remain authoritative.
    pub fn firing_shake(&self, ads: f32, crouching: bool) -> f32 {
        if self.selected != WeaponKind::Smg {
            return 0.0;
        }
        let stance = (1.0 - ads.clamp(0.0, 1.0) * 0.45) * if crouching { 0.85 } else { 1.0 };
        0.12 * stance
    }

    pub fn start_reload(&mut self) {
        self.manual_inspect.cancel();
        let spec = *self.spec();
        let mag = self.active_mut();
        if mag.reload_timer > 0.0 || mag.rounds >= spec.magazine || mag.reserve == 0 {
            return;
        }
        mag.auto_reload_timer = None;
        mag.reload_timer = if spec.kind == WeaponKind::Smg && mag.rounds == 0 {
            PAC9_EMPTY_RELOAD_SECONDS
        } else {
            spec.reload_seconds
        };
        mag.reload_total = mag.reload_timer;
        mag.mag_inserted = false;
        if spec.kind == WeaponKind::Smg {
            self.audio_cues.push(WeaponCue::ReloadStart);
        }
    }

    pub fn update(&mut self, input: &Input, dt: f32, allowed: bool) -> bool {
        for (slot, (key, keypad)) in [
            (KeyCode::Digit1, KeyCode::Numpad1),
            (KeyCode::Digit2, KeyCode::Numpad2),
            (KeyCode::Digit3, KeyCode::Numpad3),
            (KeyCode::Digit4, KeyCode::Numpad4),
            (KeyCode::Digit5, KeyCode::Numpad5),
        ]
        .into_iter()
        .enumerate()
        {
            if input.pressed(key) || input.pressed(keypad) {
                let kind = WeaponKind::from_slot(slot).expect("valid weapon shortcut");
                self.select(kind);
            }
        }
        self.pac9_bolt.advance(dt);
        self.flash = (self.flash - dt).max(0.0);
        if self.selected != WeaponKind::Smg {
            self.shot_bloom = (self.shot_bloom - dt * 1.5).max(0.0);
            self.pac9_heat = (self.pac9_heat - dt * 0.2).max(0.0);
        }
        self.since_shot += dt;
        if dt.is_finite() && dt > 0.0 {
            // Browser kn(finger, fire && !reload && sprintT < .45, 30, dt).
            let trigger_target = input.primary
                && allowed
                && !self.is_reloading()
                && (self.selected != WeaponKind::Smg || self.pac9_sprint < 0.45);
            let target = if trigger_target { 1.0 } else { 0.0 };
            self.trigger_finger = target + (self.trigger_finger - target) * (-30.0 * dt).exp();
        }
        if self.since_shot > 0.24 {
            self.pac9_burst = 0;
        }
        let mut pac9_reload_completed = false;
        let mut milestones = Vec::new();
        for (mag, spec) in self.magazines.iter_mut().zip(WEAPON_SPECS.iter()) {
            mag.cooldown = (mag.cooldown - dt).max(if spec.kind == WeaponKind::Smg {
                -0.001
            } else {
                0.0
            });
            if let Some(remaining) = mag.auto_reload_timer {
                if remaining <= dt {
                    mag.auto_reload_timer = None;
                    if mag.rounds == 0 && mag.reserve > 0 && mag.reload_timer <= 0.0 {
                        mag.reload_timer = if spec.kind == WeaponKind::Smg {
                            PAC9_EMPTY_RELOAD_SECONDS
                        } else {
                            spec.reload_seconds
                        };
                        mag.reload_total = mag.reload_timer;
                        mag.mag_inserted = false;
                        if spec.kind == WeaponKind::Smg {
                            milestones.push(WeaponCue::ReloadStart);
                        }
                    }
                } else {
                    mag.auto_reload_timer = Some(remaining - dt);
                }
            }
            if mag.reload_timer > 0.0 {
                let previous = mag.reload_total - mag.reload_timer;
                mag.reload_timer -= dt;
                let elapsed = mag.reload_total - mag.reload_timer;
                if spec.kind == WeaponKind::Smg {
                    if previous < PAC9_MAG_OUT_SECONDS && elapsed >= PAC9_MAG_OUT_SECONDS {
                        milestones.push(WeaponCue::ReloadMagOut);
                    }
                    if previous < PAC9_MAG_INSERT_SECONDS && elapsed >= PAC9_MAG_INSERT_SECONDS {
                        milestones.push(WeaponCue::ReloadMagIn);
                    }
                    if mag.reload_total == PAC9_EMPTY_RELOAD_SECONDS
                        && previous < EMPTY_BOLT_RELEASE_SECONDS
                        && elapsed >= EMPTY_BOLT_RELEASE_SECONDS
                    {
                        milestones.push(WeaponCue::ReloadBolt);
                    }
                }
                if !mag.mag_inserted
                    && (mag.reload_timer <= 0.0
                        || (spec.kind == WeaponKind::Smg
                            && mag.reload_total - mag.reload_timer >= PAC9_MAG_INSERT_SECONDS))
                {
                    let loaded = (spec.magazine - mag.rounds).min(mag.reserve);
                    mag.rounds += loaded;
                    mag.reserve -= loaded;
                    mag.mag_inserted = true;
                }
                if mag.reload_timer <= 0.0 {
                    pac9_reload_completed |= spec.kind == WeaponKind::Smg;
                    mag.reload_timer = 0.0;
                    mag.reload_total = 0.0;
                }
            }
        }
        self.audio_cues.extend(milestones);
        let pac9_mag = &self.magazines[WeaponKind::Smg.index()];
        if pac9_reload_completed
            || (pac9_mag.reload_total > 0.0
                && pac9_mag.reload_total - pac9_mag.reload_timer
                    >= if pac9_mag.reload_total == PAC9_EMPTY_RELOAD_SECONDS {
                        EMPTY_BOLT_RELEASE_SECONDS
                    } else {
                        PAC9_MAG_INSERT_SECONDS
                    })
        {
            self.pac9_bolt.release();
        }
        if self.selected == WeaponKind::Smg && (!input.primary || !allowed) {
            self.active_mut().dry_latched = false;
        }
        let fired = self.try_trigger(input, allowed);
        // Combat always wins, including automatic reloads started within this tick.
        if self.manual_inspect.active()
            && (!allowed || Self::manual_inspect_blocked(input) || self.is_reloading() || fired)
        {
            self.manual_inspect.cancel();
        }
        if self.selected == WeaponKind::Smg {
            self.shot_bloom = (self.shot_bloom - dt * 1.5).max(0.0);
            self.pac9_heat = (self.pac9_heat - dt * 0.2).max(0.0);
        }
        fired
    }

    fn try_trigger(&mut self, input: &Input, allowed: bool) -> bool {
        if input.pressed(KeyCode::KeyR) {
            self.start_reload();
            return false;
        }
        let spec = *self.spec();
        if !allowed
            || !(input.primary || input.primary_pressed)
            || (spec.kind == WeaponKind::Smg && self.pac9_sprint >= 0.45)
            || (!spec.automatic && !input.primary_pressed)
        {
            return false;
        }
        let mag = self.active_mut();
        if mag.reload_timer > 0.0
            || mag.cooldown
                > if spec.kind == WeaponKind::Smg {
                    1e-8
                } else {
                    0.0
                }
        {
            return false;
        }
        if mag.rounds == 0 {
            if spec.kind == WeaponKind::Smg {
                if !mag.dry_latched {
                    mag.dry_latched = true;
                    if mag.reserve > 0 {
                        mag.auto_reload_timer = Some(PAC9_AUTO_RELOAD_DELAY);
                    }
                    self.audio_cues.push(WeaponCue::DryFire);
                }
            } else {
                self.start_reload();
            }
            return false;
        }
        mag.rounds -= 1;
        let magazine_empty = mag.rounds == 0;
        mag.cooldown = if spec.kind == WeaponKind::Smg {
            mag.cooldown + 60.0 / spec.rpm
        } else {
            60.0 / spec.rpm
        };
        self.shots += 1;
        self.since_shot = 0.0;
        if spec.kind == WeaponKind::Smg {
            self.pac9_bolt.on_shot(magazine_empty);
            self.pac9_burst += 1;
        }
        self.flash = if spec.kind == WeaponKind::Smg {
            self.pac9_flash_duration = muzzle_flash_duration(self.shots);
            self.pac9_flash_duration
        } else {
            0.055
        };
        self.shot_bloom = (self.shot_bloom
            + if spec.kind == WeaponKind::Smg {
                self.pac9_heat = (self.pac9_heat + 0.05).min(1.3);
                0.17
            } else if spec.pellets > 1 {
                0.65
            } else {
                0.20
            })
        .min(1.0);
        true
    }

    /// Shared gun-space pose used by both the instanced mesh and its surface GUI.
    fn manual_inspect_visible(&self, ads: f32, running: bool) -> bool {
        self.manual_inspect.active()
            && ads <= 0.02
            && !running
            && !self.is_reloading()
            && self.flash <= 0.0
    }

    fn viewmodel_transform(&self, camera: Camera, ads: f32, running: bool) -> Matrix4x4 {
        self.viewmodel_transform_inner(camera, ads, running, true)
    }

    fn viewmodel_transform_inner(
        &self,
        camera: Camera,
        ads: f32,
        running: bool,
        include_manual: bool,
    ) -> Matrix4x4 {
        let root = Quaternion::from_rotation_y(camera.yaw)
            * Quaternion::from_rotation_x(camera.pitch)
            * Quaternion::from_rotation_z(camera.roll);
        let (bob_x, bob_y) = self.pac9_view_bob();
        let breathing = pac9_view::breathing(self.pac9_view_time, ads);
        let gait = self.pac9_gait_pose(ads);
        let reload = if self.selected == WeaponKind::Smg && self.is_reloading() {
            let mag = self.active();
            reload_pose(
                mag.reload_total - mag.reload_timer,
                mag.reload_total,
                mag.reload_total == PAC9_EMPTY_RELOAD_SECONDS,
            )
        } else {
            ReloadPose::default()
        };
        let look_sway = if self.selected == WeaponKind::Smg {
            self.pac9_look_sway.pose()
        } else {
            ReloadPose::default()
        };
        let jump = if self.selected == WeaponKind::Smg {
            self.pac9_jump.pose()
        } else {
            ReloadPose::default()
        };
        let kick = if self.selected == WeaponKind::Smg {
            self.pac9_kick.pose()
        } else {
            ReloadPose::default()
        };
        let inspect = if self.manual_inspect.active() {
            if include_manual && self.manual_inspect_visible(ads, running) {
                self.manual_inspect.pose(self.selected)
            } else {
                ReloadPose::default()
            }
        } else if self.selected == WeaponKind::Smg {
            self.pac9_inspect.pose()
        } else {
            ReloadPose::default()
        };
        // One camera-space anchor and one pair of source hand datums are shared
        // by every weapon. Optional receivers/forends are fitted to the arms,
        // rather than moving the same sleeve deeper into perspective.
        let base = pac9_view::pose(
            ads,
            if self.selected == WeaponKind::Smg {
                self.pac9_sprint
            } else {
                0.0
            },
        );
        let eye_offset = base.translation
            + breathing.translation
            + Vector3::new(bob_x, bob_y, 0.0)
            + gait.translation
            + reload.translation
            + look_sway.translation
            + jump.translation
            + kick.translation
            + inspect.translation;
        let mut anchor = camera.eye + root * eye_offset;
        let old_reload_roll = if self.selected != WeaponKind::Smg && self.is_reloading() {
            0.40
        } else {
            0.0
        };
        let roll = old_reload_roll
            + if running && self.selected != WeaponKind::Smg {
                0.04
            } else {
                0.0
            };
        let pose_rotation = base.rotation
            + breathing.rotation
            + gait.rotation
            + reload.rotation
            + look_sway.rotation
            + jump.rotation
            + kick.rotation
            + inspect.rotation;
        let rotation = root
            * Quaternion::from_rotation_y(pose_rotation.y)
            * Quaternion::from_rotation_x(pose_rotation.x)
            * Quaternion::from_rotation_z(pose_rotation.z + roll);
        if include_manual && self.manual_inspect_visible(ads, running) {
            let weight = self.manual_inspect.release_weight();
            if weight > 0.0 {
                // The receiver rotates around the right grip rather than
                // orbiting around an arbitrary origin during one-hand motion.
                let rest = pose_rotation - inspect.rotation;
                let rest_rotation = root
                    * Quaternion::from_rotation_y(rest.y)
                    * Quaternion::from_rotation_x(rest.x)
                    * Quaternion::from_rotation_z(rest.z + roll);
                let grip = Vector3::new(0.0, -0.1, 0.073);
                anchor += (rest_rotation * grip - rotation * grip) * weight;
            }
        }
        Matrix4x4::from_rotation_translation(rotation, anchor)
    }

    pub fn draw(&self, scene: &mut Scene, camera: Camera, ads: f32, running: bool) {
        let original_lengths = std::array::from_fn(|index| scene.instances[index].len());
        let world = self.viewmodel_transform(camera, ads, running);
        if self.selected == WeaponKind::Smg {
            pac9_hologram::draw(scene, world);
        }
        self.models[self.selected.index()].instance(scene, world);
        if self.selected == WeaponKind::Smg {
            let mag = self.active();
            let elapsed = if mag.reload_timer > 0.0 {
                mag.reload_total - mag.reload_timer
            } else {
                0.0
            };
            pac9_magazine::draw(scene, world, elapsed);
        }
        let mag = self.active();
        let elapsed = if mag.reload_timer > 0.0 {
            mag.reload_total - mag.reload_timer
        } else {
            0.0
        };
        arm_rig::draw(
            scene,
            &self.right_arm,
            world,
            self.selected,
            arm_rig::ArmAnimation {
                trigger_finger: self.trigger_finger,
                reload_elapsed: elapsed,
                reload_duration: self.spec().reload_seconds,
                empty_reload: mag.reload_total == PAC9_EMPTY_RELOAD_SECONDS,
                inspection_hand: if self.manual_inspect_visible(ads, running) {
                    self.manual_inspect.support_hand(
                        world,
                        self.viewmodel_transform_inner(camera, ads, running, false),
                    )
                } else {
                    None
                },
            },
        );
        if self.selected == WeaponKind::Smg {
            let manual = if mag.reload_total == PAC9_EMPTY_RELOAD_SECONDS {
                pac9_motion::reload_bolt_travel(elapsed)
            } else {
                0.0
            };
            pac9_geometry::draw_bolt(scene, world, self.pac9_bolt.travel().max(manual));
        }
        // The source emits a very short irregular combustion cone, not an
        // orange emissive rubber sphere which shrinks until heat decays.
        // All five classes reuse the source additive flash geometry.
        muzzle_flash::draw(
            scene,
            world,
            muzzle_flash::FlashState {
                kind: self.selected,
                muzzle_z: WeaponGenerator::muzzle_z(self.selected),
                remaining: self.flash,
                duration: if self.selected == WeaponKind::Smg {
                    self.pac9_flash_duration
                } else {
                    0.055
                },
                ads,
                shot_id: self.shots,
                sample_dt: if self.selected == WeaponKind::Smg {
                    (1.0_f32 / 60.0).min(self.pac9_flash_duration * 0.5)
                } else {
                    0.0
                },
                heat: if self.selected == WeaponKind::Smg {
                    self.pac9_heat
                } else {
                    0.0
                },
            },
        );
        scene.mark_viewmodel(original_lengths);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_inspection_animates_all_five_weapons_and_returns_to_exact_rest() {
        let mut weapon = Weapon::new();
        weapon.enable_expanded_weapons();
        let camera = crate::actors::player::Player::new().camera();
        let dt = 1.0 / 60.0;
        for kind in WeaponKind::ALL {
            weapon.select(kind);
            let base = weapon.viewmodel_transform(camera, 0.0, false);
            let counters = (
                weapon.ammo(),
                weapon.reserve(),
                weapon.shots,
                weapon.hits,
                weapon.kills,
            );
            let mut g = Input::default();
            g.set_key(KeyCode::KeyG, true);
            weapon.update_pac9_inspection(&g, 0.0, dt);
            assert!(weapon.is_manually_inspecting());
            assert_eq!(weapon.viewmodel_transform(camera, 0.0, false), base);
            g.end_frame();
            for _ in 0..66 {
                weapon.update_pac9_inspection(&g, 0.0, dt);
            }
            assert!(weapon.manual_inspect.pose(kind).rotation.z < -0.35);
            assert_ne!(weapon.viewmodel_transform(camera, 0.0, false), base);
            for _ in 0..70 {
                weapon.update_pac9_inspection(&g, 0.0, dt);
            }
            assert!(weapon.manual_inspect.pose(kind).rotation.z > 0.25);
            for _ in 0..106 {
                weapon.update_pac9_inspection(&g, 0.0, dt);
            }
            assert!(!weapon.is_manually_inspecting());
            assert_eq!(weapon.viewmodel_transform(camera, 0.0, false), base);
            assert_eq!(
                (
                    weapon.ammo(),
                    weapon.reserve(),
                    weapon.shots,
                    weapon.hits,
                    weapon.kills
                ),
                counters
            );
            assert!(weapon.take_audio_cues().is_empty());
        }
    }

    #[test]
    fn one_handed_inspection_preserves_wrist_alignment_and_regrips_all_five_weapons() {
        let mut weapon = Weapon::new();
        weapon.enable_expanded_weapons();
        let camera = crate::actors::player::Player::new().camera();
        let dt = 1.0 / 60.0;
        let matrices = |scene: &Scene, primitive: Primitive| {
            scene.instances[primitive.index()]
                .iter()
                .map(|part| Matrix4x4::from_cols_array_2d(&part.model))
                .collect::<Vec<_>>()
        };
        let position = |m: Matrix4x4| m.w_axis.truncate();
        let wrist = Vector3::Z * pac9_forearm::WRIST_PIVOT;
        for kind in WeaponKind::ALL {
            weapon.select(kind);
            let mut baseline = Scene::default();
            weapon.draw(&mut baseline, camera, 0.0, false);
            let rest = matrices(&baseline, Primitive::CustomB);
            assert_eq!(rest.len(), 2);
            let mut prior = position(rest[1]);
            let mut parked = None;
            weapon.manual_inspect.start(ReloadPose::default());
            for tick in 0..=240 {
                let t = tick as f32 * dt;
                let mut scene = Scene::default();
                weapon.draw(&mut scene, camera, 0.0, false);
                let palms = matrices(&scene, Primitive::CustomB);
                let sleeves = matrices(&scene, Primitive::CustomA);
                let cuffs = [
                    matrices(&scene, Primitive::CustomN)[0],
                    matrices(&scene, Primitive::CustomJ)[0],
                ];
                assert_eq!(palms.len(), 2);
                assert_eq!(sleeves.len(), 2);
                assert_eq!(
                    scene.count(),
                    baseline.count(),
                    "no new/hidden geometry: {kind:?}"
                );
                let world = weapon.viewmodel_transform(camera, 0.0, false);
                let expected = world * pac9_arm::right_group_transform();
                assert!(
                    palms[0].abs_diff_eq(expected, 1e-5),
                    "right hand grip remains rigid: {kind:?}"
                );
                assert!(
                    position(palms[1]).distance(prior) < 0.04,
                    "hand jump {kind:?} at {t}"
                );
                prior = position(palms[1]);
                for index in 0..2 {
                    assert!(
                        sleeves[index]
                            .transform_point3(wrist)
                            .distance(palms[index].transform_point3(wrist))
                            < 1e-5,
                        "wrist seam {kind:?} {index} at {t}"
                    );
                    assert!(
                        cuffs[index]
                            .w_axis
                            .truncate()
                            .distance(position(palms[index]))
                            < 1e-5
                    );
                    assert!((sleeves[index].z_axis.length() - 1.0).abs() < 1e-5);
                }
                let digits = &scene.instances[Primitive::DeformedTube.index()];
                assert_eq!(
                    digits.len(),
                    baseline.instances[Primitive::DeformedTube.index()].len()
                );
                for (index, profile) in pac9_fingers::FINGERS.iter().enumerate() {
                    let joint = |j: usize| {
                        Vector3::from_array(
                            digits[index].model[j][..3].try_into().expect("joint xyz"),
                        )
                    };
                    for (seg, length) in profile.lengths.iter().enumerate() {
                        assert!((joint(seg).distance(joint(seg + 1)) - length).abs() < 1e-5);
                    }
                }
                assert!(
                    scene.instances.iter().flatten().all(|part| part
                        .model
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite()))
                );
                if tick == 28 {
                    assert!(position(palms[1]).distance(position(rest[1])) > 0.17);
                    assert!(weapon.manual_inspect.pose(kind).rotation.z.abs() < 0.01);
                    parked = Some(position(palms[1]));
                    assert_ne!(
                        digits[0].model,
                        baseline.instances[Primitive::DeformedTube.index()][0].model
                    );
                }
                if tick == 66 || tick == 136 {
                    assert!(
                        position(palms[1]).distance(parked.expect("hand released")) < 1e-5,
                        "support hand should not rotate with gun: {kind:?}"
                    );
                    assert!(weapon.manual_inspect.pose(kind).rotation.z.abs() > 0.55);
                }
                if tick == 240 {
                    assert!(!weapon.manual_inspect.active());
                    for (actual, expected) in scene.instances.iter().zip(&baseline.instances) {
                        assert!(
                            actual
                                .iter()
                                .zip(expected.iter())
                                .all(|(a, b)| a.model == b.model),
                            "every arm and weapon transform returns to exact rest: {kind:?}"
                        );
                    }
                }
                weapon.manual_inspect.advance(dt);
            }
        }
    }

    #[test]
    fn manual_inspection_never_blocks_combat_or_other_controls() {
        let mut weapon = Weapon::new();
        let mut control = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        let dt = 1.0 / 60.0;
        let start = |weapon: &mut Weapon| {
            let mut g = Input::default();
            g.set_key(KeyCode::KeyG, true);
            weapon.update_pac9_inspection(&g, 0.0, dt);
            for _ in 0..45 {
                weapon.update_pac9_inspection(&Input::default(), 0.0, dt);
            }
            assert!(weapon.is_manually_inspecting());
        };
        start(&mut weapon);
        let mut fire = Input::default();
        fire.primary = true;
        fire.primary_pressed = true;
        assert!(weapon.update(&fire, dt, true));
        assert!(control.update(&fire, dt, true));
        assert!(!weapon.is_manually_inspecting());
        assert_eq!(weapon.ammo(), control.ammo());
        assert_eq!(weapon.shots, control.shots);
        assert_eq!(weapon.flash, control.flash);
        assert_eq!(weapon.shot_bloom, control.shot_bloom);
        assert_eq!(
            weapon.viewmodel_transform(camera, 0.0, false),
            control.viewmodel_transform(camera, 0.0, false)
        );
        weapon.update(&Input::default(), 0.1, true);
        control.update(&Input::default(), 0.1, true);
        start(&mut weapon);
        let mut reload = Input::default();
        reload.set_key(KeyCode::KeyR, true);
        assert_eq!(
            weapon.update(&reload, dt, true),
            control.update(&reload, dt, true)
        );
        assert_eq!(weapon.reload_timer(), control.reload_timer());
        assert_eq!(weapon.take_audio_cues(), control.take_audio_cues());
        assert!(!weapon.is_manually_inspecting());
        let mut g = Input::default();
        g.set_key(KeyCode::KeyG, true);
        weapon.update_pac9_inspection(&g, 0.0, dt);
        assert!(!weapon.is_manually_inspecting());
        let mut fresh = Weapon::new();
        fresh.enable_expanded_weapons();
        for key in [
            KeyCode::KeyW,
            KeyCode::Space,
            KeyCode::ShiftLeft,
            KeyCode::Digit2,
            KeyCode::KeyP,
        ] {
            start(&mut fresh);
            let mut interruption = Input::default();
            interruption.set_key(key, true);
            fresh.update_pac9_inspection(&interruption, 0.0, dt);
            assert!(!fresh.is_manually_inspecting());
        }
        start(&mut fresh);
        let mut aim = Input::default();
        aim.secondary = true;
        fresh.update_pac9_inspection(&aim, 0.0, dt);
        assert!(!fresh.is_manually_inspecting());
        start(&mut fresh);
        assert!(fresh.select(WeaponKind::Rifle));
        assert!(!fresh.is_manually_inspecting());
    }

    #[test]
    fn no_g_input_retains_original_idle_inspection_curve() {
        let mut weapon = Weapon::new();
        let mut source = InspectMotion::default();
        let dt = 1.0 / 60.0;
        for tick in 0..1900 {
            let mut input = Input::default();
            let busy = tick == 1600;
            input.look.0 = if busy { 5.0 } else { 0.0 };
            source.advance(dt, busy);
            weapon.update_pac9_inspection(&input, 0.0, dt);
            assert!(!weapon.is_manually_inspecting());
            assert_eq!(
                weapon.pac9_inspect.pose().translation,
                source.pose().translation
            );
            assert_eq!(weapon.pac9_inspect.pose().rotation, source.pose().rotation);
        }
    }

    #[test]
    fn pac9_trigger_index_stays_curled_while_held_and_relaxes_on_release() {
        let mut weapon = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        let finger_and_palm = |weapon: &Weapon| {
            let mut scene = Scene::default();
            weapon.draw(&mut scene, camera, 0.0, false);
            let finger_tip = scene.instances[Primitive::DeformedTube.index()]
                .last()
                .expect("last skinned digit is the right trigger index")
                .model[3];
            let finger = Vector3::new(finger_tip[0], finger_tip[1], finger_tip[2]);
            let palm = Matrix4x4::from_cols_array_2d(
                &scene.instances[Primitive::CustomB.index()]
                    .first()
                    .expect("right-hand source palm mesh")
                    .model,
            )
            .w_axis
            .truncate();
            (finger, palm)
        };

        let rest = finger_and_palm(&weapon);
        let mut trigger = Input::default();
        trigger.primary = true;
        assert!(weapon.update(&trigger, 1.0 / 60.0, true));
        let held = finger_and_palm(&weapon);
        weapon.update(&trigger, 0.10, true);
        let held_again = finger_and_palm(&weapon);
        assert!(held.0.distance(rest.0) > 0.005);
        assert!(held_again.0.distance(rest.0) > 0.005);
        assert!(held_again.1.distance(rest.1) < 1e-5);
        assert!(
            held_again.0.distance(rest.0) > held.0.distance(rest.0),
            "the finger should continue moving into the held-trigger pose"
        );
        weapon.update(&trigger, 0.10, true);
        let held_stable = finger_and_palm(&weapon);
        assert!(
            held_stable.0.distance(held_again.0) < 0.005,
            "the finger should settle and remain curled while the trigger stays down"
        );

        weapon.update(&Input::default(), 0.20, true);
        let recovered = finger_and_palm(&weapon);
        assert!(recovered.0.distance(rest.0) < 0.0005);
        assert!(recovered.1.distance(rest.1) < 1e-5);
    }
    #[test]
    fn reloading_pac9_moves_only_the_support_hand_while_grip_hand_stays_attached() {
        let mut weapon = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        let sphere_parts = |weapon: &Weapon| -> Vec<Matrix4x4> {
            let mut scene = Scene::default();
            weapon.draw(&mut scene, camera, 0.0, false);
            let receiver = Matrix4x4::from_cols_array_2d(
                &scene.instances[Primitive::CustomF.index()][0].model,
            );
            scene.instances[Primitive::CustomB.index()]
                .iter()
                .map(|part| {
                    let transform = Matrix4x4::from_cols_array_2d(&part.model);
                    receiver.inverse() * transform
                })
                .collect()
        };
        let resting = sphere_parts(&weapon);
        assert_eq!(
            resting.len(),
            2,
            "one fixed grip glove, one movable support glove"
        );
        weapon.magazines[WeaponKind::Smg.index()].rounds = 29;
        weapon.start_reload();
        weapon.update(&Input::default(), 0.8, true);
        let reaching = sphere_parts(&weapon);
        assert_eq!(reaching.len(), resting.len());
        assert!(
            reaching[0]
                .w_axis
                .truncate()
                .distance(resting[0].w_axis.truncate())
                < 1e-4,
            "grip hand must stay attached to the receiver"
        );
        assert!(
            resting[1]
                .w_axis
                .truncate()
                .distance(reaching[1].w_axis.truncate())
                > 0.15,
            "support hand should reach magazine during reload"
        );
        weapon.update(&Input::default(), 1.31, true);
        assert!(
            sphere_parts(&weapon)[1]
                .w_axis
                .truncate()
                .distance(resting[1].w_axis.truncate())
                < 1e-4
        );
        assert_eq!(weapon.ammo(), 30);
    }

    #[test]
    fn all_five_weapon_slots_share_the_same_camera_space_arm_scale_and_anchor() {
        let mut weapon = Weapon::new();
        weapon.enable_expanded_weapons();
        let camera = crate::actors::player::Player::new().camera();
        let mut reference: Option<([f32; 3], Vector3, [Vector3; 3])> = None;
        for kind in WeaponKind::ALL {
            weapon.select(kind);
            let transform = weapon.viewmodel_transform(camera, 0.0, false);
            let scale = [
                transform.x_axis.length(),
                transform.y_axis.length(),
                transform.z_axis.length(),
            ];
            let anchor = transform.w_axis.truncate();
            if let Some((expected_scale, expected_anchor, expected_rotation)) = reference {
                assert_eq!(scale, expected_scale);
                assert!((anchor - expected_anchor).length() < 1e-6);
                assert!(transform.x_axis.truncate().distance(expected_rotation[0]) < 1e-6);
                assert!(transform.y_axis.truncate().distance(expected_rotation[1]) < 1e-6);
                assert!(transform.z_axis.truncate().distance(expected_rotation[2]) < 1e-6);
            } else {
                reference = Some((
                    scale,
                    anchor,
                    [
                        transform.x_axis.truncate(),
                        transform.y_axis.truncate(),
                        transform.z_axis.truncate(),
                    ],
                ));
            }
        }
    }

    #[test]
    fn pac9_instances_use_separate_viewmodel_ranges_without_touching_world() {
        let weapon = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        let mut scene = Scene::default();
        scene.cuboid(
            Vector3::new(1.0, 2.0, -3.0),
            Vector3::ONE,
            Color::rgb(0.2, 0.2, 0.2),
        );
        let original_world = scene.instances[Primitive::Box.index()][0].model;
        weapon.draw(&mut scene, camera, 0.0, false);
        let weapon_range = scene.viewmodel_ranges[Primitive::Box.index()]
            .clone()
            .expect("PAC-9 box instances in viewmodel pass");
        assert_eq!(weapon_range.start, 1);
        assert!(weapon_range.end > weapon_range.start);
        assert_eq!(
            scene.instances[Primitive::Box.index()][0].model,
            original_world
        );
        scene.cuboid(
            Vector3::new(2.0, 0.0, -4.0),
            Vector3::ONE,
            Color::rgb(0.2, 0.2, 0.2),
        );
        assert_eq!(
            scene.viewmodel_ranges[Primitive::Box.index()],
            Some(weapon_range.clone()),
            "world instances after the PAC-9 must not join the viewmodel pass"
        );
        assert_eq!(
            scene.instances[Primitive::Box.index()].len(),
            weapon_range.end + 1
        );
        assert!(scene.viewmodel_ranges[Primitive::Sphere.index()].is_none());
        assert!(scene.viewmodel_ranges[Primitive::CustomA.index()].is_some());
        assert!(scene.viewmodel_ranges[Primitive::CustomB.index()].is_some());
        assert_eq!(
            scene.viewmodel_ranges[Primitive::DeformedTube.index()],
            Some(0..10),
            "four source-finger skins plus a modeled thumb per glove stay exclusively in the viewmodel pass"
        );
    }

    #[test]
    fn starting_pac9_viewmodel_uses_source_camera_pose_and_ads_alignment() {
        let weapon = Weapon::new();
        assert_eq!(weapon.selected(), WeaponKind::Smg);
        let camera = crate::actors::player::Player::new().camera();
        let camera_rotation =
            Quaternion::from_rotation_y(camera.yaw) * Quaternion::from_rotation_x(camera.pitch);
        for (ads, expected_translation) in [
            (0.0, Vector3::new(0.118, -0.122, -0.275)),
            (1.0, Vector3::new(0.0, -0.069, -0.135)),
        ] {
            let mut scene = Scene::default();
            weapon.draw(&mut scene, camera, ads, false);
            let receiver = scene.instances[Primitive::CustomF.index()]
                .first()
                .expect("receiver instance");
            let (_, _, receiver_center) =
                Matrix4x4::from_cols_array_2d(&receiver.model).to_scale_rotation_translation();
            let weapon_origin = receiver_center;
            let expected = camera.eye + camera_rotation * expected_translation;
            assert!(
                weapon_origin.distance(expected) < 1e-5,
                "camera-anchored receiver must follow the browser pose"
            );
        }
    }

    #[test]
    fn pac9_breathing_stays_camera_relative_during_roll() {
        let mut weapon = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        let rolled = Camera {
            roll: 0.28,
            ..camera
        };
        let receiver_point = Vector3::new(-0.02, 0.034, -0.095);
        let projected = |weapon: &Weapon, camera: Camera| {
            (camera.view_projection_clipped(1000.0 / 450.0, 0.01, 10.0)
                * weapon.viewmodel_transform(camera, 0.0, false))
            .project_point3(receiver_point)
        };
        let rest = projected(&weapon, camera);
        weapon.advance_pac9_view_time(3.0);
        let late_intro = projected(&weapon, camera);
        assert!(late_intro.y < rest.y - 0.005);
        assert!(projected(&weapon, rolled).distance(late_intro) < 2e-5);
    }

    #[test]
    fn pac9_reload_audio_follows_magout_magin_and_empty_bolt_milestones_once() {
        let mut gun = Weapon::new();
        gun.magazines[WeaponKind::Smg.index()].rounds = 29;
        gun.start_reload();
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::ReloadStart]);
        gun.update(&Input::default(), 0.46, true);
        assert!(gun.take_audio_cues().is_empty());
        gun.update(&Input::default(), 0.02, true);
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::ReloadMagOut]);
        gun.update(&Input::default(), 0.87, true);
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::ReloadMagIn]);
        gun.update(&Input::default(), 0.76, true);
        assert!(!gun.is_reloading());
        assert!(gun.take_audio_cues().is_empty());
        gun.magazines[WeaponKind::Smg.index()].rounds = 0;
        gun.start_reload();
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::ReloadStart]);
        gun.update(&Input::default(), 2.18, true);
        assert_eq!(
            gun.take_audio_cues(),
            vec![WeaponCue::ReloadMagOut, WeaponCue::ReloadMagIn]
        );
        gun.update(&Input::default(), 0.02, true);
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::ReloadBolt]);
        gun.update(&Input::default(), 1.0, true);
        assert!(gun.take_audio_cues().is_empty());
    }

    #[test]
    fn pac9_empty_trigger_sounds_once_per_held_press() {
        let mut gun = Weapon::new();
        gun.magazines[WeaponKind::Smg.index()].rounds = 0;
        let mut trigger = Input::default();
        trigger.primary = true;
        gun.update(&trigger, 0.01, true);
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::DryFire]);
        gun.update(&trigger, 0.01, true);
        assert!(gun.take_audio_cues().is_empty());
        gun.update(&Input::default(), 0.01, true);
        gun.update(&trigger, 0.01, true);
        assert_eq!(gun.take_audio_cues(), vec![WeaponCue::DryFire]);
    }

    #[test]
    fn pac9_flash_uses_bounded_brightness_and_ads_contraction() {
        let mut gun = Weapon::new();
        let mut fire = Input::default();
        fire.primary = true;
        assert!(gun.update(&fire, 1.0 / 60.0, true));
        assert!((0.036..0.056).contains(&gun.flash));
        let camera = crate::actors::player::Player::new().camera();
        let mut hip = Scene::default();
        gun.draw(&mut hip, camera, 0.0, false);
        let mut ads = Scene::default();
        gun.draw(&mut ads, camera, 1.0, false);
        let flash = hip
            .viewmodel_effects
            .last()
            .expect("PAC-9 indexed muzzle combustion");
        let aimed = ads.viewmodel_effects.last().expect("ADS muzzle combustion");
        assert!(flash.tint[3] > 0.0 && flash.tint[3] < 9.5);
        assert!(aimed.model[0][0].abs() <= flash.model[0][0].abs());
        gun.update(&Input::default(), 0.01, true);
        let mut faded = Scene::default();
        gun.draw(&mut faded, camera, 0.0, false);
        let later = faded.viewmodel_effects.last().expect("fading combustion");
        assert!(later.tint[3] < flash.tint[3]);
        gun.update(&Input::default(), 0.1, true);
        assert_eq!(gun.flash, 0.0);
    }

    #[test]
    fn pac9_later_empty_magazine_still_holds_bolt_after_prior_completed_reload() {
        let mut gun = Weapon::new();
        gun.magazines[WeaponKind::Smg.index()].rounds = 0;
        gun.start_reload();
        gun.update(&Input::default(), 2.73, true);
        assert!(!gun.is_reloading());
        assert_eq!(gun.ammo(), 30);
        let mut fire = Input::default();
        fire.primary = true;
        for _ in 0..30 {
            assert!(gun.update(&fire, 0.1, true));
        }
        gun.update(&Input::default(), 0.08, true);
        assert!(gun.pac9_bolt.is_locked());
        assert!(gun.pac9_bolt.travel() > 0.05);
    }

    #[test]
    fn pac9_last_round_bolt_remains_open_until_empty_reload_bolt_event() {
        let mut gun = Weapon::new();
        let mut trigger = Input::default();
        trigger.primary = true;
        for _ in 0..gun.spec().magazine {
            assert!(gun.update(&trigger, 0.1, true));
        }
        gun.update(&Input::default(), 0.08, true);
        assert!(gun.pac9_bolt.is_locked());
        assert!(gun.pac9_bolt.travel() > 0.05);
        let mut scene = Scene::default();
        gun.draw(
            &mut scene,
            crate::actors::player::Player::new().camera(),
            0.0,
            false,
        );
        let bolt_boxes = scene.instances[Primitive::Box.index()].len();
        gun.start_reload();
        gun.update(&Input::default(), 2.18, true);
        assert!(gun.pac9_bolt.is_locked());
        assert!(gun.is_reloading());
        gun.update(&Input::default(), 0.02, true);
        assert!(!gun.pac9_bolt.is_locked());
        assert_eq!(gun.pac9_bolt.travel(), 0.0);
        assert!(gun.is_reloading());
        let mut released = Scene::default();
        gun.draw(
            &mut released,
            crate::actors::player::Player::new().camera(),
            0.0,
            false,
        );
        assert_eq!(scene.instances[Primitive::Box.index()].len(), bolt_boxes);
        assert_eq!(released.instances[Primitive::Box.index()].len(), bolt_boxes);
        assert_ne!(
            released.instances[Primitive::Box.index()][bolt_boxes - 2].model,
            scene.instances[Primitive::Box.index()][bolt_boxes - 2].model,
            "persistent bolt must slide forward after the empty-reload release"
        );
    }

    #[test]
    fn pac9_browser_bloom_and_heat_decay_after_accepting_the_same_frame_shot() {
        let mut gun = Weapon::new();
        let mut fire = Input::default();
        fire.primary = true;
        let dt = 1.0 / 60.0;
        assert!(gun.update(&fire, dt, true));
        assert!((gun.shot_bloom - (0.17 - dt * 1.5)).abs() < 1e-6);
        assert!((gun.pac9_heat - (0.05 - dt * 0.2)).abs() < 1e-6);
        gun.update(&Input::default(), dt, true);
        assert!((gun.shot_bloom - (0.17 - dt * 3.0)).abs() < 1e-6);
        assert!((gun.pac9_heat - (0.05 - dt * 0.4)).abs() < 1e-6);
    }

    #[test]
    fn pac9_source_dry_click_is_latched_per_hold_and_rearms_on_new_press() {
        let mut gun = Weapon::new();
        gun.magazines[WeaponKind::Smg.index()].rounds = 0;
        let mut fire = Input::default();
        fire.primary = true;
        assert!(!gun.update(&fire, 1.0 / 60.0, true));
        assert_eq!(gun.active().auto_reload_timer, Some(PAC9_AUTO_RELOAD_DELAY));
        gun.update(&fire, 0.10, true);
        assert!((gun.active().auto_reload_timer.unwrap() - 0.22).abs() < 1e-6);
        gun.update(&Input::default(), 0.08, true);
        assert!(!gun.update(&fire, 0.01, true));
        assert_eq!(
            gun.active().auto_reload_timer,
            Some(PAC9_AUTO_RELOAD_DELAY),
            "the browser starts a fresh delayed reload after releasing and pressing dry fire"
        );
        gun.update(&fire, 0.10, true);
        assert!((gun.active().auto_reload_timer.unwrap() - 0.22).abs() < 1e-6);
        gun.update(&fire, 0.10, true);
        assert!((gun.active().auto_reload_timer.unwrap() - 0.12).abs() < 1e-6);
    }

    #[test]
    fn pac9_source_720rpm_sustained_fire_runs_at_twelve_rounds_per_second() {
        let mut gun = Weapon::new();
        let mut input = Input::default();
        input.primary = true;
        let mut shot_frames = Vec::new();
        for frame in 0..146 {
            if gun.update(&input, 1.0 / 60.0, true) {
                shot_frames.push(frame);
            }
        }
        assert_eq!(
            shot_frames.len(),
            30,
            "720 RPM should empty a 30-round magazine at frame 145"
        );
        assert_eq!(shot_frames[0], 0);
        for (index, frame) in shot_frames.iter().enumerate() {
            assert!(
                (*frame - index as i32 * 5).abs() <= 1,
                "source cadence drift at shot {index}: frame {frame}"
            );
        }
        assert_eq!(gun.ammo(), 0);
    }

    #[test]
    fn class_switch_retains_individual_ammunition() {
        let mut w = Weapon::new();
        w.enable_expanded_weapons();
        let mut input = Input::default();
        input.primary = true;
        input.primary_pressed = true;
        assert!(w.update(&input, 1.0 / 60.0, true));
        assert_eq!(w.ammo(), 29);
        assert!(w.select(WeaponKind::Sniper));
        assert_eq!(w.ammo(), 5);
        assert!(w.select(WeaponKind::Smg));
        assert_eq!(w.ammo(), 29);
    }
    #[test]
    fn semi_auto_requires_a_fresh_press() {
        let mut w = Weapon::new();
        w.enable_expanded_weapons();
        w.select(WeaponKind::Dmr);
        let mut input = Input::default();
        input.primary = true;
        assert!(!w.update(&input, 0.25, true));
        input.primary_pressed = true;
        assert!(w.update(&input, 0.25, true));
        assert_eq!(w.ammo(), 19);
    }
    #[test]
    fn source_strafe_roll_and_ads_attenuation_are_visual_only() {
        let mut weapon = Weapon::new();
        let mut input = Input::default();
        input.set_key(KeyCode::KeyD, true);
        weapon.update_pac9_stance(&input, false, 1.0 / 60.0);
        let hip = weapon.pac9_gait_pose(0.0);
        assert!((hip.translation.x + 0.004).abs() < 1e-6);
        assert!((hip.rotation.z + 0.035).abs() < 1e-6);
        assert_eq!(weapon.pac9_gait_pose(1.0).translation, Vector3::ZERO);
        input.set_key(KeyCode::KeyD, false);
        input.set_key(KeyCode::KeyA, true);
        weapon.update_pac9_stance(&input, false, 1.0 / 60.0);
        assert!(weapon.pac9_gait_pose(0.0).rotation.z > 0.0);
    }

    #[test]
    fn pac9_source_view_bob_is_grounded_stride_with_ads_and_sprint_weighting() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        assert_eq!(gun.pac9_view_bob(), (0.0, 0.0));
        for _ in 0..60 {
            gun.update_pac9_view_bob(3.8, true, 1.0 / 60.0);
        }
        assert!(gun.pac9_bob_amplitude > 0.99);
        let (x, y) = gun.pac9_view_bob();
        assert!(x.abs() <= 0.006 + 1e-6);
        assert!(y.abs() <= 0.009 + 1e-6);
        assert!(x.abs() > 0.001 || y.abs() > 0.001);
        let mut aim = Input::default();
        aim.secondary = true;
        gun.update_pac9_stance(&aim, false, PAC9_ADS_SECONDS);
        let (ads_x, ads_y) = gun.pac9_view_bob();
        assert!((ads_x - x * 0.12).abs() < 1e-6);
        assert!((ads_y - y * 0.12).abs() < 1e-6);
        gun.update_pac9_stance(&Input::default(), true, PAC9_ADS_SECONDS);
        gun.update_pac9_stance(&Input::default(), true, 1.0);
        let (sprint_x, _) = gun.pac9_view_bob();
        assert!(sprint_x.abs() > x.abs());
        let phase = gun.pac9_bob_phase;
        for _ in 0..60 {
            gun.update_pac9_view_bob(6.4, false, 1.0 / 60.0);
        }
        assert_eq!(phase, gun.pac9_bob_phase);
        assert!(gun.pac9_bob_amplitude < 0.001);
        gun.update_pac9_view_bob(f32::NAN, true, 1.0);
        assert_eq!(phase, gun.pac9_bob_phase);
        gun.select(WeaponKind::Rifle);
        assert_eq!(gun.pac9_view_bob(), (0.0, 0.0));
    }

    #[test]
    fn pac9_source_burst_recoil_has_nine_shot_plateau_and_quarter_second_reset() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let mut fire = Input::default();
        fire.primary = true;
        for _ in 0..9 {
            assert!(gun.update(&fire, 0.084, true));
        }
        assert_eq!(gun.pac9_burst, 9);
        assert!((gun.recoil_impulse(0.0, false) - 0.0068).abs() < 1e-7);
        assert!(gun.update(&fire, 0.084, true));
        assert_eq!(gun.pac9_burst, 10);
        assert!((gun.recoil_impulse(0.0, false) - 0.0068 * 0.38).abs() < 1e-7);
        assert!((gun.recoil_impulse(1.0, true) - 0.0068 * 0.38 * 0.55 * 0.85).abs() < 1e-7);
        assert!((gun.firing_shake(1.0, true) - 0.12 * 0.55 * 0.85).abs() < 1e-6);
        gun.update(&Input::default(), 0.25, true);
        assert_eq!(gun.pac9_burst, 0);
        assert!(gun.update(&fire, 0.084, true));
        assert_eq!(gun.pac9_burst, 1);
        gun.select(WeaponKind::Dmr);
        assert!((gun.recoil_impulse(0.0, false) - gun.spec().recoil).abs() < 1e-7);
        assert_eq!(gun.firing_shake(0.0, false), 0.0);
    }

    #[test]
    fn pac9_source_bloom_and_barrel_heat_accumulate_and_decay() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let mut fire = Input::default();
        fire.primary = true;
        assert!(gun.update(&fire, 0.1, true));
        assert!((gun.shot_bloom - 0.02).abs() < 1e-6);
        assert!((gun.pac9_heat - 0.03).abs() < 1e-6);
        gun.update(&Input::default(), 0.1, true);
        assert_eq!(gun.shot_bloom, 0.0);
        assert!((gun.pac9_heat - 0.01).abs() < 1e-6);
        for _ in 0..28 {
            gun.update(&fire, 0.1, true);
        }
        assert!(gun.pac9_heat > 0.45);
        assert!(gun.pac9_heat <= 1.3);
        gun.update(&Input::default(), 10.0, true);
        assert_eq!(gun.pac9_heat, 0.0);
        assert_eq!(gun.shot_bloom, 0.0);
        gun.select(WeaponKind::Rifle);
        assert!(gun.update(&fire, 0.1, true));
        assert!((gun.shot_bloom - 0.2).abs() < 1e-6);
        assert_eq!(gun.pac9_heat, 0.0);
    }

    #[test]
    fn pac9_spread_uses_source_motion_ads_bloom_air_and_crouch() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        assert!((gun.shot_spread(0.0) - 0.0125).abs() < 1e-7);
        gun.update_spread(0.0, 6.0, true, false, 1.0);
        assert!((gun.shot_spread(0.0) - 0.0255).abs() < 1e-6);
        gun.update_spread(1.0, 0.0, true, false, 1.0);
        assert!((gun.shot_spread(1.0) - 0.0012).abs() < 1e-6);
        gun.update_spread(0.0, 0.0, false, false, 1.0);
        assert!((gun.shot_spread(0.0) - 0.0345).abs() < 1e-6);
        gun.update_spread(0.0, 0.0, true, true, 1.0);
        assert!((gun.shot_spread(0.0) - 0.0105).abs() < 1e-6);
        gun.select(WeaponKind::Rifle);
        assert!((gun.shot_spread(0.0) - gun.spec().spread).abs() < 1e-7);
        gun.select(WeaponKind::Smg);
        assert!((gun.shot_spread(0.0) - 0.0125).abs() < 1e-7);
    }

    #[test]
    fn pac9_spread_uses_uniform_area_circle_not_square_axis_jitter() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let edge = gun.shot_spread(0.0).tan();
        let (x, y) = gun.shot_offsets(0.0, 1.0, 0.0);
        assert!((x - edge).abs() < 1e-6);
        assert!(y.abs() < 1e-6);
        let (x, y) = gun.shot_offsets(0.25, 0.25, 0.0);
        assert!(x.abs() < 1e-6);
        assert!((y - edge * 0.5).abs() < 1e-6);
        gun.select(WeaponKind::Rifle);
        let (x, y) = gun.shot_offsets(1.0, 0.0, 0.0);
        assert_eq!(x, gun.spec().spread * 0.5);
        assert_eq!(y, -gun.spec().spread * 0.5);
    }

    #[test]
    fn pac9_spread_smoothing_is_fixed_step_and_deterministic() {
        let mut first = Weapon::new();
        let mut replay = Weapon::new();
        for _ in 0..60 {
            first.update_spread(0.4, 3.8, true, false, 1.0 / 60.0);
            replay.update_spread(0.4, 3.8, true, false, 1.0 / 60.0);
        }
        assert_eq!(first.shot_spread(0.4), replay.shot_spread(0.4));
        assert!(first.shot_spread(0.4) > 0.005);
        first.update_spread(0.4, 3.8, true, false, 0.0);
        assert_eq!(first.shot_spread(0.4), replay.shot_spread(0.4));
    }

    #[test]
    fn pac9_empty_reload_includes_source_bolt_return_time() {
        let mut gun = Weapon::new();
        let mut firing = Input::default();
        firing.primary = true;
        for _ in 0..gun.spec().magazine {
            assert!(gun.update(&firing, 0.1, true));
        }
        assert_eq!(gun.ammo(), 0);
        gun.start_reload();
        assert_eq!(gun.reload_timer(), PAC9_EMPTY_RELOAD_SECONDS);
        gun.update(&Input::default(), 1.34, true);
        assert_eq!(gun.ammo(), 0);
        gun.update(&Input::default(), 0.01, true);
        assert_eq!(gun.ammo(), 30);
        assert_eq!(gun.reserve(), 120);
        assert!(gun.is_reloading());
        assert!(!gun.update(&firing, 0.0, true));
        gun.update(&Input::default(), 1.38, true);
        assert!(!gun.is_reloading());
        assert_eq!(gun.ammo(), gun.spec().magazine);
        assert_eq!(gun.reserve(), 120);
    }

    #[test]
    fn pac9_tactical_reload_keeps_reference_two_point_one_seconds() {
        let mut gun = Weapon::new();
        let mut fire = Input::default();
        fire.primary = true;
        assert!(gun.update(&fire, 1.0 / 60.0, true));
        gun.start_reload();
        assert_eq!(gun.reload_timer(), 2.1);
        gun.update(&Input::default(), 1.34, true);
        assert_eq!(gun.ammo(), 29);
        gun.update(&Input::default(), 0.01, true);
        assert_eq!(gun.ammo(), gun.spec().magazine);
        assert!(gun.is_reloading());
        assert!(!gun.update(&fire, 0.0, true));
        gun.update(&Input::default(), 0.76, true);
        assert_eq!(gun.ammo(), gun.spec().magazine);
        assert_eq!(gun.reserve(), 149);
        assert!(!gun.is_reloading());
    }

    #[test]
    fn pac9_dry_trigger_delays_automatic_empty_reload_by_source_time() {
        let mut gun = Weapon::new();
        let mut fire = Input::default();
        fire.primary = true;
        for _ in 0..gun.spec().magazine {
            assert!(gun.update(&fire, 0.1, true));
        }
        assert!(!gun.update(&fire, 0.1, true));
        assert_eq!(gun.active().auto_reload_timer, Some(PAC9_AUTO_RELOAD_DELAY));
        assert!(!gun.is_reloading());
        gun.update(&fire, 0.31, true);
        assert!(!gun.is_reloading());
        gun.update(&fire, 0.02, true);
        assert!(gun.is_reloading());
        assert_eq!(gun.active().auto_reload_timer, None);
        assert!(gun.reload_timer() > PAC9_EMPTY_RELOAD_SECONDS - 0.03);
        gun.update(&Input::default(), 2.73, true);
        assert_eq!(gun.ammo(), 30);
        assert_eq!(gun.reserve(), 120);
    }

    #[test]
    fn manual_pac9_reload_cancels_pending_dry_timer_and_class_switch_keeps_inventory() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let index = WeaponKind::Smg.index();
        gun.magazines[index].rounds = 0;
        let mut dry = Input::default();
        dry.primary = true;
        gun.update(&dry, 0.1, true);
        assert_eq!(gun.active().auto_reload_timer, Some(PAC9_AUTO_RELOAD_DELAY));
        assert!(gun.select(WeaponKind::Rifle));
        gun.update(&Input::default(), 0.1, true);
        assert_eq!(gun.magazines[index].auto_reload_timer, Some(0.22));
        gun.select(WeaponKind::Smg);
        gun.start_reload();
        assert_eq!(gun.active().auto_reload_timer, None);
        assert_eq!(gun.reload_timer(), PAC9_EMPTY_RELOAD_SECONDS);
    }

    #[test]
    fn pac9_sprint_pose_must_recover_before_ranged_trigger_is_accepted() {
        let mut gun = Weapon::new();
        let idle = Input::default();
        for _ in 0..60 {
            gun.update_pac9_stance(&idle, true, 1.0 / 60.0);
        }
        assert!(gun.pac9_sprint > 0.99);
        let mut fire = Input::default();
        fire.primary = true;
        for _ in 0..5 {
            gun.update_pac9_stance(&fire, false, 1.0 / 60.0);
            assert!(!gun.update(&fire, 1.0 / 60.0, true));
        }
        gun.update_pac9_stance(&fire, false, 1.0 / 60.0);
        assert!(gun.update(&fire, 1.0 / 60.0, true));
        assert_eq!(gun.shots, 1);
    }

    #[test]
    fn pac9_gpu_lens_is_always_present_tracks_viewmodel_and_never_leaks() {
        let gun = Weapon::new();
        let camera = crate::actors::player::Player::new().camera();
        for (ads, running) in [(0.0, false), (1.0, true)] {
            let mut scene = Scene::default();
            gun.draw(&mut scene, camera, ads, running);
            assert_eq!(scene.translucent_instances.len(), 1);
            let pane = scene.translucent_instances[0];
            assert_eq!(pane.tint[3], 1.0);
            let transform = Matrix4x4::from_cols_array_2d(&pane.model);
            let expected = gun.viewmodel_transform(camera, ads, running);
            assert!(
                transform
                    .to_cols_array()
                    .iter()
                    .zip(expected.to_cols_array())
                    .all(|(actual, target)| (actual - target).abs() < 1e-6),
                "source lens must use exactly the opaque weapon transform",
            );
        }

        let mut extended = Weapon::new();
        extended.enable_expanded_weapons();
        assert!(extended.select(WeaponKind::Rifle));
        let mut rifle = Scene::default();
        extended.draw(&mut rifle, camera, 1.0, false);
        assert!(
            rifle.translucent_instances.is_empty(),
            "the source PAC-9 holographic optic must not appear on an unrelated gun",
        );
    }

    #[test]
    fn pac9_ads_eases_over_reference_point_eighteen_seconds() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let mut aim = Input::default();
        aim.secondary = true;
        gun.update_pac9_stance(&aim, false, 0.09);
        assert!((gun.aim_fraction(0.0) - 0.5).abs() < 1e-6);
        gun.update_pac9_stance(&aim, false, 0.09);
        assert!((gun.aim_fraction(0.0) - 1.0).abs() < 1e-6);
        gun.update_pac9_stance(&Input::default(), false, 0.18);
        assert_eq!(gun.aim_fraction(0.7), 0.0);
        gun.select(WeaponKind::Rifle);
        assert_eq!(gun.aim_fraction(0.7), 0.7);
    }

    #[test]
    fn shotgun_fires_multiple_pellets() {
        let spec = WeaponSpec::for_kind(WeaponKind::Shotgun);
        assert!(spec.pellets > 1);
        assert!(!spec.automatic);
        assert_eq!(spec.magazine, 8);
    }
    #[test]
    fn shared_trigger_index_animates_for_all_five_weapon_classes() {
        let mut gun = Weapon::new();
        gun.enable_expanded_weapons();
        let camera = crate::actors::player::Player::new().camera();
        let index_tip = |gun: &Weapon| {
            let mut scene = Scene::default();
            gun.draw(&mut scene, camera, 0.0, false);
            let part = scene.instances[Primitive::DeformedTube.index()]
                .last()
                .expect("right trigger index is the final skinned digit");
            let tip = part.model[3];
            Vector3::new(tip[0], tip[1], tip[2])
        };
        for kind in WeaponKind::ALL {
            gun.select(kind);
            let resting = index_tip(&gun);
            let mut fire = Input::default();
            fire.primary = true;
            fire.primary_pressed = true;
            assert!(gun.update(&fire, 1.0 / 60.0, true), "{kind:?} should fire");
            let initial = index_tip(&gun);
            fire.primary_pressed = false;
            gun.update(&fire, 0.10, true);
            let held = index_tip(&gun);
            assert!(
                initial.distance(resting) > 0.005 && held.distance(resting) > 0.005,
                "{kind:?} trigger did not remain flexed while held"
            );
            gun.update(&Input::default(), 0.20, true);
            let recovered = index_tip(&gun);
            assert!(
                recovered.distance(resting) < 0.0005,
                "{kind:?} trigger did not recover after release"
            );
        }
    }
}
