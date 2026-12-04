//! Saltline-specific sound identities and browser-derived synthesis.
//! The engine receives only numbered clips; it knows no weapon or enemy types.
pub(crate) mod music;
use engine::{
    math::Vector3,
    platform::audio::{AudioEvent as EngineEvent, SoundBank, SoundId},
};
use std::sync::OnceLock;

/// Authored source-game sound identities, independent of the generic mixer.
#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundCue {
    WeaponFire,
    WeaponTailOutdoor,
    WeaponTailIndoor,
    WeaponDry,
    ReloadStart,
    ReloadMagOut,
    ReloadMagIn,
    ReloadBolt,
    EnemyFire,
    GullFire,
    HoundFire,
    Impact,
    PlayerHurt,
    Footstep,
    FootstepMetal,
    RelayCut,
    Extraction,
    /// Additional authored shot timbres; existing IDs remain stable.
    WeaponFireB,
    WeaponFireC,
    WeaponFireD,
    ImpactMetal,
    ImpactConcrete,
    ImpactEnemy,
    Whiz,
    Ricochet,
    TelegraphGull,
    TelegraphHound,
    GullDeath,
    HoundDeath,
    EnemyAlertGull,
    EnemyAlertHound,
    HoundStep,
    PlayerDeath,
    ShellBounce,
    ImpactWood,
    ImpactGlass,
    ImpactWater,
}

impl SoundCue {
    pub const ALL: [Self; 37] = [
        Self::WeaponFire,
        Self::WeaponTailOutdoor,
        Self::WeaponTailIndoor,
        Self::WeaponDry,
        Self::ReloadStart,
        Self::ReloadMagOut,
        Self::ReloadMagIn,
        Self::ReloadBolt,
        Self::EnemyFire,
        Self::GullFire,
        Self::HoundFire,
        Self::Impact,
        Self::PlayerHurt,
        Self::Footstep,
        Self::FootstepMetal,
        Self::RelayCut,
        Self::Extraction,
        Self::WeaponFireB,
        Self::WeaponFireC,
        Self::WeaponFireD,
        Self::ImpactMetal,
        Self::ImpactConcrete,
        Self::ImpactEnemy,
        Self::Whiz,
        Self::Ricochet,
        Self::TelegraphGull,
        Self::TelegraphHound,
        Self::GullDeath,
        Self::HoundDeath,
        Self::EnemyAlertGull,
        Self::EnemyAlertHound,
        Self::HoundStep,
        Self::PlayerDeath,
        Self::ShellBounce,
        Self::ImpactWood,
        Self::ImpactGlass,
        Self::ImpactWater,
    ];
    pub const fn id(self) -> SoundId {
        SoundId(self as u16)
    }
}
pub fn bank() -> &'static SoundBank {
    static BANK: OnceLock<SoundBank> = OnceLock::new();
    BANK.get_or_init(|| SoundBank::new(SoundCue::ALL.into_iter().map(synthesize).collect()))
}
#[derive(Clone, Copy, Debug)]
pub struct AudioEvent {
    pub cue: SoundCue,
    pub position: Option<Vector3>,
    pub gain: f32,
}
impl AudioEvent {
    pub const fn at(cue: SoundCue, position: Vector3) -> Self {
        Self {
            cue,
            position: Some(position),
            gain: 1.0,
        }
    }
    pub const fn local(cue: SoundCue) -> Self {
        Self {
            cue,
            position: None,
            gain: 1.0,
        }
    }
}
impl From<AudioEvent> for EngineEvent {
    fn from(event: AudioEvent) -> Self {
        Self {
            cue: event.cue.id(),
            position: event.position,
            gain: event.gain,
        }
    }
}
const SAMPLE_RATE: u32 = 44_100;

/// Deterministic zero-asset sounds shaped by the original browser's procedural cue categories.
/// Generated per event; duration and spectral mix are bounded for the low-spec profile.
fn synthesize(cue: SoundCue) -> Vec<f32> {
    let (duration, start_hz, end_hz, noise, amplitude, decay) = match cue {
        SoundCue::WeaponFire => return synthesize_pac9_shot(0),
        SoundCue::WeaponFireB => return synthesize_pac9_shot(1),
        SoundCue::WeaponFireC => return synthesize_pac9_shot(2),
        SoundCue::WeaponFireD => return synthesize_pac9_shot(3),
        SoundCue::ImpactMetal => return synthesize_impact_metal(),
        SoundCue::ImpactConcrete => return synthesize_impact_concrete(),
        SoundCue::ImpactEnemy => return synthesize_impact_enemy(),
        SoundCue::Whiz => return synthesize_whiz(),
        SoundCue::Ricochet => return synthesize_ricochet(),
        SoundCue::TelegraphGull => return synthesize_telegraph(false),
        SoundCue::TelegraphHound => return synthesize_telegraph(true),
        SoundCue::GullDeath => return synthesize_gull_death(),
        SoundCue::HoundDeath => return synthesize_hound_death(),
        SoundCue::EnemyAlertGull => return synthesize_enemy_alert(false),
        SoundCue::EnemyAlertHound => return synthesize_enemy_alert(true),
        SoundCue::HoundStep => return synthesize_hound_step(),
        SoundCue::PlayerDeath => return synthesize_player_death(),
        SoundCue::ShellBounce => return synthesize_shell_bounce(),
        SoundCue::WeaponTailOutdoor => return synthesize_pac9_tail(false),
        SoundCue::WeaponTailIndoor => return synthesize_pac9_tail(true),
        SoundCue::WeaponDry => (0.062, 1180.0, 340.0, 0.24, 0.20, 46.0),
        SoundCue::ReloadStart => (0.080, 270.0, 110.0, 0.37, 0.12, 28.0),
        SoundCue::ReloadMagOut => (0.13, 430.0, 112.0, 0.58, 0.32, 20.0),
        SoundCue::ReloadMagIn => (0.13, 670.0, 180.0, 0.35, 0.36, 26.0),
        SoundCue::ReloadBolt => (0.19, 830.0, 140.0, 0.64, 0.43, 19.0),
        SoundCue::EnemyFire => (0.15, 240.0, 94.0, 0.48, 0.34, 22.0),
        SoundCue::GullFire => return synthesize_gull_fire(),
        SoundCue::HoundFire => return synthesize_hound_fire(),
        SoundCue::Impact => (0.12, 110.0, 45.0, 0.83, 0.33, 30.0),
        SoundCue::ImpactWood => (0.11, 630.0, 160.0, 0.56, 0.48, 51.0),
        SoundCue::ImpactGlass => (0.17, 4600.0, 3120.0, 0.67, 0.38, 24.0),
        SoundCue::ImpactWater => (0.18, 390.0, 920.0, 0.77, 0.38, 22.0),
        SoundCue::PlayerHurt => (0.32, 185.0, 63.0, 0.35, 0.25, 10.0),
        SoundCue::Footstep => return synthesize_footstep(false),
        SoundCue::FootstepMetal => return synthesize_footstep(true),
        SoundCue::RelayCut => (0.55, 520.0, 960.0, 0.13, 0.25, 5.8),
        SoundCue::Extraction => (1.0, 360.0, 600.0, 0.10, 0.24, 2.7),
    };
    let sample_count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut result = Vec::with_capacity(sample_count);
    let mut rng = 0x9e37_79b9_u32 ^ ((cue as u32 + 1) * 137);
    let mut phase = 0.0_f32;
    for i in 0..sample_count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / duration;
        let frequency = start_hz + (end_hz - start_hz) * progress;
        phase += std::f32::consts::TAU * frequency / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let envelope = (1.0 - (-t * 500.0).exp()) * (-decay * t).exp();
        let tone = phase.sin() * (1.0 - noise);
        let sample = (tone + white * noise) * envelope * amplitude;
        result.push(sample.clamp(-1.0, 1.0));
    }
    result
}

