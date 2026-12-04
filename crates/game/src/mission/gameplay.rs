//! Saltline mission state machine, scripted waves, player combat and localized UI.
use super::impact_fx::{ImpactParticle, ImpactSurface, burst};
use super::impact_marks::ImpactMarks;
use crate::presentation::tactical::{HudAction, TacticalUi};
use crate::{
    actors::player::Player,
    actors::projectile::{BoltImpactKind, capsule_hit_fraction},
    actors::{
        awareness::EnemyMode,
        enemies::{AttackKind, EnemyKind},
    },
    audio::{AudioEvent, SoundCue},
    mission::behaviours::SimulationPhase,
    mission::mission_events::GameEvent,
    mission::objects::MissionObjects,
    mission::relay::Relay,
    presentation::strings,
    weapon::{Weapon, WeaponCue, WeaponKind},
    world::Level,
};
use engine::math::Vector3;
use engine::{
    assets::localization::Localization,
    platform::input::Input,
    platform::runtime::GameApp,
    presentation::ui::Ui,
    world::scene::{Camera, Color, Primitive, Scene},
};
use std::{cell::RefCell, collections::VecDeque};
use winit::{event::MouseButton, keyboard::KeyCode};

const INTRO_SECONDS: f32 = 3.5;
const SPAWN_STAGGER: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Title,
    Intro,
    Playing,
    Paused,
    Dead,
    Complete,
}

struct Spawn {
    kind: EnemyKind,
    position: Vector3,
}

/// Map reference enemy sound identities; melee is not a ranged Hound shot.
fn cue_for_enemy_attack(kind: &AttackKind) -> SoundCue {
    match kind {
        AttackKind::GullBolt => SoundCue::GullFire,
        AttackKind::GullCrash => SoundCue::Impact,
        AttackKind::HoundHitscan => SoundCue::HoundFire,
        AttackKind::HoundMelee => SoundCue::Impact,
    }
}

/// Select original concrete/metal step timbres from authored level footprints.
fn footstep_cue(level: &Level, position: Vector3) -> SoundCue {
    if level.is_metal_footing(position.x, position.z) {
        SoundCue::FootstepMetal
    } else {
        SoundCue::Footstep
    }
}

/// Detect one-shot source telegraph starts without retaining mutable enemy state
/// outside its owning GameObject. The bounded mission has at most nine actors.
fn newly_telegraphing_enemies(
    objects: &MissionObjects,
    previously_telegraphing: &[engine::world::objects::GameObjectId],
) -> Vec<(EnemyKind, Vector3)> {
    objects
        .enemy_ids()
        .into_iter()
        .filter(|id| !previously_telegraphing.contains(id))
        .filter_map(|id| {
            objects.enemy(id).and_then(|enemy| {
                enemy
                    .attack
                    .is_telegraphing()
                    .then_some((enemy.kind, enemy.pos))
            })
        })
        .collect()
}

fn enemy_death_audio_event(kind: EnemyKind, position: Vector3) -> AudioEvent {
    let cue = match kind {
        EnemyKind::Gull => SoundCue::GullDeath,
        EnemyKind::Hound => SoundCue::HoundDeath,
    };
    AudioEvent::at(cue, position)
}

fn enemy_alert_audio_event(kind: EnemyKind, position: Vector3) -> AudioEvent {
    let cue = match kind {
        EnemyKind::Gull => SoundCue::EnemyAlertGull,
        EnemyKind::Hound => SoundCue::EnemyAlertHound,
    };
    let mut event = AudioEvent::at(cue, position);
    event.gain = 0.9;
    event
}

fn deterministic_audio_roll(shot: u32, pellet: u32) -> f32 {
    let mut value = shot
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(pellet.wrapping_mul(0x85eb_ca6b))
        .wrapping_add(0x6d2b_79f5);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value as f32 / u32::MAX as f32
}

fn newly_alerted_enemies(
    objects: &MissionObjects,
    previously_patrolling: &[engine::world::objects::GameObjectId],
) -> Vec<(EnemyKind, Vector3)> {
    objects
        .enemy_ids()
        .into_iter()
        .filter(|id| previously_patrolling.contains(id))
        .filter_map(|id| {
            objects.enemy(id).and_then(|enemy| {
                (enemy.awareness.mode != EnemyMode::Patrol).then_some((enemy.kind, enemy.pos))
            })
        })
        .collect()
}

/// Gameplay state stays fully independent of WGPU graphics resources.
pub struct Game {
    pub level: Level,
    pub phase: Phase,
    pub objects: MissionObjects,
    pub time: f32,
    pub phase_time: f32,
    intro_weather_time: f32,
    simulate_frame: bool,
    pub retries: u32,
    pub message: String,
    pub message_time: f32,
    pub warning_time: f32,
    pub last_hit: f32,
    pub last_kill: bool,
    pub cutting: Option<usize>,
    pub frames: u64,
    pub localization: Localization,
    pub(crate) retained_hud: RefCell<TacticalUi>,
    message_key: &'static str,
    spawn_queue: VecDeque<Spawn>,
    spawn_t: f32,
    sparks: Vec<ImpactParticle>,
    impact_marks: ImpactMarks,
    pursuit_t: f32,
    events: Vec<GameEvent>,
    audio_events: Vec<AudioEvent>,
    expanded_weapons: bool,
    graphic_quality: engine::GraphicQuality,

    last_weapon_tail: f32,
    last_ricochet_time: f32,
    last_enemy_alert_time: f32,
    shot_variant: u32,
}

impl Game {
    pub fn new() -> Self {
        Self::with_graphic_quality(engine::GraphicQuality::High)
    }
    pub fn with_graphic_quality(graphic_quality: engine::GraphicQuality) -> Self {
        let folder = std::path::Path::new("assets/langs");
        let localization = if folder.exists() {
            Localization::load_dir(folder)
                .expect("Invalid RON translation catalogs in assets/langs")
        } else {
            crate::presentation::locales::bundled()
        };
        let level = Level::with_graphic_quality(graphic_quality);
        let mut objects =
            MissionObjects::with_quality(&level, crate::world::SOURCE_GEOMETRY_QUALITY);
        objects.weapon_mut().enable_expanded_weapons();
        objects.enter_title();
        Self {
            level,
            objects,
            phase: Phase::Title,
            time: 0.0,
            phase_time: 0.0,
            intro_weather_time: 0.0,
            simulate_frame: false,
            retries: 0,
            message: String::new(),
            message_time: 0.0,
            warning_time: 0.0,
            last_hit: 0.0,
            last_kill: false,
            cutting: None,
            frames: 0,
            localization,
            retained_hud: RefCell::new(TacticalUi::new()),
            message_key: strings::RADIO_START,
            spawn_queue: VecDeque::new(),
            spawn_t: 0.0,
            sparks: Vec::new(),
            impact_marks: ImpactMarks::default(),
            pursuit_t: 0.0,
            events: Vec::new(),
            audio_events: Vec::new(),
            expanded_weapons: true,
            graphic_quality,
            last_weapon_tail: -9.0,
            last_ricochet_time: -9.0,
            last_enemy_alert_time: -9.0,
            shot_variant: 0,
        }
    }

    /// Backward-compatible launch alias; the complete five-slot loadout is now default.
    #[allow(dead_code)]
    pub fn with_expanded_weapons() -> Self {
        Self::new()
    }
    pub fn player(&self) -> &Player {
        self.objects.player()
    }
    pub fn player_health(&self) -> f32 {
        self.objects.player_health().current()
    }
    pub fn player_alive(&self) -> bool {
        self.objects.player_health().alive()
    }
    pub fn weapon(&self) -> &Weapon {
        self.objects.weapon()
    }
    pub fn enemy_mode_counts(&self) -> [usize; 4] {
        self.objects.enemy_mode_counts()
    }
    pub fn enemy_count(&self) -> usize {
        self.objects.enemy_count()
    }
    pub fn relay(&self, index: usize) -> Relay {
        self.objects.relay(index)
    }
    pub fn cut_count(&self) -> usize {
        (0..3).filter(|&index| self.relay(index).cut).count()
    }
    pub fn all_cut(&self) -> bool {
        self.cut_count() == 3
    }

