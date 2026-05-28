use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::projection_input::{build_projection_sources, ProjectionGap};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn builds_player_ship_profiles_from_live_ship_rows_and_static_catalog() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    let batch = parse_sync_body(
        br#"[{"type":"ship","psid":100,"hull_id":"hull-1","tier":2,"level":10,"components":["armor-1","shield-1","engine-1","weapon-1"]}]"#,
    )
    .expect("batch");

    snapshot.apply_batch(&batch, None);

    let sources = build_projection_sources(&snapshot, &catalog);

    assert!(sources.gaps.is_empty());
    assert_eq!(sources.player_ships.len(), 1);
    assert_eq!(sources.player_ships[0].player_ship_id, "100");
    assert_eq!(sources.player_ships[0].static_ship.base.hull_hp, 1100.0);
}

#[test]
fn records_gap_for_ship_with_missing_static_hull() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"missing","tier":1,"level":1,"components":[]}]"#,
        )
        .unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.player_ships.len(), 0);
    assert_eq!(
        sources.gaps,
        vec![ProjectionGap {
            code: "missing_static_hull".to_string(),
            subject: "100".to_string(),
            detail: "missing static hull missing".to_string(),
        }]
    );
}

#[test]
fn snapshot_row_components_accept_numbers_and_strings() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"hull-1","tier":2,"level":10,"components":[1,"shield-1","engine-1","weapon-1"]}]"#,
        )
        .unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.gaps.len(), 0);
    assert_eq!(sources.player_ships[0].component_ids[0], "1");
}

#[test]
fn missing_live_ship_tier_or_level_blocks_projection_input() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"hull-1","components":["armor-1","shield-1","engine-1","weapon-1"]}]"#,
        )
        .unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.player_ships.len(), 0);
    assert_eq!(
        sources
            .gaps
            .iter()
            .map(|gap| gap.code.as_str())
            .collect::<Vec<_>>(),
        ["missing_ship_tier", "missing_ship_level"]
    );
}

#[test]
fn unsupported_static_hull_type_blocks_projection_input() {
    let catalog = CombatStaticCatalog::from_json(
        r#"{
          "build_label": "combat-fixture",
          "hulls": {
            "unknown-hull": {
              "id": "unknown-hull",
              "name": "Unknown Destroyer",
              "hull_type": "HULLTYPE_UNKNOWN",
              "default_component_ids": ["armor-1", "shield-1", "engine-1", "weapon-1"]
            }
          },
          "components": {
            "armor-1": {"id": "armor-1", "name": "Armor", "component_type": "COMPONENTTYPE_ARMOR", "hull_hp": 1000.0, "armor_plating": 200.0},
            "shield-1": {"id": "shield-1", "name": "Shield", "component_type": "COMPONENTTYPE_SHIELD", "shield_hp": 500.0, "shield_absorption": 120.0, "shield_mitigation": 0.8},
            "engine-1": {"id": "engine-1", "name": "Engine", "component_type": "COMPONENTTYPE_IMPULSE", "dodge": 70.0},
            "weapon-1": {"id": "weapon-1", "name": "Weapon", "component_type": "COMPONENTTYPE_WEAPON", "weapon": {"minimum_damage": 100.0, "maximum_damage": 300.0, "shots": 2.0, "warm_up": 1, "cooldown": 2, "accuracy": 90.0, "penetration": 80.0, "modulation": 60.0, "crit_chance": 0.1, "crit_modifier": 1.5}}
          },
          "ship_tier_modifiers": {},
          "modifier_effects": {}
        }"#,
    )
    .expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"unknown-hull","tier":1,"level":1,"components":[]}]"#,
        )
        .unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.player_ships.len(), 0);
    assert_eq!(sources.gaps[0].code, "unsupported_hull_type");
}

const FIXTURE_CATALOG: &str = include_str!("fixtures/combat_static_catalog_fixture.json");
