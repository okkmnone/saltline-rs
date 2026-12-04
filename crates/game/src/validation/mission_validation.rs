//! Development-only end-to-end verification of Saltline mission transitions.
//! This fixture positions the player near objectives, but executes every
//! interaction through the same 60 Hz GameApp update loop as human gameplay.
use crate::{
    mission::gameplay::{Game, Phase},
    mission::mission_events::GameEvent,
    world::{EXTRACTION, RELAY_POSITIONS},
};
use anyhow::{Context, Result, ensure};
use engine::{
    math::Vector3,
    testing::harness::{DEFAULT_CAPTURE_SIZE, HeadlessHarness},
};
use serde::Serialize;
use std::path::Path;
use winit::keyboard::KeyCode;

#[derive(Debug, Serialize)]
struct StampedEvent {
    frame: u64,
    #[serde(flatten)]
    event: GameEvent,
}

#[derive(Debug, Serialize)]
struct Milestone {
    name: &'static str,
    frame: u64,
}

#[derive(Debug, Serialize)]
pub struct MissionReport {
    frames: u64,
    completed_relays: usize,
    final_phase: &'static str,
    objective_milestones: Vec<Milestone>,
    events: Vec<StampedEvent>,
    frame_fingerprint: String,
}

fn step(harness: &mut HeadlessHarness<Game>, events: &mut Vec<StampedEvent>) {
    harness.step();
    events.extend(
        harness
            .game
            .drain_events()
            .into_iter()
            .map(|event| StampedEvent {
                frame: harness.frame(),
                event,
            }),
    );
}

/// Select a non-blocked standing location inside the actual relay interaction radius.
/// This is a test fixture only; it never teleports human players during gameplay.
fn aim_at_relay(game: &mut Game, relay: usize) -> Result<()> {
    let target = RELAY_POSITIONS[relay];
    for radius in [1.35_f32, 1.65, 1.05, 1.9] {
        for sector in 0..32 {
            let a = sector as f32 * std::f32::consts::TAU / 32.0;
            let candidate = Vector3::new(
                target.x + a.cos() * radius,
                0.0,
                target.z + a.sin() * radius,
            );
            if game.objects.static_physics().blocked(candidate, 0.32, 1.8) {
                continue;
            }
            let direction = (target - candidate).normalize_or_zero();
            game.objects.player_mut().pos = candidate;
            game.objects.player_mut().vel = Vector3::ZERO;
            game.objects.player_mut().yaw = (-direction.x).atan2(-direction.z);
            game.objects.player_mut().pitch = 0.0;
            game.objects.player_mut().on_ground = true;
            if game.interaction_target() == Some(relay) {
                return Ok(());
            }
        }
    }
    anyhow::bail!("Relay {relay} has no clear standing interaction pose");
}

