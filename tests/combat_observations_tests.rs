use stfc_crew_optimizer_rust::core::combat_observations::{
    apply_python_observation_overlays, extract_combat_observations, summarize_battle_states,
};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn extracts_damage_attacks_from_raw_battle_log_markers() {
    let snapshot = snapshot_from_rows(BASIC_BATTLELOG);

    let export = extract_combat_observations(&snapshot);

    assert_eq!(export.gaps, Vec::<String>::new());
    assert_eq!(export.rows.len(), 1);
    let row = &export.rows[0];
    assert_eq!(row.battle_id, "123");
    assert_eq!(row.attack_index, 1);
    assert_eq!(row.battle_round, 1);
    assert_eq!(row.sub_round, 1);
    assert_eq!(row.attacker_side, "player");
    assert_eq!(row.defender_side, "hostile");
    assert_eq!(row.attacker_ship_id, "111");
    assert_eq!(row.defender_ship_id, "0");
    assert_eq!(row.weapon_id, "player-weapon");
    assert!(row.observed.hit);
    assert!(row.observed.critical);
    assert_eq!(row.observed.accuracy_roll, 1.0);
    assert_eq!(row.observed.dodge_roll, 0.0);
    assert_eq!(row.observed.damage.shield, 75);
    assert_eq!(row.observed.damage.hull, 25);
    assert_eq!(row.observed.remaining.shield, 1125);
    assert_eq!(row.observed.remaining.hull, 775);
    assert_eq!(row.observed.mitigated_damage, 10);
    assert_eq!(row.observed.raw_damage, 110);
    assert!((row.observed.effective_mitigation - (10.0 / 110.0)).abs() < 1e-12);
    assert_eq!(
        row.attacker.captured_fleet_attributes["hostile_level"],
        38.0
    );
    assert_eq!(row.attacker.status_effects["9001"], 2.0);
}

#[test]
fn summarizes_initial_and_final_states_like_python_projection() {
    let snapshot = snapshot_from_rows(BASIC_BATTLELOG);
    let export = extract_combat_observations(&snapshot);

    let summaries = summarize_battle_states(&export.rows);

    assert_eq!(summaries.len(), 1);
    let summary = &summaries[0];
    assert_eq!(summary.battle_id, "123");
    assert_eq!(summary.initial_state["player"].shield, 2000);
    assert_eq!(summary.initial_state["player"].hull, 1000);
    assert_eq!(summary.initial_state["hostile"].shield, 1200);
    assert_eq!(summary.initial_state["hostile"].hull, 800);
    assert_eq!(summary.observed_final_state["player"].shield, 2000);
    assert_eq!(summary.observed_final_state["player"].hull, 1000);
    assert_eq!(summary.observed_final_state["hostile"].shield, 1125);
    assert_eq!(summary.observed_final_state["hostile"].hull, 775);
}

#[test]
fn resolves_synthetic_hostile_ship_ids_when_player_is_target() {
    let snapshot = snapshot_from_rows(TARGET_PLAYER_BATTLELOG);

    let export = extract_combat_observations(&snapshot);

    assert_eq!(export.gaps, Vec::<String>::new());
    assert_eq!(export.rows.len(), 1);
    let row = &export.rows[0];
    assert_eq!(row.attacker_side, "hostile");
    assert_eq!(row.defender_side, "player");
    assert_eq!(row.attacker_log_ship_id, "-77");
    assert_eq!(row.attacker_ship_id, "0");
    assert_eq!(row.defender_ship_id, "111");
}

#[test]
fn skips_charge_attacks() {
    let snapshot = snapshot_from_rows(CHARGE_ATTACK_BATTLELOG);

    let export = extract_combat_observations(&snapshot);

    assert_eq!(export.gaps, Vec::<String>::new());
    assert!(export.rows.is_empty());
}

#[test]
fn extracts_active_forbidden_tech_activations_from_battle_log_blocks() {
    let snapshot = snapshot_from_rows(FORBIDDEN_TECH_BATTLELOG);

    let export = extract_combat_observations(&snapshot);

    assert_eq!(export.gaps, Vec::<String>::new());
    assert_eq!(export.rows.len(), 1);
    let row = &export.rows[0];
    assert!(row
        .observed
        .triggered_effects
        .contains(&"forbidden_tech".to_string()));
    assert_eq!(row.observed.forbidden_tech_activations.len(), 1);
    let activation = &row.observed.forbidden_tech_activations[0];
    assert_eq!(activation.firing_ship_id.as_deref(), Some("111"));
    assert_eq!(activation.forbidden_tech_id, "ft-1");
    assert_eq!(activation.ability_buff_id, "ft-damage");
    assert_eq!(activation.value, 1.0);
}

