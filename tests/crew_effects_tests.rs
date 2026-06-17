use std::collections::BTreeMap;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::crew_effects::{
    evaluate_crew_effects, CrewMemberEffectInput, EffectSupportError, OfficerRole,
};
use stfc_crew_optimizer_rust::core::optimizer::Objective;
use stfc_crew_optimizer_rust::core::player_profile::OwnedOfficer;
use stfc_crew_optimizer_rust::core::static_catalog::OfficerSpec;

#[test]
fn evaluates_direct_officer_and_ability_modifiers() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let captain = officer(
        "captain",
        "Captain",
        Some("cap-loot"),
        None,
        None,
        0.10,
        0.05,
        0.20,
    );
    let bridge = officer(
        "bridge",
        "Bridge",
        None,
        Some("side-iso"),
        None,
        0.05,
        0.03,
        0.0,
    );
    let below = officer(
        "below",
        "Below",
        None,
        None,
        Some("below-hull"),
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::StandardLoot,
        &[
            CrewMemberEffectInput::new(&captain, OfficerRole::Captain),
            CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(&below, OfficerRole::BelowDeck),
        ],
        &Default::default(),
    )
    .expect("effects supported");

    assert_close(state.reward.standard_loot, 0.60);
    assert_close(state.reward.chest_loot, 0.40);
    assert_eq!(state.modifiers.isolytic_damage, 0.15);
    // below-hull uses BUFFOPERATION_ADD (flat), so it lands in hull_hp_flat (absolute points),
    // not the percentage multiplier hull_hp.
    assert_eq!(state.modifiers.hull_hp, 0.0);
    assert_eq!(state.modifiers.hull_hp_flat, 0.25);
    assert_eq!(state.bridge_attack_bonus, 0.25);
    assert_eq!(state.bridge_defense_bonus, 0.13);
}

#[test]
fn relevant_unknown_modifier_fails_closed() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let captain = officer(
        "captain",
        "Captain",
        Some("cap-unknown"),
        None,
        None,
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::StandardLoot,
        &[CrewMemberEffectInput::new(&captain, OfficerRole::Captain)],
        &Default::default(),
    )
    .expect_err("unknown relevant effect fails");

    assert_eq!(
        error,
        EffectSupportError::UnsupportedModifier {
            source_id: "cap-unknown".to_string(),
            modifier_code: "999999".to_string(),
        }
    );
}

#[test]
fn real_catalog_passive_metadata_and_owned_rank_are_supported() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let mut bridge = officer(
        "bridge",
        "Ranked Bridge",
        None,
        Some("side-ranked-passive"),
        None,
        0.0,
        0.0,
        0.0,
    );
    bridge.rank = 2;

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("ranked passive metadata is supported");

    assert_close(state.modifiers.all_damage, 0.25);
}

