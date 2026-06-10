use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::json;
use stfc_crew_optimizer_rust::core::battle_projection::{
    project_observation_rows_observed_order, project_observation_rows_static_order,
};
use stfc_crew_optimizer_rust::core::battle_replay::replay_battlelogs_synced;
use stfc_crew_optimizer_rust::core::combat_observations::{
    apply_python_observation_overlays, extract_combat_observations, summarize_battle_states,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::snapshot_store::load_snapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[derive(Debug, Default, Serialize)]
struct BattleTypeAggregate {
    battle_count: usize,
    attack_count: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        return Err(
            "usage: audit_battlelogs <latest-sync-snapshot.json> [--overlay-jsonl <observations.jsonl>] [--full]"
                .into(),
        );
    }

    let snapshot_path = PathBuf::from(&args[0]);
    let mut include_full_projection = false;
    let mut static_order = false;
    let mut synced_replay = false;
    let mut overlay_path = None::<PathBuf>;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--full" => {
                include_full_projection = true;
                index += 1;
            }
            "--static-order" => {
                static_order = true;
                index += 1;
            }
            "--synced-replay" => {
                synced_replay = true;
                index += 1;
            }
            "--overlay-jsonl" => {
                let Some(path) = args.get(index + 1) else {
                    return Err("--overlay-jsonl requires a path".into());
                };
                overlay_path = Some(PathBuf::from(path));
                index += 2;
            }
            _ => {
                return Err(
                    "usage: audit_battlelogs <latest-sync-snapshot.json> [--overlay-jsonl <observations.jsonl>] [--static-order] [--full]"
                        .into(),
                );
            }
        }
    }
    let snapshot = load_snapshot(&snapshot_path)?;
    let catalog = CombatStaticCatalog::embedded()?;

    // Synced-input replay: reconstruct the optimizer's real inputs per battle from synced config
    // and compare projected player hull / win-loss to observed results.
    if synced_replay {
        let static_catalog = StaticCatalog::embedded()?;
        let mut replay = replay_battlelogs_synced(&snapshot, &static_catalog, &catalog);
        if !include_full_projection {
            replay.battles.clear();
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "snapshot_path": snapshot_path,
                "replay": replay,
            }))?
        );
        return Ok(());
    }

    let battlelog_count = snapshot.rows("battlelog").len();
    let mut export = extract_combat_observations(&snapshot);
    let overlay_applied_count = if let Some(path) = &overlay_path {
        let jsonl = std::fs::read_to_string(path)?;
        apply_python_observation_overlays(&mut export.rows, &jsonl)?
    } else {
        0
    };
    let summaries = summarize_battle_states(&export.rows);
    let projection = if static_order {
        project_observation_rows_static_order(export.rows.clone(), export.gaps.clone(), &catalog)
    } else {
        project_observation_rows_observed_order(export.rows.clone(), export.gaps.clone(), &catalog)
    };
    let mut gaps = BTreeMap::<String, usize>::new();
    for gap in &export.gaps {
        *gaps.entry(gap.clone()).or_default() += 1;
    }

    let mut by_battle_type = BTreeMap::<String, BattleTypeAggregate>::new();
    for summary in &summaries {
        let key = summary
            .battle_type
            .map(|battle_type| battle_type.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let aggregate = by_battle_type.entry(key).or_default();
        aggregate.battle_count += 1;
        aggregate.attack_count += summary.attack_count;
    }

    let projection_battles = include_full_projection.then_some(projection.battles);
    let output = json!({
            "snapshot_path": snapshot_path,
            "battlelog_count": battlelog_count,
            "overlay_path": overlay_path,
            "overlay_applied_count": overlay_applied_count,
            "decoded_attack_count": export.rows.len(),
            "decoded_battle_count": summaries.len(),
            "gap_count": export.gaps.len(),
            "gaps": gaps,
            "by_battle_type": by_battle_type,
            "battles": summaries,
            "projection": {
                "mode": projection.mode,
                "gap_count": projection.projection_gap_count,
                "gaps": projection.gaps,
                "summary": projection.summary,
                "by_battle_type": projection.by_battle_type,
                "battles": projection_battles,
            },
    });
    println!("{}", serde_json::to_string_pretty(&output)?);

    Ok(())
}
