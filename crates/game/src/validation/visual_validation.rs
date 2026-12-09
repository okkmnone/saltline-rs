//! CPU-only procedural visual-asset coverage for fast, browser-free iteration.
//! Validates authored PCG material/geometry composition without a WGPU context.
use std::path::Path;

use anyhow::{Result, ensure};
use engine::{
    assets::pcg::{Quality, generate},
    math::Vector3,
    world::{
        objects::SceneGeometry,
        scene::{Scene, Surface},
    },
};
use serde::Serialize;

use crate::{
    mission::objects::MissionObjects,
    world::{
        CRANE_SITES, FORKLIFT_POSITIONS, Level,
        forklift_pcg::Forklift,
        industrial_pcg::{GantryCrane, QuayHardware},
        relay_pcg::RelayCabinet,
        ship_pcg::Kittiwake,
        warehouse_pcg::WarehouseFront,
    },
};

#[derive(Serialize)]
struct RelayVisual {
    name: String,
    debug_parts: usize,
    release_parts: usize,
    painted_parts: usize,
    steel_parts: usize,
    concrete_parts: usize,
    illuminated_parts: usize,
}
#[derive(Serialize)]
pub struct VisualReport {
    debug_profile: bool,
    world_instances: usize,
    map_instances: usize,
    map_colliders: usize,
    relay_instances: usize,
    relay_visuals: Vec<RelayVisual>,
    cargo_instances: usize,
    cargo_detail_instances: usize,
    cargo_stack_count: usize,
    warehouse_instances: usize,
    forklift_count: usize,
    forklift_instances: usize,
    forklift_fast_parts: usize,
    forklift_quality_parts: usize,
    crane_count: usize,
    crane_instances: usize,
    crane_fast_parts: usize,
    crane_quality_parts: usize,
    quay_instances: usize,
    quay_fast_parts: usize,
    quay_quality_parts: usize,
}

/// Verify static authored industrial structures through GameObject-owned prefabs.
fn validate_gantry_quay(
    objects: &MissionObjects,
) -> Result<(usize, usize, usize, usize, usize, usize)> {
    let mut crane_instances = 0;
    let mut crane_fast_parts = 0;
    let mut crane_quality_parts = 0;
    ensure!(
        objects.crane_ids().len() == CRANE_SITES.len(),
        "each authored crane must be a GameObject"
    );
    for (index, &id) in objects.crane_ids().iter().enumerate() {
        let (position, scale) = CRANE_SITES[index];
        let object = objects.world.get(id).expect("gantry crane");
        let owned = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("crane owns visual assembly");
        ensure!(
            object.transform.position == position,
            "crane transform drifted from authored port position"
        );
        let low = generate(&GantryCrane { scale }, 4401 + index as u64, Quality::Low);
        let repeat = generate(&GantryCrane { scale }, 4401 + index as u64, Quality::Low);
        let high = generate(&GantryCrane { scale }, 4401 + index as u64, Quality::High);
        ensure!(
            low.len() == repeat.len() && high.len() > low.len(),
            "gantry PCG tier or part count mismatch"
        );
        for (a, b) in low.parts.iter().zip(&repeat.parts) {
            ensure!(
                a.transform == b.transform && a.color.0 == b.color.0 && a.surface == b.surface,
                "non-deterministic crane prefab"
            );
        }
        let expected = high.len();
        ensure!(
            owned.geometry.count() == expected,
            "crane GameObject PCG tier mismatch"
        );
        ensure!(
            owned
                .geometry
                .instances
                .iter()
                .flatten()
                .any(|part| part.surface == Surface::PAINTED_METAL.params()),
            "crane needs weather-resistant painted steel"
        );
        ensure!(
            owned
                .geometry
                .instances
                .iter()
                .flatten()
                .any(|part| part.surface == Surface::OPTIC.params()),
            "crane operator cab needs viewing windows"
        );
        crane_instances += owned.geometry.count();
        crane_fast_parts += low.len();
        crane_quality_parts += high.len();
    }
    let quay = objects
        .world
        .get_component::<SceneGeometry>(objects.quay_hardware_id())
        .expect("quay owns native procedural hardware");
    let quay_fast_parts = generate(&QuayHardware, 701, Quality::Low).len();
    let quay_quality_parts = generate(&QuayHardware, 701, Quality::High).len();
    ensure!(
        quay_quality_parts > quay_fast_parts,
        "quay quality tier needs more mechanical details"
    );
    let expected = quay_quality_parts;
    ensure!(
        quay.geometry.count() == expected,
        "quay PCG prefab tier mismatch"
    );
    ensure!(
        objects
            .world
            .get(objects.quay_hardware_id())
            .expect("quay object")
            .transform
            .position
            == Vector3::new(29.0, 0.0, 0.0),
        "quay hardware must be aligned to the static quay"
    );
    Ok((
        crane_instances,
        crane_fast_parts,
        crane_quality_parts,
        quay.geometry.count(),
        quay_fast_parts,
        quay_quality_parts,
    ))
}

