//! Reference source Sb (26 accumulation basins) and wR=.385 for the port apron.
//! The WGPU fragment shader stores identical source basins to avoid a new texture
//! upload on modest Windows hardware. This CPU model supports source-keyed tests.

pub const WET_APRON_SURFACE: engine::world::scene::Surface =
    engine::world::scene::Surface::new(0.74, 0.0, 0.0, 12.0);

/// Source basin center (X,Z), radii (X,Z) and depth reduction.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct Basin {
    pub x: f32,
    pub z: f32,
    pub radius_x: f32,
    pub radius_z: f32,
    pub drop: f32,
}

#[cfg(test)]
pub const SOURCE_WATER_LEVEL: f32 = 0.385;
#[cfg(test)]
pub const SOURCE_BASINS: [Basin; 26] = [
    Basin {
        x: -30.5,
        z: 6.6,
        radius_x: 2.6,
        radius_z: 1.7,
        drop: 0.24,
    },
    Basin {
        x: -19.5,
        z: 5.2,
        radius_x: 7.5,
        radius_z: 1.5,
        drop: 0.27,
    },
    Basin {
        x: -11.5,
        z: 7.0,
        radius_x: 5.0,
        radius_z: 1.2,
        drop: 0.24,
    },
    Basin {
        x: -7.6,
        z: 5.6,
        radius_x: 2.3,
        radius_z: 1.7,
        drop: 0.2,
    },
    Basin {
        x: 5.6,
        z: 4.7,
        radius_x: 3.3,
        radius_z: 1.35,
        drop: 0.26,
    },
    Basin {
        x: 13.0,
        z: 6.6,
        radius_x: 2.6,
        radius_z: 1.2,
        drop: 0.2,
    },
    Basin {
        x: -13.0,
        z: -1.3,
        radius_x: 4.6,
        radius_z: 1.5,
        drop: 0.2,
    },
    Basin {
        x: 1.0,
        z: -1.6,
        radius_x: 3.4,
        radius_z: 1.4,
        drop: 0.18,
    },
    Basin {
        x: 12.5,
        z: -1.4,
        radius_x: 2.4,
        radius_z: 1.3,
        drop: 0.18,
    },
    Basin {
        x: -3.5,
        z: -8.2,
        radius_x: 4.4,
        radius_z: 1.6,
        drop: 0.2,
    },
    Basin {
        x: -20.0,
        z: -8.6,
        radius_x: 3.6,
        radius_z: 1.6,
        drop: 0.18,
    },
    Basin {
        x: 14.6,
        z: -19.5,
        radius_x: 2.0,
        radius_z: 3.6,
        drop: 0.2,
    },
    Basin {
        x: 23.5,
        z: 6.9,
        radius_x: 3.2,
        radius_z: 2.0,
        drop: 0.22,
    },
    Basin {
        x: 23.2,
        z: -7.6,
        radius_x: 3.4,
        radius_z: 1.8,
        drop: 0.2,
    },
    Basin {
        x: 20.8,
        z: 1.5,
        radius_x: 1.4,
        radius_z: 3.6,
        drop: 0.16,
    },
    Basin {
        x: 23.5,
        z: 22.5,
        radius_x: 3.0,
        radius_z: 2.0,
        drop: 0.2,
    },
    Basin {
        x: 24.0,
        z: -25.0,
        radius_x: 2.8,
        radius_z: 2.6,
        drop: 0.2,
    },
    Basin {
        x: -1.0,
        z: 16.5,
        radius_x: 7.0,
        radius_z: 1.7,
        drop: 0.2,
    },
    Basin {
        x: 11.5,
        z: 16.9,
        radius_x: 3.6,
        radius_z: 1.4,
        drop: 0.18,
    },
    Basin {
        x: -17.0,
        z: 15.8,
        radius_x: 3.2,
        radius_z: 1.5,
        drop: 0.18,
    },
    Basin {
        x: 8.6,
        z: 12.3,
        radius_x: 1.5,
        radius_z: 3.4,
        drop: 0.17,
    },
    Basin {
        x: -7.8,
        z: 19.5,
        radius_x: 1.7,
        radius_z: 3.6,
        drop: 0.17,
    },
    Basin {
        x: -8.0,
        z: 25.8,
        radius_x: 6.0,
        radius_z: 1.3,
        drop: 0.18,
    },
    Basin {
        x: 9.0,
        z: 25.9,
        radius_x: 4.0,
        radius_z: 1.2,
        drop: 0.18,
    },
    Basin {
        x: -32.0,
        z: -4.0,
        radius_x: 2.6,
        radius_z: 3.4,
        drop: 0.18,
    },
    Basin {
        x: -31.0,
        z: 18.0,
        radius_x: 3.0,
        radius_z: 4.0,
        drop: 0.18,
    },
];

/// Physical source depression contribution; dry macro noise is evaluated on GPU.
#[cfg(test)]
pub fn basin_drop(x: f32, z: f32) -> f32 {
    if !x.is_finite() || !z.is_finite() {
        return 0.0;
    }
    SOURCE_BASINS
        .iter()
        .filter_map(|basin| {
            let dx = (x - basin.x) / basin.radius_x;
            let dz = (z - basin.z) / basin.radius_z;
            let ellipse = dx * dx + dz * dz;
            (ellipse < 9.0).then(|| (basin.drop + 0.02) * (-ellipse * ellipse).exp())
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_browser_water_basins_are_stable_and_finite() {
        assert_eq!(SOURCE_BASINS.len(), 26);
        assert!((SOURCE_WATER_LEVEL - 0.385).abs() < 1e-6);
        assert_eq!((SOURCE_BASINS[0].x, SOURCE_BASINS[0].z), (-30.5, 6.6));
        assert_eq!((SOURCE_BASINS[25].x, SOURCE_BASINS[25].z), (-31.0, 18.0));
        for b in SOURCE_BASINS {
            assert!(b.radius_x > 0.0 && b.radius_z > 0.0 && b.drop > 0.0);
            assert!(basin_drop(b.x, b.z) > b.drop * 0.9);
        }
        assert_eq!(basin_drop(100.0, 100.0), 0.0);
    }

    #[test]
    fn gpu_basin_definitions_match_source_cpu_coordinates() {
        let authored = &super::super::ground_mask::BASINS;
        assert_eq!(authored.len(), SOURCE_BASINS.len());
        for (browser, generated) in SOURCE_BASINS.iter().zip(authored) {
            for (original, ported) in [
                (f64::from(browser.x), generated.x),
                (f64::from(browser.z), generated.z),
                (f64::from(browser.radius_x), generated.radius_x),
                (f64::from(browser.radius_z), generated.radius_z),
                (f64::from(browser.drop), generated.depth),
            ] {
                assert!((original - ported).abs() < 1e-6);
            }
        }
        let shader = include_str!("../shaders/saltline_world.wgsl");
        assert!(shader.contains("ground_bicubic(water_mask,mask_uv)"));
        assert!(shader.contains("0.5-detail.mask.r"));
    }
}
