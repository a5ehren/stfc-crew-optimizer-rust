use std::collections::BTreeSet;

use serde_json::{json, Value};
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::optimizer::{
    optimize, optimize_with_combat, ExactnessStatus, Objective, OptimizationRequest,
};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[test]
fn target_search_matches_in_game_name_case_insensitively() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");

    let matches = catalog.search_targets("trader");

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].id, "hostile-trader-39");
    assert_eq!(matches[0].display_name, "Orion Trader 39");
}

#[test]
fn player_profile_resolves_owned_ships_and_officers_from_latest_snapshot() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let snapshot = snapshot_with_owned_fleet();

    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);

    assert_eq!(profile.owned_ships.len(), 2);
    assert!(profile.owned_ships.iter().any(|ship| {
        ship.ship_id == "player-botany-bay" && ship.spec.display_name == "Botany Bay"
    }));
    assert_eq!(profile.owned_officers.len(), 4);
    assert!(profile.missing_inputs.is_empty());
}

#[test]
fn player_profile_resolves_numeric_sync_hull_ids_through_catalog_aliases() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let mut snapshot = snapshot_with_owned_fleet();
    snapshot
        .by_type
        .get_mut("ship")
        .expect("ships exist")
        .insert(
            "player-botany-bay".to_string(),
            json!({
                "type": "ship",
                "psid": "player-botany-bay",
                "hull_id": 200,
                "level": 35,
                "tier": 7
            }),
        );

    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);

    assert!(profile.owned_ships.iter().any(|ship| {
        ship.ship_id == "player-botany-bay" && ship.spec.display_name == "Botany Bay"
    }));
    assert!(profile.missing_inputs.is_empty());
}

#[test]
fn player_profile_ignores_known_non_crew_officer_rows() {
    let mut fixture = serde_json::from_str::<Value>(FIXTURE).expect("fixture json parses");
    fixture["non_crew_officer_ids"] = json!(["commander-1"]);
    let catalog_json = serde_json::to_string(&fixture).expect("fixture serializes");
    let catalog = StaticCatalog::from_json(&catalog_json).expect("catalog parses");
    let mut snapshot = snapshot_with_owned_fleet();
    snapshot
        .by_type
        .entry("officer".to_string())
        .or_default()
        .insert(
            "commander-1".to_string(),
            json!({"type":"officer","oid":"commander-1","rank":14,"level":70}),
        );

    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);

    assert_eq!(profile.owned_officers.len(), 4);
    assert!(profile.missing_inputs.is_empty());
}

#[test]
fn optimizer_scores_reward_objectives_per_hull_spent_and_returns_top_three() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&snapshot_with_owned_fleet(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::StandardLoot),
    );

    assert!(report.missing_inputs.is_empty());
    assert_eq!(report.results.len(), 3);
    assert_eq!(report.results[0].ship.spec.display_name, "Botany Bay");
    assert_eq!(report.results[0].crew.captain.display_name, "Loot Captain");
    assert!(report.results[0].score > report.results[1].score);
    assert_eq!(report.results[0].score_label, "standard loot per hull");
}

#[test]
fn optimizer_can_rank_standard_loot_per_kill_without_hull_spent_penalty() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&snapshot_with_owned_fleet(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::StandardLootPerKill),
    );

    assert!(report.missing_inputs.is_empty());
    assert_eq!(report.results.len(), 3);
    assert_eq!(report.results[0].crew.captain.display_name, "Loot Captain");
    assert_eq!(report.results[0].score_label, "standard loot per kill");
    assert_eq!(
        report.results[0].score,
        report.results[0].projection.reward_per_kill
    );
    assert_eq!(report.results[0].projection.reward_per_kill, 2040.0);
}

#[test]
fn optimizer_falls_back_to_all_ships_when_counter_ship_is_missing() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&snapshot_without_counter_ship(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::ChestLoot),
    );

    assert_eq!(report.results.len(), 3);
    assert_eq!(report.results[0].ship.spec.display_name, "Bortas");
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("specialty counter")));
}