/// Source-shaped KR rifle shot: six separately enveloped filtered noise/body
/// layers and two delayed multi-part bolt transients. Four deterministic
/// variants preserve the source's pitch/timbre cycle without audio assets.
fn synthesize_pac9_shot(variant: usize) -> Vec<f32> {
    let pitch = [1.0_f32, 0.955, 1.045, 0.985][variant % 4];
    let color = [1.0_f32, 1.12, 0.90, 1.05][variant % 4];
    let rate = SAMPLE_RATE as f32;
    let count = (rate * 0.32) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut rng = 0x78d1_32a9_u32 ^ (variant as u32).wrapping_mul(0x9e37_79b9);
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / rate).exp();
    let mut hp2600 = 0.0_f32;
    let mut lp1200 = 0.0_f32;
    let mut lp8000 = 0.0_f32;
    let mut lp300 = 0.0_f32;
    let mut lp2500 = 0.0_f32;
    let mut lp450 = 0.0_f32;
    let mut lp1150 = 0.0_f32;
    let mut lp4800 = 0.0_f32;
    let mut phase = 0.0_f32;
    let trigger = 0.035 + (variant as f32 - 1.5) * 0.0015;
    for index in 0..count {
        let t = index as f32 / rate;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        hp2600 += (white - hp2600) * alpha(2600.0 * color);
        lp1200 += (white - lp1200) * alpha(1200.0);
        lp8000 += (white - lp8000) * alpha(8000.0);
        lp300 += (white - lp300) * alpha(300.0 * pitch);
        lp2500 += (white - lp2500) * alpha(2500.0 * pitch * color);
        lp450 += (white - lp450) * alpha(450.0 * pitch);
        lp1150 += (white - lp1150) * alpha(1150.0 * pitch);
        lp4800 += (white - lp4800) * alpha(4800.0);
        let blast = (white - hp2600) * pulse(t, 0.0, 0.012, 0.0011) * 2.6
            + (lp8000 - lp1200) * pulse(t, 0.0002, 0.020, 0.003) * 1.2;
        let sweep = (1.0 - t / 0.11).clamp(0.0, 1.0);
        phase += std::f32::consts::TAU * (45.0 + 115.0 * sweep) * pitch / rate;
        let body = phase.sin() * pulse(t, 0.0, 0.11, 0.003) * 0.62;
        let grit = (lp2500 - lp300) * pulse(t, 0.0, 0.22, 0.0012) * 1.5
            + (lp1150 - lp450) * pulse(t, 0.0, 0.09, 0.001) * 0.9
            + (white - lp4800) * pulse(t, 0.001, 0.16, 0.04) * 0.34;
        let mechanical = [
            (trigger, 2150.0 * pitch, 0.007, 0.26),
            (trigger, 3420.0 * pitch, 0.006, 0.18),
            (trigger + 0.027, 1780.0 * pitch, 0.008, 0.17),
            (trigger + 0.027, 2890.0 * pitch, 0.006, 0.10),
            (trigger + 0.03, 712.0 * pitch, 0.05, 0.035),
        ]
        .into_iter()
        .map(|(start, hz, decay, gain)| {
            let local = t - start;
            if local < 0.0 {
                0.0
            } else {
                (local * std::f32::consts::TAU * hz).sin() * (-local / decay).exp() * gain
            }
        })
        .sum::<f32>();
        let bolt_noise = (lp8000 - lp1200) * pulse(t, trigger, 0.012, 0.002) * 0.3
            + (lp1150 - lp450) * pulse(t, trigger + 0.027, 0.01, 0.002) * 0.16;
        samples.push(
            ((blast + body + grit + mechanical + bolt_noise) * 0.6)
                .tanh()
                .clamp(-0.97, 0.97),
        );
    }
    samples
}

