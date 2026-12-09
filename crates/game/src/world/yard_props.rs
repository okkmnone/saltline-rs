//! Source-positioned yard and quay prop instances from browser hR()/cb().
//! The source prop library is procedurally assembled, so this module ports
//! its authored placements, yaw, object families and scale envelopes without
//! carrying the browser renderer or asset registry into the native engine.
use engine::{
    assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext, Quality},
    math::{EulerRot, Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Primitive, Surface},
};

#[derive(Clone, Copy)]
pub(super) enum BarrelColor {
    Blue,
    Red,
    Yellow,
    Green,
    Steel,
}
#[derive(Clone, Copy)]
pub(super) enum SignKind {
    Voltage,
    NoEntry,
    Berth,
    General,
}
#[derive(Clone, Copy)]
pub(super) enum CageColor {
    Red,
    Blue,
    Orange,
}
#[derive(Clone, Copy)]
pub(super) enum PropKind {
    Barrel(BarrelColor),
    PalletStack,
    Pallet,
    ToolboxCart,
    CrateStack,
    CrateWood,
    Tote,
    Jersey,
    Sandbags,
    CableReel,
    TarpCargo,
    TireStack,
    Dumpster,
    GasCylinders,
    PipeStack,
    Cardboard,
    Cone,
    Sign(SignKind),
    Bollard,
    Generator,
    Floodlight,
    Pedestal,
    JerryCan,
    SmallCage(CageColor),
    ChainCage(CageColor),
    Racking,
    WheelChock,
    LaneSign(u8),
    QuayFender,
}
#[derive(Clone, Copy)]
struct Placement {
    kind: PropKind,
    x: f32,
    y: f32,
    z: f32,
    yaw: f32,
    seed: u32,
}

const SOURCE_PROPS: &[Placement] = &[
    // Playable yard: source hR() object transforms, including the forklift
    // Source hR()/cb() racks, cages, wheel chocks and lane boards.
    Placement {
        kind: PropKind::Racking,
        x: -20.9,
        y: 0.0,
        z: 8.3,
        yaw: 0.02,
        seed: 201,
    },
    Placement {
        kind: PropKind::Racking,
        x: -7.6,
        y: 0.0,
        z: 11.9,
        yaw: std::f32::consts::FRAC_PI_2 + 0.06,
        seed: 202,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Red),
        x: -9.55,
        y: 0.0,
        z: 9.3,
        yaw: 0.04,
        seed: 203,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Blue),
        x: 9.9,
        y: 0.0,
        z: 12.9,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 204,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Red),
        x: 16.0,
        y: 0.0,
        z: 26.9,
        yaw: 0.1,
        seed: 205,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Orange),
        x: -4.2,
        y: 0.0,
        z: -3.2,
        yaw: 0.03,
        seed: 3,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Blue),
        x: -36.6,
        y: 0.0,
        z: -26.0,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 4,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Blue),
        x: 25.7,
        y: 0.0,
        z: -3.3,
        yaw: 0.08,
        seed: 2,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Orange),
        x: 27.0,
        y: 0.0,
        z: -18.1,
        yaw: std::f32::consts::FRAC_PI_2 + 0.05,
        seed: 5,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Blue),
        x: 20.6,
        y: 0.0,
        z: 22.4,
        yaw: 0.04,
        seed: 7,
    },
    Placement {
        kind: PropKind::ChainCage(CageColor::Orange),
        x: 20.7,
        y: 0.0,
        z: 24.2,
        yaw: -0.06,
        seed: 9,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: -18.6,
        y: 0.0,
        z: 3.75,
        yaw: 1.7,
        seed: 212,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: 0.4,
        y: 0.0,
        z: 13.3,
        yaw: 0.3,
        seed: 213,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: 19.6,
        y: 0.0,
        z: 10.4,
        yaw: 0.4,
        seed: 214,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: 20.5,
        y: 0.0,
        z: 16.1,
        yaw: -2.6,
        seed: 215,
    },
    Placement {
        kind: PropKind::LaneSign(1),
        x: -22.9,
        y: 0.0,
        z: -3.62,
        yaw: -std::f32::consts::FRAC_PI_2,
        seed: 216,
    },
    Placement {
        kind: PropKind::LaneSign(2),
        x: -22.95,
        y: 0.0,
        z: 3.62,
        yaw: -std::f32::consts::FRAC_PI_2,
        seed: 217,
    },
    Placement {
        kind: PropKind::LaneSign(3),
        x: -25.0,
        y: 0.0,
        z: 14.0,
        yaw: -std::f32::consts::FRAC_PI_2,
        seed: 218,
    },
    Placement {
        kind: PropKind::LaneSign(2),
        x: 16.9,
        y: 0.0,
        z: 9.5,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 219,
    },
    Placement {
        kind: PropKind::QuayFender,
        x: 23.3,
        y: 0.0,
        z: -15.4,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 220,
    },
    Placement {
        kind: PropKind::QuayFender,
        x: 23.7,
        y: 0.0,
        z: 14.4,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 221,
    },
    Placement {
        kind: PropKind::Pedestal,
        x: 0.9,
        y: 0.0,
        z: 3.62,
        yaw: 0.0,
        seed: 60,
    },
    // support cargo (the forklift itself remains its own animated GameObject).
    Placement {
        kind: PropKind::Sandbags,
        x: 15.95,
        y: 2.59,
        z: 12.42,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 61,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: 14.3,
        y: 2.59,
        z: 11.75,
        yaw: 0.1,
        seed: 62,
    },
    Placement {
        kind: PropKind::Sandbags,
        x: 2.3,
        y: 2.59,
        z: 11.75,
        yaw: 0.0,
        seed: 63,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Blue),
        x: -19.6,
        y: 0.0,
        z: 3.85,
        yaw: 0.0,
        seed: 1,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Blue),
        x: -18.9,
        y: 0.0,
        z: 3.95,
        yaw: 0.7,
        seed: 2,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -17.4,
        y: 0.0,
        z: 4.0,
        yaw: 0.08,
        seed: 3,
    },
    Placement {
        kind: PropKind::CrateStack,
        x: -14.3,
        y: 0.0,
        z: 8.05,
        yaw: 0.04,
        seed: 4,
    },
    Placement {
        kind: PropKind::Tote,
        x: -12.95,
        y: 0.0,
        z: 7.95,
        yaw: -0.05,
        seed: 5,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -2.9,
        y: 0.0,
        z: 5.3,
        yaw: 0.12,
        seed: 11,
    },
    Placement {
        kind: PropKind::Jersey,
        x: 5.6,
        y: 0.0,
        z: 5.0,
        yaw: -0.1,
        seed: 12,
    },
    Placement {
        kind: PropKind::Sandbags,
        x: -1.7,
        y: 0.0,
        z: 9.7,
        yaw: 0.5,
        seed: 13,
    },
    Placement {
        kind: PropKind::Tote,
        x: 5.9,
        y: 0.0,
        z: 8.9,
        yaw: 0.1,
        seed: 14,
    },
    Placement {
        kind: PropKind::Tote,
        x: 5.95,
        y: 0.0,
        z: 10.05,
        yaw: -0.05,
        seed: 15,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Red),
        x: 4.9,
        y: 0.0,
        z: 9.7,
        yaw: 0.0,
        seed: 16,
    },
    Placement {
        kind: PropKind::CrateStack,
        x: -3.9,
        y: 0.0,
        z: 10.5,
        yaw: 0.1,
        seed: 17,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: -3.8,
        y: 0.0,
        z: 9.35,
        yaw: -0.2,
        seed: 18,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -4.4,
        y: 0.0,
        z: 11.8,
        yaw: 0.02,
        seed: 19,
    },
    Placement {
        kind: PropKind::CableReel,
        x: 4.2,
        y: 0.0,
        z: 10.5,
        yaw: 0.3,
        seed: 20,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: 12.9,
        y: 0.0,
        z: 10.0,
        yaw: 0.04,
        seed: 21,
    },
    Placement {
        kind: PropKind::Jersey,
        x: 11.6,
        y: 0.0,
        z: 3.95,
        yaw: 0.03,
        seed: 81,
    },
    Placement {
        kind: PropKind::Tote,
        x: 15.2,
        y: 0.0,
        z: 10.2,
        yaw: 0.1,
        seed: 82,
    },
    Placement {
        kind: PropKind::Cone,
        x: 0.2,
        y: 0.0,
        z: 6.3,
        yaw: 0.0,
        seed: 23,
    },
    Placement {
        kind: PropKind::Cone,
        x: 2.9,
        y: 0.0,
        z: 6.4,
        yaw: 0.0,
        seed: 24,
    },
    Placement {
        kind: PropKind::Cone,
        x: 2.9,
        y: 0.0,
        z: 8.8,
        yaw: 0.0,
        seed: 25,
    },
    Placement {
        kind: PropKind::Cone,
        x: 0.1,
        y: 0.0,
        z: 8.7,
        yaw: 0.0,
        seed: 26,
    },
    Placement {
        kind: PropKind::Sign(SignKind::Voltage),
        x: -4.8,
        y: 0.0,
        z: 3.72,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 22,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: -13.5,
        y: 0.0,
        z: -3.1,
        yaw: 0.05,
        seed: 23,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -20.6,
        y: 0.0,
        z: -0.1,
        yaw: 0.2,
        seed: 24,
    },
    Placement {
        kind: PropKind::TireStack,
        x: -9.6,
        y: 0.0,
        z: 0.2,
        yaw: 0.0,
        seed: 25,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Yellow),
        x: 4.5,
        y: 0.0,
        z: 0.35,
        yaw: 0.0,
        seed: 26,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Steel),
        x: 5.2,
        y: 0.0,
        z: 0.3,
        yaw: 0.4,
        seed: 27,
    },
    Placement {
        kind: PropKind::Jersey,
        x: 12.2,
        y: 0.0,
        z: 0.4,
        yaw: 0.03,
        seed: 28,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: 11.2,
        y: 0.0,
        z: -3.3,
        yaw: 0.3,
        seed: 29,
    },
    Placement {
        kind: PropKind::Cardboard,
        x: -2.0,
        y: 0.0,
        z: 0.3,
        yaw: 0.2,
        seed: 30,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -0.9,
        y: 0.0,
        z: -7.5,
        yaw: 0.1,
        seed: 31,
    },
    Placement {
        kind: PropKind::Sandbags,
        x: -6.7,
        y: 0.0,
        z: -7.8,
        yaw: -0.1,
        seed: 32,
    },
    Placement {
        kind: PropKind::Dumpster,
        x: -12.3,
        y: 0.0,
        z: -7.05,
        yaw: 0.0,
        seed: 33,
    },
    Placement {
        kind: PropKind::GasCylinders,
        x: 9.6,
        y: 0.0,
        z: -10.45,
        yaw: 0.0,
        seed: 34,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: 1.2,
        y: 0.0,
        z: -9.9,
        yaw: 0.1,
        seed: 35,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Green),
        x: 2.2,
        y: 0.0,
        z: -10.3,
        yaw: 0.0,
        seed: 36,
    },
    Placement {
        kind: PropKind::CableReel,
        x: -18.2,
        y: 0.0,
        z: -8.0,
        yaw: 0.2,
        seed: 37,
    },
    Placement {
        kind: PropKind::Cone,
        x: -6.5,
        y: 0.0,
        z: -9.9,
        yaw: 0.0,
        seed: 38,
    },
    Placement {
        kind: PropKind::Cone,
        x: -0.5,
        y: 0.0,
        z: -9.9,
        yaw: 0.0,
        seed: 39,
    },
    Placement {
        kind: PropKind::PipeStack,
        x: -16.0,
        y: 0.0,
        z: 14.4,
        yaw: 0.0,
        seed: 41,
    },
    Placement {
        kind: PropKind::CrateStack,
        x: -10.95,
        y: 0.0,
        z: 18.25,
        yaw: 0.06,
        seed: 42,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Blue),
        x: -3.0,
        y: 0.0,
        z: 18.35,
        yaw: 0.0,
        seed: 43,
    },
    Placement {
        kind: PropKind::Dumpster,
        x: 4.2,
        y: 0.0,
        z: 14.55,
        yaw: 0.02,
        seed: 44,
    },
    Placement {
        kind: PropKind::TireStack,
        x: 10.95,
        y: 0.0,
        z: 18.3,
        yaw: 0.0,
        seed: 45,
    },
    Placement {
        kind: PropKind::Tote,
        x: 12.0,
        y: 0.0,
        z: 18.25,
        yaw: 0.0,
        seed: 46,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -12.3,
        y: 0.0,
        z: 18.2,
        yaw: 0.1,
        seed: 47,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: -20.5,
        y: 0.0,
        z: 18.05,
        yaw: 0.03,
        seed: 48,
    },
    Placement {
        kind: PropKind::Jersey,
        x: 0.6,
        y: 0.0,
        z: 15.5,
        yaw: 0.12,
        seed: 49,
    },
    Placement {
        kind: PropKind::TireStack,
        x: -8.0,
        y: 0.0,
        z: 26.9,
        yaw: 0.0,
        seed: 51,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: 8.7,
        y: 0.0,
        z: 27.0,
        yaw: 0.3,
        seed: 52,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: -2.0,
        y: 0.0,
        z: 27.0,
        yaw: 0.2,
        seed: 53,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Steel),
        x: 11.2,
        y: 0.0,
        z: 27.1,
        yaw: 0.0,
        seed: 54,
    },
    Placement {
        kind: PropKind::Cardboard,
        x: -21.0,
        y: 0.0,
        z: 26.9,
        yaw: 0.4,
        seed: 55,
    },
    Placement {
        kind: PropKind::PipeStack,
        x: -30.5,
        y: 0.0,
        z: -27.0,
        yaw: 0.03,
        seed: 56,
    },
    Placement {
        kind: PropKind::PipeStack,
        x: -30.2,
        y: 0.0,
        z: -25.4,
        yaw: -0.02,
        seed: 57,
    },
    Placement {
        kind: PropKind::Dumpster,
        x: -17.0,
        y: 0.0,
        z: -14.0,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 58,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: -27.5,
        y: 0.0,
        z: -11.6,
        yaw: 0.3,
        seed: 59,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: -29.9,
        y: 0.0,
        z: -11.0,
        yaw: -0.2,
        seed: 60,
    },
    Placement {
        kind: PropKind::CableReel,
        x: -34.6,
        y: 0.0,
        z: -22.5,
        yaw: 1.0,
        seed: 64,
    },
    Placement {
        kind: PropKind::TireStack,
        x: -25.4,
        y: 0.0,
        z: -26.9,
        yaw: 0.0,
        seed: 65,
    },
    Placement {
        kind: PropKind::GasCylinders,
        x: -16.9,
        y: 0.0,
        z: -20.4,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 66,
    },
    Placement {
        kind: PropKind::CrateStack,
        x: -34.8,
        y: 0.0,
        z: -13.5,
        yaw: 0.2,
        seed: 67,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Steel),
        x: -33.6,
        y: 0.0,
        z: -13.0,
        yaw: 0.0,
        seed: 68,
    },
    Placement {
        kind: PropKind::Generator,
        x: -34.2,
        y: 0.0,
        z: 14.2,
        yaw: 0.15,
        seed: 71,
    },
    Placement {
        kind: PropKind::Floodlight,
        x: -31.4,
        y: 0.0,
        z: 12.7,
        yaw: 0.55,
        seed: 72,
    },
    Placement {
        kind: PropKind::TireStack,
        x: -36.6,
        y: 0.0,
        z: 17.2,
        yaw: 0.0,
        seed: 73,
    },
    Placement {
        kind: PropKind::TireStack,
        x: -36.5,
        y: 0.0,
        z: 18.3,
        yaw: 0.6,
        seed: 74,
    },
    Placement {
        kind: PropKind::Dumpster,
        x: -36.4,
        y: 0.0,
        z: 21.0,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 75,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -27.8,
        y: 0.0,
        z: 16.6,
        yaw: 0.4,
        seed: 76,
    },
    Placement {
        kind: PropKind::JerryCan,
        x: -33.0,
        y: 0.0,
        z: 15.2,
        yaw: 0.4,
        seed: 77,
    },
    Placement {
        kind: PropKind::JerryCan,
        x: -33.3,
        y: 0.0,
        z: 15.35,
        yaw: 1.9,
        seed: 78,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: -28.6,
        y: 0.0,
        z: 20.6,
        yaw: 0.1,
        seed: 79,
    },
    Placement {
        kind: PropKind::Tote,
        x: -26.6,
        y: 0.0,
        z: 21.2,
        yaw: 0.0,
        seed: 80,
    },
    // Source cb() quay equipment, in addition to the dedicated mooring
    // bollard/fender prefab and the three source reefer containers.
    Placement {
        kind: PropKind::Jersey,
        x: 20.5,
        y: 0.0,
        z: -4.7,
        yaw: 1.6907963,
        seed: 31,
    },
    Placement {
        kind: PropKind::Jersey,
        x: 25.3,
        y: 0.0,
        z: 3.1,
        yaw: -0.2,
        seed: 32,
    },
    Placement {
        kind: PropKind::Sandbags,
        x: 20.6,
        y: 0.0,
        z: 3.0,
        yaw: 1.25,
        seed: 33,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Red),
        x: 26.5,
        y: 0.0,
        z: -1.7,
        yaw: 0.0,
        seed: 34,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Steel),
        x: 26.9,
        y: 0.0,
        z: -1.05,
        yaw: 0.5,
        seed: 35,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Red),
        x: 20.55,
        y: 0.0,
        z: 1.35,
        yaw: 0.12,
        seed: 36,
    },
    Placement {
        kind: PropKind::Cone,
        x: 22.0,
        y: 0.0,
        z: -1.9,
        yaw: 0.0,
        seed: 37,
    },
    Placement {
        kind: PropKind::Cone,
        x: 24.2,
        y: 0.0,
        z: 1.7,
        yaw: 0.0,
        seed: 38,
    },
    Placement {
        kind: PropKind::Generator,
        x: 15.0,
        y: 0.0,
        z: -26.6,
        yaw: 0.06,
        seed: 41,
    },
    Placement {
        kind: PropKind::Floodlight,
        x: 16.4,
        y: 0.0,
        z: -23.6,
        yaw: 0.3,
        seed: 42,
    },
    Placement {
        kind: PropKind::TireStack,
        x: 24.1,
        y: 0.0,
        z: -9.5,
        yaw: 0.0,
        seed: 43,
    },
    Placement {
        kind: PropKind::TireStack,
        x: 25.05,
        y: 0.0,
        z: -9.6,
        yaw: 0.5,
        seed: 44,
    },
    Placement {
        kind: PropKind::CableReel,
        x: 14.3,
        y: 0.0,
        z: -12.9,
        yaw: 0.4,
        seed: 45,
    },
    Placement {
        kind: PropKind::CableReel,
        x: 15.6,
        y: 0.0,
        z: -14.3,
        yaw: 1.9,
        seed: 46,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: 20.3,
        y: 0.0,
        z: -9.3,
        yaw: 0.1,
        seed: 47,
    },
    Placement {
        kind: PropKind::CrateWood,
        x: 19.9,
        y: 0.0,
        z: -22.6,
        yaw: 0.3,
        seed: 48,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Blue),
        x: 12.75,
        y: 0.0,
        z: -23.3,
        yaw: 0.0,
        seed: 49,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Blue),
        x: 12.9,
        y: 0.0,
        z: -24.1,
        yaw: 0.0,
        seed: 50,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Red),
        x: 26.6,
        y: 0.0,
        z: 5.5,
        yaw: 0.1,
        seed: 51,
    },
    Placement {
        kind: PropKind::SmallCage(CageColor::Blue),
        x: 26.7,
        y: 0.0,
        z: 6.45,
        yaw: -0.15,
        seed: 52,
    },
    Placement {
        kind: PropKind::CrateStack,
        x: 26.4,
        y: 0.0,
        z: 23.6,
        yaw: 0.2,
        seed: 53,
    },
    Placement {
        kind: PropKind::Tote,
        x: 22.6,
        y: 0.0,
        z: 26.3,
        yaw: 0.05,
        seed: 54,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: 24.0,
        y: 0.0,
        z: 26.2,
        yaw: 0.2,
        seed: 55,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Yellow),
        x: 22.6,
        y: 0.0,
        z: 20.3,
        yaw: 0.0,
        seed: 56,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Steel),
        x: 23.4,
        y: 0.0,
        z: 20.4,
        yaw: 0.0,
        seed: 57,
    },
    Placement {
        kind: PropKind::TarpCargo,
        x: 20.3,
        y: 0.0,
        z: 12.6,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 59,
    },
    Placement {
        kind: PropKind::Racking,
        x: 19.6,
        y: 0.0,
        z: 17.5,
        yaw: 1.6207963,
        seed: 60,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: -9.6,
        y: 0.0,
        z: 5.28,
        yaw: 0.2,
        seed: 61,
    },
    Placement {
        kind: PropKind::WheelChock,
        x: -11.9,
        y: 0.0,
        z: 3.6,
        yaw: 2.4,
        seed: 62,
    },
    Placement {
        kind: PropKind::Cone,
        x: 28.2,
        y: 0.0,
        z: 18.2,
        yaw: 0.0,
        seed: 63,
    },
    Placement {
        kind: PropKind::Cone,
        x: 28.3,
        y: 0.0,
        z: 21.8,
        yaw: 0.0,
        seed: 64,
    },
    // Gate approach fR(): barriers, bollards, signs and cones.
    Placement {
        kind: PropKind::Bollard,
        x: -37.0,
        y: 0.0,
        z: 1.75,
        yaw: 0.0,
        seed: 81,
    },
    Placement {
        kind: PropKind::Bollard,
        x: -34.4,
        y: 0.0,
        z: 2.3,
        yaw: 0.0,
        seed: 82,
    },
    Placement {
        kind: PropKind::Bollard,
        x: -37.0,
        y: 0.0,
        z: 8.3,
        yaw: 0.0,
        seed: 83,
    },
    Placement {
        kind: PropKind::Bollard,
        x: -35.6,
        y: 0.0,
        z: 8.9,
        yaw: 0.0,
        seed: 84,
    },
    Placement {
        kind: PropKind::Bollard,
        x: -34.4,
        y: 0.0,
        z: 9.9,
        yaw: 0.0,
        seed: 85,
    },
    Placement {
        kind: PropKind::Bollard,
        x: -33.5,
        y: 0.0,
        z: -1.1,
        yaw: 0.0,
        seed: 86,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -34.7,
        y: 0.0,
        z: 3.75,
        yaw: std::f32::consts::FRAC_PI_2 + 0.08,
        seed: 87,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -33.3,
        y: 0.0,
        z: 8.3,
        yaw: 1.5107963,
        seed: 88,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -30.6,
        y: 0.0,
        z: 10.4,
        yaw: 0.03,
        seed: 89,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -27.3,
        y: 0.0,
        z: 1.45,
        yaw: 0.05,
        seed: 90,
    },
    Placement {
        kind: PropKind::Jersey,
        x: -32.2,
        y: 0.0,
        z: 1.45,
        yaw: -0.04,
        seed: 91,
    },
    Placement {
        kind: PropKind::Sign(SignKind::NoEntry),
        x: -33.2,
        y: 0.0,
        z: 9.6,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 8,
    },
    Placement {
        kind: PropKind::Sign(SignKind::Berth),
        x: -25.3,
        y: 0.0,
        z: 1.1,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 9,
    },
    Placement {
        kind: PropKind::Sign(SignKind::General),
        x: -36.6,
        y: 0.0,
        z: -1.6,
        yaw: std::f32::consts::FRAC_PI_2,
        seed: 10,
    },
    Placement {
        kind: PropKind::Cone,
        x: -34.6,
        y: 0.0,
        z: 5.6,
        yaw: 0.0,
        seed: 95,
    },
    Placement {
        kind: PropKind::Cone,
        x: -28.3,
        y: 0.0,
        z: 2.0,
        yaw: 0.0,
        seed: 96,
    },
    Placement {
        kind: PropKind::Cone,
        x: -33.2,
        y: 0.0,
        z: 6.5,
        yaw: 0.0,
        seed: 97,
    },
    Placement {
        kind: PropKind::Cone,
        x: -26.6,
        y: 0.0,
        z: 9.8,
        yaw: 0.0,
        seed: 98,
    },
    Placement {
        kind: PropKind::Cone,
        x: -31.8,
        y: 0.0,
        z: 9.9,
        yaw: 0.0,
        seed: 99,
    },
    Placement {
        kind: PropKind::Barrel(BarrelColor::Yellow),
        x: -33.9,
        y: 0.0,
        z: 2.0,
        yaw: 0.0,
        seed: 100,
    },
    Placement {
        kind: PropKind::PalletStack,
        x: -36.4,
        y: 0.0,
        z: 10.3,
        yaw: 0.2,
        seed: 101,
    },
];

