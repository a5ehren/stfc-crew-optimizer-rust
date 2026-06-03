use serde_json::json;
use stfc_crew_optimizer_rust::core::exact_optimizer::select_exact_ship_candidates;
use stfc_crew_optimizer_rust::core::optimizer::SearchedShipReason;
use stfc_crew_optimizer_rust::core::optimizer::{
    ExactnessStatus, OptimizationAudit, ProjectionCacheAudit,
};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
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

#[test]
fn ship_policy_uses_owned_hard_counter_only() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(true), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let ships = select_exact_ship_candidates(&profile, target);

    assert_eq!(ships.len(), 1);
    assert_eq!(ships[0].ship.spec.id, "ship-counter");
    assert_eq!(ships[0].reason, SearchedShipReason::HardCounter);
}

#[test]
fn ship_policy_uses_strongest_overall_and_triangle_counter_without_owned_hard_counter() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(false), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let ships = select_exact_ship_candidates(&profile, target);

    assert_eq!(ships.len(), 2);
    assert_eq!(ships[0].ship.spec.id, "ship-strongest");
    assert_eq!(ships[0].reason, SearchedShipReason::StrongestOverall);
    assert_eq!(ships[1].ship.spec.id, "ship-battleship");
    assert_eq!(ships[1].reason, SearchedShipReason::TriangleCounter);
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