/// Fast bounded attack-and-decay envelope with explicitly terminated source
/// transients, preventing a continuous broadband hiss after the muzzle snap.
fn pulse(time: f32, begin: f32, duration: f32, attack: f32) -> f32 {
    let local = time - begin;
    if !(0.0..duration).contains(&local) {
        return 0.0;
    }
    (local / attack).clamp(0.0, 1.0) * (1.0 - local / duration).powi(2)
}

/// The browser has two distinct acoustic tails: a 1.55s outdoor echo and a
/// longer 2.30s indoor low-mid resonant body. Both run only on source-shaped
/// >=.28s tail events, so a 720RPM burst does not start 12 tails per second.
fn synthesize_pac9_tail(indoors: bool) -> Vec<f32> {
    let duration = if indoors { 2.30 } else { 1.55 };
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = if indoors {
        0xa7c1_729b_u32
    } else {
        0xd11a_15ed_u32
    };
    let mut low_pass = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_pass += (white - low_pass) * if indoors { 0.032 } else { 0.085 };
        let onset = (t * 125.0).clamp(0.0, 1.0);
        let rumble = low_pass
            * (-(if indoors { 1.95 } else { 3.1 }) * t).exp()
            * (if indoors { 0.46 } else { 0.37 });
        let mut taps = 0.0;
        for (offset, gain) in [
            (0.058, 0.34),
            (0.097, 0.28),
            (0.139, 0.22),
            (0.176, 0.15),
            (0.262, 0.09),
        ] {
            let local: f32 = t - offset;
            if local >= 0.0 {
                taps += white * (-local * 28.0).exp() * gain;
            }
        }
        let resonances = if indoors {
            [54.0_f32, 81.0, 117.0, 163.0, 228.0]
                .into_iter()
                .enumerate()
                .map(|(i, hz)| {
                    (std::f32::consts::TAU * hz * t).sin()
                        * (-(2.0 + i as f32 * 0.55) * t).exp()
                        * (0.11 / (1.0 + i as f32 * 0.22))
                })
                .sum::<f32>()
        } else {
            0.0
        };
        out.push(((rumble + taps + resonances) * onset).clamp(-0.85, 0.85));
    }
    out
}

/// Browser Gull E8 is a compact .30-second, bright saw/pulse
/// from roughly 1000Hz to 380Hz, plus a rapid snap and sensor chirp.
fn synthesize_gull_fire() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.30) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x9a71_0a15_u32;
    let mut phase = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let hz = 380.0 + 620.0 * (-t / 0.018).exp();
        phase += std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
        let saw = (phase / std::f32::consts::TAU).fract() * 2.0 - 1.0;
        let pulse = (phase * 2.02).sin().signum();
        let bright = noise * (-t * 240.0).exp() * 0.28;
        let body = (saw + pulse * 0.5) * (-t / 0.024).exp() * 0.48;
        let high = (std::f32::consts::TAU * 2400.0 * t).sin() * (-t * 45.0).exp() * 0.11;
        out.push((bright + body + high).clamp(-0.85, 0.85));
    }
    out
}

/// Browser Hound S8 is a heavier .48-second mechanical gun shot:
/// 112->37Hz low body, broad noise and delayed metal around 55ms.
fn synthesize_hound_fire() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.48) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x6f13_95ab_u32;
    let mut phase = 0.0_f32;
    let mut noise_low = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        noise_low += (noise - noise_low) * 0.07;
        phase += std::f32::consts::TAU * (37.0 + 75.0 * (1.0 - t / 0.30).clamp(0.0, 1.0))
            / SAMPLE_RATE as f32;
        let body = phase.sin() * (-t * 10.0).exp() * 0.35;
        let snap = noise * (-t * 150.0).exp() * 0.25;
        let bass = noise_low * (-t * 12.0).exp() * 0.42;
        let bolt_t: f32 = t - 0.055;
        let click = if bolt_t >= 0.0 {
            (std::f32::consts::TAU * 985.0 * bolt_t).sin() * (-bolt_t * 48.0).exp() * 0.09
        } else {
            0.0
        };
        out.push((body + snap + bass + click).clamp(-0.95, 0.95));
    }
    out
}

/// The browser uses r8 (.30s concrete) and l8 (.38s metal) rather than
/// one generic footfall. Sound colors are deterministic resyntheses, not samples.
fn synthesize_footstep(metal: bool) -> Vec<f32> {
    let duration = if metal { 0.38 } else { 0.30 };
    let count = (SAMPLE_RATE as f32 * duration) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = if metal {
        0xd7ac_2105_u32
    } else {
        0x51e3_2ba7_u32
    };
    let mut phase = 0.0_f32;
    let mut filtered_noise = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        filtered_noise += (white - filtered_noise) * if metal { 0.16 } else { 0.08 };
        let sweep = (1.0 - t / 0.06).clamp(0.0, 1.0);
        phase += std::f32::consts::TAU
            * if metal {
                62.0 + 58.0 * sweep
            } else {
                58.0 + 54.0 * sweep
            }
            / SAMPLE_RATE as f32;
        let thud = phase.sin() * (-t * 37.0).exp() * 0.31;
        let grit = filtered_noise * (-t * 33.0).exp() * 0.24;
        let snap = white * (-t * 150.0).exp() * 0.14;
        let resonance = if metal {
            [
                (178.0, 0.09),
                (412.0, 0.075),
                (733.0, 0.060),
                (1214.0, 0.045),
                (1958.0, 0.030),
                (3130.0, 0.016),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (hz, gain))| {
                (std::f32::consts::TAU * hz * t).sin() * (-(22.0 + i as f32 * 4.0) * t).exp() * gain
            })
            .sum::<f32>()
        } else {
            white * (-t * 55.0).exp() * 0.045
        };
        out.push((thud + grit + snap + resonance).clamp(-0.85, 0.85));
    }
    out
}

