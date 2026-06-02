use std::path::PathBuf;

use serde_json::json;
use stfc_crew_optimizer_rust::core::combat_modifiers::aggregate_supported_modifiers;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::optimizer::{
    optimize_with_combat, Objective, OptimizationRequest,
};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::snapshot_store::load_snapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 2 {
        return Err(
            "usage: optimize_snapshot <latest-sync-snapshot.json> <target-id> [objective]".into(),
        );
    }

    let snapshot_path = PathBuf::from(&args[0]);
    let target_id = args[1].clone();
    let objective = args
        .get(2)
        .map(|value| parse_objective(value))
        .transpose()?
        .unwrap_or(Objective::KillsPerHull);

    let snapshot = load_snapshot(&snapshot_path)?;
    let static_catalog = StaticCatalog::embedded()?;
    let combat_catalog = CombatStaticCatalog::embedded()?;
    let profile = PlayerProfile::from_snapshot(&snapshot, &static_catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);
    let modifier_aggregation = aggregate_supported_modifiers(&snapshot, &combat_catalog);
    let report = optimize_with_combat(
        &static_catalog,
        &combat_catalog,
        &projection_sources,
        modifier_aggregation.totals,
        &profile,
        OptimizationRequest::new(target_id, objective),
    );

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "snapshot_path": snapshot_path,
            "objective": objective,
            "owned_ship_count": profile.owned_ships.len(),
            "owned_officer_count": profile.owned_officers.len(),
            "combat_ready_ship_count": projection_sources.player_ships.len(),
            "combat_gap_count": projection_sources.gaps.len(),
            "modifier_gap_count": modifier_aggregation.gaps.len(),
            "report": report,
        }))?
    );

    Ok(())
}

fn parse_objective(value: &str) -> Result<Objective, Box<dyn std::error::Error>> {
    match value {
        "standard-loot" | "standard_loot" => Ok(Objective::StandardLoot),
        "standard-loot-per-kill" | "standard_loot_per_kill" => Ok(Objective::StandardLootPerKill),
        "chest-loot" | "chest_loot" => Ok(Objective::ChestLoot),
        "faction-reputation" | "faction_reputation" => Ok(Objective::FactionReputation),
        "kills-per-hull" | "kills_per_hull" => Ok(Objective::KillsPerHull),
        other => Err(format!("unsupported objective: {other}").into()),
    }
}
