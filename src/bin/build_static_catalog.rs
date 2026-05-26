use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CompactCatalog {
    build_label: String,
    research: BTreeMap<String, Vec<CompactEffect>>,
    modules: BTreeMap<String, Vec<CompactEffect>>,
    forbidden_tech: BTreeMap<String, Vec<CompactEffect>>,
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

    let mut catalog = CompactCatalog {
        build_label: format!("generated-from-{}", decoded_dir.display()),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
    };

    add_research(&mut catalog, &research_specs);
    add_modules(&mut catalog, &starbase_buffs);
    add_forbidden_tech(&mut catalog, &forbidden_tech_specs, &forbidden_tech_buffs);

    let json = serde_json::to_string_pretty(&catalog)?;
    std::fs::write(out_path, json)?;
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn add_research(catalog: &mut CompactCatalog, specs: &Value) {
    let Some(projects) = specs.get("researchProjects").and_then(Value::as_object) else {
        return;
    };
    let effects = specs.get("researchEffects").unwrap_or(&Value::Null);

    for (project_id, project) in projects {
        let mut rows = Vec::new();
        let source_name = source_name(project, project_id);
        if let Some(effect_ids) = project.get("buffEffectsIds").and_then(Value::as_array) {
            for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                if let Some(effect) = effects.get(effect_id) {
                    if let Some(row) = compact_effect(project_id, &source_name, effect) {
                        catalog
                            .buffs_by_id
                            .entry(effect_id.to_string())
                            .or_default()
                            .push(row.clone());
                        rows.push(row);
                    }
                }
            }
        }
        if !rows.is_empty() {
            catalog.research.insert(project_id.to_string(), rows);
        }
    }
}

fn add_modules(catalog: &mut CompactCatalog, specs: &Value) {
    let Some(buffs) = specs.get("starbaseBuffsSpecs").and_then(Value::as_object) else {
        return;
    };
    for (buff_id, effect) in buffs {
        let module_id = effect
            .pointer("/attributes/moduleId")
            .and_then(Value::as_str)
            .unwrap_or(buff_id);
        let source = source_name(effect, module_id);
        if let Some(row) = compact_effect(module_id, &source, effect) {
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
        }
    }
}

fn add_forbidden_tech(catalog: &mut CompactCatalog, tech_specs: &Value, buff_specs: &Value) {
    let Some(techs) = tech_specs
        .get("forbiddenTechSpecs")
        .and_then(Value::as_array)
    else {
        return;
    };
    let effects = buff_specs
        .get("forbiddenTechBuffsSpecs")
        .unwrap_or(&Value::Null);

    for tech in techs {
        let Some(tech_id) = tech.get("id").and_then(Value::as_str) else {
            continue;
        };
        let source = source_name(tech, tech_id);
        let mut rows = Vec::new();
        if let Some(tiers) = tech.get("tiers").and_then(Value::as_array) {
            for tier in tiers {
                if let Some(effect_ids) = tier.get("buffEffectsIds").and_then(Value::as_array) {
                    for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                        if let Some(effect) = effects.get(effect_id) {
                            if let Some(row) = compact_effect(tech_id, &source, effect) {
                                catalog
                                    .buffs_by_id
                                    .entry(effect_id.to_string())
                                    .or_default()
                                    .push(row.clone());
                                rows.push(row);
                            }
                        }
                    }
                }
            }
        }
        if !rows.is_empty() {
            catalog.forbidden_tech.insert(tech_id.to_string(), rows);
        }
    }
}

fn compact_effect(source_id: &str, source_name: &str, effect: &Value) -> Option<CompactEffect> {
    let modifier_code = effect.get("modifierCode")?.as_str()?.to_string();
    let values = effect
        .get("rankedBuffValues")
        .or_else(|| effect.get("rankedValues"))?
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect::<Vec<_>>();

    Some(CompactEffect {
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        modifier_label: format!("Modifier {modifier_code}"),
        modifier_code,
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

fn source_name(value: &Value, fallback_id: &str) -> String {
    value
        .pointer("/idRefs/locaId")
        .and_then(Value::as_str)
        .map(|loca| format!("loca:{loca}"))
        .unwrap_or_else(|| format!("id:{fallback_id}"))
}
