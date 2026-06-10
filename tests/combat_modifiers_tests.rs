use std::collections::BTreeMap;

use stfc_crew_optimizer_rust::core::combat_modifiers::{
    aggregate_ranked_modifier_sources, aggregate_supported_modifiers, ModifierTotals,
    RankedModifierSource,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::{
    CombatModifierEffect, CombatStaticCatalog,
};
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
            ..ModifierTotals::default()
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
fn ignores_known_non_combat_modifier_codes() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"research-warp-range","level":1},
              {"type":"research","rid":"research-mining-rate","level":1},
              {"type":"research","rid":"research-cost","level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals::default());
}

#[test]
fn ignores_known_static_sources_without_combat_effects() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"research","rid":"research-effectless","level":1}]"#)
            .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals::default());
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

#[test]
fn forbidden_tech_uses_level_for_ranked_values() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"ft","fid":"ft-level-ranked","tier":1,"level":2}]"#).unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals.armor_piercing, 0.4);
}

#[test]
fn battle_active_buff_ranks_are_zero_based() {
    let catalog = catalog_from_effects_with_values([(
        "active-buff",
        "2",
        "BUFFOPERATION_MULTIPLYADD",
        vec![1.0, 10.0, 100.0],
    )]);
    let result = aggregate_ranked_modifier_sources(
        &[RankedModifierSource {
            source_id: "active-buff".to_string(),
            level: 2,
            source_type: "battle_active_buff".to_string(),
        }],
        &catalog,
    );

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals.all_damage, 100.0);
}

#[test]
fn battle_active_buff_sources_are_deduplicated_by_id_and_rank() {
    let catalog = catalog_from_effects_with_values([(
        "active-buff",
        "2",
        "BUFFOPERATION_MULTIPLYADD",
        vec![1.0, 10.0],
    )]);
    let result = aggregate_ranked_modifier_sources(
        &[
            RankedModifierSource {
                source_id: "active-buff".to_string(),
                level: 1,
                source_type: "battle_active_buff".to_string(),
            },
            RankedModifierSource {
                source_id: "active-buff".to_string(),
                level: 1,
                source_type: "battle_active_buff".to_string(),
            },
        ],
        &catalog,
    );

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals.all_damage, 10.0);
}

#[test]
fn ignores_zero_rank_modifier_sources() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"research-missing","level":0},
              {"type":"module","bid":"module-missing","level":0},
              {"type":"ft","fid":"ft-missing","tier":0,"level":0}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals::default());
}

#[test]
fn treats_modules_without_static_buff_rows_as_effectless() {
    let catalog = catalog_from_effects([]);
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"module","bid":"module-without-buffs","level":20}]"#)
            .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals::default());
}

#[test]
fn applies_subtractive_and_extended_combat_modifiers() {
    let catalog = catalog_from_effects([
        ("damage-down", "2", "BUFFOPERATION_MULTIPLYSUB", 0.2),
        ("crit-chance-down", "9", "BUFFOPERATION_SUB", 0.1),
        ("crit-damage-down", "10", "BUFFOPERATION_SUB", 0.3),
        ("reload-down", "5", "BUFFOPERATION_SUB", 1.0),
        ("shield-repair", "16", "BUFFOPERATION_MULTIPLYBASEADD", 3.0),
        ("hull-repair", "225", "BUFFOPERATION_MULTIPLYADD", 0.5),
        ("shield-bypass", "223", "BUFFOPERATION_SUB", 1.0),
        (
            "wave-defense-damage",
            "88",
            "BUFFOPERATION_MULTIPLYADD",
            2.2,
        ),
        ("isolytic-damage", "707", "BUFFOPERATION_ADD", 0.15),
        ("isolytic-defense", "808", "BUFFOPERATION_ADD", 0.25),
        ("apex-barrier", "67001", "BUFFOPERATION_ADD", 1500.0),
        ("hyperthermic-stabilizer", "243", "BUFFOPERATION_ADD", 1.5),
        ("hyperthermic-decay", "82001", "BUFFOPERATION_ADD", 0.4),
    ]);
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"damage-down","level":1},
              {"type":"research","rid":"crit-chance-down","level":1},
              {"type":"research","rid":"crit-damage-down","level":1},
              {"type":"research","rid":"reload-down","level":1},
              {"type":"research","rid":"shield-repair","level":1},
              {"type":"research","rid":"hull-repair","level":1},
              {"type":"research","rid":"shield-bypass","level":1},
              {"type":"research","rid":"wave-defense-damage","level":1},
              {"type":"research","rid":"isolytic-damage","level":1},
              {"type":"research","rid":"isolytic-defense","level":1},
              {"type":"research","rid":"apex-barrier","level":1},
              {"type":"research","rid":"hyperthermic-stabilizer","level":1},
              {"type":"research","rid":"hyperthermic-decay","level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals.all_damage, -0.2);
    assert_eq!(result.totals.crit_chance, -0.1);
    assert_eq!(result.totals.crit_modifier, -0.3);
    assert_eq!(result.totals.all_reload_speed, -1.0);
    assert_eq!(result.totals.shield_repair, 3.0);
    assert_eq!(result.totals.hull_repair, 0.5);
    assert_eq!(result.totals.shield_bypass, 1.0);
    assert_eq!(result.totals.wave_defense_damage, 2.2);
    assert_eq!(result.totals.isolytic_damage, 0.15);
    assert_eq!(result.totals.isolytic_defense, 0.25);
    assert_eq!(result.totals.apex_barrier, 1500.0);
    assert_eq!(result.totals.hyperthermic_stabilizer, 1.5);
    assert_eq!(result.totals.hyperthermic_decay, 0.4);
}

