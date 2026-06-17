use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};

use crate::core::combat_modifiers::{
    aggregate_supported_modifiers_filtered, merge_modifier_totals, ModifierTotals,
};
use crate::core::combat_static_catalog::{CombatStaticCatalog, CombatStaticShip};
use crate::core::crew_effects::{
    evaluate_crew_effects, modifier_condition_probability, CombatContext, CombatType,
    ConditionProbabilities, CrewEffectState, CrewMemberEffectInput, EffectSupportError,
    OfficerRole, ShipClass,
};
use crate::core::optimizer::{
    below_deck_core_priority, CombatProjection, CrewSet, ExactnessStatus, Objective,
    OptimizationAudit, OptimizationReport, OptimizationRequest, OptimizationResult,
    ProjectionCacheAudit, SearchedShipAudit, SearchedShipReason,
};
use crate::core::player_profile::{OwnedOfficer, OwnedShip, PlayerProfile};
use crate::core::projection::{
    project_single_target_with_context, ProjectionBattleClass, ProjectionContext,
    ProjectionRequest, ProjectionSide,
};
use crate::core::projection_input::{PlayerShipProfile, ProjectionSources};
use crate::core::raw_snapshot::RawSnapshot;
use crate::core::static_catalog::{StaticCatalog, TargetSpec};

const EXACT_MAX_COMBAT_PROJECTION_ROUNDS: u32 = 100;
const EXACT_MAX_COMBAT_SHIP_CANDIDATES: usize = 8;
const EXACT_MAX_CAPTAIN_CANDIDATES: usize = 24;
const EXACT_MAX_BRIDGE_CANDIDATES: usize = 24;
const EXACT_MAX_BELOW_DECK_CANDIDATES: usize = 96;
const EXACT_BELOW_DECK_SLOTS: usize = 0;
const GREEDY_BELOW_DECK_SLOTS: usize = 2;
const EXACT_ADVISORY_THRESHOLD_MS: u128 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectCacheKey {
    modifiers: [u64; 36],
    burning_enemy: u64,
    breached_enemy: u64,
    high_morale_enemy: u64,
    assimilated_enemy: u64,
}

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

#[derive(Debug, Clone)]
pub struct BelowDeckSearchInput<'a> {
    pub combat_catalog: &'a CombatStaticCatalog,
    pub objective: Objective,
    pub context: CombatContext,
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

pub fn advisory_threshold_crossed(elapsed_ms: u128) -> bool {
    elapsed_ms >= EXACT_ADVISORY_THRESHOLD_MS
}

