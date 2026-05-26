use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CompactCatalog {
    build_label: String,
    research: BTreeMap<String, Vec<CompactEffect>>,
    modules: BTreeMap<String, Vec<CompactEffect>>,
    forbidden_tech: BTreeMap<String, BTreeMap<String, Vec<CompactEffect>>>,
    buffs_by_id: BTreeMap<String, Vec<CompactEffect>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CompactEffect {
    source_id: String,
    source_name: String,
    modifier_code: String,
    modifier_label: String,
    op: String,
    values: Vec<f64>,
    show_percentage: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let decoded_dir = PathBuf::from(
        args.next()
            .expect("usage: build_static_catalog <decoded-static-dir> <out-json>"),
    );
    let out_path = PathBuf::from(
        args.next()
            .expect("usage: build_static_catalog <decoded-static-dir> <out-json>"),
    );

    let research_specs = read_json(&decoded_dir.join("ResearchSpecs.json"))?;
    let starbase_buffs = read_json(&decoded_dir.join("StarbaseBuffs.json"))?;
    let forbidden_tech_specs = read_json(&decoded_dir.join("ForbiddenTechSpecs.json"))?;
    let forbidden_tech_buffs = read_json(&decoded_dir.join("ForbiddenTechBuffs.json"))?;

    let research_projects =
        required_object(&research_specs, "ResearchSpecs.json", "researchProjects")?;
    let research_effects =
        required_object(&research_specs, "ResearchSpecs.json", "researchEffects")?;
    let starbase_buff_specs =
        required_object(&starbase_buffs, "StarbaseBuffs.json", "starbaseBuffsSpecs")?;
    let forbidden_tech_specs = required_array(
        &forbidden_tech_specs,
        "ForbiddenTechSpecs.json",
        "forbiddenTechSpecs",
    )?;
    let forbidden_tech_buff_specs = required_object(
        &forbidden_tech_buffs,
        "ForbiddenTechBuffs.json",
        "forbiddenTechBuffsSpecs",
    )?;

    let mut catalog = CompactCatalog {
        build_label: "decoded-static-compact-v1".to_string(),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
    };
    let mut stats = GenerationStats::default();

    add_research(
        &mut catalog,
        research_projects,
        research_effects,
        &mut stats,
    );
    add_modules(&mut catalog, starbase_buff_specs, &mut stats);
    add_forbidden_tech(
        &mut catalog,
        forbidden_tech_specs,
        forbidden_tech_buff_specs,
        &mut stats,
    );

    let json = serde_json::to_string_pretty(&catalog)?;
    std::fs::write(out_path, json)?;
    stats.print_summary(&catalog);
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn required_object<'a>(
    value: &'a Value,
    file_name: &str,
    field_name: &str,
) -> Result<&'a Map<String, Value>, Box<dyn std::error::Error>> {
    value
        .get(field_name)
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{file_name}: expected `{field_name}` object").into())
}

fn required_array<'a>(
    value: &'a Value,
    file_name: &str,
    field_name: &str,
) -> Result<&'a Vec<Value>, Box<dyn std::error::Error>> {
    value
        .get(field_name)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{file_name}: expected `{field_name}` array").into())
}

#[derive(Debug, Default)]
struct GenerationStats {
    research_sources: usize,
    module_sources: usize,
    forbidden_tech_sources: usize,
    missing_effect_refs: usize,
    malformed_effects: usize,
    malformed_tiers: usize,
    malformed_value_entries: usize,
    empty_sources: usize,
}

impl GenerationStats {
    fn print_summary(&self, catalog: &CompactCatalog) {
        eprintln!(
            "static catalog: research={} modules={} forbidden_tech={} forbidden_tech_tiers={} buffs_by_id={} \
             sources(research={}, modules={}, forbidden_tech={}) \
             skipped(missing_effect_refs={}, malformed_effects={}, malformed_tiers={}, malformed_value_entries={}, empty_sources={})",
            catalog.research.len(),
            catalog.modules.len(),
            catalog.forbidden_tech.len(),
            catalog
                .forbidden_tech
                .values()
                .map(BTreeMap::len)
                .sum::<usize>(),
            catalog.buffs_by_id.len(),
            self.research_sources,
            self.module_sources,
            self.forbidden_tech_sources,
            self.missing_effect_refs,
            self.malformed_effects,
            self.malformed_tiers,
            self.malformed_value_entries,
            self.empty_sources,
        );
    }
}