const WOOD: Color = Color::rgb(0.38, 0.255, 0.15);
const WOOD_DARK: Color = Color::rgb(0.20, 0.145, 0.095);
const CRATE: Color = Color::rgb(0.48, 0.34, 0.22);
const STEEL: Color = Color::rgb(0.27, 0.31, 0.32);
const DARK: Color = Color::rgb(0.075, 0.085, 0.09);
const RUST: Color = Color::rgb(0.34, 0.17, 0.11);
pub(super) const WOOD_SURFACE: Surface = Surface::new(0.82, 0.02, 0.0, 6.0);
const RUBBER: Color = Color::rgb(0.045, 0.052, 0.056);
const CONCRETE: Color = Color::rgb(0.36, 0.37, 0.36);
const YELLOW: Color = Color::rgb(0.80, 0.59, 0.16);
const WHITE: Color = Color::rgb(0.73, 0.74, 0.70);

/// Source sign/floodlight post bounds, with no oversized base collisions.
pub(super) fn sign_and_lamp_posts() -> impl Iterator<Item = (Vector3, Vector3)> {
    SOURCE_PROPS.iter().filter_map(|p| match p.kind {
        PropKind::Sign(_) => Some((Vector3::new(p.x, 1.2, p.z), Vector3::new(0.06, 2.4, 0.06))),
        PropKind::Floodlight => Some((Vector3::new(p.x, 1.1, p.z), Vector3::new(0.24, 2.2, 0.24))),
        _ => None,
    })
}
pub(super) fn floodlight_sources() -> impl Iterator<Item = Vector3> {
    SOURCE_PROPS
        .iter()
        .filter(|p| matches!(p.kind, PropKind::Floodlight))
        .map(|p| {
            Vector3::new(p.x, 0.0, p.z)
                + Quaternion::from_rotation_y(p.yaw) * Vector3::new(0.14, 2.03, 0.0)
        })
}

pub struct SourceYardProps;

fn box_part(
    asset: &mut GeneratedAsset,
    at: Vector3,
    size: Vector3,
    color: Color,
    surface: Surface,
) {
    asset.material_box(at, size, color, surface);
}
fn cylinder(
    asset: &mut GeneratedAsset,
    at: Vector3,
    radius: f32,
    height: f32,
    color: Color,
    surface: Surface,
) {
    asset.material_cylinder(at, radius, height, color, surface);
}
fn rotated_box(
    asset: &mut GeneratedAsset,
    at: Vector3,
    size: Vector3,
    yaw: f32,
    color: Color,
    surface: Surface,
) {
    asset.add_surface(
        Primitive::Box,
        at,
        size,
        Quaternion::from_rotation_y(yaw),
        color,
        surface,
    );
}

fn barrel(asset: &mut GeneratedAsset, tone: BarrelColor, seed: u32) {
    let paint = match tone {
        BarrelColor::Blue => Color::rgb(0.12, 0.25, 0.34),
        BarrelColor::Red => Color::rgb(0.44, 0.13, 0.10),
        BarrelColor::Yellow => Color::rgb(0.66, 0.43, 0.10),
        BarrelColor::Green => Color::rgb(0.18, 0.29, 0.19),
        BarrelColor::Steel => Color::rgb(0.30, 0.32, 0.31),
    };
    cylinder(
        asset,
        Vector3::new(0.0, 0.43, 0.0),
        0.255,
        0.86,
        paint,
        Surface::PAINTED_METAL,
    );
    for y in [0.16, 0.72] {
        cylinder(
            asset,
            Vector3::new(0.0, y, 0.0),
            0.266,
            0.035,
            STEEL,
            Surface::STEEL,
        );
    }
    cylinder(
        asset,
        Vector3::new(0.0, 0.875, 0.0),
        0.045,
        0.025,
        DARK,
        Surface::RUBBER,
    );
    if seed.is_multiple_of(3) {
        rotated_box(
            asset,
            Vector3::new(0.0, 0.47, 0.261),
            Vector3::new(0.17, 0.035, 0.012),
            0.0,
            WHITE,
            Surface::PAINTED_METAL,
        );
    }
}

