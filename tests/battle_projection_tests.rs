use stfc_crew_optimizer_rust::core::battle_projection::{
    project_battlelogs_observed_order, project_observation_rows_observed_order,
    project_observation_rows_static_order,
};
use stfc_crew_optimizer_rust::core::combat_observations::{
    apply_python_observation_overlays, extract_combat_observations,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn observed_order_projection_reports_damage_and_final_state_metrics() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.observation_gap_count, 0);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.battle_count, 1);
    assert_eq!(report.summary.attack_count, 1);
    assert_eq!(report.summary.observed_attack_count, 1);
    assert_eq!(report.summary.damage_error.count, 1);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.count, 4);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
    assert_eq!(report.summary.final_hull_percent_error.count, 2);
    assert_eq!(report.summary.final_hull_percent_error.mae, 0.0);
    assert_eq!(report.summary.outcome_match_rate, 1.0);

    let battle = &report.battles[0];
    let attack = &battle.attacks[0];
    assert_eq!(attack.observed_raw_damage, 300);
    assert_eq!(attack.observed_mitigated_damage, 0);
    assert_eq!(attack.observed_isolytic_damage, 0);
    assert_eq!(attack.observed_mitigated_isolytic_damage, 0);
    assert_eq!(attack.observed_apex_mitigated_damage, 0);
    assert_eq!(attack.observed_accuracy_roll, 1.0);
    assert_eq!(attack.observed_dodge_roll, 0.0);
    assert_eq!(battle.projected_final_state["hostile"].shield, 0);
    assert_eq!(battle.projected_final_state["hostile"].hull, 800);
    assert_eq!(battle.projected_final_state, battle.observed_final_state,);
}

#[test]
fn static_order_projection_reports_final_state_metrics_without_per_attack_damage_error() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let export = extract_combat_observations(&snapshot);

    let report = project_observation_rows_static_order(export.rows, export.gaps, &catalog);

    assert_eq!(report.mode, "static-order");
    assert_eq!(report.observation_gap_count, 0);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.battle_count, 1);
    // Static order has no 1:1 correspondence to observed attacks, so per-attack damage error and
    // weapon-sequence comparison are intentionally not measured.
    assert_eq!(report.summary.damage_error.count, 0);
    assert_eq!(report.summary.weapon_sequence_mismatches, 0);
    assert!(report.battles[0].attacks.is_empty());
    // Final-state metrics are populated (one shield + one hull error per side).
    assert_eq!(report.summary.final_state_error.count, 4);
    assert_eq!(report.summary.final_hull_percent_error.count, 2);
}

#[test]
fn observed_order_projection_reports_final_hull_percent_error() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "300,\n        700,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);
    let battle = &report.battles[0];

    assert_eq!(battle.metrics.final_hull_percent_error.count, 2);
    assert_eq!(battle.metrics.final_hull_percent_error.mae, 5.0);
    assert_eq!(battle.metrics.final_hull_percent_error.max_abs_error, 10.0);
    assert_eq!(report.summary.final_hull_percent_error.count, 2);
    assert_eq!(report.summary.final_hull_percent_error.mae, 5.0);
    assert_eq!(report.summary.final_hull_percent_error.max_abs_error, 10.0);
}

#[test]
fn observed_order_projection_uses_captured_live_triangle_stats() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                "\"penetration\":0.0",
                "\"penetration\":1.0",
            )
            .replace(
                "\"component_type\":\"COMPONENTTYPE_ARMOR\",\"hull_hp\":1000.0}",
                "\"component_type\":\"COMPONENTTYPE_ARMOR\",\"hull_hp\":1000.0,\"armor_plating\":1000.0}",
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert!(report.summary.damage_error.mae < 100.0);
}