#[test]
fn optimizer_uses_ship_side_specialty_mapping_when_target_has_no_counter_field() {
    let catalog = StaticCatalog::from_json(SHIP_SIDE_COUNTER_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&snapshot_with_owned_fleet(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::StandardLoot),
    );

    assert_eq!(report.results.len(), 3);
    assert!(report
        .results
        .iter()
        .all(|result| result.ship.spec.display_name == "Botany Bay"));
    assert!(report.warnings.is_empty());
}

#[test]
fn embedded_catalog_optimizer_uses_nx01_for_xindi_aquatic_counter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");
    let snapshot = snapshot_with_nx01_and_embedded_officers(&catalog);
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("target-hull-1764707521", Objective::StandardLoot),
    );

    assert!(profile
        .owned_ships
        .iter()
        .any(|ship| ship.spec.id == "2289346504"));
    assert!(report.missing_inputs.is_empty());
    assert!(!report.results.is_empty());
    assert!(report
        .results
        .iter()
        .all(|result| result.ship.spec.id == "2289346504"));
}

#[test]
fn optimizer_uses_combat_projection_sources_when_available() {
    let catalog = StaticCatalog::from_json(COMBAT_OPTIMIZER_FIXTURE).expect("catalog parses");
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_FIXTURE_CATALOG).expect("combat");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in ["101", "102", "103"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    assert!(report.missing_inputs.is_empty());
    assert_eq!(report.results.len(), 1);
    assert_eq!(
        report.audit.as_ref().expect("audit").exactness_status,
        ExactnessStatus::Exact
    );
    assert!(report
        .results
        .iter()
        .all(|result| result.projection.hull_capacity == 1000.0));
    assert!(report
        .results
        .iter()
        .all(|result| result.projection.hull_capacity != 999_999.0));
    assert!(report
        .results
        .iter()
        .all(|result| !result.confidence.contains("placeholder")));
}

