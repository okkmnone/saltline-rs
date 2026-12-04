//! Procedural weapon mechanical details; the shared hands live in arm_rig.rs.
use super::spec::WeaponKind;
use engine::{
    assets::pcg::{GeneratedAsset, GenerationContext, Quality},
    math::Vector3,
    world::scene::{Color, Surface},
};

pub(super) fn finish(
    model: &mut GeneratedAsset,
    kind: WeaponKind,
    length: f32,
    ctx: &mut GenerationContext,
) {
    let receiver = Color::rgb(0.060, 0.068, 0.070);
    let anodized = Color::rgb(0.085, 0.093, 0.100);
    let edge = Color::rgb(0.16, 0.18, 0.185);
    let void = Color::rgb(0.012, 0.014, 0.016);
    let engraving = Color::rgb(0.21, 0.225, 0.224);
    let blued = Color::rgb(0.025, 0.029, 0.032);

    for side in [-1.0, 1.0] {
        model.material_box(
            Vector3::new(side * 0.035, 0.015, 0.006),
            Vector3::new(0.012, 0.068, 0.295),
            receiver,
            Surface::STEEL,
        );
        model.material_box(
            Vector3::new(side * 0.041, 0.01, -0.075),
            Vector3::new(0.005, 0.038, 0.108),
            void,
            Surface::STEEL,
        );
        model.material_box(
            Vector3::new(side * 0.046, 0.001, -0.06),
            Vector3::new(0.009, 0.012, 0.023),
            edge,
            Surface::STEEL,
        );
        for z in [-0.145, -0.008, 0.116] {
            model.material_cylinder(
                Vector3::new(side * 0.064, -0.019, z),
                0.010,
                0.006,
                engraving,
                Surface::STEEL,
            );
        }
        for z in [-0.29, -0.22, -0.15] {
            model.material_box(
                Vector3::new(side * 0.032, 0.018, z),
                Vector3::new(0.012, 0.013, 0.043),
                void,
                Surface::STEEL,
            );
        }
        if kind != WeaponKind::Shotgun {
            let vents = if ctx.quality == Quality::Low { 4 } else { 8 };
            for vent in 0..vents {
                let z = -0.23 - vent as f32 * ((length - 0.30) / vents as f32);
                model.material_box(
                    Vector3::new(side * 0.036, 0.005, z),
                    Vector3::new(0.005, 0.032, 0.029),
                    void,
                    Surface::STEEL,
                );
                model.material_box(
                    Vector3::new(side * 0.040, 0.028, z),
                    Vector3::new(0.007, 0.004, 0.033),
                    anodized,
                    Surface::STEEL,
                );
            }
        }
    }
    model.material_box(
        Vector3::new(0.0, -0.033, -0.028),
        Vector3::new(0.065, 0.021, 0.017),
        blued,
        Surface::STEEL,
    );
    if kind != WeaponKind::Shotgun {
        for dz in [-0.055, 0.055] {
            model.material_box(
                Vector3::new(0.0, -0.135, dz),
                Vector3::new(0.015, 0.115, 0.019),
                blued,
                Surface::STEEL,
            );
        }
    }
    for side in [-1.0, 1.0] {
        model.material_box(
            Vector3::new(side * 0.035, -0.034, -0.035),
            Vector3::new(0.008, 0.014, 0.032),
            edge,
            Surface::STEEL,
        );
        for k in 0..4 {
            model.material_box(
                Vector3::new(side * 0.017, -0.10 - k as f32 * 0.015, 0.070),
                Vector3::new(0.002, 0.006, 0.046),
                edge,
                super::pac9_materials::POLYMER_FINISH,
            );
        }
    }
    for tip in [-0.015, 0.015] {
        model.material_box(
            Vector3::new(tip, 0.085, -length + 0.047),
            Vector3::new(0.01, 0.050, 0.048),
            blued,
            Surface::STEEL,
        );
    }
    model.material_box(
        Vector3::new(0.0, -0.03, -length + 0.024),
        Vector3::new(0.019, 0.02, 0.01),
        void,
        Surface::STEEL,
    );
    if matches!(
        kind,
        WeaponKind::Rifle | WeaponKind::Dmr | WeaponKind::Sniper
    ) {
        let holes = if ctx.quality == Quality::Low { 3 } else { 6 };
        for i in 0..holes {
            for side in [-1.0, 1.0] {
                let z = -length + 0.025 + i as f32 * 0.025;
                model.material_box(
                    Vector3::new(side * 0.027, 0.012, z),
                    Vector3::new(0.004, 0.010, 0.012),
                    void,
                    Surface::STEEL,
                );
            }
        }
        for side in [-1.0, 1.0] {
            model.material_box(
                Vector3::new(side * 0.042, -0.043, 0.27),
                Vector3::new(0.018, 0.029, 0.15),
                anodized,
                Surface::RUBBER,
            );
        }
    }
    if kind == WeaponKind::Shotgun {
        model.material_box(
            Vector3::new(0.0, 0.044, -length + 0.025),
            Vector3::new(0.010, 0.044, 0.012),
            engraving,
            Surface::STEEL,
        );
        for side in [-1.0, 1.0] {
            model.material_box(
                Vector3::new(side * 0.032, -0.073, -0.45),
                Vector3::new(0.006, 0.024, 0.23),
                receiver,
                Surface::PAINTED_METAL,
            );
        }
    }
    if matches!(kind, WeaponKind::Dmr | WeaponKind::Sniper) {
        for z in [-0.13, 0.008] {
            model.material_cylinder(
                Vector3::new(0.0, 0.137, z),
                0.032,
                0.018,
                receiver,
                Surface::STEEL,
            );
            model.material_box(
                Vector3::new(0.0, 0.165, z),
                Vector3::new(0.032, 0.009, 0.033),
                engraving,
                Surface::STEEL,
            );
        }
    }
    if ctx.quality != Quality::Low {
        for k in 0..16u32 {
            let x = if k % 2 == 0 { 0.034 } else { -0.034 };
            let z = ctx.f32(-0.16, 0.14);
            model.material_box(
                Vector3::new(x, ctx.f32(-0.02, 0.046), z),
                Vector3::new(0.003, 0.004, ctx.f32(0.018, 0.055)),
                engraving,
                Surface::STEEL,
            );
        }
    }
    // Shared articulated two-hand rig is appended and posed in arm_rig.rs,
    // in every quality tier, not with crude per-class primitive hands.
}
