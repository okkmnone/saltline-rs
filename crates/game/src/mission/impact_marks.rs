//! Bounded, persistent shot marks on the actual static contact plane.
use std::collections::VecDeque;

use engine::{
    math::{Matrix3x3, Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Instance, Scene, Surface},
};

use super::impact_fx::ImpactSurface;

const CAPACITY: usize = 160;

/// Source j1/ZR atlas dimensions; these are the full footprint, not hole diameters.
fn diameter(surface: ImpactSurface) -> Option<f32> {
    match surface {
        ImpactSurface::Metal => Some(0.25),
        ImpactSurface::Concrete => Some(0.34),
        ImpactSurface::Wood => Some(0.24),
        ImpactSurface::Rubber => Some(0.20),
        ImpactSurface::Glass => Some(0.30),
        ImpactSurface::Water | ImpactSurface::Enemy => None,
    }
}

#[derive(Clone, Copy)]
struct Mark {
    center: Vector3,
    rotation: Quaternion,
    radius: f32,
    surface: ImpactSurface,
    seed: u32,
}

#[derive(Default)]
pub(super) struct ImpactMarks {
    marks: VecDeque<Mark>,
    next: usize,
}

impl ImpactMarks {
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.marks.len()
    }

    pub fn clear(&mut self) {
        self.marks.clear();
        self.next = 0;
    }

    pub fn add(&mut self, point: Vector3, normal: Vector3, seed: u32, surface: ImpactSurface) {
        let Some(width) = diameter(surface) else {
            return;
        };
        let Some(normal) = normal.try_normalize() else {
            return;
        };
        if !point.is_finite() {
            return;
        }
        let roll = if surface == ImpactSurface::Wood {
            (sample(seed) - 0.5) * 0.3
        } else {
            sample(seed) * std::f32::consts::TAU
        };
        let tangent = if normal.y.abs() > 0.9 {
            Vector3::X
        } else {
            Vector3::new(-normal.z, 0.0, normal.x)
        };
        let tangent = (tangent - normal * tangent.dot(normal)).normalize();
        let basis = Matrix3x3::from_cols(tangent, normal, tangent.cross(normal));
        let rotation = Quaternion::from_mat3(&basis) * Quaternion::from_rotation_y(roll);
        let mark = Mark {
            center: point + normal * (0.004 + (self.next % 7) as f32 * 0.0003),
            rotation,
            radius: width * (0.85 + sample(seed.wrapping_add(1)) * 0.3) * 0.5,
            surface,
            seed,
        };
        if self.marks.len() == CAPACITY {
            self.marks.pop_front();
        }
        self.marks.push_back(mark);
        self.next = (self.next + 1) % CAPACITY;
    }

    pub fn draw(&self, scene: &mut Scene) {
        for mark in &self.marks {
            mark.draw(scene);
        }
    }
}

fn sample(seed: u32) -> f32 {
    let s = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277_803_737);
    ((word >> 22) ^ word) as f32 / u32::MAX as f32
}

impl Mark {
    fn draw(self, scene: &mut Scene) {
        let kind = match self.surface {
            ImpactSurface::Metal => 0.0,
            ImpactSurface::Concrete => 1.0,
            ImpactSurface::Wood => 2.0,
            ImpactSurface::Rubber => 3.0,
            ImpactSurface::Glass => 4.0,
            ImpactSurface::Water | ImpactSurface::Enemy => return,
        };
        scene.world_alpha_effects.push(Instance::with_surface(
            Matrix4x4::from_scale_rotation_translation(
                Vector3::splat(self.radius),
                self.rotation,
                self.center,
            ),
            Color::rgb(sample(self.seed), 0.0, 0.0),
            1.0,
            Surface::new(0.0, 0.0, 0.0, kind),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_keep_source_size_contact_orientation_and_material_shape() {
        let mut pool = ImpactMarks::default();
        for (surface, kind) in [
            (ImpactSurface::Metal, 0.0),
            (ImpactSurface::Concrete, 1.0),
            (ImpactSurface::Wood, 2.0),
            (ImpactSurface::Rubber, 3.0),
            (ImpactSurface::Glass, 4.0),
        ] {
            pool.clear();
            let point = Vector3::new(2.0, 1.0, -3.0);
            pool.add(point, Vector3::NEG_Z, 54, surface);
            let mark = pool.marks[0];
            assert!((mark.rotation * Vector3::Y).abs_diff_eq(Vector3::NEG_Z, 1e-5));
            assert!((mark.center - point).abs_diff_eq(Vector3::NEG_Z * 0.004, 1e-5));
            let half = diameter(surface).unwrap() * 0.5;
            assert!((half * 0.85..=half * 1.15).contains(&mark.radius));
            let mut scene = Scene::default();
            pool.draw(&mut scene);
            assert_eq!(scene.count(), 1);
            assert_eq!(scene.world_alpha_effects[0].surface[3], kind);
            assert!(scene.instances.iter().all(Vec::is_empty));
            assert!(
                scene
                    .world_alpha_effects
                    .iter()
                    .all(|instance| { Matrix4x4::from_cols_array_2d(&instance.model).is_finite() })
            );
        }
    }

    #[test]
    fn marks_evict_oldest_and_skip_water_enemy_and_invalid_contacts() {
        let mut pool = ImpactMarks::default();
        for i in 0..=CAPACITY {
            pool.add(
                Vector3::X * i as f32,
                Vector3::Y,
                i as u32,
                ImpactSurface::Metal,
            );
        }
        assert_eq!(pool.marks.len(), CAPACITY);
        assert_eq!(pool.marks[0].center.x, 1.0);
        pool.add(Vector3::ZERO, Vector3::Y, 1, ImpactSurface::Water);
        pool.add(Vector3::ZERO, Vector3::Y, 1, ImpactSurface::Enemy);
        pool.add(Vector3::ZERO, Vector3::ZERO, 1, ImpactSurface::Concrete);
        assert_eq!(pool.marks[0].center.x, 1.0);
        pool.clear();
        assert!(pool.marks.is_empty());
        assert_eq!(pool.next, 0);
    }
}
