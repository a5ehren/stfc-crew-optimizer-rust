use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
struct CompactCombatCatalog {
    build_label: String,
    hulls: BTreeMap<String, CompactHull>,
    components: BTreeMap<String, CompactComponent>,
    ship_tier_modifiers: BTreeMap<String, BTreeMap<String, CompactBaseStats>>,
    client_ship_stat_lookup: BTreeMap<String, BTreeMap<String, CompactBaseStats>>,
    officer_core_stat_thresholds: BTreeMap<String, Vec<CompactCoreStatThreshold>>,
    modifier_effects: BTreeMap<String, Vec<CompactEffect>>,
}

#[derive(Debug, Clone, Serialize)]
struct CompactHull {
    id: String,
    name: String,
    hull_type: String,
    default_component_ids: Vec<String>,
    ship_bonus_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    core_stat_modifiers: Vec<CompactCoreStatModifier>,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct CompactCoreStatThreshold {
    threshold: f64,
    bonus: f64,
}

#[derive(Debug, Clone, Serialize)]
struct CompactCoreStatModifier {
    stat: String,
    #[serde(skip_serializing_if = "is_zero")]
    bonus: f64,
    #[serde(skip_serializing_if = "is_zero")]
    threshold: f64,
}

#[derive(Debug, Clone, Serialize)]
struct CompactComponent {
    id: String,
    name: String,
    component_type: String,
    #[serde(flatten)]
    stats: CompactBaseStats,
    #[serde(skip_serializing_if = "Option::is_none")]
    weapon: Option<CompactWeapon>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
struct CompactBaseStats {
    hull_hp: f64,
    shield_hp: f64,
    armor_plating: f64,
    shield_absorption: f64,
    shield_mitigation: f64,
    dodge: f64,
    accuracy: f64,
    armor_piercing: f64,
    shield_piercing: f64,
    hull_piercing: f64,
    crit_chance: f64,
    crit_modifier: f64,
}

#[derive(Debug, Clone, Serialize)]
struct CompactWeapon {
    id: String,
    name: String,
    minimum_damage: f64,
    maximum_damage: f64,
    shots: f64,
    warm_up: i64,
    cooldown: i64,
    accuracy: f64,
    penetration: f64,
    modulation: f64,
    crit_chance: f64,
    crit_modifier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct CompactEffect {
    source_id: String,
    source_name: String,
    modifier_code: String,
    modifier_label: String,
    op: String,
    values: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger_code: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    condition_codes: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    attributes: BTreeMap<String, Value>,
    show_percentage: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let decoded_dir = PathBuf::from(
        args.next()
            .expect("usage: build_combat_static_catalog <decoded-static-dir> <out-json>"),
    );
    let out_path = PathBuf::from(
        args.next()
            .expect("usage: build_combat_static_catalog <decoded-static-dir> <out-json>"),
    );

    let hull_specs = read_json(&decoded_dir.join("HullSpecs.json"))?;
    let component_specs = read_json(&decoded_dir.join("ComponentSpecs.json"))?;

    let mut stats = GenerationStats::default();
    let mut catalog = CompactCombatCatalog {
        build_label: "decoded-static-combat-v1".to_string(),
        hulls: collect_hulls(&hull_specs, &mut stats),
        components: collect_components(&component_specs, &mut stats),
        ship_tier_modifiers: BTreeMap::new(),
        client_ship_stat_lookup: BTreeMap::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
        modifier_effects: BTreeMap::new(),
    };

    if let Some(ship_tiers) = read_optional_json(&decoded_dir.join("ShipTierSpecs.json"))? {
        collect_ship_tiers(&mut catalog, &ship_tiers, &mut stats);
    }
    if let Some(value) = read_optional_json(&decoded_dir.join("ClientShipStatLookupSpecs.json"))? {
        catalog.client_ship_stat_lookup = collect_client_ship_stat_lookup(&value);
    }
    if let Some(value) =
        read_optional_json(&decoded_dir.join("OfficerCoreStatThresholdsSpecs.json"))?
    {
        catalog.officer_core_stat_thresholds = collect_officer_core_stat_thresholds(&value);
    }

    for file_name in [
        "OfficerAbilityBuffSpecs.json",
        "ResearchSpecs.json",
        "ShipBonusBuffSpecs.json",
        "ShipLevelUpBonusBuffsSpecs.json",
        "ConsumableBuffs.json",
    ] {
        if let Some(value) = read_optional_json(&decoded_dir.join(file_name))? {
            collect_effect_table(&mut catalog, &value, &mut stats);
            if file_name == "ShipBonusBuffSpecs.json" {
                collect_implicit_ship_bonus_ids(&mut catalog, &value);
            }
        }
    }
    if let Some(value) = read_optional_json(&decoded_dir.join("StarbaseBuffs.json"))? {
        collect_module_effects(&mut catalog, &value, &mut stats);
    }
    if let (Some(specs), Some(buffs)) = (
        read_optional_json(&decoded_dir.join("ForbiddenTechSpecs.json"))?,
        read_optional_json(&decoded_dir.join("ForbiddenTechBuffs.json"))?,
    ) {
        collect_forbidden_tech_effects(&mut catalog, &specs, &buffs, &mut stats);
    }

    let json = serde_json::to_string(&catalog)?;
    std::fs::write(out_path, json)?;
    stats.print_summary(&catalog);
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn read_optional_json(path: &Path) -> Result<Option<Value>, Box<dyn std::error::Error>> {
    if !path.exists() {
        return Ok(None);
    }
    read_json(path).map(Some)
}

#[derive(Debug, Default)]
struct GenerationStats {
    malformed_hulls: usize,
    malformed_components: usize,
    malformed_tiers: usize,
    malformed_effects: usize,
    malformed_value_entries: usize,
}

impl GenerationStats {
    fn print_summary(&self, catalog: &CompactCombatCatalog) {
        eprintln!(
            "combat static catalog: hulls={} components={} ship_tier_modifiers={} core_threshold_tables={} modifier_effects={} \
             skipped(malformed_hulls={}, malformed_components={}, malformed_tiers={}, malformed_effects={}, malformed_value_entries={})",
            catalog.hulls.len(),
            catalog.components.len(),
            catalog
                .ship_tier_modifiers
                .values()
                .map(BTreeMap::len)
                .sum::<usize>(),
            catalog.officer_core_stat_thresholds.len(),
            catalog.modifier_effects.len(),
            self.malformed_hulls,
            self.malformed_components,
            self.malformed_tiers,
            self.malformed_effects,
            self.malformed_value_entries,
        );
    }
}

fn collect_hulls(value: &Value, stats: &mut GenerationStats) -> BTreeMap<String, CompactHull> {
    let mut hulls = BTreeMap::new();
    for (fallback_id, hull) in collection_entries(value, &["hulls", "hullSpecs", "HullSpecs"]) {
        let Some(id) = string_field(hull, &["id", "hullId", "specId"]).or(fallback_id) else {
            stats.malformed_hulls += 1;
            continue;
        };
        let id_str = string_field(hull, &["idStr", "internalId", "name"]).unwrap_or("");
        let hull_type = inferred_hull_type(
            string_field(hull, &["hull_type", "hullType", "type"]),
            id_str,
        );
        hulls.insert(
            id.to_string(),
            CompactHull {
                id: id.to_string(),
                name: source_name(hull, id),
                hull_type,
                default_component_ids: string_array_field(
                    hull,
                    &[
                        "default_component_ids",
                        "defaultComponentIds",
                        "componentDefaults",
                        "componentIds",
                        "components",
                    ],
                )
                .into_iter()
                .filter(|component_id| is_real_component_id(component_id))
                .collect(),
                ship_bonus_ids: string_array_field(
                    hull,
                    &[
                        "all_ship_bonus_ids",
                        "allShipBonusIds",
                        "ship_bonus_ids",
                        "shipBonusIds",
                        "shipBonuses",
                    ],
                ),
                core_stat_modifiers: core_stat_modifiers_from_hull(hull),
            },
        );
    }
    hulls
}

fn inferred_hull_type(raw_hull_type: Option<&str>, id_str: &str) -> String {
    let raw_hull_type = raw_hull_type.unwrap_or_default();
    if !raw_hull_type.is_empty() && raw_hull_type != "HULLTYPE_UNKNOWN" {
        return raw_hull_type.to_string();
    }

    if id_str.contains("_Battleship_") {
        "HULLTYPE_BATTLESHIP".to_string()
    } else if id_str.contains("_Explorer_") {
        "HULLTYPE_EXPLORER".to_string()
    } else if id_str.contains("_Interceptor_") {
        "HULLTYPE_INTERCEPTOR".to_string()
    } else if id_str.contains("_Destroyer_") {
        "HULLTYPE_DESTROYER".to_string()
    } else if id_str.contains("_Survey_") {
        "HULLTYPE_SURVEY".to_string()
    } else if id_str.contains("_Armada") {
        "HULLTYPE_ARMADATARGET".to_string()
    } else {
        "HULLTYPE_UNKNOWN".to_string()
    }
}

fn core_stat_modifiers_from_hull(hull: &Value) -> Vec<CompactCoreStatModifier> {
    hull.get("coreStatModifiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|modifier| {
            let stat = modifier.get("type").and_then(Value::as_str)?;
            Some(CompactCoreStatModifier {
                stat: stat.to_string(),
                bonus: number_field(modifier, &["bonus"]),
                threshold: number_field(modifier, &["threshold"]),
            })
        })
        .collect()
}

fn collect_officer_core_stat_thresholds(
    value: &Value,
) -> BTreeMap<String, Vec<CompactCoreStatThreshold>> {
    let mut thresholds_by_stat = BTreeMap::new();
    for (fallback_stat, spec) in collection_entries(value, &["officerCoreStatThresholds"]) {
        let stat_key = spec
            .get("coreStatType")
            .and_then(Value::as_str)
            .and_then(officer_core_stat_key)
            .or_else(|| fallback_stat.and_then(officer_core_stat_key));
        let Some(stat_key) = stat_key else {
            continue;
        };
        let Some(raw_thresholds) = spec.get("thresholds") else {
            continue;
        };
        let mut thresholds = if let Some(raw_thresholds) = raw_thresholds.as_object() {
            raw_thresholds
                .iter()
                .filter_map(|(threshold, bonus)| {
                    Some(CompactCoreStatThreshold {
                        threshold: threshold.parse().ok()?,
                        bonus: number_value(bonus)?,
                    })
                })
                .collect::<Vec<_>>()
        } else {
            raw_thresholds
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|threshold| {
                    Some(CompactCoreStatThreshold {
                        threshold: number_field(threshold, &["statTotal"]),
                        bonus: number_field(threshold, &["statBonus"]),
                    })
                })
                .collect::<Vec<_>>()
        };
        thresholds.sort_by(|a, b| a.threshold.total_cmp(&b.threshold));
        thresholds
            .retain(|threshold| threshold.threshold.is_finite() && threshold.bonus.is_finite());
        if !thresholds.is_empty() {
            thresholds_by_stat.insert(stat_key.to_string(), thresholds);
        }
    }
    thresholds_by_stat
}

fn officer_core_stat_key(value: &str) -> Option<&'static str> {
    match value {
        "1" | "OFFICERCORESTATTYPE_ATTACK" | "ATTACK" => Some("1"),
        "2" | "OFFICERCORESTATTYPE_DEFENSE" | "DEFENSE" => Some("2"),
        "3" | "OFFICERCORESTATTYPE_HEALTH" | "HEALTH" => Some("3"),
        _ => None,
    }
}

fn collect_components(
    value: &Value,
    stats: &mut GenerationStats,
) -> BTreeMap<String, CompactComponent> {
    let mut components = BTreeMap::new();
    for (fallback_id, component) in collection_entries(
        value,
        &[
            "components",
            "componentSpecs",
            "ComponentSpecs",
            "shipComponents",
        ],
    ) {
        let Some(id) = string_field(component, &["id", "componentId", "specId"]).or(fallback_id)
        else {
            stats.malformed_components += 1;
            continue;
        };
        let component_type = string_field(
            component,
            &["component_type", "componentType", "type", "componentClass"],
        )
        .unwrap_or_else(|| infer_component_type(component));
        let name = source_name(component, id);
        let stats_row = component_stats(component);
        let weapon = is_weapon_type(component_type)
            .then(|| weapon_stats(id, &name, component))
            .flatten()
            .or_else(|| {
                nested_value(component, &["weapon", "weaponStats"])
                    .map(|weapon| weapon_from_value(id, &name, weapon))
            });

        components.insert(
            id.to_string(),
            CompactComponent {
                id: id.to_string(),
                name,
                component_type: component_type.to_string(),
                stats: stats_row,
                weapon,
            },
        );
    }
    components
}

fn collect_ship_tiers(
    catalog: &mut CompactCombatCatalog,
    value: &Value,
    stats: &mut GenerationStats,
) {
    for (fallback_id, tier_row) in collection_entries(
        value,
        &["shipTierSpecs", "ShipTierSpecs", "shipTiers", "tiers"],
    ) {
        let Some(hull_id) =
            string_field(tier_row, &["hullId", "shipId", "shipSpecId", "id"]).or(fallback_id)
        else {
            stats.malformed_tiers += 1;
            continue;
        };

        if let Some(tier_object) = tier_row.as_object() {
            for (tier, tier_value) in tier_object {
                if tier.parse::<i64>().is_ok() && tier_value.is_object() {
                    catalog
                        .ship_tier_modifiers
                        .entry(hull_id.to_string())
                        .or_default()
                        .insert(tier.to_string(), base_stats(tier_value));
                }
            }
        }

        if let Some(tier_modifiers) = tier_row.get("tierStatModifiers").and_then(Value::as_object) {
            for (tier, tier_value) in tier_modifiers {
                let Some(stat_modifiers) =
                    tier_value.get("statModifiers").and_then(Value::as_object)
                else {
                    stats.malformed_tiers += 1;
                    continue;
                };
                let mapped_stats = stats_from_codes(stat_modifiers);
                if !mapped_stats.is_zero() {
                    catalog
                        .ship_tier_modifiers
                        .entry(hull_id.to_string())
                        .or_default()
                        .insert(tier.to_string(), mapped_stats);
                }
            }
        }

        if let Some(tiers) = tier_row.get("tiers").and_then(Value::as_array) {
            for tier in tiers {
                let Some(tier_id) = integer_field(tier, &["tier", "tierId", "level"]) else {
                    stats.malformed_tiers += 1;
                    continue;
                };
                catalog
                    .ship_tier_modifiers
                    .entry(hull_id.to_string())
                    .or_default()
                    .insert(tier_id.to_string(), base_stats(tier));
            }
        } else if let Some(tier_id) = integer_field(tier_row, &["tier", "tierId", "level"]) {
            catalog
                .ship_tier_modifiers
                .entry(hull_id.to_string())
                .or_default()
                .insert(tier_id.to_string(), base_stats(tier_row));
        }
    }
}

fn collect_client_ship_stat_lookup(
    value: &Value,
) -> BTreeMap<String, BTreeMap<String, CompactBaseStats>> {
    let rows = value
        .get("clientShipStatLookupSpecs")
        .and_then(|specs| specs.get("shipStats"))
        .or_else(|| value.get("shipStats"))
        .unwrap_or(value);
    let row_values: Vec<&Value> = if let Some(array) = rows.as_array() {
        array.iter().collect()
    } else if let Some(object) = rows.as_object() {
        object.values().collect()
    } else {
        Vec::new()
    };

    let mut lookup = BTreeMap::new();
    for row in row_values {
        let Some(level) = integer_field(row, &["level"]) else {
            continue;
        };
        let mut by_hull_type = BTreeMap::new();
        for (hull_type, prefix) in [
            ("HULLTYPE_BATTLESHIP", "battleship"),
            ("HULLTYPE_DESTROYER", "destroyer"),
            ("HULLTYPE_EXPLORER", "explorer"),
            ("HULLTYPE_SURVEY", "survey"),
            ("HULLTYPE_DEFENSE", "defense"),
        ] {
            let stats = client_ship_lookup_stats(row, prefix);
            if !stats.is_zero() {
                by_hull_type.insert(hull_type.to_string(), stats);
            }
        }
        if !by_hull_type.is_empty() {
            lookup.insert(level.to_string(), by_hull_type);
        }
    }
    lookup
}

fn client_ship_lookup_stats(row: &Value, prefix: &str) -> CompactBaseStats {
    CompactBaseStats {
        accuracy: lookup_number(row, prefix, "Accuracy"),
        armor_piercing: lookup_number(row, prefix, "Penetration"),
        shield_piercing: lookup_number(row, prefix, "Modulation"),
        dodge: lookup_number(row, prefix, "Dodge"),
        armor_plating: lookup_number(row, prefix, "Plating"),
        shield_absorption: lookup_number(row, prefix, "Absorption"),
        ..CompactBaseStats::default()
    }
}

fn lookup_number(row: &Value, prefix: &str, suffix: &str) -> f64 {
    row.get(format!("{prefix}{suffix}"))
        .and_then(number_value)
        .unwrap_or_default()
}

fn collect_effect_table(
    catalog: &mut CompactCombatCatalog,
    value: &Value,
    stats: &mut GenerationStats,
) {
    let effect_lookup = effect_lookup(value);
    for (fallback_id, source) in collection_entries(
        value,
        &[
            "researchProjects",
            "officerAbilitySpecs",
            "starbaseBuffsSpecs",
            "forbiddenTechBuffsSpecs",
            "shipBonusSpecs",
            "shipBonusBuffSpecs",
            "shipLevelUpBonusBuffsSpecs",
            "consumableBuffsSpecs",
            "buffs",
            "effects",
        ],
    ) {
        let Some(source_id) = string_field(source, &["id", "buffId", "effectId"]).or(fallback_id)
        else {
            stats.malformed_effects += 1;
            continue;
        };
        let source_name = source_name(source, source_id);
        let mut rows = Vec::new();
        if let Some(effect_ids) =
            string_array_field_opt(source, &["buffEffectsIds", "effectIds", "effectsIds"])
        {
            for effect_id in effect_ids {
                let Some(effect) = effect_lookup.get(effect_id.as_str()) else {
                    continue;
                };
                if let Some(row) = compact_effect(source_id, &source_name, effect, stats) {
                    insert_modifier_effect(catalog, &effect_id, row.clone());
                    rows.push(row);
                }
            }
        } else if !has_direct_effect_shape(source) {
            catalog
                .modifier_effects
                .entry(source_id.to_string())
                .or_default();
            continue;
        } else if let Some(row) = compact_effect(source_id, &source_name, source, stats) {
            rows.push(row);
        }

        if !rows.is_empty() {
            insert_modifier_effects(catalog, source_id, rows);
        }
    }
}

fn collect_module_effects(
    catalog: &mut CompactCombatCatalog,
    value: &Value,
    stats: &mut GenerationStats,
) {
    for (fallback_id, effect) in collection_entries(value, &["starbaseBuffsSpecs", "buffs"]) {
        let Some(buff_id) = string_field(effect, &["id", "buffId", "effectId"]).or(fallback_id)
        else {
            stats.malformed_effects += 1;
            continue;
        };
        let module_id = effect
            .pointer("/attributes/moduleId")
            .and_then(Value::as_str)
            .unwrap_or(buff_id);
        let source_name = source_name(effect, module_id);
        if let Some(row) = compact_effect(module_id, &source_name, effect, stats) {
            insert_modifier_effect(catalog, buff_id, row.clone());
            insert_modifier_effect(catalog, module_id, row);
        }
    }
}

fn collect_forbidden_tech_effects(
    catalog: &mut CompactCombatCatalog,
    specs: &Value,
    buffs: &Value,
    stats: &mut GenerationStats,
) {
    let effect_lookup = effect_lookup(buffs);
    for (fallback_id, tech) in collection_entries(specs, &["forbiddenTechSpecs", "techs"]) {
        let Some(tech_id) = string_field(tech, &["id", "forbiddenTechId"]).or(fallback_id) else {
            stats.malformed_effects += 1;
            continue;
        };
        let source_name = source_name(tech, tech_id);
        let mut rows = Vec::new();
        if let Some(tiers) = tech.get("tiers").and_then(Value::as_array) {
            for tier in tiers {
                if let Some(effect_ids) =
                    string_array_field_opt(tier, &["buffEffectsIds", "effectIds", "effectsIds"])
                {
                    for effect_id in effect_ids {
                        let Some(effect) = effect_lookup.get(effect_id.as_str()) else {
                            stats.malformed_effects += 1;
                            continue;
                        };
                        if let Some(row) = compact_effect(tech_id, &source_name, effect, stats) {
                            insert_modifier_effect(catalog, &effect_id, row.clone());
                            rows.push(row);
                        }
                    }
                }
            }
        }
        if rows.is_empty() {
            catalog
                .modifier_effects
                .entry(tech_id.to_string())
                .or_default();
        } else {
            insert_modifier_effects(catalog, tech_id, rows);
        }
    }
}

fn collect_implicit_ship_bonus_ids(catalog: &mut CompactCombatCatalog, value: &Value) {
    for (fallback_id, spec) in collection_entries(value, &["shipBonusSpecs", "shipBonusBuffSpecs"])
    {
        let Some(buff_id) = string_field(spec, &["id", "buffId", "effectId"]).or(fallback_id)
        else {
            continue;
        };
        let Some(hull) = catalog.hulls.get_mut(buff_id) else {
            continue;
        };
        if !hull
            .ship_bonus_ids
            .iter()
            .any(|ship_bonus_id| ship_bonus_id == buff_id)
        {
            hull.ship_bonus_ids.push(buff_id.to_string());
        }
    }
}

fn insert_modifier_effect(catalog: &mut CompactCombatCatalog, lookup_id: &str, row: CompactEffect) {
    let entry = catalog
        .modifier_effects
        .entry(lookup_id.to_string())
        .or_default();
    if !entry.iter().any(|existing| existing == &row) {
        entry.push(row);
    }
}

fn insert_modifier_effects(
    catalog: &mut CompactCombatCatalog,
    lookup_id: &str,
    rows: Vec<CompactEffect>,
) {
    for row in rows {
        insert_modifier_effect(catalog, lookup_id, row);
    }
}

fn has_direct_effect_shape(source: &Value) -> bool {
    string_field(source, &["modifierCode", "modifier_code", "modifier"]).is_some()
        || nested_value(
            source,
            &["rankedBuffValues", "rankedValues", "values", "buffValues"],
        )
        .is_some()
        || string_field(source, &["op", "operation"]).is_some()
}

fn effect_lookup(value: &Value) -> BTreeMap<String, &Value> {
    let mut lookup = BTreeMap::new();
    for (fallback_id, effect) in collection_entries(
        value,
        &[
            "researchEffects",
            "officerAbilitySpecs",
            "starbaseBuffsSpecs",
            "forbiddenTechBuffsSpecs",
            "shipBonusSpecs",
            "shipBonusBuffSpecs",
            "shipLevelUpBonusBuffsSpecs",
            "consumableBuffsSpecs",
            "buffs",
            "effects",
        ],
    ) {
        if let Some(id) = string_field(effect, &["id", "buffId", "effectId"]).or(fallback_id) {
            lookup.insert(id.to_string(), effect);
        }
    }
    lookup
}

fn compact_effect(
    source_id: &str,
    source_name: &str,
    effect: &Value,
    stats: &mut GenerationStats,
) -> Option<CompactEffect> {
    let Some(modifier_code) = string_field(effect, &["modifierCode", "modifier_code", "modifier"])
    else {
        stats.malformed_effects += 1;
        return None;
    };
    let Some(value_entries) = nested_value(
        effect,
        &["rankedBuffValues", "rankedValues", "values", "buffValues"],
    )
    .and_then(Value::as_array) else {
        stats.malformed_effects += 1;
        return None;
    };
    let values = numeric_values(value_entries, stats)?;

    Some(CompactEffect {
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        modifier_code: modifier_code.to_string(),
        modifier_label: format!("Modifier {modifier_code}"),
        op: string_field(effect, &["op", "operation"])
            .unwrap_or("BUFFOPERATION_UNKNOWN")
            .to_string(),
        values,
        target_code: scalar_string_field(effect, &["targetCode", "target_code"]),
        trigger_code: scalar_string_field(effect, &["triggerCode", "trigger_code"]),
        condition_codes: scalar_string_array_field(effect, &["conditionCodes", "condition_codes"]),
        attributes: object_field(effect, &["attributes"]),
        show_percentage: bool_field(effect, &["showPercentage", "show_percentage"])
            .unwrap_or(false),
    })
}

fn collection_entries<'a>(value: &'a Value, names: &[&str]) -> Vec<(Option<&'a str>, &'a Value)> {
    let collection = names
        .iter()
        .find_map(|name| value.get(*name))
        .unwrap_or(value);

    if let Some(object) = collection.as_object() {
        object
            .iter()
            .map(|(key, value)| (Some(key.as_str()), value))
            .collect()
    } else if let Some(array) = collection.as_array() {
        array.iter().map(|value| (None, value)).collect()
    } else {
        Vec::new()
    }
}