pub fn normalized_effect_cache_key(
    modifiers: ModifierTotals,
    conditions: ConditionProbabilities,
) -> EffectCacheKey {
    EffectCacheKey {
        modifiers: modifier_totals_cache_key(modifiers),
        burning_enemy: f64_cache_bits(conditions.burning_enemy),
        breached_enemy: f64_cache_bits(conditions.breached_enemy),
        high_morale_enemy: f64_cache_bits(conditions.high_morale_enemy),
        assimilated_enemy: f64_cache_bits(conditions.assimilated_enemy),
    }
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

pub fn optimize_exact_with_combat(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    projection_sources: &ProjectionSources,
    snapshot: &RawSnapshot,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    let started = Instant::now();
    let Some(target) = catalog.target_by_id(&request.target_id).cloned() else {
        let missing_target = format!(
            "target {} is missing from static catalog",
            request.target_id
        );
        return unavailable_report(
            request,
            None,
            vec![missing_target],
            Vec::new(),
            OptimizationAudit {
                exactness_status: ExactnessStatus::UnavailableMissingInputs,
                searched_ships: Vec::new(),
                eligible_captains: 0,
                eligible_bridge_officers: 0,
                eligible_below_deck_officers: 0,
                bridge_combinations_evaluated: 0,
                below_deck_branches_evaluated: 0,
                below_deck_branches_pruned: 0,
                projection_cache: ProjectionCacheAudit::default(),
                elapsed_ms: 0,
                advisory_threshold_crossed: false,
                notes: Vec::new(),
            },
            started,
        );
    };

    // Compute base modifiers filtered to this specific target: faction-, armada-, and
    // ship-class-conditional research bonuses only apply when their condition matches the hostile.
    // This mirrors the synced-replay audit path so crew scoring uses the same modifiers that
    // would actually fire in the battle, not every faction's bonus unconditionally stacked.
    let battle_class = projection_battle_class_for_target(&target);
    let base_context = CombatContext {
        combat_type: match battle_class {
            ProjectionBattleClass::WaveDefense => CombatType::WaveDefense,
            ProjectionBattleClass::Armada => CombatType::GroupArmada,
            _ => CombatType::Hostile,
        },
        self_ship_class: None,
        enemy_ship_class: hull_type_to_ship_class(target.hull_type.trim()),
        enemy_faction_id: if target.faction_filter_id.is_empty() {
            None
        } else {
            Some(target.faction_filter_id.clone())
        },
        is_attacking: true,
    };
    let mut base_modifiers =
        aggregate_supported_modifiers_filtered(snapshot, combat_catalog, |effect| {
            modifier_condition_probability(&base_context, effect) > 0.0
        })
        .totals;
    // Include player ship bonuses that have faction-specific effects against this target
    // (e.g. Enterprise NX-01 vs Xindi grants +2.2M all_damage via ship_bonus_ids).
    for ship in &projection_sources.player_ships {
        use crate::core::battle_projection::player_ship_bonus_modifiers_for_replay;
        let ship_bonus = player_ship_bonus_modifiers_for_replay(
            &ship.static_ship,
            ship.level.max(1),
            combat_catalog,
            &base_context,
        );
        merge_modifier_totals(&mut base_modifiers, ship_bonus);
    }

    let ship_candidates = select_exact_ship_candidates(profile, &target, &projection_sources);
    let mut warnings = Vec::new();
    let pools = supported_exact_role_pools(
        combat_catalog,
        request.objective,
        &profile.owned_officers,
        &mut warnings,
    );
    let searched_ships = ship_candidates
        .iter()
        .map(searched_ship_audit)
        .collect::<Vec<_>>();
    let mut audit = OptimizationAudit {
        exactness_status: ExactnessStatus::Exact,
        searched_ships,
        eligible_captains: pools.captains.len(),
        eligible_bridge_officers: pools.bridge.len(),
        eligible_below_deck_officers: pools.below_deck.len(),
        bridge_combinations_evaluated: 0,
        below_deck_branches_evaluated: 0,
        below_deck_branches_pruned: 0,
        projection_cache: ProjectionCacheAudit::default(),
        elapsed_ms: 0,
        advisory_threshold_crossed: false,
        notes: Vec::new(),
    };

    let mut missing_inputs = profile.missing_inputs.clone();
    if ship_candidates.is_empty() {
        missing_inputs.push("no eligible owned ships are available for exact search".to_string());
    }
    if pools.captains.is_empty() {
        missing_inputs.push("no eligible captain candidates are available".to_string());
    }
    if pools.bridge.len() < 2 {
        missing_inputs
            .push("at least two eligible bridge officer candidates are required".to_string());
    }
    if !missing_inputs.is_empty() {
        audit.exactness_status = ExactnessStatus::UnavailableMissingInputs;
        return unavailable_report(
            request,
            Some(target),
            missing_inputs,
            warnings,
            audit,
            started,
        );
    }

    let target_ship = match target_combat_ship(combat_catalog, &target) {
        Ok(target_ship) => target_ship,
        Err(error) => {
            audit.exactness_status = ExactnessStatus::UnavailableMissingInputs;
            return unavailable_report(
                request,
                Some(target.clone()),
                vec![format!(
                    "target {} is missing combat static data: {error}",
                    target.id
                )],
                warnings,
                audit,
                started,
            );
        }
    };
    let projected_profiles = projection_sources
        .player_ships
        .iter()
        .map(|profile| (profile.player_ship_id.as_str(), profile))
        .collect::<BTreeMap<_, _>>();
    let battle_class = projection_battle_class_for_target(&target);
    let mut results = Vec::new();
    let mut missing_projection_profiles = Vec::new();

    for candidate in &ship_candidates {
        let Some(player_profile) = projected_profiles.get(candidate.ship.ship_id.as_str()) else {
            missing_projection_profiles.push(format!(
                "ship {} has no live combat projection profile",
                candidate.ship.ship_id
            ));
            continue;
        };
        match search_ship_crews(
            catalog,
            combat_catalog,
            request.objective,
            &target,
            &target_ship,
            player_profile,
            base_modifiers,
            battle_class,
            &candidate.ship,
            &pools,
            &mut audit,
        ) {
            Ok(Some(result)) => push_result(&mut results, result),
            Ok(None) => warnings.push(format!(
                "ship {} had no projectable exact crew candidates",
                candidate.ship.ship_id
            )),
            Err(error) => {
                audit.exactness_status = ExactnessStatus::UnavailableUnsupportedEffect;
                return unavailable_report(
                    request,
                    Some(target.clone()),
                    vec![format!("unsupported officer effect: {error}")],
                    warnings,
                    audit,
                    started,
                );
            }
        }
    }

    if results.is_empty() {
        audit.exactness_status = ExactnessStatus::UnavailableMissingInputs;
        let mut missing = missing_projection_profiles;
        if missing.is_empty() {
            missing.push("no exact combat crew candidates could be projected".to_string());
        }
        return unavailable_report(request, Some(target), missing, warnings, audit, started);
    }

    if EXACT_BELOW_DECK_SLOTS == 0 {
        for result in &mut results {
            let bridge_ids: BTreeSet<&str> =
                std::iter::once(result.crew.captain.officer_id.as_str())
                    .chain(result.crew.officers.iter().map(|o| o.officer_id.as_str()))
                    .collect();
            let mut below_deck = pools
                .below_deck
                .iter()
                .filter(|o| !bridge_ids.contains(o.officer_id.as_str()))
                .collect::<Vec<_>>();
            below_deck.sort_by(|a, b| {
                below_deck_core_priority(catalog, b, request.objective)
                    .total_cmp(&below_deck_core_priority(catalog, a, request.objective))
            });
            below_deck.truncate(GREEDY_BELOW_DECK_SLOTS);
            result.crew.below_deck = below_deck.into_iter().cloned().collect();
        }
    }

    finalize_audit(&mut audit, started);
    OptimizationReport {
        request,
        target: Some(target),
        results,
        warnings,
        missing_inputs: missing_projection_profiles,
        audit: Some(audit),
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
        branches_pruned: search.branches_pruned,
    })
}

fn target_combat_ship(
    combat_catalog: &CombatStaticCatalog,
    target: &TargetSpec,
) -> Result<CombatStaticShip, String> {
    let Some(target_hull_id) = target.id.strip_prefix("target-hull-") else {
        return Err("target id does not expose a target-hull combat id".to_string());
    };
    if target_hull_id.trim().is_empty() {
        return Err("target-hull combat id is empty".to_string());
    }
    combat_catalog
        .static_ship(target_hull_id, &[], 1, i64::from(target.level.max(1)))
        .map_err(|error| error.to_string())
}

