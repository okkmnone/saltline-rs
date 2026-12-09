//! Mission-scoped ranged attack tokens: bounded, deterministic permission to start a volley.
//! Attack movement and telegraph/burst state remain on each native Enemy GameObject.
use engine::world::objects::GameObjectId;

use super::enemies::EnemyKind;

/// Reference attack capacity: two simultaneous volleys, or three in larger waves.
pub const MAX_TOKENS: usize = 2;
pub const MAX_TOKENS_CROWD: usize = 3;
pub const CROWD_THRESHOLD: usize = 5;
pub const MIN_GRANT_GAP_SECONDS: f32 = 1.25;

/// Small scene-level permission record; it is not an ECS or update scheduler.
/// Holders are generational GameObject handles, not component indices.
#[derive(Debug, Clone)]
pub struct CombatTokens {
    holders: Vec<(GameObjectId, EnemyKind)>,
    time: f32,
    last_grant: f32,
    last_kind: Option<EnemyKind>,
    waiting_at: [f32; 2],
    live_enemies: usize,
}

impl Default for CombatTokens {
    fn default() -> Self {
        Self {
            holders: Vec::new(),
            time: 0.0,
            last_grant: -9.0,
            last_kind: None,
            waiting_at: [-9.0; 2],
            live_enemies: 0,
        }
    }
}

impl CombatTokens {
    /// Advance the sole shared clock once per ordinary 60Hz Enemies phase.
    pub fn advance(&mut self, dt: f32, live_enemies: usize) {
        self.time += dt.max(0.0);
        self.live_enemies = live_enemies;
    }

    /// Who can start a ranged telegraph right now?
    /// A denied request records its kind so an opposite kind gets priority.
    pub fn request(&mut self, owner: GameObjectId, kind: EnemyKind) -> bool {
        if self.holds(owner) {
            return true;
        }
        let limit = if self.live_enemies > CROWD_THRESHOLD {
            MAX_TOKENS_CROWD
        } else {
            MAX_TOKENS
        };
        let since_grant = self.time - self.last_grant;
        let other = match kind {
            EnemyKind::Gull => 1,
            EnemyKind::Hound => 0,
        };
        let same_kind_starvation = self.last_kind == Some(kind)
            && self.time - self.waiting_at[other] < 0.5
            && since_grant < MIN_GRANT_GAP_SECONDS * 2.2;
        if self.active_count() >= limit
            || since_grant < MIN_GRANT_GAP_SECONDS
            || same_kind_starvation
        {
            self.waiting_at[kind_index(kind)] = self.time;
            return false;
        }
        self.holders.push((owner, kind));
        self.last_grant = self.time;
        self.last_kind = Some(kind);
        true
    }

    /// Release immediately on burst completion, interrupted sight, death or destruction.
    /// Repeated releases are safe.
    pub fn release(&mut self, owner: GameObjectId) {
        self.holders.retain(|(id, _)| *id != owner);
    }

    pub fn holds(&self, owner: GameObjectId) -> bool {
        self.holders.iter().any(|(id, _)| *id == owner)
    }

    pub fn active_count(&self) -> usize {
        self.holders.len()
    }
}

const fn kind_index(kind: EnemyKind) -> usize {
    match kind {
        EnemyKind::Gull => 0,
        EnemyKind::Hound => 1,
    }
}

#[cfg(test)]
mod tests {
    use engine::world::objects::ObjectWorld;

    use super::*;

    fn owners(count: usize) -> Vec<GameObjectId> {
        let mut world = ObjectWorld::new();
        (0..count)
            .map(|i| world.spawn(format!("Enemy {i}")))
            .collect()
    }

    #[test]
    fn source_token_limits_and_minimum_global_start_gap() {
        assert_eq!((MAX_TOKENS, MAX_TOKENS_CROWD, CROWD_THRESHOLD), (2, 3, 5));
        assert_eq!(MIN_GRANT_GAP_SECONDS, 1.25);
        let ids = owners(4);
        let mut board = CombatTokens::default();
        board.advance(0.0, 5);
        assert!(board.request(ids[0], EnemyKind::Gull));
        assert!(!board.request(ids[1], EnemyKind::Hound));
        board.advance(1.24, 5);
        assert!(!board.request(ids[1], EnemyKind::Hound));
        board.advance(0.01, 5);
        assert!(board.request(ids[1], EnemyKind::Hound));
        board.advance(1.25, 5);
        assert!(!board.request(ids[2], EnemyKind::Gull));
        assert_eq!(board.active_count(), MAX_TOKENS);
        board.release(ids[0]);
        assert!(board.request(ids[2], EnemyKind::Gull));
        assert_eq!(board.active_count(), 2);
        board.release(ids[2]);
        board.release(ids[2]);
        assert_eq!(board.active_count(), 1);
    }

    #[test]
    fn extra_third_permission_requires_more_than_five_live_enemies() {
        let ids = owners(5);
        let mut board = CombatTokens::default();
        board.advance(0.0, 6);
        assert!(board.request(ids[0], EnemyKind::Gull));
        board.advance(1.25, 6);
        assert!(board.request(ids[1], EnemyKind::Hound));
        board.advance(1.25, 6);
        assert!(board.request(ids[2], EnemyKind::Gull));
        assert_eq!(board.active_count(), 3);
        board.advance(1.25, 6);
        assert!(!board.request(ids[3], EnemyKind::Hound));
        board.advance(0.0, 5);
        assert!(!board.request(ids[3], EnemyKind::Hound));
        board.release(ids[1]);
        assert_eq!(board.active_count(), 2);
    }

    #[test]
    fn opposite_kind_waiting_prevents_a_repeat_same_kind_grant() {
        let ids = owners(4);
        let mut board = CombatTokens::default();
        board.advance(0.0, 4);
        assert!(board.request(ids[0], EnemyKind::Gull));
        board.advance(1.0, 4);
        assert!(!board.request(ids[1], EnemyKind::Hound));
        board.advance(0.25, 4);
        assert!(!board.request(ids[2], EnemyKind::Gull));
        assert!(board.request(ids[1], EnemyKind::Hound));
        assert_eq!(board.active_count(), 2);
    }

    #[test]
    fn release_and_reset_do_not_reuse_generational_owner_tokens() {
        let mut world = ObjectWorld::new();
        let stale = world.spawn("Old Hound");
        let mut board = CombatTokens::default();
        board.advance(0.0, 3);
        assert!(board.request(stale, EnemyKind::Hound));
        assert!(world.destroy(stale));
        let fresh = world.spawn("New Hound");
        assert_ne!(stale, fresh);
        assert!(!board.holds(fresh));
        board.release(stale);
        assert_eq!(board.active_count(), 0);
        let reset = CombatTokens::default();
        assert_eq!(reset.active_count(), 0);
    }
}
