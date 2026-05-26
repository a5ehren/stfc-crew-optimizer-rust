use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::raw_snapshot::RawSnapshot;
use crate::core::static_catalog::{CatalogEffect, StaticCatalog};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceCategory {
    Building,
    Research,
    GlobalBuff,
    ForbiddenTech,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSourceRow {
    pub category: SourceCategory,
    pub source_id: String,
    pub source_name: String,
    pub level: Option<i64>,
    pub effect_value: Option<f64>,
    pub unresolved_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSummaryGroup {
    pub modifier_code: String,
    pub modifier_label: String,
    pub known_total: f64,
    pub source_count: usize,
    pub unresolved_count: usize,
    pub sources: Vec<BuffSourceRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSummary {
    pub groups: Vec<BuffSummaryGroup>,
    pub unresolved_sources: usize,
}

pub fn build_buff_summary(snapshot: &RawSnapshot, catalog: &StaticCatalog) -> BuffSummary {
    let mut groups: BTreeMap<String, BuffSummaryGroup> = BTreeMap::new();

    collect_rows(
        &mut groups,
        SourceCategory::Building,
        snapshot.rows("module"),
        |id, _| Ok(catalog.module_effects(id)),
    );
    collect_rows(
        &mut groups,
        SourceCategory::Research,
        snapshot.rows("research"),
        |id, _| Ok(catalog.research_effects(id)),
    );
    collect_rows(
        &mut groups,
        SourceCategory::GlobalBuff,
        snapshot.rows("buff"),
        |id, _| Ok(catalog.buff_effects(id)),
    );
    collect_rows(
        &mut groups,
        SourceCategory::ForbiddenTech,
        snapshot.rows("ft"),
        |id, row| {
            let tier = row
                .get("tier")
                .and_then(value_to_i64)
                .ok_or_else(|| "invalid forbidden tech tier".to_string())?;
            Ok(catalog.forbidden_tech_effects(id, tier))
        },
    );

    let unresolved_sources = groups.values().map(|group| group.unresolved_count).sum();

    BuffSummary {
        groups: groups.into_values().collect(),
        unresolved_sources,
    }
}

fn collect_rows<F>(
    groups: &mut BTreeMap<String, BuffSummaryGroup>,
    category: SourceCategory,
    rows: Vec<&Value>,
    lookup: F,
) where
    F: Fn(&str, &Value) -> Result<Vec<CatalogEffect>, String>,
{
    for row in rows {
        let source_id = source_id_for(category, row).unwrap_or_else(|| "unknown".to_string());
        let level = row.get("level").and_then(Value::as_i64);
        let effects = match lookup(&source_id, row) {
            Ok(effects) => effects,
            Err(reason) => {
                add_unresolved_source(groups, category, source_id, level, reason);
                continue;
            }
        };

        if effects.is_empty() {
            add_unresolved_source(
                groups,
                category,
                source_id,
                level,
                "catalog miss".to_string(),
            );
            continue;
        }

        for effect in effects {
            let value = level.and_then(|level| value_at_level(&effect.values, level));
            let group = groups
                .entry(effect.modifier_code.clone())
                .or_insert_with(|| BuffSummaryGroup {
                    modifier_code: effect.modifier_code.clone(),
                    modifier_label: effect.modifier_label.clone(),
                    known_total: 0.0,
                    source_count: 0,
                    unresolved_count: 0,
                    sources: Vec::new(),
                });
            group.source_count += 1;
            if let Some(value) = value {
                group.known_total += value;
            } else {
                group.unresolved_count += 1;
            }
            group.sources.push(BuffSourceRow {
                category,
                source_id: source_id.clone(),
                source_name: effect.source_name,
                level,
                effect_value: value,
                unresolved_reason: value
                    .is_none()
                    .then(|| "level outside ranked values".to_string()),
            });
        }
    }
}

fn add_unresolved_source(
    groups: &mut BTreeMap<String, BuffSummaryGroup>,
    category: SourceCategory,
    source_id: String,
    level: Option<i64>,
    reason: String,
) {
    let key = "unresolved".to_string();
    let group = groups
        .entry(key.clone())
        .or_insert_with(|| BuffSummaryGroup {
            modifier_code: key,
            modifier_label: "Unresolved".to_string(),
            known_total: 0.0,
            source_count: 0,
            unresolved_count: 0,
            sources: Vec::new(),
        });
    group.source_count += 1;
    group.unresolved_count += 1;
    group.sources.push(BuffSourceRow {
        category,
        source_id,
        source_name: "Unresolved source".to_string(),
        level,
        effect_value: None,
        unresolved_reason: Some(reason),
    });
}

fn source_id_for(category: SourceCategory, row: &Value) -> Option<String> {
    let field = match category {
        SourceCategory::Building => "bid",
        SourceCategory::Research => "rid",
        SourceCategory::GlobalBuff => "bid",
        SourceCategory::ForbiddenTech => "fid",
        SourceCategory::Unknown => return None,
    };
    row.get(field).and_then(value_to_string)
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn value_to_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn value_at_level(values: &[f64], level: i64) -> Option<f64> {
    let index = usize::try_from(level.checked_sub(1)?).ok()?;
    values.get(index).copied()
}
