//! Prevent game-specific content from creeping into the reusable engine.
#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use crate::math::{Matrix4x4, Quaternion, Vector2, Vector3};

    fn read(engine: &Path, relative: &str) -> String {
        fs::read_to_string(engine.join(relative))
            .unwrap_or_else(|err| panic!("read {relative}: {err}"))
    }

    #[test]
    fn engine_has_no_game_owned_ui_cues_assets_or_shader_profiles() {
        let engine = Path::new(env!("CARGO_MANIFEST_DIR"));
        let game = engine.join("../game");
        for path in [
            "src/ui/tactical.rs",
            "src/ui/tactical/builder.rs",
            "src/render/ground_mask.rs",
        ] {
            assert!(
                !engine.join(path).exists(),
                "game-owned content in engine: {path}"
            );
        }
        for path in [
            "src/presentation/tactical.rs",
            "src/presentation/tactical/builder.rs",
            "src/presentation/locales.rs",
            "src/world/ground_mask.rs",
            "src/world/visuals.rs",
            "src/shaders/saltline_sky.wgsl",
            "src/shaders/saltline_world.wgsl",
            "src/audio/mod.rs",
        ] {
            assert!(game.join(path).is_file(), "game must own {path}");
        }
        for (path, words) in [
            ("src/ui/mod.rs", &["tactical", "HudModel", "HudScreen"][..]),
            (
                "src/world/scene.rs",
                &[
                    "GUN_ANODIZED",
                    "TACTICAL_GLOVE",
                    "WET_APRON",
                    "SkinnedFinger",
                ],
            ),
            (
                "src/platform/audio.rs",
                &["SoundCue", "WeaponFire", "GullFire", "RelayCut"],
            ),
            ("src/platform/config.rs", &["SALTLINE"]),
            (
                "src/assets/localization.rs",
                &["assets/langs", "game.title"],
            ),
            (
                "src/render/mesh.rs",
                &["fn sleeve(", "fn glove_palm(", "fn skinned_finger("],
            ),
            (
                "src/shaders/sky.wgsl",
                &["horizon_sun", "cloud_fbm", "sunward"],
            ),
        ] {
            let content = read(engine, path);
            for word in words {
                assert!(!content.contains(word), "{word} crossed boundary in {path}");
            }
        }
        let cargo = read(engine, "Cargo.toml");
        assert!(
            !cargo
                .lines()
                .any(|line| line.trim_start().starts_with("game =")),
            "engine crate must never depend on game crate"
        );
    }

    /// GPU-free CI keeps this opt-in. It verifies unrelated games can render
    /// using neutral built-in shaders and geometry without a game asset pack.
    #[test]
    #[ignore = "manual small WGPU generic engine fallback capture"]
    fn generic_renderer_works_without_any_game_content() {
        use crate::{
            assets::pcg::{
                Quality,
                materials::CommonMaterial,
                prefabs::{BasicPrefab, BasicShape, ScatterRegion},
                textures::TextureRecipe,
            },
            presentation::ui::Ui,
            render::offscreen::ScreenshotRenderer,
            world::scene::{Camera, Color, Scene, Surface},
        };
        use std::sync::Arc;
        let mut frame = Scene::default();
        frame.add_surface(
            crate::world::scene::Primitive::Sphere,
            Vector3::new(0.0, 0.0, -3.0),
            Vector3::splat(0.95),
            Quaternion::IDENTITY,
            Color::rgb(0.5, 0.7, 0.3),
            Surface::new(0.62, 0.0, 0.0, 0.0),
        );
        let common = BasicPrefab {
            shape: BasicShape::Boulder,
            size: Vector3::splat(0.65),
            material: CommonMaterial::Stone,
        };
        let scattered = ScatterRegion {
            center: Vector3::new(0.0, -0.4, -4.0),
            half_extents: Vector2::new(1.2, 0.6),
            instances: 4,
            min_scale: 0.7,
            max_scale: 1.0,
        };
        let model = scattered.generate(&common, 55, Quality::Low);
        model.instance(&mut frame, Matrix4x4::IDENTITY);
        assert_eq!(frame.count(), 5);
        assert!(
            frame.visual_assets.is_none(),
            "no game-defined resources allowed"
        );
        let camera = Camera {
            eye: Vector3::new(0.0, 0.4, 1.0),
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let ui = Ui::new(256, 144);
        let mut gpu = pollster::block_on(ScreenshotRenderer::with_scale(256, 144, 1.0))
            .expect("generic offscreen renderer");
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/engine/engine-generic-fallback.png");
        gpu.capture_png(&frame, camera, &ui, &path)
            .expect("no game assets should be needed for a generic render");
        assert!(
            path.is_file()
                && fs::metadata(&path)
                    .expect("rendered generic PNG metadata")
                    .len()
                    > 250
        );

        // The same GPU must restore neutral defaults after an arbitrary pack.
        let different_texture = TextureRecipe::grain(17)
            .generate()
            .expect("built-in grain recipe");
        let custom_pack = neutral_visual_pack(different_texture);
        assert!(custom_pack.validate());
        let mut custom_frame = frame.clone();
        custom_frame.visual_assets = Some(Arc::new(custom_pack));
        let custom_path = path.with_file_name("engine-generic-other-pack.png");
        gpu.capture_png(&custom_frame, camera, &ui, &custom_path)
            .expect("generic alternate content pack");
        let restored_path = path.with_file_name("engine-generic-restored.png");
        gpu.capture_png(&frame, camera, &ui, &restored_path)
            .expect("restore starter PCG defaults");
        assert_ne!(
            fs::read(&path).expect("starter capture"),
            fs::read(&custom_path).expect("alternate capture")
        );
        assert_eq!(
            fs::read(&path).expect("starter capture"),
            fs::read(&restored_path).expect("restored capture")
        );
    }

    fn neutral_visual_pack(
        different_texture: crate::world::scene::TextureSource,
    ) -> crate::world::scene::VisualAssets {
        use crate::world::scene::{Color, VisualAssets};
        use glam::Vec3;
        VisualAssets {
            custom_meshes: std::array::from_fn(|_| None),
            translucent_mesh: None,
            world_effect_mesh: None,
            world_alpha_mesh: None,
            viewmodel_effect_mesh: None,
            world_shader: include_str!("../shaders/world.wgsl"),
            sky_shader: include_str!("../shaders/sky.wgsl"),
            material_texture: Some(different_texture),
            detail_texture: None,
            normal_texture: None,
            material_layer0: None,
            material_layer1: None,
            ground_detail_texture: None,
            ground_detail_normal_texture: None,
            mark_texture: None,
            decal_texture: None,
            procedural_materials: None,
            sky_noise_texture: None,
            sun_direction: Vec3::Y,
            fog_color: Color::rgb(0.4, 0.45, 0.5),
            color_grade: crate::world::scene::ColorGrade::default(),
            viewmodel_fov: 70.0,
            shadow_half_extent: 64.0,
            shadow_view_projection: None,
        }
    }

    #[test]
    fn common_engine_pcg_presets_are_portable_not_game_authored() {
        let engine = Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in [
            "src/assets/pcg/mod.rs",
            "src/assets/pcg/materials.rs",
            "src/assets/pcg/textures.rs",
            "src/assets/pcg/prefabs.rs",
            "src/assets/pcg/audio.rs",
        ] {
            let content = read(engine, file).to_ascii_lowercase();
            for forbidden in [
                "saltline",
                "pac-9",
                "pac9",
                "gullfire",
                "houndfire",
                "relaycut",
                "tacticalui",
                "source_basins",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "game-specific {forbidden} does not belong in common PCG {file}"
                );
            }
        }
        let runtime = read(engine, "src/platform/runtime.rs");
        let graphics = read(engine, "src/render/graphics.rs");
        assert!(runtime.contains("starter_sound_bank()"));
        assert!(runtime.contains("background_music"));
        assert!(graphics.contains("TextureRecipe::checkerboard()"));
        assert!(graphics.contains("starter_texture.as_ref()"));
    }

    #[test]
    fn game_injects_render_assets_without_engine_includes() {
        let engine = Path::new(env!("CARGO_MANIFEST_DIR"));
        let graphics = read(engine, "src/render/graphics.rs");
        let audio = read(engine, "src/platform/audio.rs");
        assert!(graphics.contains("scene.visual_assets"));
        assert!(graphics.contains("ensure_visual_assets"));
        assert!(!graphics.contains("ground_mask::rgba_mask"));
        assert!(audio.contains("bank.samples(event.cue)"));
        assert!(!audio.contains("synthesize_pac9"));
    }
}