    /// Drain one-shot gameplay events for the deterministic development harness.
    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn reset(&mut self, quick: bool) {
        self.objects.enter_gameplay();
        self.objects.reset();
        if self.expanded_weapons {
            self.objects.weapon_mut().enable_expanded_weapons();
        }
        self.time = 0.0;
        self.phase_time = 0.0;
        self.intro_weather_time = 0.0;
        self.phase = if quick { Phase::Playing } else { Phase::Intro };
        self.warning_time = 0.0;
        self.pursuit_t = 0.0;
        self.cutting = None;
        self.last_hit = 0.0;
        self.last_kill = false;
        self.spawn_queue.clear();
        self.sparks.clear();
        self.impact_marks.clear();
        self.events.clear();
        self.audio_events.clear();
        self.last_weapon_tail = -9.0;
        self.last_ricochet_time = -9.0;
        self.last_enemy_alert_time = -9.0;
        self.shot_variant = 0;
        self.spawn_t = SPAWN_STAGGER;
        self.announce(strings::RADIO_START, 7.0);
        self.queue_wave(2, 1);
    }

    fn announce(&mut self, key: &'static str, duration: f32) {
        self.message_key = key;
        self.message = self.localization.text(key).to_owned();
        self.message_time = duration;
    }

    pub fn interaction_target(&self) -> Option<usize> {
        let camera = self.objects.player().camera();
        self.objects.focused_relay(
            self.objects.player().pos,
            camera.eye,
            self.objects.player().aim_forward(),
        )
    }

    fn queue_wave(&mut self, gulls: usize, hounds: usize) {
        self.events
            .push(GameEvent::ReinforcementsQueued { gulls, hounds });
        let find_spawn = |kind: EnemyKind, from: Vector3, spawns: &[(Vector3, bool)]| -> Vector3 {
            spawns
                .iter()
                .filter(|(_, flying)| *flying == (kind == EnemyKind::Gull))
                .max_by(|(a, _), (b, _)| {
                    let da = (a.x - from.x).powi(2) + (a.z - from.z).powi(2);
                    let db = (b.x - from.x).powi(2) + (b.z - from.z).powi(2);
                    da.total_cmp(&db)
                })
                .map(|(at, _)| *at)
                .unwrap_or(Vector3::new(15.0, 4.0, -5.0))
        };
        for i in 0..gulls {
            let mut at = find_spawn(
                EnemyKind::Gull,
                self.objects.player().pos,
                &self.level.spawns,
            );
            at.x += ((i % 3) as f32 - 1.0) * 2.1;
            at.z += (i / 3) as f32 * 2.0;
            self.spawn_queue.push_back(Spawn {
                kind: EnemyKind::Gull,
                position: at,
            });
        }
        for i in 0..hounds {
            let mut at = find_spawn(
                EnemyKind::Hound,
                self.objects.player().pos,
                &self.level.spawns,
            );
            at.z += i as f32 * 3.2;
            self.spawn_queue.push_back(Spawn {
                kind: EnemyKind::Hound,
                position: at,
            });
        }
    }

    fn cut_relay(&mut self, index: usize) {
        // Called only after the generic native interaction emits a one-shot event.
        self.events.push(GameEvent::RelayCut {
            relay: index,
            completed: self.cut_count(),
        });
        self.audio_events.push(AudioEvent::at(
            SoundCue::RelayCut,
            self.objects.relay_position(index),
        ));
        self.cutting = None;
        self.warning_time = 3.4;
        match self.cut_count() {
            1 => {
                self.announce(strings::RADIO_FIRST, 5.0);
                self.queue_wave(3, 1);
            }
            2 => {
                self.announce(strings::RADIO_SECOND, 5.0);
                self.queue_wave(3, 2);
            }
            _ => {
                self.announce(strings::RADIO_THIRD, 7.0);
                self.queue_wave(4, 3);
            }
        }
    }

    fn interact(&mut self, input: &Input, dt: f32) {
        self.cutting = self.interaction_target();
        let extracted = self.objects.update_objectives(
            self.cutting,
            input.held(KeyCode::KeyE),
            self.all_cut(),
            dt,
        );
        for index in self.objects.completed_relays() {
            self.cut_relay(index);
        }
        if extracted {
            self.phase = Phase::Complete;
            self.phase_time = 0.0;
            self.events.push(GameEvent::Extracted);
            self.audio_events
                .push(AudioEvent::local(SoundCue::Extraction));
        }
    }

    fn update_spawning(&mut self, dt: f32) {
        self.spawn_t -= dt;
        if self.spawn_t <= 0.0
            && self.objects.enemy_count() < 9
            && let Some(req) = self.spawn_queue.pop_front()
        {
            let reported = self.objects.player().pos;
            self.objects
                .spawn_reinforcement(req.kind, req.position, reported);
            self.spawn_t = SPAWN_STAGGER;
        }
        if self.all_cut() {
            self.pursuit_t += dt;
            if self.pursuit_t >= 7.0
                && self.objects.enemy_count() < 4
                && self.spawn_queue.is_empty()
            {
                self.pursuit_t = 0.0;
                self.queue_wave(3, 2);
            }
        }
    }

