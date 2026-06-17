#![cfg(unix)]

use std::collections::BTreeMap;

use serde_json::json;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::optimizer::{ExactnessStatus, Objective, OptimizationRequest};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::snapshot_store::{save_snapshot, SnapshotStoreError};
use stfc_crew_optimizer_rust::core::static_catalog::{StaticCatalog, TargetSpec};
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn app_handle_is_send_sync_and_cheap_to_clone() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AppHandle>();

    assert!(std::mem::size_of::<AppHandle>() <= 128);
}

#[test]
fn failed_save_does_not_update_in_memory_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            "42".to_string(),
            json!({"type":"research","rid":42,"level":1}),
        );
    save_snapshot(&path, &snapshot).expect("initial save succeeds");

    let app = AppHandle::load(
        path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();

    let batch = parse_sync_body(
        br#"[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":1}]"#,
    )
    .unwrap();
    let error = app
        .apply_batch(&batch, None)
        .expect_err("save failure returns an error");

    assert!(matches!(error, SnapshotStoreError::Write { .. }));
    let dashboard = app.dashboard();
    assert_eq!(dashboard.counts, vec![("research".to_string(), 1)]);
    assert!(dashboard.last_error.is_some());
}

#[test]
fn loads_existing_snapshot_on_startup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_research_snapshot(&path, 42, 7);

    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());

    let dashboard = app.dashboard();
    assert_eq!(dashboard.counts, vec![("research".to_string(), 1)]);
    assert!(dashboard.last_error.is_none());
}

#[test]
fn reloads_snapshot_from_disk_and_advances_revision() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_research_snapshot(&path, 42, 1);
    let app = AppHandle::load(
        path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    let initial_revision = app.snapshot_revision();

    let batch = parse_sync_body(br#"[{"type":"module","bid":59,"level":1}]"#).unwrap();
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(&batch, None);
    save_snapshot(&path, &snapshot).expect("replacement snapshot saves");

    assert_eq!(app.dashboard().counts, vec![("research".to_string(), 1)]);

    app.reload_snapshot_from_disk()
        .expect("reload from replacement snapshot succeeds");

    assert_eq!(app.dashboard().counts, vec![("module".to_string(), 1)]);
    assert!(app.snapshot_revision() > initial_revision);
}

#[tokio::test]
async fn async_apply_batch_persists_without_blocking_receiver_task() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(
        path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    let batch = parse_sync_body(br#"[{"type":"research","rid":42,"level":2}]"#).unwrap();

    app.apply_batch_async(batch, None)
        .await
        .expect("async apply succeeds");

    let loaded = stfc_crew_optimizer_rust::core::snapshot_store::load_snapshot(&path)
        .expect("snapshot persisted");
    assert_eq!(loaded.rows("research")[0]["level"], 2);
    assert_eq!(app.dashboard().counts, vec![("research".to_string(), 1)]);
}

#[tokio::test]
async fn apply_batch_notifies_revision_subscribers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());
    let mut revisions = app.subscribe_revision();
    let batch = parse_sync_body(br#"[{"type":"research","rid":42,"level":2}]"#).unwrap();

    app.apply_batch(&batch, None).expect("sync batch applies");
    revisions.changed().await.expect("revision notification");

    assert_eq!(*revisions.borrow(), app.snapshot_revision());
    assert_eq!(app.dashboard().counts, vec![("research".to_string(), 1)]);
}

#[test]
fn runtime_error_is_visible_on_dashboard() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(
        path,
        empty_catalog(),
        "http://127.0.0.1:38571/sync".to_string(),
    );

    app.record_runtime_error("start local sync receiver: address already in use");

    assert_eq!(
        app.dashboard().last_error,
        Some("start local sync receiver: address already in use".to_string())
    );
}

#[test]
fn optimizer_warnings_are_appended_to_a_file_log() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(
        path,
        empty_catalog(),
        "http://127.0.0.1:38571/sync".to_string(),
    );

    app.record_optimizer_warnings(&[
        "unsupported officer effect: unsupported condition on effect from 235386558".to_string(),
        "dropping bridge officer Airiam".to_string(),
    ]);

    let log_path = dir.path().join("optimizer.log");
    let log = std::fs::read_to_string(&log_path).expect("optimizer log written");
    assert!(log.contains("unsupported officer effect"));
    assert!(!log.contains("dropping bridge officer Airiam"));
}

