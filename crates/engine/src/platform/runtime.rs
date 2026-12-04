//! Winit lifecycle and GPU initialization; game logic depends only on GameApp.
use crate::{
    error::{EngineError, Result},
    platform::input::Input,
    platform::window_layout::{MonitorRect, client_size, top_centered},
    platform::{
        audio::{AudioEvent, AudioOutput},
        config::{Config, WindowMode},
    },
    presentation::diagnostics::FrameDiagnostics,
    presentation::ui::Ui,
    render::Renderer,
    world::scene::{Camera, Scene},
};
use std::{sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{DeviceEvent, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Fullscreen, Window, WindowAttributes, WindowId},
};

/// A platform-independent game plugged into the shared engine.
pub trait GameApp {
    /// Advance presentation and handle frame input once per redraw.
    fn update(&mut self, input: &Input, dt: f32);
    /// Advance authoritative simulation in 60 Hz steps.
    fn fixed_update(&mut self, _input: &Input, _dt: f32) {}
    fn camera(&self) -> Camera;
    fn draw(&self, scene: &mut Scene, ui: &mut Ui);
    /// Optional GameObject scene with AudioSource and AudioListener components.
    fn audio_world(&self) -> Option<&crate::world::objects::ObjectWorld> {
        None
    }
    fn drain_audio_events(&mut self) -> Vec<AudioEvent> {
        Vec::new()
    }
    /// Default general-purpose sound bank, replaceable by any game.
    fn sound_bank(&self) -> Option<&'static crate::platform::audio::SoundBank> {
        Some(crate::assets::pcg::audio::starter_sound_bank())
    }
    /// An optional loop selected by the game, started when the audio device opens.
    fn background_music(&self) -> Option<(&'static [f32], f32)> {
        None
    }
    /// Channel count of the selected background PCM (mono or interleaved stereo).
    fn background_music_channels(&self) -> u16 {
        1
    }
    /// Optional independent, phase-aligned score, separate from ambience.
    fn score_layers(&self) -> Option<&'static [Vec<f32>]> {
        None
    }
    /// Up to eight gain targets, matching score_layers.
    fn score_gains(&self) -> [f32; 8] {
        [0.0; 8]
    }
    /// Deterministic inspection modes may temporarily suspend live scaling.
    fn allow_dynamic_resolution(&self) -> bool {
        true
    }
    fn wants_mouse(&self) -> bool {
        true
    }
}

/// Duration of one simulation tick in seconds.
pub const FIXED_TICK_SECONDS: f32 = 1.0 / 60.0;

#[derive(Default)]
pub(crate) struct FixedUpdateClock {
    remainder: f64,
    pending: Input,
}

impl FixedUpdateClock {
    pub(crate) fn advance(&mut self, game: &mut impl GameApp, input: &Input, dt: f32) {
        game.update(input, dt);
        self.pending.collect_for_fixed_step(input);
        self.remainder += f64::from(dt);
        let step = f64::from(FIXED_TICK_SECONDS);
        while self.remainder >= step {
            self.remainder -= step;
            game.fixed_update(&self.pending, FIXED_TICK_SECONDS);
            self.pending.end_frame();
        }
    }
}

/// Windowed bounds are retained across a borderless session.
#[derive(Clone, Copy)]
struct WindowedBounds {
    size: PhysicalSize<u32>,
    position: Option<PhysicalPosition<i32>>,
}

impl WindowedBounds {
    fn capture(window: &Window) -> Self {
        Self {
            size: window.inner_size(),
            position: window.outer_position().ok(),
        }
    }

    fn restore(self, window: &Window) {
        let _ = window.request_inner_size(self.size);
        if let Some(position) = self.position {
            window.set_outer_position(position);
        }
    }
}

fn enter_borderless(window: &Window) {
    window.set_fullscreen(Some(Fullscreen::Borderless(window.current_monitor())));
}

struct Application<G: GameApp> {
    config: Config,
    game: G,
    window: Option<Arc<Window>>,
    graphics: Option<Renderer>,
    audio: Option<AudioOutput>,
    input: Input,
    fixed_clock: FixedUpdateClock,
    frame_time: Instant,
    cursor_locked: bool,
    windowed_bounds: Option<WindowedBounds>,
    diagnostics: FrameDiagnostics,
}

impl<G: GameApp> Application<G> {
    fn toggle_borderless(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        if window.fullscreen().is_some() {
            window.set_fullscreen(None);
            if let Some(bounds) = self.windowed_bounds.take() {
                bounds.restore(window);
            }
        } else {
            self.windowed_bounds = Some(WindowedBounds::capture(window));
            enter_borderless(window);
        }
    }