#[test]
fn known_irrelevant_modifier_codes_are_noops_before_validation() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let bridge = officer(
        "bridge",
        "Utility Bridge",
        None,
        Some("side-utility-noop"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("known irrelevant modifier is a no-op");

    assert_eq!(state.modifiers, Default::default());
}

#[test]
fn missing_ability_effects_fail_closed() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let bridge = officer(
        "bridge",
        "Missing Bridge",
        None,
        Some("side-missing"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect_err("missing ability rows fail closed");

    assert_eq!(
        error,
        EffectSupportError::MissingAbilityEffects {
            ability_id: "side-missing".to_string(),
        }
    );
}

#[test]
fn empty_ability_effect_rows_fail_closed() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let bridge = officer(
        "bridge",
        "Empty Ability",
        None,
        Some("side-empty-effects"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect_err("empty ability rows fail closed");

    assert_eq!(
        error,
        EffectSupportError::MissingAbilityEffects {
            ability_id: "side-empty-effects".to_string(),
        }
    );
}

#[test]
fn ranked_effect_values_fail_closed_for_invalid_rank_inputs() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let mut rank_zero = officer(
        "bridge",
        "Rank Zero",
        None,
        Some("side-ranked-passive"),
        None,
        0.0,
        0.0,
        0.0,
    );
    rank_zero.rank = 0;

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&rank_zero, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect_err("rank zero is outside ranked values");

    assert_eq!(
        error,
        EffectSupportError::RankOutsideValues {
            source_id: "side-ranked-passive".to_string(),
            rank: 0,
        }
    );

    let empty_values = officer(
        "bridge",
        "Empty Values",
        None,
        Some("side-empty-values"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(
            &empty_values,
            OfficerRole::Bridge,
        )],
        &Default::default(),
    )
    .expect_err("empty values are outside ranked values");

    assert_eq!(
        error,
        EffectSupportError::RankOutsideValues {
            source_id: "side-empty-values".to_string(),
            rank: 1,
        }
    );
}

#[test]
fn burning_probability_enables_conditional_bridge_damage_bonus() {
    let combat_catalog = CombatStaticCatalog::from_json(BURNING_EFFECT_FIXTURE).expect("combat");
    let bridge = officer(
        "bridge",
        "Burning Punisher",
        None,
        Some("side-burning-damage"),
        None,
        0.0,
        0.0,
        0.0,
    );
    let below = officer(
        "below",
        "Neelix Style Below",
        None,
        None,
        Some("below-burning"),
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[
            CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(&below, OfficerRole::BelowDeck),
        ],
        &Default::default(),
    )
    .expect("burning synergy supported");

    assert_eq!(state.conditions.burning_enemy, 0.85);
    assert!((state.modifiers.all_damage - 0.425).abs() < 0.000001);
}

#[test]
fn on_fire_condition_state_maps_to_burning_damage_bonus() {
    let combat_catalog = CombatStaticCatalog::from_json(ON_FIRE_EFFECT_FIXTURE).expect("combat");
    let burner = officer(
        "below",
        "Burning Source",
        None,
        None,
        Some("below-burning"),
        0.0,
        0.0,
        0.0,
    );
    let bridge = officer(
        "bridge",
        "On Fire Bridge",
        None,
        Some("side-on-fire"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[
            CrewMemberEffectInput::new(&burner, OfficerRole::BelowDeck),
            CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge),
        ],
        &Default::default(),
    )
    .expect("on-fire state is supported");

    assert_eq!(state.conditions.burning_enemy, 0.85);
    assert!((state.modifiers.all_damage - 0.51).abs() < 0.000001);
}

#[test]
fn state_condition_effects_use_expected_value_for_each_supported_state() {
    let combat_catalog =
        CombatStaticCatalog::from_json(STATE_EFFECT_FIXTURE).expect("combat catalog");
    let officers = [
        officer(
            "burn",
            "Burn State",
            None,
            Some("burn-state"),
            None,
            0.0,
            0.0,
            0.0,
        ),
        officer(
            "breach",
            "Breach State",
            None,
            Some("breach-state"),
            None,
            0.0,
            0.0,
            0.0,
        ),
        officer(
            "morale",
            "Morale State",
            None,
            Some("morale-state"),
            None,
            0.0,
            0.0,
            0.0,
        ),
        officer(
            "assimilated",
            "Assimilated State",
            None,
            Some("assimilated-state"),
            None,
            0.0,
            0.0,
            0.0,
        ),
    ];

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[
            CrewMemberEffectInput::new(&officers[0], OfficerRole::Bridge),
            CrewMemberEffectInput::new(&officers[1], OfficerRole::Bridge),
            CrewMemberEffectInput::new(&officers[2], OfficerRole::Bridge),
            CrewMemberEffectInput::new(&officers[3], OfficerRole::Bridge),
        ],
        &Default::default(),
    )
    .expect("state effects are supported");

    assert!((state.conditions.burning_enemy - 0.5).abs() < 0.000001);
    assert!((state.conditions.breached_enemy - 0.4).abs() < 0.000001);
    assert!((state.conditions.high_morale_enemy - 0.3).abs() < 0.000001);
    assert!((state.conditions.assimilated_enemy - 0.2).abs() < 0.000001);
    assert!((state.modifiers.all_damage - 1.4).abs() < 0.000001);
}

#[test]
fn noncombat_crew_effects_are_ignored() {
    let combat_catalog = CombatStaticCatalog::from_json(NONCOMBAT_EFFECT_FIXTURE).expect("combat");
    let bridge = officer(
        "bridge",
        "Utility Bridge",
        None,
        Some("utility-bridge"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("noncombat effects are ignored");

    assert_eq!(state, Default::default());
}

#[test]
fn unknown_operation_state_effects_use_the_state_fallback() {
    let combat_catalog =
        CombatStaticCatalog::from_json(UNKNOWN_OPERATION_STATE_FIXTURE).expect("combat catalog");
    let bridge = officer(
        "bridge",
        "Unknown Op State",
        None,
        Some("unknown-op-state"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("unknown state operation is supported");

    assert!((state.conditions.high_morale_enemy - 0.5).abs() < 0.000001);
}

#[test]
fn numeric_condition_codes_are_supported_for_combat_effects() {
    let combat_catalog =
        CombatStaticCatalog::from_json(NUMERIC_CONDITION_EFFECT_FIXTURE).expect("combat catalog");
    let bridge = officer(
        "bridge",
        "Numeric Condition Bridge",
        None,
        Some("numeric-condition"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("numeric combat condition codes are supported");

    assert!((state.modifiers.all_damage - 0.25).abs() < 0.000001);
}

#[test]
fn numeric_context_combat_gates_support_combat_math_and_ignore_projection_noise() {
    let combat_catalog =
        CombatStaticCatalog::from_json(COMBAT_GATE_VARIANT_FIXTURE).expect("combat catalog");
    let bridge = officer(
        "bridge",
        "Gate Variant Bridge",
        None,
        Some("gate-variant"),
        None,
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge)],
        &Default::default(),
    )
    .expect("numeric combat gates are supported");

    assert!((state.modifiers.shield_repair - 0.2).abs() < 0.000001);
    assert!((state.modifiers.all_defense - 0.3).abs() < 0.000001);
    assert_eq!(state.reward, Default::default());
}

#[test]
fn condition_sources_preserve_fail_closed_validation() {
    let combat_catalog = CombatStaticCatalog::from_json(BURNING_EFFECT_FIXTURE).expect("combat");
    let mut rank_zero = officer(
        "below",
        "Rank Zero Burning",
        None,
        None,
        Some("below-burning"),
        0.0,
        0.0,
        0.0,
    );
    rank_zero.rank = 0;

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(
            &rank_zero,
            OfficerRole::BelowDeck,
        )],
        &Default::default(),
    )
    .expect_err("condition source rank zero fails closed");

    assert_eq!(
        error,
        EffectSupportError::RankOutsideValues {
            source_id: "below-burning".to_string(),
            rank: 0,
        }
    );

    let bad_context = officer(
        "below",
        "Bad Context Burning",
        None,
        None,
        Some("below-burning-bad-context"),
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(
            &bad_context,
            OfficerRole::BelowDeck,
        )],
        &Default::default(),
    )
    .expect_err("condition source context fails closed");

    assert_eq!(
        error,
        EffectSupportError::UnsupportedCondition {
            source_id: "below-burning-bad-context".to_string(),
        }
    );

    let bad_op = officer(
        "below",
        "Bad Op Burning",
        None,
        None,
        Some("below-burning-bad-op"),
        0.0,
        0.0,
        0.0,
    );

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(&bad_op, OfficerRole::BelowDeck)],
        &Default::default(),
    )
    .expect_err("condition source op fails closed");

    assert_eq!(
        error,
        EffectSupportError::UnsupportedOperation {
            source_id: "below-burning-bad-op".to_string(),
            op: "BUFFOPERATION_UNKNOWN".to_string(),
        }
    );
}