#[test]
fn optimize_target_refreshes_optimizer_log_from_the_optimizer_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_snapshot(&path, &optimizer_warning_snapshot()).expect("snapshot saved");
    let app = AppHandle::load_with_combat_catalog(
        path.clone(),
        optimizer_warning_catalog(),
        optimizer_warning_combat_catalog(),
        "http://127.0.0.1:38571/sync".to_string(),
    );

    let report = app.optimize_target(OptimizationRequest::new(
        "target-hull-104050527",
        Objective::StandardLoot,
    ));

    assert!(!report.warnings.is_empty());
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("unsupported officer effect")));

    let log_path = dir.path().join("optimizer.log");
    let log = std::fs::read_to_string(&log_path).expect("optimizer log written by optimize_target");
    assert!(log.contains("unsupported officer effect"));
}

#[test]
fn searches_targets_and_optimizes_against_latest_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_snapshot(&path, &optimizer_snapshot()).expect("snapshot saved");
    let app = AppHandle::load(
        path,
        optimizer_catalog(),
        "http://127.0.0.1:38571/sync".to_string(),
    );

    let matches = app.search_targets("trader");
    let report = app.optimize_target(OptimizationRequest::new(
        "target-hull-104050527",
        Objective::StandardLoot,
    ));

    assert_eq!(matches[0].display_name, "Orion Trader 39");
    let audit = report.audit.as_ref().expect("exact optimization audit");
    assert_eq!(audit.exactness_status, ExactnessStatus::Exact);
    assert_eq!(report.results.len(), 1);
    assert!(report.missing_inputs.is_empty());
}

#[test]
fn dashboard_reports_projection_readiness_from_loaded_state() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = AppHandle::load(
        dir.path().join("snapshot.json"),
        empty_catalog(),
        "http://127.0.0.1:0/sync".to_string(),
    );

    let model = app.dashboard();

    assert_eq!(model.combat_ready_ship_count, 0);
    assert_eq!(model.combat_gap_count, 0);
}

#[test]
fn dashboard_includes_live_modifier_readiness_gaps() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = AppHandle::load(
        dir.path().join("snapshot.json"),
        empty_catalog(),
        "http://127.0.0.1:0/sync".to_string(),
    );
    let batch = parse_sync_body(
        br#"[{"type":"research","rid":"research-not-in-combat-catalog","level":1}]"#,
    )
    .unwrap();
    app.apply_batch(&batch, None).expect("snapshot saves");

    let model = app.dashboard();

    assert_eq!(model.combat_ready_ship_count, 0);
    assert_eq!(model.combat_gap_count, 0);
    assert_eq!(model.modifier_gap_count, 1);
    assert!(model.modifier_gaps[0].contains("missing_static_modifier_effects"));
}

#[test]
fn dashboard_ship_readiness_is_not_blocked_by_modifier_gaps() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = AppHandle::load(
        dir.path().join("snapshot.json"),
        empty_catalog(),
        "http://127.0.0.1:0/sync".to_string(),
    );
    let batch = parse_sync_body(
        br#"[
            {"type":"ship","psid":"player-ship-1","hull_id":"2529591723","tier":1,"level":1,"components":[]},
            {"type":"research","rid":"research-not-in-combat-catalog","level":1}
        ]"#,
    )
    .unwrap();
    app.apply_batch(&batch, None).expect("snapshot saves");

    let model = app.dashboard();

    assert_eq!(model.combat_ready_ship_count, 1);
    assert_eq!(model.combat_gap_count, 0);
    assert_eq!(model.modifier_gap_count, 1);
}

fn save_research_snapshot(path: &std::path::Path, rid: u64, level: u64) {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            rid.to_string(),
            json!({"type":"research","rid":rid,"level":level}),
        );
    save_snapshot(path, &snapshot).expect("snapshot saved");
}

fn empty_catalog() -> StaticCatalog {
    StaticCatalog {
        build_label: "test".to_string(),
        game_data_version: String::new(),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
        targets: Vec::new(),
        ships: Vec::new(),
        officers: Vec::new(),
        non_crew_officer_ids: Vec::new(),
        officer_core_stat_multipliers: BTreeMap::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    }
}

fn optimizer_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "ship-1".to_string(),
            json!({
                "type":"ship",
                "psid":"ship-1",
                "hull_id":"2529591723",
                "level":35,
                "tier":7,
                "components":["1770662492", "939992577", "3352331515", "754701368"]
            }),
        );
    for oid in ["101", "102", "103", "104"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(oid.to_string(), json!({"type":"officer","oid":oid}));
    }
    snapshot
}

