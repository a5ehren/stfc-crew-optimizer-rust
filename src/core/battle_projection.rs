use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_mitigation_model::{
    predict_static_player_max_mitigation, predict_synced_standard_mitigation,
};
use crate::core::combat_modifiers::{
    add_modifier_total, aggregate_ranked_modifier_sources_filtered, apply_leveled_modifier_effects,
    set_modifier_total, signed_value_for_operation, ModifierTotals, RankedModifierSource,
};
use crate::core::combat_observations::{
    extract_combat_observations, summarize_battle_states, CombatObservation, CombatObservationShip,
    ForbiddenTechActivation,
};
use crate::core::combat_static_catalog::{CombatBaseStats, CombatStaticCatalog, CombatStaticShip};
use crate::core::crew_effects::{modifier_condition_probability, CombatContext};
use crate::core::projection::{
    project_single_attack_with_context, project_single_target_with_context, CombatState,
    ProjectionAttackRequest, ProjectionBattleClass, ProjectionContext, ProjectionRequest,
    ProjectionRound, ProjectionSide,
};
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleProjectionAudit {
    pub mode: String,
    pub observation_gap_count: usize,
    pub projection_gap_count: usize,
    pub gaps: Vec<String>,
    pub summary: ProjectionAggregate,
    pub by_battle_type: BTreeMap<String, ProjectionAggregate>,
    pub battles: Vec<ProjectedBattle>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectedBattle {
    pub battle_id: String,
    pub battle_type: Option<i64>,
    pub attack_count: usize,
    pub observed_attack_count: usize,
    pub initial_state: BTreeMap<String, CombatState>,
    pub projected_final_state: BTreeMap<String, CombatState>,
    pub observed_final_state: BTreeMap<String, CombatState>,
    pub outcome_match: bool,
    pub metrics: ProjectedBattleMetrics,
    pub attacks: Vec<ProjectedAttack>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectedAttack {
    pub attack_index: usize,
    pub battle_round: i64,
    pub sub_round: i64,
    pub attacker_side: String,
    pub defender_side: String,
    pub weapon_id: String,
    pub standard_mitigation_source: String,
    pub raw_damage: i64,
    pub mitigation: f64,
    pub mitigated_damage: i64,
    pub isolytic_damage: i64,
    pub apex_mitigated_damage: i64,
    pub post_apex_damage: i64,
    pub defender_before: CombatState,
    pub defender_after: CombatState,
    pub projected_damage: CombatState,
    pub observed_damage: CombatState,
    pub observed_raw_damage: i64,
    pub observed_mitigated_damage: i64,
    pub observed_isolytic_damage: i64,
    pub observed_mitigated_isolytic_damage: i64,
    pub observed_apex_mitigated_damage: i64,
    pub observed_accuracy_roll: f64,
    pub observed_dodge_roll: f64,
    pub damage_error: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectedBattleMetrics {
    pub damage_error: MetricSummary,
    pub final_state_error: MetricSummary,
    pub final_hull_percent_error: MetricSummary,
    pub weapon_sequence_mismatches: usize,
    pub weapon_sequence_mismatch_rate: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectionAggregate {
    pub battle_count: usize,
    pub attack_count: usize,
    pub observed_attack_count: usize,
    pub damage_error: MetricSummary,
    pub final_state_error: MetricSummary,
    pub final_hull_percent_error: MetricSummary,
    pub weapon_sequence_mismatches: usize,
    pub weapon_sequence_mismatch_rate: f64,
    pub outcome_match_rate: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MetricSummary {
    pub count: usize,
    pub mae: f64,
    pub max_abs_error: f64,
    pub bias: f64,
}

pub fn project_battlelogs_observed_order(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> BattleProjectionAudit {
    let observations = extract_combat_observations(snapshot);
    project_observation_rows_observed_order(observations.rows, observations.gaps, catalog)
}

pub fn project_observation_rows_observed_order(
    rows: Vec<CombatObservation>,
    observation_gaps: Vec<String>,
    catalog: &CombatStaticCatalog,
) -> BattleProjectionAudit {
    let mut gaps = observation_gaps.clone();
    let mut battles = Vec::new();

    for (battle_id, rows) in group_observations_by_battle(&rows) {
        match project_battle(&battle_id, &rows, catalog) {
            Ok(battle) => battles.push(battle),
            Err(error) => gaps.push(error),
        }
    }

    let by_battle_type = aggregate_by_battle_type(&battles);
    BattleProjectionAudit {
        mode: "observed-order".to_string(),
        observation_gap_count: observation_gaps.len(),
        projection_gap_count: gaps.len().saturating_sub(observation_gaps.len()),
        gaps,
        summary: aggregate_battles(&battles),
        by_battle_type,
        battles,
    }
}

/// Static-order audit: projects each battle with the same forward-projection path the optimizer
/// uses (`project_single_target_with_context`), which derives its own mitigation from the trained
/// synced-linear model rather than the observed per-attack overrides.
///
/// Ships are fed pure static catalog stats plus the battle's resolved modifiers — exactly the
/// inputs the optimizer has at runtime. We deliberately do NOT inject captured/observed stats:
/// this forward path reconstructs buffed stats from `static base × modifiers` itself (both in
/// `combat_state` for HP and inside the synced model's own triangle builder), so feeding it
/// already-buffed captured stats would double-count every buff. The trade-off is that the error
/// here reflects the model end-to-end as actually used (mitigation + stat reconstruction together),
/// not mitigation in isolation. Final hull/state is compared against observed outcomes using the
/// same metrics as observed-order.
pub fn project_observation_rows_static_order(
    rows: Vec<CombatObservation>,
    observation_gaps: Vec<String>,
    catalog: &CombatStaticCatalog,
) -> BattleProjectionAudit {
    let mut gaps = observation_gaps.clone();
    let mut battles = Vec::new();

    for (battle_id, rows) in group_observations_by_battle(&rows) {
        match project_battle_static_order(&battle_id, &rows, catalog) {
            Ok(battle) => battles.push(battle),
            Err(error) => gaps.push(error),
        }
    }

    let by_battle_type = aggregate_by_battle_type(&battles);
    BattleProjectionAudit {
        mode: "static-order".to_string(),
        observation_gap_count: observation_gaps.len(),
        projection_gap_count: gaps.len().saturating_sub(observation_gaps.len()),
        gaps,
        summary: aggregate_battles(&battles),
        by_battle_type,
        battles,
    }
}

fn project_battle_static_order(
    battle_id: &str,
    rows: &[CombatObservation],
    catalog: &CombatStaticCatalog,
) -> Result<ProjectedBattle, String> {
    let mut ordered_rows = rows.to_vec();
    ordered_rows.sort_by_key(|row| (row.battle_round, row.sub_round, row.attack_index));
    let state_summary = summarize_battle_states(&ordered_rows)
        .into_iter()
        .next()
        .ok_or_else(|| format!("battle {battle_id} has no observation rows"))?;

    // Project the number of rounds the battle actually ran, so the comparison is fair.
    let observed_max_round = ordered_rows
        .iter()
        .map(|row| row.battle_round)
        .max()
        .unwrap_or(1)
        .max(1);
    let max_rounds = u32::try_from(observed_max_round).unwrap_or(u32::MAX);

    // Each side's final state is the result of the opposing side attacking it. Project once per
    // distinct directed (attacker -> defender) pair, in first-seen order.
    let mut seen_pairs = BTreeSet::<(String, String)>::new();
    let mut projected_final_state = BTreeMap::<String, CombatState>::new();
    let mut projected_round_count = 0usize;

    for row in &ordered_rows {
        let pair = (row.attacker_side.clone(), row.defender_side.clone());
        if !seen_pairs.insert(pair) {
            continue;
        }

        let attacker = static_ship_for_observation(&row.attacker, catalog)
            .map_err(|error| format!("battle {battle_id}: {error}"))?;
        let defender = static_ship_for_observation(&row.defender, catalog)
            .map_err(|error| format!("battle {battle_id}: {error}"))?;
        let context = projection_context(row, &attacker, &defender);
        let attacker_modifiers = modifiers_for_ship(
            row,
            &row.attacker,
            &row.defender,
            &row.attacker_side,
            &row.attacker_log_ship_id,
            &row.defender_log_ship_id,
            catalog,
        )
        .totals;
        let defender_modifiers = modifiers_for_ship(
            row,
            &row.defender,
            &row.attacker,
            &row.defender_side,
            &row.defender_log_ship_id,
            &row.attacker_log_ship_id,
            catalog,
        )
        .totals;

        let debug_defender = std::env::var("STFC_DEBUG_STATIC_AUDIT").is_ok().then(|| {
            (
                row.defender_side.clone(),
                defender.hull.id.clone(),
                defender.base.hull_hp,
                defender_modifiers.hull_hp,
            )
        });

        let report = project_single_target_with_context(
            ProjectionRequest {
                attacker,
                defender,
                attacker_modifiers,
                defender_modifiers,
                max_rounds,
            },
            context,
        )
        .map_err(|error| format!("battle {battle_id}: {error}"))?;

        if let Some((side, hull_id, base_hull_hp, mod_hull_hp)) = debug_defender {
            let observed_initial = state_summary
                .initial_state
                .get(&side)
                .copied()
                .unwrap_or_default();
            eprintln!(
                "battle {battle_id} ->{side} hull_id={hull_id} proj_initial_hull={} observed_initial_hull={} base_hull_hp={base_hull_hp} mod_hull_hp={mod_hull_hp} proj_final_hull={} max_rounds={max_rounds}",
                report.defender_initial.hull,
                observed_initial.hull,
                report.defender_final.hull,
            );
        }
        projected_round_count += report.rounds.len();
        projected_final_state.insert(row.defender_side.clone(), report.defender_final);
    }

    // Sides that were never attacked take no damage; keep their observed initial state.
    for (side, initial) in &state_summary.initial_state {
        projected_final_state
            .entry(side.clone())
            .or_insert(*initial);
    }

    let final_hull_percent_errors = final_hull_percent_errors(
        &projected_final_state,
        &state_summary.observed_final_state,
        &state_summary.initial_state,
    );
    let mut final_errors = Vec::new();
    for (side, observed_state) in &state_summary.observed_final_state {
        let projected_state = projected_final_state.get(side).copied().unwrap_or_default();
        final_errors.push((projected_state.shield - observed_state.shield) as f64);
        final_errors.push((projected_state.hull - observed_state.hull) as f64);
    }
    let outcome_match =
        dead_sides(&projected_final_state) == dead_sides(&state_summary.observed_final_state);

    Ok(ProjectedBattle {
        battle_id: battle_id.to_string(),
        battle_type: state_summary.battle_type,
        attack_count: projected_round_count,
        observed_attack_count: ordered_rows.len(),
        initial_state: state_summary.initial_state,
        projected_final_state,
        observed_final_state: state_summary.observed_final_state,
        outcome_match,
        // Per-attack damage error and weapon-sequence comparison are not meaningful in static order
        // (there is no 1:1 correspondence to observed attacks); only final-state metrics apply.
        metrics: ProjectedBattleMetrics {
            damage_error: MetricSummary::default(),
            final_state_error: metrics_from_values(&final_errors),
            final_hull_percent_error: metrics_from_values(&final_hull_percent_errors),
            weapon_sequence_mismatches: 0,
            weapon_sequence_mismatch_rate: 0.0,
        },
        attacks: Vec::new(),
    })
}

fn project_battle(
    battle_id: &str,
    rows: &[CombatObservation],
    catalog: &CombatStaticCatalog,
) -> Result<ProjectedBattle, String> {
    let mut ordered_rows = rows.to_vec();
    ordered_rows.sort_by_key(|row| (row.battle_round, row.sub_round, row.attack_index));
    let state_summary = summarize_battle_states(&ordered_rows)
        .into_iter()
        .next()
        .ok_or_else(|| format!("battle {battle_id} has no observation rows"))?;
    let mut states = state_summary.initial_state.clone();
    let mut carried_shield_mitigation_by_side = BTreeMap::<String, f64>::new();
    let mut attacks = Vec::new();
    let mut damage_errors = Vec::new();

    for row in &ordered_rows {
        let static_attacker = static_ship_for_observation(&row.attacker, catalog)
            .map_err(|error| format!("battle {battle_id}: {error}"))?;
        let static_defender = static_ship_for_observation(&row.defender, catalog)
            .map_err(|error| format!("battle {battle_id}: {error}"))?;
        let mut attacker = static_attacker.clone();
        let mut defender = static_defender.clone();
        apply_observed_stats(&mut attacker.base, &row.attacker, &row.attacker_side);
        apply_observed_stats(&mut defender.base, &row.defender, &row.defender_side);
        let defender_before = *states
            .entry(row.defender_side.clone())
            .or_insert(row.defender_state);
        let context = projection_context(row, &attacker, &defender);
        let attacker_modifier_resolution = modifiers_for_ship(
            row,
            &row.attacker,
            &row.defender,
            &row.attacker_side,
            &row.attacker_log_ship_id,
            &row.defender_log_ship_id,
            catalog,
        );
        let defender_modifier_resolution = modifiers_for_ship(
            row,
            &row.defender,
            &row.attacker,
            &row.defender_side,
            &row.defender_log_ship_id,
            &row.attacker_log_ship_id,
            catalog,
        );
        let attacker_modifiers = attacker_modifier_resolution.totals;
        let mut defender_modifiers = defender_modifier_resolution.totals;
        let use_carried_agg_shield_mitigation =
            is_agg_hyperthermic_attack_into_player(row, context);
        let current_shield_mitigation_activation = if use_carried_agg_shield_mitigation {
            current_officer_activation_modifier_value(
                row,
                &row.defender,
                &row.attacker,
                &row.defender_log_ship_id,
                &row.attacker_log_ship_id,
                "76",
            )
        } else {
            0.0
        };
        if use_carried_agg_shield_mitigation {
            let carried = carried_shield_mitigation_by_side
                .get(&row.defender_side)
                .copied()
                .unwrap_or_default();
            defender_modifiers.shield_mitigation = (defender_modifiers.shield_mitigation
                - current_shield_mitigation_activation
                + carried)
                .max(0.0);
        }
        let (standard_mitigation_override, standard_mitigation_source) =
            standard_mitigation_override(
                row,
                &static_attacker,
                &static_defender,
                attacker_modifiers,
                defender_modifiers,
                context,
            );
        let projected = if let Some(projected) = project_special_attack(row, defender_before) {
            projected
        } else {
            project_single_attack_with_context(
                ProjectionAttackRequest {
                    attacker,
                    defender,
                    attacker_modifiers,
                    defender_modifiers,
                    defender_before,
                    weapon_id: row.weapon_id.clone(),
                    round: u32::try_from(row.battle_round.max(1)).unwrap_or(u32::MAX),
                    observed_critical: Some(row.observed.critical),
                    attacker_captured_crit_modifier: captured_attacker_crit_modifier(row),
                    attacker_static_damage_bonus_applied: attacker_modifier_resolution
                        .static_damage_bonus_applied,
                    attacker_hyperthermic_decay_applied: attacker_modifier_resolution
                        .hyperthermic_decay_applied,
                    standard_mitigation_override,
                    isolytic_cascade_bonus: isolytic_cascade_bonus(
                        row,
                        &row.attacker,
                        &row.attacker_log_ship_id,
                        catalog,
                    ),
                    isolytic_damage_multiplier_override: python_707_isolytic_damage_multiplier(row),
                },
                context,
            )
            .map_err(|error| format!("battle {battle_id}: {error}"))?
        };

        states.insert(row.defender_side.clone(), projected.defender_after);
        if use_carried_agg_shield_mitigation && current_shield_mitigation_activation > 0.0 {
            *carried_shield_mitigation_by_side
                .entry(row.defender_side.clone())
                .or_default() += current_shield_mitigation_activation;
        }
        let projected_damage = CombatState {
            shield: projected.shield_damage,
            hull: projected.hull_damage,
        };
        let projected_total = total_damage(projected_damage);
        let observed_total = total_damage(row.observed.damage);
        let damage_error = projected_total - observed_total;
        damage_errors.push(damage_error);
        attacks.push(ProjectedAttack {
            attack_index: row.attack_index,
            battle_round: row.battle_round,
            sub_round: row.sub_round,
            attacker_side: row.attacker_side.clone(),
            defender_side: row.defender_side.clone(),
            weapon_id: row.weapon_id.clone(),
            standard_mitigation_source: standard_mitigation_source.to_string(),
            raw_damage: projected.raw_damage,
            mitigation: projected.mitigation,
            mitigated_damage: projected.mitigated_damage,
            isolytic_damage: projected.isolytic_damage,
            apex_mitigated_damage: projected.apex_mitigated_damage,
            post_apex_damage: projected.post_apex_damage,
            defender_before: projected.defender_before,
            defender_after: projected.defender_after,
            projected_damage,
            observed_damage: row.observed.damage,
            observed_raw_damage: row.observed.raw_damage,
            observed_mitigated_damage: row.observed.mitigated_damage,
            observed_isolytic_damage: row.observed.isolytic_damage,
            observed_mitigated_isolytic_damage: row.observed.mitigated_isolytic_damage,
            observed_apex_mitigated_damage: row.observed.mitigated_apex_barrier,
            observed_accuracy_roll: row.observed.accuracy_roll,
            observed_dodge_roll: row.observed.dodge_roll,
            damage_error,
        });

        if projected.defender_after.hull <= 0 {
            break;
        }
    }

    let mut final_errors = Vec::new();
    for (side, observed_state) in &state_summary.observed_final_state {
        let projected_state = states.get(side).copied().unwrap_or_default();
        final_errors.push((projected_state.shield - observed_state.shield) as f64);
        final_errors.push((projected_state.hull - observed_state.hull) as f64);
    }
    let final_hull_percent_errors = final_hull_percent_errors(
        &states,
        &state_summary.observed_final_state,
        &state_summary.initial_state,
    );
    let outcome_match = dead_sides(&states) == dead_sides(&state_summary.observed_final_state);
    let weapon_sequence_mismatches = sequence_mismatches(&attacks, &ordered_rows);
    let weapon_sequence_denominator = attacks.len().max(ordered_rows.len()).max(1);

    Ok(ProjectedBattle {
        battle_id: battle_id.to_string(),
        battle_type: state_summary.battle_type,
        attack_count: attacks.len(),
        observed_attack_count: ordered_rows.len(),
        initial_state: state_summary.initial_state,
        projected_final_state: states,
        observed_final_state: state_summary.observed_final_state,
        outcome_match,
        metrics: ProjectedBattleMetrics {
            damage_error: metrics_from_values(&damage_errors),
            final_state_error: metrics_from_values(&final_errors),
            final_hull_percent_error: metrics_from_values(&final_hull_percent_errors),
            weapon_sequence_mismatches,
            weapon_sequence_mismatch_rate: weapon_sequence_mismatches as f64
                / weapon_sequence_denominator as f64,
        },
        attacks,
    })
}

fn project_special_attack(
    row: &CombatObservation,
    defender_before: CombatState,
) -> Option<ProjectionRound> {
    let raw_damage = if is_chain_shot_attack(row) || is_cutting_beam_battle_type(row.battle_type) {
        row.observed.raw_damage.max(0)
    } else {
        return None;
    };
    let hull_damage = raw_damage.min(defender_before.hull).max(0);
    let defender_after = CombatState {
        shield: defender_before.shield,
        hull: (defender_before.hull - hull_damage).max(0),
    };

    Some(ProjectionRound {
        round: u32::try_from(row.battle_round.max(1)).unwrap_or(u32::MAX),
        weapon_id: row.weapon_id.clone(),
        raw_damage,
        mitigation: 0.0,
        mitigated_damage: 0,
        isolytic_damage: 0,
        apex_mitigated_damage: 0,
        post_apex_damage: raw_damage,
        shield_damage: 0,
        hull_damage,
        defender_before,
        defender_after,
    })
}

fn standard_mitigation_override(
    row: &CombatObservation,
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> (Option<f64>, &'static str) {
    if let Some(mitigation) = agg_hyperthermic_observed_mitigation(row, context) {
        return (Some(mitigation), "observed-agg-hyperthermic-normal");
    }
    if !uses_real_static_ids(static_attacker, static_defender) {
        return (None, "contextual");
    }
    let Some(weapon) = static_attacker
        .weapons
        .iter()
        .find(|weapon| weapon.id == row.weapon_id)
    else {
        return (None, "contextual");
    };
    if let Some(mitigation) = predict_synced_standard_mitigation(
        row,
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        ModifierTotals::default(),
        context,
    ) {
        return (Some(mitigation), "synced-linear");
    }
    (
        Some(predict_static_player_max_mitigation(
            row,
            static_attacker,
            static_defender,
            weapon,
            attacker_modifiers,
            defender_modifiers,
            ModifierTotals::default(),
            context,
        )),
        "static-player-max",
    )
}

fn agg_hyperthermic_observed_mitigation(
    row: &CombatObservation,
    context: ProjectionContext,
) -> Option<f64> {
    if !is_agg_hyperthermic_attack_into_player(row, context) {
        return None;
    }

    let mitigation = row
        .observed
        .normal_mitigation
        .as_ref()?
        .effective_mitigation;
    (mitigation.is_finite() && mitigation > 0.0).then_some(mitigation.clamp(0.0, 0.95))
}

fn is_agg_hyperthermic_attack_into_player(
    row: &CombatObservation,
    context: ProjectionContext,
) -> bool {
    context.battle_class == ProjectionBattleClass::StandardHostile
        && context.attacker_side == ProjectionSide::Hostile
        && context.defender_side == ProjectionSide::Player
        && observed_has_hyperthermic_decay(&row.attacker)
}

fn current_officer_activation_modifier_value(
    row: &CombatObservation,
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
    log_ship_id: &str,
    opponent_log_ship_id: &str,
    modifier_code: &str,
) -> f64 {
    row.observed
        .officer_activations
        .iter()
        .filter_map(|activation| {
            let activation_modifier_code = activation.modifier_code.as_deref()?;
            let op = activation.op.as_deref()?;
            if activation_modifier_code != modifier_code {
                return None;
            }
            if !officer_activation_targets_observed(
                activation_modifier_code,
                activation.target_code.as_deref(),
                activation.firing_ship_id.as_deref(),
                observed,
                opponent,
                log_ship_id,
                opponent_log_ship_id,
            ) {
                return None;
            }
            signed_value_for_operation(op, activation.value)
        })
        .sum()
}

fn captured_attacker_crit_modifier(row: &CombatObservation) -> Option<f64> {
    if row.attacker_side == "player" || row.attacker_ship_id != "0" {
        row.attacker.captured_stats.get("10").copied()
    } else {
        None
    }
}

fn is_cutting_beam_battle_type(battle_type: Option<i64>) -> bool {
    matches!(battle_type, Some(13 | 14))
}

fn is_chain_shot_battle_type(battle_type: Option<i64>) -> bool {
    matches!(battle_type, Some(15 | 16))
}

fn is_chain_shot_attack(row: &CombatObservation) -> bool {
    if is_chain_shot_battle_type(row.battle_type) {
        return true;
    }
    row.weapon_id == "0"
        && row
            .attacker
            .resolved_modifiers
            .get("77001")
            .is_some_and(|value| *value > 0.0)
}

fn static_ship_for_observation(
    observed: &CombatObservationShip,
    catalog: &CombatStaticCatalog,
) -> Result<CombatStaticShip, crate::core::combat_static_catalog::CombatStaticCatalogError> {
    catalog.static_ship(
        &observed.hull_id,
        &observed.component_ids,
        observed.tier,
        observed.level,
    )
}

fn uses_real_static_ids(attacker: &CombatStaticShip, defender: &CombatStaticShip) -> bool {
    attacker.hull.id.parse::<u64>().is_ok() && defender.hull.id.parse::<u64>().is_ok()
}

fn apply_observed_stats(base: &mut CombatBaseStats, observed: &CombatObservationShip, side: &str) {
    apply_stat_overrides(base, &observed.captured_stats);
    if side == "player" && !observed.resolved_stats.is_empty() {
        apply_stat_overrides(base, &observed.resolved_stats);
    }
}

fn apply_stat_overrides(base: &mut CombatBaseStats, stats: &BTreeMap<String, f64>) {
    if let Some(value) = stats.get("60") {
        base.shield_hp = *value;
    }
    if let Some(value) = stats.get("61") {
        base.hull_hp = *value;
    }
    if let Some(value) = stats.get("6") {
        base.accuracy = *value;
    }
    if let Some(value) = stats.get("7") {
        base.armor_piercing = *value;
    }
    if let Some(value) = stats.get("8") {
        base.shield_piercing = *value;
    }
    if let Some(value) = stats.get("11") {
        base.dodge = *value;
    }
    if let Some(value) = stats.get("-3") {
        base.armor_plating = *value;
    }
    if let Some(value) = stats.get("-2") {
        base.shield_absorption = *value;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct ObservationModifierResolution {
    totals: ModifierTotals,
    static_damage_bonus_applied: bool,
    hyperthermic_decay_applied: bool,
}

fn modifiers_for_ship(
    row: &CombatObservation,
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
    side: &str,
    log_ship_id: &str,
    opponent_log_ship_id: &str,
    catalog: &CombatStaticCatalog,
) -> ObservationModifierResolution {
    if !observed.resolved_modifiers.is_empty() {
        let mut totals = resolved_modifier_totals(observed);
        let _forbidden_tech_overrides = apply_forbidden_tech_activation_overrides(
            &mut totals,
            row,
            observed,
            log_ship_id,
            catalog,
        );
        apply_officer_activation_modifiers(
            &mut totals,
            row,
            observed,
            opponent,
            log_ship_id,
            opponent_log_ship_id,
            catalog,
        );
        return ObservationModifierResolution {
            totals,
            static_damage_bonus_applied: resolved_static_damage_bonus_applied(observed, opponent),
            hyperthermic_decay_applied: observed_has_hyperthermic_decay(observed),
        };
    }

    let sources = observed
        .active_buffs
        .iter()
        .map(|buff| RankedModifierSource {
            source_id: buff.buff_id.clone(),
            level: buff.rank,
            source_type: "battle_active_buff".to_string(),
        })
        .collect::<Vec<_>>();
    let mut totals = aggregate_ranked_modifier_sources_filtered(
        &sources,
        catalog,
        battle_active_buff_effect_applies,
    )
    .totals;
    let forbidden_tech_overrides =
        apply_forbidden_tech_activation_overrides(&mut totals, row, observed, log_ship_id, catalog);
    apply_captured_player_baselines(&mut totals, observed, side, &forbidden_tech_overrides);
    let static_damage_bonus_applied =
        apply_static_ship_bonuses(&mut totals, observed, opponent, catalog);
    if side != "player" && totals.isolytic_damage <= 1.0 {
        if let Some(value) = observed.captured_fleet_stats.get("707") {
            if let Some(bonus) = captured_final_fleet_isolytic_bonus(*value) {
                totals.isolytic_damage = bonus;
            }
        }
    }
    apply_officer_activation_modifiers(
        &mut totals,
        row,
        observed,
        opponent,
        log_ship_id,
        opponent_log_ship_id,
        catalog,
    );
    ObservationModifierResolution {
        totals,
        static_damage_bonus_applied,
        hyperthermic_decay_applied: observed_has_hyperthermic_decay(observed),
    }
}

fn resolved_modifier_totals(observed: &CombatObservationShip) -> ModifierTotals {
    let mut totals = ModifierTotals::default();
    for (modifier_code, value) in &observed.resolved_modifiers {
        set_modifier_total(&mut totals, modifier_code, *value);
    }
    if let Some(bonus) = captured_final_fleet_isolytic_damage_bonus(observed) {
        totals.isolytic_damage = bonus;
    }
    if let Some(bonus) = captured_final_fleet_isolytic_defense_bonus(observed) {
        totals.isolytic_defense = bonus;
    }
    totals
}

fn captured_final_fleet_isolytic_damage_bonus(observed: &CombatObservationShip) -> Option<f64> {
    let resolved = observed.resolved_modifiers.get("707")?;
    let captured = observed.captured_fleet_stats.get("707")?;
    if *resolved > 1.0 {
        return None;
    }
    if observed
        .resolved_modifier_rows
        .iter()
        .any(|row| row.modifier_code.as_deref() == Some("707"))
        || static_ship_bonus_effects_include_modifier(
            observed.static_ship_bonus_effects.as_ref(),
            "707",
        )
    {
        return None;
    }
    captured_final_fleet_isolytic_bonus(*captured)
}

fn captured_final_fleet_isolytic_defense_bonus(observed: &CombatObservationShip) -> Option<f64> {
    let resolved = observed.resolved_modifiers.get("808")?;
    let captured = observed.captured_fleet_stats.get("808")?;
    if (resolved - captured).abs() > 1e-9 {
        return None;
    }
    if observed
        .resolved_modifier_rows
        .iter()
        .any(|row| row.modifier_code.as_deref() == Some("808"))
        || static_ship_bonus_effects_include_modifier(
            observed.static_ship_bonus_effects.as_ref(),
            "808",
        )
    {
        return None;
    }
    (*captured > 1.0).then_some(*captured - 1.0)
}

fn static_ship_bonus_effects_include_modifier(
    effects: Option<&Value>,
    modifier_code: &str,
) -> bool {
    let Some(Value::Object(buckets)) = effects else {
        return false;
    };
    buckets.values().any(|bucket| {
        let Value::Array(rows) = bucket else {
            return false;
        };
        rows.iter().any(|row| {
            row.get("modifierCode")
                .and_then(scalar_string)
                .is_some_and(|code| code == modifier_code)
        })
    })
}

fn resolved_static_damage_bonus_applied(
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
) -> bool {
    static_ship_bonus_effect_bucket_has_nonzero_modifier(
        observed.static_ship_bonus_effects.as_ref(),
        "applied_modifiers",
        "2",
    ) || static_ship_bonus_effect_bucket_has_nonzero_modifier(
        opponent.static_ship_bonus_effects.as_ref(),
        "opponent_modifiers",
        "2",
    )
}

fn static_ship_bonus_effect_bucket_has_nonzero_modifier(
    effects: Option<&Value>,
    bucket_name: &str,
    modifier_code: &str,
) -> bool {
    let Some(Value::Object(buckets)) = effects else {
        return false;
    };
    let Some(Value::Array(rows)) = buckets.get(bucket_name) else {
        return false;
    };
    rows.iter().any(|row| {
        row.get("modifierCode")
            .and_then(scalar_string)
            .is_some_and(|code| code == modifier_code)
            && row
                .get("delta")
                .and_then(scalar_f64)
                .is_none_or(|delta| delta.abs() > f64::EPSILON)
    })
}

fn apply_captured_player_baselines(
    totals: &mut ModifierTotals,
    observed: &CombatObservationShip,
    side: &str,
    existing_overrides: &BTreeSet<String>,
) {
    if side != "player" {
        return;
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("56")
        .filter(|_| !existing_overrides.contains("56"))
    {
        totals.officer_attack = *value;
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("57")
        .filter(|_| !existing_overrides.contains("57"))
    {
        totals.officer_defense = *value;
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("58")
        .filter(|_| !existing_overrides.contains("58"))
    {
        totals.officer_health = *value;
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("59")
        .filter(|_| !existing_overrides.contains("59"))
    {
        totals.officer_all = *value;
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("707")
        .filter(|_| !existing_overrides.contains("707"))
    {
        if let Some(bonus) = captured_final_fleet_isolytic_bonus(*value) {
            totals.isolytic_damage = bonus;
        }
    }
    if let Some(value) = observed
        .captured_fleet_stats
        .get("67001")
        .filter(|_| !existing_overrides.contains("67001"))
    {
        totals.apex_barrier = *value;
    }
}

fn captured_final_fleet_isolytic_bonus(value: f64) -> Option<f64> {
    (value > 1.0).then_some(value - 1.0)
}

fn apply_forbidden_tech_activation_overrides(
    totals: &mut ModifierTotals,
    row: &CombatObservation,
    observed: &CombatObservationShip,
    log_ship_id: &str,
    catalog: &CombatStaticCatalog,
) -> BTreeSet<String> {
    let mut overridden_codes = BTreeSet::new();
    for activation in &row.observed.forbidden_tech_activations {
        if !forbidden_tech_activation_matches_observed_attacker(
            activation,
            row,
            observed,
            log_ship_id,
        ) {
            continue;
        }
        if let (Some(modifier_code), Some(op)) = (
            activation.modifier_code.as_deref(),
            activation.op.as_deref(),
        ) {
            if !forbidden_tech_activation_targets_self(activation.target_code.as_deref()) {
                continue;
            }
            let Some(value) = signed_value_for_operation(op, activation.value) else {
                continue;
            };
            if set_modifier_total(totals, modifier_code, value) {
                overridden_codes.insert(modifier_code.to_string());
            }
            continue;
        }
        let Some(effects) = catalog.modifier_effects.get(&activation.ability_buff_id) else {
            continue;
        };
        for effect in effects {
            if !forbidden_tech_activation_targets_self(effect.target_code.as_deref()) {
                continue;
            }
            let Some(value) = signed_value_for_operation(&effect.op, activation.value) else {
                continue;
            };
            if set_modifier_total(totals, &effect.modifier_code, value) {
                overridden_codes.insert(effect.modifier_code.clone());
            }
        }
    }
    overridden_codes
}

fn isolytic_cascade_bonus(
    row: &CombatObservation,
    observed: &CombatObservationShip,
    log_ship_id: &str,
    catalog: &CombatStaticCatalog,
) -> f64 {
    let officer_bonus = row
        .observed
        .officer_activations
        .iter()
        .filter(|activation| {
            activation_firing_matches(
                activation.firing_ship_id.as_deref(),
                &observed.ship_id,
                log_ship_id,
            )
        })
        .map(|activation| activation_707_value(activation, catalog))
        .sum::<f64>();
    let forbidden_tech_bonus = row
        .observed
        .forbidden_tech_activations
        .iter()
        .filter(|activation| {
            forbidden_tech_activation_matches_observed_attacker(
                activation,
                row,
                observed,
                log_ship_id,
            )
        })
        .map(|activation| activation_707_value(activation, catalog))
        .sum::<f64>();

    officer_bonus + forbidden_tech_bonus
}

fn forbidden_tech_activation_matches_observed_attacker(
    activation: &ForbiddenTechActivation,
    _row: &CombatObservation,
    observed: &CombatObservationShip,
    log_ship_id: &str,
) -> bool {
    activation_firing_matches(
        activation.firing_ship_id.as_deref(),
        &observed.ship_id,
        log_ship_id,
    )
}

fn python_707_isolytic_damage_multiplier(row: &CombatObservation) -> Option<f64> {
    let model = row.observed.isolytic_damage_model.as_ref()?;
    if model.source == "derived_from_battle_log" || model.damage_multiplier <= 0.0 {
        return None;
    }
    let source = model
        .multiplier_source
        .as_deref()
        .filter(|source| !source.is_empty())
        .unwrap_or(&model.source);
    if source.starts_with("resolved_static_707_bonus")
        || source == "captured_final_fleet_707_plus_resolved_cascade"
            && defender_has_agg_hyperthermic_marker(&row.defender)
    {
        Some(model.damage_multiplier)
    } else {
        None
    }
}

fn defender_has_agg_hyperthermic_marker(defender: &CombatObservationShip) -> bool {
    observed_has_hyperthermic_decay(defender)
        && static_ship_bonus_effect_bucket_has_nonzero_modifier(
            defender.static_ship_bonus_effects.as_ref(),
            "applied_modifiers",
            "243",
        )
}

fn observed_has_hyperthermic_decay(observed: &CombatObservationShip) -> bool {
    static_ship_bonus_effect_bucket_has_nonzero_modifier(
        observed.static_ship_bonus_effects.as_ref(),
        "skipped_modifiers",
        "82001",
    )
}

fn activation_firing_matches(
    firing_ship_id: Option<&str>,
    observed_ship_id: &str,
    log_ship_id: &str,
) -> bool {
    let Some(firing_ship_id) = firing_ship_id else {
        return false;
    };
    firing_ship_id == observed_ship_id || firing_ship_id == log_ship_id
}

trait ActivationModifierMetadata {
    fn ability_buff_id(&self) -> &str;
    fn activation_value(&self) -> f64;
    fn modifier_code(&self) -> Option<&str>;
    fn op(&self) -> Option<&str>;
}

impl ActivationModifierMetadata for crate::core::combat_observations::OfficerActivation {
    fn ability_buff_id(&self) -> &str {
        &self.ability_buff_id
    }

    fn activation_value(&self) -> f64 {
        self.value
    }

    fn modifier_code(&self) -> Option<&str> {
        self.modifier_code.as_deref()
    }

    fn op(&self) -> Option<&str> {
        self.op.as_deref()
    }
}

impl ActivationModifierMetadata for crate::core::combat_observations::ForbiddenTechActivation {
    fn ability_buff_id(&self) -> &str {
        &self.ability_buff_id
    }

    fn activation_value(&self) -> f64 {
        self.value
    }

    fn modifier_code(&self) -> Option<&str> {
        self.modifier_code.as_deref()
    }

    fn op(&self) -> Option<&str> {
        self.op.as_deref()
    }
}

fn activation_707_value(
    activation: &impl ActivationModifierMetadata,
    catalog: &CombatStaticCatalog,
) -> f64 {
    if activation.modifier_code() == Some("707") {
        return activation
            .op()
            .and_then(|op| signed_value_for_operation(op, activation.activation_value()))
            .unwrap_or(0.0);
    }
    let Some(effects) = catalog.modifier_effects.get(activation.ability_buff_id()) else {
        return 0.0;
    };
    effects
        .iter()
        .filter(|effect| effect.modifier_code == "707")
        .filter_map(|effect| signed_value_for_operation(&effect.op, activation.activation_value()))
        .sum()
}

fn apply_officer_activation_modifiers(
    totals: &mut ModifierTotals,
    row: &CombatObservation,
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
    log_ship_id: &str,
    opponent_log_ship_id: &str,
    catalog: &CombatStaticCatalog,
) {
    for activation in &row.observed.officer_activations {
        if let (Some(modifier_code), Some(op)) = (
            activation.modifier_code.as_deref(),
            activation.op.as_deref(),
        ) {
            if modifier_code == "707" {
                continue;
            }
            if !officer_activation_targets_observed(
                modifier_code,
                activation.target_code.as_deref(),
                activation.firing_ship_id.as_deref(),
                observed,
                opponent,
                log_ship_id,
                opponent_log_ship_id,
            ) {
                continue;
            }
            let Some(value) = signed_value_for_operation(op, activation.value) else {
                continue;
            };
            add_modifier_total(totals, modifier_code, op, value);
            continue;
        }
        let Some(effects) = catalog.modifier_effects.get(&activation.ability_buff_id) else {
            continue;
        };
        for effect in effects {
            if effect.modifier_code == "707" {
                continue;
            }
            if !officer_activation_targets_observed(
                &effect.modifier_code,
                effect.target_code.as_deref(),
                activation.firing_ship_id.as_deref(),
                observed,
                opponent,
                log_ship_id,
                opponent_log_ship_id,
            ) {
                continue;
            }
            let Some(value) = signed_value_for_operation(&effect.op, activation.value) else {
                continue;
            };
            add_modifier_total(totals, &effect.modifier_code, &effect.op, value);
        }
    }
}

fn officer_activation_targets_observed(
    modifier_code: &str,
    target_code: Option<&str>,
    firing_ship_id: Option<&str>,
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
    log_ship_id: &str,
    opponent_log_ship_id: &str,
) -> bool {
    match target_code.map(str::trim) {
        None | Some("") | Some("1") => {
            activation_firing_matches(firing_ship_id, &observed.ship_id, log_ship_id)
        }
        Some("0" | "3" | "4" | "5" | "11") if is_officer_core_stat_modifier(modifier_code) => {
            activation_firing_matches(firing_ship_id, &observed.ship_id, log_ship_id)
        }
        Some("6") => {
            activation_firing_matches(firing_ship_id, &opponent.ship_id, opponent_log_ship_id)
        }
        _ => false,
    }
}

fn is_officer_core_stat_modifier(modifier_code: &str) -> bool {
    matches!(modifier_code.trim(), "56" | "57" | "58" | "59")
}

fn forbidden_tech_activation_targets_self(target_code: Option<&str>) -> bool {
    matches!(target_code.map(str::trim), Some("1"))
}

fn apply_static_ship_bonuses(
    totals: &mut ModifierTotals,
    observed: &CombatObservationShip,
    opponent: &CombatObservationShip,
    catalog: &CombatStaticCatalog,
) -> bool {
    let mut static_damage_bonus_applied = false;
    static_damage_bonus_applied |= apply_static_ship_bonuses_from_source(
        totals,
        observed,
        opponent,
        StaticShipBonusTarget::SelfTarget,
        catalog,
    );
    static_damage_bonus_applied |= apply_static_ship_bonuses_from_source(
        totals,
        opponent,
        observed,
        StaticShipBonusTarget::OpponentTarget,
        catalog,
    );
    static_damage_bonus_applied
}

fn apply_static_ship_bonuses_from_source(
    totals: &mut ModifierTotals,
    source: &CombatObservationShip,
    source_opponent: &CombatObservationShip,
    target: StaticShipBonusTarget,
    catalog: &CombatStaticCatalog,
) -> bool {
    let Some(hull) = catalog.hulls.get(&source.hull_id) else {
        return false;
    };
    if hull.ship_bonus_ids.is_empty() {
        return false;
    }

    let active_buff_ids = source
        .active_buffs
        .iter()
        .map(|buff| buff.buff_id.as_str())
        .collect::<BTreeSet<_>>();
    let mut static_damage_bonus_applied = false;
    for bonus_id in &hull.ship_bonus_ids {
        if active_buff_ids.contains(bonus_id.as_str()) {
            continue;
        }
        let Some(effects) = catalog.modifier_effects.get(bonus_id) else {
            continue;
        };
        let applicable_effects = effects
            .iter()
            .filter(|effect| static_ship_bonus_effect_applies(effect, source_opponent, target))
            .collect::<Vec<_>>();
        let applies_damage_bonus = applicable_effects
            .iter()
            .any(|effect| static_damage_bonus_effect_has_value(effect, source.level));
        let _gaps = apply_leveled_modifier_effects(applicable_effects, source.level, totals);
        if applies_damage_bonus {
            static_damage_bonus_applied = true;
        }
    }
    static_damage_bonus_applied
}

/// Aggregates a ship's self-targeted, combat-start ship-bonus effects into ModifierTotals using
/// only synced config (`hull.ship_bonus_ids` + catalog `modifier_effects`). This models hostile
/// special effects in the forward projection — e.g. the Syndicate Reaver's +12,375% damage ship
/// bonus that makes it hit for tens of millions despite a low nominal attack rating. The returned
/// totals carry both offense (damage/piercing/isolytic) and defense (all-defense/hull/apex)
/// modifiers, so the same value is correct whether the ship is the projection's attacker or
/// defender. Opponent-targeted debuffs are not modeled here.
pub fn static_ship_bonus_modifiers_for_projection(
    ship: &CombatStaticShip,
    level: i64,
    catalog: &CombatStaticCatalog,
) -> ModifierTotals {
    let mut totals = ModifierTotals::default();
    for bonus_id in &ship.hull.ship_bonus_ids {
        let Some(effects) = catalog.modifier_effects.get(bonus_id) else {
            continue;
        };
        let applicable = effects
            .iter()
            .filter(|effect| {
                target_code_matches(
                    effect.target_code.as_deref(),
                    StaticShipBonusTarget::SelfTarget,
                ) && trigger_code_matches_combat_start(effect.trigger_code.as_deref())
                    && static_ship_bonus_conditions_match_static(effect)
            })
            .collect::<Vec<_>>();
        let _gaps = apply_leveled_modifier_effects(applicable, level, &mut totals);
    }
    totals
}

/// Like `static_ship_bonus_modifiers_for_projection` but includes faction-gated effects when the
/// combat context supplies an enemy faction_id that matches. Use for the player's own ship bonuses
/// in the replay path where the hostile's faction is known from the battle journal.
pub fn player_ship_bonus_modifiers_for_replay(
    ship: &CombatStaticShip,
    level: i64,
    catalog: &CombatStaticCatalog,
    context: &CombatContext,
) -> ModifierTotals {
    let mut totals = ModifierTotals::default();
    for bonus_id in &ship.hull.ship_bonus_ids {
        let Some(effects) = catalog.modifier_effects.get(bonus_id) else {
            continue;
        };
        let applicable = effects
            .iter()
            .filter(|effect| {
                target_code_matches(
                    effect.target_code.as_deref(),
                    StaticShipBonusTarget::SelfTarget,
                ) && trigger_code_matches_combat_start(effect.trigger_code.as_deref())
                    && modifier_condition_probability(context, effect) > 0.0
            })
            .collect::<Vec<_>>();
        let _gaps = apply_leveled_modifier_effects(applicable, level, &mut totals);
    }
    totals
}

/// Enemy-targeted debuffs from the player's ship bonuses that apply to the HOSTILE (target_code=6).
/// These reduce hostile capabilities (e.g. NX-01 reduces Xindi shot_count by 9, neutralising their
/// massive W6 and heavily reducing W1-W5 fire). Returns ModifierTotals to add to the hostile's
/// attacker modifiers for the incoming projection.
pub fn player_ship_enemy_debuffs_for_replay(
    ship: &CombatStaticShip,
    level: i64,
    catalog: &CombatStaticCatalog,
    context: &CombatContext,
) -> ModifierTotals {
    let mut totals = ModifierTotals::default();
    for bonus_id in &ship.hull.ship_bonus_ids {
        let Some(effects) = catalog.modifier_effects.get(bonus_id) else {
            continue;
        };
        let applicable = effects
            .iter()
            .filter(|effect| {
                target_code_matches(
                    effect.target_code.as_deref(),
                    StaticShipBonusTarget::OpponentTarget,
                ) && trigger_code_matches_combat_start(effect.trigger_code.as_deref())
                    && modifier_condition_probability(context, effect) > 0.0
            })
            .collect::<Vec<_>>();
        let _gaps = apply_leveled_modifier_effects(applicable, level, &mut totals);
    }
    totals
}

/// Condition check for the synced (no-observation) path: apply when there are no conditions, or
/// when the only condition is the faction gate (17) with no specific faction required. Faction- or
/// state-gated effects that need runtime opponent data are conservatively skipped.
fn static_ship_bonus_conditions_match_static(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
) -> bool {
    let condition_codes = effect
        .condition_codes
        .iter()
        .filter_map(|code| code.trim().parse::<i64>().ok())
        .filter(|code| *code != 0)
        .collect::<BTreeSet<_>>();
    if condition_codes.is_empty() {
        return true;
    }
    if !condition_codes.iter().all(|code| *code == 17) {
        return false;
    }
    match effect.attributes.get("factionId").and_then(scalar_string) {
        Some(faction_id) => faction_id == "-1" || faction_id.is_empty(),
        None => true,
    }
}

fn static_damage_bonus_effect_has_value(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
    level: i64,
) -> bool {
    if effect.modifier_code.trim() != "2" {
        return false;
    }
    let Some(index) = level
        .checked_sub(1)
        .and_then(|level| usize::try_from(level).ok())
    else {
        return false;
    };
    effect
        .values
        .get(index)
        .and_then(|value| signed_value_for_operation(&effect.op, *value))
        .is_some_and(|value| value.abs() > f64::EPSILON)
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum StaticShipBonusTarget {
    SelfTarget,
    OpponentTarget,
}

fn static_ship_bonus_effect_applies(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
    source_opponent: &CombatObservationShip,
    target: StaticShipBonusTarget,
) -> bool {
    target_code_matches(effect.target_code.as_deref(), target)
        && trigger_code_matches_combat_start(effect.trigger_code.as_deref())
        && static_ship_bonus_conditions_match(effect, source_opponent)
}

fn target_code_matches(target_code: Option<&str>, target: StaticShipBonusTarget) -> bool {
    match target {
        StaticShipBonusTarget::SelfTarget => {
            matches!(target_code.map(str::trim), None | Some("") | Some("1"))
        }
        StaticShipBonusTarget::OpponentTarget => matches!(target_code.map(str::trim), Some("6")),
    }
}

fn trigger_code_matches_combat_start(trigger_code: Option<&str>) -> bool {
    matches!(trigger_code.map(str::trim), None | Some("") | Some("25"))
}

fn battle_active_buff_effect_applies(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
) -> bool {
    trigger_code_matches_combat_start(effect.trigger_code.as_deref())
        || passive_active_buff_effect_applies(effect)
}

fn passive_active_buff_effect_applies(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
) -> bool {
    if !matches!(effect.trigger_code.as_deref().map(str::trim), Some("24")) {
        return false;
    }
    if !passive_active_buff_target_applies(effect.target_code.as_deref()) {
        return false;
    }

    supported_passive_combat_modifier_code(&effect.modifier_code)
}

fn passive_active_buff_target_applies(target_code: Option<&str>) -> bool {
    matches!(
        target_code.map(str::trim),
        None | Some("") | Some("1") | Some("3") | Some("4") | Some("5") | Some("11")
    )
}

fn supported_passive_combat_modifier_code(modifier_code: &str) -> bool {
    matches!(
        modifier_code.trim(),
        "2" | "3"
            | "4"
            | "5"
            | "6"
            | "7"
            | "8"
            | "9"
            | "10"
            | "11"
            | "12"
            | "13"
            | "16"
            | "17"
            | "56"
            | "57"
            | "58"
            | "59"
            | "60"
            | "61"
            | "73"
            | "74"
            | "75"
            | "76"
            | "88"
            | "223"
            | "225"
            | "243"
            | "707"
            | "808"
            | "67001"
            | "82001"
    )
}

fn static_ship_bonus_conditions_match(
    effect: &crate::core::combat_static_catalog::CombatModifierEffect,
    opponent: &CombatObservationShip,
) -> bool {
    let condition_codes = effect
        .condition_codes
        .iter()
        .filter_map(|code| code.trim().parse::<i64>().ok())
        .filter(|code| *code != 0)
        .collect::<BTreeSet<_>>();
    if condition_codes.is_empty() {
        return true;
    }
    if !condition_codes.iter().all(|code| *code == 17) {
        return false;
    }

    let Some(faction_id) = effect.attributes.get("factionId").and_then(scalar_string) else {
        return true;
    };
    if faction_id == "-1" || faction_id.is_empty() {
        return true;
    }
    opponent.fleet_faction_id.as_deref() == Some(faction_id.as_str())
}

fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(i64::from(*value).to_string()),
        _ => None,
    }
}

fn scalar_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        Value::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn projection_context(
    row: &CombatObservation,
    attacker: &CombatStaticShip,
    defender: &CombatStaticShip,
) -> ProjectionContext {
    ProjectionContext {
        battle_class: battle_class(row, attacker, defender),
        attacker_side: projection_side(&row.attacker_side),
        defender_side: projection_side(&row.defender_side),
        battle_type: row.battle_type,
    }
}

fn battle_class(
    row: &CombatObservation,
    attacker: &CombatStaticShip,
    defender: &CombatStaticShip,
) -> ProjectionBattleClass {
    if matches!(row.battle_type, Some(5 | 6))
        || attacker
            .hull
            .name
            .to_ascii_lowercase()
            .contains("wavedefense")
        || defender
            .hull
            .name
            .to_ascii_lowercase()
            .contains("wavedefense")
    {
        ProjectionBattleClass::WaveDefense
    } else if row.battle_type == Some(2) {
        ProjectionBattleClass::StandardHostile
    } else {
        ProjectionBattleClass::Other
    }
}

fn projection_side(side: &str) -> ProjectionSide {
    match side {
        "player" => ProjectionSide::Player,
        "hostile" => ProjectionSide::Hostile,
        _ => ProjectionSide::Other,
    }
}

fn group_observations_by_battle(
    rows: &[CombatObservation],
) -> BTreeMap<String, Vec<CombatObservation>> {
    let mut grouped = BTreeMap::<String, Vec<CombatObservation>>::new();
    for row in rows {
        grouped
            .entry(row.battle_id.clone())
            .or_default()
            .push(row.clone());
    }
    grouped
}

fn aggregate_by_battle_type(battles: &[ProjectedBattle]) -> BTreeMap<String, ProjectionAggregate> {
    let mut grouped = BTreeMap::<String, Vec<ProjectedBattle>>::new();
    for battle in battles {
        let key = battle
            .battle_type
            .map(|battle_type| battle_type.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        grouped.entry(key).or_default().push(battle.clone());
    }
    grouped
        .into_iter()
        .map(|(battle_type, battles)| (battle_type, aggregate_battles(&battles)))
        .collect()
}

fn aggregate_battles(battles: &[ProjectedBattle]) -> ProjectionAggregate {
    let attack_count = battles.iter().map(|battle| battle.attack_count).sum();
    let observed_attack_count = battles
        .iter()
        .map(|battle| battle.observed_attack_count)
        .sum();
    let damage_errors = battles
        .iter()
        .flat_map(|battle| battle.attacks.iter().map(|attack| attack.damage_error))
        .collect::<Vec<_>>();
    let final_state_errors = battles
        .iter()
        .flat_map(|battle| {
            battle
                .observed_final_state
                .iter()
                .flat_map(|(side, observed)| {
                    let projected = battle
                        .projected_final_state
                        .get(side)
                        .copied()
                        .unwrap_or_default();
                    [
                        (projected.shield - observed.shield) as f64,
                        (projected.hull - observed.hull) as f64,
                    ]
                })
        })
        .collect::<Vec<_>>();
    let final_hull_percent_errors = battles
        .iter()
        .flat_map(|battle| {
            final_hull_percent_errors(
                &battle.projected_final_state,
                &battle.observed_final_state,
                &battle.initial_state,
            )
        })
        .collect::<Vec<_>>();
    let outcome_matches = battles.iter().filter(|battle| battle.outcome_match).count();
    let weapon_sequence_mismatches = battles
        .iter()
        .map(|battle| battle.metrics.weapon_sequence_mismatches)
        .sum::<usize>();
    let weapon_sequence_denominator = battles
        .iter()
        .map(|battle| battle.attack_count.max(battle.observed_attack_count))
        .sum::<usize>();

    ProjectionAggregate {
        battle_count: battles.len(),
        attack_count,
        observed_attack_count,
        damage_error: metrics_from_values(&damage_errors),
        final_state_error: metrics_from_values(&final_state_errors),
        final_hull_percent_error: metrics_from_values(&final_hull_percent_errors),
        weapon_sequence_mismatches,
        weapon_sequence_mismatch_rate: if weapon_sequence_denominator == 0 {
            0.0
        } else {
            weapon_sequence_mismatches as f64 / weapon_sequence_denominator as f64
        },
        outcome_match_rate: if battles.is_empty() {
            0.0
        } else {
            outcome_matches as f64 / battles.len() as f64
        },
    }
}

fn metrics_from_values(values: &[f64]) -> MetricSummary {
    if values.is_empty() {
        return MetricSummary::default();
    }
    MetricSummary {
        count: values.len(),
        mae: values.iter().map(|value| value.abs()).sum::<f64>() / values.len() as f64,
        max_abs_error: values
            .iter()
            .map(|value| value.abs())
            .fold(0.0_f64, f64::max),
        bias: values.iter().sum::<f64>() / values.len() as f64,
    }
}

fn final_hull_percent_errors(
    projected_final_state: &BTreeMap<String, CombatState>,
    observed_final_state: &BTreeMap<String, CombatState>,
    initial_state: &BTreeMap<String, CombatState>,
) -> Vec<f64> {
    observed_final_state
        .iter()
        .map(|(side, observed)| {
            let projected = projected_final_state.get(side).copied().unwrap_or_default();
            let initial_hull = initial_state
                .get(side)
                .map(|state| state.hull.unsigned_abs() as f64)
                .unwrap_or_else(|| observed.hull.unsigned_abs() as f64)
                .max(1.0);
            (projected.hull - observed.hull) as f64 / initial_hull * 100.0
        })
        .collect()
}

fn total_damage(state: CombatState) -> f64 {
    state.shield as f64 + state.hull as f64
}

fn sequence_mismatches(attacks: &[ProjectedAttack], rows: &[CombatObservation]) -> usize {
    let positional_mismatches = attacks
        .iter()
        .zip(rows.iter())
        .filter(|(attack, row)| {
            attack.attacker_side != row.attacker_side || attack.weapon_id != row.weapon_id
        })
        .count();
    positional_mismatches + attacks.len().abs_diff(rows.len())
}

fn dead_sides(states: &BTreeMap<String, CombatState>) -> BTreeSet<String> {
    states
        .iter()
        .filter_map(|(side, state)| (state.hull <= 0).then_some(side.clone()))
        .collect()
}