#[test]
fn condition_source_probabilities_default_clamp_and_combine() {
    let combat_catalog = CombatStaticCatalog::from_json(BURNING_EFFECT_FIXTURE).expect("combat");
    let default_chance = officer(
        "below",
        "Default Chance Burning",
        None,
        None,
        Some("below-burning-default-chance"),
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(
            &default_chance,
            OfficerRole::BelowDeck,
        )],
        &Default::default(),
    )
    .expect("default chance is supported");

    assert_eq!(state.conditions.burning_enemy, 1.0);

    let high_chance = officer(
        "below",
        "High Chance Burning",
        None,
        None,
        Some("below-burning-high-chance"),
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[CrewMemberEffectInput::new(
            &high_chance,
            OfficerRole::BelowDeck,
        )],
        &Default::default(),
    )
    .expect("clamped chance is supported");

    assert_eq!(state.conditions.burning_enemy, 1.0);

    let first = officer(
        "below-a",
        "Half Burning",
        None,
        None,
        Some("below-burning-half"),
        0.0,
        0.0,
        0.0,
    );
    let second = officer(
        "below-b",
        "Forty Burning",
        None,
        None,
        Some("below-burning-forty"),
        0.0,
        0.0,
        0.0,
    );

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[
            CrewMemberEffectInput::new(&first, OfficerRole::BelowDeck),
            CrewMemberEffectInput::new(&second, OfficerRole::BelowDeck),
        ],
        &Default::default(),
    )
    .expect("independent condition probabilities combine");

    assert!((state.conditions.burning_enemy - 0.7).abs() < 0.000001);
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "expected {expected}, got {actual}"
    );
}

