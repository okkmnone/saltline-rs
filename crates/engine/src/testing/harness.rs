//! Deterministic, scriptable, agent-facing gameplay harness.
//!
//! This is a development/CI interface, not an AI agent controlling a live human session.
//! All captures use game-owned render textures; desktop screenshots are never taken.
use crate::{
    platform::input::Input,
    platform::runtime::{FixedUpdateClock, GameApp},
    presentation::diagnostics::FrameDiagnostics,
    presentation::ui::Ui,
    render::offscreen::ScreenshotRenderer,
    world::scene::{Camera, Scene},
};
use std::{collections::BTreeMap, io::BufReader, path::Path};
use winit::keyboard::KeyCode;

pub use crate::platform::runtime::FIXED_TICK_SECONDS;
/// Target screenshot resolution; independent of operating-system display scaling.
pub const DEFAULT_CAPTURE_SIZE: (u32, u32) = (1280, 720);

/// Replayable events understood by the engine without knowing game-specific actions.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub enum InputAction {
    KeyDown(String),
    KeyUp(String),
    MouseDelta(f32, f32),
    PrimaryButton(bool),
    SecondaryButton(bool),
}

/// RON fixture for end-to-end AI-agent regression checks.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ReplayScript {
    pub frames: u64,
    #[serde(default)]
    pub actions: BTreeMap<u64, Vec<InputAction>>,
}

impl ReplayScript {
    pub fn from_ron(data: &str) -> Result<Self, String> {
        let script: Self = ron::from_str(data).map_err(|e| e.to_string())?;
        if script.frames == 0 || script.frames > 100_000 {
            return Err("Script frame count out of range".into());
        }
        if script.actions.keys().any(|&frame| frame >= script.frames) {
            return Err("Script action timestamp outside replay range".into());
        }
        for actions in script.actions.values() {
            for action in actions {
                if let InputAction::KeyDown(key) | InputAction::KeyUp(key) = action {
                    key_code(key)?;
                }
            }
        }
        Ok(script)
    }
}

/// Restrict scripts to a portable, auditable set of physical keyboard controls.
fn key_code(key: &str) -> Result<KeyCode, String> {
    match key {
        "W" => Ok(KeyCode::KeyW),
        "A" => Ok(KeyCode::KeyA),
        "S" => Ok(KeyCode::KeyS),
        "D" => Ok(KeyCode::KeyD),
        "Space" => Ok(KeyCode::Space),
        "Shift" => Ok(KeyCode::ShiftLeft),
        "Ctrl" => Ok(KeyCode::ControlLeft),
        "C" => Ok(KeyCode::KeyC),
        "E" => Ok(KeyCode::KeyE),
        "R" => Ok(KeyCode::KeyR),
        "L" => Ok(KeyCode::KeyL),
        "P" => Ok(KeyCode::KeyP),
        "Enter" => Ok(KeyCode::Enter),
        "Escape" => Ok(KeyCode::Escape),
        "Digit1" => Ok(KeyCode::Digit1),
        "Digit2" => Ok(KeyCode::Digit2),
        "Digit3" => Ok(KeyCode::Digit3),
        "Digit4" => Ok(KeyCode::Digit4),
        "Digit5" => Ok(KeyCode::Digit5),
        "F3" => Ok(KeyCode::F3),
        _ => Err(format!("Unsupported replay key: {key}")),
    }
}

/// Readable metrics accompany every frame, so agents can reason without vision.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FrameMetrics {
    pub frame: u64,
    pub width: u32,
    pub height: u32,
    pub objects: usize,
    pub hud_vertices: usize,
    pub labels: usize,
    pub fingerprint: String,
}

/// Exact, same-resolution RGBA comparison between two saved PNG captures.
/// Bounds are [left, top, right, bottom), and errors are measured on 8-bit RGBA.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PngImageDifference {
    pub width: u32,
    pub height: u32,
    pub changed_pixels: u64,
    pub total_pixels: u64,
    pub changed_fraction: f64,
    pub mean_absolute_error: f64,
    pub root_mean_square_error: f64,
    pub max_channel_error: u8,
    pub changed_bounds: Option<[u32; 4]>,
}

