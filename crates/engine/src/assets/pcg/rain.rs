//! Deterministic procedural outdoor rain: filtered beds, dense drops and splash ticks.
//! The source rain synthesizer uses two independent six-second channels.
use std::sync::OnceLock;

use crate::platform::audio::SAMPLE_RATE;

const RATE: usize = 32_000;
const LENGTH: usize = RATE * 6;
const TAU: f32 = std::f32::consts::TAU;

struct Random(u32);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1_831_565_813);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f32 / 4_294_967_296.0
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        min + self.next() * (max - min)
    }
}

#[derive(Clone, Copy)]
enum Filter {
    Low,
    High,
    Band,
}
fn filter(samples: &mut [f32], kind: Filter, hz: f32, q: f32, periodic: bool) {
    let w = TAU * hz / RATE as f32;
    let (sin, cos) = w.sin_cos();
    let alpha = sin / (2.0 * q);
    let divisor = 1.0 + alpha;
    let (b0, b1, b2) = match kind {
        Filter::Low => ((1.0 - cos) * 0.5, 1.0 - cos, (1.0 - cos) * 0.5),
        Filter::High => ((1.0 + cos) * 0.5, -(1.0 + cos), (1.0 + cos) * 0.5),
        Filter::Band => (alpha, 0.0, -alpha),
    };
    let (b0, b1, b2, a1, a2) = (
        b0 / divisor,
        b1 / divisor,
        b2 / divisor,
        -2.0 * cos / divisor,
        (1.0 - alpha) / divisor,
    );
    let (mut z1, mut z2) = (0.0, 0.0);
    let mut step = |x: f32| {
        let y = b0 * x + z1;
        z1 = b1 * x - a1 * y + z2;
        z2 = b2 * x - a2 * y;
        y
    };
    if periodic {
        for &x in samples.iter() {
            step(x);
        }
    }
    for x in samples {
        *x = step(*x);
    }
}

fn bed(rng: &mut Random, filters: &[(Filter, f32, f32)]) -> Vec<f32> {
    let tail = RATE * 2 / 5;
    let mut out: Vec<_> = (0..LENGTH + tail).map(|_| rng.range(-1.0, 1.0)).collect();
    for &(mode, hz, q) in filters {
        filter(&mut out, mode, hz, q, false);
    }
    for i in 0..tail {
        let a = (i as f32 + 0.5) / tail as f32 * std::f32::consts::FRAC_PI_2;
        out[i] = out[i] * a.sin() + out[LENGTH + i] * a.cos();
    }
    out.truncate(LENGTH);
    out
}

fn channel(seed: u32) -> Vec<f32> {
    let mut rng = Random(seed);
    let mut out = bed(
        &mut rng,
        &[(Filter::High, 900.0, 0.6), (Filter::Low, 8500.0, 0.6)],
    );
    let low = bed(&mut rng, &[(Filter::Band, 420.0, 0.5)]);
    for (a, b) in out.iter_mut().zip(low) {
        *a = *a * 0.5 + b * 0.75;
    }
    let mut drops = vec![0.0; LENGTH];
    for _ in 0..1020 {
        let start = (rng.next() * LENGTH as f32) as usize % LENGTH;
        let len = (rng.range(0.0006, 0.003) * RATE as f32).round() as usize;
        let gain = rng.next().powi(3) * 1.6 + 0.15;
        for i in 0..len {
            drops[(start + i) % LENGTH] +=
                rng.range(-1.0, 1.0) * gain * (-5.0 * i as f32 / len as f32).exp();
        }
    }
    filter(&mut drops, Filter::High, 2200.0, 0.7, true);
    for _ in 0..30 {
        let hz = rng.range(700.0, 2100.0);
        let len = (rng.range(0.008, 0.020) * RATE as f32).round() as usize;
        let start = (rng.next() * LENGTH as f32) as usize % LENGTH;
        let gain = rng.range(0.08, 0.3);
        let mut phase = 0.0;
        for i in 0..len {
            let t = i as f32 / len as f32;
            phase += TAU * hz * 1.7_f32.powf(t) / RATE as f32;
            drops[(start + i) % LENGTH] += phase.sin() * (std::f32::consts::PI * t).sin() * gain;
        }
    }
    for (a, b) in out.iter_mut().zip(drops) {
        *a += b * 0.55;
    }
    out
}

/// Six-second independently synthesized stereo rain, interleaved at the
/// engine's device sample rate. Peak normalization is shared between channels.
pub fn rain_stereo_loop() -> &'static [f32] {
    static AMBIENCE: OnceLock<Vec<f32>> = OnceLock::new();
    AMBIENCE
        .get_or_init(|| {
            let left = channel(0x790c_26b5);
            let right = channel(0x4c83_02a1);
            let peak = left
                .iter()
                .chain(&right)
                .map(|v| v.abs())
                .fold(0.0_f32, f32::max);
            let size = SAMPLE_RATE as usize * 6;
            let mut out = Vec::with_capacity(size * 2);
            for i in 0..size {
                let t = i as f64 * RATE as f64 / SAMPLE_RATE as f64;
                let a = t.floor() as usize;
                let f = t.fract() as f32;
                for channel in [&left, &right] {
                    out.push(
                        (channel[a % LENGTH] * (1.0 - f) + channel[(a + 1) % LENGTH] * f) * 0.5
                            / peak.max(0.001),
                    );
                }
            }
            out
        })
        .as_slice()
}

/// Mono compatibility for consumers that do not support stereo looping.
pub fn rain_loop() -> &'static [f32] {
    static MONO: OnceLock<Vec<f32>> = OnceLock::new();
    MONO.get_or_init(|| {
        rain_stereo_loop()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0] + p[1]) * 0.5)
            .collect()
    })
    .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rain_channels_are_independent_and_balanced() {
        let pcm = rain_stereo_loop();
        assert_eq!(pcm.len(), SAMPLE_RATE as usize * 6 * 2);
        let mut power = [0.0_f64; 2];
        let mut cross = 0.0_f64;
        for p in pcm.as_chunks::<2>().0 {
            power[0] += f64::from(p[0]).powi(2);
            power[1] += f64::from(p[1]).powi(2);
            cross += f64::from(p[0]) * f64::from(p[1]);
        }
        assert!((power[0] / power[1]).clamp(0.8, 1.25) == power[0] / power[1]);
        assert!((cross / (power[0] * power[1]).sqrt()).abs() < 0.05);
    }
    #[test]
    fn source_rain_is_bounded_and_has_no_muted_seam() {
        let pcm = rain_loop();
        assert_eq!(pcm.len(), SAMPLE_RATE as usize * 6);
        assert!(std::ptr::eq(pcm.as_ptr(), rain_loop().as_ptr()));
        assert!(pcm.iter().all(|v| v.is_finite() && v.abs() <= 0.5));
        let rms = |a: &[f32]| (a.iter().map(|v| v * v).sum::<f32>() / a.len() as f32).sqrt();
        let all = rms(pcm);
        let n = SAMPLE_RATE as usize / 10;
        assert!(all > 0.015 && all < 0.2);
        assert!(rms(&pcm[..n]) > all * 0.5 && rms(&pcm[pcm.len() - n..]) > all * 0.5);
        let max_step = pcm
            .windows(2)
            .map(|v| (v[1] - v[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!((pcm[0] - pcm[pcm.len() - 1]).abs() < max_step);
    }
}
