#![cfg_attr(false, no_std)]
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![warn(clippy::pedantic)]
//#![warn(missing_docs)]
#![warn(unused_imports)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actors;
mod audio;
mod mission;
mod presentation;
mod validation;
mod weapon;
mod world;

use std::path::Path;

use anyhow::{Context, Result};
use engine::platform::config::Config;

fn launch_config(quality: Option<engine::GraphicQuality>) -> Result<Config> {
    let content = match std::fs::read_to_string(engine::default_config_file!()) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            r#"{"title":"SALTLINE"}"#.into()
        }
        Err(error) => return Err(error).context("Could not read config.json"),
    };
    let config = if let Some(quality) = quality {
        let mut config = Config::new(&content).context("Invalid config.json")?;
        config.select_quality(quality);
        config
    } else {
        Config::for_native_launch(&content).context("Invalid config.json")?
    };
    Ok(config)
}
fn parse_quality(name: &str) -> engine::GraphicQuality {
    engine::GraphicQuality::ALL
        .into_iter()
        .find(|q| q.name() == name)
        .expect("Invalid quality: expected test, low, medium, high or ultra")
}
fn play(quality: Option<engine::GraphicQuality>) -> Result<()> {
    let config = launch_config(quality)?;
    let game = mission::gameplay::Game::with_graphic_quality(config.graphic_quality);
    engine::run(config, game)?;
    Ok(())
}

/// Automated GPU work must be an explicit human opt-in; normal play is unaffected.
fn requires_gpu_opt_in(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("--scene") => args.iter().any(|arg| arg == "--capture"),
        Some(flag) => {
            flag.starts_with("--screenshot")
                || matches!(
                    flag,
                    "--bench-gpu"
                        | "--bench-playable"
                        | "--gpu-smoke"
                        | "--compare-viewpoints"
                        | "--replay"
                )
        }
        None => false,
    }
}

fn main() -> Result<()> {
    env_logger::init();

    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let allow_gpu = args.iter().any(|arg| arg == "--allow-gpu");
    args.retain(|arg| arg != "--allow-gpu");
    anyhow::ensure!(
        !requires_gpu_opt_in(&args) || allow_gpu,
        "Automated GPU rendering requires --allow-gpu. Use --headless or --scene <name> --headless for CPU-only verification."
    );
    match args.as_slice() {
        [] => play(None),
        [flag] if flag == "--expanded-weapons" => play(None),
        [flag, name] if flag == "--quality" => play(Some(parse_quality(name))),
        [flag] if flag == "--verify-combat" => validation::combat_validation::write_report(),
        [flag] if flag == "--verify-map" => validation::map_validation::write_report(),
        [flag] if flag == "--verify-mission" => validation::mission_validation::write_report(),
        [flag] if flag == "--verify-source" => validation::source_alignment::write_report(),
        [flag] if flag == "--verify-visuals" => validation::visual_validation::write_report(),
        [flag] if flag == "--bench-playable" => validation::harness::benchmark_playable(120),
        [flag, frames] if flag == "--bench-playable" => validation::harness::benchmark_playable(
            frames
                .parse()
                .expect("Invalid playable benchmark frame count"),
        ),
        [flag] if flag == "--bench-gpu" => validation::harness::benchmark_gpu(4),
        [flag, frames] if flag == "--bench-gpu" => validation::harness::benchmark_gpu(
            frames.parse().expect("Invalid GPU benchmark frame count"),
        ),
        [flag] if flag == "--gpu-smoke" => {
            println!(
                "{}",
                engine::render::gpu_smoke::run().map_err(anyhow::Error::msg)?
            );
            Ok(())
        }
        [flag] if flag == "--headless" => validation::harness::run(600),
        [flag, frames] if flag == "--headless" => {
            validation::harness::run(frames.parse().expect("Invalid frame count"))
        }
        [flag] if flag == "--screenshot-hound-death" => {
            validation::harness::screenshot_enemy_death()
        }
        [flag] if flag == "--screenshot-enemies" => validation::harness::screenshot_enemy_rigs(),
        [flag] if flag == "--screenshot-light-post-ab" => {
            validation::harness::screenshot_light_post_ab()
        }
        [flag] if flag == "--screenshot-sky-yaw" => {
            validation::harness::screenshot_sky_orientation()
        }
        [flag] if flag == "--screenshot-ui" => validation::harness::screenshot_retained_ui(),
        [flag] if flag == "--screenshot-wet-apron" => validation::harness::screenshot_wet_apron(),
        [flag] if flag == "--screenshot-pac9-ads" => validation::harness::screenshot_pac9_ads(),
        [flag] if flag == "--screenshot-pac9-reload" => {
            validation::harness::screenshot_pac9_reload()
        }
        [flag] if flag == "--screenshot-quality" => validation::harness::screenshot_quality(60),
        [flag, frames] if flag == "--screenshot-quality" => {
            validation::harness::screenshot_quality(
                frames.parse().expect("Invalid quality screenshot frame"),
            )
        }
        [flag] if flag == "--screenshot-native" => validation::harness::screenshot_native(60),
        [flag, frames] if flag == "--screenshot-native" => validation::harness::screenshot_native(
            frames.parse().expect("Invalid native screenshot frame"),
        ),
        [flag] if flag == "--screenshot-native-reference-aspect" => {
            validation::harness::screenshot_native_reference_aspect(60)
        }
        [flag, frames] if flag == "--screenshot-native-reference-aspect" => {
            validation::harness::screenshot_native_reference_aspect(
                frames
                    .parse()
                    .expect("Invalid native reference-aspect screenshot frame"),
            )
        }
        [flag] if flag == "--screenshot-source-boat" => {
            validation::harness::screenshot_source_boat()
        }
        [flag] if flag == "--compare-viewpoints" => validation::harness::compare_viewpoints(None),
        [flag, directory] if flag == "--compare-viewpoints" => {
            validation::harness::compare_viewpoints(Some(Path::new(directory)))
        }
        [flag] if flag == "--screenshot" => validation::harness::screenshot(60),
        [flag, frames] if flag == "--screenshot" => {
            validation::harness::screenshot(frames.parse().expect("Invalid screenshot frame"))
        }
        [flag, path] if flag == "--replay" => validation::harness::replay(Path::new(path)),
        _ => panic!("Invalid arguments."),
    }
}

#[cfg(test)]
mod cli_safety_tests {
    use super::requires_gpu_opt_in;
    #[test]
    fn automated_gpu_commands_require_opt_in() {
        for args in [
            &["--scene", "render", "--capture", "60"][..],
            &["--screenshot-quality"][..],
            &["--screenshot-native-reference-aspect", "180"][..],
            &["--gpu-smoke"][..],
            &["--bench-gpu"][..],
            &["--bench-playable"][..],
            &["--compare-viewpoints"][..],
            &["--replay", "fixture.ron"][..],
        ] {
            assert!(requires_gpu_opt_in(
                &args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()
            ));
        }
        for args in [
            &[][..],
            &["--scene", "props"][..],
            &["--scene", "render", "--quality", "ultra", "--headless"][..],
            &["--headless", "60"][..],
            &["--verify-visuals"][..],
            &["--list-scenes"][..],
        ] {
            assert!(!requires_gpu_opt_in(
                &args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()
            ));
        }
    }
}
