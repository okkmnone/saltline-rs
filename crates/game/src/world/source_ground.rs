//! Procedural ground textures ported from the browser Rb()/Cb()/Pb() generators.
//! No image assets are loaded; the deterministic CPU output is uploaded as RGBA8.

use engine::world::scene::TextureSource;

pub(crate) struct GroundTextures {
    pub(crate) mask: TextureSource,
    pub(crate) detail: TextureSource,
    pub(crate) detail_normal: TextureSource,
    pub(crate) marks: TextureSource,
}

fn source_hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (seed as u32).wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / 4_294_967_296.0
}
fn value_noise(x: f32, y: f32, seed: i32, wrap: i32) -> f32 {
    let mut ix = x.floor() as i32;
    let mut iy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    if wrap > 0 {
        ix = ix.rem_euclid(wrap);
        iy = iy.rem_euclid(wrap);
    }
    let index = |a: i32, b: i32| {
        if wrap > 0 {
            (a.rem_euclid(wrap), b.rem_euclid(wrap))
        } else {
            (a, b)
        }
    };
    let (x0, y0) = index(ix, iy);
    let (x1, y1) = index(ix + 1, iy + 1);
    let a = source_hash(x0, y0, seed);
    let b = source_hash(x1, y0, seed);
    let c = source_hash(x0, y1, seed);
    let d = source_hash(x1, y1, seed);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy
}
fn fbm(mut x: f32, mut y: f32, seed: i32, octaves: usize, mut wrap: i32) -> f32 {
    let mut value = 0.0;
    let mut amplitude = 0.5;
    let mut total = 0.0;
    for octave in 0..octaves {
        value += amplitude * value_noise(x, y, seed + octave as i32 * 17, wrap);
        total += amplitude;
        x *= 2.0;
        y *= 2.0;
        wrap *= 2;
        amplitude *= 0.5;
    }
    value / total.max(1e-6)
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn source_mask(resolution: u32) -> TextureSource {
    TextureSource {
        width: resolution,
        height: resolution,
        pixels: super::ground_mask::rgba_mask(resolution),
    }
}

fn source_detail(resolution: u32) -> (TextureSource, TextureSource) {
    let len = resolution as usize * resolution as usize;
    let mut detail = vec![0_u8; len * 4];
    let mut height_a = vec![0.0_f32; len];
    let mut height_b = vec![0.0_f32; len];
    for row in 0..resolution as usize {
        for col in 0..resolution as usize {
            let u = col as f32 / resolution as f32;
            let v = row as f32 / resolution as f32;
            let h =
                fbm(u * 96.0, v * 96.0, 3, 2, 96) * 0.6 + fbm(u * 40.0, v * 40.0, 9, 2, 40) * 0.4;
            let coarse = fbm(u * 6.0, v * 6.0, 21, 4, 6);
            let px = (fbm(u * 8.0, v * 8.0, 31, 2, 8) - 0.5) * 0.25;
            let py = (fbm(u * 8.0, v * 8.0, 37, 2, 8) - 0.5) * 0.25;
            let grain = 1.0 - (2.0 * fbm((u + px) * 5.0, (v + py) * 5.0, 43, 3, 5) - 1.0).abs();
            let micro = fbm(u * 28.0, v * 28.0, 51, 3, 28);
            let at = row * resolution as usize + col;
            height_a[at] = h;
            height_b[at] = fbm(u * 9.0, v * 9.0, 71, 4, 9);
            detail[at * 4..at * 4 + 4].copy_from_slice(&[
                to_u8(h),
                to_u8(coarse),
                to_u8(grain),
                to_u8(micro),
            ]);
        }
    }
    let wrap = |value: isize| value.rem_euclid(resolution as isize) as usize;
    let mut normal = vec![0_u8; len * 4];
    for row in 0..resolution as usize {
        for col in 0..resolution as usize {
            let at = row * resolution as usize + col;
            let left = wrap(col as isize - 1);
            let right = wrap(col as isize + 1);
            let up = wrap(row as isize - 1);
            let down = wrap(row as isize + 1);
            let dx = (height_a[row * resolution as usize + right]
                - height_a[row * resolution as usize + left])
                * 2.2;
            let dy = (height_a[down * resolution as usize + col]
                - height_a[up * resolution as usize + col])
                * 2.2;
            let dx2 = (height_b[row * resolution as usize + wrap(col as isize + 2)]
                - height_b[row * resolution as usize + wrap(col as isize - 2)])
                * 9.0;
            let dy2 = (height_b[wrap(row as isize + 2) * resolution as usize + col]
                - height_b[wrap(row as isize - 2) * resolution as usize + col])
                * 9.0;
            normal[at * 4..at * 4 + 4].copy_from_slice(&[
                to_u8(0.5 - dx),
                to_u8(0.5 - dy),
                to_u8(0.5 - dx2),
                to_u8(0.5 - dy2),
            ]);
        }
    }
    (
        TextureSource {
            width: resolution,
            height: resolution,
            pixels: detail,
        },
        TextureSource {
            width: resolution,
            height: resolution,
            pixels: normal,
        },
    )
}

#[derive(Clone, Copy)]
struct MarkLine {
    a: [f32; 2],
    b: [f32; 2],
    width: f32,
    channel: usize,
    opacity: f32,
}
struct MarksRaster {
    resolution: usize,
    pixels: Vec<u8>,
}
impl MarksRaster {
    fn new(resolution: usize) -> Self {
        Self {
            resolution,
            pixels: vec![0; resolution * resolution * 4],
        }
    }

    fn pixel_scale(&self) -> f32 {
        70.0 / self.resolution as f32
    }

    fn world_at(&self, x: usize, y: usize) -> [f32; 2] {
        [
            -40.0 + (x as f32 + 0.5) * 70.0 / self.resolution as f32,
            -30.0 + (y as f32 + 0.5) * 60.0 / self.resolution as f32,
        ]
    }

    fn add(&mut self, x: usize, y: usize, channel: usize, coverage: f32) {
        let at = (y * self.resolution + x) * 4;
        let value = (coverage.clamp(0.0, 1.0) * 255.0 + 0.5) as u16;
        self.pixels[at + channel] = (u16::from(self.pixels[at + channel]) + value).min(255) as u8;
        self.pixels[at + 3] = self.pixels[at + 3].max(value.min(255) as u8);
    }

    fn line(&mut self, line: MarkLine) {
        let px = self.pixel_scale();
        let radius = line.width * 0.5 + px * 0.8;
        let min_x = line.a[0].min(line.b[0]) - radius;
        let max_x = line.a[0].max(line.b[0]) + radius;
        let min_y = line.a[1].min(line.b[1]) - radius;
        let max_y = line.a[1].max(line.b[1]) + radius;
        let x0 = (((min_x + 40.0) / 70.0) * self.resolution as f32)
            .floor()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let x1 = (((max_x + 40.0) / 70.0) * self.resolution as f32)
            .ceil()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let y0 = (((min_y + 30.0) / 60.0) * self.resolution as f32)
            .floor()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let y1 = (((max_y + 30.0) / 60.0) * self.resolution as f32)
            .ceil()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let dx = line.b[0] - line.a[0];
        let dy = line.b[1] - line.a[1];
        let length2 = dx * dx + dy * dy;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = self.world_at(x, y);
                let t = if length2 > 1e-8 {
                    (((p[0] - line.a[0]) * dx + (p[1] - line.a[1]) * dy) / length2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let qx = line.a[0] + dx * t;
                let qy = line.a[1] + dy * t;
                let distance = ((p[0] - qx).powi(2) + (p[1] - qy).powi(2)).sqrt();
                let coverage = ((radius - distance) / px).clamp(0.0, 1.0) * line.opacity;
                if coverage > 0.0 {
                    self.add(x, y, line.channel, coverage);
                }
            }
        }
    }

    fn dashed_line(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        width: f32,
        channel: usize,
        pattern: &[f32],
    ) {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length = (dx * dx + dy * dy).sqrt();
        if length <= 1e-5 {
            return;
        }
        let mut distance = 0.0;
        let mut index = 0;
        while distance < length {
            let step = pattern[index % pattern.len()];
            if index % 2 == 0 {
                let end = (distance + step).min(length);
                let t0 = distance / length;
                let t1 = end / length;
                self.line(MarkLine {
                    a: [a[0] + dx * t0, a[1] + dy * t0],
                    b: [a[0] + dx * t1, a[1] + dy * t1],
                    width,
                    channel,
                    opacity: 1.0,
                });
            }
            distance += step;
            index += 1;
        }
    }

    fn rect_outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, channel: usize) {
        self.line(MarkLine {
            a: [x0, y0],
            b: [x1, y0],
            width,
            channel,
            opacity: 1.0,
        });
        self.line(MarkLine {
            a: [x1, y0],
            b: [x1, y1],
            width,
            channel,
            opacity: 1.0,
        });
        self.line(MarkLine {
            a: [x1, y1],
            b: [x0, y1],
            width,
            channel,
            opacity: 1.0,
        });
        self.line(MarkLine {
            a: [x0, y1],
            b: [x0, y0],
            width,
            channel,
            opacity: 1.0,
        });
    }

    fn rect_fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, channel: usize) {
        let min_x = (((x0 + 40.0) / 70.0) * self.resolution as f32)
            .floor()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let max_x = (((x1 + 40.0) / 70.0) * self.resolution as f32)
            .ceil()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let min_y = (((y0 + 30.0) / 60.0) * self.resolution as f32)
            .floor()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        let max_y = (((y1 + 30.0) / 60.0) * self.resolution as f32)
            .ceil()
            .clamp(0.0, self.resolution as f32 - 1.0) as usize;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                self.add(x, y, channel, 1.0);
            }
        }
    }

    fn polygon(&mut self, vertices: &[[f32; 2]], channel: usize) {
        let bounds = |axis: usize, origin: f32, span: f32| {
            let index = |coordinate: f32| {
                ((coordinate - origin) / span * self.resolution as f32)
                    .floor()
                    .clamp(0.0, self.resolution as f32 - 1.0) as usize
            };
            let mut edges = vertices.iter().map(|point| point[axis]);
            let first = edges.next().expect("mark polygon vertices");
            let (min, max) = edges.fold((first, first), |(min, max), v| (min.min(v), max.max(v)));
            index(min)..=index(max)
        };
        let columns = bounds(0, -40.0, 70.0);
        for y in bounds(1, -30.0, 60.0) {
            for x in columns.clone() {
                let [px, py] = self.world_at(x, y);
                let mut inside = false;
                for (&a, &b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
                    if (a[1] > py) != (b[1] > py)
                        && px < a[0] + (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1])
                    {
                        inside = !inside;
                    }
                }
                if inside {
                    self.add(x, y, channel, 1.0);
                }
            }
        }
    }

    fn quadratic(
        &mut self,
        a: [f32; 2],
        control: [f32; 2],
        b: [f32; 2],
        width: f32,
        channel: usize,
        opacity: f32,
    ) {
        let mut previous = a;
        for step in 1..=24 {
            let t = step as f32 / 24.0;
            let u = 1.0 - t;
            let current = [
                u * u * a[0] + 2.0 * u * t * control[0] + t * t * b[0],
                u * u * a[1] + 2.0 * u * t * control[1] + t * t * b[1],
            ];
            self.line(MarkLine {
                a: previous,
                b: current,
                width,
                channel,
                opacity,
            });
            previous = current;
        }
    }

    fn text(
        &mut self,
        text: &str,
        center_x: f32,
        baseline_y: f32,
        height: f32,
        channel: usize,
        angle: f32,
    ) {
        let scale = height / 7.0;
        let glyph_width = 5.0 * scale;
        let spacing = 1.3 * scale;
        let chars: Vec<char> = text.chars().collect();
        let total =
            chars.len() as f32 * glyph_width + (chars.len().saturating_sub(1)) as f32 * spacing;
        let mut x = center_x - total * 0.5;
        for ch in chars {
            if ch == ' ' {
                x += glyph_width * 0.65;
                continue;
            }
            if let Some(rows) = super::stencil::glyph(ch) {
                for (row, bits) in rows.iter().enumerate() {
                    for col in 0..5 {
                        if bits & (1 << (4 - col)) != 0 {
                            let x0 = x + col as f32 * scale;
                            let y0 = baseline_y - height * 0.5 + row as f32 * scale;
                            let rotate = |px: f32, py: f32| {
                                let dx = px - center_x;
                                let dy = py - baseline_y;
                                [
                                    center_x + dx * angle.cos() - dy * angle.sin(),
                                    baseline_y + dx * angle.sin() + dy * angle.cos(),
                                ]
                            };
                            let a = rotate(x0, y0);
                            let b = rotate(x0 + scale * 0.88, y0 + scale * 0.88);
                            self.rect_fill(
                                a[0].min(b[0]),
                                a[1].min(b[1]),
                                a[0].max(b[0]),
                                a[1].max(b[1]),
                                channel,
                            );
                        }
                    }
                }
            }
            x += glyph_width + spacing;
        }
    }

    fn finish(self) -> TextureSource {
        TextureSource {
            width: self.resolution as u32,
            height: self.resolution as u32,
            pixels: self.pixels,
        }
    }
}

