//! First-person movement and recovery tuned to the reference.
use engine::{
    math::Vector3,
    platform::input::Input,
    world::{
        physics::{CharacterTerrain, CollisionWorld},
        scene::Camera,
    },
};
use winit::keyboard::KeyCode;

use crate::world::{BOAT_DECK_CENTER, BOAT_DECK_SIZE, LADDER_BOAT, LADDER_SHORE, LADDER_X};

pub const EYE_HEIGHT: f32 = 1.68;
const WALK: f32 = 3.8;
const SPRINT: f32 = 6.4;
const CROUCH: f32 = 1.9;
const ADS: f32 = 2.4;
const COYOTE_SECONDS: f32 = 0.12;
const JUMP_BUFFER_SECONDS: f32 = 0.13;
const PLAYER_RADIUS: f32 = 0.32;
const STEP_HEIGHT: f32 = 0.42;
const LADDER_SPEED: f32 = 1.8;
const LADDER_TOP: f32 = 0.12;
const STANDING_HEIGHT: f32 = 1.8;
const CROUCH_HEIGHT: f32 = 1.15;
const GRAVITY: f32 = 21.0;
const LAND_DIP_FACTOR: f32 = 0.36;
const LAND_DIP_MAX: f32 = 0.20;
const LAND_SPRING: f32 = 150.0;
const LAND_DAMPING: f32 = 17.0;
const RECOIL_KEEP: f32 = 0.35;
const RECOIL_APPLY: f32 = 34.0;
const RECOIL_RECOVER: f32 = 6.5;
const RECOIL_HOLD: f32 = 0.09;
const BASE_FOV: f32 = 74.0;
const ADS_FOV: f32 = 52.0;
const SPRINT_FOV_BONUS: f32 = 6.0;
const SHAKE_DECAY: f32 = 1.7;
const SHAKE_PITCH: f32 = 0.03;
const SHAKE_YAW: f32 = 0.03;
const SHAKE_ROLL: f32 = 0.045;
const DEATH_SETTLE_SECONDS: f32 = 0.85;
const DEATH_EYE_HEIGHT: f32 = 0.22;

pub struct Player {
    pub pos: Vector3,
    pub vel: Vector3,
    pub yaw: f32,
    pub pitch: f32,
    pub ads: f32,
    pub crouching: bool,
    pub sprinting: bool,
    pub on_ground: bool,
    pub recoil: f32,
    pub hurt_flash: f32,
    eye_height: f32,
    fov: f32,
    bob: f32,
    footstep_pending: bool,
    bob_strength: f32,
    strafe_roll: f32,
    shake_strength: f32,
    camera_clock: f32,
    death_seconds: Option<f32>,
    landing_offset: f32,
    landing_velocity: f32,
    recoil_target: f32,
    recoil_applied: f32,
    recoil_hold: f32,
    coyote_remaining: f32,
    buffered_jump_remaining: f32,
    airborne_seconds: f32,
    max_fall_speed: f32,
    landing_damage: f32,
    climbing: bool,
}

impl Player {
    pub fn new() -> Self {
        Self {
            pos: crate::world::START,
            vel: Vector3::ZERO,
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            ads: 0.0,
            crouching: false,
            sprinting: false,
            on_ground: true,
            recoil: 0.0,
            hurt_flash: 0.0,
            eye_height: EYE_HEIGHT,
            fov: BASE_FOV,
            bob: 0.0,
            footstep_pending: false,
            bob_strength: 0.0,
            strafe_roll: 0.0,
            shake_strength: 0.0,
            camera_clock: 0.0,
            death_seconds: None,
            landing_offset: 0.0,
            landing_velocity: 0.0,
            recoil_target: 0.0,
            recoil_applied: 0.0,
            recoil_hold: 0.0,
            coyote_remaining: 0.0,
            buffered_jump_remaining: 0.0,
            airborne_seconds: 0.0,
            max_fall_speed: 0.0,
            landing_damage: 0.0,
            climbing: false,
        }
    }

    /// Drain the movement-owned stride crossing once without a second gait clock.
    pub fn take_footstep(&mut self) -> bool {
        std::mem::take(&mut self.footstep_pending)
    }

    /// Gameplay aim ignores the camera's visual shake but includes recoil.
    pub fn aim_forward(&self) -> Vector3 {
        let pitch = (self.pitch + self.recoil_applied).clamp(-1.5, 1.5);
        Vector3::new(
            -self.yaw.sin() * pitch.cos(),
            pitch.sin(),
            -self.yaw.cos() * pitch.cos(),
        )
    }