    fn fire(&mut self) {
        let cue = if self.objects.weapon().selected() == WeaponKind::Smg {
            let variant = match self.shot_variant % 4 {
                0 => SoundCue::WeaponFire,
                1 => SoundCue::WeaponFireB,
                2 => SoundCue::WeaponFireC,
                _ => SoundCue::WeaponFireD,
            };
            self.shot_variant = self.shot_variant.wrapping_add(1);
            variant
        } else {
            SoundCue::WeaponFire
        };
        self.audio_events.push(AudioEvent::local(cue));
        if self.objects.weapon().selected() == WeaponKind::Smg
            && self.time - self.last_weapon_tail > 0.28
        {
            self.last_weapon_tail = self.time;
            let pos = self.objects.player().pos;
            let indoors = pos.x >= -16.0
                && pos.x <= 12.0
                && pos.y >= -0.1
                && pos.y <= 8.0
                && pos.z >= -28.0
                && pos.z <= -11.0;
            self.audio_events.push(AudioEvent::local(if indoors {
                SoundCue::WeaponTailIndoor
            } else {
                SoundCue::WeaponTailOutdoor
            }));
        }
        let reported = self.objects.player().pos;
        let previously_patrolling: Vec<_> = self
            .objects
            .enemy_ids()
            .into_iter()
            .filter(|&id| {
                self.objects
                    .enemy(id)
                    .is_some_and(|enemy| enemy.awareness.mode == EnemyMode::Patrol)
            })
            .collect();
        self.objects.alert_enemies(reported, 40.0);
        if self.time - self.last_enemy_alert_time > 0.12
            && let Some((kind, position)) =
                newly_alerted_enemies(&self.objects, &previously_patrolling)
                    .first()
                    .copied()
        {
            self.audio_events
                .push(enemy_alert_audio_event(kind, position));
            self.last_enemy_alert_time = self.time;
        }
        let cam = self.objects.player().camera();
        let spec = *self.objects.weapon().spec();
        let right = Vector3::new(
            self.objects.player().yaw.cos(),
            0.0,
            -self.objects.player().yaw.sin(),
        );
        let origin = cam.eye;
        let forward = self.objects.player().aim_forward();
        let shot_up = if spec.kind == WeaponKind::Smg {
            right.cross(forward)
        } else {
            Vector3::Y
        };
        if spec.kind == WeaponKind::Smg {
            let ejection = origin + right * 0.24 - Vector3::Y * 0.16 + forward * 0.08;
            let casing_velocity = right * 2.1 + Vector3::Y * 2.4 + forward * 0.35;
            let metal_surface = self.level.is_metal_footing(ejection.x, ejection.z);
            self.objects
                .spawn_shell_casing(ejection, casing_velocity, metal_surface);
        }
        let mut struck = false;
        let mut impact_audio = None;
        let mut death_audio = Vec::new();
        let mut ricochet_audio = None;
        for pellet in 0..spec.pellets {
            let angle_sample = self.objects.enemy_rand();
            let radius_sample = self.objects.enemy_rand();
            let (deviation, deviation_y) = self.objects.weapon().shot_offsets(
                angle_sample,
                radius_sample,
                self.objects.player().ads,
            );
            let dir = (forward + right * deviation + shot_up * deviation_y).normalize_or_zero();
            let terrain = self
                .objects
                .static_physics()
                .raycast_contact(origin, dir, spec.range);
            let reach = terrain.map_or(spec.range, |hit| hit.distance);
            let result = self.objects.hit_enemy(origin, dir, reach, spec.damage);
            let (point, normal, surface) = if let Some(impact) = result {
                struck = true;
                self.last_hit = if impact.weak { 0.38 } else { 0.24 };
                self.last_kill = impact.killed;
                if impact.killed {
                    self.objects.weapon_mut().kills += 1;
                    death_audio.push(enemy_death_audio_event(impact.kind, impact.point));
                }
                (impact.point, -dir, ImpactSurface::Enemy)
            } else if let Some(hit) = terrain {
                (
                    origin + dir * hit.distance,
                    hit.normal,
                    ImpactSurface::from_surface(hit.surface),
                )
            } else {
                continue;
            };
            if surface == ImpactSurface::Enemy || impact_audio.is_none() {
                impact_audio = Some(AudioEvent::at(surface.sound(), point));
            }
            let chance = match surface {
                ImpactSurface::Metal => 0.24,
                ImpactSurface::Concrete => 0.07,
                _ => 0.0,
            };
            let shot = self.objects.weapon().shots;
            if self.time - self.last_ricochet_time > 0.22
                && deterministic_audio_roll(shot, u32::from(pellet)) < chance
            {
                self.last_ricochet_time = self.time;
                let mut event = AudioEvent::at(SoundCue::Ricochet, point);
                event.gain = 0.75;
                ricochet_audio = Some(event);
            }
            let impact_seed = shot.wrapping_mul(173).wrapping_add(u32::from(pellet));
            self.impact_marks.add(point, normal, impact_seed, surface);
            if pellet % 3 == 0 {
                self.sparks
                    .extend(burst(point, normal, dir, impact_seed, surface));
            }
        }
        if struck {
            self.objects.weapon_mut().hits += 1;
        }
        if let Some(event) = impact_audio {
            self.audio_events.push(event);
        }
        self.audio_events.extend(death_audio);
        if let Some(event) = ricochet_audio {
            self.audio_events.push(event);
        }
        let ads = self
            .objects
            .weapon()
            .aim_fraction(self.objects.player().ads);
        let kick = self
            .objects
            .weapon()
            .recoil_impulse(ads, self.objects.player().crouching);
        let shake = self
            .objects
            .weapon()
            .firing_shake(ads, self.objects.player().crouching);
        self.objects.player_mut().add_recoil(kick);
        self.objects.player_mut().on_fire_shake(shake);
        let crouching = self.objects.player().crouching;
        self.objects
            .weapon_mut()
            .record_pac9_firing_kick(ads, crouching);
    }

    fn simulate(&mut self, dt: f32, input: &Input) {
        self.time += dt;
        self.phase_time += dt;
        self.objects.prepare_frame(input);
        self.objects.tick_phase(SimulationPhase::Movement, dt);
        let (stepped, position, sprinting) = {
            let player = self.objects.player_mut();
            (player.take_footstep(), player.pos, player.sprinting)
        };
        if stepped {
            let mut event = AudioEvent::local(footstep_cue(&self.level, position));
            event.gain = if sprinting { 0.8 } else { 0.55 };
            self.audio_events.push(event);
        }
        let sprinting = self.objects.player().sprinting;
        self.objects
            .weapon_mut()
            .update_pac9_stance(input, sprinting, dt);
        self.objects.tick_phase(SimulationPhase::Weapons, dt);
        for cue in self.objects.weapon_mut().take_audio_cues() {
            let sound = match cue {
                WeaponCue::DryFire => SoundCue::WeaponDry,
                WeaponCue::ReloadStart => SoundCue::ReloadStart,
                WeaponCue::ReloadMagOut => SoundCue::ReloadMagOut,
                WeaponCue::ReloadMagIn => SoundCue::ReloadMagIn,
                WeaponCue::ReloadBolt => SoundCue::ReloadBolt,
            };
            self.audio_events.push(AudioEvent::local(sound));
        }
        let player = self.objects.player();
        let (ads, speed, grounded, crouching, vertical_speed) = (
            player.ads,
            Vector3::new(player.vel.x, 0.0, player.vel.z).length(),
            player.on_ground,
            player.crouching,
            player.vel.y,
        );
        let ads = self.objects.weapon().aim_fraction(ads);
        self.objects
            .weapon_mut()
            .update_pac9_view_bob(speed, grounded, dt);
        self.objects
            .weapon_mut()
            .update_pac9_inspection(input, speed, dt);
        self.objects
            .weapon_mut()
            .update_pac9_jump(vertical_speed, grounded, dt);
        self.objects
            .weapon_mut()
            .update_spread(ads, speed, grounded, crouching, dt);
        if self.objects.take_weapon_trigger() {
            self.fire();
        }
        self.interact(input, dt);
        self.update_spawning(dt);
        let enemy_ids = self.objects.enemy_ids();
        let telegraphing_before: Vec<_> = enemy_ids
            .iter()
            .copied()
            .filter(|&id| {
                self.objects
                    .enemy(id)
                    .is_some_and(|enemy| enemy.attack.is_telegraphing())
            })
            .collect();
        let engaged_before: Vec<_> = enemy_ids
            .iter()
            .copied()
            .filter(|&id| {
                self.objects
                    .enemy(id)
                    .is_some_and(|enemy| enemy.awareness.mode == EnemyMode::Engage)
            })
            .collect();
        self.objects.tick_phase(SimulationPhase::Enemies, dt);
        let newly_engaged: Vec<_> = self
            .objects
            .enemy_ids()
            .into_iter()
            .filter(|id| !engaged_before.contains(id))
            .filter_map(|id| {
                self.objects.enemy(id).and_then(|enemy| {
                    (enemy.awareness.mode == EnemyMode::Engage).then_some((enemy.kind, enemy.pos))
                })
            })
            .collect();
        if self.time - self.last_enemy_alert_time > 0.12
            && let Some((kind, position)) = newly_engaged.first().copied()
        {
            self.audio_events
                .push(enemy_alert_audio_event(kind, position));
            self.last_enemy_alert_time = self.time;
        }
        let telegraph_starts = newly_telegraphing_enemies(&self.objects, &telegraphing_before);
        for (kind, position) in telegraph_starts {
            let cue = match kind {
                EnemyKind::Gull => SoundCue::TelegraphGull,
                EnemyKind::Hound => SoundCue::TelegraphHound,
            };
            self.audio_events.push(AudioEvent::at(cue, position));
        }
        for step in self.objects.take_enemy_steps() {
            let mut event = AudioEvent::at(SoundCue::HoundStep, step.position);
            event.gain = (0.6 + step.speed * 0.1).clamp(0.6, 1.0);
            self.audio_events.push(event);
        }
        for attack in self.objects.take_attacks() {
            self.audio_events.push(AudioEvent::at(
                cue_for_enemy_attack(&attack.kind),
                attack.start,
            ));
            match attack.kind {
                AttackKind::GullBolt => {
                    self.objects
                        .spawn_gull_bolt(attack.start, attack.end, attack.damage);
                }
                AttackKind::GullCrash => self.resolve_gull_crash(attack),
                AttackKind::HoundHitscan => {
                    self.resolve_hound_shot(attack);
                }
                AttackKind::HoundMelee => {
                    self.objects.damage_player(attack.damage);
                    self.audio_events
                        .push(AudioEvent::local(SoundCue::PlayerHurt));
                }
            }
        }
        self.objects.tick_projectiles(dt);
        for bounce in self.objects.take_shell_bounces() {
            let mut event = AudioEvent::at(SoundCue::ShellBounce, bounce.position);
            event.gain = if bounce.metal_surface { 1.0 } else { 0.8 };
            self.audio_events.push(event);
        }
        for whiz in self.objects.take_bolt_whizzes() {
            let mut event = AudioEvent::at(SoundCue::Whiz, whiz.position);
            event.gain = whiz.gain;
            self.audio_events.push(event);
        }
        for impact in self.objects.take_bolt_impacts() {
            match impact.kind {
                BoltImpactKind::Player => {
                    self.objects.damage_player(impact.damage);
                    self.audio_events
                        .push(AudioEvent::local(SoundCue::PlayerHurt));
                }
                BoltImpactKind::Cover => {
                    self.audio_events.push(AudioEvent::at(
                        ImpactSurface::from_surface(impact.surface).sound(),
                        impact.position,
                    ));
                }
            }
        }
        if !self.player_alive() {
            self.audio_events
                .push(AudioEvent::local(SoundCue::PlayerDeath));
            self.objects.player_mut().begin_death();
            self.objects.weapon_mut().cancel_manual_inspection();
            self.phase = Phase::Dead;
            self.phase_time = 0.0;
            self.events.push(GameEvent::PlayerDefeated);
            self.announce(strings::RADIO_DEAD, 6.0);
        }
    }

