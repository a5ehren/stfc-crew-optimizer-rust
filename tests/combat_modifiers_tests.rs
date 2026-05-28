use stfc_crew_optimizer_rust::core::combat_modifiers::{
    aggregate_supported_modifiers, ModifierTotals,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn aggregates_supported_research_module_buff_and_forbidden_tech_modifiers() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"research-1","level":2},
              {"type":"module","bid":"module-1","level":1},
              {"type":"buff","bid":"buff-1","level":1},
              {"type":"ft","fid":"ft-1","tier":1,"level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(
        result.totals,
        ModifierTotals {
            all_damage: 0.25,
            shot_count: 1.0,
            accuracy: 0.10,
            armor_piercing: 0.20,
            shield_piercing: 0.0,
            dodge: 0.0,
            armor: 0.0,
            shield: 0.0,
            all_piercing: 0.0,
            all_defense: 0.0,
            shield_mitigation: 0.0,
            hull_hp: 0.0,
            shield_hp: 0.0,
            crit_chance: 0.0,
            crit_modifier: 0.0,
        }
    );
}

#[test]
fn records_gap_for_unsupported_modifier_code() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"research","rid":"research-unsupported","level":1}]"#)
            .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert_eq!(result.gaps[0].code, "unsupported_modifier_code");
    assert_eq!(result.gaps[0].subject, "999999");
}

#[test]
fn records_gap_for_live_modifier_source_without_static_effects() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"research","rid":"research-missing","level":1}]"#).unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert_eq!(result.gaps[0].code, "missing_static_modifier_effects");
    assert_eq!(result.gaps[0].subject, "research-missing");
}

#[test]
fn records_gap_for_live_modifier_source_without_rank_field() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"research","rid":"research-1"}]"#).unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert_eq!(result.gaps[0].code, "missing_modifier_rank");
    assert_eq!(result.gaps[0].subject, "research-1");
}

const FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "modifier_effects": {
    "research-1": [{
      "source_id":"research-1",
      "source_name":"Research",
      "modifier_code":"2",
      "modifier_label":"All damage",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.1,0.25]
    }],
    "module-1": [{
      "source_id":"module-1",
      "source_name":"Module",
      "modifier_code":"3",
      "modifier_label":"Shots",
      "op":"BUFFOPERATION_ADD",
      "values":[1.0]
    }],
    "buff-1": [{
      "source_id":"buff-1",
      "source_name":"Buff",
      "modifier_code":"6",
      "modifier_label":"Accuracy",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.10]
    }],
    "ft-1": [{
      "source_id":"ft-1",
      "source_name":"Forbidden Tech",
      "modifier_code":"7",
      "modifier_label":"Armor piercing",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.20]
    }],
    "research-unsupported": [{
      "source_id":"research-unsupported",
      "source_name":"Unsupported",
      "modifier_code":"999999",
      "modifier_label":"Unsupported",
      "op":"BUFFOPERATION_ADD",
      "values":[1.0]
    }]
  }
}"#;