#[test]
fn extracts_officer_activations_from_attack_blocks() {
    let snapshot = snapshot_from_rows(OFFICER_ACTIVATION_BATTLELOG);

    let export = extract_combat_observations(&snapshot);

    assert_eq!(export.gaps, Vec::<String>::new());
    assert_eq!(export.rows.len(), 1);
    let row = &export.rows[0];
    assert!(row
        .observed
        .triggered_effects
        .contains(&"officer".to_string()));
    assert_eq!(row.observed.officer_activations.len(), 1);
    let activation = &row.observed.officer_activations[0];
    assert_eq!(activation.firing_ship_id.as_deref(), Some("111"));
    assert_eq!(activation.officer_id, "officer-1");
    assert_eq!(activation.ability_buff_id, "officer-cascade");
    assert_eq!(activation.value, 0.05);
}

#[test]
fn python_overlay_preserves_mapped_activation_metadata() {
    let snapshot = snapshot_from_rows(OFFICER_ACTIVATION_BATTLELOG);
    let mut export = extract_combat_observations(&snapshot);
    let overlay = r#"{"battle_id":"457","attack_index":1,"observed":{"officer_activations":[{"firing_ship_id":"111","officer_id":"officer-1","ability_buff_id":"officer-cascade","value":0.05,"modifierCode":57,"op":"BUFFOPERATION_MULTIPLYADD","targetCode":1,"triggerCode":3,"conditionCodes":[1],"formula_effect":{"formula_stage":"unknown"}}]}}"#;

    let applied = apply_python_observation_overlays(&mut export.rows, overlay).expect("overlay");

    assert_eq!(applied, 1);
    let activation = &export.rows[0].observed.officer_activations[0];
    assert_eq!(activation.modifier_code.as_deref(), Some("57"));
    assert_eq!(activation.op.as_deref(), Some("BUFFOPERATION_MULTIPLYADD"));
    assert_eq!(activation.target_code.as_deref(), Some("1"));
    assert_eq!(activation.trigger_code.as_deref(), Some("3"));
    assert_eq!(activation.condition_codes, vec!["1".to_string()]);
}

#[test]
fn python_observed_overlay_clears_missing_activation_lists() {
    let snapshot = snapshot_from_rows(FORBIDDEN_TECH_BATTLELOG);
    let mut export = extract_combat_observations(&snapshot);

    assert_eq!(export.rows[0].observed.forbidden_tech_activations.len(), 1);

    let applied = apply_python_observation_overlays(
        &mut export.rows,
        r#"{"battle_id":"456","attack_index":1,"observed":{"triggered_effects":[]}}"#,
    )
    .expect("overlay");

    assert_eq!(applied, 1);
    assert!(export.rows[0]
        .observed
        .forbidden_tech_activations
        .is_empty());
    assert!(export.rows[0].observed.officer_activations.is_empty());
}

#[test]
fn python_overlay_preserves_ship_modifier_provenance() {
    let snapshot = snapshot_from_rows(BASIC_BATTLELOG);
    let mut export = extract_combat_observations(&snapshot);
    let overlay = r#"{"battle_id":"123","attack_index":1,"attacker":{"resolved_modifier_rows":[{"buff_id":"660954013","modifierCode":"59","buffOperation":"BUFFOPERATION_MULTIPLYADD","targetCode":"5","triggerCode":"24","selected_ranked_value":5.2,"source_type":"starbase","source_key":"starbase/660954013"}],"resolved_stat_source":{"source":"buff_audit","battle_id":"123","ship_id":"111","max_abs_residual":0,"math_statuses":{"ok":1}},"static_ship_bonus_effects":{"applied_modifiers":[{"modifierCode":"707","delta":9.9}],"skipped_modifiers":[{"modifierCode":"82001","application_status":"unsupported_trigger"}]}}}"#;

    let applied = apply_python_observation_overlays(&mut export.rows, overlay).expect("overlay");

    assert_eq!(applied, 1);
    let ship = &export.rows[0].attacker;
    assert_eq!(ship.resolved_modifier_rows.len(), 1);
    let row = &ship.resolved_modifier_rows[0];
    assert_eq!(row.buff_id, "660954013");
    assert_eq!(row.modifier_code.as_deref(), Some("59"));
    assert_eq!(
        row.buff_operation.as_deref(),
        Some("BUFFOPERATION_MULTIPLYADD")
    );
    assert_eq!(row.target_code.as_deref(), Some("5"));
    assert_eq!(row.trigger_code.as_deref(), Some("24"));
    assert_eq!(row.selected_ranked_value, 5.2);
    assert_eq!(row.source_type.as_deref(), Some("starbase"));
    assert_eq!(
        ship.resolved_stat_source
            .as_ref()
            .and_then(|value| value.get("source"))
            .and_then(|value| value.as_str()),
        Some("buff_audit")
    );
    assert_eq!(
        ship.static_ship_bonus_effects
            .as_ref()
            .and_then(|value| value.get("applied_modifiers"))
            .and_then(|value| value.as_array())
            .map(Vec::len),
        Some(1)
    );
}

