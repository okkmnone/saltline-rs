//! Common physically based material defaults; no game-specific identifiers or textures.
use crate::world::scene::{Color, Surface};

/// Reusable starter palette for procedural prefabs in any 3D application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommonMaterial {
    Wood,
    Stone,
    Brick,
    Concrete,
    Metal,
    Rubber,
    Glass,
    Water,
    Grass,
    Fabric,
}

/// A basic color and PBR surface response, both overridable by a game.
#[derive(Clone, Copy, Debug)]
pub struct MaterialSample {
    pub color: Color,
    pub surface: Surface,
}

impl CommonMaterial {
    /// Neutral PBR properties without game-defined shader pattern IDs.
    pub const fn sample(self) -> MaterialSample {
        let (color, surface) = match self {
            Self::Wood => (
                Color::rgb(0.45, 0.29, 0.16),
                Surface::new(0.83, 0.0, 0.05, 0.0),
            ),
            Self::Stone => (
                Color::rgb(0.52, 0.54, 0.55),
                Surface::new(0.92, 0.0, 0.15, 0.0),
            ),
            Self::Brick => (
                Color::rgb(0.51, 0.27, 0.20),
                Surface::new(0.87, 0.0, 0.12, 0.0),
            ),
            Self::Concrete => (
                Color::rgb(0.58, 0.58, 0.56),
                Surface::new(0.88, 0.01, 0.10, 0.0),
            ),
            Self::Metal => (
                Color::rgb(0.58, 0.62, 0.67),
                Surface::new(0.38, 0.88, 0.04, 0.0),
            ),
            Self::Rubber => (
                Color::rgb(0.12, 0.13, 0.14),
                Surface::new(0.95, 0.0, 0.03, 0.0),
            ),
            Self::Glass => (
                Color::rgb(0.62, 0.77, 0.81),
                Surface::new(0.12, 0.05, 0.04, 0.0),
            ),
            Self::Water => (
                Color::rgb(0.20, 0.43, 0.54),
                Surface::new(0.08, 0.0, 0.98, 0.0),
            ),
            Self::Grass => (
                Color::rgb(0.29, 0.48, 0.25),
                Surface::new(0.94, 0.0, 0.20, 0.0),
            ),
            Self::Fabric => (
                Color::rgb(0.53, 0.50, 0.47),
                Surface::new(0.91, 0.0, 0.02, 0.0),
            ),
        };
        MaterialSample { color, surface }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_materials_are_finite_and_do_not_claim_game_shader_slots() {
        for material in [
            CommonMaterial::Wood,
            CommonMaterial::Stone,
            CommonMaterial::Brick,
            CommonMaterial::Concrete,
            CommonMaterial::Metal,
            CommonMaterial::Rubber,
            CommonMaterial::Glass,
            CommonMaterial::Water,
            CommonMaterial::Grass,
            CommonMaterial::Fabric,
        ] {
            let sample = material.sample();
            assert!(
                sample
                    .color
                    .0
                    .iter()
                    .all(|value| (0.0..=1.0).contains(value))
            );
            assert!(
                sample
                    .surface
                    .params()
                    .iter()
                    .all(|value| (0.0..=1.0).contains(value))
            );
            assert_eq!(sample.surface.pattern, 0.0);
        }
    }
}