    fn resolve_hound_shot(&mut self, shot: crate::actors::enemies::Attack) {
        let ray = shot.end - shot.start;
        let direction = ray.normalize_or_zero();
        let cover =
            self.objects
                .static_physics()
                .raycast_contact(shot.start, direction, ray.length());
        let end = cover.map_or(shot.end, |hit| shot.start + direction * hit.distance);
        let player = self.objects.player();
        let upper = if player.crouching { 1.0 } else { 1.5 };
        if capsule_hit_fraction(shot.start, end, player.pos, upper).is_some() {
            self.objects.damage_player(shot.damage);
            self.audio_events
                .push(AudioEvent::local(SoundCue::PlayerHurt));
        } else if let Some(hit) = cover {
            let surface = ImpactSurface::from_surface(hit.surface);
            self.sparks.extend(burst(
                end,
                hit.normal,
                direction,
                self.frames as u32,
                surface,
            ));
            self.audio_events.push(AudioEvent::at(surface.sound(), end));
        }
    }

    fn resolve_gull_crash(&mut self, crash: crate::actors::enemies::Attack) {
        let point = crash.start;
        self.sparks.extend(burst(
            point,
            Vector3::Y,
            Vector3::NEG_Y,
            self.frames as u32,
            ImpactSurface::Enemy,
        ));
        let player = self.objects.player().pos + Vector3::Y;
        let radius = crate::actors::gull_flight::CRASH_RADIUS;
        let fraction = 1.0 - point.distance(player) / radius;
        if fraction > 0.0 && self.objects.static_physics().line_of_sight(point, player) {
            self.objects.damage_player(crash.damage * fraction);
            self.audio_events
                .push(AudioEvent::local(SoundCue::PlayerHurt));
        }
    }
}

impl Game {
    fn music_gains(&self) -> [f32; 8] {
        // Native threat signals approximate the source's auto-intensity
        // event envelope; use a quiet baseline during exploration.
        let intensity = if matches!(self.phase, Phase::Playing | Phase::Paused) {
            (0.15 + 0.10 * self.enemy_count() as f32 + 0.25 * self.last_hit.clamp(0.0, 1.0))
                .min(1.0)
        } else {
            0.0
        };
        let a = crate::audio::music::gains(self.phase, intensity);
        [a[0], a[1], a[2], a[3], a[4], 0.0, 0.0, 0.0]
    }

    fn update_music_component(&mut self) {
        let gains = self.music_gains();
        use engine::platform::audio::AudioScore;
        if let Some(id) = self.objects.world.find_by_name("Music Score")
            && let Some(score) = self.objects.world.get_component_mut::<AudioScore>(id)
        {
            score.set_gains(gains);
        }
    }
}

impl GameApp for Game {
    fn drain_audio_events(&mut self) -> Vec<engine::platform::audio::AudioEvent> {
        std::mem::take(&mut self.audio_events)
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn sound_bank(&self) -> Option<&'static engine::platform::audio::SoundBank> {
        Some(crate::audio::bank())
    }
    fn audio_world(&self) -> Option<&engine::world::objects::ObjectWorld> {
        Some(&self.objects.world)
    }

    fn update(&mut self, input: &Input, dt: f32) {
        self.update_music_component();
        self.simulate_frame = self.phase == Phase::Playing;
        if self.phase != Phase::Title {
            self.objects.enter_gameplay();
        }
        self.objects.update_behaviours(dt);
        self.audio_events.clear();
        self.frames += 1;
        self.retained_hud.borrow_mut().advance(dt);
        let action = if input
            .get_user_input_service()
            .mouse_pressed(MouseButton::Left)
        {
            let (x, y) = input.get_user_input_service().pointer();
            self.retained_hud.borrow().action_at(x, y)
        } else {
            None
        };

        if let Some(which @ (HudAction::Settings | HudAction::Controls | HudAction::ClosePanel)) =
            action
        {
            self.retained_hud.borrow_mut().on_action(which);
        }
        if input.pressed(KeyCode::KeyL) || action == Some(HudAction::Language) {
            self.localization.cycle_lang();
            self.message = self.localization.text(self.message_key).to_owned();
        }
        self.message_time = (self.message_time - dt).max(0.0);
        self.warning_time = (self.warning_time - dt).max(0.0);
        self.last_hit = (self.last_hit - dt).max(0.0);
        for spark in &mut self.sparks {
            spark.advance(dt);
        }
        self.sparks.retain(|spark| spark.alive());
        match self.phase {
            Phase::Title => {
                self.phase_time += dt;
                if input.pressed(KeyCode::Enter) || action == Some(HudAction::DeployOrContinue) {
                    self.reset(false);
                }
            }
            Phase::Intro => {
                self.phase_time += dt;
                self.intro_weather_time += dt;
                if self.phase_time >= INTRO_SECONDS {
                    self.phase = Phase::Playing;
                    self.phase_time = 0.0;
                }
                if input.pressed(KeyCode::Escape) {
                    self.phase = Phase::Paused;
                }
            }
            Phase::Playing => {
                if input.pressed(KeyCode::Escape) || input.pressed(KeyCode::KeyP) {
                    self.objects.weapon_mut().cancel_manual_inspection();
                    self.phase = Phase::Paused;
                    self.phase_time = 0.0;
                }
            }
            Phase::Paused => {
                if input.pressed(KeyCode::Escape)
                    || input.pressed(KeyCode::KeyP)
                    || input.pressed(KeyCode::Enter)
                    || action == Some(HudAction::Resume)
                {
                    self.phase = Phase::Playing;
                    self.phase_time = 0.0;
                }
                if input.pressed(KeyCode::KeyR) || action == Some(HudAction::Restart) {
                    self.reset(true);
                }
            }
            Phase::Dead | Phase::Complete => {
                self.phase_time += dt;
                if self.phase == Phase::Dead {
                    self.objects.player_mut().advance_death_camera(dt);
                }
                if input.pressed(KeyCode::Enter)
                    || input.primary_pressed
                    || input.pressed(KeyCode::KeyR)
                {
                    self.retries += 1;
                    self.reset(true);
                }
            }
        }
    }

