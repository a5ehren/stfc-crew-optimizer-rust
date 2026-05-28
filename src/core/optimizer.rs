use std::thread;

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatProjection {
    pub offense: f64,
    pub defense: f64,
    pub hull_capacity: f64,
    pub hull_spent_per_kill: f64,
    pub kills_per_hull: f64,
    pub reward_per_kill: f64,
    pub survival_margin: f64,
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

    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for worker_index in 0..worker_count {
            handles.push(scope.spawn(move || {
                let mut local_results = Vec::new();
                let mut work_index = worker_index;
                while work_index < work_count {
                    let ship_index = work_index / officers.len();
                    let captain_index = work_index % officers.len();
                    score_captain_crews(
                        target,
                        request,
                        &ships[ship_index],
                        officers,
                        captain_index,
                        &mut local_results,
                    );
                    work_index += worker_count;
                }
                local_results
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

fn score_captain_crews(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ship: &OwnedShip,
    officers: &[OwnedOfficer],
    captain_index: usize,
    results: &mut Vec<OptimizationResult>,
) {
    for first_index in 0..officers.len() {
        if first_index == captain_index {
            continue;
        }
        for second_index in (first_index + 1)..officers.len() {
            if second_index == captain_index {
                continue;
            }
            let crew = CrewSet {
                captain: officers[captain_index].clone(),
                officers: vec![
                    officers[first_index].clone(),
                    officers[second_index].clone(),
                ],
            };
            push_top_result(results, score_candidate(target, request, ship, crew));
        }
    }
}

fn push_top_result(results: &mut Vec<OptimizationResult>, result: OptimizationResult) {
    results.push(result);
    results.sort_by(result_order);
    results.truncate(RESULT_LIMIT);
}

fn result_order(a: &OptimizationResult, b: &OptimizationResult) -> std::cmp::Ordering {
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
        .then_with(|| crew_side_key(&a.crew).cmp(&crew_side_key(&b.crew)))
}

fn score_candidate(
    target: &TargetSpec,
    request: &OptimizationRequest,
    ship: &OwnedShip,
    crew: CrewSet,
) -> OptimizationResult {
    let bonuses = crew_bonuses(&crew);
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

    OptimizationResult {
        ship: ship.clone(),
        crew,
        score,
        score_label: score_label(request.objective).to_string(),
        projection: CombatProjection {
            offense,
            defense,
            hull_capacity,
            hull_spent_per_kill,
            kills_per_hull,
            reward_per_kill,
            survival_margin,
        },
        explanation: vec![
            format!("offense multiplier +{:.0}%", bonuses.attack * 100.0),
            format!("defense multiplier +{:.0}%", bonuses.defense * 100.0),
            format!("projected hull spent per kill {:.0}", hull_spent_per_kill),
        ],
        confidence: "best effort: deterministic model placeholder pending fixture parity"
            .to_string(),
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CrewBonuses {
    attack: f64,
    defense: f64,
    loot: f64,
    rep: f64,
}

fn crew_bonuses(crew: &CrewSet) -> CrewBonuses {
    let mut bonuses = CrewBonuses::default();
    add_officer_bonus(&mut bonuses, &crew.captain, 2.0);
    for officer in &crew.officers {
        add_officer_bonus(&mut bonuses, officer, 1.0);
    }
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

fn crew_side_key(crew: &CrewSet) -> String {
    crew.officers
        .iter()
        .map(|officer| officer.spec.display_name.as_str())
        .collect::<Vec<_>>()
        .join("|")
}