/// Append a flat-shaded box into a static prefab mesh. This is geometry
/// batching, not a visual fallback or collision volume.
fn mesh_board(
    mesh: &mut engine::world::scene::MeshSource,
    at: Vector3,
    size: Vector3,
    rotation: Quaternion,
    brightness: f32,
) {
    use engine::world::scene::MeshVertex;
    for (n, u, v) in [
        (Vector3::X, Vector3::Y, Vector3::Z),
        (Vector3::NEG_X, Vector3::Z, Vector3::Y),
        (Vector3::Y, Vector3::Z, Vector3::X),
        (Vector3::NEG_Y, Vector3::X, Vector3::Z),
        (Vector3::Z, Vector3::X, Vector3::Y),
        (Vector3::NEG_Z, Vector3::Y, Vector3::X),
    ] {
        let k = mesh.vertices.len() as u16;
        for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let p = rotation * ((n * 0.5 + u * a + v * b) * size) + at;
            let mut vert = MeshVertex::new(p.to_array(), (rotation * n).to_array());
            vert.color = [brightness; 3];
            vert.uv = [a + 0.5, b + 0.5];
            mesh.vertices.push(vert);
        }
        mesh.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
}

/// Joined standard EUR pallet with clear fork pockets and separate deck planks.
pub(super) fn pallet_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::MeshSource;
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut plank = |x, y, z, w, h, d, shade| {
        mesh_board(
            &mut mesh,
            Vector3::new(x, y, z),
            Vector3::new(w, h, d),
            Quaternion::IDENTITY,
            shade,
        )
    };
    for (z, w) in [(-0.45, 0.1), (0.0, 0.145), (0.45, 0.1)] {
        plank(0.0, 0.011, z, 1.2, 0.022, w, 0.8);
        for x in [-0.5275, 0.0, 0.5275] {
            plank(x, 0.061, z, 0.145, 0.078, w, 0.64);
        }
    }
    for x in [-0.5275, 0.0, 0.5275] {
        plank(x, 0.111, 0.0, 0.145, 0.022, 1.0, 0.85);
    }
    for (z, w) in [
        (-0.4275, 0.145),
        (-0.215, 0.1),
        (0.0, 0.145),
        (0.215, 0.1),
        (0.4275, 0.145),
    ] {
        plank(0.0, 0.133, z, 1.2, 0.022, w, 0.9 + z * 0.12);
    }
    mesh
}
fn pallet(asset: &mut GeneratedAsset, x: f32, y: f32, z: f32, size: f32) {
    asset.add_surface(
        Primitive::CustomAO,
        Vector3::new(x, y, z),
        Vector3::splat(size),
        Quaternion::IDENTITY,
        WOOD,
        WOOD_SURFACE,
    );
}

/// E1() wooden crate: horizontal boards, skids, corner frames and diagonal bracing.
pub(super) fn crate_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::MeshSource;
    let mut m = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let mut add = |x, y, z, w, h, d, rot, shade| {
        mesh_board(
            &mut m,
            Vector3::new(x, y, z),
            Vector3::new(w, h, d),
            Quaternion::from_rotation_z(rot),
            shade,
        )
    };
    for x in [-0.42, 0.0, 0.42] {
        add(x, 0.035, 0.0, 0.09, 0.07, 0.88, 0.0, 0.64);
    }
    add(0.0, 0.52, 0.0, 1.025, 0.9, 0.825, 0.0, 0.41);
    for row in 0..7 {
        let y = 0.07 + (row as f32 + 0.5) * 0.93 / 7.0;
        let shade = 0.8 + 0.14 * (row as f32 * 3.1).sin();
        for side in [-1.0, 1.0] {
            add(0.0, y, side * 0.429, 1.07, 0.128, 0.022, 0.0, shade);
            add(side * 0.529, y, 0.0, 0.022, 0.128, 0.87, 0.0, shade * 0.95);
        }
    }
    for k in 0..7 {
        add(
            0.0,
            0.988,
            -0.385 + k as f32 * 0.128,
            1.07,
            0.022,
            0.123,
            0.0,
            0.86,
        );
    }
    for side in [-1.0, 1.0] {
        for y in [0.105, 0.965] {
            add(0.0, y, side * 0.439, 1.1, 0.07, 0.022, 0.0, 0.9);
            add(side * 0.539, y, 0.0, 0.022, 0.07, 0.83, 0.0, 0.9);
        }
        for x in [-0.515, 0.515] {
            add(x, 0.535, side * 0.439, 0.07, 0.79, 0.022, 0.0, 0.86);
        }
        for z in [-0.407, 0.407] {
            add(side * 0.539, 0.535, z, 0.022, 0.79, 0.07, 0.0, 0.86);
        }
        add(
            0.0,
            0.535,
            side * 0.451,
            1.245,
            0.059,
            0.018,
            side * 0.688,
            0.78,
        );
        add(0.0, 0.995, side * 0.415, 1.1, 0.022, 0.07, 0.0, 0.9);
    }
    m
}
fn crate_wood(asset: &mut GeneratedAsset, seed: u32) {
    let shade = 0.82 + 0.1 * (seed as f32 * 1.7).sin();
    asset.add_surface(
        Primitive::CustomAP,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        Color::rgb(CRATE.0[0] * shade, CRATE.0[1] * shade, CRATE.0[2] * shade),
        WOOD_SURFACE,
    );
}
fn crate_stack(asset: &mut GeneratedAsset, seed: u32) {
    for (index, (x, y, z, w, h, d, yaw)) in [
        (0.0, 0.0, 0.0, 1.2, 0.95, 1.0, 0.0),
        (-0.04, 0.95, 0.01, 0.86, 0.6, 0.72, 0.13),
        (-0.06, 1.55, -0.01, 0.55, 0.35, 0.45, -0.08),
    ]
    .into_iter()
    .enumerate()
    {
        let shade = 0.82 + 0.1 * ((seed as usize + index) as f32 * 1.7).sin();
        asset.add_surface(
            Primitive::CustomAP,
            Vector3::new(x, y, z),
            Vector3::new(w / 1.1, h, d / 0.9),
            Quaternion::from_rotation_y(yaw),
            Color::rgb(CRATE.0[0] * shade, CRATE.0[1] * shade, CRATE.0[2] * shade),
            WOOD_SURFACE,
        );
    }
}

fn pallet_stack(asset: &mut GeneratedAsset, seed: u32) {
    let mut single = GeneratedAsset::default();
    pallet(&mut single, 0.0, 0.0, 0.0, 1.0);
    for i in 0..8 {
        let r = (seed as f32 * 0.73 + i as f32 * 1.31).sin();
        asset.append(
            &single,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(r * 0.035),
                Vector3::new(r * 0.025, i as f32 * 0.144, -r * 0.02),
            ),
        );
    }
}

fn tote(asset: &mut GeneratedAsset, seed: u32) {
    box_part(
        asset,
        Vector3::new(0.0, 0.62, 0.0),
        Vector3::new(1.12, 1.08, 0.98),
        Color::rgb(0.63, 0.66, 0.62),
        Surface::new(0.68, 0.03, 0.10, 0.0),
    );
    box_part(
        asset,
        Vector3::new(0.0, 0.08, 0.0),
        Vector3::new(1.24, 0.16, 1.08),
        DARK,
        Surface::STEEL,
    );
    for x in [-0.56, 0.56] {
        for z in [-0.49, 0.49] {
            box_part(
                asset,
                Vector3::new(x, 0.62, z),
                Vector3::new(0.045, 1.16, 0.045),
                STEEL,
                Surface::STEEL,
            );
        }
    }
    for y in [0.18, 0.45, 0.78, 1.04] {
        for x in [-0.56, 0.56] {
            box_part(
                asset,
                Vector3::new(x, y, 0.0),
                Vector3::new(0.05, 0.04, 1.02),
                STEEL,
                Surface::STEEL,
            );
        }
        for z in [-0.49, 0.49] {
            box_part(
                asset,
                Vector3::new(0.0, y, z),
                Vector3::new(1.16, 0.04, 0.05),
                STEEL,
                Surface::STEEL,
            );
        }
    }
    cylinder(
        asset,
        Vector3::new(0.42, 1.19, 0.35),
        0.09,
        0.08,
        DARK,
        Surface::RUBBER,
    );
    if seed.is_multiple_of(2) {
        box_part(
            asset,
            Vector3::new(0.0, 0.58, 0.502),
            Vector3::new(0.28, 0.24, 0.014),
            WHITE,
            Surface::PAINTED_METAL,
        );
    }
}

fn jersey(asset: &mut GeneratedAsset) {
    use super::source_materials::{CONCRETE_ID, STEEL_RUST_ID};
    let concrete = Surface::source_material(CONCRETE_ID, 1.0);
    asset.add_surface(
        Primitive::CustomY,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        Color::rgb(1.0, 1.0, 1.0),
        concrete,
    );
    // Browser S3(): four 300mm diameter / 58mm concrete toes with
    // 340x12x12mm top wear strips, not yellow native protrusions.
    for x in [-0.85_f32, 0.85] {
        for side in [-1.0_f32, 1.0] {
            cylinder(
                asset,
                Vector3::new(x, 0.03, side * 0.3008),
                0.15,
                0.058,
                Color::rgb(0.05, 0.05, 0.05),
                concrete,
            );
            box_part(
                asset,
                Vector3::new(x, 0.064, side * 0.30),
                Vector3::new(0.34, 0.012, 0.012),
                Color::rgb(0.7, 0.7, 0.68),
                concrete,
            );
        }
    }
    // Browser S3(): two curved 8mm steel-rust lifting loops on the crown.
    for x in [-0.9_f32, 0.9] {
        let points = [
            Vector3::new(x - 0.05, 0.80, 0.0),
            Vector3::new(x - 0.04, 0.85, 0.0),
            Vector3::new(x + 0.04, 0.85, 0.0),
            Vector3::new(x + 0.05, 0.80, 0.0),
        ];
        for pair in points.windows(2) {
            let delta = pair[1] - pair[0];
            asset.add_surface(
                Primitive::Cylinder,
                (pair[0] + pair[1]) * 0.5,
                Vector3::new(0.016, delta.length(), 0.016),
                Quaternion::from_rotation_arc(Vector3::Y, delta.normalize()),
                Color::rgb(1.0, 1.0, 1.0),
                Surface::source_material(STEEL_RUST_ID, 1.0),
            );
        }
    }
}

/// Source eR(): rounded stuffed fabric, pinched ends, broad compression folds.
pub(super) fn sandbag_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    let mut m = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let size = Vector3::new(0.655, 0.193, 0.30);
    let half = size * 0.5;
    let radius = 0.073;
    let core = half - Vector3::splat(radius);
    let stations = |axis: Vector3| {
        let h = half.dot(axis.abs());
        [
            -h,
            -h + radius * 0.25,
            -h + radius * 0.62,
            -h + radius,
            0.0,
            h - radius,
            h - radius * 0.62,
            h - radius * 0.25,
            h,
        ]
    };
    for (n, u, v) in [
        (Vector3::X, Vector3::Y, Vector3::Z),
        (Vector3::NEG_X, Vector3::Z, Vector3::Y),
        (Vector3::Y, Vector3::Z, Vector3::X),
        (Vector3::NEG_Y, Vector3::X, Vector3::Z),
        (Vector3::Z, Vector3::X, Vector3::Y),
        (Vector3::NEG_Z, Vector3::Y, Vector3::X),
    ] {
        let uu = stations(u);
        let vv = stations(v);
        let start = m.vertices.len() as u16;
        for b in vv {
            for a in uu {
                let p = n * half.dot(n.abs()) + u * a + v * b;
                let q = p.clamp(-core, core);
                let normal = (p - q).normalize();
                let p = (q + normal * radius) / size;
                let end = (2.0 * p.x).abs();
                let noise =
                    (p.x * 37.0 + p.y * 17.0 + p.z * 21.0).sin() * (p.x * 13.0 - p.z * 27.0).cos();
                let mut position = p;
                position.z *= 1.0 - 0.22 * end.powf(2.5);
                position.y = (p.y + 0.5) * (1.0 - 0.30 * end.powi(3)) - 0.5;
                if p.y > 0.0 {
                    position.y += 0.075
                        * (p.x * std::f32::consts::PI).cos()
                        * (p.z * std::f32::consts::PI).cos();
                }
                position.y -= 0.035 * end * end;
                position += Vector3::new(0.009, 0.025, 0.015) * noise;
                let n = (normal * size
                    + Vector3::X * p.x.signum() * end.powi(2) * normal.y.max(0.0) * 0.07)
                    .normalize();
                let mut vertex = MeshVertex::new(position.to_array(), n.to_array());
                vertex.color = [0.94 + 0.06 * noise; 3];
                vertex.uv = [p.x + 0.5, p.z + 0.5];
                m.vertices.push(vertex);
            }
        }
        for r in 0..8 {
            for c in 0..8 {
                let a = start + r * 9 + c;
                let b = a + 1;
                let c = a + 9;
                let d = c + 1;
                m.indices.extend([a, b, c, b, d, c]);
            }
        }
    }
    m
}

fn sandbags(asset: &mut GeneratedAsset, seed: u32) {
    let bag = Color::srgb_hex(0x8c7d5e);
    let cloth = Surface::new(0.92, 0.0, 0.3, 8.0);
    for row in 0..5 {
        let count = if row % 2 == 0 { 6 } else { 5 };
        for col in 0..count {
            if row == 4 && col == 5 {
                continue;
            }
            let hash = ((seed.wrapping_mul(31) + row * 17 + col * 23) as f32 * 1.73).sin();
            let (x, z, w, d, yaw) = if row % 2 == 0 {
                (
                    (col / 2) as f32 * 0.655 - 0.655,
                    if col % 2 == 0 { -0.148 } else { 0.148 },
                    0.655,
                    0.30,
                    0.0,
                )
            } else {
                (
                    (col as f32 - 2.0) * 0.392,
                    0.0,
                    0.585,
                    0.385,
                    std::f32::consts::FRAC_PI_2,
                )
            };
            let h = 0.193 + hash * 0.008;
            let tint = 0.82 + 0.14 * hash;
            let at = Vector3::new(
                x + hash * 0.009,
                row as f32 * 0.18 + h * 0.5 - 0.004,
                z - hash * 0.008,
            );
            let rot = Quaternion::from_rotation_y(yaw + hash * 0.048);
            asset.add_surface(
                Primitive::CustomAM,
                at,
                Vector3::new(w, h, d),
                rot,
                Color::rgb(bag.0[0] * tint, bag.0[1] * tint, bag.0[2] * tint),
                cloth,
            );
            for side in [-1.0, 1.0] {
                asset.add_surface(
                    Primitive::CustomAG,
                    at + rot * Vector3::new(side * w * 0.495, -0.009, 0.0),
                    Vector3::new(0.014, 0.018, d * 0.54),
                    rot,
                    bag,
                    cloth,
                );
            }
        }
    }
}

fn cable_reel(asset: &mut GeneratedAsset) {
    for x in [-0.34, 0.34] {
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(x, 0.52, 0.0),
            Vector3::new(0.09, 0.78, 0.78),
            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
            WOOD,
            Surface::new(0.84, 0.02, 0.18, 15.0),
        );
    }
    asset.add_surface(
        Primitive::Cylinder,
        Vector3::new(0.0, 0.52, 0.0),
        Vector3::new(0.28, 0.52, 0.52),
        Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
        DARK,
        Surface::RUBBER,
    );
    for i in 0..4 {
        let y = 0.22 + i as f32 * 0.17;
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(0.0, y, 0.0),
            Vector3::new(0.25, 0.65, 0.65),
            Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
            RUBBER,
            Surface::RUBBER,
        );
    }
}

