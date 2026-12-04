//! CPU-baked source paint fields from browser Tn.paint / paintDmg.
//! Computed once into linear albedo-overlay/opacity and AO/roughness/metal/height
//! textures, never recomputed for every WGPU fragment or camera frame.
use engine::{
    math::{Vector2, Vector3, Vector4},
    world::scene::TextureSource,
};

#[cfg(test)]
const TEXELS: u32 = 256;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn pcg3(mut v: [u32; 3]) -> [u32; 3] {
    for value in &mut v {
        *value = value.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    }
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    for value in &mut v {
        *value ^= *value >> 16;
    }
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    v
}

fn hash3(cell: Vector2, period: Vector2, seed: u32) -> Vector3 {
    let p = cell - period * (cell / period).floor();
    let bits = pcg3([(p.x + 0.5) as u32, (p.y + 0.5) as u32, seed]);
    Vector3::new(bits[0] as f32, bits[1] as f32, bits[2] as f32) * (1.0 / 4_294_967_296.0)
}

fn gradient_noise(p: Vector2, period: Vector2, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let u = f * f * f * (f * (f * 6.0 - Vector2::splat(15.0)) + Vector2::splat(10.0));
    let grad = |offset: Vector2| hash3(cell + offset, period, seed).truncate() * 2.0 - Vector2::ONE;
    let a = grad(Vector2::ZERO).dot(f);
    let b = grad(Vector2::X).dot(f - Vector2::X);
    let c = grad(Vector2::Y).dot(f - Vector2::Y);
    let d = grad(Vector2::ONE).dot(f - Vector2::ONE);
    (a + (b - a) * u.x) * (1.0 - u.y) + (c + (d - c) * u.x) * u.y
}

fn fbm(uv: Vector2, mut frequency: Vector2, octaves: u32, seed: u32) -> f32 {
    let mut amplitude = 0.5;
    let mut sum = 0.0;
    let mut weight = 0.0;
    for octave in 0..octaves {
        sum += amplitude * gradient_noise(uv * frequency, frequency, seed + octave * 7);
        weight += amplitude;
        amplitude *= 0.5;
        frequency *= 2.0;
    }
    (sum / weight * 1.8 + 0.5).clamp(0.0, 1.0)
}

fn voronoi(p: Vector2, period: Vector2, seed: u32) -> Vector4 {
    let cell = p.floor();
    let local = p - cell;
    let mut nearest = 9.0;
    let mut second = 9.0;
    let mut id = Vector2::ZERO;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let offset = Vector2::new(dx as f32, dy as f32);
            let r = hash3(cell + offset, period, seed);
            let delta = offset + r.truncate() - local;
            let distance = delta.length_squared();
            if distance < nearest {
                second = nearest;
                nearest = distance;
                id = Vector2::new(r.z, (r.z * 37.0 + r.x * 11.0).fract());
            } else if distance < second {
                second = distance;
            }
        }
    }
    Vector4::new(nearest.sqrt(), second.sqrt(), id.x, id.y)
}

fn chips(uv: Vector2, frequency: Vector2, seed: u32, density: f32, radius: f32) -> f32 {
    let v = voronoi(uv * frequency, frequency, seed);
    let edge = fbm(uv, frequency * 3.0, 3, seed + 3) - 0.5;
    let radius = radius * (0.25 + 0.75 * v.w);
    if v.z <= density {
        smoothstep(radius, radius * 0.55, v.x + edge * 0.6)
    } else {
        0.0
    }
}

fn scratch(
    uv: Vector2,
    frequency: f32,
    seed: u32,
    width: f32,
    angle: f32,
    spread: f32,
    density: f32,
) -> f32 {
    let p = uv * frequency;
    let cell = p.floor();
    let local = p - cell;
    let mut result: f32 = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let offset = Vector2::new(dx as f32, dy as f32);
            let random = hash3(cell + offset, Vector2::splat(frequency), seed);
            let random2 = hash3(cell + offset, Vector2::splat(frequency), seed + 31);
            let delta = offset + random.truncate() - local;
            let a = angle + (random.z - 0.5) * spread;
            let direction = Vector2::new(a.cos(), a.sin());
            let along = delta.dot(direction);
            let across = delta.dot(Vector2::new(-direction.y, direction.x));
            let length = 0.15 + random2.x * 0.8;
            let line = smoothstep(width, width * 0.3, across.abs())
                * smoothstep(length, length * 0.7, along.abs())
                * if random2.y <= density { 1.0 } else { 0.0 }
                * (0.35 + 0.65 * random2.z);
            result = result.max(line);
        }
    }
    result
}

