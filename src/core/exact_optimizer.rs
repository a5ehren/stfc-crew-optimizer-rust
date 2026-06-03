use std::{cmp::Ordering, collections::BTreeSet};

use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::crew_effects::{
    evaluate_crew_effects, CrewEffectState, CrewMemberEffectInput, EffectSupportError, OfficerRole,
};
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

#[derive(Debug, Clone, Copy)]
pub struct BelowDeckSearchInput<'a> {
    pub combat_catalog: &'a CombatStaticCatalog,
    pub objective: Objective,
    pub ship: &'a OwnedShip,
    pub captain: &'a OwnedOfficer,
    pub first_bridge: &'a OwnedOfficer,
    pub second_bridge: &'a OwnedOfficer,
    pub below_deck_pool: &'a [OwnedOfficer],
    pub slots: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BelowDeckSearchResult {
    pub officers: Vec<OwnedOfficer>,
    pub score: f64,
    pub branches_evaluated: usize,
    pub branches_pruned: usize,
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

pub fn solve_exact_below_deck(
    input: BelowDeckSearchInput<'_>,
) -> Result<BelowDeckSearchResult, EffectSupportError> {
    let _ = input.ship;

    let bridge_ids = BTreeSet::from([
        input.captain.officer_id.as_str(),
        input.first_bridge.officer_id.as_str(),
        input.second_bridge.officer_id.as_str(),
    ]);
    let mut candidates = input
        .below_deck_pool
        .iter()
        .filter(|officer| !bridge_ids.contains(officer.officer_id.as_str()))
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| officer_identity_order(left, right));

    let slots = input.slots.min(candidates.len());
    let mut search = BelowDeckSearchState::new(input);
    enumerate_below_deck_combinations(&candidates, slots, 0, &mut Vec::new(), &mut search)?;

    let mut officers = search.best_officers.unwrap_or_default();
    officers.sort_by(officer_identity_order);

    Ok(BelowDeckSearchResult {
        officers,
        score: search.best_score.unwrap_or(0.0),
        branches_evaluated: search.branches_evaluated,
        branches_pruned: 0,
    })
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

fn effect_bound_score(objective: Objective, effects: &CrewEffectState) -> f64 {
    let combat_score = effects.modifiers.all_damage
        + effects.modifiers.isolytic_damage
        + effects.modifiers.hull_hp
        + effects.modifiers.shield_hp
        + effects.modifiers.all_defense
        + effects.modifiers.all_piercing;
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill => {
            combat_score + effects.reward.standard_loot
        }
        Objective::ChestLoot => combat_score + effects.reward.chest_loot,
        Objective::FactionReputation => combat_score + effects.reward.faction_reputation,
        Objective::KillsPerHull => combat_score,
    }
}

struct BelowDeckSearchState<'a> {
    input: BelowDeckSearchInput<'a>,
    best_officers: Option<Vec<OwnedOfficer>>,
    best_score: Option<f64>,
    branches_evaluated: usize,
}

impl<'a> BelowDeckSearchState<'a> {
    fn new(input: BelowDeckSearchInput<'a>) -> Self {
        Self {
            input,
            best_officers: None,
            best_score: None,
            branches_evaluated: 0,
        }
    }

    fn evaluate(&mut self, selected: &[&OwnedOfficer]) -> Result<(), EffectSupportError> {
        let mut members = vec![
            CrewMemberEffectInput::new(self.input.captain, OfficerRole::Captain),
            CrewMemberEffectInput::new(self.input.first_bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(self.input.second_bridge, OfficerRole::Bridge),
        ];
        members.extend(
            selected
                .iter()
                .map(|officer| CrewMemberEffectInput::new(officer, OfficerRole::BelowDeck)),
        );

        let effects =
            evaluate_crew_effects(self.input.combat_catalog, self.input.objective, &members)?;
        let score = effect_bound_score(self.input.objective, &effects);
        let officers = selected
            .iter()
            .map(|officer| (*officer).clone())
            .collect::<Vec<_>>();

        self.branches_evaluated += 1;
        if self.best_score.is_none_or(|best_score| score > best_score)
            || (self.best_score == Some(score)
                && self.best_officers.as_ref().is_none_or(|best_officers| {
                    officer_list_order(&officers, best_officers).is_lt()
                }))
        {
            self.best_score = Some(score);
            self.best_officers = Some(officers);
        }

        Ok(())
    }
}

fn enumerate_below_deck_combinations<'a>(
    candidates: &[&'a OwnedOfficer],
    slots: usize,
    start: usize,
    selected: &mut Vec<&'a OwnedOfficer>,
    search: &mut BelowDeckSearchState<'_>,
) -> Result<(), EffectSupportError> {
    if selected.len() == slots {
        return search.evaluate(selected);
    }

    let remaining_slots = slots - selected.len();
    let last_start = candidates.len().saturating_sub(remaining_slots);
    for index in start..=last_start {
        selected.push(candidates[index]);
        enumerate_below_deck_combinations(candidates, slots, index + 1, selected, search)?;
        selected.pop();
    }

    Ok(())
}

fn officer_list_order(left: &[OwnedOfficer], right: &[OwnedOfficer]) -> Ordering {
    left.iter()
        .zip(right)
        .map(|(left, right)| officer_identity_order(left, right))
        .find(|order| !order.is_eq())
        .unwrap_or_else(|| left.len().cmp(&right.len()))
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
