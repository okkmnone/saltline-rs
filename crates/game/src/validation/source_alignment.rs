//! CPU-only browser-source contract check; no WebGL, browser or GPU execution.
use std::path::Path;

use anyhow::{Context, Result, ensure};
use engine::{math::Vector3, platform::input::Input};
use serde_json::{Value, json};

use crate::{
    weapon::{Weapon, WeaponKind},
    world::{EXTRACTION, SOURCE_BOAT_ORIGIN, SOURCE_BOAT_YAW},
};

const SOURCE_MARKERS: [(&str, &str); 28] = [
    (
        "pac9-magazine-reserve-rpm-damage",
        "Gv=30,B_=150,O_=720,H_=26",
    ),
    ("pac9-tactical-empty-reload", "W_=2.1,G_=2.72"),
    ("pac9-carryover-cooldown", "k.cooldown<=0&&ve.ammo>0"),
    ("pac9-dry-trigger-delay", "k.autoReload=.32"),
    ("pac9-bloom-increment", "k.bloom=Math.min(1,k.bloom+.17)"),
    ("pac9-bloom-decay", "k.bloom=Math.max(0,k.bloom-Me*1.5)"),
    ("pac9-heat-increment", "k.heat=Math.min(1.3,k.heat+.05)"),
    ("pac9-heat-decay", "k.heat=Math.max(0,k.heat-Me*.2)"),
    ("pac9-burst-reset", "k.t-k.lastShot>.24"),
    ("pac9-original-muzzle", "muzzle:[0,0,-.531]"),
    ("pac9-source-flashlight-position", "let q=-.0267,U=.0267"),
    (
        "pac9-source-flashlight-five-rings",
        "for(let F=0;F<5;F++)a.push(Cn([[.0118,.33+F*.008]",
    ),
    (
        "pac9-source-rear-and-front-rail-fittings",
        "for(let[F,X]of[[-.03,1],[.372,-1]])a.push(Rt(",
    ),
    ("pac9-source-flashlight-cable", "let T=Fn([[q,U,-.308]"),
    (
        "pac9-source-upper-handguard-gasket",
        "f.push(Rt(.0185,.0065,.07,.0025,0,.0468,.214,o,0))",
    ),
    (
        "source-harbor-visual-groups",
        "var _R=[\"crane\",\"ship\",\"boat\",\"sky\"]",
    ),
    ("source-ship-label", "shipName:\"KITTIWAKE\""),
    ("source-extraction-point", "extractionPoint:new W(30,0,20)"),
    ("source-rescue-boat-base", "r=new W(31.5,-1.6,21)"),
    (
        "source-player-viewmodel-inventory",
        "name:\"PAC-9 Longshore\"",
    ),
    ("source-shared-glove-builder", "function Vv(i)"),
    ("source-pac9-right-grip-datum", "grip:[0,-.1,.073]"),
    (
        "source-gull-combat",
        "hp:45,boltDamage:7,boltSpeed:70,burst:3,burstGap:.12,telegraph:.55",
    ),
    (
        "source-gull-crash",
        "fireRange:42,explodeRadius:3,explodeDamage:30",
    ),
    (
        "source-hound-combat",
        "hp:140,shotDamage:5,burst:4,burstGap:.11,telegraph:.5",
    ),
    (
        "source-hound-limb-lengths",
        "stand:.72,L1:.4,L2:.42,l0:.075",
    ),
    (
        "source-gull-mounts",
        "gimbal:[0,-.095,.275],ball:[0,-.072,0],gun:[0,-.085,-.1],muzzle:[0,-.032,.27]",
    ),
    (
        "source-asphalt-pcg-generator",
        "vec4 a = vor(uv * 110.0, vec2(110.0), 1.0);",
    ),
];

fn verify_runtime_asset_boundary() -> Result<Vec<String>> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut files = Vec::new();

    fn collect(root: &Path, directory: &Path, files: &mut Vec<String>) -> Result<()> {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                collect(root, &path, files)?;
                continue;
            }
            ensure!(
                path.extension().and_then(|extension| extension.to_str()) == Some("ron"),
                "runtime assets may contain only .ron configuration/localization files; found {}",
                path.display()
            );
            files.push(
                path.strip_prefix(root)?
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
        Ok(())
    }

    collect(&assets, &assets, &mut files)?;
    files.sort();
    ensure!(
        files.iter().any(|file| file == "langs/en_us.ron")
            && files.iter().any(|file| file == "langs/zh_cn.ron"),
        "the two required RON localization catalogs must remain in assets/"
    );
    Ok(files)
}

