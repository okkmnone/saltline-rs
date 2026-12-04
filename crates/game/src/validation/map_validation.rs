//! Lightweight map connectivity regression checks over the engine's real collision boxes.
//! No navigation AI, window, browser, shader pass or GPU is involved.
use crate::{
    mission::objects::MissionObjects,
    world::{EXTRACTION, Level, RELAY_POSITIONS, START},
};
use anyhow::{Result, ensure};
use engine::{
    math::Vector2,
    world::{
        navigation::{GridBounds, NavigationGrid},
        objects::CollisionGeometry,
    },
};
use serde::Serialize;
use std::path::Path;

/// A sampled, grid-based route estimate, not a gameplay pathfinding instruction.
#[derive(Debug, Serialize)]
pub struct CheckpointRoute {
    name: &'static str,
    steps: u32,
    distance: f32,
    explored: usize,
    arrival_x: f32,
    arrival_z: f32,
}

/// Navigation-probe summary for the playable map and objective regions.
#[derive(Debug, Serialize)]
pub struct MapReport {
    cell_size: f32,
    sampled_cells: usize,
    open_cells: usize,
    collision_boxes: usize,
    routes: Vec<CheckpointRoute>,
}

/// Probe reachability between the human start and mission-critical interaction regions.
pub fn validate() -> Result<MapReport> {
    let level = Level::new();
    let objects = MissionObjects::new(&level);
    let map = objects
        .world
        .find_by_name("Saltline Port")
        .expect("persistent map GameObject");
    let collision = &objects
        .world
        .get_component::<CollisionGeometry>(map)
        .expect("map collider component with automatic mesh shapes")
        .world;
    let cell_size = 0.55;
    let grid = NavigationGrid::new(
        collision,
        GridBounds {
            min: Vector2::new(-37.0, -28.0),
            max: Vector2::new(29.0, 27.0),
            cell_size,
        },
        0.32,
        1.8,
    );
    let objectives = [
        ("relay_a", RELAY_POSITIONS[0], 1.9),
        ("relay_b", RELAY_POSITIONS[1], 1.9),
        ("relay_c", RELAY_POSITIONS[2], 1.9),
        ("extraction", EXTRACTION, 2.4),
    ];
    let mut routes = Vec::new();
    for (name, target, tolerance) in objectives {
        let route = grid
            .find_path(collision, START, target, tolerance)
            .ok_or_else(|| anyhow::anyhow!("No sampled walking path from spawn to {name}"))?;
        ensure!(route.steps > 0, "Unexpected zero-length path to {name}");
        routes.push(CheckpointRoute {
            name,
            steps: route.steps,
            distance: route.distance,
            explored: route.explored,
            arrival_x: route.arrival.x,
            arrival_z: route.arrival.z,
        });
    }
    Ok(MapReport {
        cell_size,
        sampled_cells: grid.cell_count(),
        open_cells: grid.open_count(),
        collision_boxes: collision.boxes.len(),
        routes,
    })
}

/// Save a deterministic, machine-readable geometry coverage report.
pub fn write_report() -> Result<()> {
    let report = validate()?;
    let file = Path::new("target/engine/map-connectivity.json");
    std::fs::create_dir_all(file.parent().expect("report has parent"))?;
    std::fs::write(file, serde_json::to_string_pretty(&report)?)?;
    println!(
        "MAP VERIFIED sampled_cells={} open_cells={} collision_boxes={} routes={} report={}",
        report.sampled_cells,
        report.open_cells,
        report.collision_boxes,
        report.routes.len(),
        file.display()
    );
    for route in &report.routes {
        println!(
            "  {}: steps={} approx_distance={:.1}m explored={}",
            route.name, route.steps, route.distance, route.explored
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_objectives_reachable_from_spawn() {
        let report = validate().expect("all four mission regions must be reachable");
        assert_eq!(report.routes.len(), 4);
        assert!(report.open_cells > 4_000);
    }

    #[test]
    fn sampled_routes_are_deterministic() {
        let a = validate().expect("first path sample");
        let b = validate().expect("second path sample");
        let step_counts = |report: &MapReport| {
            report
                .routes
                .iter()
                .map(|route| route.steps)
                .collect::<Vec<_>>()
        };
        assert_eq!(step_counts(&a), step_counts(&b));
    }
}
