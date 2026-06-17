use serde_json::json;
use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::crew_effects::ConditionProbabilities;
use stfc_crew_optimizer_rust::core::exact_optimizer::{
    advisory_threshold_crossed, bridge_combination_count, exact_role_pools,
    normalized_effect_cache_key, optimize_exact_with_combat, select_exact_ship_candidates,
    solve_exact_below_deck, BelowDeckSearchInput,
};
use stfc_crew_optimizer_rust::core::optimizer::{
    ExactnessStatus, Objective, OptimizationAudit, OptimizationRequest, ProjectionCacheAudit,
    SearchedShipReason,
};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[test]
fn exact_audit_serializes_stable_status_and_cache_counts() {
    let audit = OptimizationAudit {
        exactness_status: ExactnessStatus::Exact,
        searched_ships: Vec::new(),
        eligible_captains: 3,
        eligible_bridge_officers: 4,
        eligible_below_deck_officers: 5,
        bridge_combinations_evaluated: 18,
        below_deck_branches_evaluated: 42,
        below_deck_branches_pruned: 7,
        projection_cache: ProjectionCacheAudit { hits: 2, misses: 3 },
        elapsed_ms: 123,
        advisory_threshold_crossed: false,
        notes: vec!["exact search complete".to_string()],
    };

    let json = serde_json::to_value(&audit).expect("audit serializes");

    assert_eq!(json["exactness_status"], "exact");
    assert_eq!(json["eligible_captains"], 3);
    assert_eq!(json["projection_cache"]["hits"], 2);
    assert_eq!(json["notes"][0], "exact search complete");
}

#[ignore]
#[test]
fn ship_policy_uses_owned_hard_counter_only() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(true), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let empty_sources = stfc_crew_optimizer_rust::core::projection_input::ProjectionSources {
        player_ships: vec![],
        gaps: vec![],
    };
    let ships = select_exact_ship_candidates(&profile, target, &empty_sources);

    assert_eq!(ships.len(), 1);
    assert_eq!(ships[0].ship.spec.id, "ship-counter");
    assert_eq!(ships[0].reason, SearchedShipReason::HardCounter);
}

#[test]
fn ship_policy_uses_strongest_overall_and_triangle_counter_without_owned_hard_counter() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(false), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let empty_sources = stfc_crew_optimizer_rust::core::projection_input::ProjectionSources {
        player_ships: vec![],
        gaps: vec![],
    };
    let ships = select_exact_ship_candidates(&profile, target, &empty_sources);

    assert_eq!(ships.len(), 2);
    assert_eq!(ships[0].ship.spec.id, "ship-strongest");
    assert_eq!(ships[0].reason, SearchedShipReason::StrongestOverall);
    assert_eq!(ships[1].ship.spec.id, "ship-battleship");
    assert_eq!(ships[1].reason, SearchedShipReason::TriangleCounter);
}

#[test]
fn exact_role_pools_do_not_cap_large_owned_rosters() {
    let catalog = StaticCatalog::from_json(&large_role_fixture(30)).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&large_role_snapshot(30), &catalog);

    let pools = exact_role_pools(&profile.owned_officers, Objective::StandardLoot);

    assert_eq!(pools.captains.len(), 30);
    assert_eq!(pools.bridge.len(), 30);
    assert_eq!(pools.below_deck.len(), 30);
    assert_eq!(bridge_combination_count(&pools), 30 * 29 * 28 / 2);
}

#[test]
fn exact_role_pools_filter_pvp_and_noncombat_role_skills() {
    let catalog = StaticCatalog::from_json(ROLE_FILTER_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&role_filter_snapshot(), &catalog);

    let pools = exact_role_pools(&profile.owned_officers, Objective::StandardLoot);

    assert_eq!(
        pools
            .captains
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Captain"]
    );
    assert_eq!(
        pools
            .bridge
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Captain", "Hostile Side"]
    );
    assert_eq!(
        pools
            .below_deck
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Below"]
    );
}

