//! Universal procedural sound effects and short, original looping music.
//! Synthesis is independent of games and hardware audio devices.
use std::{f32::consts::TAU, sync::OnceLock};

/// PCM sample rate re-exported from the platform mixer.
pub use crate::platform::audio::SAMPLE_RATE;
use crate::platform::audio::{SoundBank, SoundId};

/// Broad UI/physics audio categories, not weapons, enemies or mission identities.
#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommonSound {
    Click,
    Confirm,
    Cancel,
    SoftImpact,
    Whoosh,
}
impl CommonSound {
    pub const ALL: [Self; 5] = [
        Self::Click,
        Self::Confirm,
        Self::Cancel,
        Self::SoftImpact,
        Self::Whoosh,
    ];

    pub const fn id(self) -> SoundId {
        SoundId(self as u16)
    }
}

/// Deterministic starter sound recipe; call with a seed to vary noise texture.
#[derive(Clone, Copy, Debug)]
pub struct SoundRecipe {
    pub sound: CommonSound,
    pub seed: u64,
}
impl SoundRecipe {
    pub fn render(self) -> Vec<f32> {
        let (duration, start_hz, end_hz, noise_mix, falloff) = match self.sound {
            CommonSound::Click => (0.075_f32, 1080.0, 480.0, 0.32, 49.0),
            CommonSound::Confirm => (0.34, 650.0, 980.0, 0.04, 9.0),
            CommonSound::Cancel => (0.23, 490.0, 230.0, 0.08, 15.0),
            CommonSound::SoftImpact => (0.18, 130.0, 55.0, 0.66, 19.0),
            CommonSound::Whoosh => (0.42, 350.0, 90.0, 0.84, 5.0),
        };
        let mut noise_state = self.seed ^ 0xa076_1d64_78bd_642f;
        let count = (SAMPLE_RATE as f32 * duration) as usize;
        let mut samples = Vec::with_capacity(count);
        let mut phase = 0.0_f32;
        for sample in 0..count {
            let t = sample as f32 / SAMPLE_RATE as f32;
            let progress = t / duration;
            phase += TAU * (start_hz + (end_hz - start_hz) * progress) / SAMPLE_RATE as f32;
            noise_state ^= noise_state << 13;
            noise_state ^= noise_state >> 7;
            noise_state ^= noise_state << 17;
            let white = (noise_state >> 40) as f32 / 8_388_607.5 - 1.0;
            let fade_in = (t * 300.0).min(1.0);
            let fade_out = (1.0 - progress).clamp(0.0, 1.0);
            let envelope = fade_in * fade_out * (-falloff * t).exp();
            let signal = phase.sin() * (1.0 - noise_mix) + white * noise_mix;
            samples.push((signal * envelope * 0.42).clamp(-1.0, 1.0));
        }
        samples
    }
}

/// Borrow a lazily generated, ready-to-use generic five-cue sound bank.
///
/// A game with custom cues should return its own bank instead; sound IDs are
/// local to each bank and deliberately have no cross-game semantic meaning.
pub fn starter_sound_bank() -> &'static SoundBank {
    static BANK: OnceLock<SoundBank> = OnceLock::new();
    BANK.get_or_init(|| {
        SoundBank::new(
            CommonSound::ALL
                .iter()
                .map(|sound| {
                    SoundRecipe {
                        sound: *sound,
                        seed: 0,
                    }
                    .render()
                })
                .collect(),
        )
    })
}

/// Original engine-only music modes with no game/brand melodies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MusicStyle {
    Ambient,
    Arpeggio,
}

/// Adjustable reusable short music loop; sample count is bounded to eight beats.
#[derive(Clone, Copy, Debug)]
pub struct MusicRecipe {
    pub style: MusicStyle,
    pub seed: u64,
    pub bpm: u16,
    pub beats: u8,
}

/// Invalid loop parameters return an error before any sample buffer is allocated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicError {
    InvalidTempo,
    InvalidBeats,
}

impl MusicRecipe {
    pub const fn ambient(seed: u64) -> Self {
        Self {
            style: MusicStyle::Ambient,
            seed,
            bpm: 90,
            beats: 8,
        }
    }