fn officer(
    id: &str,
    name: &str,
    captain_ability_id: Option<&str>,
    officer_ability_id: Option<&str>,
    below_deck_ability_id: Option<&str>,
    attack_bonus: f64,
    defense_bonus: f64,
    loot_bonus: f64,
) -> OwnedOfficer {
    OwnedOfficer {
        officer_id: id.to_string(),
        display_name: name.to_string(),
        spec: OfficerSpec {
            id: id.to_string(),
            display_name: name.to_string(),
            loca_id: None,
            rarity: "RARITY_COMMON".to_string(),
            core_attack: 0.0,
            core_defense: 0.0,
            core_health: 0.0,
            attack_bonus,
            defense_bonus,
            loot_bonus_by_rank: vec![loot_bonus],
            rep_bonus_by_rank: vec![0.0],
            captain_ability_id: captain_ability_id.map(str::to_string),
            captain_ability_pvp_only: false,
            captain_ability_non_combat_only: false,
            officer_ability_id: officer_ability_id.map(str::to_string),
            officer_ability_pvp_only: false,
            officer_ability_non_combat_only: false,
            below_deck_ability_id: below_deck_ability_id.map(str::to_string),
            below_deck_ability_pvp_only: false,
            below_deck_ability_non_combat_only: false,
            portrait_path: None,
            portrait_art_id: None,
            portrait_internal_id: None,
            portrait_asset_name: None,
            portrait_identifier: None,
            captain_synergy: BTreeMap::new(),
            loot_captain_synergy: Vec::new(),
            synergy_id: None,
            officer_class: None,
        },
        level: 1,
        rank: 1,
    }
}

const COMBAT_EFFECT_FIXTURE: &str = r#"{
  "build_label": "effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "cap-loot": [{
      "source_id": "cap-loot",
      "source_name": "Captain Loot",
      "modifier_code": "71001",
      "modifier_label": "hostile loot",
      "op": "BUFFOPERATION_ADD",
      "values": [0.20],
      "show_percentage": true
    }],
    "side-iso": [{
      "source_id": "side-iso",
      "source_name": "Side Iso",
      "modifier_code": "707",
      "modifier_label": "isolytic damage",
      "op": "BUFFOPERATION_ADD",
      "values": [0.15],
      "show_percentage": true
    }],
    "below-hull": [{
      "source_id": "below-hull",
      "source_name": "Below Hull",
      "modifier_code": "61",
      "modifier_label": "hull hp",
      "op": "BUFFOPERATION_ADD",
      "values": [0.25],
      "show_percentage": true
    }],
    "cap-unknown": [{
      "source_id": "cap-unknown",
      "source_name": "Unknown",
      "modifier_code": "999999",
      "modifier_label": "unknown",
      "op": "BUFFOPERATION_ADD",
      "values": [1.0],
      "show_percentage": true
    }],
    "side-ranked-passive": [{
      "source_id": "side-ranked-passive",
      "source_name": "Ranked Passive",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "24",
      "values": [0.10, 0.25],
      "show_percentage": true
    }],
    "side-utility-noop": [{
      "source_id": "side-utility-noop",
      "source_name": "Utility Noop",
      "modifier_code": "66",
      "modifier_label": "utility",
      "op": "BUFFOPERATION_UNKNOWN",
      "target_code": "6",
      "trigger_code": "999",
      "condition_codes": ["unsupported"],
      "values": [1.0],
      "show_percentage": true
    }],
    "side-empty-effects": [],
    "side-empty-values": [{
      "source_id": "side-empty-values",
      "source_name": "Empty Values",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_ADD",
      "values": [],
      "show_percentage": true
    }]
  }
}"#;