fn source_marks(resolution: usize) -> TextureSource {
    let mut marks = MarksRaster::new(resolution);
    let red = 0;
    let green = 1;
    let blue = 2;
    for (a, b, w, c) in [
        ([-25.6, 3.6], [16.2, 3.6], 0.15, red),
        ([-25.6, 8.4], [-5.6, 8.4], 0.15, red),
        ([10.4, 8.4], [16.2, 8.4], 0.15, red),
        ([-23.0, 14.0], [16.2, 14.0], 0.15, red),
        ([-23.0, 18.6], [16.2, 18.6], 0.15, red),
        ([-23.0, -3.6], [16.2, -3.6], 0.12, red),
        ([-23.0, 0.56], [16.2, 0.56], 0.12, red),
        ([-23.0, 24.2], [16.2, 24.2], 0.12, red),
        ([-37.5, 2.6], [-26.4, 2.6], 0.15, green),
        ([-37.5, 9.2], [-26.4, 9.2], 0.15, green),
    ] {
        marks.line(MarkLine {
            a,
            b,
            width: w,
            channel: c,
            opacity: 1.0,
        });
    }
    marks.dashed_line([-24.0, 6.0], [-3.0, 6.0], 0.12, green, &[3.0, 4.5]);
    marks.dashed_line([6.0, 6.0], [15.5, 6.0], 0.12, green, &[3.0, 4.5]);
    marks.dashed_line([-23.0, 16.3], [15.5, 16.3], 0.10, green, &[2.0, 6.0]);
    marks.rect_fill(-26.2, 3.6, -25.75, 8.4, green);
    // Browser Pb(): channel a (green) is white paint, including the crossing.
    for step in 0..7 {
        let z = 2.75 + step as f32;
        marks.rect_fill(-31.2, z, -28.2, z + 0.5, green);
    }
    for (a, b) in [
        ([-30.4, 2.6], [-30.4, -10.2]),
        ([-29.0, 2.6], [-29.0, -8.8]),
        ([-30.4, -10.2], [-7.0, -10.2]),
        ([-29.0, -8.8], [-7.0, -8.8]),
    ] {
        marks.line(MarkLine {
            a,
            b,
            width: 0.12,
            channel: green,
            opacity: 1.0,
        });
    }
    // Source Pb() direction arrows.
    for (x, y, sign) in [
        (-14.0, 4.7, 1.0),
        (13.0, 7.3, -1.0),
        (-16.0, 15.2, 1.0),
        (2.0, 17.5, -1.0),
    ] {
        let arrow = [
            [-1.6, -0.14],
            [0.5, -0.14],
            [0.5, -0.5],
            [1.7, 0.0],
            [0.5, 0.5],
            [0.5, 0.14],
            [-1.6, 0.14],
        ];
        marks.polygon(&arrow.map(|[dx, dy]| [x + dx * sign, y + dy]), green);
    }
    // Source fR() arrow decal. Rasterize its original cutout in the wet paint channel.
    let gate_decal = |x: f32, y: f32| {
        [
            -30.5 + (x - 192.0) * (2.2 / 384.0),
            6.0 + (y - 96.0) * (1.1 / 192.0),
        ]
    };
    for (start, end) in [(20.0, 118.0), (127.0, 226.0)] {
        let [x0, y0] = gate_decal(start, 68.0);
        let [x1, y1] = gate_decal(end, 124.0);
        marks.rect_fill(x0, y0, x1, y1, green);
    }
    let gate_head = [[226.0, 22.0], [232.0, 25.2], [232.0, 166.8], [226.0, 170.0]];
    let gate_tip = [[239.0, 29.0], [364.0, 96.0], [239.0, 163.0]];
    for part in [gate_head.as_slice(), gate_tip.as_slice()] {
        let points: Vec<_> = part.iter().map(|&[x, y]| gate_decal(x, y)).collect();
        marks.polygon(&points, green);
    }
    use std::f32::consts::{FRAC_PI_2, PI};
    marks.text("SLOW", -21.4, 6.0, 1.7, green, FRAC_PI_2);
    marks.text("10", -19.0, 6.0, 1.8, green, FRAC_PI_2);
    for (z0, z1, label, label_z, angle, skip_middle) in [
        (-6.34, -3.9, "D0", -2.9, PI, false),
        (0.86, 3.3, "C0", -0.15, 0.0, false),
        (8.7, 13.64, "B0", 14.75, PI, true),
        (18.9, 23.84, "A0", 17.85, 0.0, false),
    ] {
        for (index, (x0, x1)) in [(-22.5, -10.3), (-5.3, 6.9), (10.5, 16.6)]
            .into_iter()
            .enumerate()
        {
            if skip_middle && index == 1 {
                continue;
            }
            let columns = if index == 2 { 1 } else { 2 };
            let rows = if z1 - z0 > 4.0 { 2 } else { 1 };
            for column in 0..columns {
                for row in 0..rows {
                    marks.rect_outline(
                        x0 + (x1 - x0) * column as f32 / columns as f32 - 0.12,
                        z0 + (z1 - z0) * row as f32 / rows as f32 - 0.12,
                        x0 + (x1 - x0) * (column + 1) as f32 / columns as f32 + 0.12,
                        z0 + (z1 - z0) * (row + 1) as f32 / rows as f32 + 0.12,
                        0.1,
                        green,
                    );
                }
            }
            marks.text(
                &format!("{label}{}", index + 1),
                (x0 + x1) * 0.5,
                label_z,
                0.85,
                red,
                angle,
            );
        }
    }
    marks.text("KEEP CLEAR", 1.5, 10.6, 0.62, red, 0.0);
    marks.text("KEEP CLEAR", 17.4, -19.5, 0.8, red, FRAC_PI_2);
    marks.text("BERTH 4", 23.5, 21.6, 1.9, green, 0.0);
    marks.text("BERTH 4", 23.5, -7.7, 1.7, green, PI);
    for index in 0..6 {
        marks.text(
            &(400 + index * 5).to_string(),
            26.9,
            -25.0 + index as f32 * 9.0,
            0.5,
            green,
            FRAC_PI_2,
        );
    }

    // Browser Pb()'s seeded 90210 family of four parallel quadratic tire tracks.
    let mut random_source = super::source_random::SourceRandom::new(90210);
    let mut random = || random_source.range(0.0, 1.0) as f32;
    for _ in 0..46 {
        let lane = if random() < 0.68 { 6.0 } else { 16.3 };
        let start_y = lane + (random() - 0.5) * 2.6;
        let start_x = -36.0 + random() * 40.0;
        let length = 8.0 + random() * 26.0;
        let end_x = (start_x + length).min(28.0);
        let end_y = start_y + (random() - 0.5) * 1.6;
        let curve = (random() - 0.5) * 1.4;
        let opacity = 0.1 + random() * 0.22;
        for wheel in [-0.95, 0.95] {
            for track in [-0.16, 0.16] {
                let offset = wheel + track;
                marks.quadratic(
                    [start_x, start_y + offset],
                    [
                        (start_x + end_x) * 0.5,
                        (start_y + end_y) * 0.5 + curve + offset,
                    ],
                    [end_x, end_y + offset],
                    0.26,
                    blue,
                    opacity,
                );
            }
        }
    }
    for _ in 0..12 {
        let lane = if random() < 0.5 { 6.0 } else { 16.3 };
        let sign = if random() < 0.5 { -1.0 } else { 1.0 };
        let opacity = 0.12 + random() * 0.2;
        let start_x = 10.0 + random() * 4.0;
        let start_y = lane + (random() - 0.5) * 2.0;
        let control_x = 21.0 + random() * 3.0;
        let end_x = 22.0 + random() * 4.0;
        let end_y = lane + sign * (8.0 + random() * 10.0);
        marks.quadratic(
            [start_x, start_y],
            [control_x, lane],
            [end_x, end_y],
            0.30,
            blue,
            opacity,
        );
    }
    for _ in 0..60 {
        let x = -34.0 + random() * 62.0;
        let y = -8.0 + random() * 34.0;
        let length = 0.6 + random() * 2.5;
        let angle = (random() - 0.5) * 0.5;
        let opacity = 0.15 + random() * 0.3;
        marks.line(MarkLine {
            a: [x, y],
            b: [x + angle.cos() * length, y + angle.sin() * length],
            width: 0.12 + random() * 0.2,
            channel: blue,
            opacity,
        });
    }
    marks.finish()
}