    /// Generate an original short, seamless-at-boundary mono loop.
    pub fn render(self) -> Result<Vec<f32>, MusicError> {
        if !(60..=180).contains(&self.bpm) {
            return Err(MusicError::InvalidTempo);
        }
        if !(4..=8).contains(&self.beats) {
            return Err(MusicError::InvalidBeats);
        }
        let duration = 60.0 / f32::from(self.bpm) * f32::from(self.beats);
        let count = (duration * SAMPLE_RATE as f32) as usize;
        let mut samples = Vec::with_capacity(count);
        let notes = [0_i32, 2, 5, 7, 9, 12, 14, 17]; // widely used pentatonic intervals
        let offset = (self.seed % notes.len() as u64) as usize;
        let root = 146.832_38_f32; // D3 as a neutral reference frequency
        let beat = 60.0 / f32::from(self.bpm);
        for index in 0..count {
            let t = index as f32 / SAMPLE_RATE as f32;
            let pos = t / duration;
            let edge = (pos * 32.0).min((1.0 - pos) * 32.0).clamp(0.0, 1.0);
            let beat_index = (t / beat) as usize;
            let semi = notes[(beat_index + offset) % notes.len()];
            let freq = root * 2.0_f32.powf(semi as f32 / 12.0);
            let phase = TAU * freq * t;
            let pad = (TAU * root * 0.5 * t).sin() * 0.19 + (TAU * root * 0.75 * t).sin() * 0.10;
            let note_time = (t / beat).fract();
            let pluck = phase.sin() * (-note_time * 8.0).exp() * 0.20;
            let signal = match self.style {
                MusicStyle::Ambient => pad + pluck * 0.25,
                MusicStyle::Arpeggio => pad * 0.4 + pluck,
            };
            samples.push((signal * edge).clamp(-1.0, 1.0));
        }
        Ok(samples)
    }
}

/// A fully generated, original ambient loop; games opt in to music playback.
///
/// # Panics
/// Panics only if the fixed internal preset unexpectedly becomes invalid.
pub fn starter_music_loop() -> &'static [f32] {
    static MUSIC: OnceLock<Vec<f32>> = OnceLock::new();
    MUSIC
        .get_or_init(|| {
            MusicRecipe::ambient(0)
                .render()
                .expect("built-in ambient music parameters are valid")
        })
        .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_cues_are_repeatable_bounded_and_keep_local_ids() {
        let bank = starter_sound_bank();
        for (index, cue) in CommonSound::ALL.iter().enumerate() {
            assert_eq!(cue.id().0, index as u16);
            let clip = bank.samples(cue.id()).expect("common cue registered");
            assert_eq!(
                clip,
                SoundRecipe {
                    sound: *cue,
                    seed: 0
                }
                .render()
            );
            assert!(
                clip.iter()
                    .all(|value| value.is_finite() && value.abs() <= 1.0)
            );
            assert!(clip.iter().any(|value| value.abs() > 0.01));
        }
        assert!(bank.samples(SoundId(99)).is_none());
        assert_ne!(
            SoundRecipe {
                sound: CommonSound::SoftImpact,
                seed: 1
            }
            .render(),
            SoundRecipe {
                sound: CommonSound::SoftImpact,
                seed: 2
            }
            .render(),
        );
    }

    #[test]
    fn looping_original_music_has_bounded_duration_and_smooth_edges() {
        let a = MusicRecipe::ambient(4).render().expect("ambient");
        let b = MusicRecipe::ambient(4).render().expect("repeat");
        let c = MusicRecipe {
            style: MusicStyle::Arpeggio,
            ..MusicRecipe::ambient(4)
        }
        .render()
        .expect("arpeggio");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.len() >= SAMPLE_RATE as usize * 2 && a.len() <= SAMPLE_RATE as usize * 8);
        assert!(
            a.iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
        assert!(a[0].abs() < 0.0001 && a[a.len() - 1].abs() < 0.001);
        assert!(starter_music_loop().len() > 100_000);
    }

    #[test]
    fn music_rejects_oversized_or_invalid_patterns() {
        assert_eq!(
            MusicRecipe {
                bpm: 0,
                ..MusicRecipe::ambient(0)
            }
            .render()
            .err(),
            Some(MusicError::InvalidTempo)
        );
        assert_eq!(
            MusicRecipe {
                beats: 9,
                ..MusicRecipe::ambient(0)
            }
            .render()
            .err(),
            Some(MusicError::InvalidBeats)
        );
    }
}
