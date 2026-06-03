use stfc_crew_optimizer_rust::core::optimizer::{
    ExactnessStatus, OptimizationAudit, ProjectionCacheAudit,
};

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
