//! CPU-generated original browser RGBA water mask: deterministic source seeded
//! fractional Brownian noise, 26 basin ellipses, drainage shoulders and drying.
//! Built once per renderer and read as one GPU texture instead of recalculating
//! all 26 basins in every fragment. No post-processing and no external assets.

/// Origin of the authored 80m texture mask, in X/Z world coordinates.
pub const MASK_ORIGIN: (f64, f64) = (-44.0, -40.0);
/// Width and depth of the square source mask in metres.
pub const MASK_WORLD_SIZE: f64 = 80.0;
/// Reference water-level threshold.
pub const WATER_LEVEL: f64 = 0.385;

/// An authored source basin depression with elliptical extent in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basin {
    pub x: f64,
    pub z: f64,
    pub radius_x: f64,
    pub radius_z: f64,
    pub depth: f64,
}

/// Source Sb: 26 accumulated-water depressions.
pub const BASINS: [Basin; 26] = [
    Basin {
        x: -30.5,
        z: 6.6,
        radius_x: 2.6,
        radius_z: 1.7,
        depth: 0.24,
    },
    Basin {
        x: -19.5,
        z: 5.2,
        radius_x: 7.5,
        radius_z: 1.5,
        depth: 0.27,
    },
    Basin {
        x: -11.5,
        z: 7.0,
        radius_x: 5.0,
        radius_z: 1.2,
        depth: 0.24,
    },
    Basin {
        x: -7.6,
        z: 5.6,
        radius_x: 2.3,
        radius_z: 1.7,
        depth: 0.2,
    },
    Basin {
        x: 5.6,
        z: 4.7,
        radius_x: 3.3,
        radius_z: 1.35,
        depth: 0.26,
    },
    Basin {
        x: 13.0,
        z: 6.6,
        radius_x: 2.6,
        radius_z: 1.2,
        depth: 0.2,
    },
    Basin {
        x: -13.0,
        z: -1.3,
        radius_x: 4.6,
        radius_z: 1.5,
        depth: 0.2,
    },
    Basin {
        x: 1.0,
        z: -1.6,
        radius_x: 3.4,
        radius_z: 1.4,
        depth: 0.18,
    },
    Basin {
        x: 12.5,
        z: -1.4,
        radius_x: 2.4,
        radius_z: 1.3,
        depth: 0.18,
    },
    Basin {
        x: -3.5,
        z: -8.2,
        radius_x: 4.4,
        radius_z: 1.6,
        depth: 0.2,
    },
    Basin {
        x: -20.0,
        z: -8.6,
        radius_x: 3.6,
        radius_z: 1.6,
        depth: 0.18,
    },
    Basin {
        x: 14.6,
        z: -19.5,
        radius_x: 2.0,
        radius_z: 3.6,
        depth: 0.2,
    },
    Basin {
        x: 23.5,
        z: 6.9,
        radius_x: 3.2,
        radius_z: 2.0,
        depth: 0.22,
    },
    Basin {
        x: 23.2,
        z: -7.6,
        radius_x: 3.4,
        radius_z: 1.8,
        depth: 0.2,
    },
    Basin {
        x: 20.8,
        z: 1.5,
        radius_x: 1.4,
        radius_z: 3.6,
        depth: 0.16,
    },
    Basin {
        x: 23.5,
        z: 22.5,
        radius_x: 3.0,
        radius_z: 2.0,
        depth: 0.2,
    },
    Basin {
        x: 24.0,
        z: -25.0,
        radius_x: 2.8,
        radius_z: 2.6,
        depth: 0.2,
    },
    Basin {
        x: -1.0,
        z: 16.5,
        radius_x: 7.0,
        radius_z: 1.7,
        depth: 0.2,
    },
    Basin {
        x: 11.5,
        z: 16.9,
        radius_x: 3.6,
        radius_z: 1.4,
        depth: 0.18,
    },
    Basin {
        x: -17.0,
        z: 15.8,
        radius_x: 3.2,
        radius_z: 1.5,
        depth: 0.18,
    },
    Basin {
        x: 8.6,
        z: 12.3,
        radius_x: 1.5,
        radius_z: 3.4,
        depth: 0.17,
    },
    Basin {
        x: -7.8,
        z: 19.5,
        radius_x: 1.7,
        radius_z: 3.6,
        depth: 0.17,
    },
    Basin {
        x: -8.0,
        z: 25.8,
        radius_x: 6.0,
        radius_z: 1.3,
        depth: 0.18,
    },
    Basin {
        x: 9.0,
        z: 25.9,
        radius_x: 4.0,
        radius_z: 1.2,
        depth: 0.18,
    },
    Basin {
        x: -32.0,
        z: -4.0,
        radius_x: 2.6,
        radius_z: 3.4,
        depth: 0.18,
    },
    Basin {
        x: -31.0,
        z: 18.0,
        radius_x: 3.0,
        radius_z: 4.0,
        depth: 0.18,
    },
];

fn hash(x: i32, z: i32, seed: i32) -> f64 {
    let mut value = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ (seed as u32).wrapping_mul(1_274_126_177);
    value = (value ^ (value >> 13)).wrapping_mul(1_274_126_177);
    f64::from(value ^ (value >> 16)) / 4_294_967_296.0
}

