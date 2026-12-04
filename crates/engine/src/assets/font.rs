//! CJK-compatible Windows system font rasterizer and reusable glyph atlas.
//! Font bytes are read from Windows at runtime and are never embedded in the executable.
use crate::presentation::ui::{TextAlign, TextCommand, Ui};
use ab_glyph::{Font, FontVec, Glyph, PxScale, ScaleFont, point};
use std::{collections::HashMap, path::PathBuf};

pub const ATLAS_SIZE: u32 = 2048;

/// A textured UI glyph vertex with an alpha mask sample.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TextVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy)]
struct GlyphEntry {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    offset_x: f32,
    offset_y: f32,
    advance: f32,
}

/// Texture data and glyph metrics; the WGPU backend owns the GPU texture.
pub struct FontAtlas {
    font: FontVec,
    font_path: PathBuf,
    pixels: Vec<u8>,
    glyphs: HashMap<(char, u16), GlyphEntry>,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    dirty: bool,
}

impl FontAtlas {
    /// Locate a Windows 10/11 CJK font, then common Latin system fallbacks.
    /// Missing, unreadable or malformed fonts disable glyph rendering without
    /// ever preventing the game window from opening.
    pub fn windows() -> Option<Self> {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let fonts = windir.join("Fonts");
        let candidates = [
            "msyh.ttc",
            "msyhbd.ttc",
            "simhei.ttf",
            "simsun.ttc",
            "simkai.ttf",
            "meiryo.ttc",
            "malgun.ttf",
            "segoeui.ttf",
            "arial.ttf",
        ];
        let (font, chosen) = candidates.into_iter().find_map(|file| {
            let path = fonts.join(file);
            let bytes = std::fs::read(&path).ok()?;
            let font = FontVec::try_from_vec_and_index(bytes, 0).ok()?;
            Some((font, path))
        })?;
        Some(Self {
            font,
            font_path: chosen,
            pixels: vec![0; ATLAS_SIZE as usize * ATLAS_SIZE as usize],
            glyphs: HashMap::new(),
            cursor_x: 1,
            cursor_y: 1,
            row_height: 0,
            dirty: true,
        })
    }
    pub fn font_path(&self) -> &std::path::Path {
        &self.font_path
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn take_dirty(&mut self) -> bool {
        std::mem::replace(&mut self.dirty, false)
    }
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    fn glyph(&mut self, ch: char, size: u16) -> GlyphEntry {
        if let Some(glyph) = self.glyphs.get(&(ch, size)).copied() {
            return glyph;
        }
        let scale = PxScale::from(size as f32);
        let scaled = self.font.as_scaled(scale);
        let id = scaled.glyph_id(ch);
        let id = if id.0 == 0 && !ch.is_whitespace() {
            scaled.glyph_id('?')
        } else {
            id
        };
        let advance = scaled.h_advance(id);
        let ascent = scaled.ascent();
        let outline = self.font.outline_glyph(Glyph {
            id,
            scale,
            position: point(0.0, ascent),
        });
        let mut entry = GlyphEntry {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            offset_x: 0.0,
            offset_y: 0.0,
            advance,
        };
        if let Some(outline) = outline {
            let bounds = outline.px_bounds();
            let w = bounds.width().ceil().max(0.0) as u32;
            let h = bounds.height().ceil().max(0.0) as u32;
            if w > 0 && h > 0 {
                if self.cursor_x + w + 2 >= ATLAS_SIZE {
                    self.cursor_x = 1;
                    self.cursor_y += self.row_height + 2;
                    self.row_height = 0;
                }
                if self.cursor_y + h + 2 >= ATLAS_SIZE || w + 2 >= ATLAS_SIZE {
                    self.glyphs.insert((ch, size), entry);
                    return entry;
                }
                let gx = self.cursor_x;
                let gy = self.cursor_y;
                outline.draw(|x, y, coverage| {
                    let index = ((gy + y) * ATLAS_SIZE + gx + x) as usize;
                    self.pixels[index] = (coverage * 255.0).round() as u8;
                });
                entry.x = gx;
                entry.y = gy;
                entry.w = w;
                entry.h = h;
                entry.offset_x = bounds.min.x;
                entry.offset_y = bounds.min.y;
                self.cursor_x += w + 2;
                self.row_height = self.row_height.max(h);
                self.dirty = true;
            }
        }
        self.glyphs.insert((ch, size), entry);
        entry
    }

    fn draw_command(&mut self, cmd: &TextCommand, w: f32, h: f32, vertices: &mut Vec<TextVertex>) {
        // Reusable title-scale UI glyphs (up to the reference 208px hero) must
        // not be silently reduced to 120px; game-owned widgets choose scale.
        let font_px = (cmd.scale * 8.0).round().clamp(8.0, 208.0) as u16;
        let glyphs = cmd
            .text
            .chars()
            .map(|c| self.glyph(c, font_px))
            .collect::<Vec<_>>();
        let width = glyphs.iter().map(|g| g.advance).sum::<f32>();
        let mut x = match cmd.align {
            TextAlign::Left => cmd.x,
            TextAlign::Center => cmd.x - width * 0.5,
            TextAlign::Right => cmd.x - width,
        };
        let tint = [cmd.color.0[0], cmd.color.0[1], cmd.color.0[2], 1.0];
        for glyph in glyphs {
            if glyph.w > 0 && glyph.h > 0 {
                let l = (x + glyph.offset_x) / w * 2.0 - 1.0;
                let r = (x + glyph.offset_x + glyph.w as f32) / w * 2.0 - 1.0;
                let top = 1.0 - (cmd.y + glyph.offset_y) / h * 2.0;
                let bottom = 1.0 - (cmd.y + glyph.offset_y + glyph.h as f32) / h * 2.0;
                let u0 = glyph.x as f32 / ATLAS_SIZE as f32;
                let v0 = glyph.y as f32 / ATLAS_SIZE as f32;
                let u1 = (glyph.x + glyph.w) as f32 / ATLAS_SIZE as f32;
                let v1 = (glyph.y + glyph.h) as f32 / ATLAS_SIZE as f32;
                for (pos, uv) in [
                    ([l, top], [u0, v0]),
                    ([l, bottom], [u0, v1]),
                    ([r, bottom], [u1, v1]),
                    ([l, top], [u0, v0]),
                    ([r, bottom], [u1, v1]),
                    ([r, top], [u1, v0]),
                ] {
                    vertices.push(TextVertex {
                        pos,
                        uv,
                        color: tint,
                    });
                }
            }
            x += glyph.advance;
        }
    }

    pub fn prepare(&mut self, ui: &Ui) -> Vec<TextVertex> {
        let mut vertices = Vec::new();
        for command in &ui.text_commands {
            self.draw_command(command, ui.width, ui.height, &mut vertices);
        }
        vertices
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::world::scene::Color;
    #[test]
    fn windows_cjk_glyphs_rasterize_without_embedding_fonts() {
        let Some(mut atlas) = FontAtlas::windows() else {
            return;
        };
        let mut ui = Ui::new(1280, 720);
        ui.text("盐线 港务局", 12.0, 12.0, 3.0, Color::hex(0xffffff));
        let vertices = atlas.prepare(&ui);
        assert!(vertices.len() >= 30);
        assert!(atlas.pixels.iter().any(|&pixel| pixel > 0));
        assert!(atlas.font_path().is_file());
        assert!(atlas.take_dirty());
        let _ = atlas.prepare(&ui);
        assert!(!atlas.take_dirty());
    }
}
