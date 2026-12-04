//! Source Gy() directional shadow fit in light-space metres.

use engine::math::{Double3, Double4, Double4x4, Matrix4x4, Vector3};

const RECEIVER_MIN: Double3 = Double3::new(-41.0, -0.2, -33.0);
const RECEIVER_MAX: Double3 = Double3::new(37.0, 32.0, 31.0);
const CASTER_MIN: Double3 = Double3::new(-41.0, -3.0, -64.0);
const CASTER_MAX: Double3 = Double3::new(72.0, 36.0, 34.0);

pub(super) fn projection(sun: Vector3) -> Matrix4x4 {
    let center = (RECEIVER_MIN + RECEIVER_MAX) * 0.5;
    let back = sun.as_dvec3().normalize();
    let right = Double3::Y.cross(back).normalize();
    let up = back.cross(right);
    let eye = center + back * 200.0;
    let view = Double4x4::from_rows(
        right.extend(-right.dot(eye)),
        up.extend(-up.dot(eye)),
        back.extend(-back.dot(eye)),
        Double4::W,
    );
    let (min, max) = light_extents(view, RECEIVER_MIN, RECEIVER_MAX);
    let (_, caster_max) = light_extents(view, CASTER_MIN, CASTER_MAX);
    let near = (-(max.z.max(caster_max.z)) - 4.0).max(1.0);
    let far = (-min.z + 4.0).max(near + 1.0);
    let width = max.x - min.x + 2.0;
    let height = max.y - min.y + 2.0;
    let depth = far - near;
    let projection = Double4x4::from_rows(
        Double4::new(2.0 / width, 0.0, 0.0, -(min.x + max.x) / width),
        Double4::new(0.0, 2.0 / height, 0.0, -(min.y + max.y) / height),
        Double4::new(0.0, 0.0, -1.0 / depth, -near / depth),
        Double4::W,
    );
    (projection * view).as_mat4()
}

fn light_extents(view: Double4x4, bottom: Double3, top: Double3) -> (Double3, Double3) {
    let mut min = Double3::splat(f64::INFINITY);
    let mut max = Double3::splat(f64::NEG_INFINITY);
    for x in [bottom.x, top.x] {
        for y in [bottom.y, top.y] {
            for z in [bottom.z, top.z] {
                let light = view.transform_point3(Double3::new(x, y, z));
                min = min.min(light);
                max = max.max(light);
            }
        }
    }
    (min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_view_fits_receiver_corners_in_wgpu_depth_range() {
        let matrix = projection(Vector3::new(0.916, 0.225, 0.331));
        for x in [RECEIVER_MIN.x, RECEIVER_MAX.x] {
            for y in [RECEIVER_MIN.y, RECEIVER_MAX.y] {
                for z in [RECEIVER_MIN.z, RECEIVER_MAX.z] {
                    let ndc = matrix.project_point3(Double3::new(x, y, z).as_vec3());
                    assert!(ndc.x.abs() < 1.0 && ndc.y.abs() < 1.0);
                    assert!(ndc.z > 0.0 && ndc.z < 1.0);
                }
            }
        }
    }
}