/// QA() source-inspired draped cover over four differently sized shipments.
/// Continuous indexed skin with an irregular hem, not a cuboid.
pub(super) fn tarp_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    const NX: usize = 22;
    const NZ: usize = 14;
    let mut m = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let height = |x: f32, z: f32| {
        let mut h = 0.3_f32;
        for (x0, x1, z0, z1, y) in [
            (-1.06, -0.12, -0.58, 0.58, 1.05),
            (-0.06, 1.06, -0.58, 0.12, 1.37),
            (0.02, 0.62, 0.16, 0.58, 0.79),
            (0.66, 1.06, 0.18, 0.56, 0.56),
        ] {
            let dist = (x0 - x)
                .max(0.0)
                .max(x - x1)
                .hypot((z0 - z).max(0.0).max(z - z1));
            h = h.max(y - 0.95 * dist - 0.9 * dist * dist);
        }
        h + 0.016 + 0.018 * (x * 23.0 + z * 7.0).sin() + 0.008 * (z * 31.0 - x * 5.0).sin()
    };
    for row in 0..=NZ {
        for col in 0..=NX {
            let x = -1.125 + 2.25 * col as f32 / NX as f32;
            let z = -0.645 + 1.29 * row as f32 / NZ as f32;
            m.vertices.push(
                MeshVertex::new([x, height(x, z), z], [0.0, 1.0, 0.0]).with_uv([x * 1.9, z * 1.9]),
            );
        }
    }
    for row in 0..NZ {
        for col in 0..NX {
            let a = (row * (NX + 1) + col) as u16;
            let b = a + 1;
            let c = a + (NX + 1) as u16;
            let d = c + 1;
            m.indices.extend([a, c, b, b, c, d]);
        }
    }
    let mut perimeter = vec![];
    for col in 0..NX {
        perimeter.push((col, 0, Vector3::NEG_Z));
    }
    for row in 0..NZ {
        perimeter.push((NX, row, Vector3::X));
    }
    for col in (1..=NX).rev() {
        perimeter.push((col, NZ, Vector3::Z));
    }
    for row in (1..=NZ).rev() {
        perimeter.push((0, row, Vector3::NEG_X));
    }
    const DEPTH: usize = 5;
    let base = m.vertices.len();
    for (index, &(col, row, n)) in perimeter.iter().enumerate() {
        let p = Vector3::from_array(m.vertices[row * (NX + 1) + col].position);
        for j in 1..=DEPTH {
            let t = j as f32 / DEPTH as f32;
            let wave = 0.035 * (index as f32 * 1.7).sin() + 0.025 * (index as f32 * 0.83).sin();
            let hem = 0.18 + 0.07 * (index as f32 * 0.55).sin();
            let q = Vector3::new(p.x, p.y + (hem - p.y) * (0.25 * t + 0.75 * t * t), p.z)
                + n * (0.025 + 0.06 * t + wave * t);
            m.vertices.push(
                MeshVertex::new(q.to_array(), n.to_array())
                    .with_uv([q.x * 1.9, q.z * 1.9 + (p.y - q.y) * 1.9]),
            );
        }
    }
    let idx = |i: usize, j: usize| {
        if j == 0 {
            (perimeter[i].1 * (NX + 1) + perimeter[i].0) as u16
        } else {
            (base + i * DEPTH + j - 1) as u16
        }
    };
    for i in 0..perimeter.len() {
        let next = (i + 1) % perimeter.len();
        for j in 0..DEPTH {
            let a = idx(i, j);
            let b = idx(next, j);
            let c = idx(i, j + 1);
            let d = idx(next, j + 1);
            m.indices.extend([a, b, c, b, d, c]);
        }
    }
    let mut normals = vec![Vector3::ZERO; m.vertices.len()];
    for &[a, b, c] in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = [a, b, c].map(usize::from);
        let [p, q, r] = [a, b, c].map(|k| Vector3::from_array(m.vertices[k].position));
        let n = (q - p).cross(r - p);
        for k in [a, b, c] {
            normals[k] += n;
        }
    }
    for (v, n) in m.vertices.iter_mut().zip(normals) {
        v.normal = n.try_normalize().unwrap_or(Vector3::Y).to_array();
    }
    m
}
fn tarp_cargo(asset: &mut GeneratedAsset, seed: u32) {
    let tarp = if seed.is_multiple_of(2) {
        Color::rgb(0.15, 0.20, 0.18)
    } else {
        Color::rgb(0.23, 0.20, 0.14)
    };
    for x in [-0.6, 0.6] {
        pallet(asset, x, 0.0, 0.0, 1.0);
    }
    asset.add_surface(
        Primitive::CustomAQ,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        tarp,
        Surface::new(0.92, 0.0, 0.3, 8.0),
    );
}

fn tire_stack(asset: &mut GeneratedAsset, seed: u32) {
    // Same lathed hollow tire geometry as the forklift, scaled to tv(.39,.25,.215).
    for i in 0..4 {
        let h = (seed as f32 + i as f32 * 1.9).sin();
        asset.add_surface(
            Primitive::CustomAH,
            Vector3::new(h * 0.018, i as f32 * 0.25, -h * 0.018),
            Vector3::new(0.39 / 0.33, 0.25 / 0.23, 0.39 / 0.33),
            Quaternion::from_rotation_y(h * 3.0),
            Color::rgb(0.042, 0.042, 0.042),
            Surface::source_material(44, 1.0),
        );
    }
}

/// Open tapered steel bin with angled walls, bottom and inner faces.
pub(super) fn dumpster_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    let mut m = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let mut face = |a: Vector3, b: Vector3, c: Vector3, d: Vector3| {
        let n = (b - a).cross(c - a).normalize();
        let k = m.vertices.len() as u16;
        m.vertices
            .extend([a, b, c, d].map(|p| MeshVertex::new(p.to_array(), n.to_array())));
        m.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    };
    let ring = |x: f32, y: f32, front: f32, back: f32| {
        [
            Vector3::new(-x, y, front),
            Vector3::new(x, y, front),
            Vector3::new(x, y, back),
            Vector3::new(-x, y, back),
        ]
    };
    let lo = ring(0.89, 0.20, 0.30, -0.44);
    let hi = ring(0.89, 1.12, 0.50, -0.50);
    let il = ring(0.868, 0.222, 0.282, -0.422);
    let ih = ring(0.868, 1.12, 0.478, -0.478);
    for i in 0..4 {
        let j = (i + 1) % 4;
        face(lo[i], lo[j], hi[j], hi[i]);
        face(il[j], il[i], ih[i], ih[j]);
        face(hi[i], hi[j], ih[j], ih[i]);
    }
    face(lo[3], lo[2], lo[1], lo[0]);
    face(il[0], il[1], il[2], il[3]);
    m
}

fn dumpster(asset: &mut GeneratedAsset, seed: u32) {
    let paint = Color::srgb_hex(0x435d3b);
    asset.add_surface(
        Primitive::CustomAN,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        paint,
        Surface::PAINTED_METAL,
    );
    for x in [-0.89, 0.89] {
        box_part(
            asset,
            Vector3::new(x, 1.12, 0.0),
            Vector3::new(0.05, 0.045, 1.04),
            paint,
            Surface::PAINTED_METAL,
        );
        for z in [-0.22, 0.14] {
            box_part(
                asset,
                Vector3::new(x, 0.66, z),
                Vector3::new(0.03, 0.84, 0.05),
                paint,
                Surface::PAINTED_METAL,
            );
        }
        box_part(
            asset,
            Vector3::new(x, 0.93, 0.0),
            Vector3::new(0.04, 0.1, 0.84),
            paint,
            Surface::STEEL,
        );
    }
    for z in [-0.5, 0.5] {
        box_part(
            asset,
            Vector3::new(0.0, 1.12, z),
            Vector3::new(1.82, 0.045, 0.05),
            paint,
            Surface::PAINTED_METAL,
        );
    }
    for x in [-0.6, -0.2, 0.2, 0.6] {
        for (z0, z1) in [(0.322, 0.512), (-0.456, -0.512)] {
            let a = Vector3::new(x, 0.23, z0);
            let b = Vector3::new(x, 1.08, z1);
            let delta = b - a;
            asset.add_surface(
                Primitive::CustomAG,
                (a + b) * 0.5,
                Vector3::new(0.055, delta.length(), 0.03),
                Quaternion::from_rotation_arc(Vector3::Y, delta.normalize()),
                paint,
                Surface::PAINTED_METAL,
            );
        }
    }
    // One closed and one open lid, both hinged along the back rim.
    for (x, angle) in [(-0.45, 0.0), (0.45, -std::f32::consts::FRAC_PI_2 - 0.10)] {
        let rot = Quaternion::from_rotation_x(angle);
        let origin = Vector3::new(x, 1.165, -0.52);
        asset.add_surface(
            Primitive::CustomAG,
            origin + rot * Vector3::new(0.0, 0.005, 0.535),
            Vector3::new(0.885, 0.065, 1.07),
            rot,
            DARK,
            Surface::RUBBER,
        );
        for rib in [-0.26, 0.26] {
            asset.add_surface(
                Primitive::CustomAG,
                origin + rot * Vector3::new(rib, 0.046, 0.535),
                Vector3::new(0.07, 0.016, 0.91),
                rot,
                DARK,
                Surface::RUBBER,
            );
        }
        asset.add_surface(
            Primitive::CustomAG,
            origin + rot * Vector3::new(0.0, 0.045, 1.06),
            Vector3::new(0.30, 0.035, 0.05),
            rot,
            DARK,
            Surface::RUBBER,
        );
    }
    for (x, y, z, scale) in [
        (0.45, 0.93, 0.05, 1.0),
        (0.66, 0.90, -0.24, 0.8),
        (0.22, 0.86, -0.20, 0.85),
    ] {
        asset.add_surface(
            Primitive::CustomAM,
            Vector3::new(x, y, z),
            Vector3::new(0.46, 0.4, 0.42) * scale,
            Quaternion::from_rotation_y(seed as f32 * 0.37 + x),
            DARK,
            Surface::RUBBER,
        );
    }
    for x in [-0.7, 0.7] {
        for z in [-0.3, 0.17] {
            box_part(
                asset,
                Vector3::new(x, 0.194, z),
                Vector3::new(0.13, 0.012, 0.11),
                STEEL,
                Surface::STEEL,
            );
            for dz in [-0.034, 0.034] {
                box_part(
                    asset,
                    Vector3::new(x + 0.018, 0.13, z + dz),
                    Vector3::new(0.05, 0.12, 0.008),
                    STEEL,
                    Surface::STEEL,
                );
            }
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(x + 0.035, 0.08, z),
                Vector3::new(0.16, 0.045, 0.16),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                RUBBER,
                Surface::RUBBER,
            );
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(x + 0.035, 0.08, z),
                Vector3::new(0.07, 0.05, 0.07),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                STEEL,
                Surface::STEEL,
            );
        }
    }
}

fn toolbox_cart(asset: &mut GeneratedAsset, seed: u32) {
    let paint = Color::srgb_hex(0xaa3029);
    asset.add_surface(
        Primitive::CustomAG,
        Vector3::new(0.04, 0.455, 0.0),
        Vector3::new(0.74, 0.66, 0.46),
        Quaternion::IDENTITY,
        paint,
        Surface::PAINTED_METAL,
    );
    let mut top = 0.755;
    for (i, h) in [0.075, 0.075, 0.10, 0.13, 0.19].into_iter().enumerate() {
        let offset = if i == 1 + seed as usize % 3 {
            0.05
        } else {
            0.0
        };
        box_part(
            asset,
            Vector3::new(0.04, top - h * 0.5, 0.239 + offset),
            Vector3::new(0.69, h - 0.01, 0.014),
            paint,
            Surface::PAINTED_METAL,
        );
        box_part(
            asset,
            Vector3::new(0.04, top - 0.02, 0.254 + offset),
            Vector3::new(0.65, 0.016, 0.016),
            STEEL,
            Surface::STEEL,
        );
        top -= h;
    }
    box_part(
        asset,
        Vector3::new(0.04, 0.788, 0.0),
        Vector3::new(0.70, 0.006, 0.42),
        RUBBER,
        Surface::RUBBER,
    );
    for x in [-0.26, 0.34] {
        for z in [-0.17, 0.17] {
            box_part(
                asset,
                Vector3::new(x, 0.08, z),
                Vector3::new(0.05, 0.08, 0.055),
                STEEL,
                Surface::STEEL,
            );
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(x, 0.05, z),
                Vector3::new(0.10, 0.03, 0.10),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                RUBBER,
                Surface::RUBBER,
            );
        }
    }
    tube(
        asset,
        &[
            Vector3::new(-0.33, 0.56, -0.17),
            Vector3::new(-0.43, 0.73, -0.17),
            Vector3::new(-0.43, 0.73, 0.17),
            Vector3::new(-0.33, 0.56, 0.17),
        ],
        0.012,
        STEEL,
        Surface::STEEL,
    );
}

fn gas_cylinders(asset: &mut GeneratedAsset, seed: u32) {
    let gray = Color::srgb_hex(0x60686b);
    let colors = [
        Color::srgb_hex(0xb7392e),
        WHITE,
        Color::srgb_hex(0x385b85),
        YELLOW,
        gray,
    ];
    box_part(
        asset,
        Vector3::new(0.0, 0.008, 0.0),
        Vector3::new(0.9, 0.016, 0.5),
        DARK,
        Surface::STEEL,
    );
    for x in [-0.43, 0.43] {
        box_part(
            asset,
            Vector3::new(x, 0.585, -0.225),
            Vector3::new(0.04, 1.14, 0.04),
            DARK,
            Surface::STEEL,
        );
        for y in [0.3, 1.06] {
            box_part(
                asset,
                Vector3::new(x, y, -0.01),
                Vector3::new(0.036, 0.036, 0.43),
                DARK,
                Surface::STEEL,
            );
        }
        box_part(
            asset,
            Vector3::new(x, 0.16, 0.19),
            Vector3::new(0.036, 0.32, 0.036),
            DARK,
            Surface::STEEL,
        );
    }
    for y in [0.45, 1.06] {
        box_part(
            asset,
            Vector3::new(0.0, y, -0.225),
            Vector3::new(0.9, 0.04, 0.036),
            DARK,
            Surface::STEEL,
        );
    }
    for i in 0..3 {
        let x = (i as f32 - 1.0) * 0.272;
        let cap = colors[(seed as usize + i * 2) % colors.len()];
        cylinder(
            asset,
            Vector3::new(x, 0.62, 0.015),
            0.115,
            1.22,
            gray,
            Surface::PAINTED_METAL,
        );
        asset.add_surface(
            Primitive::Sphere,
            Vector3::new(x, 1.235, 0.015),
            Vector3::new(0.230, 0.36, 0.230),
            Quaternion::IDENTITY,
            cap,
            Surface::PAINTED_METAL,
        );
        cylinder(
            asset,
            Vector3::new(x, 1.50, 0.015),
            0.052,
            0.15,
            DARK,
            Surface::STEEL,
        );
        cylinder(
            asset,
            Vector3::new(x, 1.58, 0.015),
            0.026,
            0.02,
            DARK,
            Surface::STEEL,
        );
    }
    box_part(
        asset,
        Vector3::new(0.0, 0.76, -0.245),
        Vector3::new(0.3, 0.2, 0.004),
        YELLOW,
        Surface::PAINTED_METAL,
    );
    for i in 0..18 {
        let x = -0.425 + i as f32 * 0.05;
        asset.add_surface(
            Primitive::CustomAK,
            Vector3::new(x, 1.045, 0.215),
            Vector3::new(0.09, 0.1, 0.10),
            Quaternion::from_rotation_y(if i % 2 == 0 {
                0.0
            } else {
                std::f32::consts::FRAC_PI_2
            }),
            STEEL,
            Surface::STEEL,
        );
    }
}