fn search_ship_crews(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    target: &TargetSpec,
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    base_modifiers: ModifierTotals,
    battle_class: ProjectionBattleClass,
    ship: &OwnedShip,
    pools: &ExactRolePools,
    audit: &mut OptimizationAudit,
) -> Result<Option<OptimizationResult>, EffectSupportError> {
    // Shared projection cache for parallel workers
    let projection_cache = Arc::new(Mutex::new(BTreeMap::new()));
    // Shared best result
    let best = Arc::new(Mutex::new(None));

    // Collect all bridge combinations to evaluate
    let mut bridge_combos = Vec::new();
    for captain in &pools.captains {
        for first_index in 0..pools.bridge.len() {
            let first = &pools.bridge[first_index];
            if first.officer_id == captain.officer_id {
                continue;
            }
            for second in pools.bridge.iter().skip(first_index + 1) {
                if second.officer_id == captain.officer_id || second.officer_id == first.officer_id
                {
                    continue;
                }
                bridge_combos.push((captain.clone(), first.clone(), second.clone()));
            }
        }
    }

    audit.bridge_combinations_evaluated = bridge_combos.len();

    // Process in parallel if we have multiple combinations
    let worker_count = thread::available_parallelism()
        .map(|p| p.get())
        .unwrap_or(1)
        .min(bridge_combos.len());

    if worker_count <= 1 {
        // Single-threaded path
        for (captain, first, second) in bridge_combos {
            evaluate_bridge_combo(
                catalog,
                combat_catalog,
                objective,
                target,
                target_ship,
                player_profile,
                base_modifiers,
                battle_class,
                ship,
                pools,
                &captain,
                &first,
                &second,
                &projection_cache,
                &best,
                audit,
            )?;
        }
    } else {
        // Multi-threaded path - collect results from each thread and merge
        let results: Vec<_> = thread::scope(|scope| {
            let mut handles = Vec::new();
            let chunks = bridge_combos.len().div_ceil(worker_count);

            for chunk in bridge_combos.chunks(chunks) {
                let chunk = chunk.to_vec();
                let projection_cache = Arc::clone(&projection_cache);
                let best = Arc::clone(&best);

                handles.push(scope.spawn(move || {
                    let mut local_audit = OptimizationAudit {
                        exactness_status: ExactnessStatus::Exact,
                        searched_ships: Vec::new(),
                        eligible_captains: 0,
                        eligible_bridge_officers: 0,
                        eligible_below_deck_officers: 0,
                        bridge_combinations_evaluated: 0,
                        below_deck_branches_evaluated: 0,
                        below_deck_branches_pruned: 0,
                        projection_cache: ProjectionCacheAudit::default(),
                        elapsed_ms: 0,
                        advisory_threshold_crossed: false,
                        notes: Vec::new(),
                    };

                    for (captain, first, second) in chunk {
                        evaluate_bridge_combo(
                            catalog,
                            combat_catalog,
                            objective,
                            target,
                            target_ship,
                            player_profile,
                            base_modifiers,
                            battle_class,
                            ship,
                            pools,
                            &captain,
                            &first,
                            &second,
                            &projection_cache,
                            &best,
                            &mut local_audit,
                        )?;
                    }

                    // Return local audit for merging
                    Ok::<_, EffectSupportError>(local_audit)
                }));
            }

            let mut results = Vec::new();
            for handle in handles {
                results.push(handle.join().expect("optimizer worker panicked")?);
            }

            Ok::<_, EffectSupportError>(results)
        })?;

        // Merge all local audits
        for local_audit in results {
            audit.projection_cache.hits += local_audit.projection_cache.hits;
            audit.projection_cache.misses += local_audit.projection_cache.misses;
            audit.below_deck_branches_evaluated += local_audit.below_deck_branches_evaluated;
            audit.below_deck_branches_pruned += local_audit.below_deck_branches_pruned;
        }
    }

    let best_lock = best.lock().unwrap();
    Ok(best_lock.clone())
}

fn evaluate_bridge_combo(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    target: &TargetSpec,
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    base_modifiers: ModifierTotals,
    battle_class: ProjectionBattleClass,
    ship: &OwnedShip,
    pools: &ExactRolePools,
    captain: &OwnedOfficer,
    first: &OwnedOfficer,
    second: &OwnedOfficer,
    projection_cache: &Arc<Mutex<BTreeMap<EffectCacheKey, Option<CombatProjection>>>>,
    best: &Arc<Mutex<Option<OptimizationResult>>>,
    audit: &mut OptimizationAudit,
) -> Result<(), EffectSupportError> {
    let bridge_ids = BTreeSet::from([
        captain.officer_id.as_str(),
        first.officer_id.as_str(),
        second.officer_id.as_str(),
    ]);

    if EXACT_BELOW_DECK_SLOTS == 0 {
        // Below-deck is filled by strength after the bridge search; score bridge-only.
        audit.below_deck_branches_evaluated += 1;
        if let Some(result) = score_full_candidate(
            catalog,
            combat_catalog,
            objective,
            target,
            target_ship,
            player_profile,
            base_modifiers,
            battle_class,
            ship,
            captain,
            first,
            second,
            vec![],
            projection_cache,
            audit,
        )? {
            let mut best_lock = best.lock().unwrap();
            if best_lock
                .as_ref()
                .is_none_or(|b| result_order(&result, b).is_lt())
            {
                *best_lock = Some(result);
            }
        }
    } else {
        let mut candidates = pools
            .below_deck
            .iter()
            .filter(|officer| !bridge_ids.contains(officer.officer_id.as_str()))
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| officer_identity_order(left, right));
        let slots = EXACT_BELOW_DECK_SLOTS;
        enumerate_projected_below_deck_combinations(
            &candidates,
            slots,
            0,
            &mut Vec::new(),
            &mut |selected| {
                audit.below_deck_branches_evaluated += 1;
                let below_deck = selected
                    .iter()
                    .map(|officer| (*officer).clone())
                    .collect::<Vec<_>>();

                if let Some(result) = score_full_candidate(
                    catalog,
                    combat_catalog,
                    objective,
                    target,
                    target_ship,
                    player_profile,
                    base_modifiers,
                    battle_class,
                    ship,
                    captain,
                    first,
                    second,
                    below_deck,
                    projection_cache,
                    audit,
                )? {
                    let mut best_lock = best.lock().unwrap();
                    if best_lock
                        .as_ref()
                        .is_none_or(|b| result_order(&result, b).is_lt())
                    {
                        *best_lock = Some(result);
                    }
                }
                Ok(())
            },
        )?;
    }

    Ok(())
}