fn decode_png_rgba(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Open PNG {}: {error}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("Read PNG {}: {error}", path.display()))?;
    let output_size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("PNG output size overflow in {}", path.display()))?;
    let mut buffer = vec![0; output_size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| format!("Decode PNG {}: {error}", path.display()))?;
    if info.width == 0 || info.height == 0 || info.width > 7680 || info.height > 4320 {
        return Err(format!(
            "Unsupported PNG dimensions {}x{} in {}",
            info.width,
            info.height,
            path.display()
        ));
    }
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!(
            "PNG bit depth was not expanded to 8-bit in {}",
            path.display()
        ));
    }
    let pixels = usize::try_from(info.width)
        .ok()
        .and_then(|width| {
            usize::try_from(info.height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| format!("PNG dimensions overflow in {}", path.display()))?;
    let data = &buffer[..info.buffer_size()];
    let mut rgba = Vec::with_capacity(
        pixels
            .checked_mul(4)
            .ok_or_else(|| format!("PNG buffer size overflow in {}", path.display()))?,
    );
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(data),
        png::ColorType::Rgb => {
            for rgb in data.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &gray in data {
                rgba.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for gray_alpha in data.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[
                    gray_alpha[0],
                    gray_alpha[0],
                    gray_alpha[0],
                    gray_alpha[1],
                ]);
            }
        }
        png::ColorType::Indexed => {
            return Err(format!(
                "Palette PNG was not expanded in {}",
                path.display()
            ));
        }
    }
    if rgba.len() != pixels * 4 {
        return Err(format!("Invalid decoded PNG buffer in {}", path.display()));
    }
    Ok((info.width, info.height, rgba))
}