    fn fixed_update(&mut self, input: &Input, dt: f32) {
        if matches!(self.phase, Phase::Intro | Phase::Playing) {
            self.objects.weapon_mut().advance_pac9_view_time(dt);
        }
        if self.simulate_frame && self.phase == Phase::Playing {
            self.simulate(dt, input);
        }
    }

    fn allow_dynamic_resolution(&self) -> bool {
        self.graphic_quality != engine::GraphicQuality::Test
    }
    fn wants_mouse(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }
    fn camera(&self) -> Camera {
        if self.phase == Phase::Title {
            crate::presentation::title_camera::camera(self.phase_time)
        } else {
            self.objects.player().camera()
        }
    }
    fn draw(&self, scene: &mut Scene, ui: &mut Ui) {
        scene.environment_seconds = self.time + self.intro_weather_time;
        scene.reflection_plane_y = Some(0.0);
        self.objects.draw(scene);
        for i in 0..3 {
            if self.relay(i).cut {
                scene.emissive(
                    Primitive::Sphere,
                    self.objects.relay_position(i) + Vector3::Y * 2.2,
                    Vector3::splat(0.23),
                    Color::rgb(0.98, 0.25, 0.13),
                    0.7,
                );
            }
        }
        self.objects.draw_enemies(scene);
        if !matches!(self.phase, Phase::Title | Phase::Dead | Phase::Complete) {
            self.objects.weapon().draw(
                scene,
                self.objects.player().camera(),
                self.objects
                    .weapon()
                    .aim_fraction(self.objects.player().ads),
                self.objects.player().sprinting,
            );
        }
        if self.phase != Phase::Title {
            crate::world::rain::draw(scene, self.graphic_quality);
        }
        self.impact_marks.draw(scene);
        for spark in &self.sparks {
            spark.draw(scene);
        }
        crate::presentation::hud::draw(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon::WeaponKind;
    use engine::assets::localization::Lang;

    fn step(game: &mut Game, input: &Input) {
        let dt = engine::platform::runtime::FIXED_TICK_SECONDS;
        game.update(input, dt);
        game.fixed_update(input, dt);
    }

    #[test]
    fn hound_hitscan_hurts_only_when_the_ray_reaches_the_player() {
        use crate::{actors::enemies::Attack, mission::behaviours::StaticPhysics};
        use engine::world::physics::CollisionWorld;
        use std::sync::Arc;

        let mut game = Game::new();
        game.reset(true);
        let player = game.objects.player().pos + Vector3::Y;
        let start = player + Vector3::Z * 4.0;
        let shot = |end| Attack {
            start,
            end,
            damage: 5.0,
            kind: AttackKind::HoundHitscan,
        };
        let mut blocked = CollisionWorld::default();
        blocked.add(player + Vector3::Z * 2.0, Vector3::splat(1.0));
        game.objects
            .world
            .insert_resource(StaticPhysics(Arc::new(blocked)));
        game.resolve_hound_shot(shot(player - Vector3::Z));
        assert_eq!(game.player_health(), 100.0);
        assert!(
            GameApp::drain_audio_events(&mut game)
                .iter()
                .all(|event| event.cue != SoundCue::PlayerHurt.id())
        );

        game.objects
            .world
            .insert_resource(StaticPhysics(Arc::default()));
        game.resolve_hound_shot(shot(player + Vector3::X * 2.0));
        assert_eq!(game.player_health(), 100.0);
        game.resolve_hound_shot(shot(player - Vector3::Z));
        assert_eq!(game.player_health(), 95.0);
        assert!(
            GameApp::drain_audio_events(&mut game)
                .iter()
                .any(|event| event.cue == SoundCue::PlayerHurt.id())
        );
    }

    #[test]
    fn quay_ladder_connects_apron_and_workboat_in_both_directions() {
        use crate::world::{LADDER_BOAT, LADDER_SHORE};

        let level = Level::new();
        let objects = MissionObjects::new(&level);
        let physics = objects.static_physics();
        let mut player = Player::new();
        let mut input = Input::default();
        player.pos = LADDER_SHORE;
        input.set_key(KeyCode::KeyE, true);
        input.set_key(KeyCode::KeyS, true);
        for _ in 0..60 {
            player.update(&input, physics, 1.0 / 60.0);
            input.end_frame();
        }
        assert!(player.pos.distance(LADDER_BOAT) < 0.25, "{:?}", player.pos);
        assert!(player.on_ground);
        input.set_key(KeyCode::KeyE, false);
        input.set_key(KeyCode::KeyS, false);
        input.set_key(KeyCode::KeyW, true);
        input.set_key(KeyCode::KeyE, true);
        for _ in 0..50 {
            player.update(&input, physics, 1.0 / 60.0);
            input.end_frame();
        }
        assert!(player.pos.distance(LADDER_SHORE) < 0.18, "{:?}", player.pos);
        assert!(player.on_ground);
    }

    #[test]
    fn yard_stairs_treads_are_walkable_from_the_lower_approach() {
        let level = Level::new();
        let objects = MissionObjects::new(&level);
        let mut player = Player::new();
        player.pos = Vector3::new(-2.2, 0.0, 12.42);
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        let highest = (0..60)
            .map(|_| {
                player.update(&input, objects.static_physics(), 1.0 / 60.0);
                player.pos.y
            })
            .fold(0.0, f32::max);
        assert!(highest >= 2.45, "highest tread reached: {highest}");
    }

    #[test]
    fn five_source_quality_tiers_reach_texture_assets_and_reset() {
        let mut counts = Vec::new();
        for tier in engine::GraphicQuality::ALL {
            let mut game = Game::with_graphic_quality(tier);
            let atlas = game
                .level
                .geometry
                .visual_assets
                .as_ref()
                .and_then(|v| v.detail_texture.as_ref())
                .expect("quality tier material map");
            assert_eq!(atlas.width, tier.preset().texture_resolution);
            assert_eq!(atlas.height, tier.preset().texture_resolution);
            counts.push(game.weapon().model_complexity());
            game.reset(true);
            assert_eq!(game.graphic_quality, tier);
        }
        assert!(
            counts[4] >= counts[1],
            "Ultra must not use a smaller weapon prefab than Low"
        );
    }

    #[test]
    fn source_rain_sound_uses_stereo_engine_asset_at_twenty_percent() {
        let game = Game::new();
        use engine::platform::audio::{AudioBus, AudioSource};
        let world = GameApp::audio_world(&game).expect("audio scene");
        let (_, source) = world
            .active_components::<AudioSource>()
            .next()
            .expect("weather source");
        let pcm = source.clip().samples();
        assert_eq!(source.bus, AudioBus::Ambience);
        assert!((source.volume - 0.20).abs() < 1e-6);
        assert!(std::ptr::eq(
            pcm.as_ptr(),
            engine::assets::pcg::rain::rain_stereo_loop().as_ptr()
        ));
        assert_eq!(
            pcm.len(),
            engine::platform::audio::SAMPLE_RATE as usize * 6 * 2
        );
        assert_eq!(source.clip().channels(), 2);
        assert!(GameApp::background_music(&game).is_none());
    }

    #[test]
    fn score_and_weather_use_independent_native_loops_and_phase_gains() {
        let mut game = Game::new();
        let weather = GameApp::audio_world(&game)
            .expect("audio world")
            .active_components::<engine::platform::audio::AudioSource>()
            .next()
            .expect("weather")
            .1
            .clip()
            .samples();
        let score = GameApp::audio_world(&game)
            .expect("world")
            .active_components::<engine::platform::audio::AudioScore>()
            .next()
            .expect("score")
            .1
            .layers();
        assert_eq!(score.len(), 5);
        assert_ne!(weather.as_ptr(), score[0].as_ptr());
        let title = game.music_gains();
        assert!(title[0] > 0.0 && title[4] > 0.0);
        assert_eq!(title[2], 0.0);
        game.reset(true);
        let playing = game.music_gains();
        assert!(playing[0] > 0.0 && playing[1] > 0.0);
        assert_eq!(playing[4], 0.0);
        game.update_music_component();
        let component = GameApp::audio_world(&game)
            .expect("world")
            .active_components::<engine::platform::audio::AudioScore>()
            .next()
            .expect("score")
            .1;
        assert_eq!(component.gains(), &playing);

        game.phase = Phase::Paused;
        assert!(game.music_gains()[0] < playing[0]);
    }

    /// Exercise the real GameObject-held interaction and its one-shot native event.
    fn complete_relay(game: &mut Game, index: usize) {
        game.objects.enter_gameplay();
        for _ in 0..150 {
            game.objects.update_relays(Some(index), true, 1.0 / 60.0);
        }
        let completed = game.objects.completed_relays();
        assert_eq!(completed, vec![index]);
        for relay in completed {
            game.cut_relay(relay);
        }
    }
    #[test]
    fn mission_requires_three_relays() {
        let mut game = Game::new();
        assert!(!game.all_cut());
        complete_relay(&mut game, 0);
        complete_relay(&mut game, 1);
        assert_eq!(game.cut_count(), 2);
        assert!(!game.all_cut());
        complete_relay(&mut game, 2);
        assert!(game.all_cut());
    }
    #[test]
    fn reset_restores_mission_state() {
        let mut game = Game::new();
        complete_relay(&mut game, 0);
        game.reset(true);
        assert_eq!(game.cut_count(), 0);
        assert_eq!(game.weapon().ammo(), 30);
        assert_eq!(game.phase, Phase::Playing);
    }
    #[test]
    fn title_scene_switches_to_game_scene_and_retains_offshore_backdrop() {
        let mut game = Game::new();
        let ship = game
            .objects
            .world
            .find_by_name("KITTIWAKE Offshore Ship")
            .expect("persistent offshore ship");
        let player = game.objects.player_id();
        assert_eq!(game.phase, Phase::Title);
        assert_eq!(game.objects.world.active_in_hierarchy(player), Some(false));
        assert_eq!(game.objects.world.active_in_hierarchy(ship), Some(true));
        let mut input = Input::default();
        input.set_key(KeyCode::Enter, true);
        step(&mut game, &input);
        assert_eq!(game.phase, Phase::Intro);
        assert_eq!(game.objects.world.active_in_hierarchy(player), Some(true));
        assert_eq!(game.objects.world.active_in_hierarchy(ship), Some(true));
        game.objects.enter_title();
        assert_eq!(game.objects.world.active_in_hierarchy(player), Some(false));
        assert_eq!(game.objects.world.active_in_hierarchy(ship), Some(true));
    }

    #[test]
    fn default_game_assigns_digits_one_to_five_and_persists_across_restart() {
        let mut game = Game::new();
        game.reset(true);
        assert!(game.weapon().expanded_weapons());
        assert_eq!(game.weapon().selected(), WeaponKind::Smg);
        assert_eq!(game.weapon().ammo(), 30);
        assert_eq!(game.weapon().reserve(), 150);
        for (key, expected) in [
            (KeyCode::Digit2, WeaponKind::Rifle),
            (KeyCode::Digit3, WeaponKind::Shotgun),
            (KeyCode::Digit4, WeaponKind::Dmr),
            (KeyCode::Digit5, WeaponKind::Sniper),
            (KeyCode::Digit1, WeaponKind::Smg),
        ] {
            let mut input = Input::default();
            input.set_key(key, true);
            step(&mut game, &input);
            assert_eq!(game.weapon().selected(), expected);
        }
        let mut scene = Scene::default();
        let mut hud = Ui::new(1280, 720);
        game.draw(&mut scene, &mut hud);
        let hint = game.localization.text(strings::WEAPON_SWITCH);
        assert!(hud.text_commands.iter().all(|cmd| cmd.text != hint));
        game.reset(true);
        assert_eq!(game.weapon().selected(), WeaponKind::Smg);
        assert!(game.weapon().expanded_weapons());
        let mut input = Input::default();
        input.set_key(KeyCode::Digit5, true);
        step(&mut game, &input);
        assert_eq!(game.weapon().selected(), WeaponKind::Sniper);
        let mut alternate_hud = Ui::new(1280, 720);
        game.draw(&mut Scene::default(), &mut alternate_hud);
        assert!(
            alternate_hud
                .text_commands
                .iter()
                .any(|cmd| cmd.text == game.localization.text(strings::WEAPON_SWITCH))
        );
    }

    #[test]
    fn mission_reinforcements_start_in_investigation_mode() {
        let mut game = Game::new();
        game.reset(true);
        let input = Input::default();
        for _ in 0..60 {
            step(&mut game, &input);
        }
        let counts = game.enemy_mode_counts();
        assert!(
            counts[1] + counts[2] + counts[3] > 0,
            "Scripted reinforcements must pursue mission reports, even beyond ordinary hearing range"
        );
    }

    #[test]
    fn paused_game_freezes_active_bolt_and_restart_clears_it() {
        let mut game = Game::new();
        let player = game.objects.player().pos;
        let id = game
            .objects
            .spawn_gull_bolt(
                player + Vector3::new(0.0, 1.1, 7.0),
                player + Vector3::Y * 1.1,
                7.0,
            )
            .expect("Gull bolt");
        let origin = game
            .objects
            .world
            .get_component::<crate::actors::projectile::GullBolt>(id)
            .expect("owned projectile")
            .position;
        game.phase = Phase::Paused;
        for _ in 0..30 {
            step(&mut game, &Input::default());
        }
        assert_eq!(
            game.objects
                .world
                .get_component::<crate::actors::projectile::GullBolt>(id)
                .expect("paused projectile")
                .position,
            origin
        );
        game.phase = Phase::Playing;
        step(&mut game, &Input::default());
        assert_ne!(
            game.objects
                .world
                .get_component::<crate::actors::projectile::GullBolt>(id)
                .expect("resumed projectile")
                .position,
            origin
        );
        game.reset(true);
        assert!(game.objects.bolt_ids().is_empty());
        assert!(!game.objects.world.contains(id));
    }

    #[test]
    fn hound_melee_windup_hits_once_then_pause_freezes_recovery() {
        use crate::{
            actors::{awareness::EnemyMode, enemies::EnemyKind, hound_melee::MeleeStage},
            mission::behaviours::StaticPhysics,
        };
        use engine::world::physics::CollisionWorld;
        use std::sync::Arc;
        let mut game = Game::new();
        game.phase = Phase::Playing;
        let player = game.objects.player().pos;
        game.objects
            .world
            .insert_resource(StaticPhysics(Arc::new(CollisionWorld::default())));
        let id = game
            .objects
            .spawn_enemy(EnemyKind::Hound, player + Vector3::Z * 2.65)
            .expect("nearby Hound");
        {
            let hound = game.objects.enemy_mut(id).expect("Hound Component");
            hound.awareness.mode = EnemyMode::Engage;
            hound.awareness.facing = -Vector3::Z;
            hound.cooldown = 0.0;
        }
        for _ in 0..12 {
            step(&mut game, &Input::default());
        }
        assert_eq!(game.player_health(), 100.0);
        assert!(game.objects.enemy(id).expect("hound").melee.is_winding_up());
        game.phase = Phase::Paused;
        let position = game.objects.enemy(id).expect("hound").pos;
        let stage = game.objects.enemy(id).expect("hound").melee.stage;
        for _ in 0..30 {
            step(&mut game, &Input::default());
        }
        assert_eq!(game.objects.enemy(id).expect("paused hound").pos, position);
        assert_eq!(
            game.objects.enemy(id).expect("paused hound").melee.stage,
            stage
        );
        game.phase = Phase::Playing;
        for _ in 0..100 {
            step(&mut game, &Input::default());
        }
        assert_eq!(
            game.player_health(),
            85.0,
            "one Hound lunge must deal exactly the reference 15 melee damage"
        );
        assert!(matches!(
            game.objects.enemy(id).expect("hound").melee.stage,
            MeleeStage::Ready | MeleeStage::Recovery { .. }
        ));
    }

    #[test]
    fn playing_game_resolves_bolts_on_arrival_not_on_launch() {
        let mut game = Game::new();
        game.phase = Phase::Playing;
        let position = game.objects.player().pos;
        assert!(
            game.objects
                .spawn_gull_bolt(
                    position + Vector3::new(0.0, 1.1, 7.0),
                    position + Vector3::Y * 1.1,
                    7.0,
                )
                .is_some()
        );
        let input = Input::default();
        for _ in 0..3 {
            step(&mut game, &input);
        }
        assert_eq!(game.player_health(), 100.0);
        for _ in 0..12 {
            step(&mut game, &input);
        }
        assert_eq!(
            game.player_health(),
            93.0,
            "one projectile must damage only after actual swept contact"
        );
        assert!(game.objects.bolt_ids().is_empty());
    }

    #[test]
    fn manual_inspection_in_live_mission_preserves_authoritative_fire_and_pause() {
        let mut game = Game::new();
        game.reset(true);
        let mut g = Input::default();
        g.set_key(KeyCode::KeyG, true);
        step(&mut game, &g);
        assert!(game.weapon().is_manually_inspecting());
        for _ in 0..39 {
            step(&mut game, &Input::default());
        }
        assert_eq!(game.weapon().shots, 0);
        let mut fire = Input::default();
        fire.primary = true;
        fire.primary_pressed = true;
        step(&mut game, &fire);
        assert_eq!(game.weapon().shots, 1);
        assert!(!game.weapon().is_manually_inspecting());
        for _ in 0..15 {
            step(&mut game, &Input::default());
        }
        step(&mut game, &g);
        assert!(game.weapon().is_manually_inspecting());
        let mut pause = Input::default();
        pause.set_key(KeyCode::Escape, true);
        step(&mut game, &pause);
        assert_eq!(game.phase, Phase::Paused);
        assert!(!game.weapon().is_manually_inspecting());
    }

    #[test]
    fn native_weapon_trigger_feeds_player_owned_two_part_recoil() {
        let mut game = Game::new();
        game.reset(true);
        let mut fire = Input::default();
        fire.primary = true;
        fire.primary_pressed = true;
        step(&mut game, &fire);
        assert_eq!(game.weapon().shots, 1);
        assert!(game.player().pitch > 0.0);
        assert_ne!(game.player().camera().pitch, game.player().pitch);
        assert!((game.player().aim_forward().y.asin() - game.player().pitch).abs() < 1e-6);
        step(&mut game, &Input::default());
        assert!(game.player().camera().pitch.is_finite());
        assert!(game.player().camera().pitch > game.player().pitch);
    }

    #[test]
    fn native_player_death_camera_progresses_and_quick_restart_resets_view() {
        let mut game = Game::new();
        game.reset(true);
        assert!(game.objects.damage_player(200.0));
        step(&mut game, &Input::default());
        assert_eq!(game.phase, Phase::Dead);
        let initial = game.player().camera();
        for _ in 0..70 {
            step(&mut game, &Input::default());
        }
        let collapsed = game.player().camera();
        assert!(collapsed.eye.y < initial.eye.y - 1.0);
        assert!(collapsed.roll > 1.0);
        assert!(!game.player_alive());
        let mut restart = Input::default();
        restart.set_key(KeyCode::KeyR, true);
        step(&mut game, &restart);
        assert_eq!(game.phase, Phase::Playing);
        assert!(game.player_alive());
        assert_eq!(game.player().camera().roll, 0.0);
        assert_eq!(
            game.player().camera().eye.y - game.player().pos.y,
            crate::actors::player::EYE_HEIGHT
        );
    }

    #[test]
    fn reference_enemy_fire_cues_distinguish_gull_hound_and_melee() {
        assert_eq!(
            cue_for_enemy_attack(&AttackKind::GullBolt),
            SoundCue::GullFire
        );
        assert_eq!(
            cue_for_enemy_attack(&AttackKind::HoundHitscan),
            SoundCue::HoundFire
        );
        assert_eq!(
            cue_for_enemy_attack(&AttackKind::HoundMelee),
            SoundCue::Impact
        );
    }

    #[test]
    fn source_footsteps_use_container_metal_and_normal_concrete_cues() {
        let level = Level::new();
        assert_eq!(
            footstep_cue(&level, Vector3::new(-19.45, 0.0, -5.12)),
            SoundCue::FootstepMetal
        );
        assert_eq!(
            footstep_cue(&level, crate::world::START),
            SoundCue::Footstep
        );
        let mut game = Game::new();
        game.reset(true);
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        let mut heard = 0;
        for _ in 0..120 {
            step(&mut game, &input);
            heard += GameApp::drain_audio_events(&mut game)
                .into_iter()
                .filter(|event| {
                    event.cue == SoundCue::Footstep.id() && (event.gain - 0.55).abs() < 1e-6
                })
                .count();
        }
        assert!(
            heard > 0,
            "grounded walking must produce source concrete cues"
        );
    }

    #[test]
    fn source_pac9_acoustic_tail_is_gated_and_uses_warehouse_interior() {
        let mut game = Game::new();
        game.reset(true);
        let mut fire = Input::default();
        fire.primary = true;
        step(&mut game, &fire);
        let first = GameApp::drain_audio_events(&mut game);
        assert!(first.iter().any(|e| e.cue == SoundCue::WeaponFire.id()));
        assert!(
            first
                .iter()
                .any(|e| e.cue == SoundCue::WeaponTailOutdoor.id())
        );
        for _ in 0..14 {
            step(&mut game, &fire);
            assert!(
                GameApp::drain_audio_events(&mut game)
                    .iter()
                    .all(|e| e.cue != SoundCue::WeaponTailOutdoor.id()),
                "Browser rifle tail must not play every 720RPM shot"
            );
        }

        game.reset(true);
        game.objects.player_mut().pos = Vector3::new(0.0, 0.0, -20.0);
        step(&mut game, &fire);
        let indoor = GameApp::drain_audio_events(&mut game);
        assert!(
            indoor
                .iter()
                .any(|e| e.cue == SoundCue::WeaponTailIndoor.id())
        );
        assert!(
            indoor
                .iter()
                .all(|e| e.cue != SoundCue::WeaponTailOutdoor.id())
        );
    }

    #[test]
    fn pac9_firing_cycles_four_source_kr_timbres_and_reset_rearms_first() {
        let mut game = Game::new();
        game.reset(true);
        let expected = [
            SoundCue::WeaponFire,
            SoundCue::WeaponFireB,
            SoundCue::WeaponFireC,
            SoundCue::WeaponFireD,
            SoundCue::WeaponFire,
        ];
        for cue in expected {
            game.audio_events.clear();
            game.fire();
            assert_eq!(game.audio_events[0].cue, cue);
        }
        game.reset(true);
        game.fire();
        assert_eq!(game.audio_events[0].cue, SoundCue::WeaponFire);
    }

    #[test]
    fn native_game_audio_emits_only_on_authoritative_fire_and_drains_once() {
        let mut game = Game::new();
        game.reset(true);
        let mut trigger = Input::default();
        trigger.primary = true;
        trigger.primary_pressed = true;
        step(&mut game, &trigger);
        let sounds = GameApp::drain_audio_events(&mut game);
        assert_eq!(
            sounds
                .iter()
                .filter(|e| e.cue == SoundCue::WeaponFire.id())
                .count(),
            1
        );
        assert!(GameApp::drain_audio_events(&mut game).is_empty());
        step(&mut game, &Input::default());
        assert!(
            GameApp::drain_audio_events(&mut game)
                .iter()
                .all(|e| e.cue != SoundCue::WeaponFire.id())
        );
    }

    #[test]
    fn player_shot_marks_static_cargo_and_reset_clears_it() {
        let mut game = Game::new();
        game.reset(true);
        let player = game.objects.player_mut();
        player.pos = Vector3::new(-19.45, 0.0, -2.0);
        player.yaw = 0.0;
        player.pitch = 0.0;
        game.fire();
        assert_eq!(game.impact_marks.len(), 1);
        game.reset(true);
        assert_eq!(game.impact_marks.len(), 0);
    }

    #[test]
    fn source_surface_impacts_keep_world_position_and_material_identity() {
        let game = Game::new();
        let physics = game.objects.static_physics();
        for (origin, direction, expected) in [
            (
                Vector3::new(-19.45, 1.0, -2.0),
                Vector3::NEG_Z,
                ImpactSurface::Metal,
            ),
            (
                crate::world::START + Vector3::Y,
                Vector3::NEG_Y,
                ImpactSurface::Concrete,
            ),
            (
                Vector3::new(34.0, 2.0, -2.0),
                Vector3::NEG_Y,
                ImpactSurface::Water,
            ),
        ] {
            let hit = physics.raycast_contact(origin, direction, 10.0).unwrap();
            assert_eq!(ImpactSurface::from_surface(hit.surface), expected);
            assert_eq!(hit.normal, -direction);
        }
    }

    #[test]
    fn source_enemy_telegraphs_emit_once_on_the_ready_to_warning_transition() {
        use crate::actors::attack_cycle::AttackStage;
        let mut objects = MissionObjects::new(&Level::new());
        let id = objects
            .spawn_enemy(EnemyKind::Hound, Vector3::new(4.0, 0.0, -12.0))
            .expect("Hound");
        let before = Vec::new();
        objects.enemy_mut(id).unwrap().attack.stage = AttackStage::Telegraph { remaining: 0.5 };

        let starts = newly_telegraphing_enemies(&objects, &before);
        assert_eq!(
            starts,
            vec![(EnemyKind::Hound, Vector3::new(4.0, 0.0, -12.0))]
        );
        assert!(
            newly_telegraphing_enemies(&objects, &[id]).is_empty(),
            "a sustained warning must not replay its one-shot cue"
        );
    }

    #[test]
    fn enemy_death_audio_preserves_actor_type_and_world_position() {
        let position = Vector3::new(7.0, 2.5, -13.0);
        let gull = enemy_death_audio_event(EnemyKind::Gull, position);
        let hound = enemy_death_audio_event(EnemyKind::Hound, position);
        assert_eq!(gull.cue, SoundCue::GullDeath);
        assert_eq!(hound.cue, SoundCue::HoundDeath);
        assert_eq!(gull.position, Some(position));
        assert_eq!(hound.position, Some(position));
    }

    #[test]
    fn source_enemy_noise_alert_emits_once_when_patrol_becomes_investigate() {
        let mut objects = MissionObjects::new(&Level::new());
        let id = objects
            .spawn_enemy(EnemyKind::Gull, Vector3::new(5.0, 5.0, -9.0))
            .expect("Gull");
        assert_eq!(objects.enemy(id).unwrap().awareness.mode, EnemyMode::Patrol);
        objects.alert_enemies(Vector3::ZERO, 40.0);
        let alerted = newly_alerted_enemies(&objects, &[id]);
        assert_eq!(
            alerted,
            vec![(EnemyKind::Gull, Vector3::new(5.0, 5.0, -9.0))]
        );
        let still_patrolling: Vec<_> = objects
            .enemy_ids()
            .into_iter()
            .filter(|&enemy_id| {
                objects
                    .enemy(enemy_id)
                    .is_some_and(|enemy| enemy.awareness.mode == EnemyMode::Patrol)
            })
            .collect();
        assert!(newly_alerted_enemies(&objects, &still_patrolling).is_empty());
        let event = enemy_alert_audio_event(alerted[0].0, alerted[0].1);
        assert_eq!(event.cue, SoundCue::EnemyAlertGull);
        assert_eq!(event.position, Some(alerted[0].1));
        assert!((event.gain - 0.9).abs() < 1e-6);
        let hound_event = enemy_alert_audio_event(EnemyKind::Hound, alerted[0].1);
        assert_eq!(hound_event.cue, SoundCue::EnemyAlertHound);
        assert_eq!(hound_event.position, Some(alerted[0].1));
    }

    #[test]
    fn deterministic_ricochet_roll_is_stable_and_bounded() {
        let first = deterministic_audio_roll(127, 3);
        assert_eq!(first, deterministic_audio_roll(127, 3));
        assert!((0.0..=1.0).contains(&first));
        assert_ne!(first, deterministic_audio_roll(128, 3));
    }

    #[test]
    fn player_death_transition_emits_one_source_shaped_death_cue() {
        let mut game = Game::new();
        game.reset(true);
        game.objects.player_health_mut().damage(500.0);
        game.simulate(1.0 / 60.0, &Input::default());
        assert_eq!(game.phase, Phase::Dead);
        let events = GameApp::drain_audio_events(&mut game);
        assert_eq!(
            events
                .iter()
                .filter(|event| event.cue == SoundCue::PlayerDeath.id())
                .count(),
            1
        );
        assert!(
            events
                .iter()
                .find(|event| event.cue == SoundCue::PlayerDeath.id())
                .is_some_and(|event| event.position.is_none())
        );
    }

    #[test]
    fn source_weapon_fire_spawns_a_casing_that_emits_a_spatial_bounce() {
        let mut game = Game::new();
        game.reset(true);
        game.fire();
        assert_eq!(game.objects.shell_ids().len(), 1);
        for _ in 0..90 {
            game.simulate(1.0 / 60.0, &Input::default());
        }
        let events = GameApp::drain_audio_events(&mut game);
        assert!(
            events
                .iter()
                .any(|event| event.cue == SoundCue::ShellBounce.id()),
            "the ejected casing should reach a surface and play its bounce"
        );
    }

    #[test]
    fn default_locale_is_english() {
        let game = Game::new();
        assert_eq!(game.localization.active(), Lang::En_Us);
    }
}