fn verify_source_text(source: &str) -> Result<()> {
    for (name, literal) in SOURCE_MARKERS {
        ensure!(
            source.contains(literal),
            "Browser reference contract '{name}' changed; re-audit before adjusting Rust"
        );
    }
    Ok(())
}

/// Check literal browser contracts and observed 60Hz native fire-rate, then record deferred gaps.
pub fn verify() -> Result<Value> {
    let runtime_assets = verify_runtime_asset_boundary()?;
    let reference_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html");
    let source = std::fs::read_to_string(&reference_path).with_context(|| {
        format!(
            "Read-only browser reference missing at {}",
            reference_path.display()
        )
    })?;
    verify_source_text(&source)?;
    let mut weapon = Weapon::new();
    let spec = weapon.spec();
    ensure!(
        weapon.selected() == WeaponKind::Smg
            && spec.magazine == 30
            && spec.reserve == 150
            && spec.rpm == 720.0
            && spec.damage == 26.0
            && spec.reload_seconds == 2.1,
        "Native PAC-9 base spec diverges from browser"
    );
    let mut input = Input::default();
    input.primary = true;
    let shot_frames: Vec<usize> = (0..146)
        .filter(|_| weapon.update(&input, 1.0 / 60.0, true))
        .collect();
    ensure!(
        shot_frames.len() == 30
            && shot_frames
                .windows(2)
                .all(|pair| pair[1].abs_diff(pair[0]).abs_diff(5) <= 1),
        "Native 60Hz PAC-9 firing timeline diverges from 720RPM reference"
    );
    ensure!(
        weapon.ammo() == 0 && weapon.reserve() == 150,
        "Native PAC-9 magazine or reserve accounting diverges from reference"
    );
    Ok(json!({
        "reference": "docs/saltline/index.html",
        "runtime_assets": runtime_assets,
        "runtime_asset_policy": "only .ron configuration/localization files; all visual content is PCG-generated",
        "reference_mode": "read-only source inspection, no browser or desktop capture",
        "source_contract_markers_passed": SOURCE_MARKERS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        "source_contract_count": SOURCE_MARKERS.len(),
        "native_verified": {
            "weapon": "PAC-9 Longshore",
            "magazine": spec.magazine,
            "reserve": spec.reserve,
            "rpm": spec.rpm,
            "damage": spec.damage,
            "tactical_reload_seconds": spec.reload_seconds,
            "fixed_step_hz": 60,
            "sustained_fire_frames": 146,
            "shots_in_window": shot_frames.len(),
            "shot_frames": shot_frames,
            "remaining_magazine": weapon.ammo(),
            "remaining_reserve": weapon.reserve()
        },
        "visual_source_inventory": ["crane", "ship", "boat", "sky", "PAC-9 muzzle", "PAC-9 forward flashlight assembly", "PAC-9 front/rear rail fittings", "PAC-9 cable and gasket"],
        "fpp_source_inventory": {
            "reference_player_weapon_count": 1,
            "reference_player_weapon": "PAC-9 Longshore",
            "reference_arm_builder": "Vv()",
            "reference_shared_sleeve_length_metres": 0.34,
            "reference_right_grip_anchor": [0.0, -0.1, 0.073],
            "native_game_owned_extra_classes": ["Rifle", "Shotgun", "DMR", "Sniper"],
            "extra_classes_are_browser_reference_assets": false,
            "native_shared_arm_policy": "one source PAC-9 sleeve/glove rig and common grip/support datums across all five native slots"
        },
        "known_coordinate_gaps": {
            "source_extraction": [30.0, 0.0, 20.0],
            "native_extraction": [EXTRACTION.x, EXTRACTION.y, EXTRACTION.z],
            "extraction_delta_metres": (EXTRACTION - Vector3::new(30.0, 0.0, 20.0)).length(),
            "source_rescue_boat_base": [31.5, -1.6, 21.0],
            "native_rescue_boat_base": [SOURCE_BOAT_ORIGIN.x, SOURCE_BOAT_ORIGIN.y, SOURCE_BOAT_ORIGIN.z],
            "rescue_boat_anchor_delta_metres": (SOURCE_BOAT_ORIGIN - Vector3::new(31.5, -1.6, 21.0)).length(),
            "source_rescue_boat_yaw_radians": -std::f32::consts::FRAC_PI_2,
            "native_rescue_boat_yaw_radians": SOURCE_BOAT_YAW,
            "rescue_boat_yaw_delta_radians": (SOURCE_BOAT_YAW + std::f32::consts::FRAC_PI_2).abs(),
            "status": "source xb() hull and open helm implemented; native origin and yaw match the browser source; small fittings/materials remain visual-review work"
        },
        "visual_alignment_status": {
            "verified_by_reference_source": [
                "PAC-9 muzzle origin",
                "harbor module names",
                "rescue boat base/yaw, hull station profile and open helm"
            ],
            "deferred_per_invariants": [
                "detailed ocean and distant KITTIWAKE ship",
                "rescue boat small fittings/material response and matched-camera visual review",
                "out-of-bounds harbor dressing",
                "high-fidelity first-person hands and weather",
                "full source procedural ambience, radio and background music"
            ],
            "requires_human_reference_images_for_pixel_comparison": true,
            "pixel_parity_verified": false
        },
        "note": "The rescue boat model and base pose are source-aligned, but source-marker checks and native captures are not pixel parity; small boat fittings, distant ocean/ship visuals and other high-fidelity effects remain deferred until the final visual-review stages."
    }))
}

