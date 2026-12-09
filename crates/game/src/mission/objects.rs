//! Mission GameObjects: shared level geometry, player root and modular relay actors.
use std::sync::Arc;

use engine::{
    assets::pcg::{Quality, generate},
    math::{Matrix4x4, Quaternion, Vector2, Vector3},
    platform::input::Input,
    world::{
        navigation::{GridBounds, NavigationGrid},
        objects::{
            CollisionGeometry, GameObjectId, Health, HoldInteraction, HoldInteractionBehaviour,
            Hurtbox, InteractionCompleted, InteractionFrame, InteractionSettings, ObjectWorld,
            ProximityFrame, ProximityReached, ProximityTrigger, ProximityTriggerBehaviour,
            Recovery, SceneGeometry, Transform,
        },
        scene::{Color, Scene},
        scenes::{SceneId, SceneManager, SceneRole},
    },
};

use super::{
    behaviours::{
        FrameInput, IncomingAttacks, PlayerMovementBehaviour, PlayerPosition,
        PlayerVitalsBehaviour, SimulationPhase, StaticNavigation, StaticPhysics,
        WeaponControlBehaviour, WeaponTrigger,
    },
    relay::Relay,
};
use crate::{
    actors::{
        aiming::PlayerMotion,
        awareness::EnemyMode,
        combat_tokens::CombatTokens,
        enemies::{Attack, CombatRng, Enemy, EnemyKind, EnemyModels, EnemySkin, EnemyStep, Impact},
        enemy_behaviour::EnemyActorBehaviour,
        player::Player,
        projectile::{
            BoltImpact, BoltWhiz, GullBolt, GullBoltBehaviour, MAX_BOLTS, MAX_SHELL_CASINGS,
            PlayerBoltTarget, ShellBounce, ShellCasing, ShellCasingBehaviour,
        },
    },
    weapon::Weapon,
    world::{
        CRANE_SITES, EXTRACTION, FORKLIFT_POSITIONS, Level, RELAY_POSITIONS,
        forklift_pcg::Forklift,
        industrial_pcg::{GantryCrane, QuayHardware},
        relay_pcg::RelayCabinet,
        ship_pcg::{Kittiwake, SHIP_ORIGIN},
        warehouse_pcg::WarehouseFront,
    },
};

/// Owns named game objects, their components and behaviour lifecycle.
///
/// The port geometry stays a single shared SceneGeometry component so the
/// existing instanced renderer and low-end hardware profile are preserved.
pub struct MissionObjects {
    pub world: ObjectWorld,
    pub scenes: SceneManager,
    title_scene: SceneId,
    game_scene: SceneId,
    relays: [GameObjectId; 3],
    player: GameObjectId,
    director: GameObjectId,
    extraction: GameObjectId,
    cargo_objects: Vec<GameObjectId>,
    warehouse_visual: GameObjectId,
    forklift_objects: [GameObjectId; 1],
    crane_objects: [GameObjectId; 1],
    quay_hardware: GameObjectId,
    bolts_root: GameObjectId,
    shells_root: GameObjectId,
    pcg_quality: Quality,
}
impl MissionObjects {
    pub fn new(level: &Level) -> Self {
        Self::with_quality(level, Quality::High)
    }

