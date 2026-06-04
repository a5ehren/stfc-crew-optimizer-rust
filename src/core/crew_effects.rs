use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::core::combat_modifiers::{
    add_modifier_total, signed_value_for_operation, ModifierTotals,
};
use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::optimizer::Objective;
use crate::core::player_profile::OwnedOfficer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfficerRole {
    Captain,
    Bridge,
    BelowDeck,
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
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CrewEffectState {
    pub modifiers: ModifierTotals,
    pub reward: RewardEffectState,
    pub conditions: ConditionProbabilities,
    pub bridge_attack_bonus: f64,
    pub bridge_defense_bonus: f64,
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

pub fn evaluate_crew_effects(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    members: &[CrewMemberEffectInput<'_>],
) -> Result<CrewEffectState, EffectSupportError> {
    let mut state = CrewEffectState::default();
    let mut deferred = Vec::new();

    for member in members {
        apply_static_officer_bonuses(&mut state, member.officer, member.role);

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
            if apply_condition_source(&mut state, member.officer.rank, effect)? {
                continue;
            }
            deferred.push((member.officer.rank, effect));
        }
    }

    for (rank, effect) in deferred {
        apply_direct_or_conditional_effect(&mut state, objective, rank, effect)?;
    }

    Ok(state)
}

fn apply_static_officer_bonuses(
    state: &mut CrewEffectState,
    officer: &OwnedOfficer,
    role: OfficerRole,
) {
    let weight = match role {
        OfficerRole::Captain => 2.0,
        OfficerRole::Bridge => 1.0,
        OfficerRole::BelowDeck => 0.0,
    };

    state.bridge_attack_bonus += officer.spec.attack_bonus * weight;
    state.bridge_defense_bonus += officer.spec.defense_bonus * weight;
    state.reward.standard_loot += officer.spec.loot_bonus * weight;
    state.reward.chest_loot += officer.spec.loot_bonus * weight;
    state.reward.faction_reputation += officer.spec.rep_bonus * weight;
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
    let chance = effect
        .attributes
        .get("chance")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);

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

fn validate_condition_source_effect(
    effect: &CombatModifierEffect,
    rank: u32,
) -> Result<(), EffectSupportError> {
    if !effect_direct_context_supported(effect) {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }
    let raw_value = ranked_effect_value(effect, rank)?;
    signed_value_for_operation(&effect.op, raw_value)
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
    let Some(condition) = effect
        .attributes
        .get("requires_condition")
        .and_then(serde_json::Value::as_str)
    else {
        return Ok(1.0);
    };

    match condition {
        "burning_enemy" => Ok(state.conditions.burning_enemy),
        _ => Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        }),
    }
}

fn apply_direct_or_conditional_effect(
    state: &mut CrewEffectState,
    objective: Objective,
    rank: u32,
    effect: &CombatModifierEffect,
) -> Result<(), EffectSupportError> {
    if is_supported_noop_modifier(&effect.modifier_code) {
        return Ok(());
    }

    if !effect_direct_context_supported(effect) {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }

    let raw_value =
        ranked_effect_value(effect, rank)? * required_condition_probability(state, effect)?;
    let value = signed_value_for_operation(&effect.op, raw_value).ok_or_else(|| {
        EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        }
    })?;

    if apply_reward_effect(&mut state.reward, objective, &effect.modifier_code, value) {
        return Ok(());
    }

    if add_modifier_total(&mut state.modifiers, &effect.modifier_code, value) {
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
    // Check condition_codes - only allow empty, "0", or "17" (faction check)
    let unsupported_conditions: Vec<_> = effect
        .condition_codes
        .iter()
        .filter(|code| {
            let trimmed = code.trim();
            !(trimmed.is_empty() || trimmed == "0" || trimmed == "17")
        })
        .collect();
    if !unsupported_conditions.is_empty() {
        return false;
    }
    passive_target_code_applies(effect.target_code.as_deref())
        && passive_trigger_code_applies(effect.trigger_code.as_deref())
}

fn passive_target_code_applies(target_code: Option<&str>) -> bool {
    matches!(
        target_code.map(str::trim),
        None | Some("") | Some("1") | Some("3") | Some("4") | Some("5") | Some("11")
    )
}

fn passive_trigger_code_applies(trigger_code: Option<&str>) -> bool {
    matches!(
        trigger_code.map(str::trim),
        None | Some("") | Some("24") | Some("25")
    )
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