fn base_stats(value: &Value) -> CompactBaseStats {
    CompactBaseStats {
        hull_hp: number_field(value, &["hull_hp", "hullHp", "health", "hitpoints"]),
        shield_hp: number_field(value, &["shield_hp", "shieldHp", "shieldHealth"]),
        armor_plating: number_field(value, &["armor_plating", "armorPlating", "armor"]),
        shield_absorption: number_field(
            value,
            &["shield_absorption", "shieldAbsorption", "shieldDeflection"],
        ),
        shield_mitigation: number_field(value, &["shield_mitigation", "shieldMitigation"]),
        dodge: number_field(value, &["dodge", "impulseDodge"]),
        accuracy: number_field(value, &["accuracy"]),
        armor_piercing: number_field(value, &["armor_piercing", "armorPiercing", "penetration"]),
        shield_piercing: number_field(value, &["shield_piercing", "shieldPiercing", "modulation"]),
        hull_piercing: number_field(value, &["hull_piercing", "hullPiercing"]),
        crit_chance: number_field(value, &["crit_chance", "critChance"]),
        crit_modifier: number_field(value, &["crit_modifier", "critModifier"]),
    }
}

fn component_stats(value: &Value) -> CompactBaseStats {
    let mut stats = base_stats(value);
    if let Some(armor) = value.get("armorSpec") {
        stats.hull_hp += number_field(armor, &["hp"]);
        stats.armor_plating += number_field(armor, &["plating"]);
    }
    if let Some(shield) = value.get("shieldSpec") {
        stats.shield_hp += number_field(shield, &["hp"]);
        stats.shield_absorption += number_field(shield, &["absorption"]);
        stats.shield_mitigation += number_field(shield, &["mitigation"]);
    }
    if let Some(impulse) = value.get("impulseSpec") {
        stats.dodge += number_field(impulse, &["dodge"]);
    }
    stats
}

