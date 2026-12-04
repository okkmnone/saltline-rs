//! Source Saltline score (G8/q8/X8/Y8/$8): five phase-aligned 100 BPM
//! procedural instruments, independently peak-normalized as in the browser.
use engine::platform::audio::SAMPLE_RATE;
use std::{
    f32::consts::{PI, TAU},
    sync::OnceLock,
};
const SR: usize = 32_000;
const LEN: usize = 614_400;
const SECONDS: f32 = 19.2;
const ROOT: [i32; 4] = [38, 34, 31, 33];
const BASE: [i32; 4] = [50, 46, 43, 45];
const TONES: [[i32; 5]; 4] = [
    [0, 3, 7, 12, 10],
    [0, 4, 7, 12, 11],
    [0, 3, 7, 12, 10],
    [0, 5, 7, 12, 10],
];
const PEAK: [f32; 5] = [0.5, 0.45, 0.7, 0.45, 0.45];
fn hz(m: i32) -> f32 {
    440.0 * 2_f32.powf((m - 69) as f32 / 12.0)
}
fn mix(out: &mut [f32], clip: &[f32], time: f32, gain: f32) {
    let start = ((time * SR as f32).round() as i64).rem_euclid(out.len() as i64) as usize;
    for (j, &x) in clip.iter().enumerate() {
        let i = (start + j) % out.len();
        out[i] += x * gain;
    }
}
fn length(seconds: f32) -> usize {
    (seconds * SR as f32).round() as usize
}
fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_add(0x6d2b79f5);
    let mut t = (*seed ^ (*seed >> 15)).wrapping_mul(*seed | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    (t ^ (t >> 14)) as f32 / 4294967296.0
}
#[derive(Default)]
struct Biquad {
    z1: f32,
    z2: f32,
    b: [f32; 5],
}
impl Biquad {
    fn low(&mut self, hz: f32, q: f32) {
        let (s, c) = (TAU * hz.clamp(10.0, SR as f32 * 0.47) / SR as f32).sin_cos();
        let a = s / (2.0 * q);
        let d = 1.0 + a;
        self.b = [
            (1.0 - c) * 0.5 / d,
            (1.0 - c) / d,
            (1.0 - c) * 0.5 / d,
            -2.0 * c / d,
            (1.0 - a) / d,
        ];
    }
    fn high(&mut self, hz: f32, q: f32) {
        self.low(hz, q);
        let c = (TAU * hz / SR as f32).cos();
        let d = 1.0 + (TAU * hz / SR as f32).sin() / (2.0 * q);
        self.b[0] = (1.0 + c) * 0.5 / d;
        self.b[1] = -(1.0 + c) / d;
        self.b[2] = self.b[0];
    }
    fn step(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z1;
        self.z1 = self.b[1] * x - self.b[3] * y + self.z2;
        self.z2 = self.b[2] * x - self.b[4] * y;
        y
    }
}
fn pad(m: i32, hold: f32, attack: f32, release: f32, detune: f32, rng: &mut u32) -> Vec<f32> {
    let mut phase = [random(rng), random(rng), random(rng)];
    let frequencies = [1.0 - detune, 1.0, 1.0 + detune * 1.1].map(|d| hz(m) * d / SR as f32);
    let n = length(hold + release);
    (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            let p = phase
                .iter_mut()
                .zip(frequencies)
                .map(|(x, d)| {
                    *x = (*x + d).fract();
                    2.0 * *x - 1.0
                })
                .sum::<f32>();
            let env = if t < hold {
                1.0 - (-t / attack).exp()
            } else {
                (1.0 - (-hold / attack).exp()) * (-(t - hold) / (release * 0.3)).exp()
            };
            p * env * 0.33 * (((n - 1 - i) as f32 / length(0.1) as f32).min(1.0)).powi(2)
        })
        .collect()
}
fn drone(mut seed: u32) -> Vec<f32> {
    let mut out = vec![0.0; LEN];
    for (i, &root) in ROOT.iter().enumerate() {
        for (note, gain) in [(0, 1.0), (7, 0.6), (12, 0.5), (TONES[i][1] + 12, 0.28)] {
            mix(
                &mut out,
                &pad(root + note, 4.6, 1.3, 1.8, 0.0035, &mut seed),
                i as f32 * 4.8 - 0.5,
                gain * 0.3,
            );
        }
    }
    mix(
        &mut out,
        &pad(26, SECONDS - 0.2, 2.5, 0.2, 0.002, &mut seed),
        0.1,
        0.16,
    );
    let mut filter = Biquad::default();
    // Warm periodic IIR history before producing the retained cycle.
    for pass in 0..2 {
        for (j, x) in out.iter_mut().enumerate() {
            let t = j as f32 / LEN as f32;
            if j % 32 == 0 {
                filter.low(
                    560.0 + 300.0 * (TAU * t * 2.0).sin() + 120.0 * (TAU * t * 5.0 + 1.0).sin(),
                    0.9,
                );
            }
            let y = filter.step(*x);
            if pass == 1 {
                *x = y;
            }
        }
    }
    out
}
fn pluck(m: i32, accent: f32) -> Vec<f32> {
    let (mut p, mut q, mut a, mut b, mut coeff) = (0.0_f32, 0.0_f32, 0.0, 0.0, 0.0);
    let d = hz(m) / SR as f32;
    let n = length(0.42);
    (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            p = (p + d).fract();
            q = (q + d * 0.5).fract();
            if i % 16 == 0 {
                coeff =
                    1.0 - (-TAU * (300.0 + 2600.0 * accent * (-t / 0.06).exp()) / SR as f32).exp();
            }
            let x = 2.0 * p - 1.0 + if q < 0.5 { 0.4 } else { -0.4 };
            a += (x - a) * coeff;
            b += (a - b) * coeff;
            b * (-t / 0.1).exp()
                * (i as f32 / 40.0).min(1.0)
                * (((n - 1 - i) as f32 / length(0.03) as f32).min(1.0)).powi(2)
        })
        .collect()
}
fn ost() -> Vec<f32> {
    let mut out = vec![0.0; LEN];
    let notes = [0, 0, 2, 0, 1, 0, 2, 0, 3, 0, 2, 0, 1, 0, 4, 2];
    let accents = [
        1.0, 0.45, 0.7, 0.45, 0.85, 0.45, 0.7, 0.5, 1.0, 0.45, 0.7, 0.45, 0.85, 0.5, 0.8, 0.6,
    ];
    for j in 0..128 {
        let c = j >> 5;
        let a = j & 15;
        let p = pluck(BASE[c] + TONES[c][notes[a]], accents[a]);
        mix(
            &mut out,
            &p,
            j as f32 * 0.15,
            0.5 * (0.5 + 0.5 * accents[a]),
        );
        mix(&mut out, &p, j as f32 * 0.15 + 0.45, 0.14);
    }
    out
}
fn brass_note(m: i32) -> Vec<f32> {
    let n = length(4.7);
    let mut filter = Biquad::default();
    let (mut p, mut q) = (0.0_f32, 0.0_f32);
    (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            let f = i as f32 / n as f32;
            let env = (PI * f.powf(0.8)).sin().max(0.0).powf(1.5);
            let d = hz(m) * (1.0 + 0.004 * (TAU * 5.1 * t).sin() * t.min(1.0)) / SR as f32;
            p = (p + d).fract();
            q = (q + d * 1.004).fract();
            if i % 32 == 0 {
                filter.low(240.0 + 1700.0 * env * env, 1.1);
            }
            filter.step(2.0 * p + 2.0 * q - 2.0) * env * 0.5
        })
        .collect()
}
fn brass() -> Vec<f32> {
    let mut out = vec![0.0; LEN];
    for (i, &root) in ROOT.iter().enumerate() {
        for (note, gain) in [(12, 1.0), (19, 0.7), (24 + TONES[i][1], 0.5), (24, 0.4)] {
            mix(
                &mut out,
                &brass_note(root + note),
                i as f32 * 4.8 + 0.05,
                gain * 0.3,
            );
        }
    }
    out
}
fn motif_note(m: i32) -> Vec<f32> {
    let n = length(3.2);
    let f = hz(m);
    (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            let x = [
                (1.0, 0.3, 1.0),
                (2.003, 0.18, 0.4),
                (3.01, 0.1, 0.18),
                (4.2, 0.05, 0.1),
                (0.5, 0.3, 0.25),
            ]
            .into_iter()
            .map(|(h, d, a)| (TAU * f * h * t).sin() * (-t / (3.2 * d)).exp() * a)
            .sum::<f32>();
            x * (t / 0.006).min(1.0) * (((n - 1 - i) as f32 / length(0.2) as f32).min(1.0)).powi(2)
        })
        .collect()
}
fn motif() -> Vec<f32> {
    let mut out = vec![0.0; LEN];
    for (bar, notes, gain) in [(0.0, [62, 69, 70, 65], 0.5), (9.6, [62, 69, 72, 67], 0.42)] {
        for (offset, note) in [0.0, 0.9, 1.8, 3.0].into_iter().zip(notes) {
            let p = motif_note(note);
            for (delay, amount) in [(0.0, 1.0), (0.45, 0.28), (0.9, 0.1)] {
                mix(&mut out, &p, bar + offset + delay, gain * amount);
            }
        }
    }
    out
}
fn kick(seconds: f32, from: f32, to: f32, sweep: f32, decay: f32) -> Vec<f32> {
    let mut phase = 0.0;
    (0..length(seconds))
        .map(|i| {
            let t = i as f32 / SR as f32;
            phase += TAU * (to + (from - to) * (-t / sweep).exp()) / SR as f32;
            phase.sin() * (-t / decay).exp() * (1.0 - (-t / 0.002).exp())
        })
        .collect()
}
fn noise(seconds: f32, decay: f32, hz: f32, high: bool, rng: &mut u32) -> Vec<f32> {
    let mut f = Biquad::default();
    if high {
        f.high(hz, 0.707)
    } else {
        f.low(hz, 0.707);
    }
    let mut out: Vec<_> = (0..length(seconds))
        .map(|i| f.step(random(rng) * 2.0 - 1.0) * (-(i as f32 / SR as f32) / decay).exp())
        .collect();
    let max = out.iter().fold(0.001_f32, |a, x| a.max(x.abs()));
    for x in &mut out {
        *x /= max;
    }
    out
}
fn perc() -> Vec<f32> {
    let mut out = vec![0.0; LEN / 2];
    let mut rng = 22063;
    for j in 0..4 {
        let t = j as f32 * 2.4;
        for (start, gain) in [(t, 1.0), (t + 2.1, if j % 2 == 1 { 0.6 } else { 0.0 })] {
            mix(&mut out, &kick(0.9, 74.0, 34.0, 0.07, 0.24), start, gain);
            mix(
                &mut out,
                &noise(0.4, 0.07, 240.0, false, &mut rng),
                start,
                gain * 1.2,
            );
        }
        mix(&mut out, &kick(0.5, 104.0, 57.2, 0.05, 0.12), t + 1.5, 0.55);
        mix(
            &mut out,
            &noise(0.1, 0.02, 600.0, false, &mut rng),
            t + 1.5,
            0.275,
        );
        for k in 0..16 {
            let accent = k % 4 == 2;
            let p = noise(
                0.06,
                if accent { 0.018 } else { 0.008 },
                6500.0,
                true,
                &mut rng,
            );
            mix(
                &mut out,
                &p,
                t + k as f32 * 0.15,
                if accent {
                    0.34
                } else if k % 2 == 1 {
                    0.11
                } else {
                    0.2
                },
            );
        }
    }
    for (k, f) in [120.0, 104.0, 88.0, 74.0].into_iter().enumerate() {
        mix(
            &mut out,
            &kick(0.5, f, f * 0.55, 0.05, 0.12),
            7.2 + (12 + k) as f32 * 0.15,
            0.6,
        );
    }
    let out: Vec<_> = out
        .into_iter()
        .map(|x| (x * 1.3).tanh() / 1.3_f32.tanh())
        .collect();
    [out.as_slice(), out.as_slice()].concat()
}
fn stereo(l: Vec<f32>, r: Vec<f32>, peak: f32) -> Vec<f32> {
    let max = l.iter().chain(&r).fold(0.001_f32, |a, x| a.max(x.abs()));
    let n = (SECONDS as f64 * SAMPLE_RATE as f64).round() as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let p = i as f64 * SR as f64 / SAMPLE_RATE as f64;
        let j = p.floor() as usize;
        let f = p.fract() as f32;
        for c in [&l, &r] {
            out.push((c[j % LEN] * (1.0 - f) + c[(j + 1) % LEN] * f) * peak / max);
        }
    }
    out
}
/// Five immutable equal-duration stereo stems: drone, ostinato, percussion,
/// brass and melodic motif. Music and weather remain independent sources.
pub fn stems() -> &'static [Vec<f32>] {
    static STEMS: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    STEMS.get_or_init(|| {
        let mut out = vec![stereo(drone(0x337ab3), drone(0x87123), PEAK[0])];
        for (i, x) in [ost(), perc(), brass(), motif()].into_iter().enumerate() {
            out.push(stereo(x.clone(), x, PEAK[i + 1]));
        }
        out
    })
}
pub fn gains(phase: crate::mission::gameplay::Phase, intensity: f32) -> [f32; 5] {
    use crate::mission::gameplay::Phase;
    let i = intensity.clamp(0.0, 1.0);
    let smooth = |lo: f32, hi: f32| {
        let x: f32 = ((i - lo) / (hi - lo)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let layer = match phase {
        Phase::Title => [0.85, 0.0, 0.0, 0.0, 0.9],
        Phase::Intro => [0.8, 0.0, 0.0, 0.0, 0.6],
        Phase::Dead => [0.75, 0.0, 0.0, 0.0, 0.0],
        Phase::Complete => [0.6, 0.0, 0.0, 0.0, 0.7],
        Phase::Playing | Phase::Paused => [
            0.6 + 0.3 * i,
            smooth(0.05, 0.5) * 0.85,
            smooth(0.4, 0.8) * 0.95,
            smooth(0.62, 1.0) * 0.8,
            0.0,
        ],
    };
    layer.map(|g| g * 0.62 * if phase == Phase::Paused { 0.45 } else { 1.0 })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_score_has_five_normalized_phase_aligned_layers() {
        let s = stems();
        assert_eq!(s.len(), 5);
        for (i, p) in s.iter().enumerate() {
            assert_eq!(
                p.len(),
                (SECONDS as f64 * SAMPLE_RATE as f64).round() as usize * 2
            );
            assert!(p.iter().all(|v| v.is_finite() && v.abs() <= PEAK[i] + 1e-5));
            assert!(p.iter().any(|v| v.abs() > PEAK[i] * 0.8));
        }
        assert!(s[0].as_chunks::<2>().0.iter().any(|p| p[0] != p[1]));
        assert!(gains(crate::mission::gameplay::Phase::Title, 0.0)[4] > 0.5);
        assert!(gains(crate::mission::gameplay::Phase::Playing, 1.0)[2] > 0.5);
    }
}
