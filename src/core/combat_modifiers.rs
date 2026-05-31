use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::projection_input::ProjectionGap;
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ModifierTotals {
    pub all_damage: f64,
    pub shot_count: f64,
    pub all_load_speed: f64,
    pub all_reload_speed: f64,
    pub accuracy: f64,
    pub armor_piercing: f64,
    pub shield_piercing: f64,
    pub dodge: f64,
    pub armor: f64,
    pub shield: f64,
    pub all_piercing: f64,
    pub all_defense: f64,
    pub shield_mitigation: f64,
    pub hull_hp: f64,
    pub shield_hp: f64,
    pub crit_chance: f64,
    pub crit_modifier: f64,
    pub shield_repair: f64,
    pub hull_repair: f64,
    pub shield_regen_time: f64,
    pub isolytic_damage: f64,
    pub isolytic_defense: f64,
    pub apex_barrier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModifierAggregation {
    pub totals: ModifierTotals,
    pub gaps: Vec<ProjectionGap>,
}

pub fn aggregate_supported_modifiers(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> ModifierAggregation {
    let mut totals = ModifierTotals::default();
    let mut gaps = Vec::new();

    for (row_type, id_field, level_field) in [
        ("research", "rid", "level"),
        ("module", "bid", "level"),
        ("buff", "bid", "level"),
        ("ft", "fid", "level"),
    ] {
        for row in snapshot.rows(row_type) {
            let Some(source_id) = string_field(row, id_field) else {
                continue;
            };
            let Some(level) = integer_field(row, level_field) else {
                gaps.push(gap("missing_modifier_rank", &source_id, level_field));
                continue;
            };
            if level <= 0 {
                continue;
            }
            let Some(effects) = catalog.modifier_effects.get(&source_id) else {
                if row_type == "module" {
                    continue;
                }
                gaps.push(gap("missing_static_modifier_effects", &source_id, row_type));
                continue;
            };
            if effects.is_empty() {
                continue;
            }

            for effect in effects {
                apply_effect(effect, level, &mut totals, &mut gaps);
            }
        }
    }

    ModifierAggregation { totals, gaps }
}

fn apply_effect(
    effect: &CombatModifierEffect,
    level: i64,
    totals: &mut ModifierTotals,
    gaps: &mut Vec<ProjectionGap>,
) {
    let Some(raw_value) = value_at_level(&effect.values, level) else {
        gaps.push(gap(
            "level_outside_ranked_values",
            &effect.source_id,
            &effect.modifier_code,
        ));
        return;
    };

    if is_projection_irrelevant_modifier_code(&effect.modifier_code) {
        return;
    }

    let Some(value) = signed_value_for_operation(&effect.op, raw_value) else {
        gaps.push(gap(
            "unsupported_modifier_operation",
            &effect.source_id,
            &effect.op,
        ));
        return;
    };

    match effect.modifier_code.as_str() {
        "2" => totals.all_damage += value,
        "3" => totals.shot_count += value,
        "4" => totals.all_load_speed += value,
        "5" => totals.all_reload_speed += value,
        "6" => totals.accuracy += value,
        "7" => totals.armor_piercing += value,
        "8" => totals.shield_piercing += value,
        "9" => totals.crit_chance += value,
        "10" => totals.crit_modifier += value,
        "11" => totals.dodge += value,
        "-3" | "12" => totals.armor += value,
        "-2" | "13" => totals.shield += value,
        "16" => totals.shield_repair += value,
        "17" | "225" => totals.hull_repair += value,
        "60" => totals.shield_hp += value,
        "61" => totals.hull_hp += value,
        "73" => totals.all_defense += value,
        "74" => totals.all_piercing += value,
        "75" => totals.shield_regen_time += value,
        "76" => totals.shield_mitigation += value,
        "707" => totals.isolytic_damage += value,
        "808" => totals.isolytic_defense += value,
        "67001" => totals.apex_barrier += value,
        _ => gaps.push(gap(
            "unsupported_modifier_code",
            &effect.modifier_code,
            &effect.source_id,
        )),
    }
}

fn signed_value_for_operation(op: &str, value: f64) -> Option<f64> {
    match op {
        "BUFFOPERATION_ADD" | "BUFFOPERATION_MULTIPLYADD" | "BUFFOPERATION_MULTIPLYBASEADD" => {
            Some(value)
        }
        "BUFFOPERATION_SUB" | "BUFFOPERATION_MULTIPLYSUB" => Some(-value),
        _ => None,
    }
}

fn is_projection_irrelevant_modifier_code(modifier_code: &str) -> bool {
    let Ok(code) = modifier_code.parse::<i64>() else {
        return false;
    };
    matches!(
        code,
        20..=59 // cargo, rewards, mining, repair time/cost, and officer-stat modifiers
            | 62..=68 // movement/cargo utility
            | 83..=87 // server-only station/academy modifiers not present in the client enum
            | 100..=143 // economy, jobs, scans, forcefield, inventory, and armada size
            | 145..=179 // reward and active-skill utility modifiers
            | 201..=222 // armada/skill rewards and forbidden-tech cost modifiers
            | 224 // armada unlock flag
            | 226..=228 // cutting-beam and forbidden-tech costs
            | 233 // simultaneous armada count
            | 242..=245 // reward multipliers
            | 251 // cutting-beam charge count
            | 65003 // current server-only reward/utility modifier
            | 67002..=67003 // jumping point cost and trellium rewards
            | 68001..=68003 // self-healing active-skill utility
            | 690010 // current server-only reward/utility modifier
            | 71001 // hostile loot
            | 72001..=72004 // chaos-tech costs/current utility modifier
            | 73003 // current server-only reward/utility modifier
            | 74003 // current server-only reward/utility modifier
            | 75003..=75004 // current reward/loot multipliers
            | 76001 // current server-only reward/utility modifier
            | 77001..=77005 // chain-shot resources and count
            | 78001..=78016 // synergy costs and WOK rewards
            | 79002..=79006 // synergy costs
            | 80002..=80004 // transogen/current reward modifiers
            | 84001 // solo outpost armada fleet size
            | 87001 // outpost unlock flag
            | 87005 // cross-alliance armada count
    )
}

fn value_at_level(values: &[f64], level: i64) -> Option<f64> {
    let index = usize::try_from(level.checked_sub(1)?).ok()?;
    values.get(index).copied()
}

fn gap(code: &str, subject: &str, detail: &str) -> ProjectionGap {
    ProjectionGap {
        code: code.to_string(),
        subject: subject.to_string(),
        detail: detail.to_string(),
    }
}

fn string_field(row: &Value, key: &str) -> Option<String> {
    match row.get(key)? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn integer_field(row: &Value, key: &str) -> Option<i64> {
    match row.get(key)? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}
