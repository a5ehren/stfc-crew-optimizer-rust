use std::collections::BTreeSet;

use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{
    OptimizationReport, OptimizationRequest, SearchedShipAudit, SearchedShipReason,
};
use crate::core::player_profile::{OwnedShip, PlayerProfile};
use crate::core::projection_input::ProjectionSources;
use crate::core::static_catalog::{StaticCatalog, TargetSpec};

#[derive(Debug, Clone, PartialEq)]
pub struct ExactShipCandidate {
    pub ship: OwnedShip,
    pub reason: SearchedShipReason,
}

pub fn optimize_exact_with_combat(
    _catalog: &StaticCatalog,
    _combat_catalog: &CombatStaticCatalog,
    _projection_sources: &ProjectionSources,
    _base_modifiers: ModifierTotals,
    _profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    OptimizationReport {
        request,
        target: None,
        results: Vec::new(),
        warnings: Vec::new(),
        missing_inputs: vec!["exact optimizer skeleton is not wired yet".to_string()],
        audit: None,
    }
}

pub fn select_exact_ship_candidates(
    profile: &PlayerProfile,
    target: &TargetSpec,
) -> Vec<ExactShipCandidate> {
    let hard_counter_ids = hard_counter_ship_ids(target);
    if !hard_counter_ids.is_empty() {
        let hard_counter_set = hard_counter_ids
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut owned_counters = profile
            .owned_ships
            .iter()
            .filter(|ship| hard_counter_set.contains(ship.spec.id.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        owned_counters.sort_by(ship_identity_order);
        if let Some(ship) = owned_counters.into_iter().next() {
            return vec![ExactShipCandidate {
                ship,
                reason: SearchedShipReason::HardCounter,
            }];
        }
    }

    let mut candidates = Vec::new();
    if let Some(ship) = strongest_ship(profile.owned_ships.iter()) {
        candidates.push(ExactShipCandidate {
            ship,
            reason: SearchedShipReason::StrongestOverall,
        });
    }

    if let Some(ship) = strongest_ship(
        profile
            .owned_ships
            .iter()
            .filter(|ship| wins_triangle(&ship.spec.hull_type, &target.hull_type)),
    ) {
        if !candidates
            .iter()
            .any(|candidate| candidate.ship.ship_id == ship.ship_id)
        {
            candidates.push(ExactShipCandidate {
                ship,
                reason: SearchedShipReason::TriangleCounter,
            });
        }
    }

    candidates
}

pub fn searched_ship_audit(candidate: &ExactShipCandidate) -> SearchedShipAudit {
    SearchedShipAudit {
        ship_id: candidate.ship.ship_id.clone(),
        display_name: candidate.ship.spec.display_name.clone(),
        reason: candidate.reason,
    }
}

fn hard_counter_ship_ids(target: &TargetSpec) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for ship_id in target
        .specialty_ship_ids
        .iter()
        .chain(target.specialty_ship_id.iter())
    {
        if seen.insert(ship_id.as_str()) {
            ids.push(ship_id.clone());
        }
    }
    ids
}

fn strongest_ship<'a>(ships: impl Iterator<Item = &'a OwnedShip>) -> Option<OwnedShip> {
    ships.cloned().max_by(|left, right| {
        ship_strength(left)
            .total_cmp(&ship_strength(right))
            .then_with(|| right.spec.display_name.cmp(&left.spec.display_name))
            .then_with(|| right.ship_id.cmp(&left.ship_id))
    })
}

fn ship_strength(ship: &OwnedShip) -> f64 {
    let level_scale = 1.0 + f64::from(ship.level) * 0.01 + f64::from(ship.tier) * 0.05;
    (ship.spec.attack + ship.spec.defense + ship.spec.hull) * level_scale
}

fn ship_identity_order(left: &OwnedShip, right: &OwnedShip) -> std::cmp::Ordering {
    left.spec
        .display_name
        .cmp(&right.spec.display_name)
        .then_with(|| left.ship_id.cmp(&right.ship_id))
}

fn wins_triangle(ship_hull_type: &str, target_hull_type: &str) -> bool {
    matches!(
        (
            ship_hull_type.to_ascii_lowercase().as_str(),
            target_hull_type.to_ascii_lowercase().as_str()
        ),
        ("battleship", "explorer") | ("explorer", "interceptor") | ("interceptor", "battleship")
    )
}