#[ignore]
#[test]
fn combat_optimizer_selects_below_deck_officers_for_core_stat_projection() {
    let mut fixture =
        serde_json::from_str::<Value>(COMBAT_OPTIMIZER_FIXTURE).expect("fixture json parses");
    fixture["officer_core_stat_multipliers"] = json!({
        "1": {"1": 1.0, "2": 1.0, "3": 1.0}
    });
    fixture["officer_core_stat_thresholds"] = json!({
        "3": [
            {"threshold": 50.0, "bonus": 1.0}
        ]
    });
    fixture["officers"] = json!([
        {"id":"101","display_name":"A","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"captain_ability_id":"cap-a","officer_ability_id":"side-a"},
        {"id":"102","display_name":"B","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"captain_ability_id":"cap-b","officer_ability_id":"side-b"},
        {"id":"103","display_name":"C","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"officer_ability_id":"side-c"},
        {"id":"104","display_name":"Z Health Below","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":100.0,"below_deck_ability_id":"below-z"}
    ]);
    fixture["ships"][0]["core_stat_modifiers"] = json!([
        {"stat": "OFFICERCORESTATTYPE_HEALTH", "bonus": 3.5, "threshold": 75.0}
    ]);
    let catalog_json = serde_json::to_string(&fixture).expect("fixture serializes");
    let catalog = StaticCatalog::from_json(&catalog_json).expect("catalog parses");
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_FIXTURE_CATALOG).expect("combat");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in ["101", "102", "103", "104"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    assert!(report.missing_inputs.is_empty());
    let result = report.results.first().expect("top result");
    assert_eq!(result.crew.below_deck.len(), 1);
    assert_eq!(result.crew.below_deck[0].display_name, "Z Health Below");
    let bridge_ids = result
        .crew
        .officers
        .iter()
        .chain(std::iter::once(&result.crew.captain))
        .map(|officer| officer.officer_id.as_str())
        .collect::<BTreeSet<_>>();
    assert!(result
        .crew
        .below_deck
        .iter()
        .all(|officer| !bridge_ids.contains(officer.officer_id.as_str())));
    assert_eq!(result.projection.hull_capacity, 2000.0);
}

#[test]
fn combat_optimizer_core_stat_thresholds_require_matching_ship_core_modifier() {
    let mut fixture =
        serde_json::from_str::<Value>(COMBAT_OPTIMIZER_FIXTURE).expect("fixture json parses");
    fixture["officer_core_stat_multipliers"] = json!({
        "1": {"1": 1.0}
    });
    fixture["officer_core_stat_thresholds"] = json!({
        "3": [
            {"threshold": 50.0, "bonus": 1.0}
        ]
    });
    fixture["officers"] = json!([
        {"id":"101","display_name":"A","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"captain_ability_id":"cap-a","officer_ability_id":"side-a"},
        {"id":"102","display_name":"B","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"captain_ability_id":"cap-b","officer_ability_id":"side-b"},
        {"id":"103","display_name":"C","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":0.0,"officer_ability_id":"side-c"},
        {"id":"104","display_name":"Z Health Below","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"rarity":"RARITY_COMMON","core_health":100.0,"below_deck_ability_id":"below-z"}
    ]);
    let catalog_json = serde_json::to_string(&fixture).expect("fixture serializes");
    let catalog = StaticCatalog::from_json(&catalog_json).expect("catalog parses");
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_FIXTURE_CATALOG).expect("combat");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in ["101", "102", "103", "104"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    assert!(report.missing_inputs.is_empty());
    let result = report.results.first().expect("top result");
    assert_eq!(result.projection.hull_capacity, 1000.0);
}

#[test]
fn kills_per_hull_uses_offense_and_defense_contributions() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&snapshot_with_owned_fleet(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::KillsPerHull),
    );

    assert_eq!(
        report.results[0].crew.captain.display_name,
        "Shield Captain"
    );
    assert!(report.results[0]
        .explanation
        .iter()
        .any(|line| line.contains("offense")));
    assert!(report.results[0]
        .explanation
        .iter()
        .any(|line| line.contains("defense")));
}
#[ignore]

#[test]
fn optimizer_bounds_large_synced_roster() {
    let mut fixture = serde_json::from_str::<Value>(FIXTURE).expect("fixture json parses");
    let officers = fixture["officers"]
        .as_array_mut()
        .expect("fixture officers are an array");
    for index in 200..260 {
        officers.push(json!({
            "id": index.to_string(),
            "display_name": format!("Bench Officer {index}"),
            "attack_bonus": 0.01,
            "defense_bonus": 0.01,
            "loot_bonus_by_rank": [],
            "rep_bonus_by_rank": []
        }));
    }
    let catalog_json = serde_json::to_string(&fixture).expect("fixture serializes");
    let catalog = StaticCatalog::from_json(&catalog_json).expect("catalog parses");
    let mut snapshot = snapshot_with_owned_fleet();
    for index in 200..260 {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                index.to_string(),
                json!({"type":"officer","oid":index.to_string(),"rank":1,"level":1}),
            );
    }
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::StandardLoot),
    );

    assert_eq!(report.results.len(), 3);
    assert_eq!(report.results[0].crew.captain.display_name, "Loot Captain");
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("evaluating top 24 of 64 eligible captain candidates")));
}

#[test]
fn optimizer_prefilters_pvp_only_and_slotless_bridge_officers() {
    let catalog = StaticCatalog::from_json(SLOT_FILTER_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&slot_filter_snapshot(), &catalog);

    let report = optimize(
        &catalog,
        &profile,
        OptimizationRequest::new("hostile-trader-39", Objective::StandardLoot),
    );

    let result = report.results.first().expect("top result");
    assert_eq!(result.crew.captain.display_name, "Hostile Captain");
    assert!(!result.results_bridge_names().contains(&"PvP Captain"));
    assert!(!result.results_bridge_names().contains(&"Mining Specialist"));
    assert!(report
        .results
        .iter()
        .all(|result| result.crew.captain.display_name != "Mining Specialist"));
    assert!(report
        .results
        .iter()
        .all(|result| !result.results_bridge_names().contains(&"Mining Specialist")));
    assert!(report.warnings.is_empty());
}

