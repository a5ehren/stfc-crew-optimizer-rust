use std::collections::BTreeSet;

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
    pub shield_bypass: f64,
    pub hull_hp: f64,
    pub shield_hp: f64,
    /// Flat (BUFFOPERATION_ADD/SUB) hull-HP bonus in absolute hull points. Applied to the base
    /// before the percentage multiplier (`hull_hp`), matching STFC semantics:
    /// `(base + flat) * (1 + pct)`. Kept separate from `hull_hp` because flat additions must NOT
    /// be folded into the multiplier.
    pub hull_hp_flat: f64,
    /// Flat (BUFFOPERATION_ADD/SUB) shield-HP bonus in absolute shield points. See [`Self::hull_hp_flat`].
    pub shield_hp_flat: f64,
    /// Flat (BUFFOPERATION_ADD/SUB) weapon-damage bonus in absolute damage points, added to the
    /// weapon's base damage before the `all_damage` percentage multiplier.
    pub all_damage_flat: f64,
    /// Flat (BUFFOPERATION_ADD/SUB) all-defense rating, added to each defense triangle stat
    /// (dodge, armor, shield) before the `all_defense` percentage multiplier. Kept out of
    /// `all_defense` so the synced-linear triangle feature stays percent-only (matching Python).
    pub all_defense_flat: f64,
    /// Flat (BUFFOPERATION_ADD/SUB) all-piercing rating, added to each offense triangle stat
    /// (accuracy, armor piercing, shield piercing) before the `all_piercing` percentage multiplier.
    pub all_piercing_flat: f64,
    pub crit_chance: f64,
    pub crit_modifier: f64,
    pub shield_repair: f64,
    pub hull_repair: f64,
    pub officer_attack: f64,
    pub officer_defense: f64,
    pub officer_health: f64,
    pub officer_all: f64,
    pub wave_defense_damage: f64,
    pub shield_regen_time: f64,
    pub isolytic_damage: f64,
    pub isolytic_defense: f64,
    pub apex_barrier: f64,
    pub hyperthermic_stabilizer: f64,
    pub hyperthermic_decay: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModifierAggregation {
    pub totals: ModifierTotals,
    pub gaps: Vec<ProjectionGap>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedModifierSource {
    pub source_id: String,
    pub level: i64,
    pub source_type: String,
}

/// Accumulate `addend` into `total` by summing every field.
pub fn merge_modifier_totals(total: &mut ModifierTotals, addend: ModifierTotals) {
    total.all_damage += addend.all_damage;
    total.all_damage_flat += addend.all_damage_flat;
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
    total.all_defense_flat += addend.all_defense_flat;
    total.all_piercing_flat += addend.all_piercing_flat;
    total.shield_mitigation += addend.shield_mitigation;
    total.shield_bypass += addend.shield_bypass;
    total.hull_hp += addend.hull_hp;
    total.hull_hp_flat += addend.hull_hp_flat;
    total.shield_hp += addend.shield_hp;
    total.shield_hp_flat += addend.shield_hp_flat;
    total.crit_chance += addend.crit_chance;
    total.crit_modifier += addend.crit_modifier;
    total.officer_attack += addend.officer_attack;
    total.officer_defense += addend.officer_defense;
    total.officer_health += addend.officer_health;
    total.officer_all += addend.officer_all;
    total.isolytic_damage += addend.isolytic_damage;
    total.apex_barrier += addend.apex_barrier;
    total.wave_defense_damage += addend.wave_defense_damage;
    total.shield_repair += addend.shield_repair;
    total.hull_repair += addend.hull_repair;
    total.shield_regen_time += addend.shield_regen_time;
    total.isolytic_defense += addend.isolytic_defense;
    total.hyperthermic_stabilizer += addend.hyperthermic_stabilizer;
    total.hyperthermic_decay += addend.hyperthermic_decay;
}

pub fn aggregate_supported_modifiers(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> ModifierAggregation {
    aggregate_supported_modifiers_filtered(snapshot, catalog, |_| true)
}

/// Like [`aggregate_supported_modifiers`] but applies each effect only when `include` returns true.
/// Used to gate faction/armada/ship-class-conditional research bonuses against a specific target so
/// they do not all stack onto every hostile (see `crew_effects::modifier_condition_probability`).
pub fn aggregate_supported_modifiers_filtered(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
    include: impl Fn(&CombatModifierEffect) -> bool,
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
                if !include(effect) {
                    continue;
                }
                apply_effect(effect, level, &mut totals, &mut gaps);
            }
        }
    }

    ModifierAggregation { totals, gaps }
}

pub fn aggregate_ranked_modifier_sources(
    sources: &[RankedModifierSource],
    catalog: &CombatStaticCatalog,
) -> ModifierAggregation {
    aggregate_ranked_modifier_sources_filtered(sources, catalog, |_| true)
}