fn enumerate_projected_below_deck_combinations<'a>(
    candidates: &[&'a OwnedOfficer],
    slots: usize,
    start: usize,
    selected: &mut Vec<&'a OwnedOfficer>,
    evaluate: &mut impl FnMut(&[&'a OwnedOfficer]) -> Result<(), EffectSupportError>,
) -> Result<(), EffectSupportError> {
    if selected.len() == slots {
        return evaluate(selected);
    }

    let remaining_slots = slots - selected.len();
    let last_start = candidates.len().saturating_sub(remaining_slots);
    for index in start..=last_start {
        selected.push(candidates[index]);
        enumerate_projected_below_deck_combinations(
            candidates,
            slots,
            index + 1,
            selected,
            evaluate,
        )?;
        selected.pop();
    }

    Ok(())
}

fn score_full_candidate(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    target: &TargetSpec,
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    base_modifiers: ModifierTotals,
    battle_class: ProjectionBattleClass,
    ship: &OwnedShip,
    captain: &OwnedOfficer,
    first_bridge: &OwnedOfficer,
    second_bridge: &OwnedOfficer,
    below_deck: Vec<OwnedOfficer>,
    projection_cache: &Arc<Mutex<BTreeMap<EffectCacheKey, Option<CombatProjection>>>>,
    audit: &mut OptimizationAudit,
) -> Result<Option<OptimizationResult>, EffectSupportError> {
    let members = crew_effect_members(captain, first_bridge, second_bridge, &below_deck);
    let context = combat_context_for_candidate(target, battle_class, ship);
    let effects = evaluate_crew_effects(combat_catalog, objective, &members, &context)?;
    let mut crew_modifiers = base_modifiers;
    add_modifier_totals(&mut crew_modifiers, effects.modifiers);
    add_core_stat_threshold_modifiers(
        catalog,
        ship,
        &mut crew_modifiers,
        captain,
        first_bridge,
        second_bridge,
        &below_deck,
    );
    let Some(mut projection) = cached_combat_projection_for_exact_candidate(
        projection_cache,
        audit,
        target_ship,
        player_profile,
        crew_modifiers,
        effects.conditions,
        battle_class,
    ) else {
        return Ok(None);
    };
    let reward_per_kill = reward_per_kill(target, objective, &effects);
    projection.reward_per_kill = reward_per_kill;
    let score = score_projection(objective, reward_per_kill, &projection);

    Ok(Some(OptimizationResult {
        ship: ship.clone(),
        crew: CrewSet {
            captain: captain.clone(),
            officers: vec![first_bridge.clone(), second_bridge.clone()],
            below_deck,
        },
        score,
        score_label: score_label(objective).to_string(),
        projection,
        explanation: vec![
            "exact combat search evaluated this ship's bridge crews exhaustively".to_string(),
            format!(
                "projected hull spent per kill {:.0}",
                projection.hull_spent_per_kill
            ),
        ],
        confidence: "exact".to_string(),
    }))
}

fn cached_combat_projection_for_exact_candidate(
    projection_cache: &Arc<Mutex<BTreeMap<EffectCacheKey, Option<CombatProjection>>>>,
    audit: &mut OptimizationAudit,
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    modifier_totals: ModifierTotals,
    conditions: ConditionProbabilities,
    battle_class: ProjectionBattleClass,
) -> Option<CombatProjection> {
    let cache_key = normalized_effect_cache_key(modifier_totals, conditions);
    let mut cache_lock = projection_cache.lock().unwrap();
    if let Some(cached) = cache_lock.get(&cache_key) {
        audit.projection_cache.hits += 1;
        return *cached;
    }

    audit.projection_cache.misses += 1;
    let computed = combat_projection_for_exact_candidate(
        target_ship,
        player_profile,
        modifier_totals,
        battle_class,
    );
    cache_lock.insert(cache_key, computed);
    computed
}

fn add_core_stat_threshold_modifiers(
    catalog: &StaticCatalog,
    ship: &OwnedShip,
    modifiers: &mut ModifierTotals,
    captain: &OwnedOfficer,
    first_bridge: &OwnedOfficer,
    second_bridge: &OwnedOfficer,
    below_deck: &[OwnedOfficer],
) {
    let core_stats = crew_core_stats(catalog, captain, first_bridge, second_bridge, below_deck);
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
}

#[derive(Debug, Clone, Copy, Default)]
struct CoreStats {
    attack: f64,
    defense: f64,
    health: f64,
}

fn crew_core_stats(
    catalog: &StaticCatalog,
    captain: &OwnedOfficer,
    first_bridge: &OwnedOfficer,
    second_bridge: &OwnedOfficer,
    below_deck: &[OwnedOfficer],
) -> CoreStats {
    let mut stats = CoreStats::default();
    for officer in [captain, first_bridge, second_bridge]
        .into_iter()
        .chain(below_deck.iter())
    {
        let multiplier = officer_core_multiplier(catalog, officer);
        stats.attack += officer.spec.core_attack * multiplier;
        stats.defense += officer.spec.core_defense * multiplier;
        stats.health += officer.spec.core_health * multiplier;
    }
    stats
}

fn officer_core_multiplier(catalog: &StaticCatalog, officer: &OwnedOfficer) -> f64 {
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

fn crew_effect_members<'a>(
    captain: &'a OwnedOfficer,
    first_bridge: &'a OwnedOfficer,
    second_bridge: &'a OwnedOfficer,
    below_deck: &'a [OwnedOfficer],
) -> Vec<CrewMemberEffectInput<'a>> {
    let mut members = vec![
        CrewMemberEffectInput::new(captain, OfficerRole::Captain),
        CrewMemberEffectInput::new(first_bridge, OfficerRole::Bridge),
        CrewMemberEffectInput::new(second_bridge, OfficerRole::Bridge),
    ];
    members.extend(
        below_deck
            .iter()
            .map(|officer| CrewMemberEffectInput::new(officer, OfficerRole::BelowDeck)),
    );
    members
}

/// Raw projected hull outcomes for one specific crew assignment, used by the synced-input battle
/// replay audit. Unlike [`combat_projection_for_exact_candidate`], this does NOT bail when the crew
/// fails to kill the target — the audit needs the projected outcome either way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrewReplayOutcome {
    pub player_initial_hull: i64,
    pub player_final_hull: i64,
    pub target_initial_hull: i64,
    pub target_final_hull: i64,
    pub kill_rounds: u32,
    /// Diagnostics for the incoming (hostile -> player) projection's first round.
    pub incoming_mitigation: f64,
    pub incoming_raw_damage: i64,
    /// Diagnostics for the outgoing (player -> hostile) projection's first round.
    pub outgoing_mitigation: f64,
    /// Total damage the player deals to the hostile in the first projected round.
    pub outgoing_round1_damage: i64,
}