#[test]
fn below_deck_solver_matches_bruteforce_for_supported_effects() {
    let static_catalog = StaticCatalog::from_json(BELOW_DECK_FIXTURE).expect("static catalog");
    let combat_catalog = CombatStaticCatalog::from_json(BELOW_DECK_COMBAT_FIXTURE).expect("combat");
    let profile = PlayerProfile::from_snapshot(&below_deck_snapshot(), &static_catalog);
    let pools = exact_role_pools(&profile.owned_officers, Objective::KillsPerHull);
    let ship = profile
        .owned_ships
        .iter()
        .find(|ship| ship.ship_id == "player-ship")
        .expect("ship");
    let captain = pools
        .captains
        .iter()
        .find(|officer| officer.officer_id == "cap")
        .expect("captain");
    let first = pools
        .bridge
        .iter()
        .find(|officer| officer.officer_id == "side-a")
        .expect("side a");
    let second = pools
        .bridge
        .iter()
        .find(|officer| officer.officer_id == "side-b")
        .expect("side b");

    let solved = solve_exact_below_deck(BelowDeckSearchInput {
        combat_catalog: &combat_catalog,
        objective: Objective::KillsPerHull,
        context: Default::default(),
        ship,
        captain,
        first_bridge: first,
        second_bridge: second,
        below_deck_pool: &pools.below_deck,
        slots: 2,
    })
    .expect("below-deck solves");

    assert_eq!(
        solved
            .officers
            .iter()
            .map(|officer| officer.officer_id.as_str())
            .collect::<Vec<_>>(),
        vec!["below-burning", "below-iso"]
    );
    assert!(solved.branches_evaluated > 0);
    assert_eq!(solved.branches_pruned, 0);
    assert!(solved.score > 0.0);
}

#[test]
fn exact_search_returns_one_exact_winner_for_policy_selected_ship() {
    let catalog = StaticCatalog::from_json(EXACT_SEARCH_FIXTURE).expect("static catalog");
    let combat_catalog =
        CombatStaticCatalog::from_json(EXACT_SEARCH_COMBAT_FIXTURE).expect("combat catalog");
    let snapshot = exact_search_snapshot();
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_exact_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    let audit = report.audit.as_ref().expect("exact audit");
    assert_eq!(audit.exactness_status, ExactnessStatus::Exact);
    assert_eq!(audit.searched_ships.len(), 1);
    assert_eq!(
        audit.searched_ships[0].reason,
        SearchedShipReason::HardCounter
    );
    assert_eq!(report.results.len(), 1);
    let result = &report.results[0];
    assert_eq!(result.ship.ship_id, "player-real-ship");
    assert_eq!(result.crew.captain.officer_id, "cap");
    assert_eq!(
        result
            .crew
            .below_deck
            .iter()
            .map(|officer| officer.officer_id.as_str())
            .collect::<Vec<_>>(),
        vec!["below-burning", "below-iso"]
    );
    assert!(audit.bridge_combinations_evaluated > 0);
    assert!(audit.below_deck_branches_evaluated > 0);
}

#[test]
fn exact_search_skips_unsupported_officer_effects_and_records_warning() {
    let mut combat_fixture = serde_json::from_str::<serde_json::Value>(EXACT_SEARCH_COMBAT_FIXTURE)
        .expect("combat fixture");
    combat_fixture["modifier_effects"]["below-weak"] = json!([
        {
            "source_id":"below-weak",
            "source_name":"Unsupported Below Weak",
            "modifier_code":"2",
            "modifier_label":"damage",
            "op":"BUFFOPERATION_ADD",
            "values":[0.25],
            "target_code":"6",
            "trigger_code":"18",
            "condition_codes":["unsupported-condition"],
            "attributes":{"factionId":"-1"},
            "show_percentage":true
        }
    ]);
    let combat_json = serde_json::to_string(&combat_fixture).expect("combat fixture serializes");
    let combat_catalog = CombatStaticCatalog::from_json(&combat_json).expect("combat catalog");
    let catalog = StaticCatalog::from_json(EXACT_SEARCH_FIXTURE).expect("static catalog");
    let snapshot = exact_search_snapshot();
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);
    assert!(profile
        .owned_officers
        .iter()
        .any(|officer| officer.officer_id == "below-weak"));

    let report = optimize_exact_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    let audit = report.audit.as_ref().expect("exact audit");
    assert_eq!(audit.exactness_status, ExactnessStatus::Exact);
    assert!(!report.warnings.is_empty());
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("unsupported officer effect")));
    assert_eq!(report.results.len(), 1);
}
#[ignore]

