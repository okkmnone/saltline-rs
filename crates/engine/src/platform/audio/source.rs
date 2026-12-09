//! Unity-style audio data components and centralized native voice ownership.
use std::{
    collections::HashMap,
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use glam::Vec3;
use rodio::{Player, Source, mixer::Mixer};

use super::{AudioEvent, SAMPLE_RATE, SoundId, stereo_gains};
use crate::world::{
    objects::{GameObjectId, ObjectWorld},
    scene::Camera,
};

#[derive(Clone, Debug)]
enum Pcm {
    Static(&'static [f32]),
    Shared(Arc<[f32]>),
}
/// Immutable interleaved PCM asset independent of any playback instance.
#[derive(Clone, Debug)]
pub struct AudioClip {
    pcm: Pcm,
    channels: u16,
}
impl AudioClip {
    pub fn from_static(samples: &'static [f32], channels: u16) -> Result<Self, String> {
        Self::validate(samples, channels)?;
        Ok(Self {
            pcm: Pcm::Static(samples),
            channels,
        })
    }

    pub fn from_samples(samples: Vec<f32>, channels: u16) -> Result<Self, String> {
        Self::from_shared(samples.into(), channels)
    }

    pub(super) fn from_shared(samples: Arc<[f32]>, channels: u16) -> Result<Self, String> {
        Self::validate(&samples, channels)?;
        Ok(Self {
            pcm: Pcm::Shared(samples),
            channels,
        })
    }

    fn validate(samples: &[f32], channels: u16) -> Result<(), String> {
        if !(1..=2).contains(&channels)
            || samples.is_empty()
            || !samples.len().is_multiple_of(usize::from(channels))
            || samples.iter().any(|s| !s.is_finite() || s.abs() > 1.0)
        {
            return Err(
                "AudioClip requires finite mono or stereo PCM at the engine sample rate".into(),
            );
        }
        Ok(())
    }

    pub fn samples(&self) -> &[f32] {
        match &self.pcm {
            Pcm::Static(p) => p,
            Pcm::Shared(p) => p,
        }
    }

    pub const fn channels(&self) -> u16 {
        self.channels
    }

    fn frames(&self) -> usize {
        self.samples().len() / usize::from(self.channels)
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.frames() as f64 / f64::from(SAMPLE_RATE))
    }

    fn same_asset(&self, other: &Self) -> bool {
        self.channels == other.channels && std::ptr::eq(self.samples(), other.samples())
    }
}
/// Independent mixer gain categories, shared by clips and the legacy score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioBus {
    Effects,
    Ambience,
    Music,
    Ui,
}
impl AudioBus {
    const fn index(self) -> usize {
        self as usize
    }
}
#[derive(Clone, Copy, Debug)]
pub struct AudioMixer {
    master: f32,
    buses: [f32; 4],
}
impl Default for AudioMixer {
    fn default() -> Self {
        Self {
            master: 1.0,
            buses: [1.0; 4],
        }
    }
}
impl AudioMixer {
    pub fn set_master(&mut self, value: f32) {
        if value.is_finite() {
            self.master = value.clamp(0.0, 1.0);
        }
    }

    pub fn set_gain(&mut self, bus: AudioBus, value: f32) {
        if value.is_finite() {
            self.buses[bus.index()] = value.clamp(0.0, 1.0);
        }
    }

    pub fn gain(&self, bus: AudioBus) -> f32 {
        self.master * self.buses[bus.index()]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}
/// Native GameObject data component. The device manager owns playback handles;
/// no behaviour needs to open a device, allocate a mixer or track a loop cursor.
#[derive(Clone, Debug)]
pub struct AudioSource {
    clip: AudioClip,
    state: PlaybackState,
    revision: u64,
    looping: bool,
    pub volume: f32,
    /// 0 = stereo/local, 1 = positional mono pan and attenuation.
    pub spatial_blend: f32,
    pub bus: AudioBus,
}
impl AudioSource {
    pub fn new(clip: AudioClip) -> Self {
        Self {
            clip,
            state: PlaybackState::Stopped,
            revision: 0,
            looping: false,
            volume: 1.0,
            spatial_blend: 0.0,
            bus: AudioBus::Effects,
        }
    }

    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    pub fn on_bus(mut self, bus: AudioBus) -> Self {
        self.bus = bus;
        self
    }

    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    pub fn spatial(mut self, blend: f32) -> Self {
        self.spatial_blend = blend;
        self
    }