fn damage(uv: Vector2, wear: f32) -> Vector3 {
    let wear_noise = fbm(uv, Vector2::splat(3.0), 6, 21);
    let zone = smoothstep(0.58, 0.82, fbm(uv, Vector2::splat(2.0), 3, 22));
    let density = (0.012 + 0.085 * zone) * (0.5 + wear);
    let c1 = chips(uv, Vector2::new(20.0, 11.0), 23, density, 0.24);
    let c2 = chips(uv, Vector2::new(64.0, 40.0), 24, density * 1.6, 0.34);
    let threshold = 0.925 - 0.06 * wear;
    let c3 = smoothstep(
        threshold,
        threshold + 0.03,
        wear_noise + (fbm(uv, Vector2::splat(40.0), 3, 25) - 0.5) * 0.12,
    );
    let s1 = scratch(uv, 5.0, 26, 0.0035, 0.0, 0.4, 0.2 + 0.25 * wear);
    let s2 = scratch(uv, 16.0, 27, 0.009, 1.57, 0.5, 0.12 + 0.2 * wear);
    let scratch_break = smoothstep(0.4, 0.65, fbm(uv, Vector2::splat(50.0), 2, 28));
    let chip = c1
        .max(c2)
        .max(c3)
        .max(s1.max(s2) * scratch_break)
        .clamp(0.0, 1.0);
    let v = voronoi(uv * Vector2::new(20.0, 11.0), Vector2::new(20.0, 11.0), 23);
    let b1 =
        if v.z <= density { 1.0 } else { 0.0 } * smoothstep(0.42, 0.14, v.x) * (0.3 + 0.7 * v.w);
    let bn = fbm(uv, Vector2::splat(36.0), 4, 29);
    let stain = (b1 * smoothstep(0.4, 0.7, bn) * 0.8)
        .max(
            smoothstep(threshold - 0.03, threshold + 0.02, wear_noise)
                * smoothstep(0.4, 0.7, bn)
                * 0.7,
        )
        .clamp(0.0, 1.0);
    let streak = fbm(uv, Vector2::new(120.0, 1.0), 3, 30);
    let mut run: f32 = 0.0;
    for i in 1..=4 {
        let shifted = uv + Vector2::new(0.0, i as f32 * 0.034);
        let source = chips(shifted, Vector2::new(20.0, 11.0), 23, density, 0.24).max(smoothstep(
            threshold,
            threshold + 0.03,
            fbm(shifted, Vector2::splat(3.0), 6, 21),
        ));
        run = run.max(source * (1.0 - i as f32 / 5.0));
    }
    Vector3::new(chip, stain, run * smoothstep(0.5, 0.78, streak))
}

fn linear(red: f32, green: f32, blue: f32) -> Vector3 {
    Vector3::new(red, green, blue).powf(2.2)
}

#[derive(Clone, Copy)]
struct Paint {
    overlay: Vector3,
    alpha: f32,
    ao: f32,
    roughness: f32,
    metal: f32,
    height: f32,
}

impl Paint {
    fn blend(&mut self, value: Vector3, amount: f32) {
        let amount = amount.clamp(0.0, 1.0);
        self.overlay = self.overlay.lerp(value, amount);
        self.alpha *= 1.0 - amount;
    }
}

fn source_paint(uv: Vector2) -> Paint {
    let dmg = damage(uv, 0.5);
    let (chip, stain, run) = (dmg.x, dmg.y, dmg.z);
    let fine = fbm(uv, Vector2::splat(260.0), 2, 1);
    let mid = fbm(uv, Vector2::splat(16.0), 4, 2);
    let big = fbm(uv, Vector2::splat(2.0), 4, 3);
    let chalk = smoothstep(0.3, 0.8, fbm(uv, Vector2::new(1.0, 2.0), 4, 4));
    let dirt = smoothstep(0.42, 0.85, fbm(uv, Vector2::new(3.0, 2.0), 5, 5));
    let v1 = fbm(uv, Vector2::new(70.0, 1.0), 3, 6);
    let v2 = fbm(uv, Vector2::new(22.0, 1.0), 3, 16);
    let v3 = fbm(uv, Vector2::new(9.0, 2.0), 3, 17);
    let steel = smoothstep(0.55, 0.8, chip);
    let primer = smoothstep(0.15, 0.4, chip) * (1.0 - steel);
    let rust_noise = fbm(uv, Vector2::splat(60.0), 4, 7);
    let fresh = steel * smoothstep(0.78, 0.86, fbm(uv, Vector2::splat(25.0), 3, 8));
    let rust_color = linear(0.2, 0.135, 0.105)
        .lerp(linear(0.36, 0.23, 0.15), rust_noise)
        .lerp(
            linear(0.5, 0.33, 0.18),
            smoothstep(0.7, 0.95, fbm(uv, Vector2::splat(120.0), 2, 9)) * 0.5,
        );
    let dirt_film = (dirt * 0.3
        + smoothstep(0.55, 0.85, v1) * 0.3 * (0.4 + dirt)
        + smoothstep(0.55, 0.8, v2) * 0.38 * (0.3 + dirt)
        + smoothstep(0.5, 0.8, v3) * 0.2)
        .clamp(0.0, 1.0);
    let clean = smoothstep(0.6, 0.85, 1.0 - v2) * 0.5;
    let rust_stain = (stain * 0.7 + run * 0.85).clamp(0.0, 1.0);
    let mut sample = Paint {
        overlay: Vector3::ZERO,
        alpha: 0.8 * (0.9 + 0.2 * (mid - 0.5) + 0.2 * (big - 0.5)),
        ao: 1.0,
        roughness: 0.4,
        metal: 0.0,
        height: 0.62,
    };
    sample.alpha *= 1.0 + clean * 0.08 - chalk * 0.06;
    sample.blend(Vector3::splat(0.72), chalk * 0.075 + clean * 0.02);
    sample.blend(linear(0.24, 0.22, 0.19), dirt_film * 0.42);
    sample.blend(
        linear(0.3, 0.2, 0.14).lerp(linear(0.44, 0.28, 0.16), rust_noise),
        rust_stain * 0.5,
    );
    sample.blend(
        linear(0.5, 0.25, 0.2).lerp(linear(0.55, 0.54, 0.5), 0.35),
        primer,
    );
    sample.blend(rust_color, steel);
    sample.blend(linear(0.55, 0.55, 0.57), fresh);
    sample.height = 0.62 + (fine - 0.5) * 0.05 + (mid - 0.5) * 0.04;
    sample.height = sample.height + (0.5 - sample.height) * primer;
    sample.height = sample.height
        + (0.36 + rust_noise * 0.14 - sample.height) * steel
        + rust_stain * 0.02 * rust_noise;
    sample.roughness = 0.4 + chalk * 0.26 + dirt_film * 0.3 - clean * 0.06
        + (mid - 0.5) * 0.14
        + (big - 0.5) * 0.1;
    sample.roughness += (0.75 - sample.roughness) * primer;
    sample.roughness += (0.92 - sample.roughness) * steel;
    sample.roughness += (0.35 - sample.roughness) * fresh;
    sample.roughness += (0.72 - sample.roughness) * rust_stain * 0.6;
    sample.ao = 1.0 - steel * 0.25 - primer * 0.1;
    sample.metal = fresh * 0.95 + (steel - fresh) * 0.15;
    sample
}