#[test]
fn observed_order_projection_prefers_player_resolved_stats_overlay_for_triangle_stats() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"-3": 0, "-2": 100, "11": 0, "60": 100, "61": 1000}}"#,
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_stats":{"8":100.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert!(
        report.battles[0].attacks[0].mitigation > 0.2,
        "resolved player shield-piercing should feed mitigation, got {}",
        report.battles[0].attacks[0].mitigation
    );
}

#[test]
fn observed_order_projection_uses_battle_active_modifiers_for_player_side() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "damage-buff", "ranks": [0]}]"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "500,\n        500,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "damage-buff": [{
      "source_id": "damage-buff",
      "source_name": "Damage Buff",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [1.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_trigger_24_passive_combat_active_modifiers() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "damage-buff", "ranks": [0]}]"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "500,\n        500,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "damage-buff": [{
      "source_id": "damage-buff",
      "source_name": "Damage Buff",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "24",
      "values": [1.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_trigger_24_passive_triangle_modifiers() {
    let base_rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 100, "7": 100, "8": 100, "60": 0, "61": 1000}}"#,
        )
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"-3": 100, "-2": 100, "11": 100, "60": 100, "61": 1000}}"#,
        );
    let buffed_rows = base_rows.replace(
        r#""active_buffs": [{"buff_id": "player-buff"}]"#,
        r#""active_buffs": [{"buff_id": "piercing-buff", "ranks": [0]}]"#,
    );
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "piercing-buff": [{
      "source_id": "piercing-buff",
      "source_name": "Piercing Buff",
      "modifier_code": "74",
      "modifier_label": "MOD_ALL_PIERCING",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "24",
      "values": [10.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let baseline =
        project_battlelogs_observed_order(&snapshot_from_rows(base_rows.as_bytes()), &catalog);
    let buffed =
        project_battlelogs_observed_order(&snapshot_from_rows(buffed_rows.as_bytes()), &catalog);

    assert_eq!(baseline.projection_gap_count, 0);
    assert_eq!(buffed.projection_gap_count, 0);
    assert!(
        buffed.battles[0].attacks[0].mitigation < baseline.battles[0].attacks[0].mitigation,
        "passive all-piercing should reduce mitigation from {} but was {}",
        baseline.battles[0].attacks[0].mitigation,
        buffed.battles[0].attacks[0].mitigation
    );
}

#[test]
fn observed_order_projection_uses_player_captured_fleet_core_stats_as_threshold_baseline() {
    let base_rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 100, "7": 100, "8": 100, "60": 0, "61": 1000}}"#,
        )
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"-3": 100, "-2": 100, "11": 100, "60": 100, "61": 1000}}"#,
        );
    let core_rows = base_rows.replace(
        r#""ship_stats": {"111": {"6": 100, "7": 100, "8": 100, "60": 0, "61": 1000}}"#,
        r#""ship_stats": {"111": {"6": 100, "7": 100, "8": 100, "60": 0, "61": 1000}}, "stats": {"56": 20.0}"#,
    );
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let baseline =
        project_battlelogs_observed_order(&snapshot_from_rows(base_rows.as_bytes()), &catalog);
    let core_boosted =
        project_battlelogs_observed_order(&snapshot_from_rows(core_rows.as_bytes()), &catalog);

    assert_eq!(baseline.projection_gap_count, 0);
    assert_eq!(core_boosted.projection_gap_count, 0);
    assert!(
        core_boosted.battles[0].attacks[0].mitigation < baseline.battles[0].attacks[0].mitigation,
        "captured fleet attack core stat should reduce mitigation from {} but was {}",
        baseline.battles[0].attacks[0].mitigation,
        core_boosted.battles[0].attacks[0].mitigation
    );
}