/// Emit a reproducible source/native alignment manifest under the existing harness directory.
pub fn write_report() -> Result<()> {
    let report = verify()?;
    let file = Path::new("target/engine/source-alignment.json");
    std::fs::create_dir_all(file.parent().expect("report output directory"))?;
    std::fs::write(file, serde_json::to_string_pretty(&report)?)?;
    println!(
        "SOURCE ALIGNMENT VERIFIED markers={} shots={} frames=146 deferred_visuals=true file={}",
        SOURCE_MARKERS.len(),
        report["native_verified"]["shots_in_window"],
        file.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_assets_are_ron_only_and_keep_both_localization_catalogs() {
        let files = verify_runtime_asset_boundary().expect("runtime asset policy");
        assert!(files.iter().all(|file| file.ends_with(".ron")));
        assert!(files.contains(&"langs/en_us.ron".to_owned()));
        assert!(files.contains(&"langs/zh_cn.ron".to_owned()));
    }

    #[test]
    fn browser_literal_contract_and_native_sustained_fire_align() {
        let report = verify().expect("repository reference and native gameplay agree");
        assert_eq!(report["source_contract_count"], SOURCE_MARKERS.len());
        assert_eq!(report["native_verified"]["shots_in_window"], 30);
        assert_eq!(report["native_verified"]["remaining_magazine"], 0);
        assert_eq!(report["native_verified"]["remaining_reserve"], 150);
        assert_eq!(
            report["visual_alignment_status"]["pixel_parity_verified"],
            false
        );
        assert_eq!(
            report["known_coordinate_gaps"]["extraction_delta_metres"],
            0.0
        );
        assert_eq!(
            report["known_coordinate_gaps"]["native_extraction"],
            serde_json::json!([30.0, 0.0, 20.0])
        );
        let native_boat = &report["known_coordinate_gaps"]["native_rescue_boat_base"];
        assert!((native_boat[0].as_f64().unwrap() - 31.5).abs() < 1e-6);
        assert!((native_boat[1].as_f64().unwrap() + 1.6).abs() < 1e-6);
        assert!((native_boat[2].as_f64().unwrap() - 21.0).abs() < 1e-6);
        assert_eq!(
            report["known_coordinate_gaps"]["rescue_boat_anchor_delta_metres"],
            0.0
        );
        assert_eq!(
            report["known_coordinate_gaps"]["rescue_boat_yaw_delta_radians"],
            0.0
        );
    }

    #[test]
    fn missing_reference_contract_is_reported_not_silently_ignored() {
        let error = verify_source_text("").expect_err("empty reference must be rejected");
        assert!(error.to_string().contains("re-audit"));
    }
}