#[test]
fn combat_optimizer_prefilters_below_deck_officers_without_non_pvp_below_skill() {
    let catalog = StaticCatalog::from_json(SLOT_FILTER_COMBAT_FIXTURE).expect("catalog parses");
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_FIXTURE_CATALOG).expect("combat");
    let profile = PlayerProfile::from_snapshot(&slot_filter_combat_snapshot(), &catalog);
    let projection_sources =
        build_projection_sources(&slot_filter_combat_snapshot(), &combat_catalog);

    let report = optimize_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    let result = report.results.first().expect("top result");
    assert_eq!(
        result
            .crew
            .below_deck
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Good Below"]
    );
    assert!(report.results.iter().all(|result| result
        .crew
        .below_deck
        .iter()
        .all(|officer| officer.display_name != "Cargo Below")));
    assert!(report
        .warnings
        .iter()
        .all(|warning| !warning.contains("below-deck candidates")));
}

trait ResultBridgeNames {
    fn results_bridge_names(&self) -> Vec<&str>;
}

impl ResultBridgeNames for stfc_crew_optimizer_rust::core::optimizer::OptimizationResult {
    fn results_bridge_names(&self) -> Vec<&str> {
        self.crew
            .officers
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect()
    }
}

fn snapshot_with_owned_fleet() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-botany-bay".to_string(),
            json!({
                "type": "ship",
                "psid": "player-botany-bay",
                "hull": "ship-botany-bay",
                "level": 35,
                "tier": 7
            }),
        );
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-bortas".to_string(),
            json!({
                "type": "ship",
                "psid": "player-bortas",
                "hull": "ship-bortas",
                "level": 34,
                "tier": 6
            }),
        );

    for oid in ["101", "102", "103", "104"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":3,"level":20}),
            );
    }

    snapshot
}

fn snapshot_without_counter_ship() -> RawSnapshot {
    let mut snapshot = snapshot_with_owned_fleet();
    snapshot
        .by_type
        .get_mut("ship")
        .expect("ships exist")
        .remove("player-botany-bay");
    snapshot
}

fn snapshot_with_nx01_and_embedded_officers(catalog: &StaticCatalog) -> RawSnapshot {
    let mut snapshot = RawSnapshot {
        version: 1,
        ..Default::default()
    };
    snapshot.by_type.insert(
        "ship".to_string(),
        [
            (
                "player-nx01".to_string(),
                json!({
                    "type": "ship",
                    "psid": "player-nx01",
                    "hull_id": "2289346504",
                    "level": 25,
                    "tier": 5
                }),
            ),
            (
                "player-other".to_string(),
                json!({
                    "type": "ship",
                    "psid": "player-other",
                    "hull_id": 644714972,
                    "level": 41,
                    "tier": 9
                }),
            ),
        ]
        .into_iter()
        .collect(),
    );
    snapshot.by_type.insert(
        "officer".to_string(),
        catalog
            .officers
            .iter()
            .take(4)
            .map(|officer| {
                (
                    officer.id.clone(),
                    json!({
                        "type": "officer",
                        "oid": officer.id,
                        "rank": 3,
                        "level": 20
                    }),
                )
            })
            .collect(),
    );
    snapshot
}

fn slot_filter_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-botany-bay".to_string(),
            json!({
                "type": "ship",
                "psid": "player-botany-bay",
                "hull": "ship-botany-bay",
                "level": 35,
                "tier": 7
            }),
        );

    for oid in ["201", "202", "203", "204", "205", "206"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":3,"level":20}),
            );
    }

    snapshot
}

fn slot_filter_combat_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in ["301", "302", "303", "304", "305", "306", "307"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    snapshot
}