fn add_research(
    catalog: &mut CompactCatalog,
    projects: &Map<String, Value>,
    effects: &Map<String, Value>,
    stats: &mut GenerationStats,
) {
    for (project_id, project) in projects {
        stats.research_sources += 1;
        let mut rows = Vec::new();
        let source_name = source_name(project, project_id);
        if let Some(effect_ids) = project.get("buffEffectsIds").and_then(Value::as_array) {
            for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                let Some(effect) = effects.get(effect_id) else {
                    stats.missing_effect_refs += 1;
                    continue;
                };
                if let Some(row) = compact_effect(project_id, &source_name, effect, stats) {
                    catalog
                        .buffs_by_id
                        .entry(effect_id.to_string())
                        .or_default()
                        .push(row.clone());
                    rows.push(row);
                }
            }
        }
        if !rows.is_empty() {
            catalog.research.insert(project_id.to_string(), rows);
        } else {
            stats.empty_sources += 1;
        }
    }
}

fn add_modules(
    catalog: &mut CompactCatalog,
    buffs: &Map<String, Value>,
    stats: &mut GenerationStats,
) {
    for (buff_id, effect) in buffs {
        stats.module_sources += 1;
        let module_id = effect
            .pointer("/attributes/moduleId")
            .and_then(Value::as_str)
            .unwrap_or(buff_id);
        let source = source_name(effect, module_id);
        if let Some(row) = compact_effect(module_id, &source, effect, stats) {
            catalog
                .modules
                .entry(module_id.to_string())
                .or_default()
                .push(row.clone());
            catalog
                .buffs_by_id
                .entry(buff_id.to_string())
                .or_default()
                .push(row);
        } else {
            stats.empty_sources += 1;
        }
    }
}

fn add_forbidden_tech(
    catalog: &mut CompactCatalog,
    techs: &[Value],
    effects: &Map<String, Value>,
    stats: &mut GenerationStats,
) {
    for tech in techs {
        stats.forbidden_tech_sources += 1;
        let Some(tech_id) = tech.get("id").and_then(Value::as_str) else {
            stats.empty_sources += 1;
            continue;
        };
        let source = source_name(tech, tech_id);
        let mut rows_by_tier = BTreeMap::new();
        if let Some(tiers) = tech.get("tiers").and_then(Value::as_array) {
            for tier in tiers {
                let Some(tier_id) = tier.get("tier").and_then(Value::as_i64) else {
                    stats.malformed_tiers += 1;
                    continue;
                };
                let mut rows = Vec::new();
                if let Some(effect_ids) = tier.get("buffEffectsIds").and_then(Value::as_array) {
                    for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                        let Some(effect) = effects.get(effect_id) else {
                            stats.missing_effect_refs += 1;
                            continue;
                        };
                        if let Some(row) = compact_effect(tech_id, &source, effect, stats) {
                            catalog
                                .buffs_by_id
                                .entry(effect_id.to_string())
                                .or_default()
                                .push(row.clone());
                            rows.push(row);
                        }
                    }
                }
                if !rows.is_empty() {
                    rows_by_tier.insert(tier_id.to_string(), rows);
                }
            }
        }
        if !rows_by_tier.is_empty() {
            catalog
                .forbidden_tech
                .insert(tech_id.to_string(), rows_by_tier);
        } else {
            stats.empty_sources += 1;
        }
    }
}

fn compact_effect(
    source_id: &str,
    source_name: &str,
    effect: &Value,
    stats: &mut GenerationStats,
) -> Option<CompactEffect> {
    let Some(modifier_code) = effect.get("modifierCode").and_then(Value::as_str) else {
        stats.malformed_effects += 1;
        return None;
    };
    let Some(value_entries) = effect
        .get("rankedBuffValues")
        .or_else(|| effect.get("rankedValues"))
        .and_then(Value::as_array)
    else {
        stats.malformed_effects += 1;
        return None;
    };
    let values = numeric_values(value_entries, stats)?;

    Some(CompactEffect {
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        modifier_label: format!("Modifier {modifier_code}"),
        modifier_code: modifier_code.to_string(),
        op: effect
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("BUFFOPERATION_UNKNOWN")
            .to_string(),
        values,
        show_percentage: effect
            .get("showPercentage")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn numeric_values(values: &[Value], stats: &mut GenerationStats) -> Option<Vec<f64>> {
    let mut parsed = Vec::with_capacity(values.len());
    for value in values {
        let Some(number) = value.as_f64() else {
            stats.malformed_value_entries += 1;
            stats.malformed_effects += 1;
            return None;
        };
        parsed.push(number);
    }
    Some(parsed)
}

fn source_name(value: &Value, fallback_id: &str) -> String {
    value
        .pointer("/idRefs/locaId")
        .and_then(Value::as_str)
        .map(|loca| format!("loca:{loca}"))
        .unwrap_or_else(|| format!("id:{fallback_id}"))
}