fn stats_from_codes(stat_modifiers: &serde_json::Map<String, Value>) -> CompactBaseStats {
    let mut stats = CompactBaseStats::default();
    for (code, value) in stat_modifiers {
        let amount = number_value(value).unwrap_or_default();
        match code.as_str() {
            "60" => stats.shield_hp += amount,
            "61" => stats.hull_hp += amount,
            "11" => stats.dodge += amount,
            "-3" | "12" => stats.armor_plating += amount,
            "-2" | "13" => stats.shield_absorption += amount,
            "6" => stats.accuracy += amount,
            "7" => stats.armor_piercing += amount,
            "8" => stats.shield_piercing += amount,
            "9" => stats.crit_chance += amount,
            "10" => stats.crit_modifier += amount,
            _ => {}
        }
    }
    stats
}

impl CompactBaseStats {
    fn is_zero(&self) -> bool {
        self.hull_hp == 0.0
            && self.shield_hp == 0.0
            && self.armor_plating == 0.0
            && self.shield_absorption == 0.0
            && self.shield_mitigation == 0.0
            && self.dodge == 0.0
            && self.accuracy == 0.0
            && self.armor_piercing == 0.0
            && self.shield_piercing == 0.0
            && self.hull_piercing == 0.0
            && self.crit_chance == 0.0
            && self.crit_modifier == 0.0
    }
}