const FIXTURE: &str = r#"{
  "build_label": "optimizer-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "hostile-trader-39",
      "display_name": "Orion Trader 39",
      "class": "hostile",
      "level": 39,
      "faction": "orion",
      "hull_type": "explorer",
      "attack": 900.0,
      "defense": 700.0,
      "hull": 2600.0,
      "standard_loot": 1200.0,
      "chest_loot": 9000.0,
      "faction_reputation": 75.0,
      "ship_slots": 1,
      "specialty_ship_id": "ship-botany-bay"
    }
  ],
  "ships": [
    {
      "id": "ship-botany-bay",
      "display_name": "Botany Bay",
      "sync_hull_ids": ["200"],
      "hull_type": "survey",
      "attack": 850.0,
      "defense": 640.0,
      "hull": 5200.0,
      "specialty_target_ids": ["hostile-trader-39"]
    },
    {
      "id": "ship-bortas",
      "display_name": "Bortas",
      "sync_hull_ids": ["201"],
      "hull_type": "battleship",
      "attack": 1050.0,
      "defense": 760.0,
      "hull": 4800.0,
      "specialty_target_ids": []
    }
  ],
  "officers": [
    {
      "id": "101",
      "display_name": "Loot Captain",
      "attack_bonus": 0.20,
      "defense_bonus": 0.02,
      "loot_bonus_by_rank": [0.35],
      "rep_bonus_by_rank": [],
      "captain_ability_id": "cap-loot",
      "officer_ability_id": "side-loot"
    },
    {
      "id": "102",
      "display_name": "Shield Captain",
      "attack_bonus": 0.14,
      "defense_bonus": 0.32,
      "loot_bonus_by_rank": [],
      "rep_bonus_by_rank": [],
      "captain_ability_id": "cap-shield",
      "officer_ability_id": "side-shield"
    },
    {
      "id": "103",
      "display_name": "Damage Officer",
      "attack_bonus": 0.22,
      "defense_bonus": 0.01,
      "loot_bonus_by_rank": [],
      "rep_bonus_by_rank": [],
      "officer_ability_id": "side-damage"
    },
    {
      "id": "104",
      "display_name": "Reputation Officer",
      "attack_bonus": 0.03,
      "defense_bonus": 0.08,
      "loot_bonus_by_rank": [],
      "rep_bonus_by_rank": [0.25],
      "officer_ability_id": "side-rep"
    }
  ]
}"#;

const SHIP_SIDE_COUNTER_FIXTURE: &str = r#"{
  "build_label": "optimizer-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "hostile-trader-39",
      "display_name": "Orion Trader 39",
      "class": "hostile",
      "level": 39,
      "faction": "orion",
      "hull_type": "explorer",
      "attack": 900.0,
      "defense": 700.0,
      "hull": 2600.0,
      "standard_loot": 1200.0,
      "chest_loot": 9000.0,
      "faction_reputation": 75.0,
      "ship_slots": 1
    }
  ],
  "ships": [
    {
      "id": "ship-botany-bay",
      "display_name": "Botany Bay",
      "sync_hull_ids": ["200"],
      "hull_type": "survey",
      "attack": 850.0,
      "defense": 640.0,
      "hull": 5200.0,
      "specialty_target_ids": ["hostile-trader-39"]
    },
    {
      "id": "ship-bortas",
      "display_name": "Bortas",
      "sync_hull_ids": ["201"],
      "hull_type": "battleship",
      "attack": 1050.0,
      "defense": 760.0,
      "hull": 4800.0,
      "specialty_target_ids": []
    }
  ],
  "officers": [
    {"id":"101","display_name":"Loot Captain","attack_bonus":0.20,"defense_bonus":0.02,"loot_bonus_by_rank":[0.35],"rep_bonus_by_rank":[],"captain_ability_id":"cap-loot","officer_ability_id":"side-loot"},
    {"id":"102","display_name":"Shield Captain","attack_bonus":0.14,"defense_bonus":0.32,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"captain_ability_id":"cap-shield","officer_ability_id":"side-shield"},
    {"id":"103","display_name":"Damage Officer","attack_bonus":0.22,"defense_bonus":0.01,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"officer_ability_id":"side-damage"},
    {"id":"104","display_name":"Reputation Officer","attack_bonus":0.03,"defense_bonus":0.08,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[0.25],"officer_ability_id":"side-rep"}
  ]
}"#;

