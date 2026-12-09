//! CPU-only deterministic combat-perception replay for agent-driven iteration.
//! Exercises gunfire investigation, occlusion, engagement and loss of sight.
use std::{path::Path, sync::Arc};

use anyhow::{Result, ensure};
use engine::{math::Vector3, world::physics::CollisionWorld};
use serde::Serialize;

use crate::{
    actors::{awareness::EnemyMode, enemies::EnemyKind},
    mission::{
        behaviours::{SimulationPhase, StaticPhysics},
        objects::MissionObjects,
    },
    world::Level,
};

const FRAME_DT: f32 = 1.0 / 60.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct ModeCheckpoint {
    frame: u32,
    mode: String,
}

#[derive(Debug, Serialize)]
pub struct CombatReport {
    frames: u32,
    attacks_during_cover: usize,
    attacks_after_revealing_player: usize,
    checkpoint_count: usize,
    checkpoints: Vec<ModeCheckpoint>,
    final_mode: String,
}

fn mode_label(mode: EnemyMode) -> &'static str {
    match mode {
        EnemyMode::Patrol => "patrol",
        EnemyMode::Investigate => "investigate",
        EnemyMode::Engage => "engage",
        EnemyMode::Search => "search",
    }
}

fn advance(
    enemies: &mut MissionObjects,
    collision: &CollisionWorld,
    player: Vector3,
    frame: &mut u32,
    checkpoints: &mut Vec<ModeCheckpoint>,
    steps: usize,
) -> usize {
    enemies
        .world
        .insert_resource(StaticPhysics(Arc::new(collision.clone())));
    enemies.update_enemy_position(player);
    let id = enemies.enemy_ids()[0];
    let mut attacks = 0;
    for _ in 0..steps {
        enemies.tick_phase(SimulationPhase::Enemies, FRAME_DT);
        attacks += enemies.take_attacks().len();
        *frame += 1;
        let label = mode_label(enemies.enemy(id).expect("hound object").awareness.mode);
        if checkpoints.last().is_none_or(|entry| entry.mode != label) {
            checkpoints.push(ModeCheckpoint {
                frame: *frame,
                mode: label.to_owned(),
            });
        }
    }
    attacks
}

pub fn validate() -> Result<CombatReport> {
    // Keep ranged verification outside the Hound's 3 m melee envelope.
    let player = Vector3::new(0.0, 0.0, 17.0);
    let mut enemies = MissionObjects::new(&Level::new());
    let id = enemies
        .spawn_enemy(EnemyKind::Hound, Vector3::ZERO)
        .expect("hound GameObject");
    enemies.enemy_mut(id).expect("hound").cooldown = 0.0;
    let mut wall = CollisionWorld::default();
    wall.add(Vector3::new(0.0, 1.0, 4.2), Vector3::new(200.0, 2.0, 0.8));
    let empty = CollisionWorld::default();
    let mut frame = 0;
    let mut checkpoints = Vec::new();

    enemies.alert_enemies(player, 40.0);
    let covered_attacks = advance(
        &mut enemies,
        &wall,
        player,
        &mut frame,
        &mut checkpoints,
        120,
    );
    ensure!(covered_attacks == 0, "Cover failed to protect player");
    ensure!(
        enemies.enemy(id).expect("hound").awareness.mode == EnemyMode::Investigate,
        "Enemy abandoned investigation during audible but blocked contact"
    );

    let revealed_attacks = advance(
        &mut enemies,
        &empty,
        player,
        &mut frame,
        &mut checkpoints,
        100,
    );
    ensure!(
        revealed_attacks == usize::from(EnemyKind::Hound.attack_pattern().shots),
        "Expected exactly one reference-sized Hound burst after the telegraph, got {revealed_attacks} shots"
    );
    ensure!(
        enemies.enemy(id).expect("hound").awareness.mode == EnemyMode::Engage,
        "Enemy did not finish visual detection"
    );

    let hound_z = enemies.enemy(id).expect("hound").pos.z;
    let mut renewed_cover = CollisionWorld::default();
    renewed_cover.add(
        Vector3::new(0.0, 1.0, (hound_z + player.z) * 0.5),
        Vector3::new(200.0, 2.0, 0.8),
    );
    let covered_again = advance(
        &mut enemies,
        &renewed_cover,
        player,
        &mut frame,
        &mut checkpoints,
        150,
    );
    ensure!(
        covered_again == 0,
        "Enemy attacked after line of sight was lost"
    );
    ensure!(
        enemies.enemy(id).expect("hound").awareness.mode == EnemyMode::Search,
        "Enemy failed to enter search mode after losing sight"
    );

    advance(
        &mut enemies,
        &renewed_cover,
        player,
        &mut frame,
        &mut checkpoints,
        310,
    );
    ensure!(
        enemies.enemy(id).expect("hound").awareness.mode == EnemyMode::Patrol,
        "Search did not expire into patrol"
    );
    let transitions: Vec<&str> = checkpoints
        .iter()
        .map(|checkpoint| checkpoint.mode.as_str())
        .collect();
    ensure!(
        transitions == ["investigate", "engage", "search", "patrol"],
        "Unexpected perception transitions: {transitions:?}"
    );
    Ok(CombatReport {
        frames: frame,
        attacks_during_cover: covered_attacks + covered_again,
        attacks_after_revealing_player: revealed_attacks,
        checkpoint_count: checkpoints.len(),
        checkpoints,
        final_mode: mode_label(enemies.enemy(id).expect("hound").awareness.mode).to_owned(),
    })
}

pub fn write_report() -> Result<()> {
    let report = validate()?;
    let target = Path::new("target/engine/combat-verification.json");
    std::fs::create_dir_all(target.parent().expect("report has a parent directory"))?;
    std::fs::write(target, serde_json::to_string_pretty(&report)?)?;
    println!(
        "COMBAT VERIFIED frames={} revealed_attacks={} blocked_attacks={} transitions={} file={}",
        report.frames,
        report.attacks_after_revealing_player,
        report.attacks_during_cover,
        report.checkpoint_count,
        target.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sight_and_cover_scenario_follows_all_four_modes() {
        let report = validate().expect("deterministic combat coverage");
        assert_eq!(report.attacks_during_cover, 0);
        assert_eq!(report.checkpoint_count, 4);
        assert_eq!(report.final_mode, "patrol");
    }
    #[test]
    fn state_transitions_are_reproducible() {
        let first = validate().expect("first combat scenario");
        let second = validate().expect("second combat scenario");
        assert_eq!(first.checkpoints, second.checkpoints);
        assert_eq!(
            first.attacks_after_revealing_player,
            second.attacks_after_revealing_player
        );
    }
}
