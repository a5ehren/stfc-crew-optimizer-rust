use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::projection::{
    project_single_attack_with_context, project_single_target, project_single_target_with_context,
    CombatState, ProjectionAttackRequest, ProjectionBattleClass, ProjectionContext,
    ProjectionError, ProjectionRequest, ProjectionSide,
};
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn projects_rounds_from_live_ship_and_static_target() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"player-hull","tier":1,"level":1,"components":["player-armor","player-shield","player-engine","player-weapon"]}]"#,
        )
        .unwrap(),
        None,
    );
    let sources = build_projection_sources(&snapshot, &catalog);

    let report = project_single_target(ProjectionRequest {
        attacker: sources.player_ships[0].static_ship.clone(),
        defender: catalog
            .static_ship("hostile-hull", &[], 1, 1)
            .expect("hostile"),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 2,
    })
    .expect("projection");

    assert_eq!(report.rounds.len(), 2);
    assert_eq!(report.rounds[0].weapon_id, "player-weapon");
    assert!(report.rounds[0].raw_damage > 0);
    assert!(report.rounds[0].mitigation >= 0.0);
    assert!(report.defender_final.hull < report.defender_initial.hull);
}

#[test]
fn applies_damage_and_piercing_modifiers_to_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let baseline = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("baseline");
    let boosted = project_single_target(ProjectionRequest {
        attacker,
        defender,
        attacker_modifiers: ModifierTotals {
            all_damage: 1.0,
            all_piercing: 1.0,
            ..ModifierTotals::default()
        },
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("boosted");

    assert!(boosted.rounds[0].raw_damage > baseline.rounds[0].raw_damage);
    assert!(boosted.rounds[0].mitigation < baseline.rounds[0].mitigation);
}

#[test]
fn applies_officer_core_stat_modifiers_to_triangle_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("defender");

    let baseline = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("baseline");
    let boosted = project_single_target(ProjectionRequest {
        attacker,
        defender,
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals {
            officer_defense: 90.0,
            ..ModifierTotals::default()
        },
        max_rounds: 1,
    })
    .expect("boosted");

    assert!(boosted.rounds[0].mitigation > baseline.rounds[0].mitigation);
    assert!(boosted.rounds[0].hull_damage < baseline.rounds[0].hull_damage);
}

#[test]
fn observed_attack_projection_uses_observed_critical_multiplier() {
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG.replace("\"crit_modifier\":1.0", "\"crit_modifier\":2.0"),
    )
    .expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let projected = project_single_attack_with_context(
        ProjectionAttackRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals {
                crit_modifier: 10.0,
                ..ModifierTotals::default()
            },
            defender_modifiers: ModifierTotals::default(),
            defender_before: CombatState {
                hull: 1000,
                shield: 500,
            },
            weapon_id: "player-weapon".to_string(),
            round: 1,
            observed_critical: Some(true),
            attacker_captured_crit_modifier: Some(3.0),
            attacker_static_damage_bonus_applied: false,
            attacker_hyperthermic_decay_applied: false,
            standard_mitigation_override: None,
            isolytic_cascade_bonus: 0.0,
            isolytic_damage_multiplier_override: None,
        },
        ProjectionContext::default(),
    )
    .expect("projection");

    assert_eq!(projected.raw_damage, 1200);
}

#[test]
fn applies_isolytic_damage_and_defense_to_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let baseline = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("baseline");
    let boosted = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals {
            isolytic_damage: 0.5,
            ..ModifierTotals::default()
        },
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("boosted");
    let defended = project_single_target(ProjectionRequest {
        attacker,
        defender,
        attacker_modifiers: ModifierTotals {
            isolytic_damage: 0.5,
            ..ModifierTotals::default()
        },
        defender_modifiers: ModifierTotals {
            isolytic_defense: 1.0,
            ..ModifierTotals::default()
        },
        max_rounds: 1,
    })
    .expect("defended");

    assert!(boosted.rounds[0].hull_damage > baseline.rounds[0].hull_damage);
    assert!(defended.rounds[0].hull_damage < boosted.rounds[0].hull_damage);
}

#[test]
fn applies_apex_barrier_as_final_damage_reduction() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let baseline = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("baseline");
    let apex = project_single_target(ProjectionRequest {
        attacker,
        defender,
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals {
            apex_barrier: 10_000.0,
            ..ModifierTotals::default()
        },
        max_rounds: 1,
    })
    .expect("apex");

    let baseline_damage = baseline.rounds[0].shield_damage + baseline.rounds[0].hull_damage;
    let apex_damage = apex.rounds[0].shield_damage + apex.rounds[0].hull_damage;
    assert!(apex_damage < baseline_damage);
}