fn value_noise(x: f64, z: f64, seed: i32) -> f64 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - f64::from(ix);
    let fz = z - f64::from(iz);
    let wx = fx * fx * (3.0 - 2.0 * fx);
    let wz = fz * fz * (3.0 - 2.0 * fz);
    let a = hash(ix, iz, seed);
    let b = hash(ix + 1, iz, seed);
    let c = hash(ix, iz + 1, seed);
    let d = hash(ix + 1, iz + 1, seed);
    a + (b - a) * wx + (c - a) * wz + (a - b - c + d) * wx * wz
}

fn fbm(mut x: f64, mut z: f64, seed: i32, octaves: usize) -> f64 {
    let mut value = 0.0;
    let mut amp = 0.5;
    let mut total = 0.0;
    for octave in 0..octaves {
        value += amp * value_noise(x, z, seed + octave as i32 * 17);
        total += amp;
        x *= 2.0;
        z *= 2.0;
        amp *= 0.5;
    }
    value / total
}

fn smooth(lo: f64, hi: f64, value: f64) -> f64 {
    let t = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Source SR basin height for the material mask.
fn ground_height(x: f64, z: f64) -> f64 {
    let mut height = 0.5
        + (fbm(x / 8.5, z / 8.5, 11, 4) - 0.47) * 0.3
        + (fbm(x / 2.4, z / 2.4, 23, 3) - 0.5) * 0.14;
    for basin in BASINS {
        let dx = (x - basin.x) / basin.radius_x;
        let dz = (z - basin.z) / basin.radius_z;
        let ellipse = dx * dx + dz * dz;
        if ellipse < 9.0 {
            height -= (basin.depth + 0.02) * (-ellipse * ellipse).exp();
        }
    }
    if x > -37.0 && x < 29.0 {
        let noise = 0.5 + 0.5 * value_noise(x / 6.0, 3.1, 5);
        let s = (z - 4.9) / 0.5;
        let o = (z - 7.1) / 0.5;
        let r = (z - 15.4) / 0.5;
        let a = (z - 17.2) / 0.5;
        let band = fbm(x / 9.0, 7.7, 19, 2);
        let taper =
            smooth(0.14, 0.34, band) * smooth(-27.0, -24.0, x) * (1.0 - smooth(14.0, 17.0, x));
        height -= 0.22 * (0.55 + 0.45 * noise) * taper * ((-s * s).exp() + (-o * o).exp());
        height -= 0.09 * noise * (1.0 - smooth(0.3, 0.6, band)) * ((-r * r).exp() + (-a * a).exp());
    }
    height + 0.25 * smooth(28.6, 29.8, x)
}

/// Generate the four reference `Rb()` channels into a compact RGBA8 mask.
pub fn rgba_mask(size: u32) -> Vec<u8> {
    let n = size.clamp(16, 1024);
    let mut data = vec![0_u8; (n as usize) * (n as usize) * 4];
    let texel = MASK_WORLD_SIZE / f64::from(n);
    for z in 0..n {
        let wz = MASK_ORIGIN.1 + (f64::from(z) + 0.5) * texel;
        for x in 0..n {
            let wx = MASK_ORIGIN.0 + (f64::from(x) + 0.5) * texel;
            let h = ground_height(wx, wz);
            let red = 0.5 + (h - WATER_LEVEL) * 2.5;
            let green = 0.5 + (fbm(wx / 5.5, wz / 5.5, 41, 3) - 0.5) * 1.5 + (0.5 - h) * 0.9;
            let blue = smooth(0.6, 0.78, fbm(wx / 1.4, wz / 1.4, 77, 4))
                * smooth(0.47, 0.62, fbm(wx / 9.0, wz / 9.0, 91, 2));
            let alpha =
                fbm(wx / 22.0, wz / 0.9, 57, 3) * 0.6 + fbm(wx / 13.0, wz / 13.0, 63, 3) * 0.4;
            let offset = (z as usize * n as usize + x as usize) * 4;
            for (i, channel) in [red, green, blue, alpha].into_iter().enumerate() {
                data[offset + i] = (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_basins_and_water_level_are_preserved() {
        assert_eq!(BASINS.len(), 26);
        assert_eq!(MASK_ORIGIN, (-44.0, -40.0));
        assert_eq!(WATER_LEVEL, 0.385);
        assert_eq!(BASINS[0].x, -30.5);
        assert_eq!(BASINS[25].z, 18.0);
        let at_center = ground_height(-30.5, 6.6);
        let distant = ground_height(-30.5, 12.0);
        assert!(at_center < distant, "Source puddle basin should be lower");
    }

    #[test]
    fn rgba_mask_is_deterministic_and_source_encoded() {
        let a = rgba_mask(64);
        let b = rgba_mask(64);
        assert_eq!(a, b);
        assert_eq!(a.len(), 64 * 64 * 4);
        let pixels = a.as_chunks::<4>().0;
        assert!(pixels.iter().any(|p| p[0] < 100));
        assert!(pixels.iter().any(|p| p[0] > 150));
        assert!(pixels.iter().any(|p| p[1] > 30));
    }
}