#[test]
fn separates_flat_and_percentage_hull_and_shield_hp_modifiers() {
    // Flat (BUFFOPERATION_ADD) HP research adds absolute hull/shield points, while
    // percentage (MULTIPLYADD) research scales the base. They must NOT be summed into the same
    // multiplier — a flat +65000 hull applied as a ×65001 multiplier inflates HP by ~24x.
    let catalog = catalog_from_effects([
        ("hull-flat", "61", "BUFFOPERATION_ADD", 65000.0),
        ("hull-pct", "61", "BUFFOPERATION_MULTIPLYADD", 0.5),
        ("shield-flat", "60", "BUFFOPERATION_ADD", 1200.0),
        ("shield-pct", "60", "BUFFOPERATION_MULTIPLYADD", 0.25),
    ]);
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"hull-flat","level":1},
              {"type":"research","rid":"hull-pct","level":1},
              {"type":"research","rid":"shield-flat","level":1},
              {"type":"research","rid":"shield-pct","level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    // Percentage (MULTIPLYADD) accumulates into the multiplier fields.
    assert_eq!(result.totals.hull_hp, 0.5);
    assert_eq!(result.totals.shield_hp, 0.25);
    // Flat (ADD) accumulates separately so it can be added to the base before multiplying.
    assert_eq!(result.totals.hull_hp_flat, 65000.0);
    assert_eq!(result.totals.shield_hp_flat, 1200.0);
}

#[test]
fn separates_flat_and_percentage_damage_defense_and_piercing_modifiers() {
    // all_damage (2), all_defense (73), all_piercing (74) also have flat (ADD, absolute rating)
    // and percentage (MULTIPLYADD) research. Keeping the percentage fields flat-free is what makes
    // the synced-linear triangle feature match Python's training-time computation.
    let catalog = catalog_from_effects([
        ("dmg-flat", "2", "BUFFOPERATION_ADD", 40000.0),
        ("dmg-pct", "2", "BUFFOPERATION_MULTIPLYADD", 0.3),
        ("def-flat", "73", "BUFFOPERATION_ADD", 112500.0),
        ("def-pct", "73", "BUFFOPERATION_MULTIPLYADD", 0.4),
        ("pierce-flat", "74", "BUFFOPERATION_ADD", 45000.0),
        ("pierce-pct", "74", "BUFFOPERATION_MULTIPLYADD", 0.2),
    ]);
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"dmg-flat","level":1},
              {"type":"research","rid":"dmg-pct","level":1},
              {"type":"research","rid":"def-flat","level":1},
              {"type":"research","rid":"def-pct","level":1},
              {"type":"research","rid":"pierce-flat","level":1},
              {"type":"research","rid":"pierce-pct","level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    // Percentage fields stay flat-free (this is what the synced-linear triangle feature consumes).
    assert_eq!(result.totals.all_damage, 0.3);
    assert_eq!(result.totals.all_defense, 0.4);
    assert_eq!(result.totals.all_piercing, 0.2);
    // Flat rating accumulates separately.
    assert_eq!(result.totals.all_damage_flat, 40000.0);
    assert_eq!(result.totals.all_defense_flat, 112500.0);
    assert_eq!(result.totals.all_piercing_flat, 45000.0);
}

#[test]
fn applies_officer_stat_modifiers_for_combat_core_stat_thresholds() {
    let catalog = catalog_from_effects([
        ("officer-attack", "56", "BUFFOPERATION_MULTIPLYADD", 20.0),
        ("officer-defense", "57", "BUFFOPERATION_MULTIPLYADD", 40.0),
        ("officer-health", "58", "BUFFOPERATION_MULTIPLYADD", 65.0),
        ("officer-all", "59", "BUFFOPERATION_MULTIPLYADD", 90.0),
    ]);
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"officer-attack","level":1},
              {"type":"research","rid":"officer-defense","level":1},
              {"type":"research","rid":"officer-health","level":1},
              {"type":"research","rid":"officer-all","level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals.officer_attack, 20.0);
    assert_eq!(result.totals.officer_defense, 40.0);
    assert_eq!(result.totals.officer_health, 65.0);
    assert_eq!(result.totals.officer_all, 90.0);
}