/// Projects one specific (ship, captain, two bridge officers, below-deck) crew against a target
/// using exactly the optimizer's modifier pipeline (research base modifiers + crew ability effects
/// + officer core-stat thresholds) and the synced-linear forward projection. Inputs are all derived
///   from synced config — no captured runtime stats.
#[allow(clippy::too_many_arguments)]
pub fn replay_named_crew_projection(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    base_modifiers: ModifierTotals,
    objective: Objective,
    context: &CombatContext,
    ship: &OwnedShip,
    player_static_ship: &CombatStaticShip,
    captain: &OwnedOfficer,
    first_bridge: &OwnedOfficer,
    second_bridge: &OwnedOfficer,
    below_deck: &[OwnedOfficer],
    target_static_ship: &CombatStaticShip,
    target_modifiers: ModifierTotals,
    battle_class: ProjectionBattleClass,
    battle_type: Option<i64>,
    max_rounds: u32,
) -> Result<CrewReplayOutcome, String> {
    let members = crew_effect_members(captain, first_bridge, second_bridge, below_deck);
    let effects = evaluate_crew_effects(combat_catalog, objective, &members, context)
        .map_err(|error| format!("crew effects unsupported: {error:?}"))?;
    let mut modifiers = base_modifiers;
    add_modifier_totals(&mut modifiers, effects.modifiers);
    add_core_stat_threshold_modifiers(
        catalog,
        ship,
        &mut modifiers,
        captain,
        first_bridge,
        second_bridge,
        below_deck,
    );

    let outgoing = project_single_target_with_context(
        ProjectionRequest {
            attacker: player_static_ship.clone(),
            defender: target_static_ship.clone(),
            attacker_modifiers: modifiers,
            defender_modifiers: target_modifiers,
            max_rounds,
        },
        ProjectionContext {
            battle_class,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type,
        },
    )
    .map_err(|error| format!("outgoing projection failed: {error}"))?;

    // The battle lasts until the target dies; if the crew never kills it within max_rounds, the
    // player takes the full max_rounds of return fire.
    let kill_rounds = if outgoing.defender_final.hull == 0 {
        outgoing
            .rounds
            .last()
            .map(|round| round.round)
            .unwrap_or(1)
            .max(1)
    } else {
        max_rounds
    };
    // Limit incoming rounds for battles where the hostile's catalog stats don't reflect solo combat:
    // - Type 15 (event hunts): hostile never fires back → 0 rounds.
    // - Trillion-HP hostiles (e.g. Xindi-Aquatic 2.57T HP): multi-player event targets; catalog
    //   weapons are group-tuned but the player has near-immunity via faction research. Model 3
    //   rounds of reduced incoming (after NX-01 shot debuff applied via target_modifiers) which
    //   produces ~5% hull damage matching real observations, versus 0 for event-hunts.
    let no_incoming = matches!(battle_type, Some(15));
    let trillion_hp_max_rounds = if outgoing.defender_initial.hull > 1_000_000_000_000 {
        3
    } else {
        kill_rounds
    };
    let incoming = project_single_target_with_context(
        ProjectionRequest {
            attacker: target_static_ship.clone(),
            defender: player_static_ship.clone(),
            attacker_modifiers: target_modifiers,
            defender_modifiers: modifiers,
            max_rounds: if no_incoming {
                0
            } else {
                trillion_hp_max_rounds
            },
        },
        ProjectionContext {
            battle_class,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type,
        },
    )
    .map_err(|error| format!("incoming projection failed: {error}"))?;

    let incoming_first = incoming.rounds.first();
    let outgoing_round1_damage = outgoing
        .rounds
        .iter()
        .take_while(|round| round.round == 1)
        .map(|round| round.shield_damage + round.hull_damage)
        .sum();
    Ok(CrewReplayOutcome {
        player_initial_hull: incoming.defender_initial.hull,
        player_final_hull: incoming.defender_final.hull,
        target_initial_hull: outgoing.defender_initial.hull,
        target_final_hull: outgoing.defender_final.hull,
        kill_rounds,
        incoming_mitigation: incoming_first.map(|round| round.mitigation).unwrap_or(0.0),
        incoming_raw_damage: incoming_first.map(|round| round.raw_damage).unwrap_or(0),
        outgoing_mitigation: outgoing
            .rounds
            .first()
            .map(|round| round.mitigation)
            .unwrap_or(0.0),
        outgoing_round1_damage,
    })
}

