//! Deterministic game-owned tiled material-detail atlas, separate from the
//! ground-water mask. Three material quadrants encode albedo variation and
//! relief; the apron quadrant stores the browser Cb() grain/slab/ripple/crack
//! fields and its source four-channel normal encoding.
use engine::{math::Vector3, world::scene::TextureSource};

pub const RESOLUTION: u32 = 512;
const TILE: u32 = RESOLUTION / 2;

fn hash(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}
fn noise(x: u32, y: u32, channel: u32, seed: u32) -> f32 {
    hash(
        (x.wrapping_add(12).wrapping_mul(374_761_393))
            ^ (y.wrapping_add(23).wrapping_mul(668_265_263))
            ^ (seed.wrapping_add(channel * 31).wrapping_mul(2_147_483_647)),
    )
}
fn soft_noise(x: u32, y: u32, scale: u32, seed: u32) -> f32 {
    let i = x / scale;
    let j = y / scale;
    let u = (x % scale) as f32 / scale as f32;
    let v = (y % scale) as f32 / scale as f32;
    let u = u * u * (3.0 - 2.0 * u);
    let v = v * v * (3.0 - 2.0 * v);
    let a = noise(i, j, 0, seed);
    let b = noise(i + 1, j, 0, seed);
    let c = noise(i, j + 1, 0, seed);
    let d = noise(i + 1, j + 1, 0, seed);
    (a + u * (b - a)) * (1.0 - v) + (c + u * (d - c)) * v
}
/// Browser Cb(): periodic integer hash, cubic value noise and octave sum.
/// This is the actual ground detail field used by the source apron shader,
/// not a substitute Voronoi asphalt tile.
fn source_hash(x: i32, y: i32, seed: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (seed as u32).wrapping_mul(1_274_126_177);
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    ((value ^ (value >> 16)) as f64 / 4_294_967_296.0) as f32
}