    pub fn with_quality(level: &Level, quality: Quality) -> Self {
        let mut world = ObjectWorld::new();
        let map = world.spawn("Saltline Port");
        use engine::platform::audio::{
            AudioBus, AudioClip, AudioListener, AudioMixer, AudioScore, AudioSource,
        };
        let weather = world
            .spawn_child(map, "Weather Audio")
            .expect("persistent port");
        let rain = AudioClip::from_static(engine::assets::pcg::rain::rain_stereo_loop(), 2)
            .expect("source rain PCM");
        world.get_mut(weather).expect("weather").add_component(
            AudioSource::new(rain)
                .on_bus(AudioBus::Ambience)
                .looping(true)
                .with_volume(0.20)
                .play(),
        );
        let music = world
            .spawn_child(map, "Music Score")
            .expect("persistent port");
        world
            .get_mut(music)
            .expect("score")
            .add_component(AudioScore::new(crate::audio::music::stems));
        world.insert_resource(AudioMixer::default());

        let static_collision = CollisionGeometry::new(level.collision.clone());
        {
            let map_object = world.get_mut(map).expect("created map object");
            map_object.add_component(SceneGeometry::new(level.geometry.clone()));
            map_object.add_component(static_collision.clone());
        }
        let backdrop = world.spawn_child(map, "Distant Harbor").expect("map root");
        world
            .get_mut(backdrop)
            .expect("backdrop object")
            .add_component(SceneGeometry::shared(Arc::clone(&level.backdrop)).visual_only());
        let boat = world
            .spawn_child(map, "Extraction Workboat")
            .expect("map root");
        world
            .get_mut(boat)
            .expect("workboat object")
            .add_component(SceneGeometry::shared(Arc::clone(&level.boat)));
        let cargo_root = world.spawn_child(map, "Cargo Stacks").expect("map root");
        let cargo_objects: Vec<_> = level
            .cargo_visuals
            .iter()
            .enumerate()
            .map(|(index, cargo)| {
                let id = world
                    .spawn_child(cargo_root, format!("Cargo Stack {:02}", index + 1))
                    .expect("cargo group exists");
                let object = world.get_mut(id).expect("cargo object");
                object.transform = Transform::at(cargo.origin);
                object.add_component(SceneGeometry::shared(Arc::clone(&cargo.geometry)));
                object.add_component(cargo.collider.clone());
                id
            })
            .collect();
        let warehouse_visual = world
            .spawn_child(map, "Warehouse Front Hardware")
            .expect("map root");
        {
            let kit = generate(&WarehouseFront, 813, quality);
            let mut scene = Scene::default();
            kit.instance(&mut scene, Matrix4x4::IDENTITY);
            let object = world.get_mut(warehouse_visual).expect("warehouse hardware");
            object.transform = Transform::at(Vector3::new(-2.0, 0.0, -19.5));
            object.add_component(SceneGeometry::new(scene));
        }
        let forklift_root = world.spawn_child(map, "Yard Forklifts").expect("map root");
        let vehicle_quality = quality;
        let forklift_objects = std::array::from_fn(|index| {
            let id = world
                .spawn_child(forklift_root, format!("Forklift {}", index + 1))
                .expect("forklift group");
            let generated = generate(&Forklift::YARD, 6, vehicle_quality);
            let mut geometry = Scene::default();
            generated.instance(&mut geometry, Matrix4x4::IDENTITY);
            let object = world.get_mut(id).expect("forklift object");
            object.transform = Transform::at(FORKLIFT_POSITIONS[index]);
            object.transform.rotation =
                Quaternion::from_rotation_y(crate::world::forklift_pcg::YARD_YAW);
            object.add_component(SceneGeometry::new(geometry));
            id
        });
        let cranes_root = world.spawn_child(map, "Gantry Cranes").expect("map root");
        let crane_quality = quality;
        let crane_objects = std::array::from_fn(|index| {
            let id = world
                .spawn_child(cranes_root, format!("Gantry Crane {}", index + 1))
                .expect("crane group");
            let (position, scale) = CRANE_SITES[index];
            let prefab = generate(&GantryCrane { scale }, 4401 + index as u64, crane_quality);
            let mut geometry = Scene::default();
            prefab.instance(&mut geometry, Matrix4x4::IDENTITY);
            let object = world.get_mut(id).expect("crane object");
            object.transform = Transform::at(position);
            object.add_component(SceneGeometry::new(geometry));
            id
        });
        let quay_hardware = world.spawn_child(map, "Quay Hardware").expect("map root");
        {
            let prefab = generate(&QuayHardware, 701, crane_quality);
            let mut geometry = Scene::default();
            prefab.instance(&mut geometry, Matrix4x4::IDENTITY);
            let object = world.get_mut(quay_hardware).expect("quay object");
            object.transform = Transform::at(Vector3::new(29.0, 0.0, 0.0));
            object.add_component(SceneGeometry::new(geometry));
        }
        let ship_visual = world
            .spawn_child(map, "KITTIWAKE Offshore Ship")
            .expect("map root");
        {
            let prefab = generate(&Kittiwake, 90417, crane_quality);
            let mut geometry = Scene::default();
            prefab.instance(&mut geometry, Matrix4x4::IDENTITY);
            let object = world.get_mut(ship_visual).expect("offshore ship");
            object.transform = Transform::at(SHIP_ORIGIN);
            object.add_component(SceneGeometry::new(geometry));
        }
        let mission_root = world.spawn("Mission");
        let player = world
            .spawn_child(mission_root, "Player")
            .expect("mission root exists");
        {
            let object = world.get_mut(player).expect("player created");
            let movement = Player::new();
            object.transform = Transform::at(movement.pos);
            object.add_component(movement);
            object.add_component(AudioListener::Camera);
            object.add_component(Health::new(100.0).with_recovery(Recovery {
                delay_seconds: 4.0,
                units_per_second: 25.0,
            }));
            object.add_component(Hurtbox::sphere(Vector3::Y * 0.9, 0.76));
            object.add_component(Weapon::with_quality(quality));
            object.add_behaviour(PlayerVitalsBehaviour);
            object.add_behaviour(PlayerMovementBehaviour);
            object.add_behaviour(WeaponControlBehaviour);
        }
        let relay_quality = quality;
        let relays = std::array::from_fn(|index| {
            let generated = generate(&RelayCabinet, 731 + index as u64, relay_quality);
            let mut geometry = Scene::default();
            generated.instance(&mut geometry, Matrix4x4::IDENTITY);
            let id = world
                .spawn_child(mission_root, format!("Uplink {}", index + 1))
                .expect("mission root exists");
            let object = world.get_mut(id).expect("relay created");
            object.transform = Transform::at(RELAY_POSITIONS[index]);
            object.add_component(SceneGeometry::new(geometry));
            object.add_component(HoldInteraction::new(InteractionSettings::new(
                2.4,
                0.8,
                2.2,
                0.45,
                Vector3::Y * 1.15,
            )));
            object.add_behaviour(HoldInteractionBehaviour);
            id
        });
        let extraction = world
            .spawn_child(mission_root, "Extraction")
            .expect("mission root exists");
        {
            let object = world.get_mut(extraction).expect("extraction object");
            object.transform = Transform::at(EXTRACTION);
            object.add_component(ProximityTrigger::new(2.5));
            object.add_behaviour(ProximityTriggerBehaviour);
        }
        let director = world
            .spawn_child(mission_root, "Enemy Director")
            .expect("mission root exists");
        {
            let object = world.get_mut(director).expect("director created");
            object.add_component(EnemyModels::new(quality));
        }
        let bolts_root = world
            .spawn_child(mission_root, "Gull Bolts")
            .expect("mission root exists");
        let shells_root = world
            .spawn_child(mission_root, "Shell Casings")
            .expect("mission root exists");
        world.register_events::<BoltImpact>();
        world.register_events::<BoltWhiz>();
        world.register_events::<EnemyStep>();
        world.register_events::<ShellBounce>();
        world.insert_resource(PlayerBoltTarget {
            crouching: false,
            alive: true,
        });
        world.insert_resource(InteractionFrame::default());
        world.register_events::<InteractionCompleted>();
        world.register_events::<ProximityReached>();
        world.insert_resource(ProximityFrame::default());
        world.insert_resource(FrameInput::default());
        // Combine authored level bounds, cargo shell colliders and derived
        // props into the same world for movement, navigation and shots.
        let derived_collision = world.bake_colliders(&level.collision);
        let static_collision = CollisionGeometry::new(derived_collision);
        world
            .get_mut(map)
            .expect("port map")
            .add_component(static_collision.clone());
        world.insert_resource(StaticPhysics(Arc::clone(&static_collision.world)));
        world.insert_resource(StaticNavigation(Arc::new(NavigationGrid::new(
            &static_collision.world,
            GridBounds {
                min: Vector2::new(-37.0, -28.0),
                max: Vector2::new(29.0, 27.0),
                cell_size: 0.55,
            },
            0.48,
            1.25,
        ))));
        world.insert_resource(PlayerPosition(Player::new().pos));
        world.insert_resource(PlayerMotion::default());
        world.insert_resource(SimulationPhase::Movement);
        world.insert_resource(CombatTokens::default());
        world.insert_resource(CombatRng::default());
        world.insert_resource(WeaponTrigger::default());
        world.insert_resource(IncomingAttacks::default());
        let title_root = world.spawn("Title Scene");
        let mut scenes = SceneManager::new();
        scenes
            .register(&mut world, map, "Port Environment", SceneRole::Persistent)
            .expect("port scene must own a top-level root");
        let title_scene = scenes
            .register(&mut world, title_root, "Title Scene", SceneRole::Swappable)
            .expect("title scene must own a top-level root");
        let game_scene = scenes
            .register(&mut world, mission_root, "Game Scene", SceneRole::Swappable)
            .expect("game scene must own a top-level root");
        scenes
            .switch_to(&mut world, game_scene)
            .expect("game scene must be loadable");
        Self {
            world,
            scenes,
            title_scene,
            game_scene,
            relays,
            player,
            director,
            extraction,
            cargo_objects,
            warehouse_visual,
            forklift_objects,
            crane_objects,
            quay_hardware,
            bolts_root,
            shells_root,
            pcg_quality: quality,
        }
    }