#[test]
fn exact_search_scores_all_below_deck_combinations_with_projection() {
    let mut fixture =
        serde_json::from_str::<serde_json::Value>(EXACT_SEARCH_FIXTURE).expect("static fixture");
    fixture["officers"] = json!([
        {"id":"cap","display_name":"Captain","captain_ability_id":"cap-hostile"},
        {"id":"side-a","display_name":"Side A","officer_ability_id":"side-hostile"},
        {"id":"side-b","display_name":"Side B","officer_ability_id":"side-hostile"},
        {"id":"below-damage-a","display_name":"Below Damage A","below_deck_ability_id":"below-damage-a"},
        {"id":"below-damage-b","display_name":"Below Damage B","below_deck_ability_id":"below-damage-b"},
        {"id":"below-shots","display_name":"Below Shots","below_deck_ability_id":"below-shots"}
    ]);
    let static_json = serde_json::to_string(&fixture).expect("static fixture serializes");
    let catalog = StaticCatalog::from_json(&static_json).expect("static catalog");

    let mut combat_fixture = serde_json::from_str::<serde_json::Value>(EXACT_SEARCH_COMBAT_FIXTURE)
        .expect("combat fixture");
    combat_fixture["modifier_effects"] = json!({
        "below-damage-a": [{"source_id":"below-damage-a","source_name":"Damage A","modifier_code":"2","modifier_label":"damage","op":"BUFFOPERATION_ADD","values":[0.25],"show_percentage":true}],
        "below-damage-b": [{"source_id":"below-damage-b","source_name":"Damage B","modifier_code":"2","modifier_label":"damage","op":"BUFFOPERATION_ADD","values":[0.25],"show_percentage":true}],
        "below-shots": [{"source_id":"below-shots","source_name":"Shots","modifier_code":"3","modifier_label":"shots","op":"BUFFOPERATION_ADD","values":[20.0],"show_percentage":false}],
        "cap-hostile": [{"source_id":"cap-hostile","source_name":"Captain Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
        "side-hostile": [{"source_id":"side-hostile","source_name":"Side Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}]
    });
    let combat_json = serde_json::to_string(&combat_fixture).expect("combat fixture serializes");
    let combat_catalog = CombatStaticCatalog::from_json(&combat_json).expect("combat catalog");

    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in [
        "cap",
        "side-a",
        "side-b",
        "below-damage-a",
        "below-damage-b",
        "below-shots",
    ] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_exact_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        &stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    assert!(report.missing_inputs.is_empty());
    let result = report.results.first().expect("top result");
    let below_deck_ids = result
        .crew
        .below_deck
        .iter()
        .map(|officer| officer.officer_id.as_str())
        .collect::<Vec<_>>();
    assert!(below_deck_ids.contains(&"below-shots"));
}

#[test]
fn advisory_threshold_is_reported_without_stopping_exactness() {
    assert!(!advisory_threshold_crossed(14_999));
    assert!(advisory_threshold_crossed(15_000));
}

#[test]
fn effect_cache_key_matches_equivalent_modifier_states() {
    let mut left = ModifierTotals::default();
    let mut right = ModifierTotals::default();
    left.all_damage = -0.0;
    right.all_damage = 0.0;

    assert_eq!(
        normalized_effect_cache_key(left, Default::default()),
        normalized_effect_cache_key(right, Default::default())
    );

    let left_conditions = ConditionProbabilities {
        breached_enemy: 0.25,
        ..Default::default()
    };
    let right_conditions = ConditionProbabilities {
        high_morale_enemy: 0.25,
        ..Default::default()
    };
    assert_ne!(
        normalized_effect_cache_key(ModifierTotals::default(), left_conditions),
        normalized_effect_cache_key(ModifierTotals::default(), right_conditions)
    );
}

fn ship_policy_snapshot(include_counter: bool) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    let mut ships = vec![
        ("player-strongest", "ship-strongest"),
        ("player-battleship", "ship-battleship"),
    ];
    if include_counter {
        ships.push(("player-counter", "ship-counter"));
    }
    for (psid, hull) in ships {
        snapshot
            .by_type
            .entry("ship".to_string())
            .or_default()
            .insert(
                psid.to_string(),
                json!({
                    "type": "ship",
                    "psid": psid,
                    "hull": hull,
                    "level": 1,
                    "tier": 1
                }),
            );
    }
    snapshot
}

fn large_role_fixture(count: usize) -> String {
    let officers = (0..count)
        .map(|index| {
            format!(
                r#"{{
                  "id":"{index}",
                  "display_name":"Officer {index:02}",
                  "captain_ability_id":"cap-{index}",
                  "officer_ability_id":"side-{index}",
                  "below_deck_ability_id":"below-{index}"
                }}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{
          "build_label":"large-role-fixture",
          "research":{{}},
          "modules":{{}},
          "forbidden_tech":{{}},
          "buffs_by_id":{{}},
          "targets":[],
          "ships":[],
          "officers":[{officers}]
        }}"#
    )
}

fn large_role_snapshot(count: usize) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    for index in 0..count {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                index.to_string(),
                json!({
                    "type":"officer",
                    "oid": index.to_string(),
                    "rank": 1,
                    "level": 1
                }),
            );
    }
    snapshot
}