fn pipe_stack(asset: &mut GeneratedAsset, seed: u32) {
    for row in 0..3 {
        let count = 4 - row;
        for i in 0..count {
            let x = (i as f32 - (count as f32 - 1.0) * 0.5) * 0.37;
            let y = 0.22 + row as f32 * 0.34;
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(x, y, 0.0),
                Vector3::new(0.17, 2.1, 0.17),
                Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                if seed.is_multiple_of(2) {
                    STEEL
                } else {
                    Color::rgb(0.37, 0.34, 0.29)
                },
                Surface::STEEL,
            );
        }
    }
}

/// Source nR() mixed carton arrangement, including the hollow open carton.
pub(super) fn cardboard_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::MeshSource;
    let mut mesh = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    for (index, (x, y, z, w, h, d, yaw, roll)) in [
        (-0.23, 0.0, -0.16, 0.50, 0.38, 0.44, -0.04, 0.0),
        (0.26, 0.0, -0.17, 0.42, 0.33, 0.40, 0.07, 0.0),
        (-0.24, 0.38, -0.15, 0.46, 0.28, 0.40, -0.12, 0.0),
        (-0.26, 0.565, -0.16, 0.30, 0.16, 0.24, 0.25, -0.09),
        (0.06, 0.105, 0.20, 0.36, 0.26, 0.30, -0.12, 0.62),
    ]
    .into_iter()
    .enumerate()
    {
        let rot = Quaternion::from_rotation_y(yaw) * Quaternion::from_rotation_x(roll);
        let origin = Vector3::new(x, y, z);
        let shade = 0.81 + index as f32 * 0.032;
        mesh_board(
            &mut mesh,
            origin + rot * Vector3::Y * h * 0.5,
            Vector3::new(w, h, d),
            rot,
            shade,
        );
        mesh_board(
            &mut mesh,
            origin + rot * Vector3::new(0.0, h + 0.001, 0.0),
            Vector3::new(0.045, 0.002, d),
            rot,
            shade * 0.74,
        );
        for side in [-1.0, 1.0] {
            mesh_board(
                &mut mesh,
                origin + rot * Vector3::new(0.0, h * 0.78, side * (d * 0.5 + 0.001)),
                Vector3::new(0.045, h * 0.43, 0.002),
                rot,
                shade * 0.74,
            );
        }
    }
    let origin = Vector3::new(0.27, 0.33, -0.18);
    let (w, h, d) = (0.33, 0.26, 0.32);
    let rot = Quaternion::from_rotation_y(0.17);
    let mut part = |p: Vector3, s: Vector3, r: Quaternion, shade: f32| {
        mesh_board(&mut mesh, origin + rot * p, s, rot * r, shade)
    };
    part(
        Vector3::Y * 0.004,
        Vector3::new(w, 0.008, d),
        Quaternion::IDENTITY,
        0.65,
    );
    for side in [-1.0, 1.0] {
        part(
            Vector3::new(side * w * 0.5, h * 0.5, 0.0),
            Vector3::new(0.006, h, d),
            Quaternion::IDENTITY,
            0.92,
        );
        part(
            Vector3::new(0.0, h * 0.5, side * d * 0.5),
            Vector3::new(w, h, 0.006),
            Quaternion::IDENTITY,
            0.88,
        );
        let q = Quaternion::from_rotation_x(side * 0.55);
        part(
            Vector3::new(0.0, h, side * d * 0.5) + q * Vector3::new(0.0, 0.0, side * 0.07),
            Vector3::new(w, 0.006, 0.14),
            q,
            0.89,
        );
    }
    mesh
}
fn cardboard(asset: &mut GeneratedAsset, seed: u32) {
    let tone = 0.9 + 0.08 * (seed as f32 * 0.73).sin();
    asset.add_surface(
        Primitive::CustomAR,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        Color::rgb(CRATE.0[0] * tone, CRATE.0[1] * tone, CRATE.0[2] * tone),
        Surface::new(0.88, 0.01, 0.08, 14.0),
    );
}

fn cone(asset: &mut GeneratedAsset, _seed: u32) {
    use super::source_materials::{PLASTIC_GREY_ID, PLASTIC_RED_ID, RUBBER_ID};
    box_part(
        asset,
        Vector3::new(0.0, 0.015, 0.0),
        Vector3::new(0.36, 0.03, 0.36),
        Color::rgb(0.9, 0.9, 0.9),
        Surface::source_material(RUBBER_ID, 0.36),
    );
    // jA() overrides the material color with sRGB #c24f1a and #c9c9c2.
    // Ratios below replace the material table's base linear RGB.
    for (mesh, material, tint) in [
        (
            Primitive::CustomAA,
            PLASTIC_RED_ID,
            Color::rgb(1.994395, 5.7062435, 1.0),
        ),
        (
            Primitive::CustomAB,
            PLASTIC_GREY_ID,
            Color::rgb(8.301274, 7.470235, 6.085116),
        ),
    ] {
        asset.add_surface(
            mesh,
            Vector3::ZERO,
            Vector3::ONE,
            Quaternion::IDENTITY,
            tint,
            Surface::source_material(material, 1.0),
        );
    }
}

fn sign_post(asset: &mut GeneratedAsset, kind: SignKind, seed: u32) {
    // z3(): galvanized square post, thin aluminium plates, printed front
    // faces, backing brackets and four front-facing fasteners.
    let galv = Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0);
    let silver = Color::rgb(0.68, 0.70, 0.71);
    box_part(
        asset,
        Vector3::new(0.0, 0.03, 0.0),
        Vector3::new(0.3, 0.07, 0.3),
        CONCRETE,
        Surface::CONCRETE,
    );
    for (y, size) in [
        (1.2, Vector3::new(0.05, 2.38, 0.05)),
        (2.395, Vector3::new(0.058, 0.012, 0.058)),
        (0.07, Vector3::new(0.13, 0.012, 0.13)),
    ] {
        box_part(asset, Vector3::Y * y, size, Color::rgb(1.0, 1.0, 1.0), galv);
    }
    let mut sign = GeneratedAsset::default();
    let slot = match kind {
        SignKind::Voltage => 22.0,
        SignKind::NoEntry => 23.0,
        SignKind::Berth => 24.0,
        SignKind::General => 25.0,
    };
    for (y, h) in [(2.02, 0.6), (1.56, 0.22)] {
        box_part(
            &mut sign,
            Vector3::new(0.0, y, 0.031),
            Vector3::new(0.6, h, 0.004),
            silver,
            Surface::STEEL,
        );
    }
    let paint = match kind {
        SignKind::Voltage | SignKind::General => Color::srgb_hex(0xdeac1e),
        _ => Color::srgb_hex(0xe2dfd5),
    };
    box_part(
        &mut sign,
        Vector3::new(0.0, 2.02, 0.034),
        Vector3::new(0.58, 0.58, 0.002),
        paint,
        Surface::new(0.65, 0.05, 0.0, slot),
    );
    box_part(
        &mut sign,
        Vector3::new(0.0, 1.56, 0.034),
        Vector3::new(0.58, 0.2, 0.002),
        WHITE,
        Surface::new(0.65, 0.05, 0.0, slot + 4.0),
    );
    for y in [1.85, 2.2, 1.56] {
        box_part(
            &mut sign,
            Vector3::new(0.0, y, 0.024),
            Vector3::new(0.5, 0.03, 0.012),
            silver,
            galv,
        );
        box_part(
            &mut sign,
            Vector3::new(0.0, y, -0.002),
            Vector3::new(0.09, 0.04, 0.07),
            silver,
            galv,
        );
    }
    for x in [-0.26, 0.26] {
        for y in [1.76, 2.28] {
            sign.add_surface(
                Primitive::Cylinder,
                Vector3::new(x, y, 0.0365),
                Vector3::new(0.016, 0.004, 0.016),
                Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2),
                silver,
                galv,
            );
        }
    }
    asset.append(
        &sign,
        Matrix4x4::from_quat(Quaternion::from_rotation_z(
            (seed as f32 % 5.0 - 2.0) * 0.006,
        )),
    );
}

fn bollard(asset: &mut GeneratedAsset) {
    // Source I3(): a 166mm yellow steel safety post, not a concrete cube
    // with an oversized dark cap. Bands are part of the round silhouette.
    let yellow = Color::srgb_hex(0xe4ae25);
    let bands = [0.012, 0.3, 0.6, 0.69, 0.78, 0.87, 0.955];
    for pair in bands.windows(2) {
        let mid = (pair[0] + pair[1]) * 0.5;
        let color = if (0.6..0.69).contains(&mid) || (0.78..0.87).contains(&mid) {
            DARK
        } else {
            yellow
        };
        cylinder(
            asset,
            Vector3::new(0.0, mid, 0.0),
            0.083,
            pair[1] - pair[0],
            color,
            Surface::PAINTED_METAL,
        );
    }
    asset.add_surface(
        Primitive::Sphere,
        Vector3::new(0.0, 0.955, 0.0),
        Vector3::new(0.166, 0.0913, 0.166),
        Quaternion::IDENTITY,
        yellow,
        Surface::PAINTED_METAL,
    );
    box_part(
        asset,
        Vector3::new(0.0, 0.006, 0.0),
        Vector3::new(0.17, 0.012, 0.17),
        STEEL,
        Surface::STEEL,
    );
    cylinder(
        asset,
        Vector3::new(0.0, 0.022, 0.0),
        0.089,
        0.02,
        yellow,
        Surface::PAINTED_METAL,
    );
    for x in [-0.066, 0.066] {
        for z in [-0.066, 0.066] {
            cylinder(
                asset,
                Vector3::new(x, 0.017, z),
                0.011,
                0.012,
                STEEL,
                Surface::STEEL,
            );
        }
    }
}

fn generator(asset: &mut GeneratedAsset, seed: u32) {
    let paint = Color::rgb(0.27, 0.31, 0.30);
    box_part(
        asset,
        Vector3::new(0.0, 0.70, 0.0),
        Vector3::new(2.05, 1.32, 1.05),
        paint,
        Surface::PAINTED_METAL,
    );
    box_part(
        asset,
        Vector3::new(0.0, 1.39, 0.0),
        Vector3::new(2.10, 0.08, 1.10),
        DARK,
        Surface::STEEL,
    );
    for x in [-0.68, -0.45, -0.22, 0.01, 0.24, 0.47, 0.70] {
        box_part(
            asset,
            Vector3::new(x, 0.75, 0.536),
            Vector3::new(0.045, 0.72, 0.025),
            DARK,
            Surface::STEEL,
        );
    }
    for x in [-0.76, 0.76] {
        cylinder(
            asset,
            Vector3::new(x, 0.18, 0.0),
            0.16,
            0.15,
            RUBBER,
            Surface::RUBBER,
        );
    }
    cylinder(
        asset,
        Vector3::new(0.77, 1.52, -0.22),
        0.06,
        0.32,
        STEEL,
        Surface::STEEL,
    );
    if seed.is_multiple_of(2) {
        box_part(
            asset,
            Vector3::new(-0.60, 1.05, 0.55),
            Vector3::new(0.30, 0.22, 0.025),
            YELLOW,
            Surface::PAINTED_METAL,
        );
    }
}

fn tube(
    asset: &mut GeneratedAsset,
    points: &[Vector3],
    radius: f32,
    color: Color,
    surface: Surface,
) {
    for pair in points.windows(2) {
        let delta = pair[1] - pair[0];
        if delta.length_squared() > 1e-9 {
            asset.add_surface(
                Primitive::Cylinder,
                (pair[0] + pair[1]) * 0.5,
                Vector3::new(radius * 2.0, delta.length(), radius * 2.0),
                Quaternion::from_rotation_arc(Vector3::Y, delta.normalize()),
                color,
                surface,
            );
        }
    }
}

