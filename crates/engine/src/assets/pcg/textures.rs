//! Deterministic, CPU-authored reusable RGBA8 texture recipes.
//! Games can use these directly or provide an entirely different TextureSource.
use crate::world::scene::TextureSource;

/// Algorithm selection, not a named asset for a particular world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexturePattern {
    Checkerboard { tiles: u32 },
    Stripes { bands: u32 },
    ValueNoise { cells: u32, octaves: u8 },
}

/// The same recipe and seed always produce identical pixel bytes.
#[derive(Clone, Copy, Debug)]
pub struct TextureRecipe {
    pub size: u32,
    pub seed: u64,
    pub pattern: TexturePattern,
    pub dark: [u8; 4],
    pub light: [u8; 4],
}

/// Invalid dimensions/complexity are rejected, not silently rasterized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureError {
    InvalidDimensions,
    InvalidPattern,
}

impl TextureRecipe {
    /// A neutral reusable starter texture for the default lit shader.
    pub const fn checkerboard() -> Self {
        Self {
            size: 64,
            seed: 0,
            pattern: TexturePattern::Checkerboard { tiles: 8 },
            dark: [164, 167, 170, 255],
            light: [215, 217, 220, 255],
        }
    }

    /// A generic noise/grain texture suitable for stone, soil or surface variation.
    pub const fn grain(seed: u64) -> Self {
        Self {
            size: 128,
            seed,
            pattern: TexturePattern::ValueNoise {
                cells: 24,
                octaves: 3,
            },
            dark: [90, 92, 91, 255],
            light: [211, 213, 207, 255],
        }
    }

    /// Build a generic, GPU-independent image with bounded memory use.
    pub fn generate(self) -> Result<TextureSource, TextureError> {
        if !(8..=1024).contains(&self.size) {
            return Err(TextureError::InvalidDimensions);
        }
        match self.pattern {
            TexturePattern::Checkerboard { tiles } if !(1..=self.size).contains(&tiles) => {
                return Err(TextureError::InvalidPattern);
            }
            TexturePattern::Stripes { bands } if !(1..=self.size).contains(&bands) => {
                return Err(TextureError::InvalidPattern);
            }
            TexturePattern::ValueNoise { cells, octaves }
                if !(1..=self.size).contains(&cells) || !(1..=6).contains(&octaves) =>
            {
                return Err(TextureError::InvalidPattern);
            }
            _ => {}
        }
        let mut pixels = Vec::with_capacity(self.size as usize * self.size as usize * 4);
        for y in 0..self.size {
            for x in 0..self.size {
                let intensity = match self.pattern {
                    TexturePattern::Checkerboard { tiles } => {
                        if ((x * tiles / self.size) + (y * tiles / self.size)).is_multiple_of(2) {
                            0.0
                        } else {
                            1.0
                        }
                    }
                    TexturePattern::Stripes { bands } => {
                        if (x * bands / self.size).is_multiple_of(2) {
                            0.0
                        } else {
                            1.0
                        }
                    }
                    TexturePattern::ValueNoise { cells, octaves } => {
                        let mut amplitude = 1.0;
                        let mut sum = 0.0;
                        let mut weight = 0.0;
                        for octave in 0..octaves {
                            let frequency = cells as f32 * 2.0_f32.powi(i32::from(octave));
                            let u = (x as f32 + 0.5) * frequency / self.size as f32;
                            let v = (y as f32 + 0.5) * frequency / self.size as f32;
                            sum += amplitude
                                * value_noise(u, v, self.seed.wrapping_add(u64::from(octave)));
                            weight += amplitude;
                            amplitude *= 0.5;
                        }
                        sum / weight
                    }
                };
                for channel in 0..4 {
                    let a = f32::from(self.dark[channel]);
                    let b = f32::from(self.light[channel]);
                    pixels.push((a + (b - a) * intensity).round() as u8);
                }
            }
        }
        Ok(TextureSource {
            width: self.size,
            height: self.size,
            pixels,
        })
    }
}

fn hashed(x: i32, y: i32, seed: u64) -> f32 {
    let mut h = seed
        ^ (x as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 31;
    (h >> 40) as f32 / 16_777_215.0
}

fn value_noise(u: f32, v: f32, seed: u64) -> f32 {
    let x = u.floor() as i32;
    let y = v.floor() as i32;
    let a = u.fract();
    let b = v.fract();
    let smooth_x = a * a * (3.0 - 2.0 * a);
    let smooth_y = b * b * (3.0 - 2.0 * b);
    let top = hashed(x, y, seed) * (1.0 - smooth_x) + hashed(x + 1, y, seed) * smooth_x;
    let bottom = hashed(x, y + 1, seed) * (1.0 - smooth_x) + hashed(x + 1, y + 1, seed) * smooth_x;
    top * (1.0 - smooth_y) + bottom * smooth_y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_reproducible_and_have_a_valid_rgba_stride() {
        let checker = TextureRecipe::checkerboard()
            .generate()
            .expect("starter checkerboard");
        assert!(checker.is_valid());
        assert_eq!((checker.width, checker.height), (64, 64));
        assert_ne!(&checker.pixels[..4], &checker.pixels[4 * 9..4 * 10]);
        let a = TextureRecipe::grain(123).generate().expect("grain");
        let b = TextureRecipe::grain(123).generate().expect("repeat");
        let c = TextureRecipe::grain(124)
            .generate()
            .expect("different seed");
        assert_eq!(a.pixels, b.pixels);
        assert_ne!(a.pixels, c.pixels);
        assert!(a.is_valid());
    }

    #[test]
    fn invalid_texture_recipes_do_not_allocate() {
        assert_eq!(
            TextureRecipe {
                size: 0,
                ..TextureRecipe::checkerboard()
            }
            .generate()
            .err(),
            Some(TextureError::InvalidDimensions)
        );
        assert_eq!(
            TextureRecipe {
                pattern: TexturePattern::Checkerboard { tiles: 0 },
                ..TextureRecipe::checkerboard()
            }
            .generate()
            .err(),
            Some(TextureError::InvalidPattern)
        );
        assert_eq!(
            TextureRecipe {
                pattern: TexturePattern::ValueNoise {
                    cells: 2,
                    octaves: 7
                },
                ..TextureRecipe::checkerboard()
            }
            .generate()
            .err(),
            Some(TextureError::InvalidPattern)
        );
    }
}
