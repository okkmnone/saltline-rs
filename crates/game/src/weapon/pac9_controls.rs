//! Remaining PAC-9 polymer selector/charging surfaces.
//! All phosphate Rt()/Fi() controls are merged into the source CustomS mesh.
use super::pac9_materials as mat;
use engine::{
    assets::pcg::{GeneratedAsset, Quality},
    math::{Quaternion, Vector3},
    world::scene::Primitive,
};

pub(super) fn build(model: &mut GeneratedAsset, quality: Quality) {
    if quality != Quality::Low {
        // Browser polymer group l[]: two positive-X selector/charging surfaces.
        model.add_surface(
            Primitive::Box,
            Vector3::new(0.01763, -0.051, -0.016),
            Vector3::new(0.00344, 0.004, 0.026),
            Quaternion::IDENTITY,
            mat::POLYMER,
            mat::POLYMER_FINISH,
        );
        model.add_surface(
            Primitive::Box,
            Vector3::new(0.01763, -0.043, -0.027),
            Vector3::new(0.00344, 0.020, 0.004),
            Quaternion::IDENTITY,
            mat::POLYMER,
            mat::POLYMER_FINISH,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_source_polymer_surfaces_remain_in_the_polymer_group() {
        let mut low = GeneratedAsset::default();
        let mut detailed = GeneratedAsset::default();
        build(&mut low, Quality::Low);
        build(&mut detailed, Quality::High);
        assert_eq!(low.len(), 0);
        assert_eq!(detailed.len(), 2);

        let expected = [
            (
                Vector3::new(0.01763, -0.051, -0.016),
                Vector3::new(0.00344, 0.004, 0.026),
            ),
            (
                Vector3::new(0.01763, -0.043, -0.027),
                Vector3::new(0.00344, 0.020, 0.004),
            ),
        ];
        for (part, (center, size)) in detailed.parts.iter().zip(expected) {
            assert_eq!(part.shape, Primitive::Box);
            let (actual_size, rotation, actual_center) =
                part.transform.to_scale_rotation_translation();
            assert!((actual_center - center).length() < 1e-6);
            assert!((actual_size - size).length() < 1e-6);
            assert!(rotation.is_finite());
            assert_eq!(part.color.0, mat::POLYMER.0);
            assert_eq!(part.surface, mat::POLYMER_FINISH);
        }
    }
}