#[test]
fn observed_order_projection_uses_synced_linear_mitigation_source_for_numeric_static_rows() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""player-hull""#, r#""1773930736""#)
        .replace(r#""hostile-hull""#, r#""1031310443""#);
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(r#""player-hull""#, r#""1773930736""#)
            .replace(r#""hostile-hull""#, r#""1031310443""#),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot_from_rows(rows.as_bytes()), &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(
        report.battles[0].attacks[0].standard_mitigation_source,
        "synced-linear"
    );
}

#[test]
fn observed_order_projection_applies_standard_hostile_scale_to_non_agg_static_hostile_damage() {
    let snapshot = snapshot_from_rows(STATIC_BONUS_HOSTILE_ATTACK_BATTLELOG);
    let catalog = CombatStaticCatalog::from_json(STATIC_BONUS_HOSTILE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 220);
}

#[test]
fn observed_order_projection_keeps_agg_hyperthermic_static_hostile_damage_unscaled() {
    let snapshot = snapshot_from_rows(STATIC_BONUS_HOSTILE_ATTACK_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"2233","attack_index":1,"attacker":{"static_ship_bonus_effects":{"skipped_modifiers":[{"modifierCode":"82001","triggerCode":"18"}]}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(STATIC_BONUS_HOSTILE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 200);
}

#[test]
fn observed_order_projection_uses_captured_agg_hyperthermic_normal_mitigation() {
    let snapshot = snapshot_from_rows(STATIC_BONUS_HOSTILE_ATTACK_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"2233","attack_index":1,"attacker":{"static_ship_bonus_effects":{"skipped_modifiers":[{"modifierCode":"82001","triggerCode":"18"}]}},"observed":{"normal_mitigation":{"effective_mitigation":0.25}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(STATIC_BONUS_HOSTILE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    let attack = &report.battles[0].attacks[0];
    assert_eq!(
        attack.standard_mitigation_source,
        "observed-agg-hyperthermic-normal"
    );
    assert_eq!(attack.mitigation, 0.25);
    assert_eq!(attack.raw_damage, 200);
    assert_eq!(attack.post_apex_damage, 150);
}

#[test]
fn observed_order_projection_ignores_non_combat_start_active_buff_modifiers() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "station-buff", "ranks": [0]}]"#,
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "station-buff": [{
      "source_id": "station-buff",
      "source_name": "Station Buff",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "99",
      "values": [1.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_forbidden_tech_activation_over_active_buff() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "damage-buff", "ranks": [0]}]"#,
        )
        .replace(
            "-90,\n        111,\n        -98,",
            "-90,\n        -84,\n        111,\n        -82,\n        \"ft-1\",\n        \"ft-damage\",\n        1.0,\n        -81,\n        -83,\n        111,\n        -98,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "500,\n        500,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "damage-buff": [{
      "source_id": "damage-buff",
      "source_name": "Damage Buff",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [2.0]
    }],
    "ft-damage": [{
      "source_id": "ft-damage",
      "source_name": "Forbidden Tech Damage",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [0.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_does_not_apply_unmatched_forbidden_tech_to_synthetic_hostile() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "11": 100, "-3": 100, "-2": 100, "60": 0, "61": 1000}}"#,
        )
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"6": 100, "7": 100, "8": 100, "-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG.replace(
            r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
            r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
        ),
    )
    .expect("catalog");
    let baseline =
        project_observation_rows_observed_order(observations.clone(), Vec::new(), &catalog);
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"observed":{"forbidden_tech_activations":[{"firing_ship_id":"real-player-ship","forbidden_tech_id":"ft-1","ability_buff_id":"ft-piercing","value":8.0,"modifierCode":"74","op":"BUFFOPERATION_MULTIPLYADD","targetCode":"1","triggerCode":"25","conditionCodes":["57","131"],"application_status":"applied"}]}}"#,
    )
    .expect("overlay");
    let buffed = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(baseline.projection_gap_count, 0);
    assert_eq!(buffed.projection_gap_count, 0);
    assert_eq!(
        buffed.battles[0].attacks[0].mitigation,
        baseline.battles[0].attacks[0].mitigation,
        "a forbidden-tech activation applied to another ship must not be copied to synthetic hostile 0"
    );
}

