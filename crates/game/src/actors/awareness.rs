//! Lightweight reference-inspired enemy awareness: sight, investigation and memory.
//! CPU-only gameplay state. No pathfinding, GPU data, audio, or runtime AI agent.
use engine::{math::Vector3, world::physics::CollisionWorld};

/// Per-enemy tactical activity, independent of visuals and weapon archetypes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyMode {
    Patrol,
    Investigate,
    Engage,
    Search,
}

/// Timers deliberately use the engine's fixed gameplay delta, not wall-clock time.
#[derive(Clone, Debug)]
pub struct Awareness {
    pub mode: EnemyMode,
    pub last_known: Vector3,
    pub facing: Vector3,
    pub has_sight: bool,
    seen_for: f32,
    lost_for: f32,
    remaining: f32,
    scan_remaining: f32,
}

const SENSE_PERIOD: f32 = 0.15;
const SIGHT_RANGE: f32 = 40.0;
const AWARENESS_ANGLE: f32 = 0.28;
const PATROL_DETECTION_SECONDS: f32 = 0.43;
const INVESTIGATION_DETECTION_SECONDS: f32 = 0.22;
const LOSE_SIGHT_SECONDS: f32 = 2.0;
const INVESTIGATE_SECONDS: f32 = 9.0;
const SEARCH_SECONDS: f32 = 5.0;

impl Awareness {
    pub fn new(at: Vector3, facing: Vector3) -> Self {
        Self {
            mode: EnemyMode::Patrol,
            last_known: at,
            facing: facing.normalize_or_zero(),
            has_sight: false,
            seen_for: 0.0,
            lost_for: 0.0,
            remaining: 0.0,
            scan_remaining: 0.0,
        }
    }

    /// A weapon report or nearby reinforcement activation prompts investigation
    /// without granting perfect or permanent player tracking through cover.
    pub fn hear(&mut self, origin: Vector3, at: Vector3) {
        if self.mode == EnemyMode::Engage {
            return;
        }
        self.last_known = at;
        self.face_toward(origin, at);
        if self.mode != EnemyMode::Investigate {
            self.seen_for = 0.0;
        }
        self.mode = EnemyMode::Investigate;
        self.remaining = INVESTIGATE_SECONDS;
    }

    pub fn face_toward(&mut self, origin: Vector3, target: Vector3) {
        let flat = Vector3::new(target.x - origin.x, 0.0, target.z - origin.z);
        if flat.length_squared() > 1e-5 {
            self.facing = flat.normalize();
        }
    }

    /// Cheap throttled sensor checks plus continuous deterministic awareness timers.
    pub fn tick(&mut self, sensor: Vector3, player_eye: Vector3, world: &CollisionWorld, dt: f32) {
        self.scan_remaining -= dt;
        if self.scan_remaining <= 0.0 {
            self.scan_remaining = SENSE_PERIOD;
            let offset = player_eye - sensor;
            let distance = offset.length();
            let flat = Vector3::new(offset.x, 0.0, offset.z);
            let angle = if flat.length_squared() <= 1e-6 {
                1.0
            } else {
                self.facing.dot(flat.normalize())
            };
            self.has_sight = distance <= SIGHT_RANGE
                && (distance < 3.5 || self.mode == EnemyMode::Engage || angle >= AWARENESS_ANGLE)
                && world.line_of_sight(sensor, player_eye);
        }

        if self.has_sight {
            self.seen_for += dt;
            self.lost_for = 0.0;
            self.last_known = Vector3::new(player_eye.x, 0.0, player_eye.z);
            let threshold = if self.mode == EnemyMode::Patrol {
                PATROL_DETECTION_SECONDS
            } else {
                INVESTIGATION_DETECTION_SECONDS
            };
            if self.mode != EnemyMode::Engage && self.seen_for >= threshold {
                self.mode = EnemyMode::Engage;
                self.remaining = 0.0;
            }
        } else {
            self.seen_for = (self.seen_for - dt * 0.65).max(0.0);
            if self.mode == EnemyMode::Engage {
                self.lost_for += dt;
                if self.lost_for >= LOSE_SIGHT_SECONDS {
                    self.mode = EnemyMode::Search;
                    self.remaining = SEARCH_SECONDS;
                    self.lost_for = 0.0;
                }
            } else if matches!(self.mode, EnemyMode::Investigate | EnemyMode::Search) {
                self.remaining -= dt;
                if self.remaining <= 0.0 {
                    self.mode = EnemyMode::Patrol;
                    self.remaining = 0.0;
                    self.seen_for = 0.0;
                }
            }
        }
    }

    pub const fn may_attack(&self) -> bool {
        matches!(self.mode, EnemyMode::Engage) && self.has_sight
    }

    pub const fn may_pursue(&self) -> bool {
        !matches!(self.mode, EnemyMode::Patrol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sight_requires_exposure_and_cover_blocks_detection() {
        let mut awareness = Awareness::new(Vector3::ZERO, Vector3::Z);
        let player = Vector3::new(0.0, 1.4, 9.0);
        let sensor = Vector3::new(0.0, 0.95, 0.0);
        let mut cover = CollisionWorld::default();
        cover.add(Vector3::new(0.0, 1.0, 4.0), Vector3::new(3.0, 2.0, 0.8));
        for _ in 0..90 {
            awareness.tick(sensor, player, &cover, 1.0 / 60.0);
        }
        assert_eq!(awareness.mode, EnemyMode::Patrol);
        assert!(!awareness.may_attack());
        let clear = CollisionWorld::default();
        for _ in 0..35 {
            awareness.tick(sensor, player, &clear, 1.0 / 60.0);
        }
        assert_eq!(awareness.mode, EnemyMode::Engage);
        assert!(awareness.may_attack());
        for _ in 0..150 {
            awareness.tick(sensor, player, &cover, 1.0 / 60.0);
        }
        assert_eq!(awareness.mode, EnemyMode::Search);
        assert!(!awareness.may_attack());
        for _ in 0..310 {
            awareness.tick(sensor, player, &cover, 1.0 / 60.0);
        }
        assert_eq!(awareness.mode, EnemyMode::Patrol);
    }

    #[test]
    fn repeated_gunshots_do_not_reset_visual_detection_progress() {
        let world = CollisionWorld::default();
        let sensor = Vector3::new(0.0, 0.95, 0.0);
        let player = Vector3::new(0.0, 1.4, 9.0);
        let mut awareness = Awareness::new(Vector3::ZERO, Vector3::Z);
        for _ in 0..30 {
            awareness.hear(Vector3::ZERO, Vector3::new(0.0, 0.0, 9.0));
            awareness.tick(sensor, player, &world, 1.0 / 60.0);
        }
        assert_eq!(awareness.mode, EnemyMode::Engage);
    }

    #[test]
    fn hearing_does_not_bypass_cover_or_instantly_grant_attack() {
        let mut awareness = Awareness::new(Vector3::ZERO, Vector3::Z);
        let player = Vector3::new(0.0, 1.4, 8.0);
        let mut cover = CollisionWorld::default();
        cover.add(Vector3::new(0.0, 1.0, 3.5), Vector3::new(2.0, 2.0, 0.5));
        awareness.hear(Vector3::ZERO, Vector3::new(0.0, 0.0, 8.0));
        assert_eq!(awareness.mode, EnemyMode::Investigate);
        for _ in 0..100 {
            awareness.tick(Vector3::new(0.0, 1.0, 0.0), player, &cover, 1.0 / 60.0);
        }
        assert!(!awareness.may_attack());
        assert_eq!(awareness.mode, EnemyMode::Investigate);
    }
}
