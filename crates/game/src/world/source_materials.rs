//! Procedural Saltline material definitions.
//!
//! This is a code-owned parameter table only. Surface detail is synthesized
//! in WGSL from these parameters; no source images or runtime material files
//! are loaded from disk.
use engine::world::scene::{ProceduralMaterialDefinition, ProceduralMaterialPack};

#[cfg(test)]
const SOURCE_FAMILY_NAMES: [&str; 29] = [
    "anodized",
    "armor",
    "asphalt",
    "brick",
    "brushed",
    "carbon",
    "cardboard",
    "chainlink",
    "concrete",
    "corrugated",
    "diamond",
    "epoxy",
    "fabric",
    "galv",
    "glass",
    "glass_dirty",
    "gunmetal",
    "hazard",
    "hull",
    "metal",
    "paint",
    "plastic",
    "polymer",
    "rope",
    "rust",
    "tarp",
    "tire",
    "water",
    "wood",
];

#[cfg(test)]
const BRASS_ID: u32 = 5;
#[allow(dead_code)] // Retained world material-table entry; PAC-9 uses its separate Bf() MeshStandardMaterial.
pub const ANODIZED_BLACK_ID: u32 = 1;
#[allow(dead_code)] // Retained source family for future non-PAC-9 scene assignments.
pub const GUNMETAL_ID: u32 = 19;
pub const GLOVE_FABRIC_ID: u32 = 18;
pub const CONCRETE_ID: u32 = 10;
pub const HULL_PAINT_ID: u32 = 21;
pub const HULL_RED_ID: u32 = 22;
pub const PAINT_GREY_ID: u32 = 25;
pub const PLASTIC_GREY_ID: u32 = 32;
pub const PLASTIC_RED_ID: u32 = 33;
pub const RUBBER_ID: u32 = 37;
pub const STEEL_GALV_ID: u32 = 40;
pub const STEEL_RUST_ID: u32 = 41;

