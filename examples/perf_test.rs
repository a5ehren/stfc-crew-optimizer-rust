use serde_json::json;
use std::time::Instant;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::exact_optimizer::optimize_exact_with_combat;
use stfc_crew_optimizer_rust::core::optimizer::{Objective, OptimizationRequest};
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

fn main() {
    // Use the embedded catalogs
    let static_catalog = StaticCatalog::embedded().expect("embedded catalog");
    let combat_catalog = CombatStaticCatalog::embedded().expect("embedded combat catalog");

    // Use real ship hull IDs from the catalog
    let ship_hull_ids = vec![
        "910099595",  // ADMONITION - battleship
        "1492898704", // AMALGAM - survey
        "1439253182", // APHELION - survey
        "3459465041", // AUGUR - battleship
        "3694387091", // B'CHOR - survey
        "2441576367", // B'REL - explorer
        "1823660918", // BORG CUBE - battleship
        "2251018025", // BORG SPHERE - battleship
    ];

    // Use real officer IDs from the catalog
    let officer_ids = vec![
        "3718842126",
        "229898163",
        "743931698",
        "1127234629",
        "2100903263",
        "3423547423",
        "3458822900",
        "1511887954",
        "339936167",
        "282462507",
        "1835829612",
        "3769449499",
        "2475235160",
        "38768657",
        "1577339063",
        "566062509",
        "1437818828",
        "2518604778",
        "725106789",
        "2178926216",
        "177664289",
        "1150511104",
        "1247530723",
        "3261907549",
        "2704762692",
    ];

    let mut snapshot = RawSnapshot::default();

    // Add multiple ships
    for (i, hull_id) in ship_hull_ids.iter().enumerate() {
        snapshot.by_type.entry("ship".to_string()).or_default().insert(
            format!("player-ship-{}", i),
            json!({
                "type": "ship",
                "psid": format!("player-ship-{}", i),
                "hull_id": hull_id,
                "tier": 1 + (i % 8),
                "level": 40 + (i % 10),
                "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
            }),
        );
    }

    // Add many officers using real IDs
    for (i, oid) in officer_ids.iter().enumerate() {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(
                oid.to_string(),
                json!({"type":"officer","oid":oid,"rank":1 + (i % 5),"level":1}),
            );
    }

    let profile = PlayerProfile::from_snapshot(&snapshot, &static_catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    println!("Owned ships: {}", profile.owned_ships.len());
    println!("Owned officers: {}", profile.owned_officers.len());
    println!(
        "Combat ready ships: {}",
        projection_sources.player_ships.len()
    );

    // Find a target to optimize against
    let target = static_catalog
        .targets
        .iter()
        .find(|t| t.hull_type == "explorer" && t.level >= 40 && t.level <= 50)
        .expect("found target");

    println!(
        "Target: {} (level {}, hull_type: {})",
        target.display_name, target.level, target.hull_type
    );

    let request = OptimizationRequest::new(target.id.clone(), Objective::StandardLoot);

    // Warm up
    let _ = optimize_exact_with_combat(
        &static_catalog,
        &combat_catalog,
        &projection_sources,
        &snapshot,
        &profile,
        request.clone(),
    );

    // Profile
    let iterations = 10;
    let mut total_ms = 0u128;
    let mut max_ms = 0u128;
    let mut min_ms = u128::MAX;

    for i in 0..iterations {
        let start = Instant::now();
        let report = optimize_exact_with_combat(
            &static_catalog,
            &combat_catalog,
            &projection_sources,
            &snapshot,
            &profile,
            request.clone(),
        );
        let elapsed = start.elapsed().as_millis();
        total_ms += elapsed;
        max_ms = max_ms.max(elapsed);
        min_ms = min_ms.min(elapsed);

        let audit = report.audit.as_ref().expect("audit");
        println!("Iteration {}: {}ms, ships={}, captains={}, bridge={}, below={}, combos={}, branches={}, pruned={}, exactness={:?}, advisory={}",
            i, elapsed,
            audit.searched_ships.len(),
            audit.eligible_captains,
            audit.eligible_bridge_officers,
            audit.eligible_below_deck_officers,
            audit.bridge_combinations_evaluated,
            audit.below_deck_branches_evaluated,
            audit.below_deck_branches_pruned,
            audit.exactness_status,
            audit.advisory_threshold_crossed);
    }

    println!("\n=== Summary ({} iterations) ===", iterations);
    println!("Avg: {}ms", total_ms / iterations);
    println!("Min: {}ms", min_ms);
    println!("Max: {}ms", max_ms);
}