/// Browser d8(): half-second metallic contact with a bright crack and a
/// short inharmonic resonance stack. The deterministic seed selects the
/// reference's middle pitch variant while preserving the authored peak.
fn synthesize_impact_metal() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.50) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x6d31_2f87_u32;
    let mut hp_state = 0.0_f32;
    let mut lp_state = 0.0_f32;
    let ratios = [1.0_f32, 1.58, 2.24, 2.92, 3.71, 4.93, 6.31, 8.1];
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        hp_state += (white - hp_state) * alpha(1_500.0);
        lp_state += (white - lp_state) * alpha(1_800.0);
        let attack = 1.0 - (-t / 0.0018).exp();
        let crack = (white - hp_state) * (-t * 42.0).exp() * attack * 0.95;
        let body = lp_state * (-t * 14.0).exp() * 0.38;
        let ring = ratios
            .iter()
            .enumerate()
            .map(|(harmonic, ratio)| {
                let index = harmonic as f32;
                let frequency = 880.0 * ratio;
                let gain = 0.13 / (1.0 + index * 0.55);
                let decay = 2.0 + index * 0.5;
                (std::f32::consts::TAU * frequency * t).sin() * (-t * decay).exp() * gain
            })
            .sum::<f32>()
            * attack;
        out.push((crack + body + ring).tanh());
    }
    normalize_peak(&mut out, 0.70);
    out
}

/// Browser p8(): a 360ms concrete impact, led by a low thud and a short
/// filtered aggregate crack rather than the old generic 120ms bass click.
fn synthesize_impact_concrete() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.36) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x1b72_9a45_u32;
    let mut low_950 = 0.0_f32;
    let mut low_1k8 = 0.0_f32;
    let mut low_3k5 = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    let mut phase = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_950 += (white - low_950) * alpha(950.0);
        low_1k8 += (white - low_1k8) * alpha(1_800.0);
        low_3k5 += (white - low_3k5) * alpha(3_500.0);
        let sweep = (1.0 - t / 0.05).clamp(0.0, 1.0);
        phase += std::f32::consts::TAU * (70.0 + 80.0 * sweep) / SAMPLE_RATE as f32;
        let thud = phase.sin() * (-t * 38.0).exp() * 0.52;
        let body = low_950 * (-t * 15.0).exp() * 0.66;
        let crack = (white - low_1k8) * (-t * 90.0).exp() * (1.0 - (-t / 0.0015).exp()) * 0.34;
        let aggregate = (low_3k5 - low_1k8) * (-t * 24.0).exp() * 0.22;
        out.push((thud + body + crack + aggregate).tanh());
    }
    normalize_peak(&mut out, 0.70);
    out
}

/// Browser v8(): 300ms enemy-body impact with a high crack, low-mid thump,
/// and a gated short mechanical flutter. Kept separate from concrete/metal.
fn synthesize_impact_enemy() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.30) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x3e91_c6b7_u32;
    let mut low_320 = 0.0_f32;
    let mut low_2k4 = 0.0_f32;
    let mut low_5k = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_320 += (white - low_320) * alpha(320.0);
        low_2k4 += (white - low_2k4) * alpha(2_400.0);
        low_5k += (white - low_5k) * alpha(5_000.0);
        let crack = (white - low_5k) * (-t * 65.0).exp() * 0.58;
        let flutter = (if (std::f32::consts::TAU * 118.0 * t).sin() > 0.2 {
            1.0
        } else {
            0.1
        }) * (-t / 0.02).exp();
        let body = low_320 * (-t * 20.0).exp() * 0.44;
        let band = (low_2k4 - low_320) * (-t * 38.0).exp() * 0.18;
        let partials = [
            (2_920.0, 0.022, 1.0),
            (4_730.0, 0.018, 0.8),
            (7_310.0, 0.012, 0.6),
            (1_180.0, 0.030, 0.5),
        ]
        .into_iter()
        .map(|(hz, decay, gain)| {
            (std::f32::consts::TAU * hz * t).sin() * (-t / decay).exp() * gain * 0.08
        })
        .sum::<f32>();
        out.push((crack + body + band + flutter * white * 0.22 + partials).tanh());
    }
    normalize_peak(&mut out, 0.75);
    out
}

/// Browser b8(): a short 300ms bullet pass with a narrow Doppler-like
/// whistle riding a filtered broadband rush. World-positioned by the bolt.
fn synthesize_whiz() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.30) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x45a1_0e73_u32;
    let mut low_1k3 = 0.0_f32;
    let mut low_5k2 = 0.0_f32;
    let mut phase = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_1k3 += (white - low_1k3) * alpha(1_300.0);
        low_5k2 += (white - low_5k2) * alpha(5_200.0);
        let progress = (t / 0.28).clamp(0.0, 1.0);
        let whistle_hz = 5_200.0 - 3_900.0 * progress;
        phase += std::f32::consts::TAU * whistle_hz / SAMPLE_RATE as f32;
        let envelope = (1.0 - (-t / 0.004).exp()) * (-t * 12.0).exp();
        let rush = (low_5k2 - low_1k3) * envelope * 0.38;
        let whistle = (phase.sin() + 0.22 * (phase * 1.47).sin()) * envelope * 0.13;
        let snap = (white - low_5k2) * (-t * 80.0).exp() * 0.20;
        out.push((rush + whistle + snap).tanh());
    }
    normalize_peak(&mut out, 0.50);
    out
}