fn snapshot_from_rows(rows: &[u8]) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(&parse_sync_body(rows).expect("sync body"), None);
    snapshot
}

const BASIC_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 123,
    "journal": {
      "id": 123,
      "initiator_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [2000],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_hps": {"111": 1000},
          "ship_shield_hps": {"111": 2000},
          "ship_stats": {"111": {"60": 2000, "61": 1000}},
          "attributes": {"hostile_level": 38},
          "status_effects": {"9001": 2},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "target_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "initial_ship_hps": [800],
        "initial_ship_shps": [1200],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "ship_hps": {"0": 800},
          "ship_shield_hps": {"0": 1200},
          "ship_stats": {"0": {"60": 1200, "61": 800}},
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
        1,
        25,
        775,
        75,
        1125,
        10,
        5,
        2,
        3,
        4,
        6,
        -99,
        -89,
        -97
      ]
    }
  }
]
"#;

const TARGET_PLAYER_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 789,
    "journal": {
      "id": 789,
      "initiator_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "initial_ship_hps": [800],
        "initial_ship_shps": [1200],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "ship_stats": {"0": {"60": 1200, "61": 800}},
          "active_buffs": []
        }
      },
      "target_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [2000],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_stats": {"111": {"60": 2000, "61": 1000}},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "battle_log": [
        -96,
        -90,
        -77,
        -98,
        "hostile-weapon",
        111,
        1.0,
        0.0,
        1,
        0,
        25,
        775,
        75,
        1125,
        10,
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

const CHARGE_ATTACK_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 555,
    "journal": {
      "id": 555,
      "initiator_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "target_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "active_buffs": []
        }
      },
      "battle_log": [-96, -90, 111, -98, "player-weapon", -95, -99, -89, -97]
    }
  }
]
"#;

const FORBIDDEN_TECH_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 456,
    "journal": {
      "id": 456,
      "initiator_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [2000],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_hps": {"111": 1000},
          "ship_shield_hps": {"111": 2000},
          "ship_stats": {"111": {"60": 2000, "61": 1000}},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "target_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "initial_ship_hps": [800],
        "initial_ship_shps": [1200],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "ship_stats": {"0": {"60": 1200, "61": 800}},
          "active_buffs": []
        }
      },
      "battle_log": [
        -96,
        -90,
        -84,
        111,
        -82,
        "ft-1",
        "ft-damage",
        1.0,
        -81,
        -83,
        111,
        -98,
        "player-weapon",
        0,
        1.0,
        0.0,
        1,
        1,
        25,
        775,
        75,
        1125,
        10,
        5,
        2,
        3,
        4,
        6,
        -99,
        -89,
        -97
      ]
    }
  }
]
"#;

const OFFICER_ACTIVATION_BATTLELOG: &[u8] = br#"
[
  {
    "type": "battlelog",
    "bid": 457,
    "journal": {
      "id": 457,
      "initiator_fleet_data": {
        "ship_ids": [111],
        "hull_ids": ["player-hull"],
        "initial_ship_hps": [1000],
        "initial_ship_shps": [2000],
        "deployed_fleet": {
          "ship_ids": [111],
          "hull_ids": ["player-hull"],
          "ship_hps": {"111": 1000},
          "ship_shield_hps": {"111": 2000},
          "ship_stats": {"111": {"60": 2000, "61": 1000}},
          "active_buffs": [{"buff_id": "player-buff"}]
        }
      },
      "target_fleet_data": {
        "ship_ids": [0],
        "hull_ids": ["hostile-hull"],
        "initial_ship_hps": [800],
        "initial_ship_shps": [1200],
        "deployed_fleet": {
          "ship_ids": [0],
          "hull_ids": ["hostile-hull"],
          "ship_stats": {"0": {"60": 1200, "61": 800}},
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
        25,
        775,
        75,
        1125,
        10,
        5,
        2,
        3,
        4,
        6,
        -93,
        111,
        -91,
        "officer-1",
        "officer-cascade",
        0.05,
        -92,
        -94,
        -99,
        -89,
        -97
      ]
    }
  }
]
"#;
