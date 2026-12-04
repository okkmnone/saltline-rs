//! Procedural freight markings and yard sign decals.

use engine::{
    math::Vector2,
    world::scene::{Color, TextureSource},
};

const WIDTH: usize = 256;
const ROW_HEIGHT: usize = 64;
const ROWS: usize = 32;
const WHITE: u32 = 0xe2_df_d5;
const BLACK: u32 = 0x18_18_1a;
const NAVY: u32 = 0x18_26_3a;
const ORANGE: u32 = 0xce_64_1e;
const YELLOW: u32 = 0xde_ac_1e;

const BRANDS: [(&str, &str, u32, u32); 4] = [
    ("NORDKAP LINE", "ARCTIC ATLANTIC FEEDER", WHITE, WHITE),
    ("TERN OCEANIC", "CONTAINER SERVICES", WHITE, ORANGE),
    ("AUREL PACIFIC", "DEEP SEA REEFER BULK", NAVY, NAVY),
    ("HOLMGARD", "INTERMODAL FREIGHT", WHITE, YELLOW),
];
const SERIES: [&str; 6] = [
    "SLTU 482915 7",
    "HBMU 307144 2",
    "NRDU 665201 9",
    "OKTU 119873 4",
    "VSLU 850362 1",
    "TQLU 274590 6",
];

pub fn atlas() -> TextureSource {
    let mut pixels = vec![0; WIDTH * ROWS * ROW_HEIGHT * 4];
    for (slot, pixels) in pixels
        .as_chunks_mut::<{ WIDTH * ROW_HEIGHT * 4 }>()
        .0
        .iter_mut()
        .enumerate()
    {
        let mut row = AtlasRow(pixels);
        if let Some(&(title, subtitle, ink, accent)) = BRANDS.get(slot) {
            row.brand(slot, title, subtitle, ink, accent);
        } else if let Some(&text) = SERIES.get(slot - BRANDS.len()) {
            row.text(text, [10, 11, 236, 42], WHITE, true);
        } else if let Some(&text) = ["22G1", "42G1", "45G1"].get(slot - 10) {
            row.text(text, [10, 11, 236, 42], WHITE, true);
        } else if let Some(&text) = ["LANE 1", "LANE 2", "LANE 3"].get(slot - 13) {
            row.text(text, [14, 10, 228, 44], BLACK, true);
        } else if (16..20).contains(&slot) {
            row.road_symbol(slot);
        } else if let Some(&text) = [
            "HI-VIS AND HELMET",
            "AUTOMATED VEHICLES",
            "KEEP CLEAR",
            "AUTHORISED PERSONNEL ONLY",
        ]
        .get(slot - 20)
        {
            row.text(text, [6, 18, 244, 28], BLACK, false);
        }
        row.distress(slot as u32);
    }
    TextureSource {
        width: WIDTH as u32,
        height: (ROW_HEIGHT * ROWS) as u32,
        pixels,
    }
}

struct AtlasRow<'a>(&'a mut [u8]);