pub(crate) fn generate(high_quality: bool) -> GroundTextures {
    let mask_resolution = if high_quality { 1024 } else { 512 };
    let detail_resolution = if high_quality { 512 } else { 256 };
    let mark_resolution = if high_quality { 2048 } else { 1024 };
    let (detail, detail_normal) = source_detail(detail_resolution);
    GroundTextures {
        mask: source_mask(mask_resolution),
        detail,
        detail_normal,
        marks: source_marks(mark_resolution),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_and_berth_markings_use_source_white_paint_channel() {
        let map = source_marks(1024);
        let sample = |x: f32, z: f32| {
            let px = ((x + 40.0) / 70.0 * map.width as f32) as usize;
            let py = ((z + 30.0) / 60.0 * map.height as f32) as usize;
            let offset = (py * map.width as usize + px) * 4;
            &map.pixels[offset..offset + 4]
        };
        for stripe in 0..7 {
            let pixel = sample(-30.7, 3.0 + stripe as f32);
            assert_eq!(pixel[0], 0, "crossing must not carry yellow paint");
            assert_eq!(pixel[1], 255, "crossing white paint missing");
        }
        let stop = sample(-25.98, 4.0);
        assert_eq!(stop[0], 0);
        assert_eq!(stop[1], 255);

        for (z, height) in [(21.6, 1.9), (-7.7, 1.7)] {
            let painted = (0..17)
                .flat_map(|row| (0..70).map(move |column| (row, column)))
                .filter(|&(row, column)| {
                    let x = 20.0 + column as f32 * 0.1;
                    let z = z + (row as f32 / 16.0 - 0.5) * height;
                    sample(x, z)[1] > 127
                })
                .count();
            assert!(painted > 100, "missing source BERTH 4 text near z={z}");
        }
    }

    #[test]
    fn source_mask_detail_and_marks_are_deterministic_and_match_browser_dimensions() {
        let a = generate(false);
        let b = generate(false);
        assert_eq!(a.mask.pixels, b.mask.pixels);
        assert_eq!(a.detail.pixels, b.detail.pixels);
        assert_eq!(a.detail_normal.pixels, b.detail_normal.pixels);
        assert_eq!(a.marks.pixels, b.marks.pixels);
        assert_eq!((a.mask.width, a.mask.height), (512, 512));
        assert_eq!((a.detail.width, a.detail.height), (256, 256));
        assert_eq!((a.marks.width, a.marks.height), (1024, 1024));
        assert!(
            a.mask.is_valid()
                && a.detail.is_valid()
                && a.detail_normal.is_valid()
                && a.marks.is_valid()
        );
        assert!(a.marks.pixels.as_chunks::<4>().0.iter().any(|p| p[0] > 0));
        assert!(a.marks.pixels.as_chunks::<4>().0.iter().any(|p| p[1] > 0));
        assert!(a.marks.pixels.as_chunks::<4>().0.iter().any(|p| p[2] > 0));
    }

    #[test]
    fn source_mask_contains_the_source_wet_basin_and_lane_channels() {
        let mask = source_mask(512);
        let channel_mean = |channel: usize| {
            mask.pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[channel] as f32 / 255.0)
                .sum::<f32>()
                / (mask.width * mask.height) as f32
        };
        for channel in 0..4 {
            let mean = channel_mean(channel);
            // Blue is a deliberately sparse polish/wear mask (~3% mean),
            // whereas the other channels are broad height/dampness fields.
            let minimum = if channel == 2 { 0.005 } else { 0.05 };
            assert!(
                mean > minimum && mean < 0.95,
                "unexpected source mask channel {channel}: {mean}"
            );
        }
    }
}
