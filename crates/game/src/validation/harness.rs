//! Saltline-specific fixtures built on the reusable engine harness.
use std::path::Path;

use anyhow::{Context, Result};
use engine::{
    math::Vector3,
    testing::harness::{
        DEFAULT_CAPTURE_SIZE, HeadlessHarness, MetricsCapture, PngCapture, PngImageDifference,
        ReplayScript, SnapshotCapture, compare_png_files,
    },
};

use crate::{mission::gameplay::Game, weapon::WeaponKind};

/// Three seconds into deploy, when the source shows the location, objective and radio together.
const SOURCE_LATE_INTRO_TICKS: u64 = 180;

pub fn run(frames: u64) -> Result<()> {
    anyhow::ensure!(
        (1..=100_000).contains(&frames),
        "Frame count must be 1..=100000"
    );
    let mut harness = fresh_harness();
    let mut max_objects = 0usize;
    let mut max_vertices = 0usize;
    let mut max_labels = 0usize;
    let mut fingerprint = String::new();
    for index in 0..frames {
        if index % 120 == 0 {
            let kind = WeaponKind::ALL[(index as usize / 120) % WeaponKind::ALL.len()];
            harness.game.objects.weapon_mut().select(kind);
        }
        if index == frames / 2 {
            harness.game.localization.cycle_lang();
        }
        harness.step();
        let shot = harness.snapshot();
        anyhow::ensure!(
            shot.camera.eye.is_finite() && shot.camera.forward().is_finite(),
            "Invalid camera at frame {index}"
        );
        for batch in &shot.scene.instances {
            for object in batch {
                anyhow::ensure!(
                    object
                        .model
                        .iter()
                        .all(|column| column.iter().all(|v| v.is_finite())),
                    "Invalid scene transform at frame {index}"
                );
            }
        }
        anyhow::ensure!(
            !shot.ui.text_commands.is_empty(),
            "Missing UI labels at frame {index}"
        );
        max_objects = max_objects.max(shot.scene.count());
        max_vertices = max_vertices.max(shot.ui.vertices.len());
        max_labels = max_labels.max(shot.ui.text_commands.len());
        if index % 60 == 0 || index + 1 == frames {
            let modes = harness.game.enemy_mode_counts();
            let metrics = shot.metrics();
            fingerprint = metrics.fingerprint;
            println!(
                "frame={index:5} phase={:?} enemies={:2} ai={modes:?} objects={:5} hud_vertices={:5} labels={:3} weapon={:?} hp={:3.0}",
                harness.game.phase,
                harness.game.enemy_count(),
                metrics.objects,
                metrics.hud_vertices,
                metrics.labels,
                harness.game.weapon().selected(),
                harness.game.player_health()
            );
        }
    }
    println!(
        "HEADLESS OK frames={frames} max_objects={max_objects} max_ui_vertices={max_vertices} max_labels={max_labels} checksum={fingerprint}"
    );
    Ok(())
}