    pub fn camera(&self) -> Camera {
        let collapse = self.death_seconds.map_or(0.0, |seconds| {
            let t = (seconds / DEATH_SETTLE_SECONDS).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        });
        let collapse_pitch = -0.25 * collapse + 0.12 * (collapse * std::f32::consts::PI).sin();
        let collapse_roll = 1.15 * collapse * collapse;
        let shake = self.shake_strength * self.shake_strength;
        let t = self.camera_clock;
        let pitch_shake = shake * SHAKE_PITCH * ((t * 43.1).sin() + 0.6 * (t * 71.7 + 1.3).sin());
        let yaw_shake = shake * SHAKE_YAW * ((t * 37.3 + 2.1).sin() + 0.6 * (t * 83.9).sin());
        let roll_shake =
            shake * SHAKE_ROLL * ((t * 29.7 + 0.7).sin() + 0.5 * (t * 61.3 + 4.0).sin());
        let lateral = (self.bob * std::f32::consts::PI).sin() * 0.013 * self.bob_strength;
        let vertical = -(self.bob * std::f32::consts::TAU).cos() * 0.024 * self.bob_strength;
        Camera {
            eye: self.pos
                + Vector3::Y * (self.eye_height + vertical + self.landing_offset)
                + Vector3::new(lateral * self.yaw.cos(), 0.0, -lateral * self.yaw.sin()),
            yaw: self.yaw + yaw_shake,
            pitch: (self.pitch
                + self.recoil_applied
                + pitch_shake
                + self.landing_offset * 0.12
                + collapse_pitch)
                .clamp(-1.5, 1.5),
            roll: self.strafe_roll + lateral * 0.35 + roll_shake + collapse_roll,
            fov: self.fov,
        }
    }

    /// Start a view-only death collapse; game objects and authored colliders stay fixed.
    pub fn begin_death(&mut self) {
        if self.death_seconds.is_none() {
            self.death_seconds = Some(0.0);
            self.sprinting = false;
        }
    }

    /// Advance the original's 0.85-second side-fall independently of live movement.
    pub fn advance_death_camera(&mut self, dt: f32) {
        let Some(seconds) = self.death_seconds.as_mut() else {
            return;
        };
        *seconds += dt;
        let t = (*seconds / DEATH_SETTLE_SECONDS).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let target_eye = EYE_HEIGHT + (DEATH_EYE_HEIGHT - EYE_HEIGHT) * smooth * smooth;
        self.eye_height = target_eye + (self.eye_height - target_eye) * (-18.0 * dt).exp();
        self.camera_clock += dt;
        self.shake_strength = (self.shake_strength - SHAKE_DECAY * dt).max(0.0);
        self.bob_strength *= (-10.0 * dt).exp();
        self.strafe_roll *= (-8.0 * dt).exp();
    }

    fn update_field_of_view(&mut self, dt: f32) {
        let default = BASE_FOV
            + if self.sprinting {
                SPRINT_FOV_BONUS
            } else {
                0.0
            };
        let target = default + (ADS_FOV - default) * self.ads;
        let rate = if (0.02..0.98).contains(&self.ads) {
            30.0
        } else {
            7.0
        };
        self.fov = target + (self.fov - target) * (-rate * dt).exp();
    }

    fn add_shake(&mut self, amount: f32) {
        self.shake_strength = (self.shake_strength + amount).clamp(0.0, 1.0);
    }

    /// Render-facing injury response; actual health belongs to the owner's Health component.
    pub fn on_damage(&mut self, amount: f32) {
        if amount > 0.0 {
            self.hurt_flash = (self.hurt_flash + 0.4 + amount * 0.008).min(1.0);
            self.add_shake(0.22 + amount / 70.0);
        }
    }

    /// Add camera-only muzzle impulse without changing the player's physical aim.
    pub fn on_fire_shake(&mut self, strength: f32) {
        if strength.is_finite() && strength > 0.0 {
            self.add_shake(strength);
        }
    }

    /// Apply the reference's persistent aim kick and separately smoothed visual recoil.
    pub fn add_recoil(&mut self, pitch_impulse: f32) {
        if !pitch_impulse.is_finite() {
            return;
        }
        self.pitch = (self.pitch + pitch_impulse * RECOIL_KEEP).clamp(-1.5, 1.5);
        self.recoil_target =
            (self.recoil_target + pitch_impulse * (1.0 - RECOIL_KEEP)).clamp(-0.3, 0.3);
        self.recoil_hold = RECOIL_HOLD;
        self.recoil = 1.0;
    }

    /// One-shot fall impact, consumed by the owning GameObject's Health.
    pub fn take_landing_damage(&mut self) -> f32 {
        std::mem::take(&mut self.landing_damage)
    }

    fn climb_quay_ladder(&mut self, input: &Input, dt: f32) -> bool {
        if !self.climbing {
            if !input.pressed(KeyCode::KeyE) {
                return false;
            }
            let at_shore = self.pos.distance_squared(LADDER_SHORE) < 0.65_f32.powi(2);
            let at_boat = self.pos.distance_squared(LADDER_BOAT) < 0.72_f32.powi(2);
            if !at_shore && !at_boat {
                return false;
            }
            self.climbing = true;
            self.pos = Vector3::new(
                LADDER_X,
                if at_shore { LADDER_TOP } else { LADDER_BOAT.y },
                LADDER_SHORE.z,
            );
        }
        let vertical = i32::from(input.held(KeyCode::KeyW)) - i32::from(input.held(KeyCode::KeyS));
        self.pos.y =
            (self.pos.y + vertical as f32 * LADDER_SPEED * dt).clamp(LADDER_BOAT.y, LADDER_TOP);
        if vertical > 0 && self.pos.y >= LADDER_TOP {
            self.pos = LADDER_SHORE;
            self.climbing = false;
        } else if vertical < 0 && self.pos.y <= LADDER_BOAT.y {
            self.pos = LADDER_BOAT;
            self.climbing = false;
        }
        self.vel = Vector3::ZERO;
        self.sprinting = false;
        self.on_ground = !self.climbing;
        self.coyote_remaining = 0.0;
        self.buffered_jump_remaining = 0.0;
        self.airborne_seconds = 0.0;
        self.max_fall_speed = 0.0;
        self.bob_strength = 0.0;
        self.footstep_pending = false;
        true
    }