/// Exercise real input interaction, pause, reinforcement events and extraction.
///
/// Returns deterministic structured results without constructing a window or GPU.
pub fn validate() -> Result<MissionReport> {
    let mut game = Game::new();
    game.reset(true);
    let mut harness = HeadlessHarness::new(game, DEFAULT_CAPTURE_SIZE);
    let mut milestones = Vec::new();
    let mut events: Vec<StampedEvent> = harness
        .game
        .drain_events()
        .into_iter()
        .map(|event| StampedEvent { frame: 0, event })
        .collect();

    ensure!(
        harness.game.phase == Phase::Playing,
        "Mission did not deploy"
    );
    ensure!(harness.game.cut_count() == 0, "Relay state was not reset");
    milestones.push(Milestone {
        name: "deployed",
        frame: harness.frame(),
    });

    aim_at_relay(&mut harness.game, 0)?;
    harness.input.set_key(KeyCode::KeyE, true);
    for _ in 0..33 {
        step(&mut harness, &mut events);
    }
    ensure!(
        harness.game.relay(0).progress > 0.0 && !harness.game.relay(0).cut,
        "Partial interaction failed"
    );
    harness.input.set_key(KeyCode::KeyE, false);
    for _ in 0..35 {
        step(&mut harness, &mut events);
    }
    ensure!(
        harness.game.relay(0).progress < 0.001,
        "Interrupted interaction did not decay to zero"
    );
    milestones.push(Milestone {
        name: "interruption_verified",
        frame: harness.frame(),
    });

    harness.input.set_key(KeyCode::KeyP, true);
    step(&mut harness, &mut events);
    ensure!(harness.game.phase == Phase::Paused, "Pause failed");
    harness.input.set_key(KeyCode::KeyP, false);
    let paused_time = harness.game.time;
    for _ in 0..40 {
        step(&mut harness, &mut events);
    }
    ensure!(
        (harness.game.time - paused_time).abs() < 1e-6,
        "Simulation advanced while paused"
    );
    harness.input.set_key(KeyCode::KeyP, true);
    step(&mut harness, &mut events);
    harness.input.set_key(KeyCode::KeyP, false);
    ensure!(harness.game.phase == Phase::Playing, "Resume failed");
    milestones.push(Milestone {
        name: "pause_verified",
        frame: harness.frame(),
    });

    for relay in 0..3 {
        aim_at_relay(&mut harness.game, relay)?;
        harness.game.objects.player_health_mut().restore_full();
        harness.input.set_key(KeyCode::KeyE, true);
        for _ in 0..160 {
            step(&mut harness, &mut events);
            if harness.game.relay(relay).cut {
                break;
            }
            ensure!(
                harness.game.phase == Phase::Playing,
                "Mission phase changed before relay {relay} finished"
            );
        }
        harness.input.set_key(KeyCode::KeyE, false);
        ensure!(
            harness.game.relay(relay).cut,
            "Relay {relay} never completed"
        );
        ensure!(
            harness.game.cut_count() == relay + 1,
            "Relay counts differ after objective {relay}"
        );
        milestones.push(Milestone {
            name: match relay {
                0 => "relay_a_cut",
                1 => "relay_b_cut",
                _ => "relay_c_cut",
            },
            frame: harness.frame(),
        });

        if relay == 1 {
            harness.game.objects.player_mut().pos = EXTRACTION;
            harness.game.objects.player_mut().vel = Vector3::ZERO;
            step(&mut harness, &mut events);
            ensure!(
                harness.game.phase == Phase::Playing,
                "Extraction incorrectly unlocked before all three relays"
            );
            milestones.push(Milestone {
                name: "early_extraction_rejected",
                frame: harness.frame(),
            });
        }
    }

    ensure!(harness.game.all_cut(), "Extraction gate never unlocked");
    harness.game.objects.player_mut().pos = EXTRACTION;
    harness.game.objects.player_mut().vel = Vector3::ZERO;
    step(&mut harness, &mut events);
    ensure!(
        harness.game.phase == Phase::Complete,
        "Extraction did not finish the mission"
    );
    milestones.push(Milestone {
        name: "extracted",
        frame: harness.frame(),
    });

    let relay_events: Vec<usize> = events
        .iter()
        .filter_map(|stamped| match stamped.event {
            GameEvent::RelayCut { relay, .. } => Some(relay),
            _ => None,
        })
        .collect();
    ensure!(
        relay_events == [0, 1, 2],
        "Incorrect relay event order: {relay_events:?}"
    );
    let waves: Vec<(usize, usize)> = events
        .iter()
        .filter_map(|stamped| match stamped.event {
            GameEvent::ReinforcementsQueued { gulls, hounds } => Some((gulls, hounds)),
            _ => None,
        })
        .collect();
    ensure!(
        waves.starts_with(&[(2, 1), (3, 1), (3, 2), (4, 3)]),
        "Reinforcement escalation failed: {waves:?}"
    );
    ensure!(
        events
            .iter()
            .filter(|stamped| stamped.event == GameEvent::Extracted)
            .count()
            == 1,
        "Extraction event should be emitted once"
    );
    let frame_fingerprint = harness.snapshot().metrics().fingerprint;
    Ok(MissionReport {
        frames: harness.frame(),
        completed_relays: harness.game.cut_count(),
        final_phase: "complete",
        objective_milestones: milestones,
        events,
        frame_fingerprint,
    })
}

/// Run the fixture and save a machine-readable milestone report.
pub fn write_report() -> Result<()> {
    let report = validate().context("Saltline mission verification failed")?;
    let path = Path::new("target/engine/mission-verification.json");
    std::fs::create_dir_all(path.parent().expect("verification has target parent"))?;
    std::fs::write(path, serde_json::to_string_pretty(&report)?)?;
    println!(
        "MISSION VERIFIED frames={} cut_relays={} events={} fingerprint={} report={}",
        report.frames,
        report.completed_relays,
        report.events.len(),
        report.frame_fingerprint,
        path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replayable_end_to_end_mission_completes() {
        let report = validate().expect("fully playable relay/extraction scenario");
        assert_eq!(report.completed_relays, 3);
        assert_eq!(report.final_phase, "complete");
        assert!(report.objective_milestones.len() >= 7);
    }
    #[test]
    fn mission_report_fingerprint_is_stable() {
        let first = validate().expect("first scripted run");
        let second = validate().expect("second scripted run");
        assert_eq!(first.frame_fingerprint, second.frame_fingerprint);
        assert_eq!(first.frames, second.frames);
    }
}