/// Browser y8(): a 750ms rising metallic ricochet chirp with a short
/// inharmonic tail. Kept separate from the material's initial impact.
fn synthesize_ricochet() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.75) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x9c71_3a25_u32;
    let mut low_3k = 0.0_f32;
    let mut phase = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_3k += (white - low_3k) * alpha(3_000.0);
        let progress = (t / 0.75).clamp(0.0, 1.0);
        let frequency =
            820.0 + 2_480.0 * (1.0 - (-progress * 3.1).exp()) / (1.0 - (-3.1_f32).exp());
        phase += std::f32::consts::TAU * frequency / SAMPLE_RATE as f32;
        let envelope = (1.0 - (-t / 0.004).exp()) * (-t * 4.8).exp();
        let chirp = (phase.sin() + 0.3 * (phase * 2.0).sin()) * envelope * 0.42;
        let metallic = (white - low_3k) * (-t * 13.0).exp() * 0.20;
        let ring = (std::f32::consts::TAU * 5_200.0 * t).sin() * (-t * 9.0).exp() * 0.08;
        out.push((chirp + metallic + ring).tanh());
    }
    normalize_peak(&mut out, 0.40);
    out
}

/// Browser P8(): 600ms attack telegraph; the Gull gets a high rising
/// warning while the Hound uses the lower, heavier sweep.
fn synthesize_telegraph(hound: bool) -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.60) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let (start, end, peak) = if hound {
        (170.0_f32, 550.0_f32, 0.42_f32)
    } else {
        (620.0_f32, 2_520.0_f32, 0.42_f32)
    };
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        let ramp = (t / 0.55).clamp(0.0, 1.0);
        let tail = if t <= 0.55 {
            1.0
        } else {
            (-((t - 0.55) / 0.008)).exp()
        };
        let envelope = ramp.powf(1.4) * tail;
        let frequency = start + (end - start) * ramp * ramp;
        phase += std::f32::consts::TAU * frequency / SAMPLE_RATE as f32;
        let pulse = (phase.sin() + 0.35 * (phase * 2.0).sin()) * envelope;
        let overtone = (std::f32::consts::TAU * (frequency * 1.414) * t).sin() * envelope * 0.18;
        let tick = if (index / (SAMPLE_RATE as usize / 12)).is_multiple_of(2) {
            1.0
        } else {
            0.72
        };
        out.push((pulse * tick * 0.65 + overtone).tanh());
    }
    normalize_peak(&mut out, peak);
    out
}

/// Browser A8(): 1.5s Gull fall, with the source's four-note descending
/// electronic chord and a delayed low mechanical collapse at 720ms.
fn synthesize_gull_death() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 1.50) as usize;
    let mut out = Vec::with_capacity(count);
    let notes = [184.0_f32, 207.0, 233.0, 258.0];
    let mut phases = [0.0_f32; 4];
    let mut rng = 0x71a3_4c29_u32;
    let mut low_3k2 = 0.0_f32;
    let alpha = 1.0 - (-std::f32::consts::TAU * 3_200.0 / SAMPLE_RATE as f32).exp();
    let mut collapse_phase = 0.0_f32;
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_3k2 += (white - low_3k2) * alpha;
        let modulation = 1.0 + 0.06 * (std::f32::consts::TAU * (9.0 - 5.0 * t) * t).sin();
        let mut chord = 0.0;
        for (phase, hz) in phases.iter_mut().zip(notes) {
            *phase += std::f32::consts::TAU * hz * modulation / SAMPLE_RATE as f32;
            let angle = *phase;
            chord += angle.sin() + 0.5 * (angle * 2.0).sin() + 0.3 * (angle * 3.0).sin();
        }
        let chord_envelope = (-t / 0.55).exp() * (1.0 - (-t / 0.01).exp());
        let collapse_t = t - 0.72;
        let collapse = if collapse_t >= 0.0 {
            collapse_phase += std::f32::consts::TAU
                * (130.0 - 75.0 * (collapse_t / 0.45).clamp(0.0, 1.0))
                / SAMPLE_RATE as f32;
            (collapse_phase.sin() * 0.30
                + (white - low_3k2) * 0.18
                + (std::f32::consts::TAU * 705.0 * collapse_t).sin() * 0.08)
                * (-collapse_t * 7.0).exp()
        } else {
            0.0
        };
        out.push((chord * 0.045 * chord_envelope + collapse).tanh());
    }
    normalize_peak(&mut out, 0.85);
    out
}

/// Browser R8(): 1.9s Hound wreck collapse, with a 1.3s low pitch
/// descent followed by five irregular, resonant metal impacts.
fn synthesize_hound_death() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 1.90) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng = 0x2f85_91c3_u32;
    let mut low_1k1 = 0.0_f32;
    let alpha = 1.0 - (-std::f32::consts::TAU * 1_100.0 / SAMPLE_RATE as f32).exp();
    let impacts = [
        (0.62, 1.0),
        (0.84, 0.75),
        (0.98, 0.50),
        (1.17, 0.42),
        (1.33, 0.22),
    ];
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_1k1 += (white - low_1k1) * alpha;
        let progress = (t / 1.30).clamp(0.0, 1.0);
        let frequency = 142.0 - 112.0 * progress.powf(1.6);
        phase += std::f32::consts::TAU * frequency / SAMPLE_RATE as f32;
        let fall = (1.0 - progress).powf(0.7) * (1.0 - (-t / 0.02).exp());
        let sweep = (phase.sin() + 0.25 * (phase * 2.0).sin()) * fall * 0.38;
        let body = low_1k1 * (-t * 3.0).exp() * 0.18;
        let mut clanks = 0.0;
        for (offset, gain) in impacts {
            let local = t - offset;
            if local >= 0.0 {
                let decay = (-local * 22.0).exp();
                clanks += (white * 0.28
                    + (std::f32::consts::TAU * (388.0 * gain) * local).sin() * 0.22
                    + (std::f32::consts::TAU * (861.0 * gain) * local).sin() * 0.12)
                    * decay
                    * gain;
            }
        }
        out.push((sweep + body + clanks).tanh());
    }
    normalize_peak(&mut out, 0.90);
    out
}

