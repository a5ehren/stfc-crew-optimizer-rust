use std::{cmp::Ordering, thread};

use serde::{Deserialize, Serialize};

use crate::core::player_profile::{OwnedOfficer, OwnedShip, PlayerProfile};
use crate::core::static_catalog::{StaticCatalog, TargetSpec};

const MAX_OFFICER_CANDIDATES: usize = 24;
const RESULT_LIMIT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Objective {
    StandardLoot,
    StandardLootPerKill,
    ChestLoot,
    FactionReputation,
    KillsPerHull,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationRequest {
    pub target_id: String,
    pub objective: Objective,
}

impl OptimizationRequest {
    pub fn new(target_id: impl Into<String>, objective: Objective) -> Self {
        Self {
            target_id: target_id.into(),
            objective,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationReport {
    pub request: OptimizationRequest,
    pub target: Option<TargetSpec>,
    pub results: Vec<OptimizationResult>,
    pub warnings: Vec<String>,
    pub missing_inputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub ship: OwnedShip,
    pub crew: CrewSet,
    pub score: f64,
    pub score_label: String,
    pub projection: CombatProjection,
    pub explanation: Vec<String>,
    pub confidence: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrewSet {
    pub captain: OwnedOfficer,
    pub officers: Vec<OwnedOfficer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CombatProjection {
    pub offense: f64,
    pub defense: f64,
    pub hull_capacity: f64,
    pub hull_spent_per_kill: f64,
    pub kills_per_hull: f64,
    pub reward_per_kill: f64,
    pub survival_margin: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CandidateIndices {
    ship_index: usize,
    captain_index: usize,
    first_officer_index: usize,
    second_officer_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ScoredCandidate {
    indices: CandidateIndices,
    score: f64,
    projection: CombatProjection,
    bonuses: CrewBonuses,
}

pub fn optimize(
    catalog: &StaticCatalog,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    let mut warnings = Vec::new();
    let mut missing_inputs = profile.missing_inputs.clone();
    let Some(target) = catalog.target_by_id(&request.target_id).cloned() else {
        missing_inputs.push(format!(
            "target {} is missing from static catalog",
            request.target_id
        ));
        return OptimizationReport {
            request,
            target: None,
            results: Vec::new(),
            warnings,
            missing_inputs,
        };
    };

    let ship_pool = select_ship_pool(profile, &target, &mut warnings);
    if ship_pool.is_empty() {
        missing_inputs.push("no eligible owned ships are available for this target".to_string());
    }
    if profile.owned_officers.len() < 3 {
        missing_inputs
            .push("at least three owned officers are required for crew optimization".to_string());
    }

    let officer_pool = select_officer_pool(&profile.owned_officers, request.objective);
    if profile.owned_officers.len() > officer_pool.len() {
        warnings.push(format!(
            "evaluating top {} of {} owned officers for the placeholder optimizer",
            officer_pool.len(),
            profile.owned_officers.len()
        ));
    }

    let results = score_candidates_parallel(&target, &request, &ship_pool, &officer_pool);

    OptimizationReport {
        request,
        target: Some(target),
        results,
        warnings,
        missing_inputs,
    }
}

fn select_ship_pool(
    profile: &PlayerProfile,
    target: &TargetSpec,
    warnings: &mut Vec<String>,
) -> Vec<OwnedShip> {
    if let Some(counter_id) = target.specialty_ship_id.as_deref() {
        let counter_ships = profile
            .owned_ships
            .iter()
            .filter(|ship| ship.spec.id == counter_id)
            .cloned()
            .collect::<Vec<_>>();
        if !counter_ships.is_empty() {
            return counter_ships;
        }
        warnings.push(format!(
            "specialty counter {counter_id} is not owned; evaluating all eligible ships"
        ));
    }

    let specialty_ships = profile
        .owned_ships
        .iter()
        .filter(|ship| {
            ship.spec
                .specialty_target_ids
                .iter()
                .any(|target_id| target_id == &target.id)
        })
        .cloned()
        .collect::<Vec<_>>();
    if !specialty_ships.is_empty() {
        return specialty_ships;
    }

    profile.owned_ships.clone()
}

fn select_officer_pool(officers: &[OwnedOfficer], objective: Objective) -> Vec<OwnedOfficer> {
    let mut ranked = officers.to_vec();
    ranked.sort_by(|a, b| {
        officer_priority(b, objective)
            .total_cmp(&officer_priority(a, objective))
            .then_with(|| a.spec.display_name.cmp(&b.spec.display_name))
            .then_with(|| a.officer_id.cmp(&b.officer_id))
    });
    ranked.truncate(MAX_OFFICER_CANDIDATES);
    ranked
}

fn officer_priority(officer: &OwnedOfficer, objective: Objective) -> f64 {
    let bonuses = &officer.spec;
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill | Objective::ChestLoot => {
            bonuses.loot_bonus * 8.0 + bonuses.attack_bonus * 2.0 + bonuses.defense_bonus
        }
        Objective::FactionReputation => {
            bonuses.rep_bonus * 8.0 + bonuses.attack_bonus * 2.0 + bonuses.defense_bonus
        }
        Objective::KillsPerHull => bonuses.defense_bonus * 2.0 + bonuses.attack_bonus,
    }
}

fn score_candidates_parallel(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    officers: &[OwnedOfficer],
) -> Vec<OptimizationResult> {
    let work_count = ships.len().saturating_mul(officers.len());
    if work_count == 0 {
        return Vec::new();
    }

    let worker_count = thread::available_parallelism()
        .map(|parallelism| parallelism.get())
        .unwrap_or(1)
        .min(work_count);

    if worker_count == 1 {
        return score_candidate_worker(target, request, ships, officers, 0, 1, work_count);
    }

    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for worker_index in 0..worker_count {
            handles.push(scope.spawn(move || {
                score_candidate_worker(
                    target,
                    request,
                    ships,
                    officers,
                    worker_index,
                    worker_count,
                    work_count,
                )
            }));
        }

        let mut results = Vec::new();
        for handle in handles {
            for result in handle.join().expect("optimizer worker panicked") {
                push_top_result(&mut results, result);
            }
        }
        results.sort_by(result_order);
        results
    })
}

fn score_candidate_worker(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    officers: &[OwnedOfficer],
    worker_index: usize,
    worker_count: usize,
    work_count: usize,
) -> Vec<OptimizationResult> {
    let mut local_candidates = Vec::new();
    let mut work_index = worker_index;
    while work_index < work_count {
        let ship_index = work_index / officers.len();
        let captain_index = work_index % officers.len();
        score_captain_crews(
            target,
            request,
            ships,
            ship_index,
            captain_index,
            officers,
            &mut local_candidates,
        );
        work_index += worker_count;
    }

    local_candidates
        .into_iter()
        .map(|candidate| materialize_result(candidate, ships, officers, request.objective))
        .collect()
}

fn score_captain_crews(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    ship_index: usize,
    captain_index: usize,
    officers: &[OwnedOfficer],
    results: &mut Vec<ScoredCandidate>,
) {
    for first_index in 0..officers.len() {
        if first_index == captain_index {
            continue;
        }
        for second_index in (first_index + 1)..officers.len() {
            if second_index == captain_index {
                continue;
            }
            let indices = CandidateIndices {
                ship_index,
                captain_index,
                first_officer_index: first_index,
                second_officer_index: second_index,
            };
            push_top_candidate(
                results,
                score_candidate(target, request, &ships[ship_index], officers, indices),
                ships,
                officers,
            );
        }
    }
}

fn push_top_candidate(
    results: &mut Vec<ScoredCandidate>,
    result: ScoredCandidate,
    ships: &[OwnedShip],
    officers: &[OwnedOfficer],
) {
    results.push(result);
    results.sort_by(|a, b| candidate_order(a, b, ships, officers));
    results.truncate(RESULT_LIMIT);
}

fn push_top_result(results: &mut Vec<OptimizationResult>, result: OptimizationResult) {
    results.push(result);
    results.sort_by(result_order);
    results.truncate(RESULT_LIMIT);
}

fn result_order(a: &OptimizationResult, b: &OptimizationResult) -> Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| a.ship.spec.display_name.cmp(&b.ship.spec.display_name))
        .then_with(|| {
            a.crew
                .captain
                .spec
                .display_name
                .cmp(&b.crew.captain.spec.display_name)
        })
        .then_with(|| crew_side_order(&a.crew, &b.crew))
}

fn candidate_order(
    a: &ScoredCandidate,
    b: &ScoredCandidate,
    ships: &[OwnedShip],
    officers: &[OwnedOfficer],
) -> Ordering {
    b.score
        .total_cmp(&a.score)
        .then_with(|| {
            ships[a.indices.ship_index]
                .spec
                .display_name
                .cmp(&ships[b.indices.ship_index].spec.display_name)
        })
        .then_with(|| {
            officers[a.indices.captain_index]
                .spec
                .display_name
                .cmp(&officers[b.indices.captain_index].spec.display_name)
        })
        .then_with(|| candidate_side_order(a, b, officers))
}

fn candidate_side_order(
    a: &ScoredCandidate,
    b: &ScoredCandidate,
    officers: &[OwnedOfficer],
) -> Ordering {
    officers[a.indices.first_officer_index]
        .spec
        .display_name
        .cmp(&officers[b.indices.first_officer_index].spec.display_name)
        .then_with(|| {
            officers[a.indices.second_officer_index]
                .spec
                .display_name
                .cmp(&officers[b.indices.second_officer_index].spec.display_name)
        })
}

fn score_candidate(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ship: &OwnedShip,
    officers: &[OwnedOfficer],
    indices: CandidateIndices,
) -> ScoredCandidate {
    let bonuses = crew_bonuses(
        &officers[indices.captain_index],
        &officers[indices.first_officer_index],
        &officers[indices.second_officer_index],
    );
    let level_scale = 1.0 + f64::from(ship.level) * 0.01 + f64::from(ship.tier) * 0.05;
    let offense = ship.spec.attack * level_scale * (1.0 + bonuses.attack);
    let defense = ship.spec.defense * level_scale * (1.0 + bonuses.defense);
    let hull_capacity = ship.spec.hull * (1.0 + f64::from(ship.tier) * 0.08);
    let effective_damage = (offense - target.defense * 0.18).max(1.0);
    let rounds_to_kill = (target.hull / effective_damage).ceil().max(1.0);
    let incoming_per_round = target.attack / (1.0 + defense / target.defense.max(1.0));
    let hull_spent_per_kill = (incoming_per_round * rounds_to_kill).max(1.0);
    let kills_per_hull = hull_capacity / hull_spent_per_kill;
    let survival_margin = hull_capacity - hull_spent_per_kill;
    let reward_per_kill = reward_for_objective(target, request.objective, &bonuses);
    let score = match request.objective {
        Objective::KillsPerHull => kills_per_hull,
        Objective::StandardLootPerKill => reward_per_kill,
        _ => reward_per_kill / hull_spent_per_kill,
    };

    ScoredCandidate {
        indices,
        score,
        projection: CombatProjection {
            offense,
            defense,
            hull_capacity,
            hull_spent_per_kill,
            kills_per_hull,
            reward_per_kill,
            survival_margin,
        },
        bonuses,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct CrewBonuses {
    attack: f64,
    defense: f64,
    loot: f64,
    rep: f64,
}

fn crew_bonuses(
    captain: &OwnedOfficer,
    first_officer: &OwnedOfficer,
    second_officer: &OwnedOfficer,
) -> CrewBonuses {
    let mut bonuses = CrewBonuses::default();
    add_officer_bonus(&mut bonuses, captain, 2.0);
    add_officer_bonus(&mut bonuses, first_officer, 1.0);
    add_officer_bonus(&mut bonuses, second_officer, 1.0);
    bonuses
}

fn add_officer_bonus(bonuses: &mut CrewBonuses, officer: &OwnedOfficer, weight: f64) {
    bonuses.attack += officer.spec.attack_bonus * weight;
    bonuses.defense += officer.spec.defense_bonus * weight;
    bonuses.loot += officer.spec.loot_bonus * weight;
    bonuses.rep += officer.spec.rep_bonus * weight;
}

fn reward_for_objective(target: &TargetSpec, objective: Objective, bonuses: &CrewBonuses) -> f64 {
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill => {
            target.standard_loot * (1.0 + bonuses.loot)
        }
        Objective::ChestLoot => target.chest_loot * (1.0 + bonuses.loot),
        Objective::FactionReputation => target.faction_reputation * (1.0 + bonuses.rep),
        Objective::KillsPerHull => 1.0,
    }
}

fn score_label(objective: Objective) -> &'static str {
    match objective {
        Objective::StandardLoot => "standard loot per hull",
        Objective::StandardLootPerKill => "standard loot per kill",
        Objective::ChestLoot => "chest loot per hull",
        Objective::FactionReputation => "faction reputation per hull",
        Objective::KillsPerHull => "kills per hull",
    }
}

fn materialize_result(
    candidate: ScoredCandidate,
    ships: &[OwnedShip],
    officers: &[OwnedOfficer],
    objective: Objective,
) -> OptimizationResult {
    let captain = officers[candidate.indices.captain_index].clone();
    let first_officer = officers[candidate.indices.first_officer_index].clone();
    let second_officer = officers[candidate.indices.second_officer_index].clone();

    OptimizationResult {
        ship: ships[candidate.indices.ship_index].clone(),
        crew: CrewSet {
            captain,
            officers: vec![first_officer, second_officer],
        },
        score: candidate.score,
        score_label: score_label(objective).to_string(),
        projection: candidate.projection,
        explanation: vec![
            format!(
                "offense multiplier +{:.0}%",
                candidate.bonuses.attack * 100.0
            ),
            format!(
                "defense multiplier +{:.0}%",
                candidate.bonuses.defense * 100.0
            ),
            format!(
                "projected hull spent per kill {:.0}",
                candidate.projection.hull_spent_per_kill
            ),
        ],
        confidence: "best effort: deterministic model placeholder pending fixture parity"
            .to_string(),
    }
}

fn crew_side_order(a: &CrewSet, b: &CrewSet) -> Ordering {
    a.officers
        .iter()
        .map(|officer| officer.spec.display_name.as_str())
        .cmp(
            b.officers
                .iter()
                .map(|officer| officer.spec.display_name.as_str()),
        )
}