pub(crate) fn aggregate_ranked_modifier_sources_filtered(
    sources: &[RankedModifierSource],
    catalog: &CombatStaticCatalog,
    effect_filter: impl Fn(&CombatModifierEffect) -> bool,
) -> ModifierAggregation {
    let mut totals = ModifierTotals::default();
    let mut gaps = Vec::new();

    let mut seen_sources = BTreeSet::new();
    for source in sources {
        if source.level < 0 {
            continue;
        }
        if !seen_sources.insert((
            source.source_id.as_str(),
            source.level,
            source.source_type.as_str(),
        )) {
            continue;
        }
        let Some(effects) = catalog.modifier_effects.get(&source.source_id) else {
            gaps.push(gap(
                "missing_static_modifier_effects",
                &source.source_id,
                &source.source_type,
            ));
            continue;
        };
        for effect in effects {
            if !effect_filter(effect) {
                continue;
            }
            apply_effect_with_indexing(effect, source.level, true, &mut totals, &mut gaps);
        }
    }

    ModifierAggregation { totals, gaps }
}

pub fn apply_leveled_modifier_effects<'a>(
    effects: impl IntoIterator<Item = &'a CombatModifierEffect>,
    level: i64,
    totals: &mut ModifierTotals,
) -> Vec<ProjectionGap> {
    let mut gaps = Vec::new();
    if level <= 0 {
        return gaps;
    }

    for effect in effects {
        apply_effect(effect, level, totals, &mut gaps);
    }

    gaps
}

fn apply_effect(
    effect: &CombatModifierEffect,
    level: i64,
    totals: &mut ModifierTotals,
    gaps: &mut Vec<ProjectionGap>,
) {
    apply_effect_with_indexing(effect, level, false, totals, gaps);
}