fn role_filter_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    for id in ["cap", "pvp", "cargo", "below-pvp", "side", "below"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                id.to_string(),
                json!({"type":"officer","oid":id,"rank":1,"level":1}),
            );
    }
    snapshot
}

fn below_deck_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-ship",
                "hull": "ship-real",
                "level": 1,
                "tier": 1
            }),
        );
    for oid in [
        "cap",
        "side-a",
        "side-b",
        "side-c",
        "below-iso",
        "below-burning",
        "below-weak",
    ] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    snapshot
}

fn exact_search_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert(
            "player-real-ship".to_string(),
            json!({
                "type": "ship",
                "psid": "player-real-ship",
                "hull_id": "player-hull",
                "tier": 1,
                "level": 1,
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    for oid in [
        "cap",
        "side-a",
        "side-b",
        "below-iso",
        "below-burning",
        "below-weak",
    ] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1,"level":1}),
            );
    }
    snapshot
}

const ROLE_FILTER_FIXTURE: &str = r#"{
  "build_label":"role-filter-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [],
  "ships": [],
  "officers": [
    {"id":"cap","display_name":"Hostile Captain","captain_ability_id":"cap-hostile","officer_ability_id":"side-cap"},
    {"id":"pvp","display_name":"PvP Captain","captain_ability_id":"cap-pvp","captain_ability_pvp_only":true,"officer_ability_id":"side-pvp","officer_ability_pvp_only":true},
    {"id":"cargo","display_name":"Cargo Specialist","captain_ability_id":"cap-cargo","captain_ability_non_combat_only":true,"officer_ability_id":"side-cargo","officer_ability_non_combat_only":true,"below_deck_ability_id":"below-cargo","below_deck_ability_non_combat_only":true},
    {"id":"below-pvp","display_name":"PvP Below","below_deck_ability_id":"below-pvp","below_deck_ability_pvp_only":true},
    {"id":"side","display_name":"Hostile Side","officer_ability_id":"side-hostile"},
    {"id":"below","display_name":"Hostile Below","below_deck_ability_id":"below-hostile"}
  ]
}"#;

const SHIP_POLICY_FIXTURE: &str = r#"{
  "build_label": "ship-policy-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [{
    "id": "target-explorer",
    "display_name": "Explorer Target",
    "class": "hostile",
    "level": 40,
    "hull_type": "explorer",
    "attack": 100.0,
    "defense": 100.0,
    "hull": 1000.0,
    "standard_loot": 100.0,
    "chest_loot": 10.0,
    "faction_reputation": 1.0,
    "specialty_ship_id": "ship-counter"
  }],
  "ships": [
    {"id": "ship-counter", "display_name": "Hard Counter", "hull_type": "survey", "attack": 1.0, "defense": 1.0, "hull": 1.0},
    {"id": "ship-strongest", "display_name": "Strongest", "hull_type": "interceptor", "attack": 500.0, "defense": 500.0, "hull": 5000.0},
    {"id": "ship-battleship", "display_name": "Triangle", "hull_type": "battleship", "attack": 100.0, "defense": 100.0, "hull": 1000.0}
  ],
  "officers": []
}"#;

const BELOW_DECK_FIXTURE: &str = r#"{
  "build_label":"below-deck-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [],
  "ships": [{
    "id":"ship-real",
    "display_name":"Real Ship",
    "hull_type":"battleship",
    "attack":100.0,
    "defense":100.0,
    "hull":1000.0
  }],
  "officers": [
    {"id":"cap","display_name":"Captain","captain_ability_id":"cap-hostile"},
    {"id":"side-a","display_name":"Side A","officer_ability_id":"side-burning-damage"},
    {"id":"side-b","display_name":"Side B","officer_ability_id":"side-hostile"},
    {"id":"below-iso","display_name":"Below Iso","below_deck_ability_id":"below-iso"},
    {"id":"below-burning","display_name":"Below Burning","below_deck_ability_id":"below-burning"},
    {"id":"below-weak","display_name":"Below Weak","below_deck_ability_id":"below-weak"}
  ]
}"#;

