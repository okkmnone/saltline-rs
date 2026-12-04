//! Offline shader validation independent of window creation.
#[cfg(test)]
mod tests {
    #[test]
    fn shader_sources_live_only_in_dedicated_crate_folders() {
        fn scan(dir: &std::path::Path) {
            for entry in std::fs::read_dir(dir).expect("read crate source tree") {
                let path = entry.expect("read source path").path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|name| name == "target") {
                        continue;
                    }
                    scan(&path);
                } else if path.extension().is_some_and(|ext| ext == "wgsl") {
                    let parent = path.parent().expect("shader has a parent directory");
                    assert_eq!(
                        parent.file_name(),
                        Some(std::ffi::OsStr::new("shaders")),
                        "Shader outside a shaders directory: {}",
                        path.display(),
                    );
                    assert_eq!(
                        parent.parent().and_then(std::path::Path::file_name),
                        Some(std::ffi::OsStr::new("src")),
                        "Shader must be nested under src/shaders: {}",
                        path.display(),
                    );
                }
            }
        }
        let engine = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        scan(engine);
        scan(&engine.join("../game"));
    }
    #[test]
    fn one_shared_world_shader_for_both_profiles() {
        let shader = include_str!("../shaders/world.wgsl");
        let graphics = include_str!("graphics.rs");
        let profile = include_str!("profile.rs");
        assert_eq!(graphics.matches("shaders/world.wgsl").count(), 1);
        assert!(!graphics.contains("shaders/world_fast.wgsl"));
        assert!(!profile.contains("detailed_materials"));
        assert!(shader.contains("@location(2) color:vec3<f32>"));
        assert!(shader.contains("@location(7) tint:vec4<f32>"));
        assert!(shader.contains("@location(8) surface:vec4<f32>"));
        assert!(graphics.contains("0 => Float32x3, 1 => Float32x3, 2 => Float32x3"));
        assert!(graphics.contains("3 => Float32x4, 4 => Float32x4, 5 => Float32x4"));
        for field in ["v.surface.x", "v.surface.y", "v.surface.z", "v.surface.w"] {
            assert!(
                shader.contains(field),
                "material property {field} must be used"
            );
        }
    }

    #[test]
    fn all_wgsl_passes_are_valid() {
        let shaders = [
            ("depth_replay", include_str!("../shaders/depth_replay.wgsl")),
            ("post_aa", include_str!("../shaders/post_aa.wgsl")),
            ("atmosphere", include_str!("../shaders/atmosphere.wgsl")),
            ("lens", include_str!("../shaders/lens.wgsl")),
            ("msaa_resolve", include_str!("../shaders/msaa_resolve.wgsl")),
            (
                "environment_prefilter",
                concat!(
                    include_str!("../shaders/environment_cube_uv.wgsl"),
                    include_str!("../shaders/environment_prefilter.wgsl")
                ),
            ),
            ("world", include_str!("../shaders/world.wgsl")),
            ("sky", include_str!("../shaders/sky.wgsl")),
            ("overlay", include_str!("../shaders/overlay.wgsl")),
            ("text", include_str!("../shaders/text.wgsl")),
            ("upscale", include_str!("../shaders/upscale.wgsl")),
            ("bloom", include_str!("../shaders/bloom.wgsl")),
            (
                "auto_exposure",
                include_str!("../shaders/auto_exposure.wgsl"),
            ),
        ];
        for (name, source) in shaders {
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|err| {
                panic!("{name} WGSL parse failed: {}", err.emit_to_string(source))
            });
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|err| panic!("{name} validation failed: {err}"));
        }
    }
}