    fn set_mouse_capture(&mut self, capture: bool) {
        if self.cursor_locked == capture {
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        if capture {
            self.cursor_locked = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
                .is_ok();
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            self.cursor_locked = false;
        }
        window.set_cursor_visible(!self.cursor_locked);
    }
}

impl<G: GameApp> ApplicationHandler for Application<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(&self.config.title)
            // A physical-pixel client area must remain 1280x720 at 125% Windows DPI.
            .with_inner_size(client_size(self.config.width, self.config.height));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("Window initialization failed: {e}");
                event_loop.exit();
                return;
            }
        };
        let expected = client_size(self.config.width, self.config.height);
        if window.inner_size() != expected {
            let _ = window.request_inner_size(expected);
        }
        if let Some(monitor) = window
            .current_monitor()
            .or_else(|| event_loop.primary_monitor())
        {
            let position = top_centered(
                MonitorRect {
                    origin: monitor.position(),
                    size: monitor.size(),
                },
                window.outer_size(),
            );
            window.set_outer_position(position);
        }
        if self.config.window_mode == WindowMode::FullscreenBorderless {
            self.windowed_bounds = Some(WindowedBounds::capture(&window));
            enter_borderless(&window);
        }
        match pollster::block_on(Renderer::new(window.clone(), &self.config)) {
            Ok(renderer) => self.graphics = Some(renderer),
            Err(e) => {
                eprintln!("GPU initialization failed: {e}");
                event_loop.exit();
                return;
            }
        }
        self.window = Some(window);
        self.audio = match AudioOutput::open() {
            Ok(audio) => Some(audio),
            Err(error) => {
                eprintln!("Audio device unavailable; continuing without sound: {error}");
                None
            }
        };
        if let Some(audio) = &mut self.audio
            && let Some((samples, gain)) = self.game.background_music()
            && let Err(error) =
                audio.play_music_loop_channels(samples, gain, self.game.background_music_channels())
        {
            eprintln!("Background music unavailable: {error}");
        }
        if let Some(audio) = &mut self.audio
            && let Some(layers) = self.game.score_layers()
        {
            let gains = self.game.score_gains();
            if layers.len() <= gains.len()
                && let Err(error) = audio.play_layered_score(layers, &gains[..layers.len()])
            {
                eprintln!("Layered score unavailable: {error}");
            }
        }
        self.frame_time = Instant::now();
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.window.as_ref().is_none_or(|w| w.id() != id) {
            return;
        }
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
            return;
        }
        if let WindowEvent::Resized(size) = &event
            && let Some(graphics) = &mut self.graphics
        {
            graphics.resize(size.width, size.height);
        }
        // F11 belongs to the host, not a particular game. Ignore key repeat.
        if let WindowEvent::KeyboardInput { event: key, .. } = &event
            && key.physical_key == PhysicalKey::Code(KeyCode::F11)
        {
            if key.state == ElementState::Pressed && !key.repeat {
                self.toggle_borderless();
            }
            return;
        }
        self.input.event(&event);
        if matches!(event, WindowEvent::Focused(false)) {
            self.fixed_clock.pending.clear();
        }
        if let WindowEvent::RedrawRequested = event {
            let now = Instant::now();
            let elapsed = now.duration_since(self.frame_time).as_secs_f32();
            let dt = elapsed.min(0.05);
            self.frame_time = now;
            self.diagnostics.on_frame(elapsed);
            if self.input.pressed(KeyCode::F3) {
                self.diagnostics.toggle();
            }
            self.fixed_clock.advance(&mut self.game, &self.input, dt);
            let mut listener = self.game.camera();
            if let Some(audio) = &mut self.audio {
                if let Some(world) = self.game.audio_world() {
                    listener = audio.sync_world(world, listener);
                }
                let gains = self.game.score_gains();
                audio.set_application_score_gains(&gains);
            }
            let audio_events = self.game.drain_audio_events();
            if !audio_events.is_empty()
                && let Some(audio) = &self.audio
                && let Some(bank) = self.game.sound_bank()
            {
                for event in audio_events.into_iter().take(24) {
                    audio.play(event, listener, bank);
                }
            }
            let capture = self.game.wants_mouse()
                && self.input.focused
                && !self.input.pressed(KeyCode::Escape);
            self.set_mouse_capture(capture);
            if let Some(gpu) = &mut self.graphics {
                gpu.allow_dynamic_resolution(self.game.allow_dynamic_resolution());
                gpu.observe_frame_time(elapsed);
                gpu.set_drawable_dpi(
                    self.window
                        .as_ref()
                        .map_or(1.0, |window| window.scale_factor()),
                );
                let (w, h) = gpu.size();
                let mut scene = Scene::default();
                let mut ui = Ui::new(w, h);
                ui.set_dpi_scale(
                    self.window
                        .as_ref()
                        .map_or(1.0, |win| win.scale_factor() as f32),
                );
                ui.reserve_top_left(self.diagnostics.reserved_top_left());
                self.game.draw(&mut scene, &mut ui);
                self.diagnostics.draw_with_scale(
                    &mut ui,
                    &scene,
                    self.window.as_ref().map_or(1.0, |win| win.scale_factor()),
                    gpu.render_scale(),
                );
                if let Err(error) = gpu.render(&scene, self.game.camera(), &ui) {
                    eprintln!("Render failure: {error}");
                }
            }
            self.input.end_frame();
        }
    }
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if self.cursor_locked
            && let DeviceEvent::MouseMotion { delta: (x, y) } = event
        {
            self.input.mouse_motion(x, y);
        }
    }
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

/// Start a game; the event loop and WGPU lifetime are owned by engine.
pub fn run<G: GameApp + 'static>(config: Config, game: G) -> Result<()> {
    let event_loop = EventLoop::new().map_err(|e| EngineError::Window(e.to_string()))?;
    let mut app = Application {
        config,
        game,
        window: None,
        graphics: None,
        audio: None,
        input: Input::default(),
        fixed_clock: FixedUpdateClock::default(),
        frame_time: Instant::now(),
        cursor_locked: false,
        windowed_bounds: None,
        diagnostics: FrameDiagnostics::default(),
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| EngineError::Window(e.to_string()))
}
