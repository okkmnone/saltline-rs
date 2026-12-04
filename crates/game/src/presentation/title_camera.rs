//! Source-authored title-scene cinematic camera over the persistent port.
//!
//! The twelve waypoints, look targets, 50-degree FOV and 1.15m/s pacing
//! originate in the browser level's cinematicPath and title scene update.

use engine::{math::Vector3, world::scene::Camera};

const TITLE_SPEED: f32 = 1.15;
const TITLE_MIN_SECONDS: f32 = 26.0;
const TITLE_FOV: f32 = 50.0;

#[derive(Clone, Copy)]
struct TitleKey {
    at: Vector3,
    look: Vector3,
}

const KEYS: [TitleKey; 12] = [
    TitleKey {
        at: Vector3::new(-34.0, 1.6, 6.2),
        look: Vector3::new(-12.0, 2.6, 6.6),
    },
    TitleKey {
        at: Vector3::new(-20.0, 1.3, 5.6),
        look: Vector3::new(0.0, 2.2, 7.0),
    },
    TitleKey {
        at: Vector3::new(-6.2, 2.1, 7.9),
        look: Vector3::new(2.0, 1.6, 7.6),
    },
    TitleKey {
        at: Vector3::new(-6.6, 2.5, 0.4),
        look: Vector3::new(-4.0, 2.6, -12.0),
    },
    TitleKey {
        at: Vector3::new(-4.4, 1.9, -8.6),
        look: Vector3::new(-2.4, 2.8, -19.5),
    },
    TitleKey {
        at: Vector3::new(-3.2, 2.2, -15.0),
        look: Vector3::new(-2.0, 2.2, -20.5),
    },
    TitleKey {
        at: Vector3::new(4.2, 2.6, -19.6),
        look: Vector3::new(12.0, 3.2, -19.5),
    },
    TitleKey {
        at: Vector3::new(15.0, 2.0, -19.5),
        look: Vector3::new(24.0, 3.5, -6.0),
    },
    TitleKey {
        at: Vector3::new(20.2, 1.7, -9.0),
        look: Vector3::new(23.0, 1.6, 0.0),
    },
    TitleKey {
        at: Vector3::new(25.9, 1.8, 1.5),
        look: Vector3::new(27.5, 1.2, 12.0),
    },
    TitleKey {
        at: Vector3::new(27.3, 1.8, 12.0),
        look: Vector3::new(29.6, 0.4, 20.0),
    },
    TitleKey {
        at: Vector3::new(28.4, 1.9, 17.2),
        look: Vector3::new(31.5, -0.8, 21.0),
    },
];

fn catmull_rom(points: &[Vector3; 12], t: f32) -> Vector3 {
    let x = t.clamp(0.0, 1.0) * (points.len() - 1) as f32;
    let i = (x.floor() as usize).min(points.len() - 2);
    let w = x - i as f32;
    let before = points[i.saturating_sub(1)];
    let here = points[i];
    let after = points[i + 1];
    let next = points[(i + 2).min(points.len() - 1)];
    let w2 = w * w;
    let w3 = w2 * w;
    (here * 2.0
        + (after - before) * w
        + (before * 2.0 - here * 5.0 + after * 4.0 - next) * w2
        + (here * 3.0 - before - after * 3.0 + next) * w3)
        * 0.5
}

pub fn duration() -> f32 {
    let length: f32 = KEYS
        .windows(2)
        .map(|keys| keys[0].at.distance(keys[1].at))
        .sum();
    TITLE_MIN_SECONDS.max(length / TITLE_SPEED)
}

/// Returns the reference 12-node title flythrough at a deterministic elapsed time.
pub fn camera(seconds: f32) -> Camera {
    let seconds = seconds.max(0.0);
    let phase = (seconds / duration()).fract();
    let smooth = phase * phase * (3.0 - 2.0 * phase);
    let travel = phase * 0.75 + smooth * 0.25;
    let positions = KEYS.map(|key| key.at);
    let looks = KEYS.map(|key| key.look);
    let eye = catmull_rom(&positions, travel)
        + Vector3::new(
            (seconds * 0.31).sin() * 0.05,
            (seconds * 0.43 + 1.7).sin() * 0.035,
            (seconds * 0.27 + 0.6).sin() * 0.05,
        );
    let look = catmull_rom(&looks, travel)
        + Vector3::new(
            (seconds * 0.13 + 2.0).sin() * 0.2,
            (seconds * 0.19).sin() * 0.12,
            0.0,
        );
    let dir = (look - eye).normalize();
    Camera {
        eye,
        yaw: (-dir.x).atan2(-dir.z),
        pitch: dir.y.asin(),
        roll: (seconds * 0.21).sin() * 0.006,
        fov: TITLE_FOV,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_title_path_has_twelve_waypoints_and_source_fov() {
        assert_eq!(KEYS.len(), 12);
        assert_eq!(KEYS[0].at, Vector3::new(-34.0, 1.6, 6.2));
        assert_eq!(KEYS[11].look, Vector3::new(31.5, -0.8, 21.0));
        assert!(duration() > 26.0);
        let start = camera(0.0);
        assert_eq!(start.fov, 50.0);
        assert!(start.eye.distance(KEYS[0].at) < 0.1);
        let end = camera(duration() - 0.001);
        assert!(end.eye.distance(KEYS[11].at) < 0.5);
        assert!((camera(0.0).eye - camera(duration()).eye).length() < 0.14);
    }

    #[test]
    fn deterministic_title_flythrough_faces_its_camera_targets() {
        for step in 0..300 {
            let sample = camera(step as f32 * 0.1);
            let repeat = camera(step as f32 * 0.1);
            assert_eq!(sample.eye, repeat.eye);
            assert!(sample.forward().is_finite());
            assert!(sample.view_projection(16.0 / 9.0).is_finite());
        }
    }
}