fn optimizer_catalog() -> StaticCatalog {
    let mut catalog = empty_catalog();
    catalog.game_data_version = "test-game-data".to_string();
    catalog.targets = vec![TargetSpec {
        id: "target-hull-104050527".to_string(),
        display_name: "Orion Trader 39".to_string(),
        loca_id: None,
        family_id: "orion-trader".to_string(),
        family_name: "Orion Trader".to_string(),
        target_class: "hostile".to_string(),
        level: 1,
        faction: "orion".to_string(),
        hull_type: "explorer".to_string(),
        faction_filter_id: String::new(),
        faction_filter_label: String::new(),
        attack: 900.0,
        defense: 700.0,
        hull: 2600.0,
        standard_loot: 1200.0,
        chest_loot: 9000.0,
        faction_reputation: 75.0,
        ship_slots: 1,
        specialty_ship_id: Some("ship-botany-bay".to_string()),
        specialty_ship_ids: vec!["ship-botany-bay".to_string()],
        portrait_path: None,
        portrait_art_id: None,
        portrait_internal_id: None,
        portrait_asset_name: None,
        portrait_identifier: None,
    }];
    catalog.ships = serde_json::from_value(json!([
        {
            "id": "ship-botany-bay",
            "display_name": "Botany Bay",
            "sync_hull_ids": ["2529591723"],
            "hull_type": "survey",
            "attack": 850.0,
            "defense": 640.0,
            "hull": 5200.0,
            "specialty_target_ids": ["target-hull-104050527"]
        }
    ]))
    .unwrap();
    catalog.officers = serde_json::from_value(json!([
        {
            "id":"101",
            "display_name":"Loot Captain",
            "attack_bonus":0.20,
            "defense_bonus":0.02,
            "loot_bonus_by_rank": [0.35],
            "rep_bonus_by_rank": [],
            "captain_ability_id":"995235812"
        },
        {
            "id":"102",
            "display_name":"Shield Captain",
            "attack_bonus":0.14,
            "defense_bonus":0.32,
            "loot_bonus_by_rank": [],
            "rep_bonus_by_rank": [],
            "officer_ability_id":"996629693"
        },
        {
            "id":"103",
            "display_name":"Damage Officer",
            "attack_bonus":0.22,
            "defense_bonus":0.01,
            "loot_bonus_by_rank": [],
            "rep_bonus_by_rank": [],
            "officer_ability_id":"995891970"
        },
        {
            "id":"104",
            "display_name":"Reputation Officer",
            "attack_bonus":0.03,
            "defense_bonus":0.08,
            "loot_bonus_by_rank": [],
            "rep_bonus_by_rank": [0.25],
            "below_deck_ability_id":"995454242"
        }
    ]))
    .unwrap();
    catalog
}

fn optimizer_warning_catalog() -> StaticCatalog {
    let mut catalog = optimizer_catalog();
    catalog.officers = serde_json::from_value(json!([
        {
            "id": "101",
            "display_name": "Unsupported Captain",
            "rarity": "RARITY_COMMON",
            "captain_ability_id": "cap-unknown"
        },
        {
            "id": "102",
            "display_name": "Supported Bridge A",
            "rarity": "RARITY_COMMON",
            "officer_ability_id": "bridge-good"
        },
        {
            "id": "103",
            "display_name": "Supported Bridge B",
            "rarity": "RARITY_COMMON",
            "officer_ability_id": "bridge-good"
        }
    ]))
    .unwrap();
    catalog
}

fn optimizer_warning_combat_catalog() -> CombatStaticCatalog {
    CombatStaticCatalog::from_json(
        r#"{
  "build_label": "warning-combat-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "cap-unknown": [{
      "source_id": "cap-unknown",
      "source_name": "Unsupported Captain",
      "modifier_code": "999999",
      "modifier_label": "unknown",
      "op": "BUFFOPERATION_ADD",
      "values": [1.0],
      "show_percentage": true
    }],
    "bridge-good": [{
      "source_id": "bridge-good",
      "source_name": "Supported Bridge",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "24",
      "condition_codes": ["27"],
      "values": [0.10],
      "show_percentage": true
    }]
  }
}"#,
    )
    .expect("combat catalog parses")
}

fn optimizer_warning_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "ship-1".to_string(),
            json!({
                "type":"ship",
                "psid":"ship-1",
                "hull_id":"2529591723",
                "level":35,
                "tier":7,
                "components":["1770662492", "939992577", "3352331515", "754701368"]
            }),
        );
    snapshot
        .by_type
        .entry("officer".to_string())
        .or_default()
        .insert(
            "101".to_string(),
            json!({"type":"officer","oid":"101","rank":1,"level":1}),
        );
    snapshot
}