#[test]
fn observed_order_projection_applies_forbidden_tech_activation_over_resolved_overlay() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"ship_id":"overlay-player-ship","resolved_modifiers":{"2":0.0}},"observed":{"forbidden_tech_activations":[{"firing_ship_id":"overlay-player-ship","forbidden_tech_id":"ft-1","ability_buff_id":"ft-damage","value":1.0,"modifierCode":"2","op":"BUFFOPERATION_MULTIPLYADD","targetCode":"1","triggerCode":"25","conditionCodes":["57"]}]}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 600);
}

#[test]
fn observed_order_projection_applies_static_ship_bonus_modifiers() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "300,\n        700,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"ship_bonus_ids":["ship-bonus"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "ship-bonus": [{
      "source_id": "ship-bonus",
      "source_name": "Ship Bonus",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 400);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_does_not_double_scale_resolved_static_damage_bonus() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":1.0},"static_ship_bonus_effects":{"applied_modifiers":[{"modifierCode":"2","delta":1.0,"application_status":"matched_faction"}]}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 400);
}

#[test]
fn observed_order_projection_does_not_use_unmapped_243_for_standard_hostile_player_raw_damage() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"243":1.5}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 300);
}

#[test]
fn observed_order_projection_ignores_player_captured_ship_stat_2_for_raw_damage() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"2": 450, "6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 300);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_static_damage_bonus_without_skipping_static_isolytic_bonus() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "700,\n        300,\n        100,\n        0,\n        0,\n        400,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"ship_bonus_ids":["ship-damage-bonus","ship-isolytic-bonus"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "ship-damage-bonus": [{
      "source_id": "ship-damage-bonus",
      "source_name": "Ship Damage Bonus",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }],
    "ship-isolytic-bonus": [{
      "source_id": "ship-isolytic-bonus",
      "source_name": "Ship Isolytic Bonus",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 400);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 400);
}