/// D3(): two downward-tilted work lamps on a telescoping aluminium tripod.
fn floodlight(asset: &mut GeneratedAsset, seed: u32) {
    let silver = Color::rgb(0.68, 0.70, 0.71);
    let galv = Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0);
    for (y, r, h) in [(0.75, 0.021, 1.1), (1.6, 0.016, 0.9)] {
        cylinder(asset, Vector3::Y * y, r, h, silver, galv);
    }
    for (y, r, h) in [(1.3, 0.03, 0.06), (0.82, 0.032, 0.07), (0.36, 0.03, 0.05)] {
        cylinder(asset, Vector3::Y * y, r, h, DARK, Surface::STEEL);
    }
    tube(
        asset,
        &[Vector3::new(0.03, 1.3, 0.0), Vector3::new(0.085, 1.3, 0.0)],
        0.008,
        DARK,
        Surface::STEEL,
    );
    box_part(
        asset,
        Vector3::new(0.09, 1.3, 0.0),
        Vector3::new(0.02, 0.03, 0.05),
        DARK,
        Surface::STEEL,
    );
    for i in 0..3 {
        let v = i as f32 * std::f32::consts::TAU / 3.0 + 0.5;
        let (s, c) = v.sin_cos();
        tube(
            asset,
            &[
                Vector3::new(c * 0.035, 0.82, s * 0.035),
                Vector3::new(c * 0.5, 0.025, s * 0.5),
            ],
            0.013,
            silver,
            galv,
        );
        tube(
            asset,
            &[
                Vector3::new(c * 0.03, 0.36, s * 0.03),
                Vector3::new(c * 0.3, 0.37, s * 0.3),
            ],
            0.008,
            silver,
            galv,
        );
        asset.add_surface(
            Primitive::Sphere,
            Vector3::new(c * 0.5, 0.02, s * 0.5),
            Vector3::splat(0.056),
            Quaternion::IDENTITY,
            DARK,
            Surface::RUBBER,
        );
    }
    box_part(
        asset,
        Vector3::new(0.0, 2.03, 0.0),
        Vector3::new(0.05, 0.04, 0.72),
        DARK,
        Surface::STEEL,
    );
    for side in [-1.0, 1.0] {
        let mut lamp = GeneratedAsset::default();
        box_part(
            &mut lamp,
            Vector3::new(0.06, 0.02, 0.0),
            Vector3::new(0.075, 0.24, 0.32),
            YELLOW,
            Surface::PAINTED_METAL,
        );
        lamp.emissive(
            Primitive::Box,
            Vector3::new(0.0985, 0.02, 0.0),
            Vector3::new(0.001, 0.20, 0.28),
            Color::srgb_hex(0xfff1dc),
            10.0,
        );
        for z in [-0.157, 0.157] {
            box_part(
                &mut lamp,
                Vector3::new(0.1, 0.02, z),
                Vector3::new(0.012, 0.25, 0.012),
                DARK,
                Surface::STEEL,
            );
        }
        for y in [-0.103, 0.143] {
            box_part(
                &mut lamp,
                Vector3::new(0.1, y, 0.0),
                Vector3::new(0.012, 0.012, 0.33),
                DARK,
                Surface::STEEL,
            );
        }
        for i in -3..=3 {
            box_part(
                &mut lamp,
                Vector3::new(0.008, 0.02, i as f32 * 0.043),
                Vector3::new(0.035, 0.2, 0.006),
                DARK,
                Surface::STEEL,
            );
        }
        tube(
            &mut lamp,
            &[
                Vector3::new(0.05, 0.14, -0.1),
                Vector3::new(0.05, 0.2, -0.06),
                Vector3::new(0.05, 0.2, 0.06),
                Vector3::new(0.05, 0.14, 0.1),
            ],
            0.008,
            YELLOW,
            Surface::PAINTED_METAL,
        );
        asset.append(
            &lamp,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(-side * 0.12) * Quaternion::from_rotation_z(-0.22),
                Vector3::new(0.03, 2.03, side * 0.2),
            ),
        );
    }
    let mut random = super::source_random::SourceRandom::new(seed + 3);
    let u = random.next_bits() as f32 / u32::MAX as f32 * std::f32::consts::TAU;
    let (f, h) = u.sin_cos();
    let cable = [
        [0., 2., 0.03],
        [-0.03, 1.7, 0.04],
        [0.035, 1.25, 0.02],
        [-0.03, 0.9, 0.03],
        [0.05, 0.5, 0.06],
        [0.12, 0.08, 0.1],
        [0.25, 0.012, 0.16],
        [0.3 + h * 0.3, 0.012, 0.2 + f * 0.3],
        [0.2 + h * 0.75 - f * 0.2, 0.012, 0.1 + f * 0.75 + h * 0.2],
        [h * 1.2, 0.012, f * 1.2],
    ];
    tube(
        asset,
        &cable.map(Vector3::from_array),
        0.011,
        DARK,
        Surface::RUBBER,
    );
    rotated_box(
        asset,
        Vector3::new(h * 1.24, 0.026, f * 1.24),
        Vector3::new(0.09, 0.05, 0.06),
        -u,
        YELLOW,
        Surface::PAINTED_METAL,
    );
}

fn pedestal(asset: &mut GeneratedAsset) {
    // lv(): low cable junction pedestal on a narrow concrete plinth.
    box_part(
        asset,
        Vector3::new(0.0, 0.06, 0.0),
        Vector3::new(0.7, 0.12, 0.5),
        CONCRETE,
        Surface::CONCRETE,
    );
    box_part(
        asset,
        Vector3::new(0.0, 0.57, 0.0),
        Vector3::new(0.55, 0.9, 0.3),
        STEEL,
        Surface::PAINTED_METAL,
    );
    box_part(
        asset,
        Vector3::new(0.0, 1.03, 0.0),
        Vector3::new(0.5, 0.03, 0.34),
        DARK,
        Surface::STEEL,
    );
    for i in 0..5 {
        asset.add_surface(
            Primitive::Box,
            Vector3::new((i as f32 - 2.0) * 0.06, 0.8, 0.156),
            Vector3::new(0.035, 0.12, 0.01),
            Quaternion::from_rotation_z(-0.35),
            YELLOW,
            Surface::PAINTED_METAL,
        );
    }
}

fn jerry_can(asset: &mut GeneratedAsset, seed: u32) {
    let paint = if seed.is_multiple_of(2) {
        Color::srgb_hex(0x656a3b)
    } else {
        Color::srgb_hex(0x62663c)
    };
    asset.add_surface(
        Primitive::CustomAG,
        Vector3::new(0.0, 0.18, 0.0),
        Vector3::new(0.336, 0.36, 0.156),
        Quaternion::IDENTITY,
        paint,
        Surface::PAINTED_METAL,
    );
    for side in [-1.0, 1.0] {
        let z = side * 0.08;
        for y in [0.065, 0.265] {
            box_part(
                asset,
                Vector3::new(-0.025, y, z),
                Vector3::new(0.24, 0.016, 0.007),
                paint,
                Surface::PAINTED_METAL,
            );
        }
        for x in [-0.145, 0.095] {
            box_part(
                asset,
                Vector3::new(x, 0.165, z),
                Vector3::new(0.016, 0.2, 0.007),
                paint,
                Surface::PAINTED_METAL,
            );
        }
        for angle in [-0.695, 0.695] {
            asset.add_surface(
                Primitive::CustomAG,
                Vector3::new(-0.025, 0.165, z),
                Vector3::new(0.292, 0.018, 0.008),
                Quaternion::from_rotation_z(angle),
                paint,
                Surface::PAINTED_METAL,
            );
        }
    }
    for z in [-0.042, 0.0, 0.042] {
        tube(
            asset,
            &[
                Vector3::new(-0.135, 0.35, z),
                Vector3::new(-0.125, 0.42, z),
                Vector3::new(-0.09, 0.44, z),
                Vector3::new(-0.02, 0.44, z),
                Vector3::new(0.01, 0.42, z),
                Vector3::new(0.02, 0.35, z),
            ],
            0.0105,
            paint,
            Surface::PAINTED_METAL,
        );
    }
    tube(
        asset,
        &[Vector3::new(0.1, 0.33, 0.0), Vector3::new(0.13, 0.395, 0.0)],
        0.03,
        paint,
        Surface::PAINTED_METAL,
    );
    tube(
        asset,
        &[
            Vector3::new(0.13, 0.395, 0.0),
            Vector3::new(0.145, 0.422, 0.0),
        ],
        0.036,
        DARK,
        Surface::STEEL,
    );
}

fn cage_paint(color: CageColor) -> Color {
    match color {
        CageColor::Red => Color::rgb(0.68, 0.12, 0.09),
        CageColor::Blue => Color::rgb(0.10, 0.25, 0.46),
        CageColor::Orange => Color::rgb(0.78, 0.31, 0.08),
    }
}

fn small_cage(asset: &mut GeneratedAsset, color: CageColor, _seed: u32) {
    // Qa(): low open bin with painted walls, fork channels and visible contents.
    let paint = cage_paint(color);
    for x in [-0.36, 0.36] {
        box_part(
            asset,
            Vector3::new(x, 0.05, 0.0),
            Vector3::new(0.09, 0.1, 0.8),
            paint,
            Surface::PAINTED_METAL,
        );
    }
    box_part(
        asset,
        Vector3::new(0.0, 0.12, 0.0),
        Vector3::new(1.1, 0.04, 0.8),
        paint,
        Surface::PAINTED_METAL,
    );
    for z in [-0.385, 0.385] {
        box_part(
            asset,
            Vector3::new(0.0, 0.425, z),
            Vector3::new(1.1, 0.65, 0.03),
            paint,
            Surface::PAINTED_METAL,
        );
    }
    for x in [-0.535, 0.535] {
        box_part(
            asset,
            Vector3::new(x, 0.425, 0.0),
            Vector3::new(0.03, 0.65, 0.8),
            paint,
            Surface::PAINTED_METAL,
        );
    }
    for x in [-0.53, 0.53] {
        for z in [-0.38, 0.38] {
            box_part(
                asset,
                Vector3::new(x, 0.375, z),
                Vector3::new(0.06, 0.75, 0.06),
                paint,
                Surface::PAINTED_METAL,
            );
        }
    }
    box_part(
        asset,
        Vector3::new(0.0, 0.53, 0.0),
        Vector3::new(1.02, 0.04, 0.72),
        DARK,
        Surface::STEEL,
    );
    for i in 0..12 {
        let f = (i as f32 * 0.618).fract();
        let p = (i as f32 * 0.37).fract();
        asset.add_surface(
            Primitive::Box,
            Vector3::new(
                (f - 0.5) * 0.8,
                0.59 + (i % 3) as f32 * 0.03,
                (p - 0.5) * 0.55,
            ),
            Vector3::new(0.16, 0.11, 0.1),
            Quaternion::from_euler(EulerRot::XYZ, p, f * 3.0, f),
            STEEL,
            Surface::STEEL,
        );
    }
}

fn chain_cage(asset: &mut GeneratedAsset, color: CageColor, seed: u32) {
    // Ka(): open-top chain-link scrap cage, no solid lid or door block.
    let paint = cage_paint(color);
    box_part(
        asset,
        Vector3::new(0.0, 0.13, 0.0),
        Vector3::new(2.2, 0.05, 1.2),
        DARK,
        Surface::STEEL,
    );
    for x in [-0.85, 0.85] {
        box_part(
            asset,
            Vector3::new(x, 0.05, 0.0),
            Vector3::new(0.1, 0.1, 1.2),
            paint,
            Surface::PAINTED_METAL,
        );
    }
    for x in [-1.065, 1.065] {
        for z in [-0.565, 0.565] {
            box_part(
                asset,
                Vector3::new(x, 0.675, z),
                Vector3::new(0.07, 1.15, 0.07),
                paint,
                Surface::PAINTED_METAL,
            );
        }
    }
    let galv = Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0);
    let lattice = |asset: &mut GeneratedAsset, pos: Vector3, width: f32, yaw: f32| {
        let height = 1.0 / 1.93;
        asset.add_surface(
            Primitive::CustomAD,
            pos - Vector3::Y * 0.06 * height,
            Vector3::new(width / 2.92, height, 1.0),
            Quaternion::from_rotation_y(yaw),
            Color::rgb(1.0, 1.0, 1.0),
            galv,
        );
    };
    for z in [-0.57, 0.57] {
        box_part(
            asset,
            Vector3::new(0.0, 1.22, z),
            Vector3::new(2.2, 0.06, 0.06),
            paint,
            Surface::PAINTED_METAL,
        );
        box_part(
            asset,
            Vector3::new(0.0, 0.62, z),
            Vector3::new(2.2, 0.05, 0.05),
            paint,
            Surface::PAINTED_METAL,
        );
        lattice(asset, Vector3::new(0.0, 0.15, z), 2.06, 0.0);
    }
    for x in [-1.07, 1.07] {
        box_part(
            asset,
            Vector3::new(x, 1.22, 0.0),
            Vector3::new(0.06, 0.06, 1.2),
            paint,
            Surface::PAINTED_METAL,
        );
        lattice(
            asset,
            Vector3::new(x, 0.15, 0.0),
            1.06,
            std::f32::consts::FRAC_PI_2,
        );
    }
    for i in 0..14 {
        let f = (i as f32 * 0.618 + seed as f32 * 0.37).fract();
        let g = (i as f32 * 0.414 + seed as f32 * 0.11).fract();
        let len = 1.5 + g * 0.9;
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(-0.85 + f * 1.3, 0.16 + len * 0.48, -0.4 + g * 0.8),
            Vector3::new(0.028, len, 0.028),
            Quaternion::from_euler(EulerRot::XYZ, 0.1 * (g - 0.5), 0.0, 0.28 * (f - 0.3)),
            if i % 3 == 0 { RUST } else { STEEL },
            Surface::STEEL,
        );
    }
    for i in 0..6 {
        let f = (i as f32 * 0.37 + seed as f32 * 0.2).fract();
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(
                0.65 + (f - 0.5) * 0.3,
                0.22 + i as f32 * 0.05,
                (f - 0.5) * 0.7,
            ),
            Vector3::new(0.07, 0.42, 0.07),
            Quaternion::from_euler(EulerRot::XYZ, std::f32::consts::FRAC_PI_2 + f, f * 3.0, 0.2),
            RUST,
            Surface::STEEL,
        );
    }
}

fn racking(asset: &mut GeneratedAsset) {
    for x in [-1.1, 1.1] {
        box_part(
            asset,
            Vector3::new(x, 0.04, 0.0),
            Vector3::new(0.1, 0.08, 0.7),
            WOOD_DARK,
            WOOD_SURFACE,
        );
    }
    for i in 0..9 {
        let tier = if i < 5 { 0 } else { 1 };
        let col = if tier == 0 { i } else { i - 5 };
        let rotation = Quaternion::from_rotation_y(0.01 * (i as f32 - 4.0))
            * Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2);
        asset.add_surface(
            Primitive::Cylinder,
            Vector3::new(
                (i % 3) as f32 * 0.06 - 0.06,
                0.1 + tier as f32 * 0.03,
                (col as f32 - if tier == 0 { 2.0 } else { 1.5 }) * 0.045 + tier as f32 * 0.02,
            ),
            Vector3::new(0.032, 3.4 + (i % 3) as f32 * 0.12, 0.032),
            rotation,
            if i % 2 == 0 { RUST } else { STEEL },
            Surface::STEEL,
        );
    }
    for i in (0..9).step_by(3) {
        box_part(
            asset,
            Vector3::new(1.72, 0.11, (i as f32 - 4.0) * 0.02),
            Vector3::new(0.07, 0.05, 0.03),
            RUST,
            Surface::STEEL,
        );
    }
}

/// Source e0() extruded rubber wheel chock, with an actual wedge silhouette.
pub(super) fn wheel_chock_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    let profile = [
        [-0.16, 0.0],
        [0.16, 0.0],
        [0.16, 0.05],
        [-0.1, 0.19],
        [-0.16, 0.19],
    ];
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    let mut tri = |a: Vector3, b: Vector3, c: Vector3| {
        let n = (b - a).cross(c - a).normalize();
        let start = mesh.vertices.len() as u16;
        mesh.vertices
            .extend([a, b, c].map(|p| MeshVertex::new(p.to_array(), n.to_array())));
        mesh.indices.extend([start, start + 1, start + 2]);
    };
    for i in 1..profile.len() - 1 {
        let p = |j: usize, z: f32| Vector3::new(profile[j][0], profile[j][1], z);
        tri(p(0, 0.1), p(i, 0.1), p(i + 1, 0.1));
        tri(p(0, -0.1), p(i + 1, -0.1), p(i, -0.1));
    }
    for i in 0..profile.len() {
        let a = profile[i];
        let b = profile[(i + 1) % profile.len()];
        let p = |v: [f32; 2], z: f32| Vector3::new(v[0], v[1], z);
        tri(p(a, -0.1), p(b, -0.1), p(b, 0.1));
        tri(p(a, -0.1), p(b, 0.1), p(a, 0.1));
    }
    mesh
}