#[test]
fn apex_barrier_uses_live_denominator_from_observed_barrier_logs() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let projected = project_single_attack_with_context(
        ProjectionAttackRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals {
                apex_barrier: 27_000.0,
                ..ModifierTotals::default()
            },
            defender_before: CombatState {
                hull: 1000,
                shield: 500,
            },
            weapon_id: "player-weapon".to_string(),
            round: 1,
            observed_critical: Some(false),
            attacker_captured_crit_modifier: None,
            attacker_static_damage_bonus_applied: false,
            attacker_hyperthermic_decay_applied: false,
            standard_mitigation_override: Some(0.0),
            isolytic_cascade_bonus: 0.0,
            isolytic_damage_multiplier_override: None,
        },
        ProjectionContext::default(),
    )
    .expect("projection");

    assert_eq!(projected.raw_damage, 200);
    assert_eq!(projected.apex_mitigated_damage, 100);
    assert_eq!(projected.post_apex_damage, 100);
}

#[test]
fn applies_shield_bypass_modifier_223_to_allocation() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let projected = project_single_attack_with_context(
        ProjectionAttackRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals {
                shield_bypass: 1.0,
                ..ModifierTotals::default()
            },
            defender_before: CombatState {
                hull: 1000,
                shield: 500,
            },
            weapon_id: "player-weapon".to_string(),
            round: 1,
            observed_critical: Some(false),
            attacker_captured_crit_modifier: None,
            attacker_static_damage_bonus_applied: false,
            attacker_hyperthermic_decay_applied: false,
            standard_mitigation_override: Some(0.0),
            isolytic_cascade_bonus: 0.0,
            isolytic_damage_multiplier_override: None,
        },
        ProjectionContext::default(),
    )
    .expect("projection");

    assert_eq!(projected.raw_damage, 200);
    assert_eq!(projected.shield_damage, 0);
    assert_eq!(projected.hull_damage, 200);
    assert_eq!(projected.defender_after.shield, 500);
}

#[test]
fn applies_standard_hostile_raw_damage_scales_from_python_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let neutral = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("neutral");
    let standard_hostile = project_single_target_with_context(
        ProjectionRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals::default(),
            max_rounds: 1,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .expect("standard hostile");

    assert_eq!(neutral.rounds[0].raw_damage, 200);
    assert_eq!(standard_hostile.rounds[0].raw_damage, 300);
}

#[ignore]
#[test]
fn standard_hostile_negative_shot_count_does_not_collapse_static_weapon_volley() {
    let fixture = FIXTURE_CATALOG.replace(
        r#""hostile-weapon": {"id":"hostile-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":10.0,"maximum_damage":20.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":50.0,"penetration":50.0,"modulation":50.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
        r#""hostile-weapon": {"id":"hostile-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":1000.0,"maximum_damage":1000.0,"shots":10.0,"warm_up":1,"cooldown":1,"accuracy":50.0,"penetration":50.0,"modulation":50.0,"crit_chance":0.0,"crit_modifier":1.0}}"#,
    );
    let catalog = CombatStaticCatalog::from_json(&fixture).expect("catalog");
    let attacker = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("defender");

    let projected = project_single_attack_with_context(
        ProjectionAttackRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals {
                shot_count: -9.0,
                ..ModifierTotals::default()
            },
            defender_modifiers: ModifierTotals::default(),
            defender_before: CombatState {
                hull: 10_000,
                shield: 0,
            },
            weapon_id: "hostile-weapon".to_string(),
            round: 1,
            observed_critical: Some(false),
            attacker_captured_crit_modifier: None,
            attacker_static_damage_bonus_applied: false,
            attacker_hyperthermic_decay_applied: false,
            standard_mitigation_override: Some(0.0),
            isolytic_cascade_bonus: 0.0,
            isolytic_damage_multiplier_override: None,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    )
    .expect("projection");

    assert_eq!(projected.raw_damage, 761);
}