const MATERIAL_DEFINITIONS: [ProceduralMaterialDefinition; 48] = [
    ProceduralMaterialDefinition {
        color: [0.5520114, 0.57758045, 0.59720176, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.07, 0.06, 3.0, 0.0],
        texture_params: [0.5, 0.5, 0.4, 1.0],
        pbr_params: [1.15, 1.0, 0.5, 0.0],
        flags: [4, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.006048833, 0.00699541, 0.008023193, 1.0],
        wet: [0.0, 0.75, 0.6, 0.5],
        macro_params: [0.06, 0.05, 6.0, 0.0],
        texture_params: [0.25, 0.25, 0.25, 1.0],
        pbr_params: [0.72, 0.9, 0.5, 0.2],
        flags: [0, 1, 0, 720896],
    },
    ProceduralMaterialDefinition {
        color: [0.5332764, 0.09084171, 0.010329823, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.08, 0.08, 2.5, 0.15],
        texture_params: [0.5, 0.5, 0.8, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [1, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.42326766, 0.45641103, 0.47932017, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.08, 0.08, 2.5, 0.15],
        texture_params: [0.5, 0.5, 0.8, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [1, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.45, 0.3, 0.5, 0.0],
        macro_params: [0.22, 0.12, 0.35, 0.35],
        texture_params: [2.0, 2.0, 1.6, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.0],
        flags: [2, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.5394795, 0.3231432, 0.059511237, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.1, 0.08, 20.0, 0.0],
        texture_params: [0.5, 0.5, 0.4, 1.0],
        pbr_params: [0.9, 1.0, 0.5, 0.0],
        flags: [4, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.42, 0.38, 0.5, 0.0],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.8, 1.8, 6.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [3, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 0.8, 0.6, 0.5],
        macro_params: [0.05, 0.05, 6.0, 0.0],
        texture_params: [0.05, 0.05, 0.5, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [5, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.4, 0.75, 0.6, 0.0],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 0.8, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [6, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 1.0, 0.0, 0.0],
        macro_params: [0.0, 0.0, 1.0, 0.0],
        texture_params: [0.5, 0.5, 5.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [7, 3, 1, 512],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.42, 0.38, 0.5, 0.0],
        macro_params: [0.22, 0.12, 0.35, 0.35],
        texture_params: [3.0, 3.0, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.0],
        flags: [8, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.6239604, 0.5647115, 0.4677838, 1.0],
        wet: [0.42, 0.38, 0.5, 0.0],
        macro_params: [0.3, 0.15, 0.35, 0.9],
        texture_params: [3.0, 3.0, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.0],
        flags: [8, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.2704978, 0.28744084, 0.3049873, 1.0],
        wet: [0.15, 0.55, 0.6, 0.3],
        macro_params: [0.14, 0.1, 0.5, 0.3],
        texture_params: [3.0, 3.0, 2.5, 1.0],
        pbr_params: [0.9, 1.0, 1.0, 0.0],
        flags: [8, 2, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [0.762, 2.286, 19.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [9, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [0.5, 0.5, 2.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [10, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.04, 0.75, 0.4, 0.0],
        macro_params: [0.12, 0.2, 0.45, 0.25],
        texture_params: [4.0, 4.0, 3.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [11, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 1.0, 0.0, 0.0],
        macro_params: [0.0, 0.0, 1.0, 0.0],
        texture_params: [1.5, 1.5, 1.5, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.3],
        flags: [14, 3, 0, 1],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 1.0, 0.0, 0.0],
        macro_params: [0.0, 0.0, 1.0, 0.0],
        texture_params: [1.5, 1.5, 1.5, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 1.0],
        flags: [15, 3, 0, 2621441],
    },
    ProceduralMaterialDefinition {
        color: [0.016807375, 0.019382361, 0.023153367, 1.0],
        wet: [0.3, 0.7, 0.6, 0.0],
        macro_params: [0.08, 0.04, 8.0, 0.0],
        texture_params: [0.05, 0.05, 0.4, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [12, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.023153367, 0.026241222, 0.030713445, 1.0],
        wet: [0.0, 0.75, 0.6, 0.5],
        macro_params: [0.08, 0.06, 6.0, 0.0],
        texture_params: [0.25, 0.25, 0.3, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.6],
        flags: [16, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [17, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.010960094, 0.015996292, 0.024157632, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.22, 0.12, 0.35, 0.35],
        texture_params: [4.0, 4.0, 12.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [18, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.11443537, 0.013702083, 0.009134059, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.22, 0.12, 0.35, 0.35],
        texture_params: [4.0, 4.0, 12.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [18, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.013702083, 0.049706567, 0.13286832, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.02518686, 0.10224173, 0.05780543, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.10224173, 0.11697067, 0.13843162, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.4507858, 0.08437621, 0.010329823, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.20507874, 0.015996292, 0.009721218, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.013702083, 0.10946171, 0.12477182, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.48514995, 0.49693298, 0.4677838, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.48514995, 0.2541521, 0.011612245, 1.0],
        wet: [0.05, 0.62, 0.65, 0.7],
        macro_params: [0.2, 0.16, 0.4, 0.45],
        texture_params: [2.5, 2.5, 2.5, 1.0],
        pbr_params: [1.0, 1.0, 1.0, 0.5],
        flags: [20, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.012286488, 0.07227185, 0.23839757, 1.0],
        wet: [0.08, 0.62, 0.6, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 1.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [21, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.070360094, 0.07818742, 0.08865558, 1.0],
        wet: [0.08, 0.62, 0.6, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 1.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [21, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.2704978, 0.013702083, 0.010329823, 1.0],
        wet: [0.08, 0.62, 0.6, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 1.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [21, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.008568126, 0.009134059, 0.010329823, 1.0],
        wet: [0.0, 0.7, 0.6, 0.5],
        macro_params: [0.06, 0.06, 6.0, 0.0],
        texture_params: [0.1, 0.1, 0.4, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [22, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.15896083, 0.11697067, 0.064803265, 1.0],
        wet: [0.0, 0.7, 0.6, 0.5],
        macro_params: [0.06, 0.06, 6.0, 0.0],
        texture_params: [0.1, 0.1, 0.4, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [22, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.42, 0.38, 0.5, 0.0],
        macro_params: [0.07, 0.06, 3.0, 0.0],
        texture_params: [0.1, 0.1, 4.0, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [23, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.0051815165, 0.0051815165, 0.0051815165, 1.0],
        wet: [0.05, 0.6, 0.6, 0.4],
        macro_params: [0.06, 0.06, 6.0, 0.0],
        texture_params: [0.1, 0.1, 0.4, 1.0],
        pbr_params: [1.4, 1.0, 0.25, 0.0],
        flags: [22, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.45641103, 0.47932017, 0.49693298, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.07, 0.06, 3.0, 0.0],
        texture_params: [0.5, 0.5, 0.4, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [4, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.046665087, 0.052860647, 0.061246052, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 0.5, 1.0],
        pbr_params: [1.15, 1.0, 0.5, 1.0],
        flags: [19, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 0.8, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [13, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.3, 0.6, 0.55, 0.0],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.2, 1.2, 3.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [24, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.2541521, 0.2704978, 0.28744084, 1.0],
        wet: [0.0, 0.7, 0.55, 0.5],
        macro_params: [0.14, 0.1, 0.8, 0.2],
        texture_params: [1.0, 1.0, 0.5, 1.0],
        pbr_params: [0.9, 1.0, 0.5, 1.0],
        flags: [19, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.043735027, 0.06847817, 0.04231141, 1.0],
        wet: [0.08, 0.62, 0.6, 0.5],
        macro_params: [0.1, 0.1, 1.2, 0.2],
        texture_params: [1.5, 1.5, 20.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [25, 1, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.1, 0.6, 0.6, 0.3],
        macro_params: [0.07, 0.06, 3.0, 0.0],
        texture_params: [0.5, 0.3, 7.0, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [26, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.0, 1.0, 0.0, 0.0],
        macro_params: [0.0, 0.0, 1.0, 0.0],
        texture_params: [4.0, 4.0, 30.0, 1.0],
        pbr_params: [1.0, 1.0, 0.25, 0.0],
        flags: [27, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [0.2541521, 0.18782078, 0.14412847, 1.0],
        wet: [0.4, 0.5, 0.6, 0.0],
        macro_params: [0.2, 0.1, 0.9, 0.4],
        texture_params: [1.2, 1.2, 2.6, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [28, 0, 0, 0],
    },
    ProceduralMaterialDefinition {
        color: [1.0, 1.0, 1.0, 1.0],
        wet: [0.4, 0.5, 0.6, 0.0],
        macro_params: [0.2, 0.1, 0.9, 0.4],
        texture_params: [1.2, 1.2, 2.6, 1.0],
        pbr_params: [1.0, 1.0, 0.5, 0.0],
        flags: [28, 0, 0, 0],
    },
];

pub fn load() -> ProceduralMaterialPack {
    ProceduralMaterialPack {
        definitions: MATERIAL_DEFINITIONS.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_materials_are_pcg_only_and_shader_readme_is_absent() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(!root.join("assets/source_materials").exists());
        assert!(!root.join("src/shaders/README.md").exists());
    }

    #[test]
    fn all_29_source_family_translations_remain_in_docs_agent_not_runtime_assets() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let draft =
            std::fs::read_to_string(root.join(
                "../../docs-agent/saltline/reference-material/procedural-material-pcg-all-families-draft.wgsl",
            ))
            .expect("full family translation draft must stay outside runtime assets");
        for family in 0..29 {
            assert!(
                draft.contains(&format!("family=={family}u")),
                "source family {family} is missing from the reference-only translation draft"
            );
        }
        assert!(!root.join("assets/source_materials").exists());
    }
}
