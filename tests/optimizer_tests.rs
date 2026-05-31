use serde_json::{json, Value};
use stfc_crew_optimizer_rust::core::optimizer::{optimize, Objective, OptimizationRequest};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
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
            "loot_bonus": 0.0,
            "rep_bonus": 0.0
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
        .any(|warning| warning.contains("evaluating top 24 of 64")));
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
    let mut snapshot = RawSnapshot::default();
    snapshot.version = 1;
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
      "loot_bonus": 0.35,
      "rep_bonus": 0.0
    },
    {
      "id": "102",
      "display_name": "Shield Captain",
      "attack_bonus": 0.14,
      "defense_bonus": 0.32,
      "loot_bonus": 0.0,
      "rep_bonus": 0.0
    },
    {
      "id": "103",
      "display_name": "Damage Officer",
      "attack_bonus": 0.22,
      "defense_bonus": 0.01,
      "loot_bonus": 0.0,
      "rep_bonus": 0.0
    },
    {
      "id": "104",
      "display_name": "Reputation Officer",
      "attack_bonus": 0.03,
      "defense_bonus": 0.08,
      "loot_bonus": 0.0,
      "rep_bonus": 0.25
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
    {"id":"101","display_name":"Loot Captain","attack_bonus":0.20,"defense_bonus":0.02,"loot_bonus":0.35,"rep_bonus":0.0},
    {"id":"102","display_name":"Shield Captain","attack_bonus":0.14,"defense_bonus":0.32,"loot_bonus":0.0,"rep_bonus":0.0},
    {"id":"103","display_name":"Damage Officer","attack_bonus":0.22,"defense_bonus":0.01,"loot_bonus":0.0,"rep_bonus":0.0},
    {"id":"104","display_name":"Reputation Officer","attack_bonus":0.03,"defense_bonus":0.08,"loot_bonus":0.0,"rep_bonus":0.25}
  ]
}"#;