    pub fn update(&mut self, input: &Input, collisions: &CollisionWorld, dt: f32) {
        self.landing_damage = 0.0;
        self.camera_clock += dt;
        self.shake_strength = (self.shake_strength - SHAKE_DECAY * dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt * 1.5).max(0.0);
        self.ads += ((input.secondary as u8 as f32) - self.ads) * (dt * 12.0).min(1.0);
        let sensitivity = 0.0022 * (1.0 - 0.4 * self.ads);
        self.yaw -= input.look.0 * sensitivity;
        self.pitch = (self.pitch - input.look.1 * sensitivity).clamp(-1.5, 1.5);
        self.recoil *= (1.0 - dt * 7.0).max(0.0);
        self.recoil_hold = (self.recoil_hold - dt).max(0.0);
        if self.recoil_hold <= 0.0 {
            self.recoil_target += (0.0 - self.recoil_target) * (dt * RECOIL_RECOVER).min(1.0);
        }
        self.recoil_applied +=
            (self.recoil_target - self.recoil_applied) * (dt * RECOIL_APPLY).min(1.0);
        if self.climb_quay_ladder(input, dt) {
            self.update_field_of_view(dt);
            return;
        }
        let requested_crouch = input.held(KeyCode::KeyC) || input.held(KeyCode::ControlLeft);
        if requested_crouch {
            self.crouching = true;
        } else if self.crouching
            && collisions.has_headroom(self.pos, PLAYER_RADIUS, CROUCH_HEIGHT, STANDING_HEIGHT)
        {
            self.crouching = false;
        }
        let moving_forward = input.held(KeyCode::KeyW)
            && !input.held(KeyCode::KeyS)
            && !input.held(KeyCode::KeyA)
            && !input.held(KeyCode::KeyD);
        let wants_sprint = (input.held(KeyCode::ShiftLeft) || input.held(KeyCode::ShiftRight))
            && moving_forward
            && !self.crouching
            && self.ads < 0.35
            && !input.primary;
        let running = Vector3::new(self.vel.x, 0.0, self.vel.z).length() > WALK * 0.6;
        self.sprinting =
            wants_sprint && ((self.on_ground && running) || (!self.on_ground && self.sprinting));
        let mut speed = if self.crouching {
            CROUCH
        } else if self.sprinting {
            SPRINT
        } else {
            WALK
        };
        if input.held(KeyCode::KeyS) && !input.held(KeyCode::KeyW) {
            speed *= 0.82;
        }
        speed += (speed.min(ADS) - speed) * self.ads;
        let right = Vector3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let forward = Vector3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let mut wish = Vector3::ZERO;
        if input.held(KeyCode::KeyW) {
            wish += forward;
        }
        if input.held(KeyCode::KeyS) {
            wish -= forward;
        }
        if input.held(KeyCode::KeyA) {
            wish -= right;
        }
        if input.held(KeyCode::KeyD) {
            wish += right;
        }
        wish = wish.normalize_or_zero() * speed;
        let has_input = wish.length_squared() > 0.01;
        let acceleration = if self.on_ground {
            if has_input { 34.0 } else { 26.0 }
        } else if has_input {
            9.0
        } else {
            0.6
        };
        let horizontal = Vector3::new(self.vel.x, 0.0, self.vel.z);
        let next = horizontal + (wish - horizontal).clamp_length_max(acceleration * dt);
        self.vel.x = next.x;
        self.vel.z = next.z;

        self.coyote_remaining = if self.on_ground {
            COYOTE_SECONDS
        } else {
            (self.coyote_remaining - dt).max(0.0)
        };
        self.buffered_jump_remaining = if input.pressed(KeyCode::Space) {
            JUMP_BUFFER_SECONDS
        } else {
            (self.buffered_jump_remaining - dt).max(0.0)
        };
        let can_leave_crouch = !self.crouching
            || collisions.has_headroom(self.pos, PLAYER_RADIUS, CROUCH_HEIGHT, STANDING_HEIGHT);
        if self.coyote_remaining > 0.0 && self.buffered_jump_remaining > 0.0 && can_leave_crouch {
            self.vel.y = (2.0 * GRAVITY).sqrt();
            self.coyote_remaining = 0.0;
            self.buffered_jump_remaining = 0.0;
            self.on_ground = false;
            self.crouching = false;
        }
        self.vel.y = (self.vel.y - GRAVITY * dt * 0.5).max(-40.0);
        let was_grounded = self.on_ground;
        let descending_speed = (-self.vel.y).max(0.0);
        if !was_grounded {
            self.airborne_seconds += dt;
            self.max_fall_speed = self.max_fall_speed.max(descending_speed);
        }
        let aboard = self.pos.x > LADDER_X && self.pos.y < -0.2;
        let contact = collisions.move_character_on_terrain(
            self.pos,
            self.vel,
            dt,
            PLAYER_RADIUS,
            if self.crouching {
                CROUCH_HEIGHT
            } else {
                STANDING_HEIGHT
            },
            CharacterTerrain {
                ground_y: if aboard { LADDER_BOAT.y } else { 0.0 },
                step_height: if was_grounded { STEP_HEIGHT } else { 0.0 },
            },
        );
        self.pos = contact.position;
        self.vel = contact.velocity;
        self.on_ground = contact.grounded;
        if self.on_ground {
            if !was_grounded && self.airborne_seconds > 0.12 {
                let speed = self.max_fall_speed.max(descending_speed);
                self.landing_damage = (speed - 13.0).max(0.0) * 7.0;
                self.landing_velocity -= (speed * LAND_DIP_FACTOR).min(3.2);
                if speed > 7.5 {
                    self.add_shake(((speed - 7.5) * 0.06).min(0.5));
                }
            }
            self.airborne_seconds = 0.0;
            self.max_fall_speed = 0.0;
        }
        if !self.on_ground {
            self.vel.y = (self.vel.y - GRAVITY * dt * 0.5).max(-40.0);
        }
        let restoring_force =
            -self.landing_offset * LAND_SPRING - self.landing_velocity * LAND_DAMPING;
        self.landing_velocity += restoring_force * dt;
        self.landing_offset =
            (self.landing_offset + self.landing_velocity * dt).clamp(-LAND_DIP_MAX, 0.05);
        if aboard {
            let limit = BOAT_DECK_SIZE * 0.5 - Vector3::splat(PLAYER_RADIUS);
            self.pos.x = self
                .pos
                .x
                .clamp(BOAT_DECK_CENTER.x - limit.x, BOAT_DECK_CENTER.x + limit.x);
            self.pos.z = self
                .pos
                .z
                .clamp(BOAT_DECK_CENTER.z - limit.z, BOAT_DECK_CENTER.z + limit.z);
        } else {
            self.pos.x = self.pos.x.clamp(-37.2, 29.15);
            self.pos.z = self.pos.z.clamp(-28.2, 27.2);
        }
        self.eye_height += ((if self.crouching { 1.05 } else { EYE_HEIGHT }) - self.eye_height)
            * (dt * 11.0).min(1.0);
        let ground_speed = Vector3::new(self.vel.x, 0.0, self.vel.z).length();
        let before_stride = self.bob.floor();
        if self.on_ground && ground_speed > 0.5 {
            let stride = if self.crouching {
                1.05
            } else if self.sprinting {
                2.1
            } else {
                1.55
            };
            self.bob += ground_speed * dt / stride;
        } else if self.on_ground {
            self.bob += (self.bob.round() - self.bob) * (dt * 8.0).min(1.0);
        }
        self.footstep_pending =
            self.on_ground && ground_speed > 0.5 && self.bob.floor() > before_stride;
        let bob_target = if self.on_ground {
            (ground_speed / WALK).clamp(0.0, 1.0)
                * if self.sprinting { 1.9 } else { 1.0 }
                * (1.0 - self.ads * 0.78)
                * if self.crouching { 0.7 } else { 1.0 }
        } else {
            0.0
        };
        self.bob_strength += (bob_target - self.bob_strength) * (dt * 9.0).min(1.0);
        let lateral_speed = self.vel.x * self.yaw.cos() - self.vel.z * self.yaw.sin();
        let target_roll = -lateral_speed / SPRINT * 0.02 * (1.0 - self.ads * 0.6);
        self.strafe_roll += (target_roll - self.strafe_roll) * (dt * 8.0).min(1.0);
        self.update_field_of_view(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_stride_crossings_generate_one_grounded_footstep_each() {
        let world = CollisionWorld::default();
        let mut player = Player::new();
        player.pos = Vector3::ZERO;
        player.yaw = -std::f32::consts::FRAC_PI_2;
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        let mut steps = 0;
        for _ in 0..120 {
            player.update(&input, &world, 1.0 / 60.0);
            steps += usize::from(player.take_footstep());
            assert!(
                !player.take_footstep(),
                "stride event must drain exactly once"
            );
        }
        assert!((3..=6).contains(&steps), "2s walk steps: {steps}");
        let idle = Input::default();
        for frame in 0..120 {
            player.update(&idle, &world, 1.0 / 60.0);
            let step = player.take_footstep();
            if frame >= 40 {
                assert!(!step, "stationary player must not produce footsteps");
            }
        }
        player.on_ground = false;
        player.vel.y = 3.0;
        player.update(&Input::default(), &world, 1.0 / 60.0);
        assert!(!player.take_footstep(), "airborne player must not step");
    }

    #[test]
    fn player_lands_on_crate_and_falls_off_its_edge() {
        let mut world = CollisionWorld::default();
        world.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(4.0, 2.0, 4.0));
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 4.5, 0.0);
        player.vel = Vector3::ZERO;
        player.on_ground = false;
        let input = Input::default();
        for _ in 0..100 {
            player.update(&input, &world, 1.0 / 60.0);
            if player.on_ground {
                break;
            }
        }
        assert!(
            player.on_ground,
            "falling player should land on elevated cover"
        );
        assert!((player.pos.y - 2.0).abs() < 0.001);
        player.yaw = -std::f32::consts::FRAC_PI_2;
        let mut move_input = Input::default();
        move_input.set_key(KeyCode::KeyW, true);
        let mut airborne = false;
        for _ in 0..130 {
            player.update(&move_input, &world, 1.0 / 60.0);
            if !player.on_ground && player.pos.x > 2.0 {
                airborne = true;
            }
        }
        assert!(airborne, "walking off a crate must begin a physical fall");
        assert!(player.on_ground);
        assert_eq!(player.pos.y, 0.0);
    }

