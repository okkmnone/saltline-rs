//! Structured, deterministic single-player events for agent validation and future reuse.
//! Event creation happens in gameplay code, never in the render or transport layers.
use serde::Serialize;

/// Non-networked mission milestones emitted by the authoritative local game simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GameEvent {
    /// A reinforcement wave has been added to the mission spawn queue.
    ReinforcementsQueued { gulls: usize, hounds: usize },
    /// A relay was cut through a player interaction.
    RelayCut { relay: usize, completed: usize },
    /// All relays were cut and the player reached the extraction boat.
    Extracted,
    /// The player reached zero health during gameplay.
    PlayerDefeated,
}