const NONCOMBAT_EFFECT_FIXTURE: &str = r#"{
  "build_label": "noncombat-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "utility-bridge": [{
      "source_id": "utility-bridge",
      "source_name": "Utility Bridge",
      "modifier_code": "112",
      "modifier_label": "utility",
      "op": "BUFFOPERATION_ADD",
      "target_code": "104",
      "trigger_code": "118",
      "condition_codes": ["118"],
      "attributes": {
        "resources": ["12345"]
      },
      "values": [0.1],
      "show_percentage": true
    }],
    "utility-noop": [{
      "source_id": "utility-noop",
      "source_name": "Utility Noop",
      "modifier_code": "66",
      "modifier_label": "utility",
      "op": "BUFFOPERATION_UNKNOWN",
      "target_code": "6",
      "trigger_code": "999",
      "condition_codes": ["unsupported"],
      "values": [1.0],
      "show_percentage": true
    }]
  }
}"#;

const UNKNOWN_OPERATION_STATE_FIXTURE: &str = r#"{
  "build_label": "unknown-operation-state-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "unknown-op-state": [{
      "source_id": "unknown-op-state",
      "source_name": "Unknown Op State",
      "modifier_code": "18",
      "modifier_label": "morale",
      "op": "BUFFOPERATION_UNKNOWN",
      "target_code": "1",
      "trigger_code": "18",
      "condition_codes": ["43"],
      "attributes": {
        "factionId": "-1",
        "numRounds": 1,
        "percentage": 0.5,
        "state": "BATTLEUNITSTATE_HIGHMORALE"
      },
      "values": [1.0],
      "show_percentage": true
    }]
  }
}"#;

const NUMERIC_CONDITION_EFFECT_FIXTURE: &str = r#"{
  "build_label": "numeric-condition-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "numeric-condition": [{
      "source_id": "numeric-condition",
      "source_name": "Numeric Condition",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "1",
      "trigger_code": "25",
      "condition_codes": ["27", "131", "240"],
      "values": [0.25],
      "show_percentage": true
    }]
  }
}"#;

const COMBAT_GATE_VARIANT_FIXTURE: &str = r#"{
  "build_label": "combat-gate-variant-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "gate-variant": [{
      "source_id": "gate-variant",
      "source_name": "Gate Variant",
      "modifier_code": "16",
      "modifier_label": "shield repair",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "18",
      "condition_codes": ["27", "131"],
      "values": [0.20],
      "show_percentage": true
    }, {
      "source_id": "gate-variant",
      "source_name": "Gate Variant",
      "modifier_code": "73",
      "modifier_label": "all defense",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "target_code": "6",
      "trigger_code": "25",
      "condition_codes": ["27", "131"],
      "values": [0.30],
      "show_percentage": true
    }, {
      "source_id": "gate-variant",
      "source_name": "Gate Variant",
      "modifier_code": "131",
      "modifier_label": "utility",
      "op": "BUFFOPERATION_ADD",
      "target_code": "1",
      "trigger_code": "118",
      "condition_codes": ["240"],
      "values": [1.0],
      "show_percentage": true
    }]
  }
}"#;

const BURNING_EFFECT_FIXTURE: &str = r#"{
  "build_label": "burning-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-burning": [{
      "source_id": "below-burning",
      "source_name": "Apply Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.85
      },
      "show_percentage": true
    }],
    "below-burning-bad-context": [{
      "source_id": "below-burning-bad-context",
      "source_name": "Bad Context Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "target_code": "6",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.85
      },
      "show_percentage": true
    }],
    "below-burning-bad-op": [{
      "source_id": "below-burning-bad-op",
      "source_name": "Bad Op Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_UNKNOWN",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.85
      },
      "show_percentage": true
    }],
    "below-burning-default-chance": [{
      "source_id": "below-burning-default-chance",
      "source_name": "Default Chance Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy"
      },
      "show_percentage": true
    }],
    "below-burning-high-chance": [{
      "source_id": "below-burning-high-chance",
      "source_name": "High Chance Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 2.0
      },
      "show_percentage": true
    }],
    "below-burning-half": [{
      "source_id": "below-burning-half",
      "source_name": "Half Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.5
      },
      "show_percentage": true
    }],
    "below-burning-forty": [{
      "source_id": "below-burning-forty",
      "source_name": "Forty Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.4
      },
      "show_percentage": true
    }],
    "side-burning-damage": [{
      "source_id": "side-burning-damage",
      "source_name": "Burning Damage",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [0.50],
      "attributes": {
        "requires_condition": "burning_enemy"
      },
      "show_percentage": true
    }]
  }
}"#;

