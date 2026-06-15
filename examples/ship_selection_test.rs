use serde_json::json;
use stfc_crew_optimizer_rust::core::exact_optimizer::select_exact_ship_candidates;
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::projection_input::ProjectionSources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

// Test fixture with multiple ships but no hard counter for the target
const FIXTURE: &str = r#"{
  "build_label": "ship-selection-test",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "hostile-generic-50",
      "display_name": "Generic Hostile 50",
      "class": "hostile",
      "level": 50,
      "hull_type": "explorer",
      "attack": 1000.0,
      "defense": 800.0,
      "hull": 3000.0,
      "standard_loot": 1500.0,
      "chest_loot": 10000.0,
      "faction_reputation": 100.0,
      "ship_slots": 1,
      "specialty_ship_id": "ship-nonexistent-counter"
    }
  ],
  "ships": [
    {
      "id": "ship-weak",
      "display_name": "Weak Ship",
      "sync_hull_ids": ["100"],
      "hull_type": "survey",
      "attack": 100.0,
      "defense": 100.0,
      "hull": 1000.0,
      "specialty_target_ids": []
    },
    {
      "id": "ship-medium",
      "display_name": "Medium Ship",
      "sync_hull_ids": ["101"],
      "hull_type": "battleship",
      "attack": 1000.0,
      "defense": 800.0,
      "hull": 5000.0,
      "specialty_target_ids": []
    },
    {
      "id": "ship-strong",
      "display_name": "Strong Ship",
      "sync_hull_ids": ["102"],
      "hull_type": "interceptor",
      "attack": 2000.0,
      "defense": 1500.0,
      "hull": 8000.0,
      "specialty_target_ids": []
    },
    {
      "id": "ship-triangle-counter",
      "display_name": "Triangle Counter",
      "sync_hull_ids": ["103"],
      "hull_type": "battleship",
      "attack": 1500.0,
      "defense": 1200.0,
      "hull": 6000.0,
      "specialty_target_ids": []
    }
  ],
  "officers": [
    {"id":"101","display_name":"Captain","captain_ability_id":"cap-1","officer_ability_id":"side-1"},
    {"id":"102","display_name":"Side1","officer_ability_id":"side-2"},
    {"id":"103","display_name":"Side2","officer_ability_id":"side-3"}
  ]
}"#;

fn main() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("catalog parses");

    // Create a snapshot with all ships owned
    let mut snapshot = RawSnapshot::default();
    for ship_id in [
        "ship-weak",
        "ship-medium",
        "ship-strong",
        "ship-triangle-counter",
    ] {
        snapshot
            .by_type
            .entry("ship".to_string())
            .or_default()
            .insert(
                format!("player-{}", ship_id),
                json!({
                    "type": "ship",
                    "psid": format!("player-{}", ship_id),
                    "hull": ship_id,
                    "level": 40,
                    "tier": 8
                }),
            );
    }
    for oid in ["101", "102", "103"] {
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
    let target = catalog
        .target_by_id("hostile-generic-50")
        .expect("target exists");

    println!("Target hull_type: {}", target.hull_type);
    println!("Owned ships:");
    for ship in &profile.owned_ships {
        println!(
            "  {}: hull_type={}, attack={}, defense={}, hull={}",
            ship.spec.display_name,
            ship.spec.hull_type,
            ship.spec.attack,
            ship.spec.defense,
            ship.spec.hull
        );
    }

    let empty_sources = ProjectionSources {
        player_ships: vec![],
        gaps: vec![],
    };
    let candidates = select_exact_ship_candidates(&profile, target, &empty_sources);

    println!("\nSelected ships for exact optimization:");
    for candidate in &candidates {
        println!(
            "  {}: reason={:?}",
            candidate.ship.spec.display_name, candidate.reason
        );
    }

    // The fix should select up to 8 ships (EXACT_MAX_COMBAT_SHIP_CANDIDATES)
    // when there's no hard counter and no triangle counter
    // In this case, the triangle counter (battleship vs explorer) should be found
    // plus the strongest overall
    assert!(candidates.len() >= 2, "Should select at least 2 ships");
    assert!(candidates.len() <= 8, "Should not select more than 8 ships");

    // Check that the strongest ship is included
    let has_strongest = candidates
        .iter()
        .any(|c| c.ship.spec.display_name == "Strong Ship");
    assert!(has_strongest, "Strongest ship should be selected");

    // Check that triangle counter is included (battleship beats explorer)
    let has_triangle = candidates
        .iter()
        .any(|c| c.ship.spec.display_name == "Triangle Counter");
    assert!(has_triangle, "Triangle counter should be selected");

    println!("\nAll assertions passed!");
}
