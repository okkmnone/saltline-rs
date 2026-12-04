//! Port-world construction and deterministic procedural detail composition.
mod boat_pcg;
mod cone_mesh;
mod container_marks;
mod container_mesh;
pub(crate) mod container_pcg;
mod distant_port;
pub(crate) mod forklift_pcg;
mod ground_mask;
pub(crate) mod industrial_pcg;
mod jersey_mesh;
mod level;
mod light_mast;
pub(crate) mod pcg;
mod perimeter_pcg;
mod quay_pcg;
pub(crate) mod rain;
pub(crate) mod relay_pcg;
mod ship_cargo;
mod ship_hull;
pub(crate) mod ship_pcg;
mod source_ground;
pub(crate) mod source_materials;
mod source_paint;
mod source_random;
mod stencil;
mod sun_shadow;
mod terrain_mesh;
mod texture_atlas;
pub(crate) mod visuals;
mod warehouse_gable;
pub(crate) mod warehouse_pcg;
pub(crate) mod wetness;
mod yard_props;

pub(crate) use boat_pcg::{BOAT_DECK_CENTER, BOAT_DECK_SIZE, SOURCE_BOAT_ORIGIN, SOURCE_BOAT_YAW};
pub(crate) use level::{
    CRANE_SITES, EXTRACTION, FORKLIFT_POSITIONS, Level, RELAY_POSITIONS, START,
};
pub(crate) use quay_pcg::{LADDER_BOAT, LADDER_SHORE, LADDER_X};

/// Browser Pr changes render budgets; authored geometry is invariant across tiers.
pub(crate) const SOURCE_GEOMETRY_QUALITY: engine::assets::pcg::Quality =
    engine::assets::pcg::Quality::High;
