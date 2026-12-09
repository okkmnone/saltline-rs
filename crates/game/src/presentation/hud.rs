//! Convert Saltline state into game-owned retained HUD, built with generic engine UI controls.
use engine::{math::Vector3, presentation::ui::Ui};

use crate::{
    mission::gameplay::{Game, Phase},
    presentation::{
        strings,
        tactical::{HudMarker, HudModel, HudScreen},
    },
    world::{EXTRACTION, RELAY_POSITIONS},
};

pub fn draw(game: &Game, ui: &mut Ui) {
    let tr = &game.localization;
    let screen = match game.phase {
        Phase::Title => HudScreen::Title,
        Phase::Intro => HudScreen::Intro,
        Phase::Playing => HudScreen::Playing,
        Phase::Paused => HudScreen::Paused,
        Phase::Dead => HudScreen::Dead,
        Phase::Complete => HudScreen::Complete,
    };
    let player = game.player();
    let weapon = game.weapon();
    let spec = weapon.spec();
    let cam = player.camera();
    let count = game.cut_count();
    let heading = (-cam.yaw.to_degrees()).round() as i32;
    let heading = heading.rem_euclid(360);
    let mut markers = std::array::from_fn(|_| HudMarker::default());
    for (i, at) in RELAY_POSITIONS.iter().enumerate() {
        if !game.relay(i).cut {
            let pos = *at + Vector3::Y * 1.9;
            markers[i] = HudMarker {
                position: pos,
                label: ((b'A' + i as u8) as char).to_string(),
                distance: tr.render(
                    strings::DISTANCE,
                    &[(
                        "value",
                        &format!("{:.0}", (pos - cam.eye).with_y(0.0).length()),
                    )],
                ),
                visible: true,
            };
        }
    }
    if count == 3 {
        let pos = EXTRACTION + Vector3::Y * 1.3;
        markers[3] = HudMarker {
            position: pos,
            label: tr.text(strings::BOAT).to_owned(),
            distance: tr.render(
                strings::DISTANCE,
                &[(
                    "value",
                    &format!("{:.0}", (pos - cam.eye).with_y(0.0).length()),
                )],
            ),
            visible: true,
        };
    }
    let (end_title, end_sub, end_action) = match game.phase {
        Phase::Paused => (strings::PAUSED, strings::PAUSE_SUB, strings::PAUSE_ACTION),
        Phase::Dead => (strings::DEAD, strings::DEAD_SUB, strings::DEAD_ACTION),
        Phase::Complete => (
            strings::COMPLETE,
            strings::COMPLETE_SUB,
            strings::COMPLETE_ACTION,
        ),
        _ => ("", "", ""),
    };
    let time = format!(
        "{:03}:{:02}",
        (game.time / 60.0) as u32,
        game.time as u32 % 60
    );
    let kills = weapon.kills.to_string();
    let shots = weapon.shots.to_string();
    let hits = weapon.hits.to_string();
    let relays = count.to_string();
    let stats = if end_title.is_empty() {
        String::new()
    } else {
        tr.render(
            strings::STATS,
            &[
                ("time", &time),
                ("kills", &kills),
                ("shots", &shots),
                ("hits", &hits),
                ("relays", &relays),
            ],
        )
    };
    // Preserve the source PAC-9's uncluttered HUD on slot one. The optional
    // non-reference loadout label only appears for guns on slots 2–5.
    let expanded_mode = (weapon.expanded_weapons() && weapon.selected().index() > 0).then(|| {
        let selected = (weapon.selected().index() + 1).to_string();
        let total = crate::weapon::WEAPON_SPECS.len().to_string();
        (
            tr.render(
                strings::WEAPON_MODE,
                &[
                    ("index", &selected),
                    ("total", &total),
                    ("kind", tr.text(spec.class_key)),
                ],
            ),
            tr.text(strings::WEAPON_SWITCH).to_owned(),
        )
    });
    let health = game.player_health();
    let health = (health < 100.0).then(|| (tr.text(strings::VITALS).to_owned(), health));
    let progress_prompt = game.cutting.map(|i| {
        let relay = ((b'A' + i as u8) as char).to_string();
        (
            tr.render(strings::USE_RELAY, &[("relay", &relay)]),
            game.relay(i).progress,
        )
    });
    let model = HudModel {
        screen,
        title: tr.text(strings::TITLE).into(),
        subtitle: format!("B4   {}", tr.text(strings::SUBTITLE)),
        location: tr.text(strings::LOCATION).into(),
        premise: tr.text(strings::PREMISE).into(),
        mission: tr.text(strings::MISSION).into(),
        deploy: tr.text(strings::DEPLOY).into(),
        settings: tr.text(strings::SETTINGS).into(),
        controls: tr.text(strings::CONTROLS).into(),
        resume: tr.text(strings::RESUME).into(),
        restart: tr.text(strings::RESTART).into(),
        pause_kicker: tr.text(strings::OPERATION_ON_HOLD).into(),
        close: tr.text(strings::CLOSE).into(),
        settings_description: tr.text(strings::SETTINGS_DESCRIPTION).into(),
        controls_description: tr.text(strings::CONTROLS_DESCRIPTION).into(),
        movement: tr.text(strings::MOVEMENT).into(),
        actions: tr.text(strings::ACTIONS).into(),
        motto: tr.text(strings::MOTTO).into(),
        language: format!("L  /  {}", tr.text("language.name")),
        operation: tr.text(strings::OPERATION).into(),
        objective: tr
            .text(if count == 3 {
                strings::EXTRACT
            } else {
                strings::CUT
            })
            .into(),
        relay_label: tr.text(strings::RELAY_LABEL).into(),
        counter: tr.render(strings::RELAY_COUNT, &[("count", &count.to_string())]),
        relays_done: std::array::from_fn(|i| game.relay(i).cut),
        heading,
        markers,
        crosshair_bloom: (game.phase != Phase::Intro).then_some(weapon.shot_bloom),
        aiming: player.ads > 0.015,
        hit_kill: (game.last_hit > 0.0).then_some(game.last_kill),
        warning: (game.warning_time > 0.0).then(|| tr.text(strings::WAVE).into()),
        progress_prompt,
        message: (game.message_time > 0.0).then(|| game.message.clone()),
        radio_speaker: tr.text(strings::RADIO_SPEAKER).into(),
        ammo: weapon.ammo(),
        magazine: spec.magazine,
        reserve: weapon.reserve(),
        weapon_name: tr.text(spec.name_key).into(),
        reloading: weapon
            .is_reloading()
            .then(|| tr.text(strings::RELOADING).into()),
        expanded_mode,
        health,
        hurt_flash: player.hurt_flash,
        intro: (game.phase == Phase::Intro).then(|| {
            (
                tr.text(strings::INTRO).into(),
                tr.text(strings::INTRO_TIME).into(),
            )
        }),
        end_heading: if end_title.is_empty() {
            String::new()
        } else {
            tr.text(end_title).into()
        },
        end_subheading: if end_sub.is_empty() {
            String::new()
        } else {
            tr.text(end_sub).into()
        },
        end_action: if end_action.is_empty() {
            String::new()
        } else {
            tr.text(end_action).into()
        },
        end_stats: stats,
    };
    game.retained_hud.borrow_mut().present(&model, ui, cam, tr);
}