const SLOT_FILTER_FIXTURE: &str = r#"{
  "build_label": "slot-filter-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "hostile-trader-39",
      "display_name": "Orion Trader 39",
      "class": "hostile",
      "level": 39,
      "faction": "orion",
      "hull_type": "explorer",
      "attack": 900.0,
      "defense": 700.0,
      "hull": 2600.0,
      "standard_loot": 1200.0,
      "chest_loot": 9000.0,
      "faction_reputation": 75.0,
      "ship_slots": 1,
      "specialty_ship_id": "ship-botany-bay"
    }
  ],
  "ships": [
    {
      "id": "ship-botany-bay",
      "display_name": "Botany Bay",
      "sync_hull_ids": ["200"],
      "hull_type": "survey",
      "attack": 850.0,
      "defense": 640.0,
      "hull": 5200.0,
      "specialty_target_ids": ["hostile-trader-39"]
    }
  ],
  "officers": [
    {
      "id": "201",
      "display_name": "Hostile Captain",
      "captain_ability_id": "cap-hostile",
      "officer_ability_id": "side-hostile-captain",
      "attack_bonus": 0.10,
      "defense_bonus": 0.10,
      "loot_bonus_by_rank": [0.10],
      "rep_bonus_by_rank": []
    },
    {
      "id": "202",
      "display_name": "PvP Captain",
      "captain_ability_id": "cap-pvp",
      "captain_ability_pvp_only": true,
      "officer_ability_id": "side-pvp",
      "officer_ability_pvp_only": true,
      "attack_bonus": 0.90,
      "defense_bonus": 0.90,
      "loot_bonus_by_rank": [0.90],
      "rep_bonus_by_rank": []
    },
    {
      "id": "203",
      "display_name": "No Captain Skill",
      "officer_ability_id": "side-hostile-no-captain",
      "attack_bonus": 0.80,
      "defense_bonus": 0.80,
      "loot_bonus_by_rank": [0.80],
      "rep_bonus_by_rank": []
    },
    {
      "id": "206",
      "display_name": "Mining Specialist",
      "captain_ability_id": "cap-mining",
      "captain_ability_non_combat_only": true,
      "officer_ability_id": "side-cargo",
      "officer_ability_non_combat_only": true,
      "attack_bonus": 0.95,
      "defense_bonus": 0.95,
      "loot_bonus_by_rank": [0.95],
      "rep_bonus_by_rank": []
    },
    {
      "id": "204",
      "display_name": "Hostile Side One",
      "officer_ability_id": "side-hostile-one",
      "attack_bonus": 0.05,
      "defense_bonus": 0.05,
      "loot_bonus_by_rank": [0.05],
      "rep_bonus_by_rank": []
    },
    {
      "id": "205",
      "display_name": "Hostile Side Two",
      "officer_ability_id": "side-hostile-two",
      "attack_bonus": 0.04,
      "defense_bonus": 0.04,
      "loot_bonus_by_rank": [0.04],
      "rep_bonus_by_rank": []
    }
  ]
}"#;

