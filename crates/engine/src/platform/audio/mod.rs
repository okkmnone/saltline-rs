//! Cross-platform, asset-free procedural audio using Rodio's device mixer.

mod source;
use std::{
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use glam::Vec3;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer};
pub use source::{
    AudioBus, AudioClip, AudioListener, AudioMixer, AudioScore, AudioSource, PlaybackState,
};

use crate::world::scene::Camera;

/// Mixer and procedural asset sample rate in Hz.
pub const SAMPLE_RATE: u32 = 44_100;

/// Numeric sound identity supplied by a game content package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoundId(pub u16);

/// Immutable PCM clips uploaded by the application; mixer ownership is generic.
#[derive(Debug)]
pub struct SoundBank {
    clips: Vec<Arc<[f32]>>,
}
impl SoundBank {
    /// Create a validated bank of linear PCM clips.
    ///
    /// # Panics
    /// Panics if a clip is empty, too long, or contains invalid samples.
    pub fn new(clips: Vec<Vec<f32>>) -> Self {
        let clips = clips
            .into_iter()
            .map(|clip| {
                assert!(!clip.is_empty() && clip.len() <= SAMPLE_RATE as usize * 8);
                assert!(
                    clip.iter()
                        .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
                );
                Arc::<[f32]>::from(clip)
            })
            .collect();
        Self { clips }
    }

    /// Retrieve an immutable shared clip without copying its PCM.
    pub fn clip(&self, id: SoundId) -> Option<AudioClip> {
        AudioClip::from_shared(self.clips.get(usize::from(id.0))?.clone(), 1).ok()
    }

    pub fn samples(&self, id: SoundId) -> Option<&[f32]> {
        self.clips.get(usize::from(id.0)).map(Arc::as_ref)
    }
}
/// An ephemeral sound request emitted by the game on the simulation thread.
#[derive(Clone, Copy, Debug)]
pub struct AudioEvent {
    pub cue: SoundId,
    pub position: Option<Vec3>,
    pub gain: f32,
}

impl AudioEvent {
    pub const fn at(cue: SoundId, position: Vec3) -> Self {
        Self {
            cue,
            position: Some(position),
            gain: 1.0,
        }
    }

    pub const fn local(cue: SoundId) -> Self {
        Self {
            cue,
            position: None,
            gain: 1.0,
        }
    }
}

/// A sample-aligned stereo loop mixer. Every stem advances even while muted;
/// changing the gains never restarts a musical phrase.
struct LayeredLoop {
    layers: &'static [Vec<f32>],
    targets: Arc<[AtomicU32]>,
    gains: Vec<f32>,
    cursor: usize,
}
impl Iterator for LayeredLoop {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.cursor.is_multiple_of(2) {
            // Source music gain time constant is half a second.
            let a = 1.0 - (-2.0 / SAMPLE_RATE as f32).exp();
            for (gain, target) in self.gains.iter_mut().zip(self.targets.iter()) {
                *gain += (f32::from_bits(target.load(Ordering::Relaxed)) - *gain) * a;
            }
        }
        let x = self
            .layers
            .iter()
            .zip(&self.gains)
            .map(|(s, g)| s[self.cursor] * g)
            .sum::<f32>();
        self.cursor = (self.cursor + 1) % self.layers[0].len();
        Some(x.clamp(-1.0, 1.0))
    }
}
impl Source for LayeredLoop {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        NonZero::new(2).expect("stereo channel count")
    }

    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(SAMPLE_RATE).expect("nonzero sample rate")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Rodio owns the audio thread and cross-platform device. No custom OS bindings.
pub struct AudioOutput {
    device: MixerDeviceSink,
    music: Option<Player>,
    score: Option<Player>,
    score_gains: Option<Arc<[AtomicU32]>>,
    voices: source::Voices,
    mixer: AudioMixer,
    ambience_gain: f32,
    component_score: Option<(crate::world::objects::GameObjectId, usize)>,
}

impl AudioOutput {
    /// Initialize only for a real game window; headless captures never open a device.
    pub fn open() -> Result<Self, String> {
        DeviceSinkBuilder::open_default_sink()
            .map(|device| Self {
                device,
                music: None,
                score: None,
                score_gains: None,
                voices: source::Voices::default(),
                mixer: AudioMixer::default(),
                ambience_gain: 1.0,
                component_score: None,
            })
            .map_err(|error| error.to_string())
    }

    /// Play and repeat a game-selected, engine- or game-generated music track.
    /// Music is opt-in and never tied to a particular game state or score.
    ///
    /// Reject invalid PCM before touching the currently playing track.
    pub fn play_music_loop(&mut self, samples: &[f32], gain: f32) -> Result<(), String> {
        self.play_music_loop_channels(samples, gain, 1)
    }