    #[test]
    fn overhead_cover_blocks_jump_without_player_head_penetration() {
        let mut world = CollisionWorld::default();
        world.add(Vector3::new(0.0, 2.4, 0.0), Vector3::new(5.0, 0.6, 5.0));
        let mut player = Player::new();
        player.pos = Vector3::ZERO;
        let mut input = Input::default();
        input.set_key(KeyCode::Space, true);
        let mut peak = 0.0_f32;
        for i in 0..120 {
            player.update(&input, &world, 1.0 / 60.0);
            input.end_frame();
            peak = peak.max(player.pos.y);
            if i > 20 && player.on_ground {
                break;
            }
        }
        assert!(peak > 0.0, "jump begins until hitting the overhead");
        assert!(
            peak <= 0.31,
            "standing player may not enter an overhead solid"
        );
        assert!(player.on_ground);
        assert_eq!(player.pos.y, 0.0);
    }

    #[test]
    fn fast_player_motion_cannot_cross_thin_static_cover() {
        let mut world = CollisionWorld::default();
        world.add(Vector3::new(1.0, 1.0, 0.0), Vector3::new(0.18, 2.0, 5.0));
        let mut player = Player::new();
        player.pos = Vector3::new(-2.0, 0.0, 0.0);
        player.yaw = -std::f32::consts::FRAC_PI_2;
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        input.set_key(KeyCode::ShiftLeft, true);
        for _ in 0..90 {
            player.update(&input, &world, 1.0 / 60.0);
            assert!(
                player.pos.x < 0.9,
                "character capsule should not tunnel through a narrow container"
            );
        }
        assert!(player.on_ground);
    }