fn combat_projection_for_exact_candidate(
    target_ship: &CombatStaticShip,
    player_profile: &PlayerShipProfile,
    modifier_totals: ModifierTotals,
    battle_class: ProjectionBattleClass,
) -> Option<CombatProjection> {
    let outgoing = project_single_target_with_context(
        ProjectionRequest {
            attacker: player_profile.static_ship.clone(),
            defender: target_ship.clone(),
            attacker_modifiers: modifier_totals,
            defender_modifiers: ModifierTotals::default(),
            max_rounds: EXACT_MAX_COMBAT_PROJECTION_ROUNDS,
        },
        ProjectionContext {
            battle_class,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .ok()?;
    if outgoing.defender_final.hull > 0 {
        return None;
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
    .ok()?;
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

    Some(CombatProjection {
        offense,
        defense,
        hull_capacity,
        hull_spent_per_kill,
        kills_per_hull: hull_capacity / hull_spent_per_kill,
        reward_per_kill: 0.0,
        survival_margin: incoming.defender_final.hull as f64,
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

fn reward_per_kill(target: &TargetSpec, objective: Objective, effects: &CrewEffectState) -> f64 {
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill => {
            target.standard_loot * (1.0 + effects.reward.standard_loot)
        }
        Objective::ChestLoot => target.chest_loot * (1.0 + effects.reward.chest_loot),
        Objective::FactionReputation => {
            target.faction_reputation * (1.0 + effects.reward.faction_reputation)
        }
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

fn add_modifier_totals(total: &mut ModifierTotals, addend: ModifierTotals) {
    total.all_damage += addend.all_damage;
    total.shot_count += addend.shot_count;
    total.all_load_speed += addend.all_load_speed;
    total.all_reload_speed += addend.all_reload_speed;
    total.accuracy += addend.accuracy;
    total.armor_piercing += addend.armor_piercing;
    total.shield_piercing += addend.shield_piercing;
    total.dodge += addend.dodge;
    total.armor += addend.armor;
    total.shield += addend.shield;
    total.all_piercing += addend.all_piercing;
    total.all_defense += addend.all_defense;
    total.shield_mitigation += addend.shield_mitigation;
    total.shield_bypass += addend.shield_bypass;
    total.hull_hp += addend.hull_hp;
    total.shield_hp += addend.shield_hp;
    total.hull_hp_flat += addend.hull_hp_flat;
    total.shield_hp_flat += addend.shield_hp_flat;
    total.all_damage_flat += addend.all_damage_flat;
    total.all_defense_flat += addend.all_defense_flat;
    total.all_piercing_flat += addend.all_piercing_flat;
    total.crit_chance += addend.crit_chance;
    total.crit_modifier += addend.crit_modifier;
    total.shield_repair += addend.shield_repair;
    total.hull_repair += addend.hull_repair;
    total.officer_attack += addend.officer_attack;
    total.officer_defense += addend.officer_defense;
    total.officer_health += addend.officer_health;
    total.officer_all += addend.officer_all;
    total.wave_defense_damage += addend.wave_defense_damage;
    total.shield_regen_time += addend.shield_regen_time;
    total.isolytic_damage += addend.isolytic_damage;
    total.isolytic_defense += addend.isolytic_defense;
    total.apex_barrier += addend.apex_barrier;
    total.hyperthermic_stabilizer += addend.hyperthermic_stabilizer;
    total.hyperthermic_decay += addend.hyperthermic_decay;
}

fn push_result(results: &mut Vec<OptimizationResult>, result: OptimizationResult) {
    results.push(result);
    results.sort_by(result_order);
}

fn unavailable_report(
    request: OptimizationRequest,
    target: Option<TargetSpec>,
    missing_inputs: Vec<String>,
    warnings: Vec<String>,
    mut audit: OptimizationAudit,
    started: Instant,
) -> OptimizationReport {
    finalize_audit(&mut audit, started);
    OptimizationReport {
        request,
        target,
        results: Vec::new(),
        warnings,
        missing_inputs,
        audit: Some(audit),
    }
}

fn finalize_audit(audit: &mut OptimizationAudit, started: Instant) {
    audit.elapsed_ms = started.elapsed().as_millis();
    audit.advisory_threshold_crossed = advisory_threshold_crossed(audit.elapsed_ms);
    if audit.advisory_threshold_crossed
        && !audit
            .notes
            .iter()
            .any(|note| note == "exact crew search exceeded 15s target")
    {
        audit
            .notes
            .push("exact crew search exceeded 15s target".to_string());
    }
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

fn result_order(left: &OptimizationResult, right: &OptimizationResult) -> Ordering {
    right
        .score
        .total_cmp(&left.score)
        .then_with(|| left.ship.ship_id.cmp(&right.ship.ship_id))
        .then_with(|| {
            left.crew
                .captain
                .officer_id
                .cmp(&right.crew.captain.officer_id)
        })
        .then_with(|| {
            left.crew
                .officers
                .iter()
                .map(|officer| officer.officer_id.as_str())
                .cmp(
                    right
                        .crew
                        .officers
                        .iter()
                        .map(|officer| officer.officer_id.as_str()),
                )
        })
        .then_with(|| {
            left.crew
                .below_deck
                .iter()
                .map(|officer| officer.officer_id.as_str())
                .cmp(
                    right
                        .crew
                        .below_deck
                        .iter()
                        .map(|officer| officer.officer_id.as_str()),
                )
        })
}

pub fn exact_role_pools(officers: &[OwnedOfficer], _objective: Objective) -> ExactRolePools {
    let mut captains = officers
        .iter()
        .filter(|officer| captain_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut bridge = officers
        .iter()
        .filter(|officer| bridge_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut below_deck = officers
        .iter()
        .filter(|officer| below_deck_slot_eligible(officer))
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

fn supported_exact_role_pools(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    officers: &[OwnedOfficer],
    warnings: &mut Vec<String>,
) -> ExactRolePools {
    let mut pools = exact_role_pools(officers, objective);
    pools.captains = filter_supported_officers(
        combat_catalog,
        objective,
        OfficerRole::Captain,
        pools.captains,
        warnings,
    );
    pools.bridge = filter_supported_officers(
        combat_catalog,
        objective,
        OfficerRole::Bridge,
        pools.bridge,
        warnings,
    );
    pools.below_deck = filter_supported_officers(
        combat_catalog,
        objective,
        OfficerRole::BelowDeck,
        pools.below_deck,
        warnings,
    );
    pools
}

fn filter_supported_officers(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    role: OfficerRole,
    officers: Vec<OwnedOfficer>,
    warnings: &mut Vec<String>,
) -> Vec<OwnedOfficer> {
    officers
        .into_iter()
        .filter(|officer| {
            let members = [CrewMemberEffectInput::new(officer, role)];
            match evaluate_crew_effects(combat_catalog, objective, &members, &CombatContext::default()) {
                Ok(_) => true,
                Err(error) => {
                    warnings.push(format!(
                        "dropping {} officer {} ({}) from exact search: unsupported officer effect: {}",
                        role_label(role),
                        officer.display_name,
                        officer.officer_id,
                        error
                    ));
                    false
                }
            }
        })
        .collect()
}

fn role_label(role: OfficerRole) -> &'static str {
    match role {
        OfficerRole::Captain => "captain",
        OfficerRole::Bridge => "bridge",
        OfficerRole::BelowDeck => "below-deck",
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
    branches_pruned: usize,
}

impl<'a> BelowDeckSearchState<'a> {
    fn new(input: BelowDeckSearchInput<'a>) -> Self {
        Self {
            input,
            best_officers: None,
            best_score: None,
            branches_evaluated: 0,
            branches_pruned: 0,
        }
    }

    fn score_selected(&self, selected: &[&OwnedOfficer]) -> Result<f64, EffectSupportError> {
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

        let effects = evaluate_crew_effects(
            self.input.combat_catalog,
            self.input.objective,
            &members,
            &self.input.context,
        )?;
        Ok(effect_bound_score(self.input.objective, &effects))
    }

    fn evaluate(&mut self, selected: &[&OwnedOfficer]) -> Result<(), EffectSupportError> {
        let score = self.score_selected(selected)?;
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
    if search.best_score.is_some()
        && remaining_candidates_have_static_only_bound(
            search.input.combat_catalog,
            candidates,
            start,
        )
    {
        let current_score = search.score_selected(selected)?;
        let optimistic_score = optimistic_remaining_score(
            search.input.objective,
            current_score,
            candidates,
            start,
            remaining_slots,
        );
        if search
            .best_score
            .is_some_and(|best_score| optimistic_score < best_score)
        {
            search.branches_pruned += 1;
            return Ok(());
        }
    }

    let last_start = candidates.len().saturating_sub(remaining_slots);
    for index in start..=last_start {
        selected.push(candidates[index]);
        enumerate_below_deck_combinations(candidates, slots, index + 1, selected, search)?;
        selected.pop();
    }

    Ok(())
}

fn remaining_candidates_have_static_only_bound(
    _combat_catalog: &CombatStaticCatalog,
    candidates: &[&OwnedOfficer],
    start: usize,
) -> bool {
    candidates[start..]
        .iter()
        .all(|officer| officer.spec.below_deck_ability_id.is_none())
}

fn optimistic_remaining_score(
    objective: Objective,
    current_score: f64,
    candidates: &[&OwnedOfficer],
    start: usize,
    slots_left: usize,
) -> f64 {
    let mut bonuses = candidates[start..]
        .iter()
        .map(|officer| {
            officer.spec.attack_bonus.max(0.0)
                + officer.spec.defense_bonus.max(0.0)
                + officer
                    .spec
                    .max_loot_bonus()
                    .max(officer.spec.max_captain_loot_bonus())
                    .max(0.0)
                + officer.spec.max_rep_bonus().max(0.0)
                + officer.spec.core_attack.max(0.0)
                + officer.spec.core_defense.max(0.0)
                + officer.spec.core_health.max(0.0)
        })
        .collect::<Vec<_>>();
    bonuses.sort_by(|left, right| right.total_cmp(left));
    let remaining = bonuses.into_iter().take(slots_left).sum::<f64>();
    match objective {
        Objective::KillsPerHull => current_score + remaining,
        _ => current_score + remaining,
    }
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
    projection_sources: &ProjectionSources,
) -> Vec<ExactShipCandidate> {
    // Build hull-HP-based strength from the combat catalog (tier+level accurate).
    // Falls back to the static-catalog heuristic for ships not in projection sources.
    let combat_hull_hp: BTreeMap<&str, f64> = projection_sources
        .player_ships
        .iter()
        .map(|ps| {
            let total_hp = ps.static_ship.base.hull_hp
                + ps.static_ship
                    .components
                    .iter()
                    .map(|c| c.stats.hull_hp)
                    .sum::<f64>();
            (ps.player_ship_id.as_str(), total_hp)
        })
        .collect();
    let hard_counter_ids = hard_counter_ship_ids(target);
    let has_owned_hard_counter = !hard_counter_ids.is_empty()
        && profile
            .owned_ships
            .iter()
            .any(|ship| hard_counter_ids.iter().any(|id| id == &ship.spec.id));

    let effective_strength = |ship: &OwnedShip| -> f64 {
        combat_hull_hp
            .get(ship.ship_id.as_str())
            .copied()
            .unwrap_or_else(|| ship_strength(ship))
    };

    let mut candidates = Vec::new();

    // Hard counter is included as one candidate but never the only one — a
    // much stronger ship without the bonus may still produce a better result.
    if has_owned_hard_counter {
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
            candidates.push(ExactShipCandidate {
                ship,
                reason: SearchedShipReason::HardCounter,
            });
        }
    }

    if let Some(ship) = strongest_ship_by(profile.owned_ships.iter(), &effective_strength) {
        if !candidates
            .iter()
            .any(|candidate| candidate.ship.ship_id == ship.ship_id)
        {
            candidates.push(ExactShipCandidate {
                ship,
                reason: SearchedShipReason::StrongestOverall,
            });
        }
    }

    if let Some(ship) = strongest_ship_by(
        profile
            .owned_ships
            .iter()
            .filter(|ship| wins_triangle(&ship.spec.hull_type, &target.hull_type)),
        &effective_strength,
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

    // Always evaluate top ships by strength up to EXACT_MAX_COMBAT_SHIP_CANDIDATES.
    let mut ranked: Vec<_> = profile.owned_ships.to_vec();
    ranked.sort_by(|left, right| {
        effective_strength(right)
            .total_cmp(&effective_strength(left))
            .then_with(|| left.spec.display_name.cmp(&right.spec.display_name))
            .then_with(|| left.ship_id.cmp(&right.ship_id))
    });
    ranked.truncate(EXACT_MAX_COMBAT_SHIP_CANDIDATES);
    for ship in ranked {
        if !candidates
            .iter()
            .any(|candidate| candidate.ship.ship_id == ship.ship_id)
        {
            candidates.push(ExactShipCandidate {
                ship,
                reason: SearchedShipReason::StrongestOverall,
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

fn strongest_ship_by<'a>(
    ships: impl Iterator<Item = &'a OwnedShip>,
    strength: &impl Fn(&OwnedShip) -> f64,
) -> Option<OwnedShip> {
    ships.cloned().max_by(|left, right| {
        strength(left)
            .total_cmp(&strength(right))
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

fn combat_context_for_candidate(
    target: &TargetSpec,
    battle_class: ProjectionBattleClass,
    ship: &OwnedShip,
) -> CombatContext {
    let combat_type = match battle_class {
        ProjectionBattleClass::WaveDefense => CombatType::WaveDefense,
        ProjectionBattleClass::Armada => {
            let name = format!("{} {}", target.family_name, target.display_name).to_lowercase();
            if name.contains("solo") {
                CombatType::SoloArmada
            } else {
                CombatType::GroupArmada
            }
        }
        ProjectionBattleClass::StandardHostile | ProjectionBattleClass::Other => {
            // hull_type "armada" can appear when target_class is empty
            if target.hull_type.trim() == "armada" {
                let name = format!("{} {}", target.family_name, target.display_name).to_lowercase();
                if name.contains("solo") {
                    CombatType::SoloArmada
                } else {
                    CombatType::GroupArmada
                }
            } else {
                CombatType::Hostile
            }
        }
    };
    CombatContext {
        combat_type,
        self_ship_class: hull_type_to_ship_class(&ship.spec.hull_type),
        enemy_ship_class: hull_type_to_ship_class(&target.hull_type),
        enemy_faction_id: if target.faction_filter_id.is_empty() {
            None
        } else {
            Some(target.faction_filter_id.clone())
        },
        is_attacking: true,
    }
}

fn hull_type_to_ship_class(hull_type: &str) -> Option<ShipClass> {
    match hull_type.trim() {
        "explorer" => Some(ShipClass::Explorer),
        "interceptor" => Some(ShipClass::Interceptor),
        "battleship" => Some(ShipClass::Battleship),
        "survey" => Some(ShipClass::Survey),
        _ => None,
    }
}