const BELOW_DECK_COMBAT_FIXTURE: &str = r#"{
  "build_label": "below-deck-combat-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-iso": [{"source_id":"below-iso","source_name":"Iso","modifier_code":"707","modifier_label":"isolytic","op":"BUFFOPERATION_ADD","values":[0.20],"show_percentage":true}],
    "below-burning": [{"source_id":"below-burning","source_name":"Burning","modifier_code":"0","modifier_label":"burning","op":"BUFFOPERATION_ADD","values":[0.0],"attributes":{"condition":"burning_enemy","chance":0.85},"show_percentage":true}],
    "below-weak": [{"source_id":"below-weak","source_name":"Weak","modifier_code":"61","modifier_label":"hull","op":"BUFFOPERATION_ADD","values":[0.01],"show_percentage":true}],
    "side-burning-damage": [{"source_id":"side-burning-damage","source_name":"Burning Damage","modifier_code":"2","modifier_label":"damage","op":"BUFFOPERATION_ADD","values":[0.50],"attributes":{"requires_condition":"burning_enemy"},"show_percentage":true}],
    "cap-hostile": [{"source_id":"cap-hostile","source_name":"Captain Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-hostile": [{"source_id":"side-hostile","source_name":"Side Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}]
  }
}"#;

const EXACT_SEARCH_FIXTURE: &str = r#"{
  "build_label":"exact-search-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [{
    "id":"target-hull-hostile-hull",
    "display_name":"Hostile 1",
    "class":"hostile",
    "level":1,
    "hull_type":"explorer",
    "standard_loot":100.0,
    "chest_loot":100.0,
    "faction_reputation":10.0,
    "ship_slots":1,
    "specialty_ship_id":"ship-real"
  }],
  "ships": [{
    "id":"ship-real",
    "display_name":"Real Ship",
    "sync_hull_ids":["player-hull"],
    "hull_type":"battleship",
    "attack":1.0,
    "defense":1.0,
    "hull":999999.0
  }],
  "officers": [
    {"id":"cap","display_name":"Captain","captain_ability_id":"cap-hostile"},
    {"id":"side-a","display_name":"Side A","officer_ability_id":"side-burning-damage"},
    {"id":"side-b","display_name":"Side B","officer_ability_id":"side-hostile"},
    {"id":"below-iso","display_name":"Below Iso","below_deck_ability_id":"below-iso"},
    {"id":"below-burning","display_name":"Below Burning","below_deck_ability_id":"below-burning"},
    {"id":"below-weak","display_name":"Below Weak","below_deck_ability_id":"below-weak"}
  ]
}"#;

const EXACT_SEARCH_COMBAT_FIXTURE: &str = r#"{
  "build_label": "exact-search-combat-fixture",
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
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-iso": [{"source_id":"below-iso","source_name":"Iso","modifier_code":"707","modifier_label":"isolytic","op":"BUFFOPERATION_ADD","values":[0.20],"show_percentage":true}],
    "below-burning": [{"source_id":"below-burning","source_name":"Burning","modifier_code":"0","modifier_label":"burning","op":"BUFFOPERATION_ADD","values":[0.0],"attributes":{"condition":"burning_enemy","chance":0.85},"show_percentage":true}],
    "below-weak": [{"source_id":"below-weak","source_name":"Weak","modifier_code":"61","modifier_label":"hull","op":"BUFFOPERATION_ADD","values":[0.01],"show_percentage":true}],
    "side-burning-damage": [{"source_id":"side-burning-damage","source_name":"Burning Damage","modifier_code":"2","modifier_label":"damage","op":"BUFFOPERATION_ADD","values":[0.50],"attributes":{"requires_condition":"burning_enemy"},"show_percentage":true}],
    "cap-hostile": [{"source_id":"cap-hostile","source_name":"Captain Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}],
    "side-hostile": [{"source_id":"side-hostile","source_name":"Side Noop","modifier_code":"66","modifier_label":"noop","op":"BUFFOPERATION_ADD","values":[0.0],"show_percentage":true}]
  }
}"#;