/// Check instance budgets, material diversity and actual GameObject ownership.
///
/// This validates structured geometry, not visual similarity to a browser frame.
pub fn validate() -> Result<VisualReport> {
    let level = Level::new();
    let objects = MissionObjects::new(&level);
    let mut scene = Scene::default();
    objects.draw(&mut scene);
    let mut relay_instances = 0;
    let mut relay_visuals = Vec::new();
    for index in 0..3 {
        let id = objects.relay_id(index);
        let object = objects.world.get(id).expect("relay GameObject");
        let geometry = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("relay must directly own SceneGeometry");
        let count = geometry.geometry.count();
        let seed = 731 + index as u64;
        let a = generate(&RelayCabinet, seed, Quality::Low);
        let b = generate(&RelayCabinet, seed, Quality::Low);
        let high = generate(&RelayCabinet, seed, Quality::High);
        ensure!(
            a.parts.len() == b.parts.len(),
            "non-deterministic relay part count"
        );
        for (first, second) in a.parts.iter().zip(&b.parts) {
            ensure!(
                first.transform == second.transform
                    && first.surface == second.surface
                    && first.color.0 == second.color.0,
                "non-deterministic relay geometry or material"
            );
        }
        let expected = high.len();
        ensure!(
            count == expected,
            "incorrect relay quality tier or ownership"
        );
        ensure!(
            high.len() > a.len(),
            "release relay PCG must add geometric detail"
        );
        let instances = geometry.geometry.instances.iter().flatten();
        let mut steel_parts = 0;
        let mut painted_parts = 0;
        let mut concrete_parts = 0;
        let mut illuminated_parts = 0;
        for part in instances {
            if part.surface == Surface::STEEL.params() {
                steel_parts += 1;
            }
            if part.surface == Surface::PAINTED_METAL.params() {
                painted_parts += 1;
            }
            if part.surface == Surface::CONCRETE.params() {
                concrete_parts += 1;
            }
            if part.tint[3] > 0.0 {
                illuminated_parts += 1;
            }
        }
        ensure!(
            steel_parts >= 12 && painted_parts >= 5 && concrete_parts > 0 && illuminated_parts >= 2,
            "relay missing industrial details steel={steel_parts} painted={painted_parts} concrete={concrete_parts} lit={illuminated_parts}"
        );
        relay_instances += count;
        relay_visuals.push(RelayVisual {
            name: object.name.clone(),
            debug_parts: a.len(),
            release_parts: high.len(),
            painted_parts,
            steel_parts,
            concrete_parts,
            illuminated_parts,
        });
    }
    let mut cargo_instances = 0;
    let mut cargo_detail_instances = 0;
    ensure!(
        objects.cargo_ids().len() == level.cargo_visuals.len(),
        "every authored cargo stack must be an owned GameObject"
    );
    for (id, cargo) in objects.cargo_ids().iter().zip(&level.cargo_visuals) {
        let object = objects.world.get(*id).expect("cargo GameObject");
        let owned = objects
            .world
            .get_component::<SceneGeometry>(*id)
            .expect("cargo GameObject must own its geometry");
        ensure!(
            object.transform.position == cargo.origin,
            "cargo GameObject transform differs from authored collision placement"
        );
        ensure!(
            owned.geometry.count() == cargo.geometry.count(),
            "cargo geometry was lost or duplicated during object attachment"
        );
        ensure!(
            cargo.detail_parts > 0 && cargo.detail_parts < cargo.geometry.count(),
            "cargo must have native PCG fittings and the original structural model"
        );
        cargo_instances += owned.geometry.count();
        cargo_detail_instances += cargo.detail_parts;
    }
    let warehouse_id = objects.warehouse_visual_id();
    let warehouse = objects
        .world
        .get_component::<SceneGeometry>(warehouse_id)
        .expect("warehouse GameObject must own procedural hardware");
    let warehouse_instances = warehouse.geometry.count();
    let expected_warehouse = generate(&WarehouseFront, 813, Quality::High).len();
    ensure!(
        warehouse_instances == expected_warehouse,
        "warehouse procedural geometry must follow PCG quality tier"
    );
    let mut forklift_instances = 0;
    let forklift_fast_parts = generate(&Forklift::YARD, 6, Quality::Low).len();
    let forklift_quality_parts = generate(&Forklift::YARD, 6, Quality::High).len();
    ensure!(
        forklift_quality_parts > forklift_fast_parts,
        "quality forklift must have more detailed mechanical parts"
    );
    for (index, &id) in objects.forklift_ids().iter().enumerate() {
        let entity = objects.world.get(id).expect("forklift GameObject");
        let model = objects
            .world
            .get_component::<SceneGeometry>(id)
            .expect("forklift must own its procedural scene");
        let low = generate(&Forklift::YARD, 6, Quality::Low);
        let repeat = generate(&Forklift::YARD, 6, Quality::Low);
        ensure!(
            low.parts.len() == repeat.parts.len(),
            "forklift seed changed part count"
        );
        for (first, second) in low.parts.iter().zip(&repeat.parts) {
            ensure!(
                first.transform == second.transform
                    && first.surface == second.surface
                    && first.color.0 == second.color.0,
                "forklift PCG is not deterministic"
            );
        }
        let expected = forklift_quality_parts;
        ensure!(
            model.geometry.count() == expected,
            "forklift prefab does not match the chosen build quality"
        );
        ensure!(
            entity.transform.position == FORKLIFT_POSITIONS[index],
            "forklift visual transform drifted from static physics location"
        );
        ensure!(
            model
                .geometry
                .instances
                .iter()
                .flatten()
                .any(|part| part.surface == Surface::source_material(44, 1.0).params()),
            "forklift wheels need native rubber material"
        );
        forklift_instances += model.geometry.count();
    }
    let (
        crane_instances,
        crane_fast_parts,
        crane_quality_parts,
        quay_instances,
        quay_fast_parts,
        quay_quality_parts,
    ) = validate_gantry_quay(&objects)?;
    let ship = objects
        .world
        .find_by_name("KITTIWAKE Offshore Ship")
        .and_then(|id| objects.world.get_component::<SceneGeometry>(id))
        .expect("offshore ship must own its procedural geometry");
    let ship_quality = Quality::High;
    ensure!(
        ship.geometry.count() == generate(&Kittiwake, 90417, ship_quality).len(),
        "offshore ship prefab must be owned and quality-bounded"
    );
    ensure!(
        scene.count()
            == level.geometry.count()
                + level.backdrop.count()
                + level.boat.count()
                + relay_instances
                + cargo_instances
                + warehouse_instances
                + forklift_instances
                + crane_instances
                + quay_instances
                + ship.geometry.count(),
        "industrial scene instances must be fully GameObject owned"
    );
    ensure!(
        scene.count() < 20000,
        "High graphic quality exceeded 20,000 render-object budget"
    );
    Ok(VisualReport {
        debug_profile: cfg!(debug_assertions),
        world_instances: scene.count(),
        map_instances: level.geometry.count() + level.backdrop.count() + level.boat.count(),
        map_colliders: objects
            .world
            .find_by_name("Saltline Port")
            .and_then(|id| {
                objects
                    .world
                    .get_component::<engine::world::objects::CollisionGeometry>(id)
            })
            .expect("persistent map has fully baked colliders")
            .world
            .boxes
            .len(),
        relay_instances,
        relay_visuals,
        cargo_instances,
        cargo_detail_instances,
        cargo_stack_count: objects.cargo_ids().len(),
        warehouse_instances,
        forklift_count: objects.forklift_ids().len(),
        forklift_instances,
        forklift_fast_parts,
        forklift_quality_parts,
        crane_count: objects.crane_ids().len(),
        crane_instances,
        crane_fast_parts,
        crane_quality_parts,
        quay_instances,
        quay_fast_parts,
        quay_quality_parts,
    })
}
/// Write a deterministic CPU-only report for agent comparison across revisions.
pub fn write_report() -> Result<()> {
    let report = validate()?;
    let path = Path::new("target/engine/visual-composition.json");
    std::fs::create_dir_all(path.parent().expect("report has parent"))?;
    std::fs::write(path, serde_json::to_string_pretty(&report)?)?;
    println!(
        "VISUAL PCG VERIFIED instances={} map={} relays={} cargo={} details={} stacks={} warehouse={} forklifts={} forklift_parts={} cranes={} crane_parts={} quay={} colliders={} report={}",
        report.world_instances,
        report.map_instances,
        report.relay_instances,
        report.cargo_instances,
        report.cargo_detail_instances,
        report.cargo_stack_count,
        report.warehouse_instances,
        report.forklift_count,
        report.forklift_instances,
        report.crane_count,
        report.crane_instances,
        report.quay_instances,
        report.map_colliders,
        path.display()
    );
    for visual in &report.relay_visuals {
        println!(
            "  {} debug={} release={} painted={} steel={} concrete={} emissive={}",
            visual.name,
            visual.debug_parts,
            visual.release_parts,
            visual.painted_parts,
            visual.steel_parts,
            visual.concrete_parts,
            visual.illuminated_parts
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn procedural_cabinet_visuals_and_object_ownership_meet_budgets() {
        let report = validate().expect("procedural visual check");
        assert_eq!(report.relay_visuals.len(), 3);
        assert!(report.relay_instances > 110);
        assert!(report.map_colliders > 300);
        assert!(report.cargo_stack_count > 15);
        assert!(report.cargo_instances > report.cargo_detail_instances);
        assert!(report.warehouse_instances > 25);
        assert_eq!(report.forklift_count, 1);
        assert_eq!(report.forklift_instances, report.forklift_quality_parts);
        assert_eq!(report.crane_count, 1);
        assert!(report.crane_fast_parts > 50);
        assert!(report.crane_quality_parts > report.crane_fast_parts);
        assert!(report.quay_instances >= 40);
        assert!(report.quay_quality_parts > report.quay_fast_parts);
    }
    #[test]
    fn sampled_visual_reports_are_deterministic() {
        let a = validate().expect("first");
        let b = validate().expect("second");
        assert_eq!(a.world_instances, b.world_instances);
        assert_eq!(a.relay_instances, b.relay_instances);
        assert_eq!(a.map_instances, b.map_instances);
        assert_eq!(a.cargo_instances, b.cargo_instances);
        assert_eq!(a.cargo_detail_instances, b.cargo_detail_instances);
        assert_eq!(a.warehouse_instances, b.warehouse_instances);
        assert_eq!(a.forklift_instances, b.forklift_instances);
        assert_eq!(a.forklift_quality_parts, b.forklift_quality_parts);
        assert_eq!(a.crane_instances, b.crane_instances);
        assert_eq!(a.crane_quality_parts, b.crane_quality_parts);
        assert_eq!(a.quay_instances, b.quay_instances);
    }
}