fn apply_effect_with_indexing(
    effect: &CombatModifierEffect,
    level: i64,
    zero_based: bool,
    totals: &mut ModifierTotals,
    gaps: &mut Vec<ProjectionGap>,
) {
    let raw_value = if zero_based {
        value_at_rank_index(&effect.values, level)
    } else {
        value_at_level(&effect.values, level)
    };
    let Some(raw_value) = raw_value else {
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

    if !add_modifier_total(totals, &effect.modifier_code, &effect.op, value) {
        gaps.push(gap(
            "unsupported_modifier_code",
            &effect.modifier_code,
            &effect.source_id,
        ));
    }
}

/// True for additive operations whose value is an absolute amount in the stat's native units
/// (e.g. flat hull points), as opposed to multiplicative operations that contribute to a
/// percentage multiplier.
pub(crate) fn is_flat_operation(op: &str) -> bool {
    matches!(op, "BUFFOPERATION_ADD" | "BUFFOPERATION_SUB")
}

pub(crate) fn add_modifier_total(
    totals: &mut ModifierTotals,
    modifier_code: &str,
    op: &str,
    value: f64,
) -> bool {
    match modifier_code {
        // Flat (ADD/SUB) damage adds absolute weapon-damage points; percentage scales it.
        "2" | "18" => {
            if is_flat_operation(op) {
                totals.all_damage_flat += value;
            } else {
                totals.all_damage += value;
            }
        }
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
        "56" => totals.officer_attack += value,
        "57" => totals.officer_defense += value,
        "58" => totals.officer_health += value,
        "59" => totals.officer_all += value,
        "223" => totals.shield_bypass += (-value).max(0.0),
        // Flat HP research (ADD/SUB) adds absolute points; percentage HP research (MULTIPLY*)
        // scales the base. They are accumulated separately so combat_state can apply
        // (base + flat) * (1 + pct). See ModifierTotals::hull_hp_flat.
        "60" => {
            if is_flat_operation(op) {
                totals.shield_hp_flat += value;
            } else {
                totals.shield_hp += value;
            }
        }
        "61" => {
            if is_flat_operation(op) {
                totals.hull_hp_flat += value;
            } else {
                totals.hull_hp += value;
            }
        }
        // Flat (ADD/SUB) all-defense/all-piercing add absolute rating to each triangle stat;
        // percentage scales them. The percentage fields feed the synced-linear triangle feature,
        // which must stay percent-only to match the model's training-time computation.
        "73" => {
            if is_flat_operation(op) {
                totals.all_defense_flat += value;
            } else {
                totals.all_defense += value;
            }
        }
        "74" => {
            if is_flat_operation(op) {
                totals.all_piercing_flat += value;
            } else {
                totals.all_piercing += value;
            }
        }
        "75" => totals.shield_regen_time += value,
        "76" => totals.shield_mitigation += value,
        "88" => totals.wave_defense_damage += value,
        "243" => totals.hyperthermic_stabilizer += value,
        "707" => totals.isolytic_damage += value,
        "808" => totals.isolytic_defense += value,
        "67001" => totals.apex_barrier += value,
        "82001" => totals.hyperthermic_decay += value,
        _ => return false,
    }
    true
}

pub(crate) fn signed_value_for_operation(op: &str, value: f64) -> Option<f64> {
    match op {
        "BUFFOPERATION_ADD" | "BUFFOPERATION_MULTIPLYADD" | "BUFFOPERATION_MULTIPLYBASEADD" => {
            Some(value)
        }
        "BUFFOPERATION_SUB" | "BUFFOPERATION_MULTIPLYSUB" | "BUFFOPERATION_MULTIPLYBASESUB" => {
            Some(-value)
        }
        _ => None,
    }
}

pub(crate) fn set_modifier_total(
    totals: &mut ModifierTotals,
    modifier_code: &str,
    value: f64,
) -> bool {
    match modifier_code {
        "2" => totals.all_damage = value,
        "3" => totals.shot_count = value,
        "4" => totals.all_load_speed = value,
        "5" => totals.all_reload_speed = value,
        "6" => totals.accuracy = value,
        "7" => totals.armor_piercing = value,
        "8" => totals.shield_piercing = value,
        "9" => totals.crit_chance = value,
        "10" => totals.crit_modifier = value,
        "11" => totals.dodge = value,
        "-3" | "12" => totals.armor = value,
        "-2" | "13" => totals.shield = value,
        "16" => totals.shield_repair = value,
        "17" | "225" => totals.hull_repair = value,
        "56" => totals.officer_attack = value,
        "57" => totals.officer_defense = value,
        "58" => totals.officer_health = value,
        "59" => totals.officer_all = value,
        "223" => totals.shield_bypass = (-value).max(0.0),
        "60" => totals.shield_hp = value,
        "61" => totals.hull_hp = value,
        "73" => totals.all_defense = value,
        "74" => totals.all_piercing = value,
        "75" => totals.shield_regen_time = value,
        "76" => totals.shield_mitigation = value,
        "88" => totals.wave_defense_damage = value,
        "243" => totals.hyperthermic_stabilizer = value,
        "707" => totals.isolytic_damage = value,
        "808" => totals.isolytic_defense = value,
        "67001" => totals.apex_barrier = value,
        "82001" => totals.hyperthermic_decay = value,
        _ => return false,
    }
    true
}

pub(crate) fn is_projection_irrelevant_modifier_code(modifier_code: &str) -> bool {
    let Ok(code) = modifier_code.parse::<i64>() else {
        return false;
    };
    matches!(
        code,
        14..=15 // combat utility / repair modifiers not projected
            | 20..=55 // cargo, rewards, mining, and repair time/cost modifiers
            | 62..=68 // movement/cargo utility
            | 77..=82 // live utility codes not used in combat projection
            | 83..=87 // server-only station/academy modifiers not present in the client enum
            | 100..=143 // economy, jobs, scans, forcefield, inventory, and armada size
            | 144 // live utility code
            | 145..=179 // reward and active-skill utility modifiers
            | 201..=222 // armada/skill rewards and forbidden-tech cost modifiers
            | 224 // armada unlock flag
            | 226..=228 // cutting-beam and forbidden-tech costs
            | 233 // simultaneous armada count
            | 241 // live utility code
            | 242 // reward multipliers
            | 244..=245 // reward multipliers
            | 251 // cutting-beam charge count
            | 252..=253 // live utility codes
            | 3000 // live utility code
            | 65001..=65004 // live utility codes
            | 67002..=67003 // jumping point cost and trellium rewards
            | 68004..=68005 // live utility codes
            | 68001..=68003 // self-healing active-skill utility
            | 690010 // current server-only reward/utility modifier
            | 70002 // live utility code
            | 71001 // hostile loot
            | 72001..=72004 // chaos-tech costs/current utility modifier
            | 73001..=73002 // live utility codes
            | 73003 // current server-only reward/utility modifier
            | 74004 // live utility code
            | 74003 // current server-only reward/utility modifier
            | 75003..=75004 // current reward/loot multipliers
            | 75005 // live utility code
            | 76001 // current server-only reward/utility modifier
            | 77001..=77005 // chain-shot resources and count
            | 78001..=78016 // synergy costs and WOK rewards
            | 79002..=79006 // synergy costs
            | 80001 // live utility code
            | 80002..=80004 // transogen/current reward modifiers
            | 810..=815 // live utility codes
            | 82002 // live utility code
            | 83001 // live utility code
            | 84003..=84005 // live utility codes
            | 84001 // solo outpost armada fleet size
            | 85001..=85002 // live utility codes
            | 87001 // outpost unlock flag
            | 87006..=87007 // live utility codes
            | 87005 // cross-alliance armada count
            | 90001..=90002 // live utility codes
    )
}

fn value_at_level(values: &[f64], level: i64) -> Option<f64> {
    let index = usize::try_from(level.checked_sub(1)?).ok()?;
    values.get(index).copied()
}

fn value_at_rank_index(values: &[f64], rank: i64) -> Option<f64> {
    let index = usize::try_from(rank).ok()?;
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
