//! Engine-level frame diagnostics: sampled once per second and toggled with F3.
use crate::{
    presentation::ui::Ui,
    world::scene::{Color, Scene},
};

/// Fixed layout region reserved in the upper-left corner while debug information is visible.
pub const DEBUG_INSET_PX: f32 = 137.0;

/// Runtime statistics are collected by the engine, not by gameplay code.
#[derive(Debug, Clone)]
pub struct FrameDiagnostics {
    pub visible: bool,
    pub fps: f32,
    pub average_frame_ms: f32,
    pub sample_frames: u32,
    pub elapsed_frames: u64,
    sample_seconds: f32,
}

impl Default for FrameDiagnostics {
    fn default() -> Self {
        Self {
            visible: false,
            fps: 0.0,
            average_frame_ms: 0.0,
            sample_frames: 0,
            elapsed_frames: 0,
            sample_seconds: 0.0,
        }
    }
}

impl FrameDiagnostics {
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    /// Collect actual elapsed wall-clock time rather than simulation time.
    pub fn on_frame(&mut self, elapsed_seconds: f32) {
        if !elapsed_seconds.is_finite() || elapsed_seconds <= 0.0 {
            return;
        }
        self.elapsed_frames += 1;
        self.sample_frames += 1;
        self.sample_seconds += elapsed_seconds;
        if self.sample_seconds >= 1.0 - 1e-5 {
            self.fps = self.sample_frames as f32 / self.sample_seconds;
            self.average_frame_ms = 1000.0 / self.fps.max(0.001);
            self.sample_seconds = 0.0;
            self.sample_frames = 0;
        }
    }

    /// Draw on top of the game HUD, leaving the objective panel unobscured.
    pub fn draw(&self, ui: &mut Ui, scene: &Scene, dpi: f64) {
        if !self.visible {
            return;
        }
        let light = Color::hex(0xecf0de);
        let amber = Color::hex(0xffb54a);
        let graphite = Color::hex(0x0d141b);
        ui.rect(6.0, 5.0, 239.0, 125.0, graphite, 0.80);
        ui.rect(6.0, 5.0, 3.0, 125.0, amber, 1.0);
        if self.fps == 0.0 {
            ui.text("FPS: SAMPLING", 16.0, 11.0, 1.7, amber);
        } else {
            ui.text(&format!("FPS: {:.1}", self.fps), 16.0, 11.0, 1.7, amber);
        }
        ui.text(
            &format!("FRAME: {:.2} MS", self.average_frame_ms),
            16.0,
            31.0,
            1.55,
            light,
        );
        ui.text(
            &format!("SCENE: {} OBJECTS", scene.count()),
            16.0,
            49.0,
            1.5,
            light,
        );
        ui.text(
            &format!("VIEW: {} X {}", ui.width as u32, ui.height as u32),
            16.0,
            66.0,
            1.5,
            light,
        );
        ui.text(&format!("DPI: {:.0}%", dpi * 100.0), 16.0, 83.0, 1.5, light);
        ui.text("F3: DEBUG OFF", 256.0, 8.0, 1.15, light);
    }

    /// Report the actual WGPU world target next to the full-resolution viewport.
    pub fn draw_with_scale(&self, ui: &mut Ui, scene: &Scene, dpi: f64, scale: f32) {
        self.draw(ui, scene, dpi);
        if self.visible {
            let (w, h) = crate::render::scaled_size(ui.width as u32, ui.height as u32, scale);
            ui.text(
                &format!("WORLD: {w} X {h}"),
                16.0,
                102.0,
                1.5,
                Color::hex(0xecf0de),
            );
        }
    }

    pub const fn reserved_top_left(&self) -> f32 {
        if self.visible { DEBUG_INSET_PX } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fps_is_sampled_every_second() {
        let mut stats = FrameDiagnostics::default();
        assert!(stats.visible);
        for _ in 0..60 {
            stats.on_frame(1.0 / 60.0);
        }
        assert!((stats.fps - 60.0).abs() < 0.05, "{:?}", stats);
        stats.toggle();
        assert!(!stats.visible);
        assert_eq!(stats.reserved_top_left(), 0.0);
        let mut ui = Ui::new(1280, 720);
        stats.draw(&mut ui, &Scene::default(), 1.25);
        assert!(ui.text_commands.is_empty());
    }
    #[test]
    fn debug_hud_respects_default_visibility() {
        let mut ui = Ui::new(1280, 720);
        FrameDiagnostics::default().draw(&mut ui, &Scene::default(), 1.25);
        assert!(ui.text_commands.iter().any(|v| v.text.starts_with("FPS:")));
        assert!(ui.text_commands.iter().any(|v| v.text == "DPI: 125%"));
    }
}