    pub fn play(mut self) -> Self {
        self.restart();
        self
    }

    pub fn restart(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.state = PlaybackState::Playing;
    }

    pub fn stop(&mut self) {
        self.state = PlaybackState::Stopped;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn pause(&mut self) {
        if self.state == PlaybackState::Playing {
            self.state = PlaybackState::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == PlaybackState::Paused {
            self.state = PlaybackState::Playing;
        }
    }

    pub fn set_clip(&mut self, clip: AudioClip) {
        self.clip = clip;
        self.revision = self.revision.wrapping_add(1);
    }

    pub const fn state(&self) -> PlaybackState {
        self.state
    }

    pub fn clip(&self) -> &AudioClip {
        &self.clip
    }
}
/// A synchronized procedural music asset. The provider is lazy, so
/// CPU-only simulations do not need to synthesize or allocate music.
#[derive(Clone, Copy)]
pub struct AudioScore {
    provider: fn() -> &'static [Vec<f32>],
    gains: [f32; 8],
}
impl AudioScore {
    pub fn new(provider: fn() -> &'static [Vec<f32>]) -> Self {
        Self {
            provider,
            gains: [0.0; 8],
        }
    }

    pub fn layers(&self) -> &'static [Vec<f32>] {
        (self.provider)()
    }

    pub fn gains(&self) -> &[f32; 8] {
        &self.gains
    }

    pub fn set_gains(&mut self, gains: [f32; 8]) {
        self.gains = gains.map(unit);
    }

    pub(super) fn asset_identity(&self) -> usize {
        self.provider as usize
    }
}

/// A listener may use the application camera (FPS) or its object's world pose.
#[derive(Clone, Copy, Debug, Default)]
pub enum AudioListener {
    #[default]
    Camera,
    Transform,
}
impl AudioListener {
    pub(super) fn resolve(world: &ObjectWorld, fallback: Camera) -> Camera {
        for (id, listener) in world.active_components::<Self>() {
            if matches!(listener, Self::Camera) {
                return fallback;
            }
            if let Some(m) = world.world_matrix(id) {
                let f = m.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
                return Camera {
                    eye: m.w_axis.truncate(),
                    yaw: (-f.x).atan2(-f.z),
                    pitch: f.y.asin(),
                    ..fallback
                };
            }
        }
        fallback
    }
}
fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
fn source_gains(
    source: &AudioSource,
    position: Vec3,
    listener: Camera,
    mixer: AudioMixer,
) -> [f32; 3] {
    let blend = unit(source.spatial_blend);
    let (l, r) = stereo_gains(AudioEvent::at(SoundId(0), position), listener);
    let gain = unit(source.volume) * mixer.gain(source.bus);
    [
        gain * (1.0 - blend + l * blend),
        gain * (1.0 - blend + r * blend),
        blend,
    ]
}
struct ClipVoice {
    clip: AudioClip,
    looping: bool,
    cursor: usize,
    targets: Arc<[AtomicU32; 3]>,
    frame: [f32; 2],
}
impl Iterator for ClipVoice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.cursor >= self.clip.frames() * 2 {
            if self.looping {
                self.cursor = 0;
            } else {
                return None;
            }
        }
        let j = self.cursor / 2;
        if self.cursor.is_multiple_of(2) {
            let p = self.clip.samples();
            let (l, r) = if self.clip.channels() == 1 {
                (p[j], p[j])
            } else {
                (p[2 * j], p[2 * j + 1])
            };
            let [gl, gr, blend] = self
                .targets
                .as_ref()
                .each_ref()
                .map(|t| f32::from_bits(t.load(Ordering::Relaxed)));
            let mono = (l + r) * 0.5;
            self.frame = [(l + (mono - l) * blend) * gl, (r + (mono - r) * blend) * gr];
        }
        let out = self.frame[self.cursor % 2];
        self.cursor += 1;
        Some(out)
    }
}
impl Source for ClipVoice {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        NonZero::new(2).expect("stereo")
    }

    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(SAMPLE_RATE).expect("sample rate")
    }

    fn total_duration(&self) -> Option<Duration> {
        (!self.looping).then(|| self.clip.duration())
    }
}
struct Voice {
    player: Player,
    clip: AudioClip,
    revision: u64,
    looping: bool,
    targets: Arc<[AtomicU32; 3]>,
}
#[derive(Default)]
pub(super) struct Voices {
    active: HashMap<GameObjectId, Voice>,
}
impl Voices {
    pub(super) fn synchronize(
        &mut self,
        world: &ObjectWorld,
        device: &Mixer,
        listener: Camera,
        mixer: AudioMixer,
    ) {
        // Stale/deactivated/destroyed objects cannot leave detached looping audio.
        self.active.retain(|id, voice| {
            let live = world.active_in_hierarchy(*id) == Some(true)
                && world
                    .get_component::<AudioSource>(*id)
                    .is_some_and(|s| s.state != PlaybackState::Stopped);
            if !live {
                voice.player.stop();
            }
            live
        });
        for (id, source) in world.active_components::<AudioSource>() {
            if source.state == PlaybackState::Stopped {
                continue;
            }
            let Some(matrix) = world.world_matrix(id) else {
                continue;
            };
            let gain = source_gains(source, matrix.w_axis.truncate(), listener, mixer);
            let replace = self.active.get(&id).is_none_or(|v| {
                v.revision != source.revision
                    || v.looping != source.looping
                    || !v.clip.same_asset(&source.clip)
            });
            if replace {
                if let Some(v) = self.active.remove(&id) {
                    v.player.stop();
                }
                let targets = Arc::new(gain.map(|x| AtomicU32::new(x.to_bits())));
                let player = Player::connect_new(device);
                if source.state == PlaybackState::Paused {
                    player.pause();
                }
                player.append(ClipVoice {
                    clip: source.clip.clone(),
                    looping: source.looping,
                    cursor: 0,
                    targets: targets.clone(),
                    frame: [0.0; 2],
                });
                self.active.insert(
                    id,
                    Voice {
                        player,
                        clip: source.clip.clone(),
                        revision: source.revision,
                        looping: source.looping,
                        targets,
                    },
                );
            }
            if let Some(voice) = self.active.get(&id) {
                for (target, value) in voice.targets.iter().zip(gain) {
                    target.store(value.to_bits(), Ordering::Relaxed);
                }
                if source.state == PlaybackState::Paused {
                    voice.player.pause();
                } else {
                    voice.player.play();
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_validation_looping_and_stereo_preservation() {
        let clip = AudioClip::from_samples(vec![0.1, 0.2, 0.3, 0.4], 2).expect("clip");
        assert!(AudioClip::from_samples(vec![0.1], 2).is_err());
        assert!(AudioClip::from_samples(vec![f32::NAN], 1).is_err());
        let targets = Arc::new([
            AtomicU32::new(1.0_f32.to_bits()),
            AtomicU32::new(1.0_f32.to_bits()),
            AtomicU32::new(0),
        ]);
        let mut voice = ClipVoice {
            clip: clip.clone(),
            looping: true,
            cursor: 0,
            targets,
            frame: [0.0; 2],
        };
        assert_eq!(
            voice.by_ref().take(6).collect::<Vec<_>>(),
            vec![0.1, 0.2, 0.3, 0.4, 0.1, 0.2]
        );
        let mut source = AudioSource::new(clip).looping(true).play();
        let revision = source.revision;
        source.pause();
        source.resume();
        assert_eq!(source.revision, revision);
        source.restart();
        assert_ne!(source.revision, revision);
        source.stop();
        assert_eq!(source.state(), PlaybackState::Stopped);
    }
    #[test]
    fn hierarchy_activity_and_bus_gains_are_component_owned() {
        let mut world = ObjectWorld::new();
        let root = world.spawn("root");
        let id = world.spawn_child(root, "source").expect("child");
        world.get_mut(id).expect("object").add_component(
            AudioSource::new(AudioClip::from_samples(vec![0.1], 1).expect("clip"))
                .on_bus(AudioBus::Ambience)
                .with_volume(0.5)
                .play(),
        );
        assert_eq!(world.active_components::<AudioSource>().count(), 1);
        let mut mixer = AudioMixer::default();
        mixer.set_master(0.8);
        mixer.set_gain(AudioBus::Ambience, 0.5);
        let camera = Camera {
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let source = world.get_component::<AudioSource>(id).expect("source");
        assert_eq!(
            source_gains(source, Vec3::ZERO, camera, mixer),
            [0.2, 0.2, 0.0]
        );
        world.set_active(root, false).expect("root");
        assert_eq!(world.active_components::<AudioSource>().count(), 0);
    }
}