fn weapon_stats(id: &str, name: &str, value: &Value) -> Option<CompactWeapon> {
    value
        .get("weaponSpec")
        .and_then(|weapon| weapon.get("attack"))
        .map(|attack| weapon_from_value(id, name, attack))
        .or_else(|| {
            nested_value(value, &["weapon", "weaponStats"])
                .map(|weapon| weapon_from_value(id, name, weapon))
                .or_else(|| {
                    (number_field(value, &["minimum_damage", "minimumDamage", "minDamage"]) > 0.0
                        || number_field(value, &["maximum_damage", "maximumDamage", "maxDamage"])
                            > 0.0)
                        .then(|| weapon_from_value(id, name, value))
                })
        })
}

fn weapon_from_value(id: &str, name: &str, value: &Value) -> CompactWeapon {
    CompactWeapon {
        id: id.to_string(),
        name: name.to_string(),
        minimum_damage: number_field(value, &["minimum_damage", "minimumDamage", "minDamage"]),
        maximum_damage: number_field(value, &["maximum_damage", "maximumDamage", "maxDamage"]),
        shots: number_field(value, &["shots", "shotCount"]),
        warm_up: integer_field(value, &["warm_up", "warmUp", "warmup"]).unwrap_or_default(),
        cooldown: integer_field(value, &["cooldown", "coolDown"]).unwrap_or_default(),
        accuracy: number_field(value, &["accuracy"]),
        penetration: number_field(value, &["penetration", "armorPiercing"]),
        modulation: number_field(value, &["modulation", "shieldPiercing"]),
        crit_chance: number_field(value, &["crit_chance", "critChance"]),
        crit_modifier: number_field(value, &["crit_modifier", "critModifier"]),
    }
}