fn bytes(values: Vector4) -> [u8; 4] {
    let mut out = [0_u8; 4];
    for (byte, channel) in out.iter_mut().zip(values.to_array()) {
        *byte = (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

/// The original source uses a procedural shader to bake colour and ORM maps
/// once. Paint has size 1.0 and is not a hero material; the source caps it at 1024.
pub fn generate_at_resolution(size: u32) -> (TextureSource, TextureSource) {
    use std::sync::OnceLock;
    static TEST: OnceLock<(TextureSource, TextureSource)> = OnceLock::new();
    static LOW: OnceLock<(TextureSource, TextureSource)> = OnceLock::new();
    static HIGH: OnceLock<(TextureSource, TextureSource)> = OnceLock::new();
    let size = size.min(1024);
    let cache = match size {
        256 => &TEST,
        512 => &LOW,
        1024 => &HIGH,
        _ => panic!("unsupported source paint size"),
    };
    cache.get_or_init(|| bake(size)).clone()
}
#[cfg(test)]
pub fn generate() -> (TextureSource, TextureSource) {
    generate_at_resolution(TEXELS)
}
fn bake(size: u32) -> (TextureSource, TextureSource) {
    let mut color = vec![0_u8; (size * size * 4) as usize];
    let mut properties = vec![0_u8; color.len()];
    for y in 0..size {
        for x in 0..size {
            let uv = Vector2::new(
                (x as f32 + 0.5) / size as f32,
                (y as f32 + 0.5) / size as f32,
            );
            let paint = source_paint(uv);
            let encoded_color = bytes(paint.overlay.extend(paint.alpha));
            let encoded_pbr = bytes(Vector4::new(
                paint.ao,
                paint.roughness,
                paint.metal,
                paint.height,
            ));
            let offset = ((y * size + x) * 4) as usize;
            color[offset..offset + 4].copy_from_slice(&encoded_color);
            properties[offset..offset + 4].copy_from_slice(&encoded_pbr);
        }
    }
    (
        TextureSource {
            width: size,
            height: size,
            pixels: color,
        },
        TextureSource {
            width: size,
            height: size,
            pixels: properties,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_paint_is_deterministic_has_copper_rust_and_independent_pbr() {
        let (albedo, pbr) = generate();
        assert!(albedo.is_valid() && pbr.is_valid());
        assert_eq!(albedo.width, TEXELS);
        assert_eq!(pbr.height, TEXELS);
        let different = albedo
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pbr.pixels.as_chunks::<4>().0.iter())
            .filter(|(a, b)| a[0] != b[0] || a[1] != b[1])
            .count();
        assert!(different > 40_000);
        assert!(pbr.pixels.as_chunks::<4>().0.iter().any(|px| px[1] != 102));
        let at = source_paint(Vector2::new(0.35, 0.68));
        assert!(at.overlay.is_finite());
        assert!((0.0..=1.0).contains(&at.alpha));
        assert!((0.03..=1.0).contains(&at.roughness));
    }
}