    /// Keep the port backdrop loaded while replacing mission actors with the title screen.
    pub fn enter_title(&mut self) {
        self.scenes
            .switch_to(&mut self.world, self.title_scene)
            .expect("registered title scene");
    }

    /// Enable the mission subtree without reloading the persistent port environment.
    pub fn enter_gameplay(&mut self) {
        if self.scenes.active() != Some(self.game_scene) {
            self.scenes
                .switch_to(&mut self.world, self.game_scene)
                .expect("registered game scene");
        }
    }

    /// Authored cargo stacks own their render meshes; static map owns collision.
    pub fn cargo_ids(&self) -> &[GameObjectId] {
        &self.cargo_objects
    }

    pub fn warehouse_visual_id(&self) -> GameObjectId {
        self.warehouse_visual
    }

    pub fn forklift_ids(&self) -> &[GameObjectId; 1] {
        &self.forklift_objects
    }

    pub fn crane_ids(&self) -> &[GameObjectId; 1] {
        &self.crane_objects
    }

    pub fn quay_hardware_id(&self) -> GameObjectId {
        self.quay_hardware
    }

    /// Native bolt GameObjects live under one small mission-owned parent.
    pub fn bolt_ids(&self) -> Vec<GameObjectId> {
        self.world
            .get(self.bolts_root)
            .expect("Gull Bolts root")
            .children()
            .to_vec()
    }

    pub fn spawn_gull_bolt(
        &mut self,
        start: Vector3,
        aim: Vector3,
        damage: f32,
    ) -> Option<GameObjectId> {
        if self.bolt_ids().len() >= MAX_BOLTS {
            return None;
        }
        let id = self
            .world
            .spawn_child(self.bolts_root, "Gull Bolt")
            .expect("bolt root");
        let object = self.world.get_mut(id).expect("new bolt");
        object.transform = Transform::at(start);
        object.add_component(GullBolt::new(start, aim, damage));
        object.add_behaviour(GullBoltBehaviour);
        Some(id)
    }

    pub fn shell_ids(&self) -> Vec<GameObjectId> {
        self.world
            .get(self.shells_root)
            .expect("Shell Casings root")
            .children()
            .to_vec()
    }