fn numeric_values(values: &[Value], stats: &mut GenerationStats) -> Option<Vec<f64>> {
    let mut parsed = Vec::with_capacity(values.len());
    for value in values {
        let Some(number) = number_value(value) else {
            stats.malformed_value_entries += 1;
            stats.malformed_effects += 1;
            return None;
        };
        parsed.push(number);
    }
    Some(parsed)
}

fn source_name(value: &Value, fallback_id: &str) -> String {
    string_field(value, &["name", "displayName"])
        .map(ToString::to_string)
        .or_else(|| {
            value
                .pointer("/idRefs/locaId")
                .and_then(Value::as_str)
                .map(|loca| format!("loca:{loca}"))
        })
        .unwrap_or_else(|| format!("id:{fallback_id}"))
}

fn string_array_field(value: &Value, names: &[&str]) -> Vec<String> {
    string_array_field_opt(value, names).unwrap_or_default()
}

fn string_array_field_opt(value: &Value, names: &[&str]) -> Option<Vec<String>> {
    nested_value(value, names).and_then(|field| {
        field.as_array().map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    scalar_string_value(item).or_else(|| {
                        string_field(item, &["id", "componentId"]).map(ToString::to_string)
                    })
                })
                .collect()
        })
    })
}

fn scalar_string_array_field(value: &Value, names: &[&str]) -> Vec<String> {
    nested_value(value, names)
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(scalar_string_value).collect())
        .unwrap_or_default()
}