#[test]
fn observed_order_projection_uses_player_captured_final_fleet_isolytic_bonus() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "500,\n        500,\n        100,\n        0,\n        0,\n        300,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_treats_player_captured_final_fleet_isolytic_as_final_value() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "500,\n        500,\n        100,\n        0,\n        0,\n        300,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 300);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 300);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_captured_player_isolytic_over_partial_active_buff_total() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "iso-buff", "ranks": [0]}]"#,
        )
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "500,\n        500,\n        100,\n        0,\n        0,\n        300,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "iso-buff": [{
      "source_id": "iso-buff",
      "source_name": "Isolytic Buff",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 300);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_ignores_player_captured_fleet_251_for_normal_weapon_shots() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"251": 3.0}"#,
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 300);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_matches_python_static_bonus_isolytic_state() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "500,\n        500,\n        100,\n        0,\n        0,\n        300,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
                r#""player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"ship_bonus_ids":["ship-bonus"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "ship-bonus": [{
      "source_id": "ship-bonus",
      "source_name": "Ship Bonus",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [0.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_officer_isolytic_cascade_activation() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""player-hull""#, r#""3803001941""#)
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "530,\n        470,\n        100,\n        0,\n        0,\n        330,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-cascade\",\n        0.05,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""player-hull": {"id":"player-hull""#,
                r#""3803001941": {"id":"3803001941""#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "officer-cascade": [{
      "source_id": "officer-cascade",
      "source_name": "Officer Cascade",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [0.05]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_officer_isolytic_cascade_activation_for_any_ship() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "530,\n        470,\n        100,\n        0,\n        0,\n        330,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-cascade\",\n        0.05,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "officer-cascade": [{
      "source_id": "officer-cascade",
      "source_name": "Officer Cascade",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [0.05]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_stacks_cascade_on_captured_final_707_bonus() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "530,\n        470,\n        100,\n        0,\n        0,\n        330,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-cascade\",\n        0.05,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"707":0.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(&FIXTURE_CATALOG.replace(
        "\"modifier_effects\": {}",
        r#""modifier_effects": {
    "officer-cascade": [{
      "source_id": "officer-cascade",
      "source_name": "Officer Cascade",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [0.05]
    }]
  }"#,
    ))
    .expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    let attack = &report.battles[0].attacks[0];
    assert_eq!(attack.raw_damage, 300);
    assert_eq!(attack.isolytic_damage, 330);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_direct_officer_activation_to_firing_ship() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 100, "61": 1000}}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "76,\n        924,\n        76,\n        24,\n        0,\n        0,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-shield-mitigation\",\n        0.5,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "officer-shield-mitigation": [{
      "source_id": "officer-shield-mitigation",
      "source_name": "Officer Shield Mitigation",
      "modifier_code": "76",
      "modifier_label": "MOD_SHIELD_MITIGATION",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "6",
      "values": [0.5]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_officer_activation_over_resolved_overlay() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 100, "61": 1000}}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "76,\n        924,\n        76,\n        24,\n        0,\n        0,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-shield-mitigation\",\n        0.5,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"defender":{"resolved_modifiers":{"2":0.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "officer-shield-mitigation": [{
      "source_id": "officer-shield-mitigation",
      "source_name": "Officer Shield Mitigation",
      "modifier_code": "76",
      "modifier_label": "MOD_SHIELD_MITIGATION",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "6",
      "values": [0.5]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_overlay_activation_metadata_when_catalog_effect_is_missing() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 100, "61": 1000}}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "76,\n        924,\n        76,\n        24,\n        0,\n        0,\n        0,",
        )
        .replace(
            "0,\n        0,\n        -99,",
            "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-shield-mitigation\",\n        0.5,\n        -92,\n        -94,\n        -99,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"defender":{"resolved_modifiers":{"2":0.0}},"observed":{"officer_activations":[{"firing_ship_id":"111","officer_id":"officer-1","ability_buff_id":"officer-shield-mitigation","value":0.5,"modifierCode":"76","op":"BUFFOPERATION_ADD","targetCode":"1","triggerCode":"6","conditionCodes":["1"]}]}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            ),
    )
    .expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_applies_self_bridge_officer_stat_activation_to_firing_ship() {
    let base_rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""battle_type": 2"#, r#""battle_type": 99"#)
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        );
    let activated_rows = base_rows.replace(
        "0,\n        0,\n        -99,",
        "0,\n        0,\n        -93,\n        111,\n        -91,\n        \"officer-1\",\n        \"officer-defense\",\n        90.0,\n        -92,\n        -94,\n        -99,",
    );
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""player-hull-component": {"id":"player-hull-component","name":"Player Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0}"#,
                r#""player-hull-component": {"id":"player-hull-component","name":"Player Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0,"armor_plating":100.0,"shield_absorption":100.0,"dodge":100.0}"#,
            )
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":100.0,"penetration":100.0,"modulation":100.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "officer-defense": [{
      "source_id": "officer-defense",
      "source_name": "Officer Defense",
      "modifier_code": "57",
      "modifier_label": "MOD_OFFICER_STAT_DEFENSE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "4",
      "trigger_code": "13",
      "values": [90.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let baseline =
        project_battlelogs_observed_order(&snapshot_from_rows(base_rows.as_bytes()), &catalog);
    let activated =
        project_battlelogs_observed_order(&snapshot_from_rows(activated_rows.as_bytes()), &catalog);

    assert_eq!(baseline.projection_gap_count, 0);
    assert_eq!(activated.projection_gap_count, 0);
    assert!(activated.battles[0].attacks[0].mitigation > baseline.battles[0].attacks[0].mitigation);
}

