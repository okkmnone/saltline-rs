//! Stable instance seeds for the native rain streaks, eave drips and ground splashes.

use engine::{
    GraphicQuality,
    math::{Matrix4x4, Vector3},
    world::scene::{Color, Instance, MeshSource, MeshVertex, Scene, Surface},
};
use std::sync::OnceLock;

pub fn mesh() -> MeshSource {
    MeshSource {
        vertices: [
            [-0.5, 0.0, 0.0],
            [0.5, 0.0, 0.0],
            [-0.5, 1.0, 0.0],
            [0.5, 1.0, 0.0],
        ]
        .map(|position| MeshVertex::new(position, Vector3::Z.to_array()))
        .to_vec(),
        indices: vec![0, 1, 2, 2, 1, 3],
    }
}

pub fn draw(scene: &mut Scene, quality: GraphicQuality) {
    static TEST: OnceLock<Vec<Instance>> = OnceLock::new();
    static LOW: OnceLock<Vec<Instance>> = OnceLock::new();
    static MEDIUM: OnceLock<Vec<Instance>> = OnceLock::new();
    static HIGH: OnceLock<Vec<Instance>> = OnceLock::new();
    let cache = match quality {
        GraphicQuality::Test => &TEST,
        GraphicQuality::Low => &LOW,
        GraphicQuality::Medium => &MEDIUM,
        GraphicQuality::High | GraphicQuality::Ultra => &HIGH,
    };
    scene
        .world_effects
        .extend_from_slice(cache.get_or_init(|| seeds(quality.preset().rain_density)));
}

fn seeds(density: f32) -> Vec<Instance> {
    let rain = (9_000.0 * density).round() as usize;
    let splash = (900.0 * density).round() as usize;
    let mut root = super::source_random::SourceRandom::new(4207);
    let mut random = super::source_random::SourceRandom::new(root.next_bits());
    // The browser allocates streaks and eave drips before its splash buffer.
    let mut drops = Vec::with_capacity(rain + 260 + splash);
    for (count, kind) in [(rain, 0.0), (260, 1.0), (splash, 2.0)] {
        drops.extend((0..count).map(|_| {
            let seed: [f32; 4] = std::array::from_fn(|_| random.range(0.0, 1.0) as f32);
            Instance::with_surface(
                Matrix4x4::IDENTITY,
                Color::rgb(seed[0], seed[1], seed[2]),
                seed[3],
                Surface::new(0.0, 0.0, 0.0, kind),
            )
        }));
    }
    drops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_rain_uses_the_source_particle_budgets_and_one_world_effect_batch() {
        let mut scene = Scene::default();
        draw(&mut scene, GraphicQuality::High);
        assert_eq!(scene.count(), 10_160);
        assert!(scene.instances.iter().all(Vec::is_empty));
        assert!(scene.translucent_instances.is_empty());
        assert_eq!(scene.world_effects[8_999].surface[3], 0.0);
        assert_eq!(scene.world_effects[9_000].surface[3], 1.0);
        assert_eq!(scene.world_effects[9_260].surface[3], 2.0);
        scene.clear();
        assert_eq!(scene.count(), 0);
    }
}