/// Browser C8(): two-part alarm chirp, with a lower third note for Hounds.
fn synthesize_enemy_alert(hound: bool) -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.52) as usize;
    let mut out = vec![0.0_f32; count];
    let base = if hound { 622.0_f32 } else { 1_320.0_f32 };
    let segments: &[(f32, f32, f32, f32)] = if hound {
        &[
            (0.0, 0.09, 1.0, 1.0),
            (0.12, 0.17, std::f32::consts::SQRT_2, 0.85),
            (0.30, 0.20, 0.5, 0.62),
        ]
    } else {
        &[
            (0.0, 0.09, 1.0, 1.0),
            (0.12, 0.17, std::f32::consts::SQRT_2, 0.85),
        ]
    };
    for &(start, duration, ratio, gain) in segments {
        let first = (start * SAMPLE_RATE as f32) as usize;
        let length = (duration * SAMPLE_RATE as f32) as usize;
        let frequency = base * ratio;
        let mut phase = 0.0_f32;
        for local in 0..length {
            let index = first + local;
            if index >= out.len() {
                break;
            }
            let t = local as f32 / SAMPLE_RATE as f32;
            let progress = local as f32 / length as f32;
            phase +=
                std::f32::consts::TAU * frequency * (1.0 - 0.05 * progress) / SAMPLE_RATE as f32;
            let envelope = (local as f32 / (0.004 * SAMPLE_RATE as f32)).clamp(0.0, 1.0)
                * (1.0 - progress).powf(0.7);
            let tone = (phase.sin() + 0.18 * (phase * 2.0).sin()) * envelope * gain;
            let modulation = 1.0 + 0.025 * (std::f32::consts::TAU * 71.0 * t).sin();
            out[index] += tone * modulation;
        }
    }
    normalize_peak(&mut out, 0.50);
    out
}

/// Browser T8(): 420ms Hound footfall with a short metallic toe click,
/// a low 84-to-41Hz body and the source's compact upper mechanical modes.
fn synthesize_hound_step() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.42) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x2b61_7c95_u32;
    let mut low_360 = 0.0_f32;
    let mut low_2k6 = 0.0_f32;
    let mut phase = 0.0_f32;
    let mut click_phase = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_360 += (white - low_360) * alpha(360.0);
        low_2k6 += (white - low_2k6) * alpha(2_600.0);
        let click = if t < 0.035 {
            click_phase +=
                std::f32::consts::TAU * (920.0 - 310.0 * (t / 0.035)) / SAMPLE_RATE as f32;
            click_phase.sin() * (1.0 - t / 0.035).powf(1.4) * 0.09
        } else {
            0.0
        };
        let progress = (t / 0.39).clamp(0.0, 1.0);
        phase += std::f32::consts::TAU * (84.0 - 43.0 * progress) / SAMPLE_RATE as f32;
        let envelope = (1.0 - (-t / 0.006).exp()) * (-t * 6.5).exp();
        let body = phase.sin() * envelope * 0.42;
        let low = low_360 * envelope * 0.62;
        let band = (low_2k6 - low_360) * (-t * 15.0).exp() * 0.18;
        let modes = [
            (522.0, 0.026, 1.0),
            (1_133.0, 0.020, 0.7),
            (1_871.0, 0.014, 0.5),
            (3_040.0, 0.008, 0.3),
        ]
        .into_iter()
        .map(|(hz, decay, gain)| {
            (std::f32::consts::TAU * hz * t).sin() * (-t / decay).exp() * gain * 0.055
        })
        .sum::<f32>();
        let grit = (white - low_2k6) * (-t * 35.0).exp() * 0.10;
        out.push((click + body + low + band + modes + grit).tanh());
    }
    normalize_peak(&mut out, 0.70);
    out
}

/// Browser K8(): 3.8s player-death music cue, with three descending
/// pulse harmonics and a low resonant collapse. The engine's current event
/// API routes unpositioned cues to its dry/local bus; exact music-bus routing
/// remains a generic mixer limitation.
fn synthesize_player_death() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 3.80) as usize;
    let mut out = Vec::with_capacity(count);
    let notes = [73.42_f32, 110.0, 146.83];
    let mut phases = [0.0_f32; 3];
    let mut low_phase = 0.0_f32;
    let mut low_pass = 0.0_f32;
    let alpha = 1.0 - (-std::f32::consts::TAU * 1_500.0 / SAMPLE_RATE as f32).exp();
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        let progress = (t / 3.80).clamp(0.0, 1.0);
        let pitch = 2.0_f32.powf(-1.1 * progress.powf(0.7));
        let envelope = (1.0 - progress).powf(1.3) * (1.0 - (-t / 0.01).exp());
        let mut chord = 0.0;
        for (index, (phase, note)) in phases.iter_mut().zip(notes).enumerate() {
            *phase += note * pitch / SAMPLE_RATE as f32;
            *phase -= phase.floor();
            let saw = 2.0 * *phase - 1.0;
            chord += saw * [1.0_f32, 0.6, 0.4][index];
        }
        low_phase += (82.0 * pitch) / SAMPLE_RATE as f32;
        low_phase -= low_phase.floor();
        let low = (std::f32::consts::TAU * low_phase).sin() * 0.24;
        let raw = (chord * 0.14 + low) * envelope;
        low_pass += (raw - low_pass) * alpha;
        out.push(low_pass.tanh());
    }
    normalize_peak(&mut out, 0.75);
    out
}

