use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::core::combat_modifiers::{
    add_modifier_total, is_projection_irrelevant_modifier_code, signed_value_for_operation,
    ModifierTotals,
};
use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::optimizer::Objective;
use crate::core::player_profile::OwnedOfficer;

/// Computes synergy bars from a source officer (in bridge slot) to a target officer (in captain slot).
/// Returns 0, 1, or 2 bars based on synergy group matching and class comparison.
pub fn compute_synergy_bars(
    source_officer: &OwnedOfficer,  // Bridge slot officer providing synergy
    target_officer: &OwnedOfficer,  // Captain slot officer receiving synergy
) -> u32 {
    let Some(source_group) = source_officer.spec.synergy_id.as_deref() else { return 0 };
    let Some(target_group) = target_officer.spec.synergy_id.as_deref() else { return 0 };
    if source_group != target_group { return 0; }
    
    let source_class = source_officer.spec.officer_class.as_deref().unwrap_or("unknown");
    let target_class = target_officer.spec.officer_class.as_deref().unwrap_or("unknown");
    
    if source_class == target_class { 1 } else { 2 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfficerRole {
    Captain,
    Bridge,
    BelowDeck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CombatType {
    #[default]
    Hostile,
    SoloArmada,
    GroupArmada,
    Player,
    WaveDefense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipClass {
    Explorer,
    Interceptor,
    Battleship,
    Survey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatContext {
    pub combat_type: CombatType,
    pub self_ship_class: Option<ShipClass>,
    pub enemy_ship_class: Option<ShipClass>,
    pub enemy_faction_id: Option<String>,
    pub is_attacking: bool,
}

impl Default for CombatContext {
    fn default() -> Self {
        Self {
            combat_type: CombatType::Hostile,
            self_ship_class: None,
            enemy_ship_class: None,
            enemy_faction_id: None,
            is_attacking: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CrewMemberEffectInput<'a> {
    pub officer: &'a OwnedOfficer,
    pub role: OfficerRole,
}

impl<'a> CrewMemberEffectInput<'a> {
    pub fn new(officer: &'a OwnedOfficer, role: OfficerRole) -> Self {
        Self { officer, role }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RewardEffectState {
    pub standard_loot: f64,
    pub chest_loot: f64,
    pub faction_reputation: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ConditionProbabilities {
    pub burning_enemy: f64,
    pub breached_enemy: f64,
    pub high_morale_enemy: f64,
    pub assimilated_enemy: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectConditionKind {
    Burning,
    Breached,
    HighMorale,
    Assimilated,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrewEffectState {
    pub modifiers: ModifierTotals,
    pub reward: RewardEffectState,
    pub conditions: ConditionProbabilities,
    pub bridge_attack_bonus: f64,
    pub bridge_defense_bonus: f64,
    pub tal_not_on_bridge: bool,
}

impl Default for CrewEffectState {
    fn default() -> Self {
        Self {
            modifiers: Default::default(),
            reward: Default::default(),
            conditions: Default::default(),
            bridge_attack_bonus: 0.0,
            bridge_defense_bonus: 0.0,
            tal_not_on_bridge: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum EffectSupportError {
    #[error("unsupported modifier {modifier_code} from {source_id}")]
    UnsupportedModifier {
        source_id: String,
        modifier_code: String,
    },
    #[error("unsupported operation {op} from {source_id}")]
    UnsupportedOperation { source_id: String, op: String },
    #[error("unsupported condition on effect from {source_id}")]
    UnsupportedCondition { source_id: String },
    #[error("missing static effects for ability {ability_id}")]
    MissingAbilityEffects { ability_id: String },
    #[error("rank {rank} is outside ranked values for {source_id}")]
    RankOutsideValues { source_id: String, rank: u32 },
}

const TAL_OFFICER_ID: &str = "361377304";

pub fn evaluate_crew_effects(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    members: &[CrewMemberEffectInput<'_>],
    context: &CombatContext,
) -> Result<CrewEffectState, EffectSupportError> {
    let mut state = CrewEffectState::default();
    if members.iter().any(|m| {
        m.officer.officer_id == TAL_OFFICER_ID
            && matches!(m.role, OfficerRole::Captain | OfficerRole::Bridge)
    }) {
        state.tal_not_on_bridge = false;
    }
    let mut deferred = Vec::new();

    for member in members {
        // Pass all members so captain can compute synergy from bridge officers
        apply_static_officer_bonuses(&mut state, member.officer, member.role, members);

        let Some(ability_id) = role_ability_id(member.officer, member.role) else {
            continue;
        };
        let Some(effects) = combat_catalog.modifier_effects.get(ability_id) else {
            return Err(EffectSupportError::MissingAbilityEffects {
                ability_id: ability_id.clone(),
            });
        };
        if effects.is_empty() {
            return Err(EffectSupportError::MissingAbilityEffects {
                ability_id: ability_id.clone(),
            });
        }

        for effect in effects {
            if is_ignored_noncombat_effect(effect) {
                continue;
            }
            if apply_condition_source(&mut state, member.officer.rank, effect)? {
                continue;
            }
            if apply_state_source(&mut state, member.officer.rank, effect)? {
                continue;
            }
            deferred.push((member.officer.rank, effect));
        }
    }

    for (rank, effect) in deferred {
        apply_direct_or_conditional_effect(&mut state, objective, rank, effect, context)?;
    }

    Ok(state)
}

fn apply_static_officer_bonuses(
    state: &mut CrewEffectState,
    officer: &OwnedOfficer,
    role: OfficerRole,
    all_members: &[CrewMemberEffectInput<'_>],
) {
    let weight = match role {
        OfficerRole::Captain => 2.0,
        OfficerRole::Bridge => 1.0,
        OfficerRole::BelowDeck => 0.0,
    };

    state.bridge_attack_bonus += officer.spec.attack_bonus * weight;
    state.bridge_defense_bonus += officer.spec.defense_bonus * weight;

    // For captains with captain synergy, compute synergy from bridge officers
    if matches!(role, OfficerRole::Captain) && !officer.spec.captain_synergy.is_empty() {
        // Find all bridge officers
        let bridge_officers: Vec<&OwnedOfficer> = all_members
            .iter()
            .filter_map(|m| {
                if matches!(m.role, OfficerRole::Bridge) {
                    Some(m.officer)
                } else {
                    None
                }
            })
            .collect();

        // Apply captain_synergy bonuses for ALL modifier codes
        // Format per modifier: [base, per_bridge_at_1_bar, per_bridge_at_2_bars, unused, unused]
        for (modifier_code, synergy_values) in &officer.spec.captain_synergy {
            if synergy_values.len() >= 3 {
                let base = synergy_values[0];
                let per_1_bar = synergy_values[1];
                let per_2_bars = synergy_values[2];

                // Each bridge officer contributes independently based on their synergy bars
                let mut bonus = base;
                for bridge in &bridge_officers {
                    let bars = compute_synergy_bars(bridge, officer).min(2);
                    match bars {
                        1 => bonus += per_1_bar,
                        2 => bonus += per_2_bars,
                        _ => {}
                    }
                }

                // Apply to ModifierTotals using the same operation as other percentage effects
                add_modifier_total(&mut state.modifiers, modifier_code, "BUFFOPERATION_MULTIPLYADD", bonus);
            }
        }

        // Compute loot with synergy (uses loot_captain_synergy format)
        let bridge1_bars = bridge_officers
            .get(0)
            .map(|b| compute_synergy_bars(b, officer).min(2))
            .unwrap_or(0);
        let bridge2_bars = bridge_officers
            .get(1)
            .map(|b| compute_synergy_bars(b, officer).min(2))
            .unwrap_or(0);
        let loot = officer.spec.loot_captain_at_synergy(bridge1_bars, bridge2_bars);
        state.reward.standard_loot += loot * weight;
        state.reward.chest_loot += loot * weight;
        state.reward.faction_reputation += officer.spec.rep_bonus_at_rank(officer.rank) * weight;
    } else {
        // Fall back to loot_bonus when loot_captain_synergy is empty (legacy/non-loot-captain officers)
        let loot = if matches!(role, OfficerRole::Captain) && !officer.spec.loot_captain_synergy.is_empty() {
            // Captain has loot_captain_synergy but no captain_synergy - use base (0 bars)
            officer.spec.loot_captain_at_synergy(0, 0)
        } else {
            officer.spec.loot_bonus_at_rank(officer.rank)
        };
        state.reward.standard_loot += loot * weight;
        state.reward.chest_loot += loot * weight;
        state.reward.faction_reputation += officer.spec.rep_bonus_at_rank(officer.rank) * weight;
    }
}

fn role_ability_id(officer: &OwnedOfficer, role: OfficerRole) -> Option<&String> {
    match role {
        OfficerRole::Captain => officer.spec.captain_ability_id.as_ref(),
        OfficerRole::Bridge => officer.spec.officer_ability_id.as_ref(),
        OfficerRole::BelowDeck => officer.spec.below_deck_ability_id.as_ref(),
    }
}

fn apply_condition_source(
    state: &mut CrewEffectState,
    rank: u32,
    effect: &CombatModifierEffect,
) -> Result<bool, EffectSupportError> {
    let Some(condition) = effect
        .attributes
        .get("condition")
        .and_then(serde_json::Value::as_str)
    else {
        return Ok(false);
    };
    validate_condition_source_effect(effect, rank)?;
    let chance = effect_probability(effect);

    match condition {
        "burning_enemy" => {
            state.conditions.burning_enemy =
                1.0 - (1.0 - state.conditions.burning_enemy) * (1.0 - chance);
            Ok(true)
        }
        _ => Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        }),
    }
}

fn apply_state_source(
    state: &mut CrewEffectState,
    rank: u32,
    effect: &CombatModifierEffect,
) -> Result<bool, EffectSupportError> {
    let Some(kind) = effect_condition_kind(effect)? else {
        return Ok(false);
    };
    validate_state_source_effect(effect, rank)?;
    if let Some(chance) = effect_probability_if_present(effect) {
        match kind {
            EffectConditionKind::Burning => {
                state.conditions.burning_enemy =
                    1.0 - (1.0 - state.conditions.burning_enemy) * (1.0 - chance);
            }
            EffectConditionKind::Breached => {
                state.conditions.breached_enemy =
                    1.0 - (1.0 - state.conditions.breached_enemy) * (1.0 - chance);
            }
            EffectConditionKind::HighMorale => {
                state.conditions.high_morale_enemy =
                    1.0 - (1.0 - state.conditions.high_morale_enemy) * (1.0 - chance);
            }
            EffectConditionKind::Assimilated => {
                state.conditions.assimilated_enemy =
                    1.0 - (1.0 - state.conditions.assimilated_enemy) * (1.0 - chance);
            }
        }
    }

    Ok(effect.modifier_code == "0")
}

fn validate_condition_source_effect(
    effect: &CombatModifierEffect,
    rank: u32,
) -> Result<(), EffectSupportError> {
    if effect
        .attributes
        .get("condition")
        .and_then(serde_json::Value::as_str)
        .is_none()
        || effect
            .target_code
            .as_deref()
            .map(str::trim)
            .is_some_and(|code| !code.is_empty())
        || effect
            .trigger_code
            .as_deref()
            .map(str::trim)
            .is_some_and(|code| !code.is_empty())
    {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }
    let raw_value = ranked_effect_value(effect, rank)?;
    signed_value_for_effect_operation(effect, raw_value)
        .map(|_| ())
        .ok_or_else(|| EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        })
}

fn validate_state_source_effect(
    effect: &CombatModifierEffect,
    rank: u32,
) -> Result<(), EffectSupportError> {
    if !effect_direct_context_supported(effect) {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }
    let raw_value = ranked_effect_value(effect, rank)?;
    signed_value_for_effect_operation(effect, raw_value)
        .map(|_| ())
        .ok_or_else(|| EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        })
}

fn required_condition_probability(
    state: &CrewEffectState,
    effect: &CombatModifierEffect,
) -> Result<f64, EffectSupportError> {
    match effect_condition_kind(effect)? {
        Some(EffectConditionKind::Burning) => Ok(state.conditions.burning_enemy),
        Some(EffectConditionKind::Breached) => Ok(state.conditions.breached_enemy),
        Some(EffectConditionKind::HighMorale) => Ok(state.conditions.high_morale_enemy),
        Some(EffectConditionKind::Assimilated) => Ok(state.conditions.assimilated_enemy),
        None => Ok(1.0),
    }
}

/// Probability that a research/buff/ft modifier effect's condition gates are satisfied against a
/// given combat context (target faction, ship classes, combat type). Used to gate the optimizer's
/// base-modifier aggregation so faction- and armada-specific bonuses only apply to matching
/// targets, instead of every bonus stacking onto every hostile. Enemy-state conditions
/// (burning/breached/assimilated) default to absent for base modifiers.
pub fn modifier_condition_probability(
    context: &CombatContext,
    effect: &CombatModifierEffect,
) -> f64 {
    let state = CrewEffectState {
        modifiers: ModifierTotals::default(),
        reward: RewardEffectState::default(),
        conditions: ConditionProbabilities::default(),
        bridge_attack_bonus: 0.0,
        bridge_defense_bonus: 0.0,
        tal_not_on_bridge: false,
    };
    condition_codes_probability(&state, context, effect)
}

fn condition_codes_probability(
    state: &CrewEffectState,
    context: &CombatContext,
    effect: &CombatModifierEffect,
) -> f64 {
    effect
        .condition_codes
        .iter()
        .map(|code| match code.trim() {
            // Self ship class (0-3)
            "0" => ship_class_match(context.self_ship_class, ShipClass::Explorer),
            "1" => ship_class_match(context.self_ship_class, ShipClass::Interceptor),
            "2" => ship_class_match(context.self_ship_class, ShipClass::Battleship),
            "3" => ship_class_match(context.self_ship_class, ShipClass::Survey),
            // Enemy ship class (4-7)
            "4" => ship_class_match(context.enemy_ship_class, ShipClass::Explorer),
            "5" => ship_class_match(context.enemy_ship_class, ShipClass::Interceptor),
            "6" => ship_class_match(context.enemy_ship_class, ShipClass::Battleship),
            "7" => ship_class_match(context.enemy_ship_class, ShipClass::Survey),
            // Defense platform — only applies to station assault, not ship combat
            "8" => 0.0,
            // Attacker/defender roles
            "13" => {
                if context.is_attacking {
                    1.0
                } else {
                    0.0
                }
            }
            "14" => {
                if context.is_attacking {
                    0.0
                } else {
                    1.0
                }
            }
            // Faction gate — actual faction in attributes.factionId
            "17" => faction_gate_probability(context, effect),
            // Combat type gates
            "27" => {
                if matches!(context.combat_type, CombatType::Hostile) {
                    1.0
                } else {
                    0.0
                }
            }
            "28" => {
                if matches!(context.combat_type, CombatType::Player) {
                    1.0
                } else {
                    0.0
                }
            }
            // Condition states on own ship
            "33" => 0.5, // own ship has morale — unknown without full simulation
            "34" => 0.0, // own hull breach — rare, assume absent
            // Condition states on enemy
            "37" => state.conditions.breached_enemy,
            "38" => state.conditions.burning_enemy,
            // Weapon type — unknown at optimization time, use neutral prior
            "39" | "41" => 0.5,
            "40" | "42" => 0.5,
            // Hull health thresholds — unknown without full simulation, use neutral prior
            "43" => 0.5,
            "44" => 0.5,
            "50" => 0.5,
            // Assimilated enemy
            "54" => state.conditions.assimilated_enemy,
            // Armada type gates
            "129" => {
                if matches!(
                    context.combat_type,
                    CombatType::SoloArmada | CombatType::GroupArmada
                ) {
                    1.0
                } else {
                    0.0
                }
            }
            // Generic in-combat metadata — no filtering needed
            "131" | "236" => 1.0,
            // Not-armada gate (applies to standard hostiles only)
            "170" => {
                if matches!(context.combat_type, CombatType::Hostile) {
                    1.0
                } else {
                    0.0
                }
            }
            // Mining — never applies during combat optimization
            "171" => 0.0,
            // Cloaked ship — assume uncloaked
            "179" => 0.0,
            // Solo vs group armada subtype gates
            "208" => {
                if matches!(context.combat_type, CombatType::SoloArmada) {
                    1.0
                } else {
                    0.0
                }
            }
            "224" => {
                if matches!(context.combat_type, CombatType::GroupArmada) {
                    1.0
                } else {
                    0.0
                }
            }
            // Neelix/Nesmith crew restriction: does not apply if Tal is a bridge officer
            "246" => {
                if state.tal_not_on_bridge {
                    1.0
                } else {
                    0.0
                }
            }
            // Enemy has any active state — derive from known state probabilities
            "247" => {
                1.0 - (1.0 - state.conditions.burning_enemy)
                    * (1.0 - state.conditions.breached_enemy)
                    * (1.0 - state.conditions.assimilated_enemy)
            }
            // Wave defense gate
            "300" => {
                if matches!(context.combat_type, CombatType::WaveDefense) {
                    1.0
                } else {
                    0.0
                }
            }
            // Unknown codes — assume condition is met to avoid under-scoring
            _ => 1.0,
        })
        .product()
}

fn ship_class_match(actual: Option<ShipClass>, expected: ShipClass) -> f64 {
    match actual {
        Some(class) => {
            if class == expected {
                1.0
            } else {
                0.0
            }
        }
        None => 1.0, // unknown ship class — don't filter
    }
}

fn faction_gate_probability(context: &CombatContext, effect: &CombatModifierEffect) -> f64 {
    let faction_id = effect
        .attributes
        .get("factionId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("-1");
    if faction_id == "-1" {
        return 1.0;
    }
    let Some(enemy_faction) = context.enemy_faction_id.as_deref() else {
        return 1.0; // unknown enemy faction — don't filter
    };
    if faction_numeric_id_matches(faction_id, enemy_faction) {
        1.0
    } else {
        0.0
    }
}

fn faction_numeric_id_matches(numeric_id: &str, faction_filter_id: &str) -> bool {
    // Direct numeric match (e.g. both sides are "2745774076" for Xindi, "2504833658" for Mirror).
    // This covers unnamed factions that the journal stores as raw IDs rather than named slugs.
    if numeric_id == faction_filter_id {
        return true;
    }
    // Named faction slugs used by the optimizer's target-spec faction_filter_id field.
    matches!(
        (numeric_id, faction_filter_id),
        ("2064723306", "federation")
            | ("4153667145", "klingon")
            | ("669838839", "romulan")
            | ("1750120904", "eclipse")
            | ("2943562711", "borg")
            | ("3292196998", "suliban")
            | ("3536012672", "cardassian")
            | ("2489857622", "swarm")
    )
}

fn apply_direct_or_conditional_effect(
    state: &mut CrewEffectState,
    objective: Objective,
    rank: u32,
    effect: &CombatModifierEffect,
    context: &CombatContext,
) -> Result<(), EffectSupportError> {
    if is_supported_noop_modifier(&effect.modifier_code) {
        return Ok(());
    }

    if !effect_direct_context_supported(effect) {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }

    let raw_value = ranked_effect_value(effect, rank)?
        * required_condition_probability(state, effect)?
        * condition_codes_probability(state, context, effect);
    let value = signed_value_for_effect_operation(effect, raw_value).ok_or_else(|| {
        EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        }
    })?;

    if apply_reward_effect(&mut state.reward, objective, &effect.modifier_code, value) {
        return Ok(());
    }

    if add_modifier_total(
        &mut state.modifiers,
        &effect.modifier_code,
        &effect.op,
        value,
    ) {
        return Ok(());
    }

    if is_projection_irrelevant_modifier_code(&effect.modifier_code) {
        return Ok(());
    }

    Err(EffectSupportError::UnsupportedModifier {
        source_id: effect.source_id.clone(),
        modifier_code: effect.modifier_code.clone(),
    })
}

fn ranked_effect_value(
    effect: &CombatModifierEffect,
    rank: u32,
) -> Result<f64, EffectSupportError> {
    let Some(index) = rank
        .checked_sub(1)
        .and_then(|rank| usize::try_from(rank).ok())
    else {
        return Err(EffectSupportError::RankOutsideValues {
            source_id: effect.source_id.clone(),
            rank,
        });
    };
    effect
        .values
        .get(index)
        .copied()
        .ok_or_else(|| EffectSupportError::RankOutsideValues {
            source_id: effect.source_id.clone(),
            rank,
        })
}

fn effect_direct_context_supported(effect: &CombatModifierEffect) -> bool {
    if effect_condition_kind(effect).is_err() {
        return false;
    }
    effect_condition_codes_supported(effect)
        && effect_context_code_supported(effect.target_code.as_deref())
        && effect_context_code_supported(effect.trigger_code.as_deref())
}

fn effect_condition_codes_supported(effect: &CombatModifierEffect) -> bool {
    effect
        .condition_codes
        .iter()
        .all(|code| code.trim().is_empty() || code.trim().parse::<i64>().is_ok())
}

fn effect_context_code_supported(code: Option<&str>) -> bool {
    matches!(code.map(str::trim), None | Some("")) || code.unwrap().trim().parse::<i64>().is_ok()
}

fn effect_condition_kind(
    effect: &CombatModifierEffect,
) -> Result<Option<EffectConditionKind>, EffectSupportError> {
    if let Some(condition) = effect
        .attributes
        .get("requires_condition")
        .and_then(serde_json::Value::as_str)
    {
        return match condition {
            "burning_enemy" => Ok(Some(EffectConditionKind::Burning)),
            "breached_enemy" => Ok(Some(EffectConditionKind::Breached)),
            "high_morale_enemy" => Ok(Some(EffectConditionKind::HighMorale)),
            "assimilated_enemy" => Ok(Some(EffectConditionKind::Assimilated)),
            _ => Err(EffectSupportError::UnsupportedCondition {
                source_id: effect.source_id.clone(),
            }),
        };
    }

    if let Some(state) = effect
        .attributes
        .get("state")
        .and_then(serde_json::Value::as_str)
    {
        return match state {
            "BATTLEUNITSTATE_ONFIRE" => Ok(Some(EffectConditionKind::Burning)),
            "BATTLEUNITSTATE_BREACHED" => Ok(Some(EffectConditionKind::Breached)),
            "BATTLEUNITSTATE_HIGHMORALE" => Ok(Some(EffectConditionKind::HighMorale)),
            "BATTLEUNITSTATE_ASSIMILATED" => Ok(Some(EffectConditionKind::Assimilated)),
            _ => Err(EffectSupportError::UnsupportedCondition {
                source_id: effect.source_id.clone(),
            }),
        };
    }

    Ok(None)
}

fn effect_probability_if_present(effect: &CombatModifierEffect) -> Option<f64> {
    effect
        .attributes
        .get("chance")
        .or_else(|| effect.attributes.get("percentage"))
        .and_then(serde_json::Value::as_f64)
        .map(|value| value.clamp(0.0, 1.0))
}

fn effect_probability(effect: &CombatModifierEffect) -> f64 {
    effect_probability_if_present(effect).unwrap_or(1.0)
}

fn signed_value_for_effect_operation(effect: &CombatModifierEffect, value: f64) -> Option<f64> {
    signed_value_for_operation(&effect.op, value).or_else(|| {
        (effect.op.trim() == "BUFFOPERATION_UNKNOWN"
            && effect.modifier_code.trim() == "18"
            && effect_condition_kind(effect).ok().flatten().is_some())
        .then_some(value)
    })
}

fn apply_reward_effect(
    reward: &mut RewardEffectState,
    objective: Objective,
    modifier_code: &str,
    value: f64,
) -> bool {
    match modifier_code {
        "27" | "28" | "71001" => {
            if matches!(
                objective,
                Objective::StandardLoot | Objective::StandardLootPerKill
            ) {
                reward.standard_loot += value;
            }
            true
        }
        "37" | "38" | "39" | "40" | "103" => {
            if matches!(objective, Objective::FactionReputation) {
                reward.faction_reputation += value;
            }
            true
        }
        _ => false,
    }
}

fn is_supported_noop_modifier(modifier_code: &str) -> bool {
    matches!(modifier_code, "66" | "67" | "105" | "106")
}

fn is_ignored_noncombat_effect(effect: &CombatModifierEffect) -> bool {
    if matches!(
        effect.modifier_code.trim(),
        "-4" | "41"
            | "42"
            | "43"
            | "44"
            | "45"
            | "46"
            | "47"
            | "48"
            | "49"
            | "50"
            | "66"
            | "67"
            | "105"
            | "106"
    ) {
        return true;
    }

    matches!(
        (
            effect.target_code.as_deref().map(str::trim),
            effect.trigger_code.as_deref().map(str::trim),
        ),
        (Some("104"), Some("118")) | (Some("105"), Some("118"))
    )
}
