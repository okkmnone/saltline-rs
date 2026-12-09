//! Immediate-mode 2D GUI. Text is deferred to the Windows-font atlas renderer.
use crate::world::scene::Color;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

/// Text placement can be resolved with real font metrics during rendering.
#[derive(Clone, Copy, Debug)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub struct TextCommand {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub color: Color,
    pub align: TextAlign,
}

pub struct Ui {
    pub vertices: Vec<UiVertex>,
    pub text_commands: Vec<TextCommand>,
    pub width: f32,
    pub height: f32,
    dpi_scale: f32,
    top_left_inset: f32,
}

impl Ui {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            vertices: Vec::new(),
            text_commands: Vec::new(),
            width: width.max(1) as f32,
            height: height.max(1) as f32,
            dpi_scale: 1.0,
            top_left_inset: 0.0,
        }
    }

    /// Set current Windows per-monitor DPI scale, safely clamped.
    pub fn set_dpi_scale(&mut self, dpi: f32) {
        self.dpi_scale = if dpi.is_finite() {
            dpi.clamp(0.5, 4.0)
        } else {
            1.0
        };
    }

    pub fn dpi_scale(&self) -> f32 {
        self.dpi_scale
    }

    /// Reserve the upper-left area used by engine-owned overlays.
    pub fn reserve_top_left(&mut self, height: f32) {
        self.top_left_inset = self.top_left_inset.max(height.max(0.0));
    }

    pub fn top_left_inset(&self) -> f32 {
        self.top_left_inset
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, alpha: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let l = x / self.width * 2.0 - 1.0;
        let r = (x + w) / self.width * 2.0 - 1.0;
        let t = 1.0 - y / self.height * 2.0;
        let b = 1.0 - (y + h) / self.height * 2.0;
        let c = [color.0[0], color.0[1], color.0[2], alpha];
        for p in [[l, t], [l, b], [r, b], [l, t], [r, b], [r, t]] {
            self.vertices.push(UiVertex { pos: p, color: c });
        }
    }

    pub fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, alpha: f32) {
        self.rect(x, y, w, 2.0, color, alpha);
        self.rect(x, y + h - 2.0, w, 2.0, color, alpha);
        self.rect(x, y, 2.0, h, color, alpha);
        self.rect(x + w - 2.0, y, 2.0, h, color, alpha);
    }

    fn push_text(&mut self, s: &str, x: f32, y: f32, scale: f32, color: Color, align: TextAlign) {
        if s.is_empty() {
            return;
        }
        self.text_commands.push(TextCommand {
            text: s.to_owned(),
            x,
            y,
            scale,
            color,
            align,
        });
    }

    pub fn text(&mut self, s: &str, x: f32, y: f32, scale: f32, color: Color) {
        self.push_text(s, x, y, scale, color, TextAlign::Left);
    }

    pub fn centered(&mut self, s: &str, y: f32, scale: f32, color: Color) {
        self.push_text(s, self.width * 0.5, y, scale, color, TextAlign::Center);
    }

    pub fn right(&mut self, s: &str, x_right: f32, y: f32, scale: f32, color: Color) {
        self.push_text(s, x_right, y, scale, color, TextAlign::Right);
    }

    pub fn crosshair(&mut self, gap: f32, color: Color) {
        let x = self.width * 0.5;
        let y = self.height * 0.5;
        self.rect(x - 1.0, y - gap - 9.0, 2.0, 9.0, color, 0.92);
        self.rect(x - 1.0, y + gap, 2.0, 9.0, color, 0.92);
        self.rect(x - gap - 9.0, y - 1.0, 9.0, 2.0, color, 0.92);
        self.rect(x + gap, y - 1.0, 9.0, 2.0, color, 0.92);
        self.rect(x - 1.0, y - 1.0, 2.0, 2.0, color, 0.92);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_text_survives_ui_submission() {
        let mut ui = Ui::new(1280, 720);
        ui.centered("中继器 1 / 3", 30.0, 2.0, Color::hex(0xffffff));
        assert_eq!(ui.text_commands.len(), 1);
        assert!(ui.vertices.is_empty());
        assert!(matches!(ui.text_commands[0].align, TextAlign::Center));
    }
}