/// Browser o8(): 550ms spent-metal casing bounce with a bright first
/// tick and two smaller, increasingly dull contacts.
fn synthesize_shell_bounce() -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * 0.55) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng = 0x4d2a_81c7_u32;
    let mut low_950 = 0.0_f32;
    let mut low_2k1 = 0.0_f32;
    let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    let contacts = [(0.0_f32, 1.0_f32), (0.12, 0.55), (0.26, 0.28)];
    for index in 0..count {
        let t = index as f32 / SAMPLE_RATE as f32;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let white = rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        low_950 += (white - low_950) * alpha(950.0);
        low_2k1 += (white - low_2k1) * alpha(2_100.0);
        let mut ticks = 0.0;
        for (offset, gain) in contacts {
            let local = t - offset;
            if local >= 0.0 {
                let decay = (-local * (20.0 + (1.0 - gain) * 18.0)).exp();
                let modes = (std::f32::consts::TAU * (520.0 + gain * 440.0) * local).sin() * 0.45
                    + (std::f32::consts::TAU * (1_410.0 + gain * 1_100.0) * local).sin() * 0.25;
                let crack = (white - low_2k1) * (-local * 75.0).exp() * 0.55;
                ticks += (modes + crack) * decay * gain;
            }
        }
        let body = low_950 * (-t * 13.0).exp() * 0.12;
        out.push((ticks * 0.22 + body).tanh());
    }
    normalize_peak(&mut out, 0.30);
    out
}

fn normalize_peak(samples: &mut [f32], peak: f32) {
    let current = samples
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0_f32, f32::max);
    if current > f32::EPSILON {
        let scale = peak / current;
        for sample in samples {
            *sample *= scale;
        }
    }
}

#[cfg(test)]
mod sound_tests {
    use super::*;
    #[test]
    fn all_authored_game_cues_have_finite_stable_clips_and_sound_ids() {
        let bank = bank();
        for (index, cue) in SoundCue::ALL.into_iter().enumerate() {
            let pcm = bank.samples(cue.id()).expect("game sound registered");
            assert!(pcm.len() > 2000 && pcm.len() <= 180000);
            assert!(pcm.iter().any(|value| value.abs() > 0.001));
            assert!(
                pcm.iter()
                    .all(|value| value.is_finite() && value.abs() <= 1.0)
            );
            assert_eq!(index as u16, cue.id().0);
            assert_eq!(synthesize(cue), pcm);
        }
        assert!(bank.samples(SoundId(500)).is_none());
    }
    #[test]
    #[ignore = "manual audible review of four authored PAC-9 shot variants"]
    fn pac9_four_shot_wav_manual_export() {
        use std::{fs, path::Path};
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("target/engine");
        fs::create_dir_all(&directory).expect("capture directory");
        for (index, cue) in [
            SoundCue::WeaponFire,
            SoundCue::WeaponFireB,
            SoundCue::WeaponFireC,
            SoundCue::WeaponFireD,
        ]
        .into_iter()
        .enumerate()
        {
            let samples = bank().samples(cue.id()).expect("PAC-9 variant PCM");
            let data_bytes = (samples.len() * 2) as u32;
            let mut wav = Vec::with_capacity(44 + data_bytes as usize);
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16_u32.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
            wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
            wav.extend_from_slice(&2_u16.to_le_bytes());
            wav.extend_from_slice(&16_u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&data_bytes.to_le_bytes());
            for &sample in samples {
                wav.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
            }
            fs::write(
                directory.join(format!("saltline-pac9-kr-{}.wav", index + 1)),
                wav,
            )
            .expect("export source-shaped shot variant");
        }
    }

    #[test]
    #[ignore = "manual audible review of source-shaped surface impact cues"]
    fn surface_impact_wav_manual_export() {
        use std::{fs, path::Path};
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("target/engine");
        fs::create_dir_all(&directory).expect("capture directory");
        for (name, cue) in [
            ("metal", SoundCue::ImpactMetal),
            ("concrete", SoundCue::ImpactConcrete),
            ("enemy", SoundCue::ImpactEnemy),
        ] {
            let samples = bank().samples(cue.id()).expect("impact clip");
            let data_bytes = (samples.len() * 2) as u32;
            let mut wav = Vec::with_capacity(44 + data_bytes as usize);
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16_u32.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
            wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
            wav.extend_from_slice(&2_u16.to_le_bytes());
            wav.extend_from_slice(&16_u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&data_bytes.to_le_bytes());
            for &sample in samples {
                wav.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
            }
            fs::write(directory.join(format!("saltline-impact-{name}.wav")), wav)
                .expect("export source-shaped impact");
        }
    }

    #[test]
    fn browser_kr_shot_has_four_distinct_finite_timbres_and_short_six_layer_envelopes() {
        let ids = [
            SoundCue::WeaponFire,
            SoundCue::WeaponFireB,
            SoundCue::WeaponFireC,
            SoundCue::WeaponFireD,
        ];
        let clips: Vec<_> = ids
            .into_iter()
            .map(|cue| bank().samples(cue.id()).expect("shot clip"))
            .collect();
        for clip in &clips {
            assert_eq!(clip.len(), (44_100.0_f32 * 0.32) as usize);
            assert!(clip.iter().all(|v| v.is_finite() && v.abs() <= 0.97));
            let snap: f32 = clip
                .iter()
                .take((0.012_f32 * 44_100.0) as usize)
                .map(|v| v * v)
                .sum();
            let late: f32 = clip
                .iter()
                .skip((0.24_f32 * 44_100.0) as usize)
                .map(|v| v * v)
                .sum();
            assert!(snap > late, "source KR crack must precede decayed tail");
        }
        for pair in clips.windows(2) {
            assert_ne!(
                pair[0], pair[1],
                "source variant cycle must not repeat identical PCM"
            );
        }
    }

