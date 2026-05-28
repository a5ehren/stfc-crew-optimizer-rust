use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::projection_input::ProjectionGap;
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ModifierTotals {
    pub all_damage: f64,
    pub shot_count: f64,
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
        ("ft", "fid", "tier"),
    ] {
        for row in snapshot.rows(row_type) {
            let Some(source_id) = string_field(row, id_field) else {
                continue;
            };
            let Some(level) = integer_field(row, level_field) else {
                gaps.push(gap("missing_modifier_rank", &source_id, level_field));
                continue;
            };
            let Some(effects) = catalog.modifier_effects.get(&source_id) else {
                gaps.push(gap("missing_static_modifier_effects", &source_id, row_type));
                continue;
            };
            if effects.is_empty() {
                gaps.push(gap("missing_static_modifier_effects", &source_id, row_type));
                continue;
            };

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
    let Some(value) = value_at_level(&effect.values, level) else {
        gaps.push(gap(
            "level_outside_ranked_values",
            &effect.source_id,
            &effect.modifier_code,
        ));
        return;
    };

    if !matches!(
        effect.op.as_str(),
        "BUFFOPERATION_ADD" | "BUFFOPERATION_MULTIPLYADD"
    ) {
        gaps.push(gap(
            "unsupported_modifier_operation",
            &effect.source_id,
            &effect.op,
        ));
        return;
    }

    match effect.modifier_code.as_str() {
        "2" => totals.all_damage += value,
        "3" => totals.shot_count += value,
        "6" => totals.accuracy += value,
        "7" => totals.armor_piercing += value,
        "8" => totals.shield_piercing += value,
        "9" => totals.crit_chance += value,
        "10" => totals.crit_modifier += value,
        "11" => totals.dodge += value,
        "-3" | "12" => totals.armor += value,
        "-2" | "13" => totals.shield += value,
        "60" => totals.shield_hp += value,
        "61" => totals.hull_hp += value,
        "73" => totals.all_defense += value,
        "74" => totals.all_piercing += value,
        "76" => totals.shield_mitigation += value,
        _ => gaps.push(gap(
            "unsupported_modifier_code",
            &effect.modifier_code,
            &effect.source_id,
        )),
    }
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