const ON_FIRE_EFFECT_FIXTURE: &str = r#"{
  "build_label": "on-fire-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-burning": [{
      "source_id": "below-burning",
      "source_name": "Burning",
      "modifier_code": "0",
      "modifier_label": "burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {"condition": "burning_enemy", "chance": 0.85},
      "show_percentage": true
    }],
    "side-on-fire": [{
      "source_id": "side-on-fire",
      "source_name": "On Fire Damage",
      "modifier_code": "18",
      "modifier_label": "on fire damage",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [0.6],
      "target_code": "6",
      "trigger_code": "18",
      "condition_codes": ["27"],
      "attributes": {"factionId": "-1", "numRounds": 1, "state": "BATTLEUNITSTATE_ONFIRE"},
      "show_percentage": true
    }]
  }
}"#;

const STATE_EFFECT_FIXTURE: &str = r#"{
  "build_label": "state-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "burn-state": [{
      "source_id": "burn-state",
      "source_name": "Burn State",
      "modifier_code": "18",
      "modifier_label": "burning",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [1.0],
      "target_code": "6",
      "trigger_code": "18",
      "condition_codes": ["27"],
      "attributes": {"factionId": "-1", "numRounds": 1, "percentage": 0.5, "state": "BATTLEUNITSTATE_ONFIRE"},
      "show_percentage": true
    }],
    "breach-state": [{
      "source_id": "breach-state",
      "source_name": "Breach State",
      "modifier_code": "18",
      "modifier_label": "breached",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [1.0],
      "target_code": "6",
      "trigger_code": "18",
      "condition_codes": ["27"],
      "attributes": {"factionId": "-1", "numRounds": 2, "percentage": 0.4, "state": "BATTLEUNITSTATE_BREACHED"},
      "show_percentage": true
    }],
    "morale-state": [{
      "source_id": "morale-state",
      "source_name": "Morale State",
      "modifier_code": "18",
      "modifier_label": "morale",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [1.0],
      "target_code": "1",
      "trigger_code": "18",
      "condition_codes": ["27"],
      "attributes": {"factionId": "-1", "numRounds": 2, "percentage": 0.3, "state": "BATTLEUNITSTATE_HIGHMORALE"},
      "show_percentage": true
    }],
    "assimilated-state": [{
      "source_id": "assimilated-state",
      "source_name": "Assimilated State",
      "modifier_code": "18",
      "modifier_label": "assimilated",
      "op": "BUFFOPERATION_MULTIPLYADD",
      "values": [1.0],
      "target_code": "6",
      "trigger_code": "18",
      "condition_codes": ["27"],
      "attributes": {"factionId": "-1", "numRounds": 4, "percentage": 0.2, "state": "BATTLEUNITSTATE_ASSIMILATED"},
      "show_percentage": true
    }]
  }
}"#;


#[test]
fn synergy_bars_same_group_different_class_returns_2() {
    let captain = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            officer_class: Some("command".to_string()),
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    let bridge = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            officer_class: Some("science".to_string()),
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    assert_eq!(stfc_crew_optimizer_rust::core::crew_effects::compute_synergy_bars(&bridge, &captain), 2);
}

#[test]
fn synergy_bars_same_group_same_class_returns_1() {
    let captain = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            officer_class: Some("command".to_string()),
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    let bridge = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            officer_class: Some("command".to_string()),
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    assert_eq!(stfc_crew_optimizer_rust::core::crew_effects::compute_synergy_bars(&bridge, &captain), 1);
}

#[test]
fn synergy_bars_different_group_returns_0() {
    let captain = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    let bridge = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-b".to_string()), 
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    assert_eq!(stfc_crew_optimizer_rust::core::crew_effects::compute_synergy_bars(&bridge, &captain), 0);
}

#[test]
fn synergy_bars_missing_synergy_id_returns_0() {
    let captain = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: None, 
            officer_class: Some("command".to_string()),
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    let bridge = OwnedOfficer { 
        spec: OfficerSpec { 
            synergy_id: Some("group-a".to_string()), 
            ..Default::default() 
        }, 
        ..Default::default() 
    };
    assert_eq!(stfc_crew_optimizer_rust::core::crew_effects::compute_synergy_bars(&bridge, &captain), 0);
}