#[test]
fn observed_order_projection_treats_hostile_captured_final_fleet_isolytic_one_as_neutral() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}, "stats": {"707": 1.0}"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "152,\n        848,\n        0,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_ignores_player_captured_fleet_808_without_resolved_state() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"808": 9.0}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "304,\n        696,\n        0,\n        0,\n        0,\n        152,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"],"ship_bonus_ids":["hostile-iso"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "hostile-iso": [{
      "source_id": "hostile-iso",
      "source_name": "Hostile Iso",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 152);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_resolved_overlay_808_as_isolytic_defense() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "167,\n        833,\n        0,\n        0,\n        0,\n        15,\n        137,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"defender":{"resolved_modifiers":{"808":9.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"],"ship_bonus_ids":["hostile-iso"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "hostile-iso": [{
      "source_id": "hostile-iso",
      "source_name": "Hostile Iso",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 15);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_python_resolved_static_707_isolytic_multiplier() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "932,\n        68,\n        100,\n        0,\n        0,\n        732,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"707":1.0}},"observed":{"isolytic_damage_model":{"damage_multiplier":2.43875,"source":"resolved_buff_audit_static_ship_bonus","multiplier_source":"resolved_static_707_bonus"}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].raw_damage, 300);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 732);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_prefers_resolved_707_over_captured_final_model_multiplier() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"707":2.0}},"observed":{"isolytic_damage_model":{"damage_multiplier":1.0,"source":"resolved_buff_audit","multiplier_source":"captured_final_fleet_707_plus_resolved_cascade"}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    let attack = &report.battles[0].attacks[0];
    assert_eq!(attack.raw_damage, 300);
    assert_eq!(attack.isolytic_damage, 600);
}

#[test]
fn observed_order_projection_uses_captured_final_707_model_against_agg_hyperthermic_defender() {
    let snapshot = snapshot_from_rows(EXACT_MATCH_BATTLELOG);
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"707":2.0}},"defender":{"static_ship_bonus_effects":{"applied_modifiers":[{"modifierCode":"243"}],"skipped_modifiers":[{"modifierCode":"82001","triggerCode":"18"}]}},"observed":{"isolytic_damage_model":{"damage_multiplier":1.0,"source":"resolved_buff_audit","multiplier_source":"captured_final_fleet_707_plus_resolved_cascade"}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    let attack = &report.battles[0].attacks[0];
    assert_eq!(attack.raw_damage, 300);
    assert_eq!(attack.isolytic_damage, 300);
}

#[test]
fn observed_order_projection_treats_captured_final_fleet_707_as_final_value() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"707": 2.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "500,\n        500,\n        100,\n        0,\n        0,\n        300,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"2":0.0,"707":0.0}},"observed":{"isolytic_damage_model":{"damage_multiplier":1.0,"source":"resolved_buff_audit","multiplier_source":"captured_final_fleet_707_plus_resolved_cascade"}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    let attack = &report.battles[0].attacks[0];
    assert_eq!(attack.raw_damage, 300);
    assert_eq!(attack.isolytic_damage, 300);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_treats_captured_final_fleet_808_as_final_value() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}"#,
            r#""ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}}, "stats": {"808": 2.0}"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "228,\n        772,\n        0,\n        0,\n        0,\n        76,\n        76,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"defender":{"resolved_modifiers":{"808":2.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"],"ship_bonus_ids":["hostile-iso"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "hostile-iso": [{
      "source_id": "hostile-iso",
      "source_name": "Hostile Iso",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 76);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_uses_trigger_24_passive_isolytic_defense() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""active_buffs": [{"buff_id": "player-buff"}]"#,
            r#""active_buffs": [{"buff_id": "iso-defense", "ranks": [0]}]"#,
        )
        .replace(
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},"#,
            r#""ship_components": {"0": ["hostile-hull-component", "hostile-shield", "hostile-weapon"]},"#,
        )
        .replace(
            "111,\n        -98,\n        \"player-weapon\",\n        0,",
            "0,\n        -98,\n        \"hostile-weapon\",\n        111,",
        )
        .replace(
            "200,\n        800,\n        100,\n        0,\n        0,\n        0,\n        0,",
            "228,\n        772,\n        0,\n        0,\n        0,\n        76,\n        76,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield","hostile-weapon"],"ship_bonus_ids":["hostile-iso"]}"#,
            )
            .replace(
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}"#,
                r#""hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5},
    "hostile-weapon": {"id":"hostile-weapon","name":"Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"hostile-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "hostile-iso": [{
      "source_id": "hostile-iso",
      "source_name": "Hostile Iso",
      "modifier_code": "707",
      "modifier_label": "MOD_ISOLYTIC_DAMAGE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }],
    "iso-defense": [{
      "source_id": "iso-defense",
      "source_name": "Iso Defense",
      "modifier_code": "808",
      "modifier_label": "MOD_ISOLYTIC_DEFENSE",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "24",
      "values": [1.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.battles[0].attacks[0].isolytic_damage, 76);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_keeps_static_apex_bonus_over_captured_baseline() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}"#,
            r#""ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}}, "stats": {"67001": 1.0}"#,
        )
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "119,\n        881,\n        100,\n        0,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG
            .replace(
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}"#,
                r#""hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"],"ship_bonus_ids":["apex-bonus"]}"#,
            )
            .replace(
                "\"modifier_effects\": {}",
                r#""modifier_effects": {
    "apex-bonus": [{
      "source_id": "apex-bonus",
      "source_name": "Apex Bonus",
      "modifier_code": "67001",
      "modifier_label": "MOD_APEX_BARRIER",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [10000.0]
    }]
  }"#,
            ),
    )
    .expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_projects_cutting_beam_weapon_zero_as_direct_hull_damage() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""battle_type": 2"#, r#""battle_type": 13"#)
        .replace(r#""player-weapon","#, "0,")
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "200,\n        800,\n        0,\n        100,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.battle_count, 1);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_projects_chain_shot_weapon_zero_as_direct_hull_damage() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""battle_type": 2"#, r#""battle_type": 15"#)
        .replace(r#""player-weapon","#, "0,")
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "200,\n        800,\n        0,\n        100,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
}

#[test]
fn observed_order_projection_projects_modifier_77001_weapon_zero_as_chain_shot() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace(r#""player-weapon","#, "0,")
        .replace(
            "200,\n        800,\n        100,\n        0,",
            "200,\n        800,\n        0,\n        100,",
        );
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let mut observations = extract_combat_observations(&snapshot).rows;
    let applied = apply_python_observation_overlays(
        &mut observations,
        r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifiers":{"77001":200.0,"77002":90.0}}}"#,
    )
    .expect("overlay");
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_observation_rows_observed_order(observations, Vec::new(), &catalog);

    assert_eq!(applied, 1);
    assert_eq!(report.projection_gap_count, 0);
    assert_eq!(report.summary.damage_error.mae, 0.0);
    assert_eq!(report.summary.final_state_error.mae, 0.0);
    assert_eq!(report.battles[0].attacks[0].projected_damage.shield, 0);
    assert_eq!(report.battles[0].attacks[0].projected_damage.hull, 200);
}

#[test]
fn projection_gaps_missing_static_ship_inputs_without_dropping_observations() {
    let rows = std::str::from_utf8(EXACT_MATCH_BATTLELOG)
        .expect("utf8")
        .replace("\"hostile-shield\"", "\"missing-shield\"");
    let snapshot = snapshot_from_rows(rows.as_bytes());
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");

    let report = project_battlelogs_observed_order(&snapshot, &catalog);

    assert_eq!(report.observation_gap_count, 0);
    assert_eq!(report.projection_gap_count, 1);
    assert_eq!(report.summary.battle_count, 0);
    assert!(report.gaps[0].contains("missing static component missing-shield"));
}

fn snapshot_from_rows(rows: &[u8]) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(&parse_sync_body(rows).expect("sync body"), None);
    snapshot
}