fn wheel_chock(asset: &mut GeneratedAsset) {
    asset.add_surface(
        Primitive::CustomAF,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        RUBBER,
        Surface::RUBBER,
    );
    box_part(
        asset,
        Vector3::new(-0.166, 0.1, 0.0),
        Vector3::new(0.012, 0.16, 0.18),
        YELLOW,
        Surface::PAINTED_METAL,
    );
}

fn lane_sign(asset: &mut GeneratedAsset, number: u8) {
    cylinder(
        asset,
        Vector3::new(0.0, 1.60, 0.0),
        0.045,
        3.20,
        Color::rgb(1.0, 1.0, 1.0),
        Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0),
    );
    box_part(
        asset,
        Vector3::new(0.0, 0.01, 0.0),
        Vector3::new(0.30, 0.02, 0.30),
        DARK,
        Surface::STEEL,
    );
    let lane = 21.0 + f32::from(number - 1) * 0.1;
    box_part(
        asset,
        Vector3::new(0.0, 2.84, 0.0),
        Vector3::new(1.10, 0.62, 0.030),
        Color::srgb_hex(0xb9_8a_1c),
        Surface::new(0.59, 0.32, 0.38, lane),
    );
}

fn quay_fender(asset: &mut GeneratedAsset, seed: u32) {
    for tier in 0..2 {
        let y = 0.35 + tier as f32 * 0.60;
        let paint = if (seed + tier).is_multiple_of(2) {
            Color::rgb(0.43, 0.48, 0.48)
        } else {
            Color::rgb(0.16, 0.35, 0.34)
        };
        box_part(
            asset,
            Vector3::new(0.0, y, 0.0),
            Vector3::new(10.4, 0.42, 4.2),
            paint,
            Surface::PAINTED_METAL,
        );
        for x in [-3.6_f32, 0.0, 3.6] {
            box_part(
                asset,
                Vector3::new(x, y - 0.22, 0.0),
                Vector3::new(0.14, 0.10, 4.0),
                WOOD_DARK,
                WOOD_SURFACE,
            );
        }
        for x in [-4.8_f32, 4.8] {
            for z in [-1.85_f32, 1.85] {
                box_part(
                    asset,
                    Vector3::new(x, y + 0.22, z),
                    Vector3::new(0.34, 0.14, 0.34),
                    STEEL,
                    Surface::STEEL,
                );
                box_part(
                    asset,
                    Vector3::new(x, y + 0.30, z),
                    Vector3::new(0.42, 0.04, 0.42),
                    YELLOW,
                    Surface::PAINTED_METAL,
                );
            }
        }
        for x in [-4.6_f32, 4.6] {
            box_part(
                asset,
                Vector3::new(x, y + 0.22, 0.0),
                Vector3::new(0.08, 0.06, 3.6),
                RUST,
                Surface::STEEL,
            );
        }
    }
}

pub(super) const YARD_STAIRS: Vector3 = Vector3::new(-0.1, 0.0, 12.42);
pub(super) const YARD_CATWALK: Vector3 = Vector3::new(8.98, 2.54, 12.42);

pub(super) fn stair_treads() -> impl Iterator<Item = Vector3> {
    (0..11).map(|i| Vector3::new(-1.35 + i as f32 * 0.27, 0.12 + i as f32 * 0.235, 0.0))
}

pub(super) fn stairs(asset: &mut GeneratedAsset) {
    for Vector3 { x, y, .. } in stair_treads() {
        box_part(
            asset,
            Vector3::new(x, y, 0.0),
            Vector3::new(0.27, 0.055, 0.90),
            STEEL,
            Surface::STEEL,
        );
        for rib in [-0.30_f32, -0.15, 0.0, 0.15, 0.30] {
            box_part(
                asset,
                Vector3::new(x, y + 0.031, rib),
                Vector3::new(0.22, 0.008, 0.012),
                WHITE,
                Surface::STEEL,
            );
        }
    }
    for side in [-0.48_f32, 0.48] {
        asset.beam(
            Vector3::new(-1.5, 0.04, side),
            Vector3::new(1.5, 2.50, side),
            0.045,
            STEEL,
        );
        for x in [-1.35_f32, -0.675, 0.0, 0.675, 1.35] {
            let step_y = 0.12 + ((x + 1.35) / 0.27).round() * 0.235;
            let rail_y = 0.75 + ((x + 1.35) / 2.70) * 1.85;
            asset.beam(
                Vector3::new(x, step_y, side),
                Vector3::new(x, rail_y, side),
                0.022,
                STEEL,
            );
        }
        asset.beam(
            Vector3::new(-1.35, 0.75, side),
            Vector3::new(1.35, 2.60, side),
            0.028,
            STEEL,
        );
    }
}

fn catwalk(asset: &mut GeneratedAsset) {
    catwalk_with_rails(asset, [true, true]);
}

pub(super) fn catwalk_with_rails(asset: &mut GeneratedAsset, rails: [bool; 2]) {
    // Source F3(): a see-through grating on two steel stringers, rather
    // than a solid slab hiding the scene below the walkway.
    let galv = Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0);
    for i in 0..31 {
        let z = -0.51 + i as f32 * 0.034;
        box_part(
            asset,
            Vector3::new(0.0, 0.035, z),
            Vector3::new(2.98, 0.03, 0.004),
            Color::rgb(1.0, 1.0, 1.0),
            galv,
        );
    }
    for i in 0..30 {
        let x = -1.45 + i as f32 * 0.1;
        box_part(
            asset,
            Vector3::new(x, 0.046, 0.0),
            Vector3::new(0.006, 0.006, 1.04),
            Color::rgb(1.0, 1.0, 1.0),
            galv,
        );
    }
    for side in [-1.0, 1.0] {
        box_part(
            asset,
            Vector3::new(0.0, -0.04, side * 0.565),
            Vector3::new(3.0, 0.18, 0.06),
            DARK,
            Surface::STEEL,
        );
        box_part(
            asset,
            Vector3::new(0.0, 0.034, side * 0.525),
            Vector3::new(2.99, 0.032, 0.005),
            STEEL,
            galv,
        );
        box_part(
            asset,
            Vector3::new(side * 1.493, 0.034, 0.0),
            Vector3::new(0.005, 0.032, 1.05),
            STEEL,
            galv,
        );
        box_part(
            asset,
            Vector3::new(0.0, 0.1, side * 0.535),
            Vector3::new(3.0, 0.1, 0.008),
            DARK,
            Surface::STEEL,
        );
        if !rails[usize::from(side > 0.0)] {
            continue;
        }
        for x in [-1.42, 0.0, 1.42] {
            box_part(
                asset,
                Vector3::new(x, 0.57, side * 0.565),
                Vector3::new(0.045, 1.07, 0.045),
                YELLOW,
                Surface::PAINTED_METAL,
            );
            box_part(
                asset,
                Vector3::new(x, 0.056, side * 0.565),
                Vector3::new(0.09, 0.012, 0.09),
                DARK,
                Surface::STEEL,
            );
        }
        for (y, r) in [(1.10, 0.021), (0.60, 0.016)] {
            asset.add_surface(
                Primitive::Cylinder,
                Vector3::new(0.0, y, side * 0.565),
                Vector3::new(r * 2.0, 3.0, r * 2.0),
                Quaternion::from_rotation_z(std::f32::consts::FRAC_PI_2),
                YELLOW,
                Surface::PAINTED_METAL,
            );
        }
    }
    for x in [-1.45, -0.5, 0.5, 1.45] {
        box_part(
            asset,
            Vector3::new(x, -0.035, 0.0),
            Vector3::new(0.05, 0.1, 1.08),
            DARK,
            Surface::STEEL,
        );
    }
}

/// Registry envelope for source-aligned prop collision, independent of render mesh.
pub(super) fn collision_envelope(kind: PropKind) -> Option<(Vector3, Surface)> {
    let (w, h, d, surface) = match kind {
        PropKind::Barrel(_) => (0.6, 0.9, 0.6, Surface::STEEL),
        PropKind::Pallet => (1.2, 0.144, 1.0, WOOD_SURFACE),
        PropKind::PalletStack => (1.2, 1.152, 1.0, WOOD_SURFACE),
        PropKind::CrateWood => (1.1, 1.0, 0.9, WOOD_SURFACE),
        PropKind::CrateStack => (1.2, 1.9, 1.0, WOOD_SURFACE),
        PropKind::Tote => (1.2, 1.16, 1.0, Surface::STEEL),
        PropKind::Sandbags => (2.0, 0.9, 0.6, Surface::DEFAULT),
        PropKind::Dumpster => (1.9, 1.2, 1.11, Surface::STEEL),
        PropKind::TarpCargo => (2.4, 1.5, 1.4, Surface::DEFAULT),
        PropKind::TireStack => (0.8, 1.0, 0.8, Surface::RUBBER),
        PropKind::Cardboard => (1.0, 0.8, 0.8, WOOD_SURFACE),
        PropKind::JerryCan => (0.35, 0.47, 0.17, Surface::STEEL),
        PropKind::ToolboxCart => (0.9, 0.95, 0.5, Surface::STEEL),
        PropKind::GasCylinders => (0.9, 1.6, 0.5, Surface::STEEL),
        PropKind::Cone => (0.36, 0.7, 0.36, Surface::RUBBER),
        _ => return None,
    };
    Some((Vector3::new(w, h, d), surface))
}
pub(super) fn yard_sandbag_dumpster_colliders() -> impl Iterator<Item = (Vector3, Vector3, Surface)>
{
    SOURCE_PROPS
        .iter()
        .filter(|p| matches!(p.kind, PropKind::Sandbags | PropKind::Dumpster))
        .filter_map(|p| placed_collision(p.kind, Vector3::new(p.x, p.y, p.z), p.yaw))
}
pub(super) fn placed_collision(
    kind: PropKind,
    origin: Vector3,
    yaw: f32,
) -> Option<(Vector3, Vector3, Surface)> {
    let (size, surface) = collision_envelope(kind)?;
    let rotation = Quaternion::from_rotation_y(yaw);
    let extent = (rotation * Vector3::X).abs() * size.x
        + (rotation * Vector3::Z).abs() * size.z
        + Vector3::Y * size.y;
    Some((origin + Vector3::Y * size.y * 0.5, extent, surface))
}

pub(super) fn build_prop(kind: PropKind, seed: u32, _quality: Quality) -> GeneratedAsset {
    let mut asset = GeneratedAsset::default();
    match kind {
        PropKind::Barrel(tone) => barrel(&mut asset, tone, seed),
        PropKind::PalletStack => pallet_stack(&mut asset, seed),
        PropKind::Pallet => pallet(&mut asset, 0.0, 0.0, 0.0, 1.0),
        PropKind::ToolboxCart => toolbox_cart(&mut asset, seed),
        PropKind::CrateStack => crate_stack(&mut asset, seed),
        PropKind::CrateWood => crate_wood(&mut asset, seed),
        PropKind::Tote => tote(&mut asset, seed),
        PropKind::Jersey => jersey(&mut asset),
        PropKind::Sandbags => sandbags(&mut asset, seed),
        PropKind::CableReel => cable_reel(&mut asset),
        PropKind::TarpCargo => tarp_cargo(&mut asset, seed),
        PropKind::TireStack => tire_stack(&mut asset, seed),
        PropKind::Dumpster => dumpster(&mut asset, seed),
        PropKind::GasCylinders => gas_cylinders(&mut asset, seed),
        PropKind::PipeStack => pipe_stack(&mut asset, seed),
        PropKind::Cardboard => cardboard(&mut asset, seed),
        PropKind::Cone => cone(&mut asset, seed),
        PropKind::Sign(kind) => sign_post(&mut asset, kind, seed),
        PropKind::Bollard => bollard(&mut asset),
        PropKind::Generator => generator(&mut asset, seed),
        PropKind::Floodlight => floodlight(&mut asset, seed),
        PropKind::Pedestal => pedestal(&mut asset),
        PropKind::JerryCan => jerry_can(&mut asset, seed),
        PropKind::SmallCage(color) => small_cage(&mut asset, color, seed),
        PropKind::ChainCage(color) => chain_cage(&mut asset, color, seed),
        PropKind::Racking => racking(&mut asset),
        PropKind::WheelChock => wheel_chock(&mut asset),
        PropKind::LaneSign(number) => lane_sign(&mut asset, number),
        PropKind::QuayFender => quay_fender(&mut asset, seed),
    }
    asset
}