    #[test]
    fn source_jump_grace_and_buffer_constants_match_reference() {
        assert_eq!((COYOTE_SECONDS, JUMP_BUFFER_SECONDS), (0.12, 0.13));
        assert_eq!(
            (PLAYER_RADIUS, STANDING_HEIGHT, CROUCH_HEIGHT),
            (0.32, 1.8, 1.15)
        );
        assert_eq!(GRAVITY, 21.0);
    }

    fn crate_ledge_fixture() -> (CollisionWorld, Player, Input) {
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(4.0, 2.0, 4.0));
        let mut player = Player::new();
        player.pos = Vector3::new(1.98, 2.0, 0.0);
        player.yaw = -std::f32::consts::FRAC_PI_2;
        player.on_ground = true;
        let mut forward = Input::default();
        forward.set_key(KeyCode::KeyW, true);
        forward.set_key(KeyCode::ShiftLeft, true);
        (physics, player, forward)
    }

    #[test]
    fn jumping_just_after_leaving_a_crate_uses_coyote_grace() {
        let (physics, mut player, forward) = crate_ledge_fixture();
        for _ in 0..50 {
            player.update(&forward, &physics, 1.0 / 60.0);
            if !player.on_ground {
                break;
            }
        }
        assert!(
            !player.on_ground,
            "the actor must have stepped beyond the crate edge"
        );
        assert!(player.pos.y > 1.0);
        let mut jump = forward.clone();
        jump.set_key(KeyCode::Space, true);
        let before = player.pos.y;
        player.update(&jump, &physics, 1.0 / 60.0);
        assert!(
            player.vel.y > 5.0,
            "a jump pressed immediately after leaving the ledge must be granted"
        );
        assert!(player.pos.y > before);
        assert_eq!(player.coyote_remaining, 0.0);
        assert_eq!(player.buffered_jump_remaining, 0.0);
    }

    #[test]
    fn coyote_grace_expires_before_a_late_ledge_jump() {
        let (physics, mut player, forward) = crate_ledge_fixture();
        for _ in 0..50 {
            player.update(&forward, &physics, 1.0 / 60.0);
            if !player.on_ground {
                break;
            }
        }
        let idle = Input::default();
        for _ in 0..11 {
            player.update(&idle, &physics, 1.0 / 60.0);
            assert!(!player.on_ground);
        }
        assert_eq!(player.coyote_remaining, 0.0);
        let mut jump = Input::default();
        jump.set_key(KeyCode::Space, true);
        player.update(&jump, &physics, 1.0 / 60.0);
        assert!(
            player.vel.y < 0.0,
            "late jump cannot produce upward motion once coyote grace expires"
        );
    }

    #[test]
    fn buffered_jump_pressed_before_landing_launches_from_crate_on_next_tick() {
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.0, 0.0), Vector3::new(4.0, 2.0, 4.0));
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 2.27, 0.0);
        player.vel = Vector3::new(0.0, -5.0, 0.0);
        player.on_ground = false;
        let mut jump = Input::default();
        jump.set_key(KeyCode::Space, true);
        player.update(&jump, &physics, 1.0 / 60.0);
        assert!(
            player.vel.y < 0.0,
            "pressing jump while falling must not jump before actual landing"
        );
        jump.end_frame();
        let mut landed = false;
        let mut bounced = false;
        for _ in 0..9 {
            player.update(&jump, &physics, 1.0 / 60.0);
            landed |= player.on_ground;
            if landed && player.vel.y > 0.0 {
                bounced = true;
                break;
            }
        }
        assert!(
            landed && bounced,
            "buffered jump should fire within 130ms of landing"
        );
        assert!(player.pos.y >= 2.0);
    }

    #[test]
    fn crouching_under_cover_prevents_unsafe_stand_or_jump_until_clear() {
        let mut physics = CollisionWorld::default();
        physics.add(Vector3::new(0.0, 1.55, 0.0), Vector3::new(4.0, 0.5, 4.0));
        let mut player = Player::new();
        player.pos = Vector3::ZERO;
        player.crouching = true;
        let idle = Input::default();
        for _ in 0..10 {
            player.update(&idle, &physics, 1.0 / 60.0);
            assert!(player.crouching);
            assert_eq!(player.pos.y, 0.0);
        }
        let mut jump = Input::default();
        jump.set_key(KeyCode::Space, true);
        player.update(&jump, &physics, 1.0 / 60.0);
        assert!(player.crouching);
        assert_eq!(player.vel.y, 0.0);
        assert!(player.buffered_jump_remaining > 0.0);
        let mut forward = Input::default();
        forward.set_key(KeyCode::KeyW, true);
        let mut stood = false;
        for _ in 0..180 {
            player.update(&forward, &physics, 1.0 / 60.0);
            if !player.crouching {
                stood = true;
                break;
            }
        }
        assert!(
            stood,
            "player should stand once the low overhead is behind them"
        );
        assert!(player.pos.x > 2.0);
        assert_eq!(player.pos.y, 0.0);
    }

    #[test]
    fn source_sprint_requires_forward_no_strafe_fire_or_ads() {
        let physics = CollisionWorld::default();
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        input.set_key(KeyCode::ShiftLeft, true);
        let mut runner = Player::new();
        for _ in 0..15 {
            runner.update(&input, &physics, 1.0 / 60.0);
        }
        assert!(runner.sprinting);
        assert!(runner.vel.length() > WALK);
        input.set_key(KeyCode::KeyA, true);
        runner.update(&input, &physics, 1.0 / 60.0);
        assert!(
            !runner.sprinting,
            "diagonal strafe must not use sprint speed"
        );
        input.set_key(KeyCode::KeyA, false);
        input.primary = true;
        runner.update(&input, &physics, 1.0 / 60.0);
        assert!(!runner.sprinting, "firing cancels sprint");
        input.primary = false;
        input.secondary = true;
        for _ in 0..25 {
            runner.update(&input, &physics, 1.0 / 60.0);
        }
        assert!(!runner.sprinting, "ADS must prevent sprinting");
        input.secondary = false;
        input.set_key(KeyCode::KeyW, false);
        input.set_key(KeyCode::KeyS, true);
        for _ in 0..30 {
            runner.update(&input, &physics, 1.0 / 60.0);
        }
        assert!(!runner.sprinting, "backwards movement cannot sprint");
    }

    #[test]
    fn hard_landing_deals_source_scaled_damage_once() {
        let world = CollisionWorld::default();
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 18.0, 0.0);
        player.on_ground = false;
        for _ in 0..150 {
            player.update(&Input::default(), &world, 1.0 / 60.0);
            if player.on_ground {
                break;
            }
        }
        assert!(player.on_ground);
        let damage = player.take_landing_damage();
        assert!(damage > 50.0, "high fall must pass the 13 m/s threshold");
        assert_eq!(player.take_landing_damage(), 0.0);
        player.update(&Input::default(), &world, 1.0 / 60.0);
        assert_eq!(player.take_landing_damage(), 0.0);
    }

    #[test]
    fn short_crate_drop_cannot_deal_fall_damage() {
        let world = CollisionWorld::default();
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 3.0, 0.0);
        player.on_ground = false;
        for _ in 0..100 {
            player.update(&Input::default(), &world, 1.0 / 60.0);
            if player.on_ground {
                break;
            }
        }
        assert!(player.on_ground);
        assert_eq!(player.take_landing_damage(), 0.0);
    }

    #[test]
    fn browser_stride_bob_has_correct_lateral_vertical_and_ads_scale() {
        let mut p = Player::new();
        p.pos = Vector3::ZERO;
        p.yaw = 0.0;
        p.bob = 0.25;
        p.bob_strength = 1.0;
        let eye = p.camera().eye;
        assert!((eye.y - (EYE_HEIGHT + 0.0)).abs() < 1e-5);
        assert!((eye.x - 0.013 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        p.bob = 0.0;
        assert!((p.camera().eye.y - (EYE_HEIGHT - 0.024)).abs() < 1e-5);
        p.bob_strength = 0.22;
        assert!((p.camera().eye.y - (EYE_HEIGHT - 0.024 * 0.22)).abs() < 1e-5);
    }

    #[test]
    fn footsteps_pause_in_air_and_bob_strength_fades_when_stopped() {
        let physics = CollisionWorld::default();
        let mut p = Player::new();
        p.pos = Vector3::ZERO;
        let mut walking = Input::default();
        walking.set_key(KeyCode::KeyW, true);
        for _ in 0..60 {
            p.update(&walking, &physics, 1.0 / 60.0);
        }
        assert!(p.bob > 1.0);
        assert!(p.bob_strength > 0.8);
        let mut airborne = Player::new();
        airborne.bob = p.bob;
        airborne.bob_strength = p.bob_strength;
        airborne.on_ground = false;
        airborne.pos.y = 5.0;
        airborne.vel.y = 1.0;
        let previous = airborne.bob;
        for _ in 0..5 {
            airborne.update(&Input::default(), &physics, 1.0 / 60.0);
        }
        assert_eq!(airborne.bob, previous);
        assert!(airborne.bob_strength < p.bob_strength);
        for _ in 0..30 {
            p.update(&Input::default(), &physics, 1.0 / 60.0);
        }
        assert!(p.bob_strength < 0.1);
    }

    #[test]
    fn landing_spring_dips_after_airtime_then_returns_to_eye_height() {
        let world = CollisionWorld::default();
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 2.5, 0.0);
        player.on_ground = false;
        let mut dipped = false;
        for _ in 0..100 {
            player.update(&Input::default(), &world, 1.0 / 60.0);
            if player.on_ground {
                dipped = true;
                assert!(player.landing_offset < -0.02);
                assert!(player.landing_offset >= -LAND_DIP_MAX);
                assert_eq!(player.take_landing_damage(), 0.0);
                break;
            }
        }
        assert!(dipped);
        for _ in 0..120 {
            player.update(&Input::default(), &world, 1.0 / 60.0);
            assert!((-LAND_DIP_MAX..=0.05).contains(&player.landing_offset));
        }
        assert!(player.landing_offset.abs() < 1e-4);
        assert!((player.camera().eye.y - EYE_HEIGHT).abs() < 1e-4);
    }

    #[test]
    fn steady_ground_contact_does_not_retrigger_landing_camera_motion() {
        let physics = CollisionWorld::default();
        let mut player = Player::new();
        player.pos = Vector3::ZERO;
        for _ in 0..120 {
            player.update(&Input::default(), &physics, 1.0 / 60.0);
            assert_eq!(player.landing_velocity, 0.0);
            assert_eq!(player.landing_offset, 0.0);
        }
    }

    #[test]
    fn reference_recoil_splits_immediate_pitch_and_smoothed_visual_kick() {
        let mut p = Player::new();
        assert_eq!(
            (RECOIL_KEEP, RECOIL_APPLY, RECOIL_RECOVER, RECOIL_HOLD),
            (0.35, 34.0, 6.5, 0.09)
        );
        p.add_recoil(0.1);
        assert!((p.pitch - 0.035).abs() < 1e-6);
        assert!((p.recoil_target - 0.065).abs() < 1e-6);
        assert_eq!(p.camera().pitch, p.pitch);
        p.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
        assert!(p.camera().pitch > p.pitch);
        assert!(p.recoil_applied < p.recoil_target);
        for _ in 0..120 {
            p.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
        }
        assert!((p.camera().pitch - p.pitch).abs() < 1e-4);
        assert!((p.pitch - 0.035).abs() < 1e-5);
    }

    #[test]
    fn repeated_weapon_kicks_hold_and_cap_visual_pitch_without_invalid_values() {
        let mut p = Player::new();
        p.add_recoil(0.2);
        for _ in 0..3 {
            p.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
        }
        let pending = p.recoil_target;
        p.add_recoil(0.2);
        assert!(p.recoil_target > pending);
        assert_eq!(p.recoil_hold, RECOIL_HOLD);
        for _ in 0..20 {
            p.add_recoil(0.2);
        }
        assert_eq!(p.recoil_target, 0.3);
        p.add_recoil(f32::NAN);
        assert_eq!(p.recoil_target, 0.3);
        assert!(p.camera().pitch.is_finite());
        assert!(p.pitch <= 1.5);
    }

    #[test]
    fn strafe_roll_follows_actual_lateral_velocity_and_camera_bob() {
        let physics = CollisionWorld::default();
        let mut player = Player::new();
        player.yaw = 0.0;
        let mut right = Input::default();
        right.set_key(KeyCode::KeyD, true);
        for _ in 0..20 {
            player.update(&right, &physics, 1.0 / 60.0);
        }
        assert!(player.strafe_roll < -0.004);
        let mut left = Input::default();
        left.set_key(KeyCode::KeyA, true);
        for _ in 0..60 {
            player.update(&left, &physics, 1.0 / 60.0);
        }
        assert!(player.strafe_roll > 0.004);
        player.strafe_roll = 0.0;
        player.bob = 0.5;
        player.bob_strength = 1.0;
        assert!((player.camera().roll - 0.013 * 0.35).abs() < 1e-6);
    }

    #[test]
    fn source_fov_blends_sprint_and_ads_with_transition_dependent_damping() {
        let mut player = Player::new();
        assert_eq!(player.camera().fov, BASE_FOV);
        player.sprinting = true;
        player.ads = 0.5;
        player.update_field_of_view(1.0 / 60.0);
        let midpoint = (BASE_FOV + SPRINT_FOV_BONUS + ADS_FOV) * 0.5;
        let expected = midpoint + (BASE_FOV - midpoint) * (-30.0_f32 / 60.0).exp();
        assert!((player.fov - expected).abs() < 1e-5);
        player.sprinting = false;
        player.ads = 1.0;
        for _ in 0..120 {
            player.update_field_of_view(1.0 / 60.0);
        }
        assert!((player.camera().fov - ADS_FOV).abs() < 1e-4);
        player.ads = 0.0;
        for _ in 0..120 {
            player.update_field_of_view(1.0 / 60.0);
        }
        assert!((player.camera().fov - BASE_FOV).abs() < 1e-4);
    }

    #[test]
    fn ads_look_multiplier_preserves_source_point_six_sensitivity() {
        let physics = CollisionWorld::default();
        let mut hip = Player::new();
        let mut aimed = Player::new();
        aimed.ads = 1.0;
        let mut input = Input::default();
        input.look = (100.0, 0.0);
        hip.update(&input, &physics, 1.0 / 60.0);
        input.secondary = true;
        aimed.update(&input, &physics, 1.0 / 60.0);
        let hip_delta = hip.yaw + std::f32::consts::FRAC_PI_2;
        let ads_delta = aimed.yaw + std::f32::consts::FRAC_PI_2;
        assert!((ads_delta / hip_delta - 0.6).abs() < 1e-5);
    }

    #[test]
    fn source_hit_shake_is_deterministic_and_never_changes_gameplay_aim() {
        let mut first = Player::new();
        let mut replay = Player::new();
        let unshaken_forward = first.aim_forward();
        first.on_damage(20.0);
        replay.on_damage(20.0);
        assert!((first.shake_strength - (0.22 + 20.0 / 70.0)).abs() < 1e-6);
        assert_eq!(first.aim_forward(), unshaken_forward);
        assert_ne!(first.camera().yaw, first.yaw);
        assert_eq!(first.camera().yaw, replay.camera().yaw);
        for _ in 0..60 {
            first.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
            replay.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
            assert_eq!(first.camera().pitch, replay.camera().pitch);
            assert_eq!(first.camera().yaw, replay.camera().yaw);
            assert_eq!(first.camera().roll, replay.camera().roll);
        }
        assert_eq!(first.shake_strength, 0.0);
        assert_eq!(first.aim_forward(), unshaken_forward);
    }

    #[test]
    fn small_fall_shakes_view_without_inflicting_health_damage() {
        let mut player = Player::new();
        player.pos = Vector3::new(0.0, 2.5, 0.0);
        player.on_ground = false;
        for _ in 0..90 {
            player.update(&Input::default(), &CollisionWorld::default(), 1.0 / 60.0);
            if player.on_ground {
                break;
            }
        }
        assert!(player.shake_strength > 0.0);
        assert_eq!(player.take_landing_damage(), 0.0);
    }

    #[test]
    fn source_death_camera_collapses_without_moving_player_or_shifting_aim() {
        let mut player = Player::new();
        player.sprinting = true;
        let position = player.pos;
        let direction = player.aim_forward();
        player.begin_death();
        player.advance_death_camera(1.0 / 60.0);
        let first_step = player.death_seconds;
        player.begin_death();
        assert_eq!(player.death_seconds, first_step);
        assert!(!player.sprinting);
        for _ in 0..120 {
            player.advance_death_camera(1.0 / 60.0);
        }
        let camera = player.camera();
        assert!((camera.eye.y - position.y - DEATH_EYE_HEIGHT).abs() < 1e-4);
        assert!((camera.pitch - (player.pitch - 0.25)).abs() < 1e-4);
        assert!((camera.roll - 1.15).abs() < 1e-4);
        assert_eq!(player.pos, position);
        assert_eq!(player.aim_forward(), direction);
    }

    #[test]
    fn injury_flash_is_decoupled_from_health_state() {
        let mut p = Player::new();
        p.on_damage(20.0);
        assert!(p.hurt_flash > 0.4);
        p.on_damage(0.0);
        assert!(p.hurt_flash <= 1.0);
    }
}