    /// Start a mono or interleaved stereo loop without collapsing stereo ambience.
    pub fn play_music_loop_channels(
        &mut self,
        samples: &[f32],
        gain: f32,
        channels: u16,
    ) -> Result<(), String> {
        if !(1..=2).contains(&channels)
            || samples.is_empty()
            || !samples.len().is_multiple_of(usize::from(channels))
            || samples.len() > SAMPLE_RATE as usize * 30 * usize::from(channels)
            || !gain.is_finite()
            || !(0.0..=1.0).contains(&gain)
            || !samples
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        {
            return Err("Music must be finite PCM <=30 seconds at gain 0..=1".into());
        }
        let stereo = if channels == 2 {
            samples.to_vec()
        } else {
            samples.iter().flat_map(|&x| [x, x]).collect()
        };
        let sink = Player::connect_new(self.device.mixer());
        sink.set_volume(gain * self.mixer.gain(AudioBus::Ambience));
        self.ambience_gain = gain;
        sink.append(
            SamplesBuffer::new(
                NonZero::new(2).unwrap_or(NonZero::<u16>::MIN),
                NonZero::new(SAMPLE_RATE).unwrap_or(NonZero::<u32>::MIN),
                stereo,
            )
            .repeat_infinite(),
        );
        self.stop_music();
        self.music = Some(sink);
        Ok(())
    }

    /// Start game-authored, equally long stereo stems on one sample clock.
    /// This is independent of the existing ambience/background loop.
    pub fn play_layered_score(
        &mut self,
        layers: &'static [Vec<f32>],
        gains: &[f32],
    ) -> Result<(), String> {
        if layers.is_empty()
            || layers.len() > 8
            || layers.len() != gains.len()
            || layers[0].is_empty()
            || !layers[0].len().is_multiple_of(2)
            || layers[0].len() > SAMPLE_RATE as usize * 30 * 2
            || layers.iter().any(|s| {
                s.len() != layers[0].len() || s.iter().any(|v| !v.is_finite() || v.abs() > 1.0)
            })
            || gains
                .iter()
                .any(|g| !g.is_finite() || !(0.0..=1.0).contains(g))
        {
            return Err("Invalid layered stereo score".into());
        }
        let targets: Arc<[AtomicU32]> = gains
            .iter()
            .map(|g| AtomicU32::new(g.to_bits()))
            .collect::<Vec<_>>()
            .into();
        let player = Player::connect_new(self.device.mixer());
        player.set_volume(self.mixer.gain(AudioBus::Music));
        player.append(LayeredLoop {
            layers,
            targets: targets.clone(),
            gains: vec![0.0; gains.len()],
            cursor: 0,
        });
        if let Some(old) = self.score.replace(player) {
            old.stop();
        }
        self.score_gains = Some(targets);
        Ok(())
    }