/// Compare a saved reference PNG with a native PNG without resizing or
/// color-space guessing. Different dimensions are rejected rather than
/// silently producing misleading pixel-parity scores.
pub fn compare_png_files(
    reference_path: &Path,
    actual_path: &Path,
) -> Result<PngImageDifference, String> {
    let (reference_width, reference_height, reference) = decode_png_rgba(reference_path)?;
    let (actual_width, actual_height, actual) = decode_png_rgba(actual_path)?;
    if (reference_width, reference_height) != (actual_width, actual_height) {
        return Err(format!(
            "PNG dimensions differ: reference {}x{}, actual {}x{}",
            reference_width, reference_height, actual_width, actual_height
        ));
    }
    let total_pixels = u64::from(reference_width) * u64::from(reference_height);
    let mut changed_pixels = 0_u64;
    let mut absolute_error = 0_u64;
    let mut squared_error = 0_u128;
    let mut max_channel_error = 0_u8;
    let mut left = reference_width;
    let mut top = reference_height;
    let mut right = 0_u32;
    let mut bottom = 0_u32;
    for (index, (reference_pixel, actual_pixel)) in reference
        .as_chunks::<4>()
        .0
        .iter()
        .zip(actual.as_chunks::<4>().0.iter())
        .enumerate()
    {
        let mut changed = false;
        for (&reference_channel, &actual_channel) in reference_pixel.iter().zip(actual_pixel) {
            let error = reference_channel.abs_diff(actual_channel);
            changed |= error != 0;
            absolute_error += u64::from(error);
            squared_error += u128::from(error) * u128::from(error);
            max_channel_error = max_channel_error.max(error);
        }
        if changed {
            changed_pixels += 1;
            let x = (index as u32) % reference_width;
            let y = (index as u32) / reference_width;
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    let channel_count = (total_pixels * 4) as f64;
    Ok(PngImageDifference {
        width: reference_width,
        height: reference_height,
        changed_pixels,
        total_pixels,
        changed_fraction: changed_pixels as f64 / total_pixels as f64,
        mean_absolute_error: absolute_error as f64 / channel_count,
        root_mean_square_error: (squared_error as f64 / channel_count).sqrt(),
        max_channel_error,
        changed_bounds: (changed_pixels > 0).then_some([left, top, right, bottom]),
    })
}

/// Geometry, camera and UI generated by exactly one deterministic game state.
pub struct FrameSnapshot {
    pub frame: u64,
    pub camera: Camera,
    pub scene: Scene,
    pub ui: Ui,
}

impl FrameSnapshot {
    pub fn metrics(&self) -> FrameMetrics {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for v in self.camera.eye.to_array() {
            mix(&v.to_bits().to_le_bytes());
        }
        for v in [self.camera.yaw, self.camera.pitch, self.camera.fov] {
            mix(&v.to_bits().to_le_bytes());
        }
        for batch in &self.scene.instances {
            for object in batch {
                for column in object.model {
                    for v in column {
                        mix(&v.to_bits().to_le_bytes());
                    }
                }
                for v in object.tint {
                    mix(&v.to_bits().to_le_bytes());
                }
            }
        }
        // A translucent material is geometry too: fingerprints must not
        // report an identical frame when the GPU lens is added or removed.
        for object in &self.scene.translucent_instances {
            mix(b"alpha-viewmodel");
            for column in object.model {
                for v in column {
                    mix(&v.to_bits().to_le_bytes());
                }
            }
            for v in object.tint.into_iter().chain(object.surface) {
                mix(&v.to_bits().to_le_bytes());
            }
        }
        for effect in &self.scene.viewmodel_effects {
            mix(b"additive-viewmodel");
            mix(bytemuck::bytes_of(effect));
        }
        for effect in &self.scene.world_alpha_effects {
            mix(b"alpha-world");
            mix(bytemuck::bytes_of(effect));
        }
        for effect in &self.scene.world_effects {
            mix(b"additive-world");
            mix(bytemuck::bytes_of(effect));
        }
        for vertex in &self.ui.vertices {
            for v in vertex.pos {
                mix(&v.to_bits().to_le_bytes());
            }
            for v in vertex.color {
                mix(&v.to_bits().to_le_bytes());
            }
        }
        for command in &self.ui.text_commands {
            mix(command.text.as_bytes());
            mix(&command.x.to_bits().to_le_bytes());
            mix(&command.y.to_bits().to_le_bytes());
        }
        FrameMetrics {
            frame: self.frame,
            width: self.ui.width as u32,
            height: self.ui.height as u32,
            objects: self.scene.count(),
            hud_vertices: self.ui.vertices.len(),
            labels: self.ui.text_commands.len(),
            fingerprint: format!("{hash:016x}"),
        }
    }
}

/// A game-driven fixed-step replay. No graphics device is needed for simulation.
pub struct HeadlessHarness<G: GameApp> {
    pub game: G,
    pub input: Input,
    fixed_clock: FixedUpdateClock,
    frame: u64,
    size: (u32, u32),
    diagnostics: FrameDiagnostics,
}

impl<G: GameApp> HeadlessHarness<G> {
    /// Create a fixed-step development harness with a positive render target size.
    ///
    /// # Panics
    /// Panics if the target width or height is zero.
    pub fn new(game: G, size: (u32, u32)) -> Self {
        assert!(
            size.0 > 0 && size.1 > 0,
            "Harness capture size must be positive"
        );
        Self {
            game,
            input: Input::default(),
            fixed_clock: FixedUpdateClock::default(),
            frame: 0,
            size,
            diagnostics: FrameDiagnostics::default(),
        }
    }
    /// Set diagnostics visibility for deterministic visual comparisons.
    pub fn set_diagnostics_visible(&mut self, visible: bool) {
        self.diagnostics.visible = visible;
    }
    pub fn frame(&self) -> u64 {
        self.frame
    }
    pub fn step(&mut self) {
        self.diagnostics.on_frame(FIXED_TICK_SECONDS);
        if self.input.pressed(KeyCode::F3) {
            self.diagnostics.toggle();
        }
        self.fixed_clock
            .advance(&mut self.game, &self.input, FIXED_TICK_SECONDS);
        self.input.end_frame();
        self.frame += 1;
    }
    /// Advance deterministically until the specified absolute frame.
    ///
    /// # Panics
    /// Panics if the requested frame is earlier than the current frame.
    pub fn run_until(&mut self, frame: u64) {
        assert!(
            frame >= self.frame,
            "Cannot rewind a harness without resetting its game state"
        );
        while self.frame < frame {
            self.step();
        }
    }
    pub fn apply(&mut self, action: &InputAction) -> Result<(), String> {
        match action {
            InputAction::KeyDown(key) => self.input.set_key(key_code(key)?, true),
            InputAction::KeyUp(key) => self.input.set_key(key_code(key)?, false),
            InputAction::MouseDelta(x, y) => self.input.mouse_motion(f64::from(*x), f64::from(*y)),
            InputAction::PrimaryButton(down) => {
                self.input.primary_pressed |= *down && !self.input.primary;
                self.input.primary = *down;
            }
            InputAction::SecondaryButton(down) => self.input.secondary = *down,
        }
        Ok(())
    }
    pub fn run_script(&mut self, script: &ReplayScript) -> Result<(), String> {
        for frame in 0..script.frames {
            if let Some(actions) = script.actions.get(&frame) {
                for action in actions {
                    self.apply(action)?;
                }
            }
            self.step();
        }
        Ok(())
    }
    pub fn snapshot(&self) -> FrameSnapshot {
        let mut scene = Scene::default();
        let mut ui = Ui::new(self.size.0, self.size.1);
        ui.reserve_top_left(self.diagnostics.reserved_top_left());
        self.game.draw(&mut scene, &mut ui);
        self.diagnostics.draw_with_scale(
            &mut ui,
            &scene,
            1.0,
            crate::platform::config::Config::default().render_scale,
        );
        FrameSnapshot {
            frame: self.frame,
            scene,
            ui,
            camera: self.game.camera(),
        }
    }
}

/// An interchangeable capture backend for snapshot artifacts and screenshots.
pub trait SnapshotCapture {
    fn save(&mut self, frame: &FrameSnapshot, path: &Path) -> Result<(), String>;
}

/// Render game-owned textures directly to PNG (no desktop capture).
pub struct PngCapture {
    gpu: ScreenshotRenderer,
}
impl PngCapture {
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        let gpu = pollster::block_on(ScreenshotRenderer::new(width, height))?;
        Ok(Self { gpu })
    }
    /// Full-resolution reference captures are useful while debug runtime stays at 50% world scale.
    pub fn with_scale(width: u32, height: u32, scale: f32) -> Result<Self, String> {
        let gpu = pollster::block_on(ScreenshotRenderer::with_scale(width, height, scale))?;
        Ok(Self { gpu })
    }
    /// WGPU fixture using the same four graphics presets as native runtime.
    pub fn with_graphic_quality(
        width: u32,
        height: u32,
        quality: crate::GraphicQuality,
    ) -> Result<Self, String> {
        let gpu = pollster::block_on(ScreenshotRenderer::with_graphic_quality(
            width, height, quality,
        ))?;
        Ok(Self { gpu })
    }
    /// Capture using an explicit render profile, preserving the normal
    /// GameObject snapshot and full-resolution HUD in an offscreen texture.
    pub fn with_features(
        width: u32,
        height: u32,
        scale: f32,
        features: crate::render::profile::RenderFeatures,
    ) -> Result<Self, String> {
        let gpu = pollster::block_on(ScreenshotRenderer::with_features(
            width, height, scale, features,
        ))?;
        Ok(Self { gpu })
    }
    /// Configure camera motion blur for controlled native comparisons.
    pub fn set_motion_blur(&mut self, enabled: bool) {
        self.gpu.set_motion_blur(enabled);
    }
    pub fn gpu_name(&self) -> &str {
        self.gpu.adapter_name()
    }
    /// Render a replay frame to retain exposure and motion history without readback.
    pub fn render_frame(&mut self, frame: &FrameSnapshot) -> Result<(), String> {
        self.gpu.render_frame(&frame.scene, frame.camera, &frame.ui)
    }
}
impl SnapshotCapture for PngCapture {
    fn save(&mut self, frame: &FrameSnapshot, path: &Path) -> Result<(), String> {
        self.gpu
            .capture_png(&frame.scene, frame.camera, &frame.ui, path)
    }
}

/// Persist the CPU-side scene and text statistics, useful without a GPU.
pub struct MetricsCapture;
impl SnapshotCapture for MetricsCapture {
    fn save(&mut self, frame: &FrameSnapshot, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&frame.metrics()).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        math::{Matrix4x4, Vector3},
        world::scene::Color,
    };
    struct Mock {
        position: f32,
    }
    impl GameApp for Mock {
        fn update(&mut self, input: &Input, dt: f32) {
            if input.held(KeyCode::KeyW) {
                self.position += dt;
            }
        }
        fn camera(&self) -> Camera {
            Camera {
                eye: Vector3::new(self.position, 1.0, 0.0),
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
                fov: 74.0,
            }
        }
        fn draw(&self, scene: &mut Scene, ui: &mut Ui) {
            scene.cuboid(
                Vector3::new(self.position, 0.0, 1.0),
                Vector3::ONE,
                Color::hex(0x998877),
            );
            ui.text("REPLAY", 12.0, 12.0, 2.0, Color::hex(0xffffff));
        }
    }
    #[test]
    fn fixed_steps_buffer_input_and_consume_edges_once_during_catch_up() {
        #[derive(Default)]
        struct Trace {
            frames: u32,
            steps: Vec<(bool, bool, bool, (f32, f32))>,
        }
        impl GameApp for Trace {
            fn update(&mut self, _: &Input, _: f32) {
                self.frames += 1;
            }
            fn fixed_update(&mut self, input: &Input, dt: f32) {
                assert_eq!(dt, FIXED_TICK_SECONDS);
                self.steps.push((
                    input.held(KeyCode::KeyW),
                    input.pressed(KeyCode::Space),
                    input.primary_pressed,
                    input.look,
                ));
            }
            fn camera(&self) -> Camera {
                Mock { position: 0.0 }.camera()
            }
            fn draw(&self, _: &mut Scene, _: &mut Ui) {}
        }

        let mut game = Trace::default();
        let mut clock = FixedUpdateClock::default();
        let mut input = Input::default();
        input.set_key(KeyCode::Space, true);
        input.primary_pressed = true;
        input.mouse_motion(4.0, -3.0);
        clock.advance(&mut game, &input, FIXED_TICK_SECONDS * 0.5);
        assert!(game.steps.is_empty());
        input.end_frame();
        input.set_key(KeyCode::Space, false);
        input.set_key(KeyCode::KeyW, true);
        input.mouse_motion(3.0, 1.0);
        clock.advance(&mut game, &input, FIXED_TICK_SECONDS * 1.5);
        assert_eq!(game.frames, 2);
        assert_eq!(
            game.steps,
            [
                (true, true, true, (7.0, -2.0)),
                (true, false, false, (0.0, 0.0))
            ]
        );
    }
    fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
        let file = std::fs::File::create(path).expect("create PNG fixture");
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .expect("write PNG header")
            .write_image_data(rgba)
            .expect("write PNG pixels");
    }

    #[test]
    fn png_comparison_reports_exact_pixel_error_and_bounds() {
        let dir =
            std::env::temp_dir().join(format!("saltline-png-difference-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp directory");
        let reference_path = dir.join("reference.png");
        let actual_path = dir.join("actual.png");
        let mismatch_path = dir.join("mismatch.png");
        let reference = [0_u8, 0, 0, 255].repeat(4);
        let mut actual = reference.clone();
        actual[4] = 10; // (1, 0), red
        actual[8 + 2] = 20; // (0, 1), blue
        write_rgba_png(&reference_path, 2, 2, &reference);
        write_rgba_png(&actual_path, 2, 2, &actual);
        write_rgba_png(&mismatch_path, 1, 2, &[0, 0, 0, 255].repeat(2));

        let diff = compare_png_files(&reference_path, &actual_path).expect("compare PNGs");
        assert_eq!(diff.changed_pixels, 2);
        assert_eq!(diff.total_pixels, 4);
        assert_eq!(diff.changed_bounds, Some([0, 0, 2, 2]));
        assert_eq!(diff.max_channel_error, 20);
        assert!((diff.mean_absolute_error - 1.875).abs() < 1e-6);
        assert!((diff.root_mean_square_error - 31.25_f64.sqrt()).abs() < 1e-6);
        assert!(compare_png_files(&reference_path, &mismatch_path).is_err());
        std::fs::remove_dir_all(dir).expect("remove temp directory");
    }

    #[test]
    fn identical_replays_generate_identical_fingerprints() {
        let script = ReplayScript::from_ron(
            "(frames: 120, actions: { 0: [KeyDown(\"W\")], 60: [KeyUp(\"W\")] })",
        )
        .expect("valid script");
        let run = || {
            let mut harness = HeadlessHarness::new(Mock { position: 0.0 }, DEFAULT_CAPTURE_SIZE);
            harness.run_script(&script).expect("replay");
            harness.snapshot().metrics()
        };
        let a = run();
        let b = run();
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.objects, 1);
        assert!(a.labels >= 1);
    }
    #[test]
    fn translucent_geometry_changes_deterministic_scene_fingerprint() {
        use crate::world::scene::Surface;

        let mut harness = HeadlessHarness::new(Mock { position: 0.0 }, DEFAULT_CAPTURE_SIZE);
        harness.step();
        let mut frame = harness.snapshot();
        let before = frame.metrics();
        frame.scene.translucent(
            Matrix4x4::IDENTITY,
            Color::rgb(0.4, 0.7, 0.9),
            0.5,
            Surface::new(0.07, 0.12, 0.0, 20.0),
        );
        let with_pane = frame.metrics();
        assert_ne!(before.fingerprint, with_pane.fingerprint);
        assert_eq!(before.objects + 1, with_pane.objects);
        frame.scene.translucent_instances[0].tint[3] = 0.75;
        assert_ne!(with_pane.fingerprint, frame.metrics().fingerprint);
        frame.scene.clear();
        assert!(frame.scene.translucent_instances.is_empty());
    }

    #[test]
    fn f3_controls_engine_diagnostics_even_during_headless_replay() {
        let mut harness = HeadlessHarness::new(Mock { position: 0.0 }, DEFAULT_CAPTURE_SIZE);
        harness.step();
        assert!(
            harness
                .snapshot()
                .ui
                .text_commands
                .iter()
                .any(|v| v.text.starts_with("FPS:"))
        );
        harness
            .apply(&InputAction::KeyDown("F3".into()))
            .expect("valid F3 event");
        harness.step();
        assert!(
            !harness
                .snapshot()
                .ui
                .text_commands
                .iter()
                .any(|v| v.text.starts_with("FPS:"))
        );
        harness
            .apply(&InputAction::KeyUp("F3".into()))
            .expect("release F3");
        harness.step();
        harness
            .apply(&InputAction::KeyDown("F3".into()))
            .expect("press F3");
        harness.step();
        assert!(
            harness
                .snapshot()
                .ui
                .text_commands
                .iter()
                .any(|v| v.text.starts_with("FPS:"))
        );
    }
    #[test]
    fn invalid_script_errors_early() {
        assert!(ReplayScript::from_ron("(frames: 0, actions: {})").is_err());
        assert!(
            ReplayScript::from_ron("(frames: 5, actions: { 0: [KeyDown(\"Unknown\")] })").is_err()
        );
    }
}