fn scalar_string_field(value: &Value, names: &[&str]) -> Option<String> {
    nested_value(value, names).and_then(scalar_string_value)
}

fn scalar_string_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(i64::from(*value).to_string()),
        _ => None,
    }
}

fn object_field(value: &Value, names: &[&str]) -> BTreeMap<String, Value> {
    nested_value(value, names)
        .and_then(Value::as_object)
        .map(|object| {
            object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn string_field<'a>(value: &'a Value, names: &[&str]) -> Option<&'a str> {
    nested_value(value, names).and_then(Value::as_str)
}

fn bool_field(value: &Value, names: &[&str]) -> Option<bool> {
    nested_value(value, names).and_then(Value::as_bool)
}

fn is_zero(value: &f64) -> bool {
    value.abs() <= f64::EPSILON
}

fn number_field(value: &Value, names: &[&str]) -> f64 {
    names
        .iter()
        .find_map(|name| nested_value(value, &[*name]).and_then(number_value))
        .or_else(|| {
            value.get("attributes").and_then(|attributes| {
                names
                    .iter()
                    .find_map(|name| nested_value(attributes, &[*name]).and_then(number_value))
            })
        })
        .unwrap_or_default()
}

fn integer_field(value: &Value, names: &[&str]) -> Option<i64> {
    names
        .iter()
        .find_map(|name| nested_value(value, &[*name]).and_then(integer_value))
}

fn nested_value<'a>(value: &'a Value, names: &[&str]) -> Option<&'a Value> {
    names.iter().find_map(|name| value.get(*name))
}

fn is_weapon_type(component_type: &str) -> bool {
    component_type == "COMPONENTTYPE_WEAPON"
}

fn infer_component_type(component: &Value) -> &'static str {
    if component.get("armorSpec").is_some() {
        "COMPONENTTYPE_ARMOR"
    } else if component.get("shieldSpec").is_some() {
        "COMPONENTTYPE_SHIELD"
    } else if component.get("impulseSpec").is_some() {
        "COMPONENTTYPE_IMPULSE"
    } else if component.get("warpSpec").is_some() {
        "COMPONENTTYPE_WARP"
    } else if component.get("weaponSpec").is_some() {
        "COMPONENTTYPE_WEAPON"
    } else {
        "COMPONENTTYPE_UNKNOWN"
    }
}

fn is_real_component_id(component_id: &str) -> bool {
    component_id != "-1" && !component_id.is_empty()
}

fn number_value(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|value| value.parse::<f64>().ok()))
}

fn integer_value(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|value| value.parse::<i64>().ok()))
}