    /// Publish updated layer gains without allocations or restarting playback.
    pub fn set_score_gains(&self, gains: &[f32]) {
        if let Some(targets) = &self.score_gains
            && targets.len() <= gains.len()
        {
            for (target, &gain) in targets.iter().zip(gains) {
                if gain.is_finite() {
                    target.store(gain.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
                }
            }
        }
    }

    /// Legacy application gain callback cannot override an active score component.
    pub fn set_application_score_gains(&self, gains: &[f32]) {
        if self.component_score.is_none() {
            self.set_score_gains(gains);
        }
    }

    /// Stop a previously started procedural or game-authored background loop.
    pub fn stop_music(&mut self) {
        if let Some(music) = self.music.take() {
            music.stop();
        }
    }

    /// Apply bus gain settings and synchronize attached audio sources.
    /// Returns the effective listener for transient events.
    pub fn sync_world(
        &mut self,
        world: &crate::world::objects::ObjectWorld,
        camera: Camera,
    ) -> Camera {
        self.set_mixer(
            world
                .get_resource::<AudioMixer>()
                .copied()
                .unwrap_or_default(),
        );
        if let Some((id, score)) = world.active_components::<AudioScore>().next() {
            let key = (id, score.asset_identity());
            if self.component_score != Some(key) {
                let layers = score.layers();
                if layers.len() <= score.gains().len() {
                    match self.play_layered_score(layers, &score.gains()[..layers.len()]) {
                        Ok(()) => self.component_score = Some(key),
                        Err(error) => log::error!("Score component unavailable: {error}"),
                    }
                }
            }
            if self.component_score == Some(key) {
                self.set_score_gains(score.gains());
            }
        } else if self.component_score.take().is_some() {
            if let Some(score) = self.score.take() {
                score.stop();
            }
            self.score_gains = None;
        }

        let listener = AudioListener::resolve(world, camera);
        self.voices
            .synchronize(world, self.device.mixer(), listener, self.mixer);
        listener
    }

    pub fn set_mixer(&mut self, mixer: AudioMixer) {
        self.mixer = mixer;
        if let Some(player) = &self.music {
            player.set_volume(self.ambience_gain * mixer.gain(AudioBus::Ambience));
        }
        if let Some(player) = &self.score {
            player.set_volume(mixer.gain(AudioBus::Music));
        }
    }

    pub fn play(&self, event: AudioEvent, listener: Camera, bank: &SoundBank) {
        self.play_on_bus(event, listener, bank, AudioBus::Effects);
    }

    pub fn play_on_bus(
        &self,
        event: AudioEvent,
        listener: Camera,
        bank: &SoundBank,
        bus: AudioBus,
    ) {
        let (left, right) = stereo_gains(event, listener);
        let gain = self.mixer.gain(bus);
        let (left, right) = (left * gain, right * gain);
        if left.max(right) < 0.005 {
            return;
        }
        let Some(samples) = bank.samples(event.cue) else {
            return;
        };
        let mut stereo = Vec::with_capacity(samples.len() * 2);
        for &sample in samples {
            stereo.push(sample * left);
            stereo.push(sample * right);
        }
        self.device.mixer().add(SamplesBuffer::new(
            NonZero::new(2).unwrap_or(NonZero::<u16>::MIN),
            NonZero::new(SAMPLE_RATE).unwrap_or(NonZero::<u32>::MIN),
            stereo,
        ));
    }
}

/// Deterministic stereo distance and camera-facing pan; deliberately not full HRTF.
fn stereo_gains(event: AudioEvent, listener: Camera) -> (f32, f32) {
    if !event.gain.is_finite() || event.gain <= 0.0 {
        return (0.0, 0.0);
    }
    let (attenuation, pan) = match event.position {
        Some(position) if position.is_finite() && listener.eye.is_finite() => {
            let relative = position - listener.eye;
            let distance = relative.length();
            if !distance.is_finite() {
                return (0.0, 0.0);
            }
            let planar = Vec3::new(relative.x, 0.0, relative.z);
            let pan = if planar.length_squared() > 0.0001 && listener.yaw.is_finite() {
                let right = Vec3::new(listener.yaw.cos(), 0.0, -listener.yaw.sin());
                planar.normalize().dot(right).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            (
                (1.0 / (1.0 + (distance / 12.0).powi(2))).clamp(0.0, 1.0),
                pan,
            )
        }
        Some(_) => return (0.0, 0.0),
        None => (1.0, 0.0),
    };
    let volume = event.gain.clamp(0.0, 1.0) * attenuation;
    (
        volume * ((1.0 - pan) * 0.5).sqrt(),
        volume * ((1.0 + pan) * 0.5).sqrt(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layered_score_stays_sample_aligned_and_keeps_muted_stems_advancing() {
        static LAYERS: std::sync::OnceLock<Vec<Vec<f32>>> = std::sync::OnceLock::new();
        let layers =
            LAYERS.get_or_init(|| vec![vec![0.1, 0.2, 0.3, 0.4], vec![0.2, 0.1, 0.4, 0.3]]);
        let targets: Arc<[AtomicU32]> =
            vec![AtomicU32::new(1.0_f32.to_bits()), AtomicU32::new(0)].into();
        let mut source = LayeredLoop {
            layers,
            targets: targets.clone(),
            gains: vec![1.0, 0.0],
            cursor: 0,
        };
        assert_eq!(source.next(), Some(0.1));
        assert_eq!(source.next(), Some(0.2));
        targets[1].store(1.0_f32.to_bits(), Ordering::Relaxed);
        assert!(source.next().expect("loop sample") > 0.3);
        assert!(source.next().expect("loop sample") > 0.4);
        assert_eq!(source.cursor, 0);
    }

    #[test]
    fn sound_bank_rejects_invalid_samples_and_handles_unknown_ids() {
        let bank = SoundBank::new(vec![vec![0.0, 0.35, -0.35]]);
        assert_eq!(
            bank.samples(SoundId(0)),
            Some([0.0, 0.35, -0.35].as_slice())
        );
        assert!(bank.samples(SoundId(17)).is_none());
    }
    #[test]
    fn spatialization_is_relative_to_listener_orientation() {
        let camera = Camera {
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let event = AudioEvent::at(SoundId(0), Vec3::new(6.0, 0.0, 0.0));
        let (left, right) = stereo_gains(event, camera);
        assert!(right > left);
        let distant = AudioEvent::at(SoundId(0), Vec3::new(400.0, 0.0, 0.0));
        let (_, faint) = stereo_gains(distant, camera);
        assert!(faint < right);
    }
}