const COMBAT_OPTIMIZER_FIXTURE: &str = r#"{
  "build_label": "optimizer-combat-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "target-hull-hostile-hull",
      "display_name": "Hostile 1",
      "class": "hostile",
      "level": 1,
      "hull_type": "explorer",
      "standard_loot": 100.0,
      "chest_loot": 100.0,
      "faction_reputation": 10.0,
      "ship_slots": 1
    }
  ],
  "ships": [
    {
      "id": "ship-real",
      "display_name": "Real Ship",
      "sync_hull_ids": ["player-hull"],
      "hull_type": "battleship",
      "attack": 1.0,
      "defense": 1.0,
      "hull": 999999.0,
      "specialty_target_ids": []
    }
  ],
  "officers": [
    {"id":"101","display_name":"A","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"captain_ability_id":"cap-a","officer_ability_id":"side-a"},
    {"id":"102","display_name":"B","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"captain_ability_id":"cap-b","officer_ability_id":"side-b"},
    {"id":"103","display_name":"C","attack_bonus":0.0,"defense_bonus":0.0,"loot_bonus_by_rank":[],"rep_bonus_by_rank":[],"officer_ability_id":"side-c"}
  ]
}"#;

const SLOT_FILTER_COMBAT_FIXTURE: &str = r#"{
  "build_label": "slot-filter-combat-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "officer_core_stat_multipliers": {
    "1": {"1": 1.0, "2": 1.0, "3": 1.0}
  },
  "officer_core_stat_thresholds": {
    "3": [
      {"threshold": 50.0, "bonus": 1.0}
    ]
  },
  "targets": [
    {
      "id": "target-hull-hostile-hull",
      "display_name": "Hostile 1",
      "class": "hostile",
      "level": 1,
      "hull_type": "explorer",
      "standard_loot": 100.0,
      "chest_loot": 100.0,
      "faction_reputation": 10.0,
      "ship_slots": 1
    }
  ],
  "ships": [
    {
      "id": "ship-real",
      "display_name": "Real Ship",
      "sync_hull_ids": ["player-hull"],
      "hull_type": "battleship",
      "attack": 1.0,
      "defense": 1.0,
      "hull": 999999.0,
      "specialty_target_ids": [],
      "core_stat_modifiers": [
        {"stat": "OFFICERCORESTATTYPE_HEALTH"}
      ]
    }
  ],
  "officers": [
    {
      "id": "301",
      "display_name": "Good Captain",
      "captain_ability_id": "cap-hostile",
      "officer_ability_id": "side-hostile-captain",
      "core_health": 1.0
    },
    {
      "id": "302",
      "display_name": "Good Side One",
      "officer_ability_id": "side-hostile-one",
      "core_health": 1.0
    },
    {
      "id": "303",
      "display_name": "Good Side Two",
      "officer_ability_id": "side-hostile-two",
      "core_health": 1.0
    },
    {
      "id": "304",
      "display_name": "Good Below",
      "below_deck_ability_id": "below-hostile",
      "core_health": 60.0
    },
    {
      "id": "305",
      "display_name": "PvP Below",
      "below_deck_ability_id": "below-pvp",
      "below_deck_ability_pvp_only": true,
      "core_health": 500.0
    },
    {
      "id": "307",
      "display_name": "Cargo Below",
      "below_deck_ability_id": "below-cargo",
      "below_deck_ability_non_combat_only": true,
      "core_health": 700.0
    },
    {
      "id": "306",
      "display_name": "No Below Skill",
      "core_health": 400.0
    }
  ]
}"#;

const COMBAT_FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-armor","player-shield","player-engine","player-weapon"]},
    "hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-armor","hostile-shield","hostile-engine","hostile-weapon"]}
  },
  "components": {
    "player-armor": {"id":"player-armor","name":"Armor","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0,"armor_plating":100.0},
    "player-shield": {"id":"player-shield","name":"Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":500.0,"shield_absorption":100.0,"shield_mitigation":0.8},
    "player-engine": {"id":"player-engine","name":"Engine","component_type":"COMPONENTTYPE_IMPULSE","dodge":100.0},
    "player-weapon": {"id":"player-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":100.0,"maximum_damage":300.0,"shots":2.0,"warm_up":1,"cooldown":1,"accuracy":100.0,"penetration":100.0,"modulation":100.0,"crit_chance":0.0,"crit_modifier":1.0}},
    "hostile-armor": {"id":"hostile-armor","name":"Armor","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0,"armor_plating":150.0},
    "hostile-shield": {"id":"hostile-shield","name":"Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":500.0,"shield_absorption":150.0,"shield_mitigation":0.8},
    "hostile-engine": {"id":"hostile-engine","name":"Engine","component_type":"COMPONENTTYPE_IMPULSE","dodge":150.0},
    "hostile-weapon": {"id":"hostile-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":10.0,"maximum_damage":20.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":50.0,"penetration":50.0,"modulation":50.0,"crit_chance":0.0,"crit_modifier":1.0}}
  },
  "ship_tier_modifiers": {},
  "modifier_effects": {
    "cap-hostile": [{"source_id":"cap-hostile","source_name":"Captain Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-hostile-captain": [{"source_id":"side-hostile-captain","source_name":"Captain Side Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-hostile-one": [{"source_id":"side-hostile-one","source_name":"Side One Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-hostile-two": [{"source_id":"side-hostile-two","source_name":"Side Two Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "below-hostile": [{"source_id":"below-hostile","source_name":"Below Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "cap-a": [{"source_id":"cap-a","source_name":"Captain A","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "cap-b": [{"source_id":"cap-b","source_name":"Captain B","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-a": [{"source_id":"side-a","source_name":"Side A","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-b": [{"source_id":"side-b","source_name":"Side B","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-c": [{"source_id":"side-c","source_name":"Side C","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "below-z": [{"source_id":"below-z","source_name":"Below Z","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}]
  }
}"#;
