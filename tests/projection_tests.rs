use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::projection::{
    project_single_target, ProjectionError, ProjectionRequest,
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
  "modifier_effects": {}
}"#;