    #[test]
    fn browser_surface_impacts_have_distinct_source_durations_and_peaks() {
        let bank = bank();
        let metal = bank.samples(SoundCue::ImpactMetal.id()).unwrap();
        let concrete = bank.samples(SoundCue::ImpactConcrete.id()).unwrap();
        let enemy = bank.samples(SoundCue::ImpactEnemy.id()).unwrap();
        assert_eq!(metal.len(), (SAMPLE_RATE as f32 * 0.50) as usize);
        assert_eq!(concrete.len(), (SAMPLE_RATE as f32 * 0.36) as usize);
        assert_eq!(enemy.len(), (SAMPLE_RATE as f32 * 0.30) as usize);
        for (clip, peak) in [(metal, 0.70), (concrete, 0.70), (enemy, 0.75)] {
            let actual = clip.iter().map(|sample| sample.abs()).fold(0.0, f32::max);
            assert!((actual - peak).abs() < 1e-5);
            assert!(clip.iter().all(|sample| sample.is_finite()));
            let attack_energy = clip
                .iter()
                .take((SAMPLE_RATE as f32 * 0.02) as usize)
                .map(|sample| sample * sample)
                .sum::<f32>();
            let tail_energy = clip
                .iter()
                .rev()
                .take((SAMPLE_RATE as f32 * 0.02) as usize)
                .map(|sample| sample * sample)
                .sum::<f32>();
            assert!(attack_energy > tail_energy);
        }
        assert_ne!(metal, concrete);
        assert_ne!(concrete, enemy);
        assert_ne!(metal, enemy);
    }

    #[test]
    fn browser_enemy_and_projectile_cues_keep_distinct_durations_and_timbres() {
        let bank = bank();
        let cases = [
            (SoundCue::Whiz, 0.30_f32, 0.50_f32),
            (SoundCue::Ricochet, 0.75, 0.40),
            (SoundCue::TelegraphGull, 0.60, 0.42),
            (SoundCue::TelegraphHound, 0.60, 0.42),
            (SoundCue::GullDeath, 1.50, 0.85),
            (SoundCue::HoundDeath, 1.90, 0.90),
            (SoundCue::EnemyAlertGull, 0.52, 0.50),
            (SoundCue::EnemyAlertHound, 0.52, 0.50),
            (SoundCue::HoundStep, 0.42, 0.70),
            (SoundCue::PlayerDeath, 3.80, 0.75),
            (SoundCue::ShellBounce, 0.55, 0.30),
        ];
        for (cue, duration, peak) in cases {
            let clip = bank.samples(cue.id()).expect("combat cue");
            assert_eq!(clip.len(), (SAMPLE_RATE as f32 * duration) as usize);
            assert!(clip.iter().all(|sample| sample.is_finite()));
            let actual_peak = clip.iter().map(|sample| sample.abs()).fold(0.0, f32::max);
            assert!(
                (actual_peak - peak).abs() < 1e-5,
                "{cue:?} peak {actual_peak}"
            );
            assert!(clip.iter().any(|sample| sample.abs() > 0.001));
        }
        assert_ne!(
            bank.samples(SoundCue::TelegraphGull.id()).unwrap(),
            bank.samples(SoundCue::TelegraphHound.id()).unwrap()
        );
        assert_ne!(
            bank.samples(SoundCue::GullDeath.id()).unwrap(),
            bank.samples(SoundCue::HoundDeath.id()).unwrap()
        );
        assert_ne!(
            bank.samples(SoundCue::Whiz.id()).unwrap(),
            bank.samples(SoundCue::Ricochet.id()).unwrap()
        );
        assert_ne!(
            bank.samples(SoundCue::EnemyAlertGull.id()).unwrap(),
            bank.samples(SoundCue::EnemyAlertHound.id()).unwrap()
        );
    }

    #[test]
    #[ignore = "manual audible review of source-shaped enemy and projectile cues"]
    fn enemy_combat_wav_manual_export() {
        use std::{fs, path::Path};
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("target/engine");
        fs::create_dir_all(&directory).expect("capture directory");
        for (name, cue) in [
            ("whiz", SoundCue::Whiz),
            ("ricochet", SoundCue::Ricochet),
            ("telegraph-gull", SoundCue::TelegraphGull),
            ("telegraph-hound", SoundCue::TelegraphHound),
            ("gull-death", SoundCue::GullDeath),
            ("hound-death", SoundCue::HoundDeath),
            ("alert-gull", SoundCue::EnemyAlertGull),
            ("alert-hound", SoundCue::EnemyAlertHound),
            ("hound-step", SoundCue::HoundStep),
            ("player-death", SoundCue::PlayerDeath),
            ("shell-bounce", SoundCue::ShellBounce),
        ] {
            let samples = bank().samples(cue.id()).expect("combat cue PCM");
            let data_bytes = (samples.len() * 2) as u32;
            let mut wav = Vec::with_capacity(44 + data_bytes as usize);
            wav.extend_from_slice(b"RIFF");
            wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
            wav.extend_from_slice(b"WAVEfmt ");
            wav.extend_from_slice(&16_u32.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&1_u16.to_le_bytes());
            wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
            wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
            wav.extend_from_slice(&2_u16.to_le_bytes());
            wav.extend_from_slice(&16_u16.to_le_bytes());
            wav.extend_from_slice(b"data");
            wav.extend_from_slice(&data_bytes.to_le_bytes());
            for &sample in samples {
                wav.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
            }
            fs::write(directory.join(format!("saltline-{name}.wav")), wav)
                .expect("export combat cue");
        }
    }

    #[test]
    fn authored_fire_and_footstep_spectra_remain_distinct() {
        let bank = bank();
        assert_ne!(
            bank.samples(SoundCue::GullFire.id()).unwrap()[..200],
            bank.samples(SoundCue::HoundFire.id()).unwrap()[..200]
        );
        assert_ne!(
            bank.samples(SoundCue::Footstep.id()).unwrap().len(),
            bank.samples(SoundCue::FootstepMetal.id()).unwrap().len()
        );
        assert_eq!(
            bank.samples(SoundCue::WeaponTailOutdoor.id())
                .unwrap()
                .len(),
            (44_100.0 * 1.55) as usize,
        );
    }
}