    pub fn spawn_shell_casing(
        &mut self,
        position: Vector3,
        velocity: Vector3,
        metal_surface: bool,
    ) -> Option<GameObjectId> {
        let shells = self.shell_ids();
        if shells.len() >= MAX_SHELL_CASINGS
            && let Some(oldest) = shells.first().copied()
        {
            self.world.destroy(oldest);
        }
        let id = self
            .world
            .spawn_child(self.shells_root, "Spent Casing")
            .ok()?;
        let mut geometry = Scene::default();
        geometry.cylinder(Vector3::ZERO, 0.011, 0.038, Color::rgb(0.67, 0.48, 0.22));
        geometry.cylinder(
            Vector3::new(0.0, 0.018, 0.0),
            0.0115,
            0.004,
            Color::rgb(0.86, 0.72, 0.40),
        );
        let object = self.world.get_mut(id).expect("new casing");
        object.transform = Transform::at(position);
        object.transform.rotation = Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2);
        object.add_component(SceneGeometry::new(geometry).visual_only());
        object.add_component(ShellCasing::new(velocity, metal_surface));
        object.add_behaviour(ShellCasingBehaviour);
        Some(id)
    }

    pub fn take_shell_bounces(&mut self) -> Vec<ShellBounce> {
        self.world.drain_events::<ShellBounce>()
    }

    pub fn tick_projectiles(&mut self, dt: f32) {
        let target = PlayerBoltTarget {
            crouching: self.player().crouching,
            alive: self.player_health().alive(),
        };
        self.world.insert_resource(target);
        self.world
            .insert_resource(PlayerPosition(self.player().pos));
        self.tick_phase(SimulationPhase::Projectiles, dt);
    }

    pub fn take_bolt_impacts(&mut self) -> Vec<BoltImpact> {
        self.world.drain_events::<BoltImpact>()
    }

    pub fn take_bolt_whizzes(&mut self) -> Vec<BoltWhiz> {
        self.world.drain_events::<BoltWhiz>()
    }

    pub fn take_enemy_steps(&mut self) -> Vec<EnemyStep> {
        self.world.drain_events::<EnemyStep>()
    }

    #[cfg(test)]
    pub fn set_projectile_collision_for_test(
        &mut self,
        physics: engine::world::physics::CollisionWorld,
    ) {
        self.world.insert_resource(StaticPhysics(Arc::new(physics)));
    }

    /// Children of the Enemy Director own all mutable enemy state.
    pub fn enemy_ids(&self) -> Vec<GameObjectId> {
        self.world
            .get(self.director)
            .expect("Enemy Director")
            .children()
            .to_vec()
    }

    pub fn enemy(&self, id: GameObjectId) -> Option<&Enemy> {
        self.world.get_component::<Enemy>(id)
    }

    pub fn enemy_mut(&mut self, id: GameObjectId) -> Option<&mut Enemy> {
        self.world.get_component_mut::<Enemy>(id)
    }

    pub fn enemy_count(&self) -> usize {
        self.enemy_ids()
            .iter()
            .filter(|&&id| {
                self.world
                    .get_component::<Health>(id)
                    .is_some_and(Health::alive)
            })
            .count()
    }

    pub fn enemy_mode_counts(&self) -> [usize; 4] {
        let mut counts = [0; 4];
        for id in self.enemy_ids() {
            let Some(enemy) = self.enemy(id) else {
                continue;
            };
            if !self
                .world
                .get_component::<Health>(id)
                .is_some_and(Health::alive)
            {
                continue;
            }
            let slot = match enemy.awareness.mode {
                EnemyMode::Patrol => 0,
                EnemyMode::Investigate => 1,
                EnemyMode::Engage => 2,
                EnemyMode::Search => 3,
            };
            counts[slot] += 1;
        }
        counts
    }

    pub fn spawn_enemy(&mut self, kind: EnemyKind, at: Vector3) -> Option<GameObjectId> {
        if self.enemy_count() >= 9 {
            return None;
        }
        let shift = self.enemy_rand() * std::f32::consts::TAU;
        let cooldown = 0.9 + self.enemy_rand();
        let visual = self
            .world
            .get_component::<EnemyModels>(self.director)
            .expect("Enemy Director visual prefabs")
            .prefab(kind);
        let id = self
            .world
            .spawn_child(self.director, format!("{kind:?}"))
            .expect("Enemy Director exists");
        let object = self.world.get_mut(id).expect("new enemy object");
        object.transform = Transform::at(at);
        object.add_component(Enemy::new(kind, at, shift, cooldown));
        object.add_component(Health::new(kind.health()));
        object.add_component(kind.hurtbox());
        object.add_component(visual);
        object.add_behaviour(EnemyActorBehaviour);
        Some(id)
    }

    pub fn spawn_reinforcement(
        &mut self,
        kind: EnemyKind,
        at: Vector3,
        reported: Vector3,
    ) -> Option<GameObjectId> {
        let id = self.spawn_enemy(kind, at)?;
        self.enemy_mut(id)
            .expect("new enemy")
            .awareness
            .hear(at, reported);
        Some(id)
    }

    pub fn alert_enemies(&mut self, at: Vector3, radius: f32) {
        for id in self.enemy_ids() {
            if !self
                .world
                .get_component::<Health>(id)
                .is_some_and(Health::alive)
            {
                continue;
            }
            let Some(enemy) = self.enemy_mut(id) else {
                continue;
            };
            if enemy.pos.distance_squared(at) <= radius * radius {
                enemy.awareness.hear(enemy.pos, at);
            }
        }
    }

    pub fn enemy_rand(&mut self) -> f32 {
        self.world
            .get_resource_mut::<CombatRng>()
            .expect("combat random")
            .next_f32()
    }

    /// Apply already-resolved damage to a named actor's Health component.
    pub fn damage_enemy(
        &mut self,
        id: GameObjectId,
        damage: f32,
        multiplier: f32,
        origin: Vector3,
    ) -> bool {
        let result = self
            .world
            .get_component_mut::<Health>(id)
            .expect("Enemy must have Health")
            .damage(damage * multiplier);
        if result.applied > 0.0 {
            let enemy = self.enemy_mut(id).expect("enemy component");
            if result.killed {
                enemy.death_age = 0.0;
            } else {
                enemy.awareness.hear(enemy.pos, origin);
            }
        }
        result.killed
    }

    /// Select a nearest body/weakpoint collision from object-owned Hurtbox components.
    pub fn hit_enemy(
        &mut self,
        origin: Vector3,
        direction: Vector3,
        occluder: f32,
        damage: f32,
    ) -> Option<Impact> {
        let mut closest = occluder;
        let mut target = None;
        for id in self.enemy_ids() {
            if !self
                .world
                .get_component::<Health>(id)
                .is_some_and(Health::alive)
            {
                continue;
            }
            let Some(enemy) = self.enemy(id) else {
                continue;
            };
            let Some(hurtbox) = self.world.get_component::<Hurtbox>(id) else {
                continue;
            };
            let (body, aim) = enemy.model_pose();
            let pose = Matrix4x4::from_rotation_translation(body, enemy.model_origin());
            if let Some(hit) = hurtbox.raycast_posed(
                origin,
                direction,
                pose,
                Some(enemy.optic_point(body, aim)),
                occluder,
            ) && hit.distance < closest
            {
                closest = hit.distance;
                target = Some((id, hit));
            }
        }
        let (id, hit) = target?;
        let kind = self.enemy(id).expect("hit enemy component").kind;
        let killed = self.damage_enemy(id, damage, hit.multiplier, origin);
        Some(Impact {
            point: origin + direction * closest,
            weak: hit.critical,
            killed,
            kind,
        })
    }

    pub fn draw_enemies(&self, scene: &mut Scene) {
        for id in self.enemy_ids() {
            if let Some(enemy) = self.enemy(id)
                && let Some(skin) = self.world.get_component::<EnemySkin>(id)
            {
                skin.draw(
                    enemy,
                    self.world
                        .get_component::<Health>(id)
                        .is_some_and(Health::alive),
                    scene,
                );
            }
        }
    }

    /// Update human location in the mission's typed scene resources.
    pub fn update_enemy_position(&mut self, player: Vector3) {
        self.world.insert_resource(PlayerPosition(player));
    }

    pub fn relay(&self, index: usize) -> Relay {
        Relay::from(
            self.world
                .get_component::<HoldInteraction>(self.relay_id(index))
                .expect("Relay must have native HoldInteraction component"),
        )
    }

    /// Resolve focus against the actual child GameObject transforms and rules.
    /// Explicit relay ownership, not a global ECS component query.
    pub fn focused_relay(
        &self,
        observer: Vector3,
        camera_eye: Vector3,
        camera_forward: Vector3,
    ) -> Option<usize> {
        (0..self.relays.len()).find(|&index| {
            let id = self.relay_id(index);
            let Some(hold) = self.world.get_component::<HoldInteraction>(id) else {
                return false;
            };
            hold.can_focus(
                self.relay_position(index),
                observer,
                camera_eye,
                camera_forward,
            )
        })
    }

    /// Drain exactly-once native completion events and convert known object IDs
    /// back to game-specific relay indices for the mission director.
    pub fn completed_relays(&mut self) -> Vec<usize> {
        self.world
            .drain_events::<InteractionCompleted>()
            .into_iter()
            .filter_map(|event| self.relays.iter().position(|id| *id == event.owner))
            .collect()
    }

    pub fn player_health(&self) -> &Health {
        self.world
            .get_component::<Health>(self.player_id())
            .expect("Player must have Health")
    }

    pub fn player_health_mut(&mut self) -> &mut Health {
        self.world
            .get_component_mut::<Health>(self.player_id())
            .expect("Player must have Health")
    }

    /// Health and visual injury are separate components owned by the Player GameObject.
    pub fn damage_player(&mut self, amount: f32) -> bool {
        let result = self.player_health_mut().damage(amount);
        if result.applied > 0.0 {
            self.player_mut().on_damage(amount);
        }
        result.killed
    }

    pub fn player(&self) -> &Player {
        self.world
            .get_component::<Player>(self.player_id())
            .expect("Player component must exist while mission is active")
    }

    pub fn player_mut(&mut self) -> &mut Player {
        self.world
            .get_component_mut::<Player>(self.player_id())
            .expect("Player component must exist while mission is active")
    }

    pub fn weapon(&self) -> &Weapon {
        self.world
            .get_component::<Weapon>(self.player_id())
            .expect("Weapon component must exist on the Player game object")
    }

    pub fn weapon_mut(&mut self) -> &mut Weapon {
        self.world
            .get_component_mut::<Weapon>(self.player_id())
            .expect("Weapon component must exist on the Player game object")
    }

    pub fn reset(&mut self) {
        *self.player_mut() = Player::new();
        self.player_health_mut().restore_full();
        *self.weapon_mut() = Weapon::with_quality(self.pcg_quality);
        for id in self.enemy_ids() {
            self.world.destroy(id);
        }
        for id in self.bolt_ids() {
            self.world.destroy(id);
        }
        for id in self.shell_ids() {
            self.world.destroy(id);
        }
        self.world.drain_events::<BoltImpact>();
        self.world.drain_events::<BoltWhiz>();
        self.world.drain_events::<EnemyStep>();
        self.world.drain_events::<ShellBounce>();
        for index in 0..self.relays.len() {
            self.world
                .get_component_mut::<HoldInteraction>(self.relay_id(index))
                .expect("Relay interaction")
                .reset();
        }
        self.update_player(self.player().pos);
        self.world.insert_resource(InteractionFrame::default());
        self.world.drain_events::<InteractionCompleted>();
        self.world
            .get_component_mut::<ProximityTrigger>(self.extraction)
            .expect("extraction trigger")
            .reset();
        self.world.drain_events::<ProximityReached>();
        self.world.insert_resource(ProximityFrame::default());
        self.world
            .insert_resource(PlayerPosition(self.player().pos));
        self.world.insert_resource(WeaponTrigger::default());
        self.world.insert_resource(IncomingAttacks::default());
        self.world.insert_resource(CombatTokens::default());
        self.world.insert_resource(PlayerMotion::default());
    }

    pub fn update_player(&mut self, position: Vector3) {
        self.world
            .get_mut(self.player_id())
            .expect("Player object exists")
            .transform
            .position = position;
    }

    pub fn prepare_frame(&mut self, input: &Input) {
        self.world.insert_resource(FrameInput(input.clone()));
    }

    pub fn static_physics(&self) -> &engine::world::physics::CollisionWorld {
        &self
            .world
            .get_resource::<StaticPhysics>()
            .expect("static physics resource")
            .0
    }

    pub fn update_behaviours(&mut self, dt: f32) {
        self.world.tick(dt);
    }

    pub fn tick_phase(&mut self, phase: SimulationPhase, dt: f32) {
        if phase == SimulationPhase::Enemies {
            let living = self.enemy_count();
            self.world
                .get_resource_mut::<CombatTokens>()
                .expect("mission token resource")
                .advance(dt, living);
        }
        self.world.insert_resource(phase);
        if let Some(frame) = self.world.get_resource_mut::<InteractionFrame>() {
            frame.enabled = phase == SimulationPhase::Objectives;
        }
        if phase != SimulationPhase::Objectives
            && let Some(frame) = self.world.get_resource_mut::<ProximityFrame>()
        {
            frame.enabled = false;
        }
        self.world.tick_fixed(dt);
    }

    pub fn take_weapon_trigger(&mut self) -> bool {
        std::mem::take(
            &mut self
                .world
                .get_resource_mut::<WeaponTrigger>()
                .expect("Weapon trigger resource")
                .0,
        )
    }

    pub fn take_attacks(&mut self) -> Vec<Attack> {
        std::mem::take(
            &mut self
                .world
                .get_resource_mut::<IncomingAttacks>()
                .expect("Combat inbox resource")
                .0,
        )
    }

    /// Advance relay and extraction native behaviours together, exactly once
    /// per 60Hz Objectives tick. Arm extraction only after all uplinks are cut.
    pub fn update_objectives(
        &mut self,
        target: Option<usize>,
        cutting: bool,
        extraction_unlocked: bool,
        dt: f32,
    ) -> bool {
        self.world.insert_resource(InteractionFrame {
            enabled: true,
            target: target.map(|index| self.relay_id(index)),
            holding: cutting,
        });
        self.world.insert_resource(ProximityFrame {
            enabled: extraction_unlocked,
            position: self.player().pos,
        });
        self.tick_phase(SimulationPhase::Objectives, dt);
        self.world
            .drain_events::<ProximityReached>()
            .into_iter()
            .any(|event| event.owner == self.extraction)
    }

    /// Small compatibility helper for native interaction tests and scripted fixtures.
    #[cfg(test)]
    pub fn update_relays(&mut self, target: Option<usize>, cutting: bool, dt: f32) {
        self.update_objectives(target, cutting, false, dt);
    }

    #[cfg(test)]
    pub fn extraction_id(&self) -> GameObjectId {
        self.extraction
    }

    pub fn draw(&self, scene: &mut Scene) {
        self.world.render_into(scene);
        // Short emissive streaks show the projectile's *current* swept path,
        // not a fake instant tracer from the Gull to the player's position.
        for id in self.bolt_ids() {
            if let Some(bolt) = self.world.get_component::<GullBolt>(id) {
                scene.emissive(
                    engine::world::scene::Primitive::Sphere,
                    bolt.position,
                    Vector3::splat(0.14),
                    engine::world::scene::Color::rgb(1.0, 0.39, 0.11),
                    1.9,
                );
                scene.beam(
                    bolt.previous,
                    bolt.position,
                    0.035,
                    engine::world::scene::Color::rgb(1.0, 0.51, 0.16),
                );
            }
        }
    }

    pub const fn player_id(&self) -> GameObjectId {
        self.player
    }

    pub fn relay_id(&self, index: usize) -> GameObjectId {
        self.relays[index]
    }

    pub fn relay_position(&self, index: usize) -> Vector3 {
        self.world
            .world_matrix(self.relay_id(index))
            .expect("Relay game object must exist")
            .transform_point3(Vector3::ZERO)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_health_and_hitbox_are_owned_by_the_player_object() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        let player = objects.player_id();
        assert_eq!(objects.player_health().current(), 100.0);
        assert!(objects.world.get_component::<Hurtbox>(player).is_some());
        assert!(!objects.damage_player(20.0));
        assert_eq!(objects.player_health().current(), 80.0);
        assert!(objects.player().hurt_flash > 0.0);
        let pos = objects.player().pos;
        objects.prepare_frame(&Input::default());
        for _ in 0..230 {
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        }
        assert_eq!(objects.player_health().current(), 80.0);
        for _ in 0..15 {
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        }
        assert!(objects.player_health().current() > 80.0);
        assert!(objects.damage_player(300.0));
        assert!(!objects.player_health().alive());
        let at_death = objects.player().pos;
        let mut input = Input::default();
        input.set_key(winit::keyboard::KeyCode::KeyW, true);
        objects.prepare_frame(&input);
        for _ in 0..30 {
            objects.tick_phase(SimulationPhase::Movement, 1.0 / 60.0);
        }
        assert_eq!(objects.player().pos, at_death);
        assert_eq!(objects.player_health().current(), 0.0);
        objects.reset();
        assert_eq!(objects.player_health().current(), 100.0);
        assert!(objects.player_health().alive());
        assert_eq!(objects.player().pos, pos);
    }

    #[test]
    fn hurtbox_damage_respects_gameobject_health_and_weakpoint_multiplier() {
        let mut objects = MissionObjects::new(&Level::new());
        let id = objects
            .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
            .expect("hound");
        assert_eq!(
            objects
                .world
                .get_component::<Health>(id)
                .expect("health")
                .current(),
            140.0
        );
        assert!(objects.world.get_component::<Hurtbox>(id).is_some());
        assert!(!objects.damage_enemy(id, 20.0, 1.0, Vector3::Z));
        assert_eq!(
            objects
                .world
                .get_component::<Health>(id)
                .expect("health")
                .current(),
            120.0
        );
        assert!(!objects.damage_enemy(id, 20.0, 2.2, Vector3::Z));
        assert_eq!(
            objects
                .world
                .get_component::<Health>(id)
                .expect("health")
                .current(),
            76.0
        );
        assert!(objects.damage_enemy(id, 80.0, 1.0, Vector3::Z));
        assert_eq!(objects.enemy_count(), 0);
        assert_eq!(
            objects
                .world
                .get_component::<Health>(id)
                .expect("dead health")
                .current(),
            0.0
        );
        assert!(!objects.damage_enemy(id, 100.0, 1.0, Vector3::Z));
    }

    #[test]
    fn native_completion_events_are_one_shot_and_reset_clears_old_events() {
        let mut objects = MissionObjects::new(&Level::new());
        for _ in 0..150 {
            objects.update_relays(Some(0), true, 1.0 / 60.0);
        }
        assert!(objects.relay(0).cut);
        assert_eq!(objects.completed_relays(), vec![0]);
        for _ in 0..150 {
            objects.update_relays(Some(0), true, 1.0 / 60.0);
        }
        assert!(objects.completed_relays().is_empty());
        for _ in 0..150 {
            objects.update_relays(Some(1), true, 1.0 / 60.0);
        }
        // Reset drops any unconsumed completion, without replacing its GameObject.
        let id = objects.relay_id(1);
        assert!(objects.relay(1).cut);
        objects.reset();
        assert!(objects.completed_relays().is_empty());
        assert!(!objects.relay(0).cut);
        assert!(!objects.relay(1).cut);
        assert_eq!(objects.relay_id(1), id);
        for _ in 0..150 {
            objects.update_relays(Some(1), true, 1.0 / 60.0);
        }
        assert_eq!(objects.completed_relays(), vec![1]);
    }

    #[test]
    fn extraction_is_a_locked_one_shot_gameobject_trigger_with_reset() {
        let mut objects = MissionObjects::new(&Level::new());
        let id = objects.extraction_id();
        assert_eq!(objects.world.get(id).expect("dock").name, "Extraction");
        objects.player_mut().pos = EXTRACTION;
        objects.update_player(EXTRACTION);
        // The player cannot extract before completing all uplinks.
        assert!(!objects.update_objectives(None, false, false, 1.0 / 60.0));
        assert!(
            !objects
                .world
                .get_component::<ProximityTrigger>(id)
                .expect("trigger")
                .reached()
        );
        assert!(objects.update_objectives(None, false, true, 1.0 / 60.0));
        assert!(!objects.update_objectives(None, false, true, 1.0 / 60.0));
        assert!(
            objects
                .world
                .get_component::<ProximityTrigger>(id)
                .expect("trigger")
                .reached()
        );

        objects.reset();
        assert_eq!(objects.extraction_id(), id);
        assert!(
            !objects
                .world
                .get_component::<ProximityTrigger>(id)
                .expect("trigger")
                .reached()
        );
        objects.player_mut().pos = EXTRACTION + Vector3::X * 4.0;
        objects.update_player(objects.player().pos);
        assert!(!objects.update_objectives(None, false, true, 1.0 / 60.0));
        objects.player_mut().pos = EXTRACTION;
        objects.update_player(EXTRACTION);
        assert!(objects.update_objectives(None, false, true, 1.0 / 60.0));
    }

    #[test]
    fn combining_extract_and_relay_checks_does_not_double_tick_progress() {
        let mut objects = MissionObjects::new(&Level::new());
        for _ in 0..60 {
            assert!(!objects.update_objectives(Some(0), true, false, 1.0 / 60.0));
        }
        let expected = 60.0 / 60.0 / 2.4;
        assert!((objects.relay(0).progress - expected).abs() < 0.001);
        assert!(!objects.relay(0).cut);
    }

    #[test]
    fn cargo_visuals_share_generated_geometry_and_follow_own_transforms() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        let original_collision = objects.static_physics().boxes.len();
        assert_eq!(objects.cargo_ids().len(), level.cargo_visuals.len());
        for (&id, cargo) in objects.cargo_ids().iter().zip(&level.cargo_visuals) {
            let model = objects
                .world
                .get_component::<SceneGeometry>(id)
                .expect("cargo geometry");
            assert!(Arc::ptr_eq(&model.geometry, &cargo.geometry));
            assert_eq!(
                objects.world.get(id).expect("cargo").transform.position,
                cargo.origin
            );
        }
        let id = objects.cargo_ids()[0];
        let parts = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("first cargo model")
            .geometry
            .count();
        let mut original = Scene::default();
        objects.draw(&mut original);
        objects
            .world
            .get_mut(id)
            .expect("cargo exists")
            .transform
            .position += Vector3::X;
        let mut changed = Scene::default();
        objects.draw(&mut changed);
        let moved = original
            .instances
            .iter()
            .zip(&changed.instances)
            .map(|(before, after)| {
                before
                    .iter()
                    .zip(after)
                    .filter(|(a, b)| a.model != b.model)
                    .count()
            })
            .sum::<usize>();
        assert_eq!(
            moved, parts,
            "one static cargo GameObject transform must change only its own prefab"
        );
        assert_eq!(
            objects.static_physics().boxes.len(),
            original_collision,
            "visual-only test must preserve the source map and six quay bollard colliders"
        );
    }

    #[test]
    fn crane_and_quay_are_separate_visual_gameobjects_with_static_map_collision() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        let original_collision = objects.static_physics().boxes.len();
        assert_eq!(objects.crane_ids().len(), CRANE_SITES.len());
        for (&id, &(position, _)) in objects.crane_ids().iter().zip(&CRANE_SITES) {
            assert_eq!(
                objects.world.get(id).expect("crane").transform.position,
                position
            );
            assert!(
                objects
                    .world
                    .get_component::<SceneGeometry>(id)
                    .expect("crane prefab")
                    .geometry
                    .count()
                    > 50
            );
        }
        let crane = objects.crane_ids()[0];
        let crane_parts = objects
            .world
            .get_component::<SceneGeometry>(crane)
            .expect("crane mesh")
            .geometry
            .count();
        let quay = objects.quay_hardware_id();
        let quay_parts = objects
            .world
            .get_component::<SceneGeometry>(quay)
            .expect("quay mesh")
            .geometry
            .count();
        let mut before = Scene::default();
        objects.draw(&mut before);
        objects
            .world
            .get_mut(crane)
            .expect("crane object")
            .transform
            .position += Vector3::X;
        let mut shifted = Scene::default();
        objects.draw(&mut shifted);
        let moved = before
            .instances
            .iter()
            .zip(&shifted.instances)
            .map(|(a, b)| a.iter().zip(b).filter(|(x, y)| x.model != y.model).count())
            .sum::<usize>();
        assert_eq!(
            moved, crane_parts,
            "moving crane GameObject must only transform its own visual instances"
        );
        objects
            .world
            .set_active(crane, false)
            .expect("crane exists");
        objects.world.set_active(quay, false).expect("quay exists");
        let mut hidden = Scene::default();
        objects.draw(&mut hidden);
        assert_eq!(hidden.count() + crane_parts + quay_parts, shifted.count());
        assert_eq!(objects.static_physics().boxes.len(), original_collision);
    }

    #[test]
    fn forklift_visuals_are_owned_by_gameobjects_and_do_not_mutate_static_cover() {
        let level = Level::new();
        let mut objects = MissionObjects::new(&level);
        assert_eq!(objects.forklift_ids().len(), FORKLIFT_POSITIONS.len());
        for (&id, &position) in objects.forklift_ids().iter().zip(&FORKLIFT_POSITIONS) {
            let object = objects.world.get(id).expect("forklift object");
            assert_eq!(object.transform.position, position);
            let parts = objects
                .world
                .get_component::<SceneGeometry>(id)
                .expect("forklift procedural model")
                .geometry
                .count();
            assert!((100..=550).contains(&parts));
            assert!(object.transform.rotation.abs_diff_eq(
                Quaternion::from_rotation_y(crate::world::forklift_pcg::YARD_YAW),
                1e-6
            ));
        }
        let original_collision = level.collision.boxes.len();
        let id = objects.forklift_ids()[0];
        let parts = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("first forklift")
            .geometry
            .count();
        let mut before = Scene::default();
        objects.draw(&mut before);
        objects
            .world
            .get_mut(id)
            .expect("first forklift")
            .transform
            .position += Vector3::X;
        let mut after = Scene::default();
        objects.draw(&mut after);
        let moved = before
            .instances
            .iter()
            .zip(&after.instances)
            .map(|(a, b)| a.iter().zip(b).filter(|(x, y)| x.model != y.model).count())
            .sum::<usize>();
        assert_eq!(moved, parts);
        objects
            .world
            .set_active(id, false)
            .expect("forklift exists");
        let mut hidden = Scene::default();
        objects.draw(&mut hidden);
        assert_eq!(hidden.count() + parts, after.count());
        assert_eq!(level.collision.boxes.len(), original_collision);
    }

    #[test]
    fn procedural_relay_visuals_follow_their_own_gameobject_transforms() {
        let mut objects = MissionObjects::new(&Level::new());
        let id = objects.relay_id(1);
        let expected_parts = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("relay procedural visual")
            .geometry
            .count();
        let mut before = Scene::default();
        objects.draw(&mut before);
        objects
            .world
            .get_mut(id)
            .expect("relay object")
            .transform
            .position += Vector3::X;
        assert_eq!(objects.relay_position(1), RELAY_POSITIONS[1] + Vector3::X);
        let mut after = Scene::default();
        objects.draw(&mut after);
        assert_eq!(before.count(), after.count());
        let changed: usize = before
            .instances
            .iter()
            .zip(&after.instances)
            .map(|(original, shifted)| {
                original
                    .iter()
                    .zip(shifted)
                    .filter(|(a, b)| a.model != b.model)
                    .count()
            })
            .sum();
        assert_eq!(
            changed, expected_parts,
            "Only this GameObject's own procedural geometry should follow its transform"
        );
        objects.world.set_active(id, false).expect("relay exists");
        let mut hidden = Scene::default();
        objects.draw(&mut hidden);
        assert_eq!(hidden.count() + expected_parts, after.count());
    }

    #[test]
    fn level_and_relays_are_owned_by_game_objects() {
        let level = Level::new();
        let mut graph = MissionObjects::new(&level);
        assert_eq!(graph.world.count(), 23 + level.cargo_visuals.len());
        assert_eq!(
            graph.world.get(graph.player_id()).expect("player").name,
            "Player"
        );
        assert_eq!(graph.player_health().current(), 100.0);
        assert!(
            graph
                .world
                .get_component::<Hurtbox>(graph.player_id())
                .is_some()
        );
        assert_eq!(graph.weapon().ammo(), 30);
        assert_eq!(graph.enemy_count(), 0);
        assert_eq!(
            graph.world.get(graph.relay_id(0)).expect("relay").name,
            "Uplink 1"
        );
        let mut scene = Scene::default();
        graph.draw(&mut scene);
        let relay_parts: usize = (0..3)
            .map(|index| {
                graph
                    .world
                    .get_component::<SceneGeometry>(graph.relay_id(index))
                    .expect("relay owns PCG scene")
                    .geometry
                    .count()
            })
            .sum();
        let cargo_parts: usize = graph
            .cargo_ids()
            .iter()
            .map(|&id| {
                graph
                    .world
                    .get_component::<SceneGeometry>(id)
                    .expect("cargo owns geometric details")
                    .geometry
                    .count()
            })
            .sum();
        let warehouse_parts = graph
            .world
            .get_component::<SceneGeometry>(graph.warehouse_visual_id())
            .expect("warehouse props")
            .geometry
            .count();
        let vehicle_parts: usize = graph
            .forklift_ids()
            .iter()
            .map(|&id| {
                graph
                    .world
                    .get_component::<SceneGeometry>(id)
                    .expect("forklift owns procedural mesh")
                    .geometry
                    .count()
            })
            .sum();
        let crane_parts: usize = graph
            .crane_ids()
            .iter()
            .map(|&id| {
                graph
                    .world
                    .get_component::<SceneGeometry>(id)
                    .expect("crane owns procedural geometry")
                    .geometry
                    .count()
            })
            .sum();
        let ship_parts = graph
            .world
            .get_component::<SceneGeometry>(
                graph
                    .world
                    .find_by_name("KITTIWAKE Offshore Ship")
                    .expect("ship scene root"),
            )
            .expect("ship owns procedural silhouette")
            .geometry
            .count();
        let quay_parts = graph
            .world
            .get_component::<SceneGeometry>(graph.quay_hardware_id())
            .expect("quay owns procedural machinery")
            .geometry
            .count();
        assert_eq!(
            scene.count(),
            level.geometry.count()
                + level.backdrop.count()
                + level.boat.count()
                + relay_parts
                + cargo_parts
                + warehouse_parts
                + vehicle_parts
                + crane_parts
                + quay_parts
                + ship_parts
        );

        assert!(
            relay_parts > 110,
            "all relay details must be owned by native GameObjects"
        );
        assert!(
            scene.count() < 20000,
            "High graphic quality should remain within a 20K instance budget"
        );
        let map = graph.world.find_by_name("Saltline Port").expect("port map");
        let all_colliders = graph
            .world
            .get_component::<CollisionGeometry>(map)
            .expect("map-owned automatically derived collision set");
        assert!(
            all_colliders.world.boxes.len() > level.collision.boxes.len() + 200,
            "automatic collision must cover rendered props, not only 105 source manual boxes"
        );
        let audit = graph.world.collider_coverage();
        assert_eq!(
            audit.missing, 0,
            "solid attached GameObject models must have generated physics envelopes"
        );
        assert!(
            audit.shapes > 800,
            "per-object mesh collision should cover large scene props"
        );
        for id in graph.cargo_ids().iter().copied().take(4) {
            let collider = graph
                .world
                .get_component::<engine::world::objects::Collider>(id)
                .expect("cargo prefab owns its authored Collider component");
            assert!(!collider.shapes.is_empty());
        }
        graph.update_relays(Some(1), true, 1.0 / 60.0);
        assert!(graph.relay(1).progress > 0.0);
        graph.reset();
        graph.player_mut().pos = Vector3::new(5.0, 0.0, 2.0);
        graph.update_player(graph.player().pos);
        assert_eq!(graph.relay(1).progress, 0.0);
        assert_eq!(
            graph
                .world
                .get(graph.player_id())
                .expect("player")
                .transform
                .position,
            Vector3::new(5.0, 0.0, 2.0)
        );
    }
}
