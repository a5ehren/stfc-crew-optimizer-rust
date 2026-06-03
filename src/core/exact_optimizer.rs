use std::{cmp::Ordering, collections::BTreeSet};

use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{
    Objective, OptimizationReport, OptimizationRequest, SearchedShipAudit, SearchedShipReason,
};
use crate::core::player_profile::{OwnedOfficer, OwnedShip, PlayerProfile};
use crate::core::projection_input::ProjectionSources;
use crate::core::static_catalog::{StaticCatalog, TargetSpec};

#[derive(Debug, Clone, PartialEq)]
pub struct ExactShipCandidate {
    pub ship: OwnedShip,
    pub reason: SearchedShipReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExactRolePools {
    pub captains: Vec<OwnedOfficer>,
    pub bridge: Vec<OwnedOfficer>,
    pub below_deck: Vec<OwnedOfficer>,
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

pub fn exact_role_pools(officers: &[OwnedOfficer], _objective: Objective) -> ExactRolePools {
    let captain_metadata_available = officers.iter().any(has_captain_slot_metadata);
    let bridge_metadata_available = officers.iter().any(has_bridge_slot_metadata);
    let below_deck_metadata_available = officers.iter().any(has_below_deck_slot_metadata);

    let mut captains = officers
        .iter()
        .filter(|officer| !captain_metadata_available || captain_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut bridge = officers
        .iter()
        .filter(|officer| !bridge_metadata_available || bridge_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut below_deck = officers
        .iter()
        .filter(|officer| !below_deck_metadata_available || below_deck_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();

    captains.sort_by(officer_identity_order);
    bridge.sort_by(officer_identity_order);
    below_deck.sort_by(officer_identity_order);

    ExactRolePools {
        captains,
        bridge,
        below_deck,
    }
}

pub fn bridge_combination_count(pools: &ExactRolePools) -> usize {
    pools
        .captains
        .iter()
        .map(|captain| {
            let available_bridge = pools
                .bridge
                .iter()
                .filter(|officer| officer.officer_id != captain.officer_id)
                .count();
            available_bridge.saturating_mul(available_bridge.saturating_sub(1)) / 2
        })
        .sum()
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

fn officer_identity_order(left: &OwnedOfficer, right: &OwnedOfficer) -> Ordering {
    left.display_name
        .cmp(&right.display_name)
        .then_with(|| left.officer_id.cmp(&right.officer_id))
}

fn has_captain_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.captain_ability_id.is_some()
        || officer.spec.captain_ability_pvp_only
        || officer.spec.captain_ability_non_combat_only
}

fn has_bridge_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.officer_ability_id.is_some()
        || officer.spec.officer_ability_pvp_only
        || officer.spec.officer_ability_non_combat_only
}

fn has_below_deck_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.below_deck_ability_id.is_some()
        || officer.spec.below_deck_ability_pvp_only
        || officer.spec.below_deck_ability_non_combat_only
}

fn captain_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.captain_ability_id.is_some()
        && !officer.spec.captain_ability_pvp_only
        && !officer.spec.captain_ability_non_combat_only
}

fn bridge_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.officer_ability_id.is_some()
        && !officer.spec.officer_ability_pvp_only
        && !officer.spec.officer_ability_non_combat_only
}

fn below_deck_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.below_deck_ability_id.is_some()
        && !officer.spec.below_deck_ability_pvp_only
        && !officer.spec.below_deck_ability_non_combat_only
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
