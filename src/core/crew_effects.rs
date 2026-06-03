use thiserror::Error;

use crate::core::combat_modifiers::{
    add_modifier_total, signed_value_for_operation, ModifierTotals,
};
use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::optimizer::Objective;
use crate::core::player_profile::OwnedOfficer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RewardEffectState {
    pub standard_loot: f64,
    pub chest_loot: f64,
    pub faction_reputation: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ConditionProbabilities {
    pub burning_enemy: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
    #[error("unsupported operation {operation} from {source_id}")]
    UnsupportedOperation {
        source_id: String,
        operation: String,
    },
    #[error("unsupported condition on effect from {source_id}")]
    UnsupportedCondition { source_id: String },
}

pub fn evaluate_crew_effects(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    members: &[CrewMemberEffectInput<'_>],
) -> Result<CrewEffectState, EffectSupportError> {
    let mut state = CrewEffectState::default();

    for member in members {
        apply_static_officer_bonuses(&mut state, member.officer, member.role);

        let Some(ability_id) = role_ability_id(member.officer, member.role) else {
            continue;
        };
        let Some(effects) = combat_catalog.modifier_effects.get(ability_id) else {
            continue;
        };

        for effect in effects {
            apply_direct_effect(&mut state, objective, effect)?;
        }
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

fn apply_direct_effect(
    state: &mut CrewEffectState,
    objective: Objective,
    effect: &CombatModifierEffect,
) -> Result<(), EffectSupportError> {
    if !effect.condition_codes.is_empty()
        || effect.trigger_code.is_some()
        || effect.target_code.is_some()
    {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }

    let raw_value = effect.values.first().copied().unwrap_or_default();
    let value = signed_value_for_operation(&effect.op, raw_value).ok_or_else(|| {
        EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            operation: effect.op.clone(),
        }
    })?;

    if apply_reward_effect(&mut state.reward, objective, &effect.modifier_code, value) {
        return Ok(());
    }

    if is_supported_noop_modifier(&effect.modifier_code) {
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