/// Source workshop stencil ink only, with no underlying panel or opaque
/// transparent-area shadow. Each contiguous glyph run is a coplanar quad.
pub(super) fn workshop_label_mesh() -> engine::world::scene::MeshSource {
    use engine::world::scene::{MeshSource, MeshVertex};
    let text = "BERTH 4 WORKSHOP";
    let height = 0.55;
    let cell = height / 7.0;
    let width = text.len() as f32 * 6.0 * cell;
    let mut mesh = MeshSource {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for (i, ch) in text.chars().enumerate() {
        let Some(rows) = super::stencil::glyph(ch) else {
            continue;
        };
        for (j, &bits) in rows.iter().enumerate() {
            for k in 0..5 {
                if bits & (1 << (4 - k)) == 0 {
                    continue;
                }
                let x = (i * 6 + k) as f32 * cell - width * 0.5;
                let y = height * 0.5 - j as f32 * cell;
                let v = mesh.vertices.len() as u16;
                mesh.vertices.extend(
                    [
                        [x, y - cell, 0.0],
                        [x + cell * 0.96, y - cell, 0.0],
                        [x + cell * 0.96, y, 0.0],
                        [x, y, 0.0],
                    ]
                    .map(|p| MeshVertex::new(p, [0.0, 0.0, 1.0])),
                );
                mesh.indices.extend([v, v + 1, v + 2, v, v + 2, v + 3]);
            }
        }
    }
    mesh
}

fn workshop_sign(asset: &mut GeneratedAsset) {
    asset.add_surface(
        Primitive::CustomAE,
        Vector3::ZERO,
        Vector3::ONE,
        Quaternion::IDENTITY,
        WHITE,
        Surface::PAINTED_METAL,
    );
}

fn gate_no_entry_decal(asset: &mut GeneratedAsset) {
    // Source circular symbol, represented by a 2mm thin decal disc and bar,
    // not an opaque square covering the open wire fence.
    let rot = Quaternion::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let d = 0.7 * 224.0 / 256.0;
    asset.add_surface(
        Primitive::Cylinder,
        Vector3::ZERO,
        Vector3::new(d, 0.002, d),
        rot,
        WHITE,
        Surface::PAINTED_METAL,
    );
    let d = 0.7 * 204.0 / 256.0;
    asset.add_surface(
        Primitive::Cylinder,
        Vector3::Z * 0.0015,
        Vector3::new(d, 0.001, d),
        rot,
        Color::srgb_hex(0xba2723),
        Surface::PAINTED_METAL,
    );
    box_part(
        asset,
        Vector3::Z * 0.0025,
        Vector3::new(0.7 * 152.0 / 256.0, 0.7 * 44.0 / 256.0, 0.001),
        WHITE,
        Surface::PAINTED_METAL,
    );
}

fn source_cables(asset: &mut GeneratedAsset) {
    let runs: &[(&[[f32; 3]], f32, f32)] = &[
        (&[[-23.4, 12.4, 0.5], [-20.6, 12.4, -11.6]], 1.3, 0.018),
        (&[[-20.6, 11.8, -11.6], [-16.2, 7.25, -11.4]], 0.9, 0.018),
        (&[[-23.4, 12.0, 0.5], [-27.6, 12.2, -0.9]], 0.5, 0.018),
        (&[[17.0, 12.4, -8.7], [12.3, 7.3, -11.3]], 1.0, 0.018),
        (
            &[
                [4.6, -10.9, 0.5],
                [4.7, -10.6, 0.05],
                [4.2, 0.0216, -9.2],
                [1.0, 0.0216, -8.4],
                [-2.6, 0.0216, -9.1],
                [-4.6, 0.0216, -6.4],
                [-5.9, 0.0216, -5.9],
            ],
            0.0,
            0.024,
        ),
        (
            &[
                [16.1, 0.0252, -26.6],
                [18.0, 0.0252, -27.6],
                [19.2, 0.0252, -27.2],
                [19.6, 0.0252, -26.4],
            ],
            0.0,
            0.028,
        ),
        (
            &[
                [15.6, 0.0162, -26.0],
                [16.2, 0.0162, -24.6],
                [16.4, 0.0162, -23.9],
            ],
            0.0,
            0.018,
        ),
        (
            &[
                [-33.2, 0.018, 14.0],
                [-32.4, 0.018, 13.2],
                [-31.6, 0.018, 12.9],
            ],
            0.0,
            0.020,
        ),
        (
            &[
                [28.9, 0.0198, 6.2],
                [28.6, 0.0198, 9.5],
                [28.95, 0.0198, 13.0],
                [28.7, 0.0198, 16.6],
                [28.3, 0.0198, 17.4],
                [28.6, 0.0198, 17.9],
                [28.9, 0.0198, 17.3],
            ],
            0.0,
            0.022,
        ),
    ];
    for (points, sag, radius) in runs {
        for segment in points.windows(2) {
            let a = Vector3::from_array(segment[0]);
            let b = Vector3::from_array(segment[1]);
            let span = b - a;
            let steps = 6;
            let mut prev = a;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let mut p = a + span * t;
                p.y -= sag * 4.0 * t * (1.0 - t);
                asset.beam(prev, p, *radius, Color::rgb(0.055, 0.063, 0.067));
                prev = p;
            }
        }
    }
}

impl GenerateAsset for SourceYardProps {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut out = GeneratedAsset::default();
        for placement in SOURCE_PROPS {
            let prop = build_prop(placement.kind, placement.seed, ctx.quality);
            out.append(
                &prop,
                Matrix4x4::from_rotation_translation(
                    Quaternion::from_rotation_y(placement.yaw),
                    Vector3::new(placement.x, placement.y, placement.z),
                ),
            );
        }
        // hR(): raised single pallet and crate on the source yard forklift.
        let yaw = super::forklift_pcg::YARD_YAW;
        let rotation = Quaternion::from_rotation_y(yaw);
        let load = Vector3::new(-8.6, super::forklift_pcg::YARD_LOAD_Y, 4.5)
            + rotation * (Vector3::X * 1.42);
        let mut pallet = GeneratedAsset::default();
        for x in [-0.43, 0.0, 0.43] {
            box_part(
                &mut pallet,
                Vector3::new(x, 0.065, 0.0),
                Vector3::new(0.10, 0.13, 0.8),
                WOOD_DARK,
                WOOD_SURFACE,
            );
        }
        for z in [-0.32, -0.16, 0.0, 0.16, 0.32] {
            box_part(
                &mut pallet,
                Vector3::new(0.0, 0.13, z),
                Vector3::new(1.2, 0.028, 0.13),
                WOOD_DARK,
                WOOD_SURFACE,
            );
        }
        out.append(
            &pallet,
            Matrix4x4::from_rotation_translation(rotation, load),
        );
        let mut crate_asset = GeneratedAsset::default();
        crate_wood(&mut crate_asset, 8);
        out.append(
            &crate_asset,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(yaw + 0.05),
                load + Vector3::Y * 0.144,
            ),
        );
        source_cables(&mut out);
        let mut no_entry = GeneratedAsset::default();
        gate_no_entry_decal(&mut no_entry);
        out.append(
            &no_entry,
            Matrix4x4::from_rotation_translation(
                Quaternion::from_rotation_y(std::f32::consts::FRAC_PI_2),
                Vector3::new(-37.66, 1.5, 11.3),
            ),
        );
        let mut workshop = GeneratedAsset::default();
        workshop_sign(&mut workshop);
        out.append(
            &workshop,
            Matrix4x4::from_translation(Vector3::new(4.2, 4.3, -10.936)),
        );
        let mut stair_asset = GeneratedAsset::default();
        stairs(&mut stair_asset);
        out.append(&stair_asset, Matrix4x4::from_translation(YARD_STAIRS));
        let mut catwalk_asset = GeneratedAsset::default();
        catwalk(&mut catwalk_asset);
        out.append(&catwalk_asset, Matrix4x4::from_translation(YARD_CATWALK));
        for x in [7.6_f32, 10.36] {
            for z in [11.86_f32, 12.98] {
                cylinder(
                    &mut out,
                    Vector3::new(x, 1.25, z),
                    0.035,
                    2.5,
                    Color::rgb(1.0, 1.0, 1.0),
                    Surface::source_material(super::source_materials::STEEL_GALV_ID, 1.0),
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::generate;

    use super::*;

    #[test]
    fn reconstructed_prefabs_have_real_indexed_geometry_and_source_envelopes() {
        for mesh in [
            sandbag_mesh(),
            dumpster_mesh(),
            pallet_mesh(),
            crate_mesh(),
            tarp_mesh(),
        ] {
            assert!(mesh.vertices.len() > 24);
            assert!(
                mesh.indices
                    .iter()
                    .all(|&i| usize::from(i) < mesh.vertices.len())
            );
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| Vector3::from_array(v.normal).is_normalized())
            );
        }
        for quality in [Quality::Low, Quality::High] {
            let bags = build_prop(PropKind::Sandbags, 32, quality);
            assert_eq!(
                bags.parts
                    .iter()
                    .filter(|p| p.shape == Primitive::CustomAM)
                    .count(),
                27
            );
            assert!(bags.parts.iter().all(|p| p.shape != Primitive::Box));
            let bin = build_prop(PropKind::Dumpster, 33, quality);
            assert_eq!(
                bin.parts
                    .iter()
                    .filter(|p| p.shape == Primitive::CustomAN)
                    .count(),
                1
            );
            let pallet = build_prop(PropKind::PalletStack, 3, quality);
            assert_eq!(pallet.parts.len(), 8);
            assert!(pallet.parts.iter().all(|p| p.shape == Primitive::CustomAO));
            let tire = build_prop(PropKind::TireStack, 25, quality);
            assert_eq!(tire.parts.len(), 4);
            assert!(tire.parts.iter().all(|p| p.shape == Primitive::CustomAH));
        }
        assert_eq!(yard_sandbag_dumpster_colliders().count(), 9);
    }

    #[test]
    fn road_sign_faces_have_source_dimensions_and_distinct_printed_decals() {
        for (kind, seed, slot) in [
            (SignKind::Voltage, 22, 22.0),
            (SignKind::NoEntry, 8, 23.0),
            (SignKind::Berth, 9, 24.0),
            (SignKind::General, 10, 25.0),
        ] {
            let mut asset = GeneratedAsset::default();
            sign_post(&mut asset, kind, seed);
            for (code, dimensions) in [
                (slot, Vector3::new(0.58, 0.58, 0.002)),
                (slot + 4.0, Vector3::new(0.58, 0.2, 0.002)),
            ] {
                let face = asset
                    .parts
                    .iter()
                    .find(|p| p.surface.params()[3] == code)
                    .expect("printed sign face");
                assert!(
                    face.transform
                        .to_scale_rotation_translation()
                        .0
                        .abs_diff_eq(dimensions, 1e-6)
                );
            }
            assert_eq!(
                asset
                    .parts
                    .iter()
                    .filter(|p| p.shape == Primitive::Cylinder)
                    .count(),
                4
            );
        }
    }

    #[test]
    fn source_work_lamps_are_two_meters_tall_with_two_luminous_faces_and_three_feet() {
        let mut asset = GeneratedAsset::default();
        floodlight(&mut asset, 72);
        let heads: Vec<_> = asset.parts.iter().filter(|p| p.emissive >= 10.0).collect();
        assert_eq!(heads.len(), 2);
        assert!(
            heads
                .iter()
                .all(|p| (1.9..2.1).contains(&p.transform.w_axis.y))
        );
        assert_eq!(
            asset
                .parts
                .iter()
                .filter(|p| p.shape == Primitive::Sphere)
                .count(),
            3
        );
        assert_eq!(floodlight_sources().count(), 2);
        assert_eq!(sign_and_lamp_posts().count(), 6);
    }

    #[test]
    fn source_roof_props_and_wheel_chocks_are_unique_and_at_authored_heights() {
        let rooftop: Vec<_> = SOURCE_PROPS.iter().filter(|p| p.y != 0.0).collect();
        assert_eq!(rooftop.len(), 3);
        assert!(rooftop.iter().all(|p| p.y == 2.59));
        let chocks: Vec<_> = SOURCE_PROPS
            .iter()
            .filter(|p| matches!(p.kind, PropKind::WheelChock))
            .collect();
        assert_eq!(chocks.len(), 6);
        for (i, p) in chocks.iter().enumerate() {
            assert!(chocks[i + 1..].iter().all(|q| p.x != q.x || p.z != q.z));
        }
        assert!(chocks.iter().any(|p| p.x == -9.6 && p.z == 5.28));
        assert!(chocks.iter().any(|p| p.x == -11.9 && p.z == 3.6));
    }

    #[test]
    fn source_catwalk_grating_and_bollards_do_not_use_solid_placeholder_bodies() {
        let mut walkway = GeneratedAsset::default();
        catwalk(&mut walkway);
        assert!(
            walkway
                .parts
                .iter()
                .filter(|p| {
                    let size = p.transform.to_scale_rotation_translation().0;
                    p.shape == Primitive::Box && size.x > 2.9 && size.z < 0.006
                })
                .count()
                >= 31
        );
        assert!(!walkway.parts.iter().any(|p| {
            let size = p.transform.to_scale_rotation_translation().0;
            p.shape == Primitive::Box && size.x > 2.9 && size.z > 1.0
        }));
        let mut post = GeneratedAsset::default();
        bollard(&mut post);
        assert!(
            post.parts
                .iter()
                .filter(|p| p.shape == Primitive::Cylinder)
                .count()
                >= 10
        );
        assert!(
            !post.parts.iter().any(|p| p.shape == Primitive::Box
                && p.transform.to_scale_rotation_translation().0.x > 0.18)
        );
    }

    #[test]
    fn source_jersey_is_one_tapered_mesh_with_concrete_feet_not_yellow_blocks() {
        let asset = build_prop(PropKind::Jersey, 3, Quality::High);
        assert_eq!(asset.parts.len(), 15);
        assert_eq!(
            asset
                .parts
                .iter()
                .filter(|p| p.shape == Primitive::CustomY)
                .count(),
            1
        );
        assert!(!asset.parts.iter().any(|p| p.color.0 == YELLOW.0));
        assert_eq!(
            asset
                .parts
                .iter()
                .filter(|p| p.shape == Primitive::Cylinder)
                .count(),
            10
        );
    }

    #[test]
    fn source_hr_cb_and_fr_prop_placements_are_present_and_deterministic() {
        let low = generate(&SourceYardProps, 4207, Quality::Low);
        let repeat = generate(&SourceYardProps, 4207, Quality::Low);
        let high = generate(&SourceYardProps, 4207, Quality::High);
        assert!(
            low.len() > 1200 && low.len() < 4500,
            "source prop count {}",
            low.len()
        );
        assert!(high.len() >= low.len());
        assert_eq!(low.len(), repeat.len());
        assert!(
            low.parts
                .iter()
                .zip(&repeat.parts)
                .all(|(a, b)| a.transform == b.transform && a.color.0 == b.color.0)
        );
        for (x, z) in [
            (-19.6_f32, 3.85_f32),
            (-8.6, 4.5),
            (15.0, -26.6),
            (-36.4, 21.0),
            (22.6, 20.3),
            (-20.9, 8.3),
            (-7.6, 11.9),
            (-9.55, 9.3),
            (-36.6, -26.0),
            (25.7, -3.3),
            (23.3, -15.4),
            (-22.9, -3.62),
            (-37.66, 11.3),
            (4.2, -10.936),
        ] {
            if (x + 8.6).abs() < 0.01 {
                continue;
            } // forklift is its own GameObject
            assert!(
                low.parts.iter().any(|part| {
                    let p = part.transform.w_axis.truncate();
                    (p.x - x).abs() < 1.5 && (p.z - z).abs() < 1.5
                }),
                "source prop missing at ({x},{z})"
            );
        }
        assert!(low.parts.iter().any(|p| p.surface == Surface::RUBBER));
        assert!(low.parts.iter().any(|p| p.surface == Surface::STEEL));
        assert!(low.parts.iter().any(|p| p.surface == WOOD_SURFACE));
        assert!(
            low.parts.iter().any(|p| {
                let pos = p.transform.w_axis.truncate();
                (pos - Vector3::new(4.2, 4.3, -10.936)).length() < 0.001
                    && p.shape == Primitive::CustomAE
            }),
            "missing BERTH 4 WORKSHOP wall label"
        );
        assert!(
            low.parts
                .iter()
                .any(|p| p.surface == Surface::PAINTED_METAL)
        );
    }
}