#[test]
fn applies_wave_defense_mitigation_surface_from_python_projection() {
    let fixture = FIXTURE_CATALOG
        .replace("\"Player\"", "\"Junker\"")
        .replace("\"Hostile\"", "\"Hull_L28_Destroyer_Klg_WaveDefense\"");
    let catalog = CombatStaticCatalog::from_json(&fixture).expect("catalog");
    let attacker = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("defender");

    let report = project_single_target_with_context(
        ProjectionRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals::default(),
            max_rounds: 1,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::WaveDefense,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    )
    .expect("wave defense");

    assert!((report.rounds[0].mitigation - 0.712).abs() < 1e-12);
}

#[test]
fn applies_wave_defense_player_isolytic_surface_from_python_projection() {
    let fixture = FIXTURE_CATALOG.replace("\"Player\"", "\"Junker\"");
    let catalog = CombatStaticCatalog::from_json(&fixture).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let report = project_single_target_with_context(
        ProjectionRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals::default(),
            max_rounds: 1,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::WaveDefense,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .expect("wave defense");

    assert!(report.rounds[0].isolytic_damage > 0);
}

#[test]
fn applies_wave_defense_damage_modifier_88_from_python_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let report = project_single_target_with_context(
        ProjectionRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals {
                wave_defense_damage: 2.2,
                ..ModifierTotals::default()
            },
            defender_modifiers: ModifierTotals::default(),
            max_rounds: 1,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::WaveDefense,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .expect("wave defense");

    assert_eq!(report.rounds[0].raw_damage, 493);
}

#[test]
fn applies_wave_defense_player_critical_raw_damage_scale_from_python_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let projected = project_single_attack_with_context(
        ProjectionAttackRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals::default(),
            defender_before: CombatState {
                hull: 1000,
                shield: 500,
            },
            weapon_id: "player-weapon".to_string(),
            round: 1,
            observed_critical: Some(true),
            attacker_captured_crit_modifier: None,
            attacker_static_damage_bonus_applied: false,
            attacker_hyperthermic_decay_applied: false,
            standard_mitigation_override: Some(0.0),
            isolytic_cascade_bonus: 0.0,
            isolytic_damage_multiplier_override: None,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::WaveDefense,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .expect("wave defense critical");

    assert_eq!(projected.raw_damage, 246);
}

#[test]
fn applies_standard_hostile_player_defender_apex_surface_from_python_projection() {
    let fixture = FIXTURE_CATALOG
        .replace("\"Player\"", "\"Monaveen\"")
        .replace(
            "\"minimum_damage\":10.0,\"maximum_damage\":20.0",
            "\"minimum_damage\":1000.0,\"maximum_damage\":2000.0",
        );
    let catalog = CombatStaticCatalog::from_json(&fixture).expect("catalog");
    let attacker = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("defender");

    let report = project_single_target_with_context(
        ProjectionRequest {
            attacker,
            defender,
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: ModifierTotals::default(),
            max_rounds: 1,
        },
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    )
    .expect("standard hostile");

    assert!(report.rounds[0].apex_mitigated_damage > 0);
}

#[test]
fn refuses_projection_for_unsupported_hull_type() {
    let catalog = CombatStaticCatalog::from_json(
        &FIXTURE_CATALOG.replace("HULLTYPE_EXPLORER", "HULLTYPE_UNKNOWN"),
    )
    .expect("catalog");
    let attacker = catalog
        .static_ship("player-hull", &[], 1, 1)
        .expect("attacker");
    let defender = catalog
        .static_ship("hostile-hull", &[], 1, 1)
        .expect("defender");

    let err = project_single_target(ProjectionRequest {
        attacker,
        defender,
        attacker_modifiers: ModifierTotals::default(),
        defender_modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect_err("unknown hull type is unsupported");

    assert_eq!(
        err,
        ProjectionError::UnsupportedHullType {
            role: "defender",
            hull_id: "hostile-hull".to_string(),
        }
    );
}

const FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-armor","player-shield","player-engine","player-weapon"],"core_stat_modifiers":[{"stat":"OFFICERCORESTATTYPE_ATTACK"},{"stat":"OFFICERCORESTATTYPE_DEFENSE"},{"stat":"OFFICERCORESTATTYPE_HEALTH"}]},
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
  "officer_core_stat_thresholds": {
    "1": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}],
    "2": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}],
    "3": [{"threshold":20.0,"bonus":0.1},{"threshold":40.0,"bonus":0.2},{"threshold":65.0,"bonus":0.3},{"threshold":90.0,"bonus":0.4}]
  },
  "modifier_effects": {}
}"#;
