use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    thread,
};

use serde::{Deserialize, Serialize};

use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::{CombatStaticCatalog, CombatStaticShip};
use crate::core::exact_optimizer::optimize_exact_with_combat;
use crate::core::player_profile::{OwnedOfficer, OwnedShip, PlayerProfile};
use crate::core::projection::{
    project_single_target_with_context, ProjectionBattleClass, ProjectionContext,
    ProjectionRequest, ProjectionSide,
};
use crate::core::projection_input::{PlayerShipProfile, ProjectionSources};
use crate::core::static_catalog::{StaticCatalog, TargetSpec};

const MAX_OFFICER_CANDIDATES: usize = 24;
const MAX_BELOW_DECK_CANDIDATES: usize = 96;
const MAX_COMBAT_SHIP_CANDIDATES: usize = 8;
const MAX_COMBAT_PROJECTION_ROUNDS: u32 = 100;
const DEFAULT_BELOW_DECK_SLOTS: usize = 4;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<OptimizationAudit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExactnessStatus {
    Exact,
    ExactWithLooseBounds,
    UnavailableMissingInputs,
    UnavailableUnsupportedEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchedShipReason {
    HardCounter,
    StrongestOverall,
    TriangleCounter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchedShipAudit {
    pub ship_id: String,
    pub display_name: String,
    pub reason: SearchedShipReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionCacheAudit {
    pub hits: usize,
    pub misses: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationAudit {
    pub exactness_status: ExactnessStatus,
    pub searched_ships: Vec<SearchedShipAudit>,
    pub eligible_captains: usize,
    pub eligible_bridge_officers: usize,
    pub eligible_below_deck_officers: usize,
    pub bridge_combinations_evaluated: usize,
    pub below_deck_branches_evaluated: usize,
    pub below_deck_branches_pruned: usize,
    pub projection_cache: ProjectionCacheAudit,
    pub elapsed_ms: u128,
    pub advisory_threshold_crossed: bool,
    pub notes: Vec<String>,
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
    #[serde(default)]
    pub below_deck: Vec<OwnedOfficer>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct CandidateIndices {
    ship_index: usize,
    captain_index: usize,
    first_officer_index: usize,
    second_officer_index: usize,
    below_deck_indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct ScoredCandidate {
    indices: CandidateIndices,
    score: f64,
    projection: CombatProjection,
    projection_source: ProjectionSource,
    bonuses: CrewBonuses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectionSource {
    Placeholder,
    Combat,
}

#[derive(Debug, Clone, PartialEq)]
enum ShipProjectionEstimate {
    Placeholder,
    Combat {
        player_profile: Box<PlayerShipProfile>,
        baseline_projection: CombatProjection,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct PreparedCombatContext {
    target_ship: CombatStaticShip,
    modifier_totals: ModifierTotals,
    battle_class: ProjectionBattleClass,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ProjectionCacheKey {
    ship_index: usize,
    modifiers: [u64; 36],
}

#[derive(Debug, Clone, PartialEq)]
struct OfficerPools {
    captains: Vec<OwnedOfficer>,
    captain_eligible_count: usize,
    bridge: Vec<OwnedOfficer>,
    bridge_eligible_count: usize,
}

struct CombatOptimizationContext<'a> {
    combat_catalog: &'a CombatStaticCatalog,
    projection_sources: &'a ProjectionSources,
    modifier_totals: ModifierTotals,
}

pub fn optimize(
    catalog: &StaticCatalog,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    optimize_inner(catalog, profile, request, None)
}

pub fn optimize_with_combat(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    projection_sources: &ProjectionSources,
    snapshot: &crate::core::raw_snapshot::RawSnapshot,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    optimize_exact_with_combat(
        catalog,
        combat_catalog,
        projection_sources,
        snapshot,
        profile,
        request,
    )
}

fn optimize_inner(
    catalog: &StaticCatalog,
    profile: &PlayerProfile,
    request: OptimizationRequest,
    combat_context: Option<CombatOptimizationContext<'_>>,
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
            audit: None,
        };
    };

    let mut ship_pool = select_ship_pool(profile, &target, &mut warnings);
    if ship_pool.is_empty() {
        missing_inputs.push("no eligible owned ships are available for this target".to_string());
    }
    let mut prepared_combat_context = None;
    let ship_estimates = match combat_context {
        Some(context) => {
            match combat_ship_estimates(
                &target,
                &ship_pool,
                request.objective,
                context,
                &mut warnings,
                &mut missing_inputs,
            ) {
                Some((projected_ship_pool, projected_estimates, projected_context)) => {
                    ship_pool = projected_ship_pool;
                    prepared_combat_context = projected_context;
                    if ship_pool.is_empty() {
                        missing_inputs.push(
                            "no eligible owned ships have combat projection inputs for this target"
                                .to_string(),
                        );
                    }
                    projected_estimates
                }
                None => {
                    warnings.push(
                        "combat projection is unavailable for this target; using catalog estimate"
                            .to_string(),
                    );
                    vec![ShipProjectionEstimate::Placeholder; ship_pool.len()]
                }
            }
        }
        None => vec![ShipProjectionEstimate::Placeholder; ship_pool.len()],
    };
    if profile.owned_officers.len() < 3 {
        missing_inputs
            .push("at least three owned officers are required for crew optimization".to_string());
    }

    let officer_pools = select_officer_pools(&profile.owned_officers, request.objective);
    let uses_combat_projection = ship_estimates
        .iter()
        .any(|estimate| matches!(estimate, ShipProjectionEstimate::Combat { .. }));
    let (below_deck_pool, below_deck_eligible_count) = if uses_combat_projection {
        select_below_deck_pool(catalog, &profile.owned_officers, request.objective)
    } else {
        (Vec::new(), 0)
    };
    if officer_pools.captains.is_empty() {
        missing_inputs.push("no eligible captain candidates are available".to_string());
    }
    if officer_pools.bridge.len() < 2 {
        missing_inputs
            .push("at least two eligible bridge officer candidates are required".to_string());
    }
    if officer_pools.captain_eligible_count > officer_pools.captains.len() {
        warnings.push(format!(
            "evaluating top {} of {} eligible captain candidates",
            officer_pools.captains.len(),
            officer_pools.captain_eligible_count
        ));
    }
    if officer_pools.bridge_eligible_count > officer_pools.bridge.len() {
        warnings.push(format!(
            "evaluating top {} of {} eligible bridge officer candidates",
            officer_pools.bridge.len(),
            officer_pools.bridge_eligible_count
        ));
    }
    if uses_combat_projection && below_deck_eligible_count > below_deck_pool.len() {
        warnings.push(format!(
            "evaluating top {} of {} eligible below-deck candidates",
            below_deck_pool.len(),
            below_deck_eligible_count
        ));
    }

    let results = score_candidates_parallel(
        catalog,
        &target,
        &request,
        &ship_pool,
        &ship_estimates,
        &officer_pools.captains,
        &officer_pools.bridge,
        &below_deck_pool,
        prepared_combat_context.as_ref(),
    );

    OptimizationReport {
        request,
        target: Some(target),
        results,
        warnings,
        missing_inputs,
        audit: None,
    }
}

fn combat_ship_estimates(
    target: &TargetSpec,
    ships: &[OwnedShip],
    objective: Objective,
    context: CombatOptimizationContext<'_>,
    warnings: &mut Vec<String>,
    missing_inputs: &mut Vec<String>,
) -> Option<(
    Vec<OwnedShip>,
    Vec<ShipProjectionEstimate>,
    Option<PreparedCombatContext>,
)> {
    let target_hull_id = target.id.strip_prefix("target-hull-")?;
    if target_hull_id.trim().is_empty() {
        return None;
    }

    let target_ship = match context.combat_catalog.static_ship(
        target_hull_id,
        &[],
        1,
        i64::from(target.level.max(1)),
    ) {
        Ok(target_ship) => target_ship,
        Err(error) => {
            missing_inputs.push(format!(
                "target {} is missing combat static data: {error}",
                target.id
            ));
            return Some((Vec::new(), Vec::new(), None));
        }
    };
    let projected_profiles = context
        .projection_sources
        .player_ships
        .iter()
        .map(|profile| (profile.player_ship_id.as_str(), profile))
        .collect::<BTreeMap<_, _>>();
    let mut projected_ships = Vec::new();
    let mut estimates = Vec::new();
    let battle_class = projection_battle_class_for_target(target);
    let baseline_reward_per_kill = reward_for_objective(target, objective, &CrewBonuses::default());

    for ship in ships {
        let Some(player_profile) = projected_profiles.get(ship.ship_id.as_str()) else {
            missing_inputs.push(format!(
                "ship {} has no live combat projection profile",
                ship.ship_id
            ));
            continue;
        };
        match combat_projection_for_ship(
            &target_ship,
            player_profile,
            context.modifier_totals,
            battle_class,
        ) {
            Ok(mut baseline_projection) => {
                baseline_projection.reward_per_kill = baseline_reward_per_kill;
                projected_ships.push(ship.clone());
                estimates.push(ShipProjectionEstimate::Combat {
                    player_profile: Box::new((**player_profile).clone()),
                    baseline_projection,
                });
            }
            Err(error) => missing_inputs.push(format!(
                "ship {} could not be combat-projected against {}: {error}",
                ship.ship_id, target.id
            )),
        }
    }

    prefilter_combat_ship_estimates(&mut projected_ships, &mut estimates, objective, warnings);

    Some((
        projected_ships,
        estimates,
        Some(PreparedCombatContext {
            target_ship,
            modifier_totals: context.modifier_totals,
            battle_class,
        }),
    ))
}

fn prefilter_combat_ship_estimates(
    ships: &mut Vec<OwnedShip>,
    estimates: &mut Vec<ShipProjectionEstimate>,
    objective: Objective,
    warnings: &mut Vec<String>,
) {
    let original_len = ships.len();
    if original_len <= MAX_COMBAT_SHIP_CANDIDATES {
        return;
    }

    let mut ranked = ships.drain(..).zip(estimates.drain(..)).collect::<Vec<_>>();
    ranked.sort_by(|(a_ship, a_estimate), (b_ship, b_estimate)| {
        baseline_estimate_score(b_estimate, objective)
            .total_cmp(&baseline_estimate_score(a_estimate, objective))
            .then_with(|| a_ship.spec.display_name.cmp(&b_ship.spec.display_name))
            .then_with(|| a_ship.ship_id.cmp(&b_ship.ship_id))
    });
    ranked.truncate(MAX_COMBAT_SHIP_CANDIDATES);
    warnings.push(format!(
        "evaluating top {} of {} combat-ready ships by baseline combat projection",
        ranked.len(),
        original_len
    ));

    for (ship, estimate) in ranked {
        ships.push(ship);
        estimates.push(estimate);
    }
}

fn baseline_estimate_score(estimate: &ShipProjectionEstimate, objective: Objective) -> f64 {
    match estimate {
        ShipProjectionEstimate::Combat {
            baseline_projection,
            ..
        } => score_projection(
            objective,
            baseline_projection.reward_per_kill,
            baseline_projection,
        ),
        ShipProjectionEstimate::Placeholder => f64::NEG_INFINITY,
    }
}

fn combat_projection_for_ship(
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    modifier_totals: ModifierTotals,
    battle_class: ProjectionBattleClass,
) -> Result<CombatProjection, String> {
    let outgoing = project_single_target_with_context(
        ProjectionRequest {
            attacker: player_profile.static_ship.clone(),
            defender: target_ship.clone(),
            attacker_modifiers: modifier_totals,
            defender_modifiers: ModifierTotals::default(),
            max_rounds: MAX_COMBAT_PROJECTION_ROUNDS,
        },
        ProjectionContext {
            battle_class,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .map_err(|error| error.to_string())?;
    if outgoing.defender_final.hull > 0 {
        return Err(format!(
            "target was not defeated within {MAX_COMBAT_PROJECTION_ROUNDS} projected rounds"
        ));
    }

    let kill_rounds = outgoing
        .rounds
        .last()
        .map(|round| round.round)
        .unwrap_or(1)
        .max(1);
    let incoming = project_single_target_with_context(
        ProjectionRequest {
            attacker: target_ship.clone(),
            defender: player_profile.static_ship.clone(),
            attacker_modifiers: ModifierTotals::default(),
            defender_modifiers: modifier_totals,
            max_rounds: kill_rounds,
        },
        ProjectionContext {
            battle_class,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    )
    .map_err(|error| error.to_string())?;
    let hull_capacity = incoming.defender_initial.hull.max(1) as f64;
    let hull_lost = (incoming.defender_initial.hull - incoming.defender_final.hull).max(0) as f64;
    let hull_spent_per_kill = if incoming.defender_final.hull == 0 {
        hull_capacity
    } else {
        hull_lost.max(1.0)
    };
    let offense = outgoing
        .rounds
        .iter()
        .map(|round| round.shield_damage + round.hull_damage)
        .sum::<i64>() as f64
        / f64::from(kill_rounds);
    let defense = player_profile.static_ship.base.armor_plating
        + player_profile.static_ship.base.shield_absorption
        + player_profile.static_ship.base.dodge;

    Ok(CombatProjection {
        offense,
        defense,
        hull_capacity,
        hull_spent_per_kill,
        kills_per_hull: hull_capacity / hull_spent_per_kill,
        reward_per_kill: 0.0,
        survival_margin: incoming.defender_final.hull as f64,
    })
}

fn projection_battle_class_for_target(target: &TargetSpec) -> ProjectionBattleClass {
    let search_text = format!(
        "{} {} {}",
        target.target_class, target.family_name, target.display_name
    )
    .to_lowercase();
    if search_text.contains("wave") && search_text.contains("defense") {
        ProjectionBattleClass::WaveDefense
    } else if target.target_class == "armada" {
        ProjectionBattleClass::Armada
    } else if target.target_class == "hostile" {
        ProjectionBattleClass::StandardHostile
    } else {
        ProjectionBattleClass::Other
    }
}

fn select_ship_pool(
    profile: &PlayerProfile,
    target: &TargetSpec,
    warnings: &mut Vec<String>,
) -> Vec<OwnedShip> {
    let counter_ids = target_counter_ship_ids(target);
    if !counter_ids.is_empty() {
        let counter_id_set = counter_ids
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let counter_ships = profile
            .owned_ships
            .iter()
            .filter(|ship| counter_id_set.contains(ship.spec.id.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if !counter_ships.is_empty() {
            return counter_ships;
        }
        warnings.push(format!(
            "specialty counter {} is not owned; evaluating all eligible ships",
            counter_ids.join(", ")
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

fn target_counter_ship_ids(target: &TargetSpec) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut counter_ids = Vec::new();
    for ship_id in target
        .specialty_ship_ids
        .iter()
        .chain(target.specialty_ship_id.iter())
    {
        if seen.insert(ship_id.as_str()) {
            counter_ids.push(ship_id.clone());
        }
    }
    counter_ids
}

fn select_officer_pools(officers: &[OwnedOfficer], objective: Objective) -> OfficerPools {
    let (captains, captain_eligible_count) =
        select_ranked_officers(officers, objective, captain_slot_eligible);
    let (bridge, bridge_eligible_count) =
        select_ranked_officers(officers, objective, bridge_slot_eligible);

    OfficerPools {
        captains,
        captain_eligible_count,
        bridge,
        bridge_eligible_count,
    }
}

fn select_ranked_officers(
    officers: &[OwnedOfficer],
    objective: Objective,
    eligible: impl Fn(&OwnedOfficer) -> bool,
) -> (Vec<OwnedOfficer>, usize) {
    let mut ranked = officers
        .iter()
        .filter(|officer| eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let eligible_count = ranked.len();
    ranked.sort_by(|a, b| {
        officer_priority(b, objective)
            .total_cmp(&officer_priority(a, objective))
            .then_with(|| a.spec.display_name.cmp(&b.spec.display_name))
            .then_with(|| a.officer_id.cmp(&b.officer_id))
    });
    ranked.truncate(MAX_OFFICER_CANDIDATES);
    (ranked, eligible_count)
}

fn select_below_deck_pool(
    catalog: &StaticCatalog,
    officers: &[OwnedOfficer],
    objective: Objective,
) -> (Vec<OwnedOfficer>, usize) {
    let mut ranked = officers
        .iter()
        .filter(|officer| below_deck_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let eligible_count = ranked.len();
    ranked.sort_by(|a, b| {
        below_deck_core_priority(catalog, b, objective)
            .total_cmp(&below_deck_core_priority(catalog, a, objective))
            .then_with(|| officer_bench_order(a, b))
    });
    ranked.truncate(MAX_BELOW_DECK_CANDIDATES);
    (ranked, eligible_count)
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

fn officer_priority(officer: &OwnedOfficer, objective: Objective) -> f64 {
    let bonuses = &officer.spec;
    // Use the base captain loot for prioritization when synergy loot is available (0 bars); synergy computation is TODO
    // Fall back to loot_bonus when loot_captain_synergy is empty
    let loot = if !bonuses.loot_captain_synergy.is_empty() {
        bonuses
            .loot_bonus_at_rank(officer.rank)
            .max(bonuses.loot_captain_at_synergy(0, 0))
    } else {
        bonuses.loot_bonus_at_rank(officer.rank)
    };
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill | Objective::ChestLoot => {
            loot * 8.0 + bonuses.attack_bonus * 2.0 + bonuses.defense_bonus
        }
        Objective::FactionReputation => {
            bonuses.rep_bonus_at_rank(officer.rank) * 8.0
                + bonuses.attack_bonus * 2.0
                + bonuses.defense_bonus
        }
        Objective::KillsPerHull => bonuses.defense_bonus * 2.0 + bonuses.attack_bonus,
    }
}

fn score_candidates_parallel(
    catalog: &StaticCatalog,
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    estimates: &[ShipProjectionEstimate],
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    combat_context: Option<&PreparedCombatContext>,
) -> Vec<OptimizationResult> {
    let work_count = ships.len().saturating_mul(captains.len());
    if work_count == 0 {
        return Vec::new();
    }

    let worker_count = thread::available_parallelism()
        .map(|parallelism| parallelism.get())
        .unwrap_or(1)
        .min(work_count);

    if worker_count == 1 {
        return score_candidate_worker(
            catalog,
            target,
            request,
            ships,
            estimates,
            captains,
            bridge_officers,
            below_deck_officers,
            combat_context,
            0,
            1,
            work_count,
        );
    }

    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for worker_index in 0..worker_count {
            handles.push(scope.spawn(move || {
                score_candidate_worker(
                    catalog,
                    target,
                    request,
                    ships,
                    estimates,
                    captains,
                    bridge_officers,
                    below_deck_officers,
                    combat_context,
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
    catalog: &StaticCatalog,
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    estimates: &[ShipProjectionEstimate],
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    combat_context: Option<&PreparedCombatContext>,
    worker_index: usize,
    worker_count: usize,
    work_count: usize,
) -> Vec<OptimizationResult> {
    let mut local_candidates = Vec::new();
    let mut projection_cache = BTreeMap::new();
    let mut work_index = worker_index;
    while work_index < work_count {
        let ship_index = work_index / captains.len();
        let captain_index = work_index % captains.len();
        score_captain_crews(
            catalog,
            target,
            request,
            ships,
            estimates,
            ship_index,
            captain_index,
            captains,
            bridge_officers,
            below_deck_officers,
            combat_context,
            &mut projection_cache,
            &mut local_candidates,
        );
        work_index += worker_count;
    }

    local_candidates
        .into_iter()
        .map(|candidate| {
            materialize_result(
                candidate,
                ships,
                captains,
                bridge_officers,
                below_deck_officers,
                request.objective,
            )
        })
        .collect()
}

fn score_captain_crews(
    catalog: &StaticCatalog,
    target: &TargetSpec,
    request: &OptimizationRequest,
    ships: &[OwnedShip],
    estimates: &[ShipProjectionEstimate],
    ship_index: usize,
    captain_index: usize,
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    combat_context: Option<&PreparedCombatContext>,
    projection_cache: &mut BTreeMap<ProjectionCacheKey, Result<CombatProjection, String>>,
    results: &mut Vec<ScoredCandidate>,
) {
    let captain_id = captains[captain_index].officer_id.as_str();
    for first_index in 0..bridge_officers.len() {
        if bridge_officers[first_index].officer_id == captain_id {
            continue;
        }
        for second_index in (first_index + 1)..bridge_officers.len() {
            if bridge_officers[second_index].officer_id == captain_id {
                continue;
            }
            let indices = CandidateIndices {
                ship_index,
                captain_index,
                first_officer_index: first_index,
                second_officer_index: second_index,
                below_deck_indices: Vec::new(),
            };
            if let Some(candidate) = score_candidate(
                catalog,
                target,
                request,
                &ships[ship_index],
                &estimates[ship_index],
                captains,
                bridge_officers,
                below_deck_officers,
                indices,
                combat_context,
                projection_cache,
            ) {
                push_top_candidate(
                    results,
                    candidate,
                    ships,
                    captains,
                    bridge_officers,
                    below_deck_officers,
                );
            }
        }
    }
}

fn push_top_candidate(
    results: &mut Vec<ScoredCandidate>,
    result: ScoredCandidate,
    ships: &[OwnedShip],
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
) {
    results.push(result);
    results.sort_by(|a, b| {
        candidate_order(a, b, ships, captains, bridge_officers, below_deck_officers)
    });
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
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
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
            captains[a.indices.captain_index]
                .spec
                .display_name
                .cmp(&captains[b.indices.captain_index].spec.display_name)
        })
        .then_with(|| candidate_side_order(a, b, bridge_officers, below_deck_officers))
}

fn candidate_side_order(
    a: &ScoredCandidate,
    b: &ScoredCandidate,
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
) -> Ordering {
    bridge_officers[a.indices.first_officer_index]
        .spec
        .display_name
        .cmp(
            &bridge_officers[b.indices.first_officer_index]
                .spec
                .display_name,
        )
        .then_with(|| {
            bridge_officers[a.indices.second_officer_index]
                .spec
                .display_name
                .cmp(
                    &bridge_officers[b.indices.second_officer_index]
                        .spec
                        .display_name,
                )
        })
        .then_with(|| {
            a.indices
                .below_deck_indices
                .iter()
                .map(|index| below_deck_officers[*index].spec.display_name.as_str())
                .cmp(
                    b.indices
                        .below_deck_indices
                        .iter()
                        .map(|index| below_deck_officers[*index].spec.display_name.as_str()),
                )
        })
}

fn score_candidate(
    catalog: &StaticCatalog,
    target: &TargetSpec,
    request: &OptimizationRequest,
    ship: &OwnedShip,
    ship_estimate: &ShipProjectionEstimate,
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    mut indices: CandidateIndices,
    combat_context: Option<&PreparedCombatContext>,
    projection_cache: &mut BTreeMap<ProjectionCacheKey, Result<CombatProjection, String>>,
) -> Option<ScoredCandidate> {
    let bonuses = crew_bonuses(
        &captains[indices.captain_index],
        &bridge_officers[indices.first_officer_index],
        &bridge_officers[indices.second_officer_index],
    );
    let reward_per_kill = reward_for_objective(target, request.objective, &bonuses);
    let (mut projection, projection_source) = match ship_estimate {
        ShipProjectionEstimate::Combat { player_profile, .. } => {
            let combat_context = combat_context?;
            indices.below_deck_indices = select_below_deck_indices(
                catalog,
                request,
                ship,
                captains,
                bridge_officers,
                below_deck_officers,
                &indices,
            );
            let modifier_totals = crew_combat_modifier_totals(
                catalog,
                combat_context.modifier_totals,
                ship,
                captains,
                bridge_officers,
                below_deck_officers,
                &indices,
            );
            let projection_cache_key = ProjectionCacheKey {
                ship_index: indices.ship_index,
                modifiers: modifier_totals_cache_key(modifier_totals),
            };
            let projection = if let Some(cached) = projection_cache.get(&projection_cache_key) {
                cached.clone().ok()?
            } else {
                let computed = combat_projection_for_ship(
                    &combat_context.target_ship,
                    player_profile,
                    modifier_totals,
                    combat_context.battle_class,
                );
                let projection = computed.clone().ok()?;
                projection_cache.insert(projection_cache_key, computed);
                projection
            };
            (projection, ProjectionSource::Combat)
        }
        ShipProjectionEstimate::Placeholder => (
            placeholder_projection(target, ship, &bonuses, reward_per_kill),
            ProjectionSource::Placeholder,
        ),
    };
    projection.reward_per_kill = reward_per_kill;
    let score = score_projection(request.objective, reward_per_kill, &projection);

    Some(ScoredCandidate {
        indices,
        score,
        projection,
        projection_source,
        bonuses,
    })
}

fn score_projection(
    objective: Objective,
    reward_per_kill: f64,
    projection: &CombatProjection,
) -> f64 {
    match objective {
        Objective::KillsPerHull => projection.kills_per_hull,
        Objective::StandardLootPerKill => reward_per_kill,
        _ => reward_per_kill / projection.hull_spent_per_kill.max(1.0),
    }
}

fn select_below_deck_indices(
    catalog: &StaticCatalog,
    request: &OptimizationRequest,
    ship: &OwnedShip,
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    bridge_indices: &CandidateIndices,
) -> Vec<usize> {
    let bridge_ids = [
        captains[bridge_indices.captain_index].officer_id.as_str(),
        bridge_officers[bridge_indices.first_officer_index]
            .officer_id
            .as_str(),
        bridge_officers[bridge_indices.second_officer_index]
            .officer_id
            .as_str(),
    ];
    let available_count = below_deck_officers
        .iter()
        .filter(|officer| !bridge_ids.contains(&officer.officer_id.as_str()))
        .count();
    let slots = DEFAULT_BELOW_DECK_SLOTS.min(available_count);
    if slots == 0 {
        return Vec::new();
    }

    let mut selected = Vec::new();
    for _ in 0..slots {
        let mut best: Option<(usize, f64, f64)> = None;
        for officer_index in 0..below_deck_officers.len() {
            let officer = &below_deck_officers[officer_index];
            if bridge_ids.contains(&officer.officer_id.as_str())
                || selected.contains(&officer_index)
            {
                continue;
            }

            let mut trial_indices = bridge_indices.clone();
            trial_indices.below_deck_indices = selected.clone();
            trial_indices.below_deck_indices.push(officer_index);
            let core_stats = crew_core_stats(
                catalog,
                captains,
                bridge_officers,
                below_deck_officers,
                &trial_indices,
            );
            let score = core_stat_bonus_score(catalog, ship, core_stats, request.objective);
            let priority = below_deck_core_priority(catalog, officer, request.objective);
            let is_better = best
                .map(|(best_index, best_score, best_priority)| {
                    score.total_cmp(&best_score) == Ordering::Greater
                        || (score.total_cmp(&best_score) == Ordering::Equal
                            && (priority.total_cmp(&best_priority) == Ordering::Greater
                                || (priority.total_cmp(&best_priority) == Ordering::Equal
                                    && officer_bench_order(
                                        officer,
                                        &below_deck_officers[best_index],
                                    ) == Ordering::Less)))
                })
                .unwrap_or(true);
            if is_better {
                best = Some((officer_index, score, priority));
            }
        }

        let Some((best_index, _, _)) = best else {
            break;
        };
        selected.push(best_index);
    }
    selected
        .sort_by(|a, b| officer_bench_order(&below_deck_officers[*a], &below_deck_officers[*b]));
    selected
}

fn crew_combat_modifier_totals(
    catalog: &StaticCatalog,
    base_modifiers: ModifierTotals,
    ship: &OwnedShip,
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    indices: &CandidateIndices,
) -> ModifierTotals {
    let core_stats = crew_core_stats(
        catalog,
        captains,
        bridge_officers,
        below_deck_officers,
        indices,
    );
    let mut modifiers = base_modifiers;
    if ship_has_core_stat_modifier(ship, "1") {
        modifiers.all_piercing += core_stat_threshold_bonus(catalog, "1", core_stats.attack);
    }
    if ship_has_core_stat_modifier(ship, "2") {
        modifiers.all_defense += core_stat_threshold_bonus(catalog, "2", core_stats.defense);
    }
    if ship_has_core_stat_modifier(ship, "3") {
        let health_bonus = core_stat_threshold_bonus(catalog, "3", core_stats.health);
        modifiers.hull_hp += health_bonus;
        modifiers.shield_hp += health_bonus;
    }
    modifiers
}

fn modifier_totals_cache_key(modifiers: ModifierTotals) -> [u64; 36] {
    [
        f64_cache_bits(modifiers.all_damage),
        f64_cache_bits(modifiers.shot_count),
        f64_cache_bits(modifiers.all_load_speed),
        f64_cache_bits(modifiers.all_reload_speed),
        f64_cache_bits(modifiers.accuracy),
        f64_cache_bits(modifiers.armor_piercing),
        f64_cache_bits(modifiers.shield_piercing),
        f64_cache_bits(modifiers.dodge),
        f64_cache_bits(modifiers.armor),
        f64_cache_bits(modifiers.shield),
        f64_cache_bits(modifiers.all_piercing),
        f64_cache_bits(modifiers.all_defense),
        f64_cache_bits(modifiers.shield_mitigation),
        f64_cache_bits(modifiers.shield_bypass),
        f64_cache_bits(modifiers.hull_hp),
        f64_cache_bits(modifiers.shield_hp),
        f64_cache_bits(modifiers.hull_hp_flat),
        f64_cache_bits(modifiers.shield_hp_flat),
        f64_cache_bits(modifiers.all_damage_flat),
        f64_cache_bits(modifiers.all_defense_flat),
        f64_cache_bits(modifiers.all_piercing_flat),
        f64_cache_bits(modifiers.crit_chance),
        f64_cache_bits(modifiers.crit_modifier),
        f64_cache_bits(modifiers.shield_repair),
        f64_cache_bits(modifiers.hull_repair),
        f64_cache_bits(modifiers.officer_attack),
        f64_cache_bits(modifiers.officer_defense),
        f64_cache_bits(modifiers.officer_health),
        f64_cache_bits(modifiers.officer_all),
        f64_cache_bits(modifiers.wave_defense_damage),
        f64_cache_bits(modifiers.shield_regen_time),
        f64_cache_bits(modifiers.isolytic_damage),
        f64_cache_bits(modifiers.isolytic_defense),
        f64_cache_bits(modifiers.apex_barrier),
        f64_cache_bits(modifiers.hyperthermic_stabilizer),
        f64_cache_bits(modifiers.hyperthermic_decay),
    ]
}

fn f64_cache_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else {
        value.to_bits()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CoreStats {
    attack: f64,
    defense: f64,
    health: f64,
}

fn crew_core_stats(
    catalog: &StaticCatalog,
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    indices: &CandidateIndices,
) -> CoreStats {
    let mut stats = CoreStats::default();
    for officer in [
        captains.get(indices.captain_index),
        bridge_officers.get(indices.first_officer_index),
        bridge_officers.get(indices.second_officer_index),
    ]
    .into_iter()
    .flatten()
    {
        let multiplier = officer_core_multiplier(catalog, officer);
        stats.attack += officer.spec.core_attack * multiplier;
        stats.defense += officer.spec.core_defense * multiplier;
        stats.health += officer.spec.core_health * multiplier;
    }
    for officer_index in &indices.below_deck_indices {
        let Some(officer) = below_deck_officers.get(*officer_index) else {
            continue;
        };
        let multiplier = officer_core_multiplier(catalog, officer);
        stats.attack += officer.spec.core_attack * multiplier;
        stats.defense += officer.spec.core_defense * multiplier;
        stats.health += officer.spec.core_health * multiplier;
    }
    stats
}

pub(crate) fn officer_core_multiplier(catalog: &StaticCatalog, officer: &OwnedOfficer) -> f64 {
    let level = officer.level.max(1);
    let Some((_, multipliers)) = catalog
        .officer_core_stat_multipliers
        .range(..=level)
        .next_back()
    else {
        return 1.0;
    };
    let rarity_key = officer_rarity_key(&officer.spec.rarity);
    multipliers.get(rarity_key).copied().unwrap_or(1.0)
}

fn officer_rarity_key(rarity: &str) -> &'static str {
    match rarity {
        "1" | "RARITY_COMMON" | "COMMON" => "1",
        "2" | "RARITY_UNCOMMON" | "UNCOMMON" => "2",
        "3" | "RARITY_RARE" | "RARE" => "3",
        "4" | "RARITY_EPIC" | "EPIC" => "4",
        "5" | "RARITY_LEGENDARY" | "LEGENDARY" => "5",
        _ => "1",
    }
}

fn core_stat_threshold_bonus(catalog: &StaticCatalog, stat_key: &str, total: f64) -> f64 {
    catalog
        .officer_core_stat_thresholds
        .get(stat_key)
        .into_iter()
        .flatten()
        .filter(|threshold| total >= threshold.threshold)
        .map(|threshold| threshold.bonus)
        .fold(0.0, f64::max)
}

fn core_stat_bonus_score(
    catalog: &StaticCatalog,
    ship: &OwnedShip,
    stats: CoreStats,
    objective: Objective,
) -> f64 {
    let attack_bonus = if ship_has_core_stat_modifier(ship, "1") {
        core_stat_threshold_bonus(catalog, "1", stats.attack)
    } else {
        0.0
    };
    let defense_bonus = if ship_has_core_stat_modifier(ship, "2") {
        core_stat_threshold_bonus(catalog, "2", stats.defense)
    } else {
        0.0
    };
    let health_bonus = if ship_has_core_stat_modifier(ship, "3") {
        core_stat_threshold_bonus(catalog, "3", stats.health)
    } else {
        0.0
    };
    match objective {
        Objective::KillsPerHull => health_bonus * 3.0 + defense_bonus * 2.0 + attack_bonus,
        Objective::StandardLootPerKill => attack_bonus * 2.0 + defense_bonus + health_bonus,
        Objective::StandardLoot | Objective::ChestLoot | Objective::FactionReputation => {
            attack_bonus + defense_bonus + health_bonus
        }
    }
}

fn ship_has_core_stat_modifier(ship: &OwnedShip, stat_key: &str) -> bool {
    ship.spec
        .core_stat_modifiers
        .iter()
        .any(|modifier| core_stat_key(&modifier.stat) == Some(stat_key))
}

fn core_stat_key(value: &str) -> Option<&'static str> {
    match value {
        "1" | "OFFICERCORESTATTYPE_ATTACK" | "ATTACK" => Some("1"),
        "2" | "OFFICERCORESTATTYPE_DEFENSE" | "DEFENSE" => Some("2"),
        "3" | "OFFICERCORESTATTYPE_HEALTH" | "HEALTH" => Some("3"),
        _ => None,
    }
}

pub(crate) fn below_deck_core_priority(
    catalog: &StaticCatalog,
    officer: &OwnedOfficer,
    objective: Objective,
) -> f64 {
    let multiplier = officer_core_multiplier(catalog, officer);
    let attack = officer.spec.core_attack * multiplier;
    let defense = officer.spec.core_defense * multiplier;
    let health = officer.spec.core_health * multiplier;
    match objective {
        Objective::KillsPerHull => health * 3.0 + defense * 2.0 + attack,
        Objective::StandardLootPerKill => attack * 2.0 + defense + health,
        Objective::StandardLoot | Objective::ChestLoot | Objective::FactionReputation => {
            attack + defense + health
        }
    }
}

fn officer_bench_order(a: &OwnedOfficer, b: &OwnedOfficer) -> Ordering {
    a.spec
        .display_name
        .cmp(&b.spec.display_name)
        .then_with(|| a.officer_id.cmp(&b.officer_id))
}

fn placeholder_projection(
    target: &TargetSpec,
    ship: &OwnedShip,
    bonuses: &CrewBonuses,
    reward_per_kill: f64,
) -> CombatProjection {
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

    CombatProjection {
        offense,
        defense,
        hull_capacity,
        hull_spent_per_kill,
        kills_per_hull,
        reward_per_kill,
        survival_margin,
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
    // For captains (weight == 2.0) with synergy loot, use base captain loot (0 bars); synergy computation is TODO
    // Fall back to loot_bonus when loot_captain_synergy is empty (legacy/non-loot-captain officers)
    let loot = if weight == 2.0 && !officer.spec.loot_captain_synergy.is_empty() {
        officer.spec.loot_captain_at_synergy(0, 0)
    } else {
        officer.spec.loot_bonus_at_rank(officer.rank)
    };
    bonuses.loot += loot * weight;
    bonuses.rep += officer.spec.rep_bonus_at_rank(officer.rank) * weight;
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
    captains: &[OwnedOfficer],
    bridge_officers: &[OwnedOfficer],
    below_deck_officers: &[OwnedOfficer],
    objective: Objective,
) -> OptimizationResult {
    let captain = captains[candidate.indices.captain_index].clone();
    let first_officer = bridge_officers[candidate.indices.first_officer_index].clone();
    let second_officer = bridge_officers[candidate.indices.second_officer_index].clone();
    let below_deck = candidate
        .indices
        .below_deck_indices
        .iter()
        .filter_map(|index| below_deck_officers.get(*index).cloned())
        .collect();

    OptimizationResult {
        ship: ships[candidate.indices.ship_index].clone(),
        crew: CrewSet {
            captain,
            officers: vec![first_officer, second_officer],
            below_deck,
        },
        score: candidate.score,
        score_label: score_label(objective).to_string(),
        projection: candidate.projection,
        explanation: result_explanation(&candidate),
        confidence: match candidate.projection_source {
            ProjectionSource::Combat => {
                "deterministic static combat projection from live ship components".to_string()
            }
            ProjectionSource::Placeholder => {
                "best effort: deterministic model placeholder pending fixture parity".to_string()
            }
        },
    }
}

fn result_explanation(candidate: &ScoredCandidate) -> Vec<String> {
    let mut explanation = Vec::new();
    if candidate.projection_source == ProjectionSource::Placeholder {
        explanation.push(format!(
            "offense multiplier +{:.0}%",
            candidate.bonuses.attack * 100.0
        ));
        explanation.push(format!(
            "defense multiplier +{:.0}%",
            candidate.bonuses.defense * 100.0
        ));
    } else {
        explanation
            .push("combat projection uses live ship components and static weapons".to_string());
    }
    explanation.push(format!(
        "projected hull spent per kill {:.0}",
        candidate.projection.hull_spent_per_kill
    ));
    explanation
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
        .then_with(|| {
            a.below_deck
                .iter()
                .map(|officer| officer.spec.display_name.as_str())
                .cmp(
                    b.below_deck
                        .iter()
                        .map(|officer| officer.spec.display_name.as_str()),
                )
        })
}