#[test]
fn ignores_projection_irrelevant_modifier_codes_seen_in_live_static_data() {
    let ignored_codes = [
        "14", "15", "23", "24", "25", "29", "37", "38", "39", "55", "62", "63", "64", "66", "67",
        "77", "78", "79", "80", "81", "82", "83", "84", "85", "86", "87", "105", "106", "107",
        "108", "109", "110", "111", "112", "116", "117", "119", "131", "135", "136", "137", "138",
        "144", "145", "146", "147", "148", "149", "151", "153", "154", "170", "171", "172", "173",
        "174", "175", "176", "177", "178", "206", "207", "209", "210", "211", "212", "213", "222",
        "224", "226", "228", "241", "242", "245", "251", "252", "253", "3000", "65001", "65002",
        "65003", "65004", "67002", "67003", "68004", "68005", "72004", "73001", "73002", "73003",
        "74003", "74004", "75003", "75004", "75005", "76001", "77001", "77002", "78002", "78010",
        "78015", "79002", "79003", "79004", "79006", "80001", "80004", "810", "811", "812", "813",
        "814", "815", "82002", "83001", "84003", "84004", "84005", "85001", "85002", "87001",
        "87005", "87006", "87007", "90001", "90002", "690010",
    ];
    let catalog = catalog_from_effects(ignored_codes.map(|code| {
        (
            Box::leak(format!("ignored-{code}").into_boxed_str()) as &str,
            code,
            "BUFFOPERATION_ADD",
            1.0,
        )
    }));
    let rows = ignored_codes
        .iter()
        .map(|code| format!(r#"{{"type":"research","rid":"ignored-{code}","level":1}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(format!("[{rows}]").as_bytes()).unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals::default());
}

fn catalog_from_effects(
    effects: impl IntoIterator<Item = (&'static str, &'static str, &'static str, f64)>,
) -> CombatStaticCatalog {
    catalog_from_effects_with_values(
        effects
            .into_iter()
            .map(|(source_id, modifier_code, op, value)| {
                (source_id, modifier_code, op, vec![value])
            }),
    )
}

fn catalog_from_effects_with_values(
    effects: impl IntoIterator<Item = (&'static str, &'static str, &'static str, Vec<f64>)>,
) -> CombatStaticCatalog {
    let mut modifier_effects = BTreeMap::new();
    for (source_id, modifier_code, op, values) in effects {
        modifier_effects.insert(
            source_id.to_string(),
            vec![CombatModifierEffect {
                source_id: source_id.to_string(),
                source_name: source_id.to_string(),
                modifier_code: modifier_code.to_string(),
                modifier_label: format!("Modifier {modifier_code}"),
                op: op.to_string(),
                values,
                target_code: None,
                trigger_code: None,
                condition_codes: Vec::new(),
                attributes: BTreeMap::new(),
                show_percentage: false,
            }],
        );
    }
    CombatStaticCatalog {
        build_label: "test".to_string(),
        hulls: BTreeMap::new(),
        components: BTreeMap::new(),
        ship_tier_modifiers: BTreeMap::new(),
        client_ship_stat_lookup: BTreeMap::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
        modifier_effects,
    }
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
    "ft-level-ranked": [{
      "source_id":"ft-level-ranked",
      "source_name":"Level Ranked Forbidden Tech",
      "modifier_code":"7",
      "modifier_label":"Armor piercing",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.20,0.40]
    }],
    "research-unsupported": [{
      "source_id":"research-unsupported",
      "source_name":"Unsupported",
      "modifier_code":"999999",
      "modifier_label":"Unsupported",
      "op":"BUFFOPERATION_ADD",
      "values":[1.0]
    }],
    "research-warp-range": [{
      "source_id":"research-warp-range",
      "source_name":"Warp Range",
      "modifier_code":"64",
      "modifier_label":"Warp distance",
      "op":"BUFFOPERATION_ADD",
      "values":[1.0]
    }],
    "research-mining-rate": [{
      "source_id":"research-mining-rate",
      "source_name":"Mining Rate",
      "modifier_code":"105",
      "modifier_label":"Mining rate",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.1]
    }],
    "research-cost": [{
      "source_id":"research-cost",
      "source_name":"Research Cost",
      "modifier_code":"111",
      "modifier_label":"Research cost",
      "op":"BUFFOPERATION_MULTIPLYADD",
      "values":[0.1]
    }]
    ,
    "research-effectless": []
  }
}"#;