const EXACT_MATCH_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 123,
    "journal": {
      "id": 123,
      "battle_type": 2,
      "initiator_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [0],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_components": {"111": ["player-hull-component", "player-weapon"]},
          "ship_tiers": {"111": 1},
          "ship_levels": {"111": 1},
          "ship_stats": {"111": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "target_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [100],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "ship_components": {"0": ["hostile-hull-component", "hostile-shield"]},
          "ship_tiers": {"0": 1},
          "ship_levels": {"0": 1},
          "ship_stats": {"0": {"-3": 0, "-2": 0, "11": 0, "60": 100, "61": 1000}},
          "active_buffs": []
        }
      },
      "battle_log": [
        -96,
        -90,
        111,
        -98,
        "player-weapon",
        0,
        1.0,
        0.0,
        1,
        0,
        200,
        800,
        100,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        -99,
        -89,
        -97
      ]
    }
  }
]
"#;

const STATIC_BONUS_HOSTILE_ATTACK_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 2233,
    "journal": {
      "id": 2233,
      "battle_type": 2,
      "initiator_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["static-hostile-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [0],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["static-hostile-hull"],
          "ship_components": {"0": ["static-hostile-hull-component", "static-hostile-weapon"]},
          "ship_tiers": {"0": 1},
          "ship_levels": {"0": 1},
          "ship_stats": {"0": {"6": 0, "7": 0, "8": 0, "60": 0, "61": 1000}},
          "active_buffs": []
        }
      },
      "target_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [0],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_components": {"111": ["player-hull-component"]},
          "ship_tiers": {"111": 1},
          "ship_levels": {"111": 1},
          "ship_stats": {"111": {"-3": 0, "-2": 0, "11": 0, "60": 0, "61": 1000}},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "battle_log": [
        -96,
        -90,
        0,
        -98,
        "static-hostile-weapon",
        111,
        1.0,
        0.0,
        1,
        0,
        200,
        800,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        -99,
        -89,
        -97
      ]
    }
  }
]
"#;