fn source_ab(x: f32, y: f32, seed: i32, period: i32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let wrap = |value: i32| {
        if period > 0 {
            value.rem_euclid(period)
        } else {
            value
        }
    };
    let x0 = wrap(ix);
    let x1 = wrap(ix + 1);
    let y0 = wrap(iy);
    let y1 = wrap(iy + 1);
    let a = source_hash(x0, y0, seed);
    let b = source_hash(x1, y0, seed);
    let c = source_hash(x0, y1, seed);
    let d = source_hash(x1, y1, seed);
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

fn source_fs(mut x: f32, mut y: f32, seed: i32, octaves: usize, mut period: i32) -> f32 {
    let mut amplitude = 0.5_f32;
    let mut value = 0.0_f32;
    let mut weight = 0.0_f32;
    for octave in 0..octaves {
        value += amplitude * source_ab(x, y, seed + octave as i32 * 17, period);
        weight += amplitude;
        x *= 2.0;
        y *= 2.0;
        period *= 2;
        amplitude *= 0.5;
    }
    value / weight
}

fn source_ground_fields(x: u32, y: u32, tile: u32) -> [f32; 5] {
    let u = x as f32 / tile as f32;
    let v = y as f32 / tile as f32;
    let height = source_fs(u * 96.0, v * 96.0, 3, 2, 96) * 0.6
        + source_fs(u * 40.0, v * 40.0, 9, 2, 40) * 0.4;
    let broad = source_fs(u * 6.0, v * 6.0, 21, 4, 6);
    let warp_x = (source_fs(u * 8.0, v * 8.0, 31, 2, 8) - 0.5) * 0.25;
    let warp_y = (source_fs(u * 8.0, v * 8.0, 37, 2, 8) - 0.5) * 0.25;
    let ripple =
        1.0 - (2.0 * source_fs((u + warp_x) * 5.0, (v + warp_y) * 5.0, 43, 3, 5) - 1.0).abs();
    let fine = source_fs(u * 28.0, v * 28.0, 51, 3, 28);
    let normal_height = source_fs(u * 9.0, v * 9.0, 71, 4, 9);
    [height, broad, ripple, fine, normal_height]
}

fn to_byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
pub fn generate() -> TextureSource {
    generate_at_resolution(RESOLUTION)
}

/// Reference quality budgets and tileable source-style material grains.
pub fn generate_at_resolution(resolution: u32) -> TextureSource {
    assert!(matches!(resolution, 256 | 512 | 1024 | 2048));
    let tile = resolution / 2;
    let zoom = tile as f32 / TILE as f32;
    let period = |base: u32| ((base as f32 * zoom).round() as u32).max(1);
    let mut pixels = vec![0; (resolution * resolution * 4) as usize];
    for y in 0..resolution {
        for x in 0..resolution {
            let quadrant_x = x / tile;
            let quadrant_y = y / tile;
            let tx = x % tile;
            let ty = y % tile;
            let grain = noise(tx, ty, 11, 104_729);
            let fleck = noise(tx, ty, 17, 65_537);
            let fine = soft_noise(tx, ty, period(5), 70_031);
            let mid = soft_noise(tx, ty, period(19), 44_311);
            let macro_noise = soft_noise(tx, ty, period(62), 13_007);
            let (r, g, b, relief) = match (quadrant_x, quadrant_y) {
                (0, 0) => {
                    // Oxidized painted steel: hammered flecks, faded topcoat
                    // and irregular pitted rust. A few long flow streaks give
                    // containers more plausible vertical weathering.
                    let pit = (soft_noise(tx, ty, period(12), 187_897) - 0.72).max(0.0) * 2.4;
                    let vertical = ((tx as f32 * (0.39 / zoom) + (mid - 0.5) * 4.5).sin() * 0.5
                        + 0.5)
                        .powf(10.0);
                    let paint = 0.76 + 0.26 * macro_noise + 0.14 * mid;
                    let rust = pit * 0.5 + vertical * fine * 0.09;
                    (
                        paint * (1.0 - rust * 0.37) + rust * 0.16,
                        paint * (1.0 - rust * 0.68),
                        paint * (1.0 - rust * 0.80),
                        0.49 + 0.23 * fine + 0.21 * grain - rust * 0.26,
                    )
                }
                (1, 0) => {
                    // Browser Cb(): exact RGBA detail channels consumed by
                    // the original apron shader (grain, slab field, ripple,
                    // and crack field), not a synthetic asphalt color tile.
                    let fields = source_ground_fields(tx, ty, tile);
                    (fields[0], fields[1], fields[2], fields[3])
                }
                (0, 1) => {
                    // Gun/anodized receiver and optic milled finishes:
                    // fine-directional brush, nicks and water-sheened gaps.
                    let brush = (ty as f32 * (1.78 / zoom) + mid * 2.0).sin() * 0.045;
                    let wear = (grain - 0.80).max(0.0) * 0.39;
                    let spec = 0.76 + macro_noise * 0.16 + brush + wear;
                    (
                        spec * 0.97,
                        spec,
                        spec * 1.04,
                        0.49 + 0.12 * fine + 0.14 * brush + wear * 0.32,
                    )
                }
                _ => {
                    // Sawn pallet grain and parallel corrugated carton fiber.
                    let grain_lines = (ty as f32 * (0.45 / zoom) + 5.0 * mid).sin() * 0.11;
                    let knot = (macro_noise - 0.56).abs() * 0.30;
                    let fiber = 0.71 + 0.18 * fine + 0.09 * fleck + grain_lines - knot;
                    (
                        fiber * 1.03,
                        fiber,
                        fiber * 0.93,
                        0.48 + 0.25 * grain_lines + 0.21 * fine + 0.11 * fleck,
                    )
                }
            };
            let offset = ((y * resolution + x) * 4) as usize;
            pixels[offset] = to_byte(r);
            pixels[offset + 1] = to_byte(g);
            pixels[offset + 2] = to_byte(b);
            pixels[offset + 3] = to_byte(relief);
        }
    }
    soften_seams(&mut pixels, resolution, tile, period(8));
    TextureSource {
        width: resolution,
        height: resolution,
        pixels,
    }
}

/// Blend opposing edges of each tile: repeating the atlas must not expose
/// one-metre square pixel seams, but retain irregular central roughness.
fn soften_seams(pixels: &mut [u8], resolution: u32, tile: u32, band: u32) {
    for row in 0..2 {
        for col in 0..2 {
            for y in 0..tile {
                for x in 0..band {
                    let opposite = tile - 1 - x;
                    let w = (band - x) as f32 / (2 * band) as f32;
                    let a = ((row * tile + y) * resolution + col * tile + x) as usize * 4;
                    let b = ((row * tile + y) * resolution + col * tile + opposite) as usize * 4;
                    for k in 0..4 {
                        let aa = pixels[a + k] as f32;
                        let bb = pixels[b + k] as f32;
                        pixels[a + k] = (aa * (1.0 - w) + bb * w).round() as u8;
                        pixels[b + k] = (bb * (1.0 - w) + aa * w).round() as u8;
                    }
                }
            }
            for x in 0..tile {
                for y in 0..band {
                    let opposite = tile - 1 - y;
                    let w = (band - y) as f32 / (2 * band) as f32;
                    let a = ((row * tile + y) * resolution + col * tile + x) as usize * 4;
                    let b = ((row * tile + opposite) * resolution + col * tile + x) as usize * 4;
                    for k in 0..4 {
                        let aa = pixels[a + k] as f32;
                        let bb = pixels[b + k] as f32;
                        pixels[a + k] = (aa * (1.0 - w) + bb * w).round() as u8;
                        pixels[b + k] = (bb * (1.0 - w) + aa * w).round() as u8;
                    }
                }
            }
        }
    }
}

/// Independently indexed, tangent-space normal map from the physically
/// distributed source stone, paint, cloth and wood height profiles.
/// The CPU produces actual RGB tangent normals; the GPU no longer fakes them
/// by sampling neighboring albedo pixels with an arbitrary two-texel offset.
pub fn normal_map(source: &TextureSource) -> TextureSource {
    let size = source.width;
    assert_eq!(size, source.height);
    let tile = size / 2;
    let mut data = vec![0_u8; source.pixels.len()];
    let height =
        |x: u32, y: u32| -> f32 { source.pixels[((y * size + x) * 4) as usize] as f32 / 255.0 };

    // Browser Cb() stores its ground normal as four independently derived
    // slope channels. Reproduce the source's 2.2 / 9.0 finite differences
    // instead of interpreting the alpha channel as a generic height map.
    let mut ground_normal_height = vec![0.0_f32; (tile * tile) as usize];
    for y in 0..tile {
        for x in 0..tile {
            let u = x as f32 / tile as f32;
            let v = y as f32 / tile as f32;
            ground_normal_height[(y * tile + x) as usize] = source_fs(u * 9.0, v * 9.0, 71, 4, 9);
        }
    }
    let sample_ground_height =
        |x: u32, y: u32| source.pixels[((y * size + tile + x) * 4) as usize] as f32 / 255.0;
    let sample_ground_normal_height =
        |x: u32, y: u32| ground_normal_height[(y * tile + x) as usize];

    for y in 0..size {
        for x in 0..size {
            let tile_origin_x = (x / tile) * tile;
            let tile_origin_y = (y / tile) * tile;
            let local_x = x % tile;
            let local_y = y % tile;
            let idx = ((y * size + x) * 4) as usize;
            if x / tile == 1 && y / tile == 0 {
                let left = (local_x + tile - 1) % tile;
                let right = (local_x + 1) % tile;
                let top = (local_y + tile - 1) % tile;
                let bottom = (local_y + 1) % tile;
                let left2 = (local_x + tile - 2) % tile;
                let right2 = (local_x + 2) % tile;
                let top2 = (local_y + tile - 2) % tile;
                let bottom2 = (local_y + 2) % tile;
                let dx = (sample_ground_height(right, local_y)
                    - sample_ground_height(left, local_y))
                    * 2.2;
                let dy = (sample_ground_height(local_x, bottom)
                    - sample_ground_height(local_x, top))
                    * 2.2;
                let dzx = (sample_ground_normal_height(right2, local_y)
                    - sample_ground_normal_height(left2, local_y))
                    * 9.0;
                let dzy = (sample_ground_normal_height(local_x, bottom2)
                    - sample_ground_normal_height(local_x, top2))
                    * 9.0;
                data[idx] = to_byte(0.5 - dx);
                data[idx + 1] = to_byte(0.5 - dy);
                data[idx + 2] = to_byte(0.5 - dzx);
                data[idx + 3] = to_byte(0.5 - dzy);
            } else {
                let left = tile_origin_x + (local_x + tile - 1) % tile;
                let right = tile_origin_x + (local_x + 1) % tile;
                let top = tile_origin_y + (local_y + tile - 1) % tile;
                let bottom = tile_origin_y + (local_y + 1) % tile;
                let dx = (height(right, y) - height(left, y)) * 1.65;
                let dy = (height(x, bottom) - height(x, top)) * 1.65;
                let normal = Vector3::new(-dx, -dy, 1.0).normalize();
                data[idx] = to_byte(normal.x * 0.5 + 0.5);
                data[idx + 1] = to_byte(normal.y * 0.5 + 0.5);
                data[idx + 2] = to_byte(normal.z * 0.5 + 0.5);
                data[idx + 3] = 255;
            }
        }
    }
    TextureSource {
        width: size,
        height: size,
        pixels: data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_atlas_has_an_independent_normal_map_with_real_slope_detail() {
        let atlas = generate_at_resolution(512);
        let normal = normal_map(&atlas);
        assert!(normal.is_valid());
        let tile = RESOLUTION / 2;
        for y in 0..RESOLUTION {
            for x in 0..RESOLUTION {
                let idx = ((y * RESOLUTION + x) * 4) as usize;
                let pixel = &normal.pixels[idx..idx + 4];
                // Browser Cb() uses all four channels as two signed slope
                // pairs; the other three material tiles retain unit normals.
                if !(x >= tile && y < tile) {
                    assert!(pixel[2] >= 128 && pixel[3] == 255);
                }
            }
        }
        let normals = normal.pixels.as_chunks::<4>().0;
        assert!(
            normals
                .iter()
                .filter(|v| {
                    (i32::from(v[0]) - 128).abs() > 9 || (i32::from(v[1]) - 128).abs() > 9
                })
                .count()
                > 3000,
            "normal map must encode actual surface relief"
        );
    }
    #[test]
    fn quality_maps_have_seamless_asphalt_tile_edges() {
        for size in [256, 512, 1024, 2048] {
            let atlas = generate_at_resolution(size);
            assert!(atlas.is_valid());
            let tile = size / 2;
            let get = |x: u32, y: u32, c: usize| atlas.pixels[((y * size + x) * 4) as usize + c];
            for y in [3, tile / 4, tile / 2, tile - 5] {
                for c in 0..4 {
                    assert!(
                        (i32::from(get(tile, y, c)) - i32::from(get(size - 1, y, c))).abs() <= 2
                    );
                }
            }
        }
    }
    #[test]
    fn relief_atlas_is_deterministic_with_distinct_material_families() {
        let a = generate();
        let b = generate();
        assert!(a.is_valid());
        assert_eq!(a.pixels, b.pixels);
        let sample = |x: u32, y: u32| -> [u8; 4] {
            let i = ((y * RESOLUTION + x) * 4) as usize;
            a.pixels[i..i + 4].try_into().unwrap()
        };
        assert_ne!(sample(41, 55), sample(TILE + 41, 55));
        assert_ne!(sample(41, TILE + 55), sample(TILE + 41, TILE + 55));
        assert!(
            a.pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[3] > 6 && px[3] < 251)
        );
    }
}