impl AtlasRow<'_> {
    fn paint(&mut self, x: usize, y: usize, rgb: [u8; 3], alpha: u8) {
        let p = (y * WIDTH + x) * 4;
        for (dst, src) in self.0[p..p + 3].iter_mut().zip(rgb) {
            *dst = ((u16::from(src) * u16::from(alpha)
                + u16::from(*dst) * u16::from(255 - alpha)
                + 127)
                / 255) as u8;
        }
        self.0[p + 3] = alpha.saturating_add(
            ((u16::from(self.0[p + 3]) * u16::from(255 - alpha) + 127) / 255) as u8,
        );
    }

    fn text(&mut self, value: &str, [x, y, w, h]: [usize; 4], ink: u32, stencil: bool) {
        let rgb = ink_rgb(ink);
        let count = value.len();
        let width = count * 6 - 1;
        let glyphs: Vec<_> = value.chars().map(super::stencil::glyph).collect();
        for dy in 0..h {
            for dx in 0..w {
                let font_x = dx * width / w;
                let column = font_x % 6;
                if column == 5
                    || (stencil
                        && dx * width % (6 * w) >= 2 * w + w / 3
                        && dx * width % (6 * w) < 2 * w + w / 2)
                {
                    continue;
                }
                if let Some(rows) = glyphs[font_x / 6]
                    && rows[dy * 7 / h] & (1 << (4 - column)) != 0
                {
                    self.paint(x + dx, y + dy, rgb, 255);
                }
            }
        }
    }

    /// Source hazard and gate decals, sampled in normalized square coordinates
    /// despite the shared wide atlas row. No protruding mesh lettering.
    fn road_symbol(&mut self, slot: usize) {
        if slot == 18 {
            let ink = ink_rgb(YELLOW);
            for y in 6..58 {
                for x in 6..250 {
                    let border = !(11..245).contains(&x) || !(10..54).contains(&y);
                    if border && !(60..66).contains(&x) && !(190..196).contains(&x) {
                        self.paint(x, y, ink, 255);
                    }
                }
            }
            self.text("BERTH 4", [18, 15, 220, 34], YELLOW, false);
            return;
        }
        let bolt = [
            [12., -58.],
            [-24., 4.],
            [-3., 4.],
            [-16., 50.],
            [26., -14.],
            [5., -14.],
            [22., -58.],
        ];
        for y in 2..ROW_HEIGHT - 2 {
            for x in 0..WIDTH {
                let u = (x as f32 + 0.5) / WIDTH as f32;
                let v = (y as f32 + 0.5) / ROW_HEIGHT as f32;
                let color = if slot == 17 {
                    let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                    if r > 112.0 / 256.0 {
                        continue;
                    }
                    if r > 102.0 / 256.0
                        || ((52.0 / 256.0..204.0 / 256.0).contains(&u)
                            && (106.0 / 256.0..150.0 / 256.0).contains(&v))
                    {
                        WHITE
                    } else {
                        0xba2723
                    }
                } else {
                    let edge = (u - 0.5).abs() - (v - 0.12) * 0.8 / 1.44;
                    if v < 0.07 || v > 0.895 || edge > 0.052 {
                        continue;
                    }
                    if v < 0.15 || v > 0.81 || edge > -0.022 {
                        BLACK
                    } else {
                        let black = if slot == 16 {
                            let p = [(u - 0.5) * 256.0, (v - 0.56) * 256.0];
                            let mut inside = false;
                            for i in 0..bolt.len() {
                                let a = bolt[i];
                                let b = bolt[(i + 1) % bolt.len()];
                                if (a[1] > p[1]) != (b[1] > p[1])
                                    && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
                                {
                                    inside = !inside;
                                }
                            }
                            inside
                        } else {
                            ((0.34..0.62).contains(&v)
                                && (u - 0.5).abs() < (13.0 - 6.0 * (v - 0.34) / 0.28) / 256.0)
                                || (u - 0.5).powi(2) + (v - 0.715).powi(2)
                                    < (11.0_f32 / 256.0).powi(2)
                        };
                        if black { BLACK } else { YELLOW }
                    }
                };
                self.paint(x, y, ink_rgb(color), 255);
            }
        }
    }

    fn brand(&mut self, slot: usize, title: &str, subtitle: &str, ink: u32, accent: u32) {
        let symbol = ink_rgb(if slot == 1 { accent } else { ink });
        for y in 7..57 {
            for x in 8..68 {
                let point = Vector2::new((x as f32 - 38.4) / 29.18, (y as f32 - 32.0) / 24.32);
                let hits = [
                    Vector2::new(-0.25, -0.25),
                    Vector2::new(0.25, -0.25),
                    Vector2::new(-0.25, 0.25),
                    Vector2::new(0.25, 0.25),
                ]
                .into_iter()
                .filter(|sample| logo(slot, point + *sample / Vector2::new(29.18, 24.32)))
                .count();
                if hits > 0 {
                    self.paint(x, y, symbol, (255 * hits / 4) as u8);
                }
            }
        }
        let title_width = (title.len() * 11).min(175);
        self.text(title, [77, 19, title_width, 20], ink, false);
        let line = ink_rgb(accent);
        for y in 43..45 {
            for x in 77..247 {
                self.paint(x, y, line, 255);
            }
        }
        self.text(
            subtitle,
            [77, 48, (subtitle.len() * 6).min(170), 7],
            ink,
            false,
        );
    }

    fn distress(&mut self, slot: u32) {
        let mut rng = super::source_random::SourceRandom::new(90_217 + slot * 613);
        for pixel in self.0.as_chunks_mut::<4>().0 {
            let roll = rng.next_bits() >> 24;
            if roll < 55 {
                for channel in pixel {
                    *channel = (u32::from(*channel) * (96 + roll * 2) / 255) as u8;
                }
            }
        }
    }
}

fn ink_rgb(hex: u32) -> [u8; 3] {
    let color = Color::srgb_hex(hex);
    std::array::from_fn(|i| (color.0[i] * 255.0).round() as u8)
}

fn logo(slot: usize, p: Vector2) -> bool {
    let x = p.x.abs();
    let y = p.y;
    match slot {
        0 => {
            let circle = (p.length() - 0.92).abs() < 0.065 && p.x < y.abs();
            let needle = x < 0.26 * (1.0 + if y < 0.0 { y / 1.08 } else { -y / 0.62 });
            let tail = p.x > 0.5 && p.x < 1.12 && y.abs() < (p.x - 0.5) * 0.16;
            circle || needle || tail
        }
        1 => {
            let wave = 0.35 - 0.60 * x.powf(1.6);
            x < 1.05 && ((y - wave + 0.35).abs() < 0.13 || (y - wave - 0.20).abs() < 0.11)
        }
        2 => {
            let q = p - Vector2::new(0.0, 0.25);
            let length = q.length();
            let angle = (q.y.atan2(q.x) + std::f32::consts::PI) * (7.0 / std::f32::consts::PI);
            (q.y < 0.0
                && (length < 0.55
                    || ((0.7..1.05).contains(&length) && (angle.fract() - 0.5).abs() < 0.10)))
                || (x < 1.05 && (0.42..0.55).contains(&y))
                || (x < 0.8 && (0.68..0.78).contains(&y))
        }
        _ => x < 1.0 && y.abs() < 1.0 && (x > 0.5 || y.abs() < 0.20),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freight_atlas_has_distinct_source_variants_and_clear_mip_gutters() {
        let texture = atlas();
        assert!(texture.is_valid());
        let rows = texture
            .pixels
            .as_chunks::<{ WIDTH * ROW_HEIGHT * 4 }>()
            .0
            .iter();
        for (slot, row) in rows.enumerate() {
            assert!(row[..WIDTH * 4].iter().all(|&c| c == 0));
            assert!(row[row.len() - WIDTH * 4..].iter().all(|&c| c == 0));
            let coverage = row.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
            if slot < 24 {
                assert!(coverage > 300, "atlas row {slot}");
            } else {
                assert_eq!(coverage, 0);
            }
        }
        assert_ne!(
            &texture.pixels[..WIDTH * ROW_HEIGHT * 4],
            &texture.pixels[WIDTH * ROW_HEIGHT * 4..2 * WIDTH * ROW_HEIGHT * 4]
        );
    }
}