const STATIC_BONUS_HOSTILE_CATALOG: &str = r#"{
  "build_label": "combat-static-bonus-hostile-fixture",
  "hulls": {
    "static-hostile-hull": {"id":"static-hostile-hull","name":"Static Bonus Hostile","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["static-hostile-hull-component","static-hostile-weapon"],"ship_bonus_ids":["static-hostile-damage"]},
    "player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component"]}
  },
  "components": {
    "static-hostile-hull-component": {"id":"static-hostile-hull-component","name":"Static Hostile Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0},
    "static-hostile-weapon": {"id":"static-hostile-weapon","name":"Static Hostile Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"static-hostile-weapon","minimum_damage":100.0,"maximum_damage":100.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}},
    "player-hull-component": {"id":"player-hull-component","name":"Player Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0}
  },
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "modifier_effects": {
    "static-hostile-damage": [{
      "source_id": "static-hostile-damage",
      "source_name": "Static Hostile Damage",
      "modifier_code": "2",
      "modifier_label": "MOD_ALL_DAMAGE",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "values": [1.0]
    }]
  }
}"#;

const FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-hull-component","player-weapon"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]},
    "hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-hull-component","hostile-shield"]}
  },
  "components": {
    "player-hull-component": {"id":"player-hull-component","name":"Player Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0},
    "player-weapon": {"id":"player-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"id":"player-weapon","minimum_damage":200.0,"maximum_damage":200.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":0.0,"penetration":0.0,"modulation":0.0,"crit_chance":0.0,"crit_modifier":1.0}},
    "hostile-hull-component": {"id":"hostile-hull-component","name":"Hostile Hull","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0},
    "hostile-shield": {"id":"hostile-shield","name":"Hostile Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":100.0,"shield_mitigation":0.5}
  },
  "ship_tier_modifiers": {},
  "officer_core_stat_thresholds": {
    "1": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}],
    "2": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}],
    "3": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}]
  },
  "modifier_effects": {}
}"#;