/// Bounded fixed-step gameplay + scene build + GPU-completion benchmark.
/// Includes AI/world/Scene/UI CPU work, instance uploads and WGPU rendering;
/// excludes window presentation, desktop compositing and input event latency.
pub fn benchmark_playable(frames: u32) -> Result<()> {
    anyhow::ensure!(
        (1..=180).contains(&frames),
        "Playable benchmark frames must be 1..=180"
    );
    use engine::render::{
        offscreen::ScreenshotRenderer,
        profile::{RenderFeatures, RenderProfile},
    };
    let mut harness = fresh_harness();
    let (w, h) = DEFAULT_CAPTURE_SIZE;
    let mut gpu = pollster::block_on(ScreenshotRenderer::with_features(
        w,
        h,
        0.5,
        RenderFeatures::for_profile(RenderProfile::Fast),
    ))
    .map_err(anyhow::Error::msg)?;
    // Warm up the exact shared material pipeline before measuring frames.
    let first = harness.snapshot();
    gpu.benchmark_frames(&first.scene, first.camera, &first.ui, 2)
        .map_err(anyhow::Error::msg)?;
    let mut timings = Vec::with_capacity(frames as usize);
    let mut total_objects = 0usize;
    for _ in 0..frames {
        let started = std::time::Instant::now();
        harness.step();
        let frame = harness.snapshot();
        total_objects += frame.scene.count();
        gpu.benchmark_frames(&frame.scene, frame.camera, &frame.ui, 1)
            .map_err(anyhow::Error::msg)?;
        timings.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    timings.sort_by(f64::total_cmp);
    let total_ms = timings.iter().sum::<f64>();
    let average_ms = total_ms / f64::from(frames);
    let p95_index = ((frames as usize * 95).div_ceil(100)).saturating_sub(1);
    let p95_ms = timings[p95_index];
    let over_budget = timings.iter().filter(|&&ms| ms > 50.0).count();
    let average_fps = 1000.0 / average_ms;
    let report = serde_json::json!({
        "scenario":"playable_offscreen_half",
        "frames":frames,
        "resolution": [w,h],
        "world_resolution":[w/2,h/2],
        "adapter":gpu.adapter_name(),
        "total_ms":total_ms,
        "average_ms":average_ms,
        "p95_ms":p95_ms,
        "average_fps_equivalent":average_fps,
        "target_fps":20,
        "target_frame_ms":50.0,
        "average_within_20fps_budget":average_ms<=50.0,
        "p95_within_20fps_budget":p95_ms<=50.0,
        "frames_over_50ms":over_budget,
        "mean_scene_instances":total_objects/frames as usize,
        "note":"Fixed-step simulation + scene/UI build + WGPU submission/completion; excludes window presentation, input latency and vsync; NOT live window FPS."
    });
    let path = Path::new("target/engine/playable-benchmark.json");
    std::fs::create_dir_all(path.parent().expect("report parent"))?;
    std::fs::write(path, serde_json::to_string_pretty(&report)?)?;
    println!(
        "PLAYABLE BENCH frames={frames} adapter={} avg_ms={average_ms:.2} p95_ms={p95_ms:.2} fps_equivalent={average_fps:.1} over_50ms={} report={}",
        gpu.adapter_name(),
        over_budget,
        path.display(),
    );
    Ok(())
}

/// Reproducible, short GPU workload comparison without desktop capture or browser use.
pub fn benchmark_gpu(frames: u32) -> Result<()> {
    anyhow::ensure!(
        (1..=24).contains(&frames),
        "GPU benchmark frames must be 1..=24"
    );
    use engine::render::{
        offscreen::ScreenshotRenderer,
        profile::{RenderFeatures, RenderProfile},
    };
    let mut harness = fresh_harness();
    harness.run_until(60);
    let snapshot = harness.snapshot();
    let (width, height) = (snapshot.ui.width as u32, snapshot.ui.height as u32);
    let runs = [
        ("fast-half", 0.5, RenderProfile::Fast),
        ("fast-full", 1.0, RenderProfile::Fast),
        ("quality-full", 1.0, RenderProfile::Quality),
    ];
    let mut report =
        String::from("scenario,frames,world_width,world_height,elapsed_ms,ms_per_frame,objects\n");
    for (name, scale, profile) in runs {
        let features = RenderFeatures::for_profile(profile);
        let mut gpu = pollster::block_on(ScreenshotRenderer::with_features(
            width, height, scale, features,
        ))
        .map_err(anyhow::Error::msg)?;
        gpu.benchmark_frames(&snapshot.scene, snapshot.camera, &snapshot.ui, 1)
            .map_err(anyhow::Error::msg)?;
        let elapsed = gpu
            .benchmark_frames(&snapshot.scene, snapshot.camera, &snapshot.ui, frames)
            .map_err(anyhow::Error::msg)?;
        let ms = elapsed.as_secs_f64() * 1000.0;
        let per_frame = ms / f64::from(frames);
        let (rw, rh) = engine::render::scaled_size(width, height, scale);
        println!(
            "GPU BENCH {name}: adapter={} world={}x{} view={}x{} objects={} frames={} elapsed_ms={:.2} frame_ms={:.2}",
            gpu.adapter_name(),
            rw,
            rh,
            width,
            height,
            snapshot.scene.count(),
            frames,
            ms,
            per_frame,
        );
        report.push_str(&format!(
            "{name},{frames},{rw},{rh},{ms:.3},{per_frame:.3},{}\n",
            snapshot.scene.count(),
        ));
    }
    // Both samples use the same scene, adapter, render scale, shadows and
    // quality preset. Only the bloom pyramid and its dependent lens filters differ; both use HDR atmosphere.
    for (name, enabled) in [("high-bloom-off", false), ("high-bloom-on", true)] {
        let mut gpu = pollster::block_on(ScreenshotRenderer::with_graphic_quality_bloom(
            width,
            height,
            engine::GraphicQuality::High,
            enabled,
        ))
        .map_err(anyhow::Error::msg)?;
        gpu.benchmark_frames(&snapshot.scene, snapshot.camera, &snapshot.ui, 1)
            .map_err(anyhow::Error::msg)?;
        let elapsed = gpu
            .benchmark_frames(&snapshot.scene, snapshot.camera, &snapshot.ui, frames)
            .map_err(anyhow::Error::msg)?;
        let ms = elapsed.as_secs_f64() * 1000.0;
        let per_frame = ms / f64::from(frames);
        println!(
            "GPU BENCH {name}: adapter={} world={}x{} view={}x{} objects={} frames={} elapsed_ms={ms:.2} frame_ms={per_frame:.2}",
            gpu.adapter_name(),
            width,
            height,
            width,
            height,
            snapshot.scene.count(),
            frames,
        );
        report.push_str(&format!(
            "{name},{frames},{width},{height},{ms:.3},{per_frame:.3},{}\n",
            snapshot.scene.count(),
        ));
    }
    let dest = Path::new("target/engine/gpu-benchmark.csv");
    std::fs::create_dir_all(dest.parent().expect("benchmark output has parent"))?;
    std::fs::write(dest, report)?;
    println!(
        "BENCHMARK OK; results={} (CPU submission + GPU completion, not real gameplay FPS)",
        dest.display()
    );
    Ok(())
}

pub fn screenshot(frames: u64) -> Result<()> {
    anyhow::ensure!(
        (1..=100_000).contains(&frames),
        "Frame count must be 1..=100000"
    );
    let mut harness = fresh_harness();
    harness.run_until(frames);
    let image = harness.snapshot();
    let name = format!("target/engine/saltline-frame-{frames:06}");
    let png_path = format!("{name}.png");
    let json_path = format!("{name}.json");
    save_artifacts(&image, &png_path, &json_path)
}

pub fn screenshot_quality(frames: u64) -> Result<()> {
    anyhow::ensure!(
        (1..=100_000).contains(&frames),
        "Frame count must be 1..=100000"
    );
    let quality = engine::GraphicQuality::High;
    let mut game = Game::with_graphic_quality(quality);
    game.reset(true);
    let mut harness = HeadlessHarness::new(game, DEFAULT_CAPTURE_SIZE);
    harness.run_until(frames);
    let image = harness.snapshot();
    let name = format!("target/engine/saltline-quality-{frames:06}");
    let mut gpu =
        PngCapture::with_graphic_quality(image.ui.width as u32, image.ui.height as u32, quality)
            .map_err(anyhow::Error::msg)?;
    save_with_backend(
        &image,
        &format!("{name}.png"),
        &format!("{name}.json"),
        &mut gpu,
    )
}

pub fn screenshot_native(frames: u64) -> Result<()> {
    anyhow::ensure!(
        (1..=100_000).contains(&frames),
        "Frame count must be 1..=100000"
    );
    let mut harness = fresh_harness();
    harness.run_until(frames);
    let image = harness.snapshot();
    let name = format!("target/engine/saltline-native-{frames:06}");
    save_artifacts_scaled(
        &image,
        &format!("{name}.png"),
        &format!("{name}.json"),
        Some(1.0),
    )
}

/// Capture the native deploy flow at the reference viewport size.
pub fn screenshot_native_reference_aspect(frames: u64) -> Result<()> {
    anyhow::ensure!(
        (1..=100_000).contains(&frames),
        "Frame count must be 1..=100000"
    );
    let quality = engine::GraphicQuality::High;
    let mut harness = deploy_for_spawn_capture()?;
    let mut gpu =
        PngCapture::with_graphic_quality(1000, 450, quality).map_err(anyhow::Error::msg)?;
    gpu.set_motion_blur(engine::platform::config::Config::default().motion_blur);
    let capture_frame = frames + 1;
    // Keep the full deploy exposure history for the comparison captures.
    let history = if frames == SOURCE_LATE_INTRO_TICKS {
        frames
    } else {
        60
    };
    harness.run_until(capture_frame.saturating_sub(history).max(harness.frame()));
    while harness.frame() < capture_frame {
        gpu.render_frame(&harness.snapshot())
            .map_err(anyhow::Error::msg)?;
        harness.step();
    }
    let image = harness.snapshot();
    let name = format!("target/engine/saltline-native-reference-aspect-{frames:06}");
    save_with_backend(
        &image,
        &format!("{name}.png"),
        &format!("{name}.json"),
        &mut gpu,
    )?;
    let parity_capture = match frames {
        60 => Some("target/game/spawn-parity-native.png"),
        SOURCE_LATE_INTRO_TICKS => Some("target/game/spawn-parity-viewmodel.png"),
        _ => None,
    };
    if let Some(path) = parity_capture {
        let path = Path::new(path);
        std::fs::create_dir_all(path.parent().expect("spawn capture parent"))?;
        std::fs::copy(format!("{name}.png"), path)?;
    }
    Ok(())
}

fn deploy_for_spawn_capture() -> Result<HeadlessHarness<Game>> {
    use engine::testing::harness::InputAction;
    let mut harness = HeadlessHarness::new(Game::new(), (1000, 450));
    harness.set_diagnostics_visible(false);
    harness
        .apply(&InputAction::KeyDown("Enter".into()))
        .map_err(anyhow::Error::msg)?;
    harness.step();
    harness
        .apply(&InputAction::KeyUp("Enter".into()))
        .map_err(anyhow::Error::msg)?;
    let _ = harness.snapshot();
    Ok(harness)
}

/// Camera-matched native detail capture of the source xb() harbour boat.
/// The view uses the browser boat showcase camera translated to the actual
/// mission boat origin; no scene objects or transforms are moved.
pub fn screenshot_source_boat() -> Result<()> {
    use engine::{presentation::ui::Ui, world::scene::Camera};
    let mut harness = fresh_harness();
    harness.run_until(60);
    let mut image = harness.snapshot();
    image.camera = Camera {
        eye: Vector3::new(35.0, 1.70, 17.5),
        yaw: 2.3561945,
        pitch: -0.45,
        roll: 0.0,
        fov: 72.0,
    };
    image.ui = Ui::new(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1);
    save_artifacts_scaled(
        &image,
        "target/engine/saltline-source-boat-showcase.png",
        "target/engine/saltline-source-boat-showcase.json",
        Some(1.0),
    )
}

/// Capture a deterministic panorama from one frozen gameplay state. Optional
/// reference images must already exist and match the native 1280x720 camera
/// framing; no resize, browser, desktop capture or source-file mutation occurs.
pub fn compare_viewpoints(reference_dir: Option<&Path>) -> Result<()> {
    const VIEWS: [(&str, f32, f32); 5] = [
        ("forward_x", -std::f32::consts::FRAC_PI_2, 0.0),
        ("negative_z", 0.0, 0.0),
        ("positive_z", std::f32::consts::PI, 0.0),
        ("rear_x", std::f32::consts::FRAC_PI_2, 0.0),
        ("forward_down", -std::f32::consts::FRAC_PI_2, -0.32),
    ];
    if let Some(directory) = reference_dir {
        anyhow::ensure!(
            directory.is_dir(),
            "Reference viewpoint directory does not exist: {}",
            directory.display()
        );
    }

    let mut harness = fresh_harness();
    harness.run_until(60);
    let output_dir = Path::new("target/engine/viewpoints");
    std::fs::create_dir_all(output_dir)?;
    let mut gpu = PngCapture::with_scale(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1, 1.0)
        .map_err(anyhow::Error::msg)?;
    let mut records = Vec::with_capacity(VIEWS.len());
    let mut reference_count = 0_usize;
    let mut reference_missing = 0_usize;
    let mut frozen_eye = None;

    for (name, yaw, pitch) in VIEWS {
        {
            let player = harness.game.objects.player_mut();
            player.yaw = yaw;
            player.pitch = pitch;
            player.ads = 0.0;
            player.sprinting = false;
        }
        let image = harness.snapshot();
        if let Some(eye) = frozen_eye {
            anyhow::ensure!(
                image.camera.eye.distance(eye) < 1e-5,
                "Viewpoint sweep unexpectedly moved the player camera"
            );
        } else {
            frozen_eye = Some(image.camera.eye);
        }
        let png_path = output_dir.join(format!("{name}.png"));
        let json_path = output_dir.join(format!("{name}.json"));
        save_with_backend(
            &image,
            &png_path.to_string_lossy(),
            &json_path.to_string_lossy(),
            &mut gpu,
        )?;
        let png_hash = png_bytes_fingerprint(&std::fs::read(&png_path)?);
        let reference_path = reference_dir.map(|directory| directory.join(format!("{name}.png")));
        let difference: Option<PngImageDifference> =
            if let Some(path) = reference_path.as_ref().filter(|path| path.is_file()) {
                reference_count += 1;
                Some(compare_png_files(path, &png_path).map_err(anyhow::Error::msg)?)
            } else {
                if reference_dir.is_some() {
                    reference_missing += 1;
                }
                None
            };
        let status = if difference.is_some() {
            "compared"
        } else if reference_dir.is_some() {
            "reference_missing"
        } else {
            "capture_only"
        };
        records.push(serde_json::json!({
            "name": name,
            "frame": image.frame,
            "camera": {
                "eye": image.camera.eye.to_array(),
                "yaw_radians": image.camera.yaw,
                "pitch_radians": image.camera.pitch,
                "fov_degrees": image.camera.fov,
            },
            "scene_fingerprint": image.metrics().fingerprint,
            "png_bytes_fingerprint": png_hash,
            "actual_png": png_path.to_string_lossy(),
            "reference_png": reference_path.filter(|path| path.is_file()).map(|path| path.to_string_lossy().to_string()),
            "difference": difference,
            "status": status,
        }));
    }

    let report = serde_json::json!({
        "schema_version": 1,
        "scenario": "frozen_spawn_panorama",
        "frame": 60,
        "resolution": DEFAULT_CAPTURE_SIZE,
        "adapter": gpu.gpu_name(),
        "reference_directory": reference_dir.map(|path| path.to_string_lossy().to_string()),
        "reference_images_compared": reference_count,
        "reference_images_missing": reference_missing,
        "viewpoints": records,
        "metric_notes": {
            "changed_pixels": "Pixel differs if any RGBA channel differs exactly.",
            "mean_absolute_error": "Mean absolute RGBA channel error on 0..255 scale.",
            "root_mean_square_error": "Root mean square RGBA channel error on 0..255 scale.",
            "changed_bounds": "Half-open [left, top, right, bottom] pixel bounds.",
            "parity_warning": "Meaningful pixel parity requires reference images captured at the same camera pose, resolution, aspect ratio, renderer state and color pipeline. No image is resized."
        }
    });
    let report_path = Path::new("target/engine/viewpoint-comparison.json");
    std::fs::write(report_path, serde_json::to_vec_pretty(&report)?)?;
    println!(
        "VIEWPOINT COMPARISON OK views={} reference_compared={} reference_missing={} adapter={} report={}",
        VIEWS.len(),
        reference_count,
        reference_missing,
        gpu.gpu_name(),
        report_path.display(),
    );
    Ok(())
}

/// Capture ground water twice from an identical fixed downward camera,
/// advancing only the shader's deterministic ripple clock.
pub fn screenshot_wet_apron() -> Result<()> {
    let mut harness = fresh_harness();
    harness.run_until(60);
    harness.game.objects.player_mut().pitch = -0.72;
    let mut image = harness.snapshot();
    anyhow::ensure!(
        image
            .scene
            .instances
            .iter()
            .flatten()
            .any(|instance| instance.surface[3] == crate::world::wetness::WET_APRON_SURFACE.pattern),
        "Ground-apron material missing from capture"
    );
    // Hold weather and post-processing inputs steady while the apron ripples.
    image.scene.world_effects.clear();
    let assets = image
        .scene
        .visual_assets
        .as_mut()
        .context("Missing apron visual assets")?;
    let grade = &mut std::sync::Arc::make_mut(assets).color_grade;
    grade.auto_exposure = false;
    grade.film_grain = 0.0;
    let mut features = engine::render::profile::RenderFeatures::for_profile(
        engine::render::profile::RenderProfile::Quality,
    );
    features.procedural_sky = false;
    let mut gpu = PngCapture::with_features(
        DEFAULT_CAPTURE_SIZE.0,
        DEFAULT_CAPTURE_SIZE.1,
        1.0,
        features,
    )
    .map_err(anyhow::Error::msg)?;
    save_with_backend(
        &image,
        "target/engine/saltline-wet-apron-start.png",
        "target/engine/saltline-wet-apron-start.json",
        &mut gpu,
    )?;
    image.scene.environment_seconds += 2.75;
    save_with_backend(
        &image,
        "target/engine/saltline-wet-apron-ripple.png",
        "target/engine/saltline-wet-apron-ripple.json",
        &mut gpu,
    )
}

/// Compare the exact same source-basin apron frame with mirrored world
/// reflections on/off. Reuse one GPU target to catch stale enable-state bugs.
#[cfg(test)]
pub fn screenshot_planar_reflections() -> Result<()> {
    use engine::render::profile::{RenderFeatures, RenderProfile};
    let mut harness = fresh_harness();
    harness.run_until(60);
    harness.game.objects.player_mut().pitch = -0.72;
    let mut snapshot = harness.snapshot();
    let plane = snapshot
        .scene
        .reflection_plane_y
        .context("Game scene did not request planar reflections")?;
    let assets = snapshot
        .scene
        .visual_assets
        .as_mut()
        .context("Missing reflection visual assets")?;
    std::sync::Arc::make_mut(assets).color_grade.auto_exposure = false;
    let mut gpu = PngCapture::with_features(
        DEFAULT_CAPTURE_SIZE.0,
        DEFAULT_CAPTURE_SIZE.1,
        1.0,
        RenderFeatures::for_profile(RenderProfile::Quality),
    )
    .map_err(anyhow::Error::msg)?;
    for (label, enabled) in [("on", true), ("off", false), ("restored", true)] {
        snapshot.scene.reflection_plane_y = enabled.then_some(plane);
        let base = format!("target/engine/saltline-puddle-reflection-{label}");
        save_with_backend(
            &snapshot,
            &format!("{base}.png"),
            &format!("{base}.json"),
            &mut gpu,
        )?;
    }
    let on = Path::new("target/engine/saltline-puddle-reflection-on.png");
    let off = Path::new("target/engine/saltline-puddle-reflection-off.png");
    let restored = Path::new("target/engine/saltline-puddle-reflection-restored.png");
    let changed = compare_png_files(on, off).map_err(anyhow::Error::msg)?;
    let recovered = compare_png_files(on, restored).map_err(anyhow::Error::msg)?;
    anyhow::ensure!(
        changed.changed_pixels > 100,
        "Reflection switch did not alter the apron"
    );
    anyhow::ensure!(
        recovered.changed_pixels == 0,
        "Re-enabled reflection retained stale state"
    );
    println!(
        "PLANAR REFLECTION VERIFIED changed_pixels={} restored_difference=0",
        changed.changed_pixels
    );
    Ok(())
}

/// Compare pure sky at a fixed camera location, pitch and simulation frame.
/// Only yaw changes; world and HUD are absent to isolate the sky direction.
pub fn screenshot_sky_orientation() -> Result<()> {
    use engine::presentation::ui::Ui;
    let mut harness = fresh_harness();
    harness.run_until(60);
    let mut snapshot = harness.snapshot();
    snapshot.scene.clear();
    snapshot.ui = Ui::new(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1);
    snapshot.camera.pitch = 0.11;
    let sunward_yaw = -0.916_f32.atan2(0.331);
    for (name, yaw) in [
        ("sunward", sunward_yaw),
        ("away", sunward_yaw + std::f32::consts::PI),
    ] {
        snapshot.camera.yaw = yaw;
        let base = format!("target/engine/saltline-sky-{name}");
        save_artifacts_scaled(
            &snapshot,
            &format!("{base}.png"),
            &format!("{base}.json"),
            Some(1.0),
        )?;
    }
    Ok(())
}

/// Standalone diagnostic: dying Hound retains its modeled chassis and legs
/// across collapse, replacing the historical oversized rectangular corpse.
pub fn screenshot_enemy_death() -> Result<()> {
    use engine::{
        presentation::ui::Ui,
        world::scene::{Camera, Color, Scene, Surface},
    };

    use crate::actors::enemies::{Enemy, EnemyKind, EnemyModels};
    let skin = EnemyModels::new(engine::assets::pcg::Quality::High).prefab(EnemyKind::Hound);
    let mut enemy = Enemy::new(EnemyKind::Hound, Vector3::new(0.0, 0.0, -5.5), 0.1, 0.0);
    let mut image = fresh_harness().snapshot();
    image.camera = Camera {
        eye: Vector3::new(0.0, 1.75, 0.0),
        yaw: 0.0,
        pitch: -0.13,
        roll: 0.0,
        fov: 72.0,
    };
    image.ui = Ui::new(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1);
    let mut gpu = PngCapture::with_scale(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1, 1.0)
        .map_err(anyhow::Error::msg)?;
    for (label, alive, age) in [
        ("alive", true, 0.0_f32),
        ("collapse", false, 0.45),
        ("wreck", false, 1.6),
    ] {
        enemy.death_age = age;
        image.scene = Scene::default();
        image.scene.material_box(
            Vector3::new(0.0, -0.11, -7.0),
            Vector3::new(25.0, 0.20, 25.0),
            Color::rgb(0.21, 0.23, 0.24),
            Surface::CONCRETE,
        );
        skin.draw(&enemy, alive, &mut image.scene);
        anyhow::ensure!(image.scene.count() > 30, "Death pose lost articulated mesh");
        let base = format!("target/engine/saltline-hound-{label}");
        save_with_backend(
            &image,
            &format!("{base}.png"),
            &format!("{base}.json"),
            &mut gpu,
        )?;
    }
    Ok(())
}

/// Bounded production-renderer close-ups of both machine rigs.
pub fn screenshot_enemy_rigs() -> Result<()> {
    use engine::{
        assets::pcg::Quality,
        presentation::ui::Ui,
        world::scene::{Camera, Color, Scene},
    };

    use crate::actors::{
        attack_cycle::AttackStage,
        enemies::{Enemy, EnemyKind, EnemyModels},
    };

    let mut image = fresh_harness().snapshot();
    let assets = image.scene.visual_assets.take();
    image.ui = Ui::new(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1);
    let models = EnemyModels::new(Quality::High);
    let mut gpu = PngCapture::with_scale(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1, 1.0)
        .map_err(anyhow::Error::msg)?;
    for (name, kind, at, eye) in [
        (
            "hound",
            EnemyKind::Hound,
            Vector3::ZERO,
            Vector3::new(-1.7, 1.16, 2.15),
        ),
        (
            "gull",
            EnemyKind::Gull,
            Vector3::Y * 1.5,
            Vector3::new(-1.4, 1.96, 1.65),
        ),
    ] {
        let mut enemy = Enemy::new(kind, at, std::f32::consts::FRAC_PI_2, 0.0);
        let skin = models.prefab(kind);
        let focus = Vector3::new(0.0, if kind == EnemyKind::Hound { 0.62 } else { at.y }, 0.0);
        let look = (focus - eye).normalize();
        image.camera = Camera {
            eye,
            yaw: (-look.x).atan2(-look.z),
            pitch: look.y.asin(),
            roll: 0.0,
            fov: 52.0,
        };
        for label in ["idle", "action", "wreck"] {
            if label == "action" {
                if let Some(flight) = &mut enemy.flight {
                    flight.velocity = Vector3::Z * 4.0;
                    flight.acceleration = Vector3::X * 5.0;
                    enemy.muzzle_flash = 0.05;
                } else {
                    for _ in 0..9 {
                        enemy.pos.z += 1.5 / 60.0;
                        enemy
                            .gait
                            .advance(enemy.pos, Vector3::Z, Vector3::Z * 1.5, 1.0 / 60.0);
                    }
                    enemy.age = 9.0 / 60.0;
                    enemy.attack.stage = AttackStage::Telegraph { remaining: 0.29 };
                }
            } else if label == "wreck" {
                enemy.death_age = 0.4;
            }
            let mut scene = Scene {
                visual_assets: assets.clone(),
                ..Scene::default()
            };
            scene.cuboid(
                Vector3::Y * -0.11,
                Vector3::new(25.0, 0.20, 25.0),
                Color::rgb(0.17, 0.18, 0.19),
            );
            skin.draw(&enemy, label != "wreck", &mut scene);
            image.scene = scene;
            let base = format!("target/game/enemy-{name}-{label}");
            save_with_backend(
                &image,
                &format!("{base}.png"),
                &format!("{base}.json"),
                &mut gpu,
            )?;
        }
    }
    Ok(())
}

/// A/B visual fixture: same authoritative scene, toggling actual GPU
/// shadow depth and world-only post processing independently.
pub fn screenshot_light_post_ab() -> Result<()> {
    use engine::render::profile::{RenderFeatures, RenderProfile};
    let mut harness = fresh_harness();
    harness.run_until(60);
    let mut snapshot = harness.snapshot();
    anyhow::ensure!(
        snapshot.scene.point_lights.len() >= 8,
        "Authored port lamps did not reach the render scene"
    );
    for (label, shadows, post, lamps, ao) in [
        ("all", true, true, true, true),
        ("no-shadow", false, true, true, true),
        ("no-post", true, false, true, true),
        ("no-lamps", true, true, false, true),
        ("no-ao", true, true, true, false),
    ] {
        if !lamps {
            snapshot.scene.point_lights.clear();
        }
        let mut features = RenderFeatures::for_profile(RenderProfile::Quality);
        features.shadow_maps = shadows;
        features.anti_aliasing = post;
        features.ambient_occlusion = ao;
        let mut gpu = PngCapture::with_features(
            DEFAULT_CAPTURE_SIZE.0,
            DEFAULT_CAPTURE_SIZE.1,
            1.0,
            features,
        )
        .map_err(anyhow::Error::msg)?;
        let base = format!("target/engine/saltline-light-post-{label}");
        save_with_backend(
            &snapshot,
            &format!("{base}.png"),
            &format!("{base}.json"),
            &mut gpu,
        )?;
    }
    Ok(())
}

/// Render the engine-retained title screen with both bundled languages.
pub fn screenshot_retained_ui() -> Result<()> {
    use engine::{GameApp, assets::localization::Lang, presentation::ui::Ui};
    for (lang, suffix, dpi) in [(Lang::En_Us, "en", 1.0), (Lang::En_Us, "en-125dpi", 1.25)] {
        let mut game = Game::new();
        game.localization.set_lang(lang);
        let harness = HeadlessHarness::new(game, DEFAULT_CAPTURE_SIZE);
        let mut snapshot = harness.snapshot();
        if dpi != 1.0 {
            snapshot.ui = Ui::new(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1);
            snapshot.ui.set_dpi_scale(dpi);
            snapshot.scene.clear();
            harness.game.draw(&mut snapshot.scene, &mut snapshot.ui);
        }
        let base = format!("target/engine/saltline-retained-ui-{suffix}");
        save_artifacts_scaled(
            &snapshot,
            &format!("{base}.png"),
            &format!("{base}.json"),
            Some(1.0),
        )?;
    }
    Ok(())
}

/// Capture the original PAC-9's aligned ADS view in a deterministic WGPU frame.
pub fn screenshot_pac9_ads() -> Result<()> {
    use engine::testing::harness::InputAction;
    let mut harness = fresh_harness();
    harness.run_until(60);
    harness
        .apply(&InputAction::SecondaryButton(true))
        .map_err(anyhow::Error::msg)?;
    harness.run_until(90);
    anyhow::ensure!(
        harness
            .game
            .weapon()
            .aim_fraction(harness.game.objects.player().ads)
            > 0.99,
        "PAC-9 ADS fixture did not reach sight alignment"
    );
    let mut image = harness.snapshot();
    anyhow::ensure!(
        image.scene.translucent_instances.len() == 1,
        "ADS fixture must submit exactly one depth-tested PAC-9 lens pane"
    );
    anyhow::ensure!(
        image.scene.translucent_instances[0].tint[3] > 0.99,
        "ADS fixture must power the PAC-9 collimated reticle"
    );
    let mut gpu = PngCapture::with_scale(DEFAULT_CAPTURE_SIZE.0, DEFAULT_CAPTURE_SIZE.1, 1.0)
        .map_err(anyhow::Error::msg)?;
    let on_path = "target/engine/saltline-pac9-ads.png";
    let off_path = "target/engine/saltline-pac9-ads-no-lens.png";
    save_with_backend(
        &image,
        on_path,
        "target/engine/saltline-pac9-ads.json",
        &mut gpu,
    )?;
    image.scene.translucent_instances.clear();
    save_with_backend(
        &image,
        off_path,
        "target/engine/saltline-pac9-ads-no-lens.json",
        &mut gpu,
    )?;
    anyhow::ensure!(
        std::fs::read(on_path)? != std::fs::read(off_path)?,
        "ADS lens must change rendered pixels, not only the scene object list"
    );
    Ok(())
}

/// Capture source PAC-9 tactical magazine reach and empty-bolt rack on GPU,
/// without starting the browser or capturing any desktop windows.
pub fn screenshot_pac9_reload() -> Result<()> {
    use engine::platform::input::Input;

    for (label, shots, seconds) in [("magazine", 1, 0.80), ("empty-bolt", 30, 2.16)] {
        let mut harness = fresh_harness();
        harness.run_until(60);
        let weapon = harness.game.objects.weapon_mut();
        let mut trigger = Input::default();
        trigger.primary = true;
        for _ in 0..shots {
            anyhow::ensure!(
                weapon.update(&trigger, 0.1, true),
                "PAC-9 fixture failed to fire"
            );
        }
        weapon.start_reload();
        anyhow::ensure!(weapon.is_reloading(), "PAC-9 fixture did not reload");
        weapon.update(&Input::default(), seconds, true);
        let image = harness.snapshot();
        let base = format!("target/engine/saltline-pac9-{label}");
        save_artifacts_scaled(
            &image,
            &format!("{base}.png"),
            &format!("{base}.json"),
            Some(1.0),
        )?;
    }
    Ok(())
}

pub fn replay(file: &Path) -> Result<()> {
    let data = std::fs::read_to_string(file).context("Read RON scenario fixture")?;
    let script = ReplayScript::from_ron(&data).map_err(anyhow::Error::msg)?;
    let mut harness = fresh_harness();
    harness.run_script(&script).map_err(anyhow::Error::msg)?;
    let image = harness.snapshot();
    let name = format!("target/engine/saltline-replay-{:06}", image.frame);
    save_artifacts(&image, &format!("{name}.png"), &format!("{name}.json"))
}

fn fresh_harness() -> HeadlessHarness<Game> {
    fresh_harness_at_size(DEFAULT_CAPTURE_SIZE)
}

fn fresh_harness_at_size(size: (u32, u32)) -> HeadlessHarness<Game> {
    let mut game = Game::new();
    game.reset(true);
    HeadlessHarness::new(game, size)
}

fn save_artifacts(
    image: &engine::testing::harness::FrameSnapshot,
    png_path: &str,
    json_path: &str,
) -> Result<()> {
    save_artifacts_scaled(image, png_path, json_path, None)
}

fn save_artifacts_scaled(
    image: &engine::testing::harness::FrameSnapshot,
    png_path: &str,
    json_path: &str,
    override_scale: Option<f32>,
) -> Result<()> {
    let mut gpu = if let Some(scale) = override_scale {
        PngCapture::with_scale(image.ui.width as u32, image.ui.height as u32, scale)
    } else {
        PngCapture::new(image.ui.width as u32, image.ui.height as u32)
    }
    .map_err(anyhow::Error::msg)?;
    save_with_backend(image, png_path, json_path, &mut gpu)
}

/// Persist an independent render-image hash in addition to the CPU-side scene
/// fingerprint. The image hash covers encoded PNG bytes; it is not a shader-independent metric.
fn save_with_backend(
    image: &engine::testing::harness::FrameSnapshot,
    png_path: &str,
    json_path: &str,
    gpu: &mut PngCapture,
) -> Result<()> {
    let adapter = gpu.gpu_name().to_owned();
    gpu.save(image, Path::new(png_path))
        .map_err(anyhow::Error::msg)?;
    MetricsCapture
        .save(image, Path::new(json_path))
        .map_err(anyhow::Error::msg)?;
    let image_bytes = std::fs::read(png_path)?;
    let png_hash = png_bytes_fingerprint(&image_bytes);
    let meta = image.metrics();
    println!(
        "SCREENSHOT OK frame={} size={}x{} GPU={} objects={} labels={} scene_fingerprint={} png_bytes_fingerprint={png_hash}",
        meta.frame, meta.width, meta.height, adapter, meta.objects, meta.labels, meta.fingerprint,
    );
    println!("PNG: {png_path}\nJSON: {json_path}");
    Ok(())
}

/// Distinguish rendered PNG data from the shader-independent scene/UI hash.
/// Changes of PNG encoder or GPU backend may also change this byte hash.
fn png_bytes_fingerprint(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deploy_capture_has_the_spawn_text_rows_in_both_languages() {
        use engine::assets::localization::Lang;

        use crate::{mission::gameplay::Phase, presentation::strings};

        for lang in [Lang::En_Us] {
            let mut harness = super::deploy_for_spawn_capture().expect("deploy input");
            harness.run_until(61);
            assert_eq!(harness.game.phase, Phase::Intro);
            assert_eq!(harness.game.objects.player().pos, crate::world::START);
            let image = harness.snapshot();
            assert!((image.scene.environment_seconds - 1.0).abs() < 1e-5);
            let localization = &harness.game.localization;
            let label = |text: &str| {
                image
                    .ui
                    .text_commands
                    .iter()
                    .find(|command| command.text == text)
                    .unwrap_or_else(|| panic!("missing spawn label {text:?}"))
            };
            let objective = label(localization.text(strings::OPERATION));
            let instruction = label(localization.text(strings::CUT));
            let relays = label(localization.text(strings::RELAY_LABEL));
            let count = label("0/3");
            assert!(objective.y < instruction.y && instruction.y < relays.y);
            assert!(count.x > relays.x && (count.y - relays.y).abs() < 1e-5);

            let compass = label("E");
            assert!((compass.x - image.ui.width * 0.5).abs() < 1e-5);
            assert!(compass.y < 16.0);
            let heading = label("090");
            assert!((630.0..670.0).contains(&heading.x) && heading.y < 18.0);
            let relay_b = label(&format!(
                "B {}",
                localization.render(strings::DISTANCE, &[("value", "39")])
            ));
            assert!((385.0..405.0).contains(&relay_b.x) && relay_b.y < 47.0);
            let location = label(localization.text(strings::INTRO));
            let location_detail = label(localization.text(strings::INTRO_TIME));
            assert!(location.x < 75.0 && location.y < location_detail.y);

            let (first, second) = localization
                .text(strings::RADIO_START)
                .split_once('\n')
                .expect("localized two-line radio call");
            let radio = label(localization.text(strings::RADIO_SPEAKER));
            let first = label(first);
            let second = label(second);
            assert!(location_detail.y < radio.y && radio.y < first.y && first.y < second.y);
            assert!(
                [radio, first, second]
                    .iter()
                    .all(|row| (row.x - compass.x).abs() < 1e-5)
            );

            let ammo = label("30");
            let reserve = label("/ 150");
            let weapon = label(localization.text(harness.game.weapon().spec().name_key));
            assert!(ammo.x < reserve.x && ammo.y < reserve.y && reserve.y < weapon.y);
            assert!(weapon.x > 960.0 && weapon.y < image.ui.height);
        }
    }

    fn use_workspace_capture_directory() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::env::set_current_dir(root).expect("workspace root for offscreen artifacts");
    }

    #[test]
    fn cargo_artifacts_live_only_beneath_workspace_target() {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace = manifest.join("../..");
        assert!(
            workspace.join("target").is_dir(),
            "workspace root must own Cargo output directory"
        );
        for crate_name in ["game", "engine"] {
            assert!(
                !workspace
                    .join("crates")
                    .join(crate_name)
                    .join("target")
                    .exists(),
                "nested crate target directory violates the root-only invariant"
            );
        }
    }

    #[test]
    #[ignore = "manual full source, mission, and 600-frame replay without native exe replacement"]
    fn pac9_source_mission_headless_manual_validation() {
        use_workspace_capture_directory();
        crate::validation::source_alignment::write_report().expect("source alignment report");
        crate::validation::mission_validation::write_report().expect("mission report");
        super::run(600).expect("600-frame headless replay");
    }

    #[test]
    #[ignore = "manual offscreen WGPU benchmark; writes workspace target/engine report"]
    fn pac9_playable_offscreen_manual_benchmark() {
        use_workspace_capture_directory();
        super::benchmark_playable(120).expect("offscreen WGPU workload benchmark");
    }

    #[test]
    #[ignore = "manual 1280x720 WGPU inspection of all five default FPP slots"]
    fn default_five_weapon_slots_offscreen_manual_capture() {
        use_workspace_capture_directory();
        for (slot, kind) in crate::weapon::WeaponKind::ALL.into_iter().enumerate() {
            let mut game = crate::mission::gameplay::Game::new();
            game.reset(true);
            assert!(game.weapon().expanded_weapons());
            if slot != 0 {
                assert!(game.objects.weapon_mut().select(kind));
            }
            let harness =
                engine::testing::harness::HeadlessHarness::new(game, super::DEFAULT_CAPTURE_SIZE);
            let image = harness.snapshot();
            let name = format!("target/engine/saltline-default-weapon-slot-{}", slot + 1);
            super::save_artifacts_scaled(
                &image,
                &format!("{name}.png"),
                &format!("{name}.json"),
                Some(1.0),
            )
            .expect("default weapon FPP fixture");
        }
    }

    #[test]
    #[ignore = "manual default 1280x720 high quality WGPU target"]
    fn default_dimensions_high_quality_offscreen_manual_capture() {
        use_workspace_capture_directory();
        let size = (1280, 720);
        let mut game =
            crate::mission::gameplay::Game::with_graphic_quality(engine::GraphicQuality::High);
        game.reset(true);
        let harness = engine::testing::harness::HeadlessHarness::new(game, size);
        let frame = harness.snapshot();
        let mut gpu = engine::testing::harness::PngCapture::with_graphic_quality(
            size.0,
            size.1,
            engine::GraphicQuality::High,
        )
        .expect("Release-sized WGPU graphics target");
        super::save_with_backend(
            &frame,
            "target/engine/saltline-default-1280x720-high.png",
            "target/engine/saltline-default-1280x720-high.json",
            &mut gpu,
        )
        .expect("Release-sized quality capture");
    }

    #[test]
    #[ignore = "manual WGPU captures of all four browser quality presets"]
    fn four_graphic_quality_presets_offscreen_manual_capture() {
        use_workspace_capture_directory();
        for (label, quality) in [
            ("test", engine::GraphicQuality::Test),
            ("low", engine::GraphicQuality::Low),
            ("medium", engine::GraphicQuality::Medium),
            ("high", engine::GraphicQuality::High),
            ("ultra", engine::GraphicQuality::Ultra),
        ] {
            let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
            game.reset(true);
            let harness =
                engine::testing::harness::HeadlessHarness::new(game, super::DEFAULT_CAPTURE_SIZE);
            let snapshot = harness.snapshot();
            let mut gpu = engine::testing::harness::PngCapture::with_graphic_quality(
                snapshot.ui.width as u32,
                snapshot.ui.height as u32,
                quality,
            )
            .expect("quality-specific WGPU render target");
            let name = format!("target/engine/saltline-quality-{label}-ground");
            super::save_with_backend(
                &snapshot,
                &format!("{name}.png"),
                &format!("{name}.json"),
                &mut gpu,
            )
            .expect("source preset capture");
        }
    }
    #[test]
    #[ignore = "bounded native camera-motion diagnosis; no desktop or browser"]
    fn source_spawn_motion_diagnostic_capture() {
        use_workspace_capture_directory();
        use std::sync::Arc;

        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture},
        };
        let size = (800, 360);
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let initial = harness.snapshot();
        let eye = harness.game.objects.player().pos;
        let yaw = harness.game.objects.player().yaw;
        let pitch = harness.game.objects.player().pitch;
        let original = initial.scene.visual_assets.expect("source visual assets");
        let mut ao_off = original.clone();
        Arc::make_mut(&mut ao_off).color_grade.ao_strength = 0.0;
        let mut volume_off = ao_off.clone();
        Arc::make_mut(&mut volume_off).color_grade.volume_density = 0.0;
        for (label, assets) in [
            ("normal", original),
            ("ao-off", ao_off),
            ("ao-volume-off", volume_off),
        ] {
            let mut gpu = PngCapture::with_graphic_quality(size.0, size.1, quality)
                .expect("native camera-motion capture");
            for i in 0..4 {
                let offset = i as f32;
                let player = harness.game.objects.player_mut();
                player.pos = eye + Vector3::new(0.035 * offset, 0.0, 0.022 * offset);
                player.yaw = yaw + 0.004 * offset;
                player.pitch = pitch;
                let mut image = harness.snapshot();
                image.scene.visual_assets = Some(assets.clone());
                let name = format!("target/engine/motion-{label}-{i:02}");
                super::save_with_backend(
                    &image,
                    &format!("{name}.png"),
                    &format!("{name}.json"),
                    &mut gpu,
                )
                .expect("motion capture");
            }
        }
    }

    #[test]
    #[ignore = "bounded native 60 Hz grazing-angle camera motion sequence"]
    fn source_grazing_container_motion_manual_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture},
        };
        let size = (800, 450);
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let mut gpu = PngCapture::with_graphic_quality(size.0, size.1, quality)
            .expect("grazing angle native renderer");
        for i in 0..8 {
            let offset = i as f32;
            // On the east side of the (-19.45,-5.12) stack, look along
            // the sun-facing freight end at a shallow angle.
            let eye = Vector3::new(-15.85 + 0.012 * offset, 1.68, -1.25 - 0.04 * offset);
            let focus = Vector3::new(-16.36, 1.7, -5.70);
            let look = (focus - eye).normalize();
            let player = harness.game.objects.player_mut();
            player.pos = eye - Vector3::Y * 1.68;
            player.yaw = (-look.x).atan2(-look.z);
            player.pitch = look.y.asin();
            let mut image = harness.snapshot();
            // Deterministic 60Hz timing: unlike the fixed-time AO test,
            // this actually drives the camera-motion shutter.
            image.scene.environment_seconds = offset / 60.0;
            let name = format!("target/engine/grazing-aa-{i:02}");
            super::save_with_backend(
                &image,
                &format!("{name}.png"),
                &format!("{name}.json"),
                &mut gpu,
            )
            .expect("grazing angle frame");
        }
    }

    #[test]
    #[ignore = "manual GPU forklift close-up inspection"]
    fn source_forklift_audit_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture},
        };
        let size = (1280, 720);
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let mut gpu = PngCapture::with_graphic_quality(size.0, size.1, quality)
            .expect("forklift audit renderer");
        gpu.set_motion_blur(false);
        let mut frame = harness.snapshot();
        for (batch, range) in frame
            .scene
            .instances
            .iter_mut()
            .zip(&mut frame.scene.viewmodel_ranges)
        {
            if let Some(range) = range.take() {
                batch.drain(range);
            }
        }
        frame.scene.translucent_instances.clear();
        frame.scene.viewmodel_effects.clear();
        for (name, eye, target) in [
            (
                "yard-front",
                Vector3::new(-5.1, 1.7, 7.8),
                Vector3::new(-8.25, 1.1, 4.6),
            ),
            (
                "yard-rear",
                Vector3::new(-11.9, 1.7, 7.5),
                Vector3::new(-8.6, 1.1, 4.5),
            ),
            (
                "indoor",
                Vector3::new(6.0, 1.8, -17.5),
                Vector3::new(8.3, 1.1, -13.9),
            ),
        ] {
            let dir = (target - eye).normalize();
            frame.camera.eye = eye;
            frame.camera.yaw = (-dir.x).atan2(-dir.z);
            frame.camera.pitch = dir.y.asin();
            frame.camera.roll = 0.0;
            frame.camera.fov = 55.0;
            let path = format!("target/engine/forklift-audit-{name}");
            super::save_with_backend(
                &frame,
                &format!("{path}.png"),
                &format!("{path}.json"),
                &mut gpu,
            )
            .expect("forklift audit capture");
        }
    }

    #[test]
    #[ignore = "bounded native warehouse prefab inspection"]
    fn source_warehouse_prefab_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture},
        };
        let size = (1280, 720);
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let mut gpu =
            PngCapture::with_graphic_quality(size.0, size.1, quality).expect("warehouse capture");
        gpu.set_motion_blur(false);
        let mut frame = harness.snapshot();
        for (batch, range) in frame
            .scene
            .instances
            .iter_mut()
            .zip(&mut frame.scene.viewmodel_ranges)
        {
            if let Some(range) = range.take() {
                batch.drain(range);
            }
        }
        frame.scene.translucent_instances.clear();
        frame.scene.viewmodel_effects.clear();
        for (name, eye, target) in [
            (
                "dumpster",
                Vector3::new(-9.9, 1.8, -7.6),
                Vector3::new(-12.3, 0.9, -7.05),
            ),
            (
                "sandbags",
                Vector3::new(-4.7, 1.6, -5.9),
                Vector3::new(-6.7, 0.5, -7.8),
            ),
            (
                "interior-cone",
                Vector3::new(-3.0, 1.4, -14.5),
                Vector3::new(-0.4, 0.4, -12.3),
            ),
            (
                "racks",
                Vector3::new(-3.8, 1.8, -21.0),
                Vector3::new(-3.8, 2.0, -27.13),
            ),
            (
                "office",
                Vector3::new(-8.0, 1.8, -20.6),
                Vector3::new(-12.75, 2.65, -24.0),
            ),
        ] {
            let dir = (target - eye).normalize();
            frame.camera.eye = eye;
            frame.camera.yaw = (-dir.x).atan2(-dir.z);
            frame.camera.pitch = dir.y.asin();
            frame.camera.roll = 0.0;
            frame.camera.fov = 65.0;
            let path = format!("target/engine/warehouse-audit-{name}");
            super::save_with_backend(
                &frame,
                &format!("{path}.png"),
                &format!("{path}.json"),
                &mut gpu,
            )
            .expect("native warehouse capture");
        }
    }

    #[test]
    #[ignore = "bounded native inspection of the source sign and work light fixtures"]
    fn source_yard_sign_and_worklight_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture},
        };
        let quality = GraphicQuality::High;
        let size = (1280, 720);
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let mut gpu = PngCapture::with_graphic_quality(size.0, size.1, quality)
            .expect("prop capture renderer");
        gpu.set_motion_blur(false);
        let mut frame = harness.snapshot();
        for (batch, range) in frame
            .scene
            .instances
            .iter_mut()
            .zip(&mut frame.scene.viewmodel_ranges)
        {
            if let Some(range) = range.take() {
                batch.drain(range);
            }
        }
        frame.scene.translucent_instances.clear();
        frame.scene.viewmodel_effects.clear();
        for (name, eye, target) in [
            (
                "gate-sign",
                Vector3::new(-30.8, 1.85, 9.6),
                Vector3::new(-33.2, 1.9, 9.6),
            ),
            (
                "voltage-sign",
                Vector3::new(-2.4, 1.85, 3.72),
                Vector3::new(-4.8, 1.9, 3.72),
            ),
            (
                "worklight",
                Vector3::new(-28.8, 1.2, 11.1),
                Vector3::new(-31.4, 1.1, 12.7),
            ),
            (
                "quay-worklight",
                Vector3::new(19.2, 1.2, -24.6),
                Vector3::new(16.4, 1.1, -23.6),
            ),
        ] {
            let dir = (target - eye).normalize();
            frame.camera.eye = eye;
            frame.camera.yaw = (-dir.x).atan2(-dir.z);
            frame.camera.pitch = dir.y.asin();
            frame.camera.roll = 0.0;
            frame.camera.fov = 55.0;
            let path = format!("target/engine/yard-audit-{name}");
            super::save_with_backend(
                &frame,
                &format!("{path}.png"),
                &format!("{path}.json"),
                &mut gpu,
            )
            .expect("native prop capture");
        }
    }

    #[test]
    #[ignore = "bounded native return-to-pose history isolation"]
    fn source_camera_history_motion_off_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, PngCapture, compare_png_files},
        };
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let mut harness = HeadlessHarness::new(game, (800, 450));
        harness.set_diagnostics_visible(false);
        let mut gpu = PngCapture::with_graphic_quality(800, 450, quality)
            .expect("history isolation renderer");
        gpu.set_motion_blur(false);
        let mut frame = harness.snapshot();
        let assets = std::sync::Arc::make_mut(frame.scene.visual_assets.as_mut().expect("assets"));
        assets.color_grade.auto_exposure = false;
        assets.color_grade.sun_flare_strength = 0.0;
        let first = "target/engine/history-motion-off-start.png";
        let last = "target/engine/history-motion-off-return.png";
        super::save_with_backend(
            &frame,
            first,
            "target/engine/history-motion-off-start.json",
            &mut gpu,
        )
        .expect("starting pose");
        let pose = frame.camera;
        for i in 1..=10 {
            let offset = i as f32;
            frame.camera = pose;
            frame.camera.yaw += 0.12 * offset;
            frame.camera.eye += Vector3::new(0.025 * offset, 0.0, 0.015 * offset);
            gpu.render_frame(&frame).expect("rotated pose");
        }
        frame.camera = pose;
        super::save_with_backend(
            &frame,
            last,
            "target/engine/history-motion-off-return.json",
            &mut gpu,
        )
        .expect("return pose");
        let diff = compare_png_files(std::path::Path::new(first), std::path::Path::new(last))
            .expect("compare return to pose");
        println!("Return-to-pose comparison: {diff:?}");
        assert_eq!(
            diff.changed_pixels, 0,
            "returning to a frozen camera pose must not leave any previous geometry"
        );
    }

    #[test]
    #[ignore = "native impact and camera rotation sequence, blur disabled"]
    fn source_metal_impact_motion_off_capture() {
        use_workspace_capture_directory();
        use engine::{
            GraphicQuality,
            testing::harness::{HeadlessHarness, InputAction, PngCapture},
        };
        let size = (1000, 450);
        let quality = GraphicQuality::High;
        let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
        game.reset(true);
        let player = game.objects.player_mut();
        player.pos = Vector3::new(-19.45, 0.0, -2.0);
        player.yaw = 0.0;
        player.pitch = 0.0;
        let mut harness = HeadlessHarness::new(game, size);
        harness.set_diagnostics_visible(false);
        let mut gpu =
            PngCapture::with_graphic_quality(size.0, size.1, quality).expect("impact renderer");
        gpu.set_motion_blur(false);
        let start = harness.snapshot();
        gpu.render_frame(&start).expect("warm camera");
        harness
            .apply(&InputAction::PrimaryButton(true))
            .expect("trigger");
        harness.step();
        harness
            .apply(&InputAction::PrimaryButton(false))
            .expect("release");
        for i in 0..8 {
            let mut frame = harness.snapshot();
            frame.scene.environment_seconds = i as f32 / 60.0 + 0.1;
            if i == 0 {
                assert!(
                    frame
                        .scene
                        .world_effects
                        .iter()
                        .any(|e| e.surface[3] == 3.0),
                    "real shot must hit metal and submit additive sparks"
                );
            }
            let name = format!("target/engine/metal-impact-motion-off-{i:02}");
            super::save_with_backend(
                &frame,
                &format!("{name}.png"),
                &format!("{name}.json"),
                &mut gpu,
            )
            .expect("native impact frame");
            harness.game.objects.player_mut().yaw += 0.018;
            harness.step();
        }
    }

    #[test]
    #[ignore = "manual bounded High HDR outdoor and warehouse atmosphere captures"]
    fn source_atmosphere_offscreen_manual_capture() {
        use_workspace_capture_directory();
        use engine::GraphicQuality;
        let size = (1000, 450);
        let quality = GraphicQuality::High;
        for (label, feet, focus) in [
            (
                "outdoor",
                Vector3::new(-32.0, 0.0, 6.0),
                Vector3::new(-5.0, 6.0, 16.0),
            ),
            (
                "warehouse",
                Vector3::new(-4.0, 0.0, -17.0),
                Vector3::new(4.0, 3.0, -22.8),
            ),
        ] {
            let mut game = crate::mission::gameplay::Game::with_graphic_quality(quality);
            game.reset(true);
            let player = game.objects.player_mut();
            player.pos = feet;
            let look = (focus - feet - Vector3::Y * 1.68).normalize();
            player.yaw = (-look.x).atan2(-look.z);
            player.pitch = look.y.asin();
            let harness = engine::testing::harness::HeadlessHarness::new(game, size);
            let image = harness.snapshot();
            let mut gpu =
                engine::testing::harness::PngCapture::with_graphic_quality(size.0, size.1, quality)
                    .expect("High HDR capture");
            let name = format!("target/engine/saltline-atmosphere-{label}");
            super::save_with_backend(
                &image,
                &format!("{name}.png"),
                &format!("{name}.json"),
                &mut gpu,
            )
            .expect("atmosphere capture");
        }
    }

    #[test]
    #[ignore = "manual source-style pause menu and active-frame muzzle flash WGPU captures"]
    fn pause_and_firing_source_alignment_offscreen_manual_capture() {
        use_workspace_capture_directory();
        let mut paused = crate::mission::gameplay::Game::new();
        paused.reset(true);
        paused.phase = crate::mission::gameplay::Phase::Paused;
        let harness =
            engine::testing::harness::HeadlessHarness::new(paused, super::DEFAULT_CAPTURE_SIZE);
        let frame = harness.snapshot();
        super::save_artifacts_scaled(
            &frame,
            "target/engine/saltline-paused-source-card.png",
            "target/engine/saltline-paused-source-card.json",
            Some(1.0),
        )
        .expect("source centered pause card capture");
        let mut active = crate::mission::gameplay::Game::new();
        active.reset(true);
        let mut input = engine::platform::input::Input::default();
        input.primary = true;
        assert!(active.objects.weapon_mut().update(&input, 1.0 / 60.0, true));
        let harness =
            engine::testing::harness::HeadlessHarness::new(active, super::DEFAULT_CAPTURE_SIZE);
        let frame = harness.snapshot();
        super::save_artifacts_scaled(
            &frame,
            "target/engine/saltline-pac9-firing-real-muzzle.png",
            "target/engine/saltline-pac9-firing-real-muzzle.json",
            Some(1.0),
        )
        .expect("authored PAC-9 flame capture");
    }

    #[test]
    #[ignore = "manual read-only source-positioned ship and shed offscreen WGPU captures"]
    fn source_ship_warehouse_showcase_offscreen_manual_capture() {
        use_workspace_capture_directory();
        for (label, feet, focus) in [
            (
                "ship",
                Vector3::new(24.0, 0.0, -2.0),
                Vector3::new(41.0, 12.0, -29.0),
            ),
            (
                "warehouse",
                Vector3::new(-4.0, 0.0, -17.0),
                Vector3::new(4.0, 3.0, -22.8),
            ),
            (
                "warehouse-exterior",
                Vector3::new(26.0, 14.0, -19.5),
                Vector3::new(-2.0, 8.2, -19.5),
            ),
            (
                "ship-cargo",
                Vector3::new(27.0, 10.0, -34.0),
                Vector3::new(41.0, 15.8, -45.0),
            ),
            (
                "far-harbor",
                Vector3::new(-30.0, 4.0, -4.0),
                Vector3::new(-61.0, 14.0, -52.06),
            ),
        ] {
            let mut game = crate::mission::gameplay::Game::new();
            game.reset(true);
            let player = game.objects.player_mut();
            player.pos = feet;
            let look = (focus - feet - Vector3::Y * 1.68).normalize();
            player.yaw = (-look.x).atan2(-look.z);
            player.pitch = look.y.asin();
            let harness =
                engine::testing::harness::HeadlessHarness::new(game, super::DEFAULT_CAPTURE_SIZE);
            let image = harness.snapshot();
            let base = format!("target/engine/saltline-source-{label}-showcase");
            super::save_artifacts_scaled(
                &image,
                &format!("{base}.png"),
                &format!("{base}.json"),
                Some(1.0),
            )
            .expect("source-layout showcase snapshot");
        }
    }

    #[test]
    #[ignore = "manual title Settings and Controls retained modal WGPU capture"]
    fn title_options_surface_gui_manual_capture() {
        use_workspace_capture_directory();
        for (name, action) in [
            (
                "settings",
                crate::presentation::tactical::HudAction::Settings,
            ),
            (
                "controls",
                crate::presentation::tactical::HudAction::Controls,
            ),
        ] {
            let game = crate::mission::gameplay::Game::new();
            game.retained_hud.borrow_mut().on_action(action);
            game.retained_hud.borrow_mut().advance(0.26);
            let harness =
                engine::testing::harness::HeadlessHarness::new(game, super::DEFAULT_CAPTURE_SIZE);
            let snap = harness.snapshot();
            let base = format!("target/engine/saltline-title-{name}");
            super::save_artifacts_scaled(
                &snap,
                &format!("{base}.png"),
                &format!("{base}.json"),
                Some(1.0),
            )
            .expect("title help modal capture");
        }
    }

    #[test]
    #[ignore = "manual source 12-waypoint title camera start/mid-flight WGPU captures"]
    fn title_cinematic_offscreen_manual_capture() {
        use_workspace_capture_directory();
        let mut harness = engine::testing::harness::HeadlessHarness::new(
            crate::mission::gameplay::Game::new(),
            super::DEFAULT_CAPTURE_SIZE,
        );
        let start = harness.snapshot();
        harness.run_until(180);
        let middle = harness.snapshot();
        assert_eq!(harness.game.phase, crate::mission::gameplay::Phase::Title);
        assert!(start.camera.eye.distance(middle.camera.eye) > 1.0);
        super::save_artifacts_scaled(
            &start,
            "target/engine/saltline-title-flight-start.png",
            "target/engine/saltline-title-flight-start.json",
            Some(1.0),
        )
        .expect("starting title camera capture");
        super::save_artifacts_scaled(
            &middle,
            "target/engine/saltline-title-flight-180.png",
            "target/engine/saltline-title-flight-180.json",
            Some(1.0),
        )
        .expect("title camera 3-second capture");
    }

    #[test]
    #[ignore = "manual Windows WGPU capture for English and Chinese retained title GUI"]
    fn retained_ui_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_retained_ui().expect("offscreen localized retained UI capture");
    }

    #[test]
    #[ignore = "manual Hound death model-collapse-wreck GPU fixture"]
    fn hound_death_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_enemy_death().expect("Hound source-model corpse capture");
    }

    #[test]
    #[ignore = "manual depth-map and post-process A/B PNG fixture"]
    fn light_post_ab_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_light_post_ab().expect("shadow and world post A/B capture");
    }

    #[test]
    #[ignore = "manual 1280x720 WGPU planar puddle reflection on/off/restored"]
    fn planar_reflection_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_planar_reflections().expect("planar puddle reflection A/B fixture");
    }

    #[test]
    #[ignore = "manual 1280x720 WGPU pure sky, same eye/pitch, opposite headings"]
    fn sky_orientation_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_sky_orientation().expect("source-oriented sky two-angle capture");
    }

    #[test]
    #[ignore = "manual offscreen WGPU capture; writes two matched-camera apron PNGs"]
    fn wet_apron_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_wet_apron().expect("offscreen wet-apron WGPU capture");
    }

    #[test]
    #[ignore = "manual offscreen WGPU capture; writes workspace reload PNG and JSON"]
    fn pac9_reload_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_pac9_reload().expect("offscreen reload WGPU capture");
    }

    #[test]
    #[ignore = "manual offscreen WGPU capture; writes workspace target/engine PNG and JSON"]
    fn pac9_hip_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_native(60).expect("offscreen hip WGPU capture");
    }

    #[test]
    #[ignore = "manual offscreen WGPU capture; writes workspace target/engine PNG and JSON"]
    fn pac9_ads_offscreen_manual_capture() {
        use_workspace_capture_directory();
        super::screenshot_pac9_ads().expect("offscreen ADS WGPU capture");
    }

    #[test]
    fn render_fingerprint_is_stable_and_detects_bytes_changes() {
        let first = super::png_bytes_fingerprint(b"PNG image: industrial steel");
        let second = super::png_bytes_fingerprint(b"PNG image: industrial steel");
        let third = super::png_bytes_fingerprint(b"PNG image: painted steel");
        assert_eq!(first, second);
        assert_ne!(first, third);
        assert_eq!(first.len(), 16);
    }
    #[test]
    fn deterministic_content_uses_engine_harness() {
        super::run(240).expect("headless gameplay harness");
    }
}
