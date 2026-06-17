use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use stfc_crew_optimizer_rust::core::static_catalog::{
    CoreStatModifier, CoreStatThreshold, OfficerSpec, ShipSpec, TargetSpec,
};
use stfc_crew_optimizer_rust::core::stfc_localization::{
    StfcLanguage, StfcLocalization, StfcLocalizationClient,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CompactCatalog {
    build_label: String,
    game_data_version: String,
    research: BTreeMap<String, Vec<CompactEffect>>,
    modules: BTreeMap<String, Vec<CompactEffect>>,
    forbidden_tech: BTreeMap<String, BTreeMap<String, Vec<CompactEffect>>>,
    buffs_by_id: BTreeMap<String, Vec<CompactEffect>>,
    targets: Vec<TargetSpec>,
    ships: Vec<ShipSpec>,
    officers: Vec<OfficerSpec>,
    #[serde(default)]
    non_crew_officer_ids: Vec<String>,
    #[serde(default)]
    officer_core_stat_multipliers: BTreeMap<u32, BTreeMap<String, f64>>,
    #[serde(default)]
    officer_core_stat_thresholds: BTreeMap<String, Vec<CoreStatThreshold>>,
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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct OptimizerCatalogOverlay {
    #[serde(default)]
    game_data_version: String,
    #[serde(default)]
    targets: Vec<TargetSpec>,
    #[serde(default)]
    ships: Vec<ShipSpec>,
    #[serde(default)]
    officers: Vec<OfficerSpec>,
    #[serde(default)]
    non_crew_officer_ids: Vec<String>,
    #[serde(default)]
    officer_core_stat_multipliers: BTreeMap<u32, BTreeMap<String, f64>>,
    #[serde(default)]
    officer_core_stat_thresholds: BTreeMap<String, Vec<CoreStatThreshold>>,
}

struct BuildArgs {
    decoded_dir: PathBuf,
    out_path: PathBuf,
    stfc_language: StfcLanguage,
    stfc_localization_cache_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
struct CatalogLocalization {
    language: StfcLanguage,
    legacy: BTreeMap<String, String>,
    stfc: StfcLocalization,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args()?;
    let decoded_dir = &args.decoded_dir;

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
        game_data_version: "decoded-static-compact-v1".to_string(),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
        targets: Vec::new(),
        ships: Vec::new(),
        officers: Vec::new(),
        non_crew_officer_ids: Vec::new(),
        officer_core_stat_multipliers: BTreeMap::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let mut stats = GenerationStats::default();
    let localization = load_localization_index(&args)?;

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
    add_hostile_targets_from_decoded(&mut catalog, decoded_dir, &localization, &mut stats)?;
    add_officers_from_decoded(&mut catalog, decoded_dir, &localization, &mut stats)?;
    add_officer_core_stat_tables(&mut catalog, decoded_dir)?;
    apply_optimizer_overlay(&mut catalog, decoded_dir)?;

    let json = serde_json::to_string_pretty(&catalog)?;
    std::fs::write(&args.out_path, json)?;
    stats.print_summary(&catalog);
    Ok(())
}

fn parse_args() -> Result<BuildArgs, Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 2 {
        return Err(invalid_input(
            "usage: build_static_catalog <decoded-static-dir> <out-json> [--stfc-localization-cache-dir <dir>] [--stfc-language <code>]",
        ));
    }

    let mut parsed = BuildArgs {
        decoded_dir: PathBuf::from(&args[0]),
        out_path: PathBuf::from(&args[1]),
        stfc_language: StfcLanguage::En,
        stfc_localization_cache_dir: None,
    };
    let mut index = 2;
    while index < args.len() {
        match args[index].as_str() {
            "--stfc-localization-cache-dir" | "--localization-cache-dir" => {
                index += 1;
                let Some(path) = args.get(index) else {
                    return Err(invalid_input(
                        "--stfc-localization-cache-dir requires a directory path",
                    ));
                };
                parsed.stfc_localization_cache_dir = Some(PathBuf::from(path));
            }
            "--stfc-language" | "--language" => {
                index += 1;
                let Some(code) = args.get(index) else {
                    return Err(invalid_input("--stfc-language requires a language code"));
                };
                parsed.stfc_language = StfcLanguage::from_code(code).ok_or_else(|| {
                    invalid_input(format!("unsupported STFC localization language: {code}"))
                })?;
            }
            other => return Err(invalid_input(format!("unknown argument: {other}"))),
        }
        index += 1;
    }

    Ok(parsed)
}

fn invalid_input(message: impl Into<String>) -> Box<dyn std::error::Error> {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.into()).into()
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn add_hostile_targets_from_decoded(
    catalog: &mut CompactCatalog,
    decoded_dir: &Path,
    localization: &CatalogLocalization,
    stats: &mut GenerationStats,
) -> Result<(), Box<dyn std::error::Error>> {
    let hull_specs_path = decoded_dir.join("HullSpecs.json");
    let component_specs_path = decoded_dir.join("ComponentSpecs.json");
    if !hull_specs_path.exists() || !component_specs_path.exists() {
        return Ok(());
    }

    let hull_specs = read_json(&hull_specs_path)?;
    let component_specs = read_json(&component_specs_path)?;
    let hull_specs = required_object(&hull_specs, "HullSpecs.json", "hullSpecs")?;
    let component_specs =
        required_object(&component_specs, "ComponentSpecs.json", "componentSpecs")?;
    let ship_bonus_specs = read_optional_object(
        &decoded_dir.join("ShipBonusBuffSpecs.json"),
        "ShipBonusBuffSpecs.json",
        "shipBonusSpecs",
    )?;
    let counter_index = specialty_counter_index(hull_specs, &ship_bonus_specs);

    let mut targets = hull_specs
        .values()
        .filter_map(|hull| target_from_hull(hull, component_specs, localization, stats))
        .collect::<Vec<_>>();
    targets.sort_by(|a, b| {
        a.family_name
            .cmp(&b.family_name)
            .then_with(|| a.level.cmp(&b.level))
            .then_with(|| a.id.cmp(&b.id))
    });
    stats.hostile_targets = targets.len();
    if !targets.is_empty() {
        catalog.targets = targets;
    }

    let mut ships = hull_specs
        .values()
        .filter_map(|hull| ship_from_hull(hull, component_specs, localization))
        .collect::<Vec<_>>();
    ships.sort_by(|a, b| {
        a.display_name
            .cmp(&b.display_name)
            .then_with(|| a.id.cmp(&b.id))
    });
    stats.player_ships = ships.len();
    if !ships.is_empty() {
        catalog.ships = ships;
    }
    apply_specialty_counters(catalog, &counter_index);
    Ok(())
}

fn add_officers_from_decoded(
    catalog: &mut CompactCatalog,
    decoded_dir: &Path,
    localization: &CatalogLocalization,
    stats: &mut GenerationStats,
) -> Result<(), Box<dyn std::error::Error>> {
    let officer_specs_path = decoded_dir.join("OfficerSpecs.json");
    if !officer_specs_path.exists() {
        return Ok(());
    }

    let officer_specs = read_json(&officer_specs_path)?;
    let officer_specs = required_object(&officer_specs, "OfficerSpecs.json", "officerSpecs")?;
    let ability_specs = read_optional_object(
        &decoded_dir.join("OfficerAbilityBuffSpecs.json"),
        "OfficerAbilityBuffSpecs.json",
        "officerAbilitySpecs",
    )?;
    let portrait_names = crew_portrait_display_names();
    let mut officers = Vec::new();
    let mut non_crew_officer_ids = Vec::new();
    for officer in officer_specs.values() {
        if is_non_crew_officer(officer) {
            if let Some(id) = scalar_string(officer.get("id")) {
                non_crew_officer_ids.push(id);
            }
            stats.skipped_officers += 1;
            continue;
        }
        if let Some(officer) = officer_from_spec(
            officer,
            &ability_specs,
            &portrait_names,
            localization,
            stats,
        ) {
            officers.push(officer);
        }
    }
    officers.sort_by(|a, b| {
        a.display_name
            .cmp(&b.display_name)
            .then_with(|| a.id.cmp(&b.id))
    });
    non_crew_officer_ids.sort();
    non_crew_officer_ids.dedup();
    stats.officers = officers.len();
    if !officers.is_empty() {
        catalog.officers = officers;
    }
    if !non_crew_officer_ids.is_empty() {
        catalog.non_crew_officer_ids = non_crew_officer_ids;
    }
    Ok(())
}

fn add_officer_core_stat_tables(
    catalog: &mut CompactCatalog,
    decoded_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let core_stat_specs = read_optional_object(
        &decoded_dir.join("OfficerCoreStatSpecs.json"),
        "OfficerCoreStatSpecs.json",
        "officerCoreStatSpecs",
    )?;
    let mut multipliers = BTreeMap::new();
    for (fallback_level, spec) in &core_stat_specs {
        let level = scalar_u32(spec.get("level"))
            .or_else(|| fallback_level.parse::<u32>().ok())
            .unwrap_or_default();
        if level == 0 {
            continue;
        }
        let Some(stats) = spec.get("stats").and_then(Value::as_object) else {
            continue;
        };
        let rarity_multipliers = stats
            .iter()
            .filter_map(|(rarity, value)| Some((rarity.clone(), scalar_f64(Some(value))?)))
            .collect::<BTreeMap<_, _>>();
        if !rarity_multipliers.is_empty() {
            multipliers.insert(level, rarity_multipliers);
        }
    }
    if !multipliers.is_empty() {
        catalog.officer_core_stat_multipliers = multipliers;
    }

    let threshold_specs = read_optional_object(
        &decoded_dir.join("OfficerCoreStatThresholdsSpecs.json"),
        "OfficerCoreStatThresholdsSpecs.json",
        "officerCoreStatThresholds",
    )?;
    let mut thresholds_by_stat = BTreeMap::new();
    for (fallback_stat, spec) in &threshold_specs {
        let stat_key = spec
            .get("coreStatType")
            .and_then(Value::as_str)
            .and_then(officer_core_stat_key)
            .or_else(|| officer_core_stat_key(fallback_stat));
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
                    Some(CoreStatThreshold {
                        threshold: threshold.parse().ok()?,
                        bonus: scalar_f64(Some(bonus))?,
                    })
                })
                .collect::<Vec<_>>()
        } else {
            raw_thresholds
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|threshold| {
                    Some(CoreStatThreshold {
                        threshold: scalar_f64(threshold.get("statTotal"))?,
                        bonus: scalar_f64(threshold.get("statBonus"))?,
                    })
                })
                .collect::<Vec<_>>()
        };
        thresholds.sort_by(|a, b| a.threshold.total_cmp(&b.threshold));
        if !thresholds.is_empty() {
            thresholds_by_stat.insert(stat_key.to_string(), thresholds);
        }
    }
    if !thresholds_by_stat.is_empty() {
        catalog.officer_core_stat_thresholds = thresholds_by_stat;
    }

    Ok(())
}

fn read_optional_object(
    path: &Path,
    file_name: &str,
    key: &str,
) -> Result<Map<String, Value>, Box<dyn std::error::Error>> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let root = read_json(path)?;
    Ok(required_object(&root, file_name, key)?.clone())
}

fn load_localization_index(
    args: &BuildArgs,
) -> Result<CatalogLocalization, Box<dyn std::error::Error>> {
    let legacy = load_legacy_localization_index(&args.decoded_dir)?;
    let stfc = if let Some(cache_dir) = args.stfc_localization_cache_dir.as_deref() {
        load_stfc_localization(cache_dir, args.stfc_language)?
    } else {
        StfcLocalization::default()
    };

    Ok(CatalogLocalization {
        language: args.stfc_language,
        legacy,
        stfc,
    })
}

fn load_legacy_localization_index(
    decoded_dir: &Path,
) -> Result<BTreeMap<String, String>, Box<dyn std::error::Error>> {
    let path = decoded_dir.join("LocalizationCacheData.json");
    if !path.exists() {
        return Ok(fallback_localization_index());
    }

    let data = read_json(&path)?;
    let mut translations = fallback_localization_index();
    let Some(categories) = data.get("categories").and_then(Value::as_object) else {
        return Ok(translations);
    };

    for category in categories.values() {
        let Some(category_translations) = category.get("translations").and_then(Value::as_object)
        else {
            continue;
        };
        for (translation_key, translation) in category_translations {
            let Some(text) = translation.get("text").and_then(Value::as_str) else {
                continue;
            };
            let key =
                scalar_string(translation.get("key")).unwrap_or_else(|| translation_key.clone());
            if !text.trim().is_empty() {
                translations.insert(key, text.trim().to_string());
            }
        }
    }

    Ok(translations)
}

fn load_stfc_localization(
    cache_dir: &Path,
    language: StfcLanguage,
) -> Result<StfcLocalization, Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Runtime::new()?;
    Ok(runtime.block_on(async {
        StfcLocalizationClient::new(cache_dir)
            .load_or_fetch_language(language)
            .await
    })?)
}

impl CatalogLocalization {
    fn ship_name(&self, loca_id: &str) -> Option<String> {
        self.stfc
            .ship_name(self.language, loca_id)
            .map(str::to_string)
            .or_else(|| {
                self.lookup_legacy([
                    loca_id.to_string(),
                    format!("ship_name_{loca_id}"),
                    format!("ship_{loca_id}"),
                    format!("marauder_name_only_{loca_id}"),
                ])
            })
    }

    fn officer_name(&self, loca_id: &str) -> Option<String> {
        self.stfc
            .officer_name(self.language, loca_id)
            .map(str::to_string)
            .or_else(|| {
                self.lookup_legacy([format!("officer_name_{loca_id}"), loca_id.to_string()])
            })
    }

    fn lookup_legacy<const N: usize>(&self, keys: [String; N]) -> Option<String> {
        keys.into_iter().find_map(|key| {
            self.legacy
                .get(&key)
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
        })
    }
}

fn fallback_localization_index() -> BTreeMap<String, String> {
    [
        ("70", "Hijacked D3"),
        ("71", "Hijacked Mayflower"),
        ("72", "Hijacked Legionary"),
        ("78050", "Hijacked Mayflower"),
        ("78051", "Hijacked D3"),
        ("78052", "Hijacked Legionary"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value.to_string()))
    .collect()
}

fn apply_optimizer_overlay(
    catalog: &mut CompactCatalog,
    decoded_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let overlay_path = decoded_dir.join("OptimizerCatalog.json");
    if !overlay_path.exists() {
        return Ok(());
    }

    let overlay: OptimizerCatalogOverlay = serde_json::from_slice(&std::fs::read(overlay_path)?)?;
    if !overlay.game_data_version.is_empty() {
        catalog.game_data_version = overlay.game_data_version;
    }
    catalog.targets = overlay.targets;
    catalog.ships = overlay.ships;
    catalog.officers = overlay.officers;
    if !overlay.non_crew_officer_ids.is_empty() {
        catalog.non_crew_officer_ids = overlay.non_crew_officer_ids;
    }
    if !overlay.officer_core_stat_multipliers.is_empty() {
        catalog.officer_core_stat_multipliers = overlay.officer_core_stat_multipliers;
    }
    if !overlay.officer_core_stat_thresholds.is_empty() {
        catalog.officer_core_stat_thresholds = overlay.officer_core_stat_thresholds;
    }
    Ok(())
}

fn target_from_hull(
    hull: &Value,
    component_specs: &Map<String, Value>,
    localization: &CatalogLocalization,
    stats: &mut GenerationStats,
) -> Option<TargetSpec> {
    let id = scalar_string(hull.get("id")).or_else(|| scalar_string(hull.get("idStr")))?;
    let id_str = hull
        .get("idStr")
        .and_then(Value::as_str)
        .or_else(|| hull.get("name").and_then(Value::as_str))
        .unwrap_or(&id);
    let Some(level) = parse_hull_level(id_str) else {
        stats.skipped_hulls += 1;
        return None;
    };
    if level == 0 || !id_str.starts_with("Hull_L") {
        stats.skipped_hulls += 1;
        return None;
    }

    let raw_name = hull
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(id_str);
    let loca_id = loca_id(hull);
    let family_name = loca_id
        .as_deref()
        .and_then(|loca_id| localization.ship_name(loca_id))
        .unwrap_or_else(|| target_family_name(raw_name, id_str));
    let target_class = target_class(hull, id_str);
    let ship_slots = if target_class == "armada" { 3 } else { 1 };
    let hull_type = hull_type(hull, id_str);
    let faction = faction_from_hull_name(id_str);
    let component_stats = component_stats(hull, component_specs);
    let rating = hull
        .get("ratingMax")
        .and_then(Value::as_f64)
        .unwrap_or_default();
    let attack = nonzero_or(component_stats.attack, rating * 0.08);
    let defense = nonzero_or(component_stats.defense, rating * 0.05);
    let hull_points = nonzero_or(component_stats.hull, rating * 0.4);
    let portrait_art_id = hull
        .pointer("/idRefs/artId")
        .and_then(|value| scalar_string(Some(value)))
        .filter(|art_id| art_id != "-1");

    Some(TargetSpec {
        id: format!("target-hull-{id}"),
        display_name: format!("{family_name} {level}"),
        loca_id,
        family_id: target_family_id(&family_name, &target_class, &faction, &hull_type),
        family_name,
        target_class,
        level,
        faction,
        hull_type,
        faction_filter_id: String::new(),
        faction_filter_label: String::new(),
        attack,
        defense,
        hull: hull_points,
        standard_loot: 100.0,
        chest_loot: 100.0,
        faction_reputation: 100.0,
        ship_slots,
        specialty_ship_id: None,
        specialty_ship_ids: Vec::new(),
        portrait_path: None,
        portrait_art_id,
        portrait_internal_id: None,
        portrait_asset_name: None,
        portrait_identifier: None,
    })
}

fn ship_from_hull(
    hull: &Value,
    component_specs: &Map<String, Value>,
    localization: &CatalogLocalization,
) -> Option<ShipSpec> {
    let id = scalar_string(hull.get("id")).or_else(|| scalar_string(hull.get("idStr")))?;
    let id_str = hull
        .get("idStr")
        .and_then(Value::as_str)
        .or_else(|| hull.get("name").and_then(Value::as_str))
        .unwrap_or(&id);
    if !id_str.starts_with("Hull_G") {
        return None;
    }

    let raw_name = hull
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(id_str);
    let loca_id = loca_id(hull);
    let hull_type = hull_type(hull, id_str);
    let component_stats = component_stats(hull, component_specs);
    let rating = hull
        .get("ratingMax")
        .and_then(Value::as_f64)
        .unwrap_or_default();
    let portrait_art_id = hull
        .pointer("/idRefs/artId")
        .and_then(|value| scalar_string(Some(value)))
        .filter(|art_id| art_id != "-1");

    Some(ShipSpec {
        id: id.clone(),
        display_name: loca_id
            .as_deref()
            .and_then(|loca_id| localization.ship_name(loca_id))
            .unwrap_or_else(|| ship_display_name(raw_name, id_str)),
        loca_id,
        sync_hull_ids: vec![id.clone(), id_str.to_string()],
        hull_type,
        attack: nonzero_or(component_stats.attack, rating * 0.08),
        defense: nonzero_or(component_stats.defense, rating * 0.05),
        hull: nonzero_or(component_stats.hull, rating * 0.4),
        specialty_target_ids: Vec::new(),
        core_stat_modifiers: core_stat_modifiers_from_hull(hull),
        portrait_path: None,
        portrait_art_id,
        portrait_internal_id: Some(id),
        portrait_asset_name: None,
        portrait_identifier: None,
    })
}

fn core_stat_modifiers_from_hull(hull: &Value) -> Vec<CoreStatModifier> {
    hull.get("coreStatModifiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|modifier| {
            let stat = modifier.get("type").and_then(Value::as_str)?;
            Some(CoreStatModifier {
                stat: stat.to_string(),
                bonus: scalar_f64(modifier.get("bonus")).unwrap_or_default(),
                threshold: scalar_f64(modifier.get("threshold")).unwrap_or_default(),
            })
        })
        .collect()
}

#[derive(Debug, Default)]
struct SpecialtyCounterIndex {
    target_ship_ids: BTreeMap<String, Vec<String>>,
    ship_target_ids: BTreeMap<String, Vec<String>>,
    target_filter_source_ids: BTreeMap<String, String>,
    target_filter_label_candidates: BTreeMap<String, BTreeSet<String>>,
}

fn specialty_counter_index(
    hull_specs: &Map<String, Value>,
    ship_bonus_specs: &Map<String, Value>,
) -> SpecialtyCounterIndex {
    let mut player_ship_ids = BTreeSet::new();
    let mut ship_ids_by_faction: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for hull in hull_specs.values() {
        let Some((ship_id, id_str)) = hull_id_and_id_str(hull) else {
            continue;
        };
        if !id_str.starts_with("Hull_G") {
            continue;
        }

        player_ship_ids.insert(ship_id.clone());
        for bonus_id in hull_ship_bonus_ids(hull)
            .into_iter()
            .chain([ship_id.clone()])
        {
            let Some(bonus) = ship_bonus_specs.get(&bonus_id) else {
                continue;
            };
            let Some(faction_id) = specialty_bonus_faction_id(bonus) else {
                continue;
            };
            ship_ids_by_faction
                .entry(faction_id)
                .or_default()
                .insert(ship_id.clone());
        }
    }

    let mut target_ship_ids = BTreeMap::new();
    let mut target_filter_source_ids = BTreeMap::new();
    let mut target_filter_label_candidates: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut ship_target_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for hull in hull_specs.values() {
        let Some((hull_id, id_str)) = hull_id_and_id_str(hull) else {
            continue;
        };
        if !is_generated_target_hull(&id_str) {
            continue;
        }

        let target_id = format!("target-hull-{hull_id}");
        let mut ship_ids = BTreeSet::new();
        let source_faction_id = hull_faction_id(hull);
        let mut has_source_counter_match = false;
        if let Some(faction_id) = source_faction_id.as_ref() {
            if let Some(faction_ship_ids) = ship_ids_by_faction.get(faction_id) {
                ship_ids.extend(faction_ship_ids.iter().cloned());
                has_source_counter_match = true;
            }
        }
        let fallback_ship_ids = fallback_counter_ship_ids(&id_str)
            .into_iter()
            .filter(|ship_id| player_ship_ids.contains(*ship_id))
            .map(str::to_string)
            .collect::<Vec<_>>();
        if !fallback_ship_ids.is_empty() {
            has_source_counter_match = true;
        }
        ship_ids.extend(fallback_ship_ids);

        if ship_ids.is_empty() {
            continue;
        }

        let ship_ids = ship_ids.into_iter().collect::<Vec<_>>();
        for ship_id in &ship_ids {
            ship_target_ids
                .entry(ship_id.clone())
                .or_default()
                .insert(target_id.clone());
        }
        if has_source_counter_match {
            let Some(faction_id) = source_faction_id else {
                target_ship_ids.insert(target_id, ship_ids);
                continue;
            };
            let raw_name = hull
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(&id_str);
            target_filter_label_candidates
                .entry(faction_id.clone())
                .or_default()
                .insert(target_family_name(raw_name, &id_str));
            target_filter_source_ids.insert(target_id.clone(), faction_id);
        }
        target_ship_ids.insert(target_id, ship_ids);
    }

    SpecialtyCounterIndex {
        target_ship_ids,
        ship_target_ids: ship_target_ids
            .into_iter()
            .map(|(ship_id, target_ids)| (ship_id, target_ids.into_iter().collect()))
            .collect(),
        target_filter_source_ids,
        target_filter_label_candidates,
    }
}

fn apply_specialty_counters(catalog: &mut CompactCatalog, counter_index: &SpecialtyCounterIndex) {
    let filter_groups = target_filter_groups(catalog, counter_index);
    for target in &mut catalog.targets {
        let Some(ship_ids) = counter_index.target_ship_ids.get(&target.id) else {
            continue;
        };
        target.specialty_ship_ids = ship_ids.clone();
        target.specialty_ship_id = ship_ids.first().cloned();
        if let Some(source_id) = counter_index.target_filter_source_ids.get(&target.id) {
            if let Some((filter_id, filter_label)) = filter_groups.get(source_id) {
                target.faction_filter_id = filter_id.clone();
                target.faction_filter_label = filter_label.clone();
            }
        }
    }

    for ship in &mut catalog.ships {
        if let Some(target_ids) = counter_index.ship_target_ids.get(&ship.id) {
            ship.specialty_target_ids = target_ids.clone();
        }
    }
}

fn target_filter_groups(
    catalog: &CompactCatalog,
    counter_index: &SpecialtyCounterIndex,
) -> BTreeMap<String, (String, String)> {
    let mut labels_by_source = counter_index.target_filter_label_candidates.clone();
    for target in &catalog.targets {
        let Some(source_id) = counter_index.target_filter_source_ids.get(&target.id) else {
            continue;
        };
        labels_by_source
            .entry(source_id.clone())
            .or_default()
            .insert(target.family_name.clone());
    }

    let mut used_filter_ids = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for (source_id, candidates) in labels_by_source {
        let label = derive_target_filter_label(&candidates)
            .unwrap_or_else(|| format!("Countered Faction {source_id}"));
        let base_filter_id = slug(&label);
        let mut filter_id = if base_filter_id.is_empty() {
            format!("countered-faction-{source_id}")
        } else {
            base_filter_id
        };
        if used_filter_ids.contains(&filter_id) {
            filter_id = format!("{filter_id}-{source_id}");
        }
        used_filter_ids.insert(filter_id.clone());
        groups.insert(source_id, (filter_id, label));
    }
    groups
}

fn derive_target_filter_label(candidates: &BTreeSet<String>) -> Option<String> {
    let mut phrase_scores = BTreeMap::<Vec<String>, usize>::new();
    for candidate in candidates {
        let tokens = target_filter_label_tokens(candidate);
        for phrase in target_filter_label_phrases(&tokens) {
            *phrase_scores.entry(phrase).or_default() += 1;
        }
    }

    phrase_scores
        .into_iter()
        .max_by(|(left_phrase, left_score), (right_phrase, right_score)| {
            left_score
                .cmp(right_score)
                .then_with(|| left_phrase.len().cmp(&right_phrase.len()))
                .then_with(|| right_phrase.cmp(left_phrase))
        })
        .map(|(phrase, _)| target_filter_phrase_label(&phrase))
}

fn target_filter_label_phrases(tokens: &[String]) -> Vec<Vec<String>> {
    let mut phrases = Vec::new();
    for length in 1..=tokens.len().min(3) {
        phrases.push(tokens[..length].to_vec());
    }
    phrases
}

fn target_filter_label_tokens(candidate: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for token in candidate
        .split(|character: char| {
            !(character.is_ascii_alphanumeric() || character == '\'' || character == '-')
        })
        .filter(|token| !token.trim().is_empty())
        .flat_map(|token| token.split('-'))
        .flat_map(split_word_token)
    {
        let normalized = token.trim().to_ascii_lowercase();
        if normalized.is_empty() || skip_target_filter_label_token(&normalized) {
            continue;
        }
        if normalized == "mu" {
            tokens.push("mirror".to_string());
            tokens.push("universe".to_string());
        } else if normalized == "agg" {
            tokens.push("aggregation".to_string());
        } else {
            tokens.push(normalized);
        }
    }
    tokens
}

fn skip_target_filter_label_token(token: &str) -> bool {
    token.chars().all(|character| character.is_ascii_digit())
        || matches!(
            token,
            "hull"
                | "l"
                | "armada"
                | "solo"
                | "mta"
                | "hostile"
                | "mission"
                | "common"
                | "uncommon"
                | "rare"
                | "epic"
                | "elite"
                | "boss"
                | "revenge"
                | "static"
                | "core"
                | "wave"
                | "defense"
        )
}

fn target_filter_phrase_label(phrase: &[String]) -> String {
    if phrase == ["gorn", "hunter"] {
        return "Gorn Hunting Pack".to_string();
    }
    if phrase == ["t", "ab"] {
        return "Elite Solo Waves".to_string();
    }
    if phrase == ["revenant", "loop"] || phrase == ["revenant", "loop", "ev"] {
        return "Continuum".to_string();
    }
    if phrase == ["hijacked"] {
        return "WoK Augment".to_string();
    }

    phrase
        .iter()
        .map(|token| match token.as_str() {
            "ai" => "AI".to_string(),
            "nsea" => "NSEA".to_string(),
            "uss" => "USS".to_string(),
            "xindi" => "Xindi".to_string(),
            _ => title_case_words(token),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn hull_id_and_id_str(hull: &Value) -> Option<(String, String)> {
    let id = scalar_string(hull.get("id")).or_else(|| scalar_string(hull.get("idStr")))?;
    let id_str = hull
        .get("idStr")
        .and_then(Value::as_str)
        .or_else(|| hull.get("name").and_then(Value::as_str))
        .unwrap_or(&id)
        .to_string();
    Some((id, id_str))
}

fn is_generated_target_hull(id_str: &str) -> bool {
    matches!(parse_hull_level(id_str), Some(level) if level > 0) && id_str.starts_with("Hull_L")
}

fn hull_ship_bonus_ids(hull: &Value) -> Vec<String> {
    hull.get("shipBonuses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| scalar_string(Some(value)))
        .collect()
}

fn specialty_bonus_faction_id(bonus: &Value) -> Option<String> {
    bonus
        .pointer("/attributes/factionId")
        .and_then(|value| scalar_string(Some(value)))
        .filter(|faction_id| valid_specialty_faction_id(faction_id))
}

fn hull_faction_id(hull: &Value) -> Option<String> {
    scalar_string(hull.get("factionId")).filter(|faction_id| valid_specialty_faction_id(faction_id))
}

fn valid_specialty_faction_id(faction_id: &str) -> bool {
    !faction_id.trim().is_empty() && faction_id != "-1"
}

fn fallback_counter_ship_ids(id_str: &str) -> Vec<&'static str> {
    if id_str.contains("_Xindi_Aquatic") || id_str.contains("_XA_") {
        vec!["2289346504"]
    } else if id_str.contains("_AGG_") {
        vec!["754460943"]
    } else {
        Vec::new()
    }
}

fn officer_from_spec(
    officer: &Value,
    ability_specs: &Map<String, Value>,
    portrait_names: &BTreeMap<String, String>,
    localization: &CatalogLocalization,
    _stats: &mut GenerationStats,
) -> Option<OfficerSpec> {
    let id = scalar_string(officer.get("id"))?;
    let portrait_art_id = officer
        .pointer("/idRefs/artId")
        .and_then(|value| scalar_string(Some(value)))
        .filter(|art_id| art_id != "-1");
    let loca_id = loca_id(officer);
    let display_name = loca_id
        .as_deref()
        .and_then(|loca_id| localization.officer_name(loca_id))
        .or_else(|| {
            officer
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .map(humanize_readable_name)
        })
        .or_else(|| portrait_names.get(&id).cloned())
        .or_else(|| {
            portrait_art_id
                .as_ref()
                .and_then(|art_id| portrait_names.get(art_id).cloned())
        })
        .or_else(|| {
            loca_id
                .as_deref()
                .map(|loca_id| format!("Officer {loca_id}"))
        })
        .unwrap_or_else(|| format!("Officer {id}"));
    let attack = scalar_f64(officer.get("attack")).unwrap_or_default();
    let defense = scalar_f64(officer.get("defense")).unwrap_or_default();
    let health = scalar_f64(officer.get("health")).unwrap_or_default();
    let ability_bonuses = officer_ability_bonuses(officer, ability_specs);
    let captain_ability_id = slot_ability_id(officer, "captainManeuverId");
    let officer_ability_id = slot_ability_id(officer, "officerAbilityId");
    let below_deck_ability_id = slot_ability_id(officer, "belowDecksAbilityId");

    Some(OfficerSpec {
        id: id.clone(),
        display_name,
        loca_id,
        rarity: officer
            .get("rarity")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        core_attack: attack,
        core_defense: defense,
        core_health: health,
        attack_bonus: attack / 100.0,
        defense_bonus: (defense + health) / 200.0,
        loot_bonus_by_rank: ability_bonuses.loot,
        rep_bonus_by_rank: ability_bonuses.rep,
        loot_captain_synergy: ability_bonuses.loot_captain,
        synergy_id: scalar_string(officer.get("synergyId")).map(|s| s.to_string()),
        officer_class: scalar_string(officer.get("officerClass")).map(|s| s.to_string()),
        captain_synergy: ability_bonuses.captain_synergy,
        captain_ability_pvp_only: ability_is_pvp_only(&captain_ability_id, ability_specs),
        captain_ability_non_combat_only: ability_is_non_combat_only(
            &captain_ability_id,
            ability_specs,
        ),
        captain_ability_id,
        officer_ability_pvp_only: ability_is_pvp_only(&officer_ability_id, ability_specs),
        officer_ability_non_combat_only: ability_is_non_combat_only(
            &officer_ability_id,
            ability_specs,
        ),
        officer_ability_id,
        below_deck_ability_pvp_only: ability_is_pvp_only(&below_deck_ability_id, ability_specs),
        below_deck_ability_non_combat_only: ability_is_non_combat_only(
            &below_deck_ability_id,
            ability_specs,
        ),
        below_deck_ability_id,
        portrait_path: None,
        portrait_art_id,
        portrait_internal_id: Some(id),
        portrait_asset_name: None,
        portrait_identifier: None,
    })
}

fn is_non_crew_officer(officer: &Value) -> bool {
    officer.get("officerType").and_then(Value::as_str) == Some("OFFICERTYPE_COMMANDER")
}

fn slot_ability_id(officer: &Value, field: &str) -> Option<String> {
    scalar_string(officer.get(field)).filter(|ability_id| valid_slot_ability_id(ability_id))
}

fn valid_slot_ability_id(ability_id: &str) -> bool {
    let trimmed = ability_id.trim();
    !trimmed.is_empty() && trimmed != "-1" && trimmed != "0"
}

fn ability_is_pvp_only(ability_id: &Option<String>, ability_specs: &Map<String, Value>) -> bool {
    let Some(ability_id) = ability_id else {
        return false;
    };
    let Some(ability) = ability_specs.get(ability_id) else {
        return false;
    };
    ability_condition_is_pvp_only(ability) || ability_text_is_pvp_only(ability)
}

fn ability_condition_is_pvp_only(ability: &Value) -> bool {
    let condition_codes = ability
        .get("conditionCodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| scalar_string(Some(value)))
        .map(|code| code.trim().to_string())
        .filter(|code| !code.is_empty() && code != "0")
        .collect::<Vec<_>>();

    !condition_codes.is_empty() && condition_codes.iter().all(|code| code == "6")
}

fn ability_is_non_combat_only(
    ability_id: &Option<String>,
    ability_specs: &Map<String, Value>,
) -> bool {
    let Some(ability_id) = ability_id else {
        return false;
    };
    let Some(ability) = ability_specs.get(ability_id) else {
        return false;
    };
    ability
        .get("modifierCode")
        .and_then(|value| scalar_string(Some(value)))
        .is_some_and(|modifier_code| ability_modifier_is_non_combat_only(&modifier_code))
}

fn ability_modifier_is_non_combat_only(modifier_code: &str) -> bool {
    matches!(
        modifier_code.trim(),
        "-4" // fleet mining bonus
            | "41" | "42" | "43" | "44" | "45" // resource-specific mining rate
            | "46" | "47" | "48" | "49" | "50" // resource-specific mining reward
            | "66" // cargo capacity
            | "67" // protected cargo
            | "105" // generic mining rate
            | "106" // generic mining reward
    )
}

fn ability_text_is_pvp_only(ability: &Value) -> bool {
    let search_text = ability
        .get("description")
        .or_else(|| ability.get("name"))
        .or_else(|| ability.get("localizedText"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();

    if search_text.is_empty() {
        return false;
    }
    let mentions_pvp = [
        "player",
        "players",
        "player ship",
        "player ships",
        "other players",
        "opponent players",
        "enemy player",
        "pvp",
    ]
    .iter()
    .any(|needle| search_text.contains(needle));
    let mentions_non_pvp = [
        "hostile",
        "hostiles",
        "non-player",
        "non player",
        "armada",
        "armadas",
        "armada target",
        "outpost",
        "outposts",
    ]
    .iter()
    .any(|needle| search_text.contains(needle));

    mentions_pvp && !mentions_non_pvp
}

#[derive(Debug, Clone, Default)]
struct AbilityBonuses {
    loot: Vec<f64>,
    loot_captain: Vec<f64>,
    rep: Vec<f64>,
    captain_synergy: BTreeMap<String, Vec<f64>>,
}

fn officer_ability_bonuses(officer: &Value, ability_specs: &Map<String, Value>) -> AbilityBonuses {
    let mut bonuses = AbilityBonuses::default();
    // Captain ability: collect synergy for ALL modifier codes, not just loot
    if let Some(captain_ability_id) = scalar_string(officer.get("captainManeuverId")) {
        if let Some(ability) = ability_specs.get(&captain_ability_id) {
            if let Some(modifier_code) = ability.get("modifierCode").and_then(Value::as_str) {
                // Store synergy for ALL captain ability modifier codes
                bonuses.captain_synergy.insert(modifier_code.to_string(), ability_ranked_values(ability));
                // Keep loot_captain for backward compatibility
                if is_loot_modifier(modifier_code) {
                    bonuses.loot_captain = ability_ranked_values(ability);
                } else if is_reputation_modifier(modifier_code) {
                    let ranked = ability_ranked_values(ability);
                    if ranked.len() > bonuses.rep.len() {
                        bonuses.rep = ranked;
                    }
                }
            }
        }
    }
    // Officer/below-deck abilities: loot indexed by officer rank
    for field in ["officerAbilityId", "belowDecksAbilityId"] {
        if let Some(ability_id) = scalar_string(officer.get(field)) {
            if let Some(ability) = ability_specs.get(&ability_id) {
                if let Some(modifier_code) = ability.get("modifierCode").and_then(Value::as_str) {
                    let ranked = ability_ranked_values(ability);
                    if is_loot_modifier(modifier_code) {
                        if ranked.len() > bonuses.loot.len() {
                            bonuses.loot = ranked;
                        }
                    } else if is_reputation_modifier(modifier_code) {
                        if ranked.len() > bonuses.rep.len() {
                            bonuses.rep = ranked;
                        }
                    }
                }
            }
        }
    }
    bonuses
}

fn ability_ranked_bonus(ability: &Value) -> f64 {
    ability
        .get("rankedBuffValues")
        .or_else(|| ability.get("rankedValues"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .fold(0.0, f64::max)
}

fn ability_ranked_values(ability: &Value) -> Vec<f64> {
    ability
        .get("rankedBuffValues")
        .or_else(|| ability.get("rankedValues"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect()
}

fn is_loot_modifier(modifier_code: &str) -> bool {
    matches!(
        modifier_code,
        "27" | "28" | "71001" | "145" | "242" | "244" | "245" | "75003" | "75004" | "78010"
    )
}

fn is_reputation_modifier(modifier_code: &str) -> bool {
    matches!(modifier_code, "37" | "38" | "39" | "40" | "103")
}

#[derive(Debug, Clone, Copy, Default)]
struct ComponentStats {
    attack: f64,
    defense: f64,
    hull: f64,
}

fn component_stats(hull: &Value, component_specs: &Map<String, Value>) -> ComponentStats {
    let mut stats = ComponentStats::default();
    for component_id in hull
        .get("componentDefaults")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| scalar_string(Some(value)))
    {
        let Some(component) = component_specs.get(&component_id) else {
            continue;
        };
        if let Some(attack) = component.pointer("/weaponSpec/attack") {
            let min = attack
                .get("minimumDamage")
                .and_then(Value::as_f64)
                .unwrap_or_default();
            let max = attack
                .get("maximumDamage")
                .and_then(Value::as_f64)
                .unwrap_or(min);
            let shots = attack.get("shots").and_then(Value::as_f64).unwrap_or(1.0);
            let cooldown = attack
                .get("coolDown")
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
                .max(1.0);
            stats.attack += ((min + max) / 2.0) * shots / cooldown;
        }
        if let Some(armor) = component.get("armorSpec") {
            stats.hull += armor.get("hp").and_then(Value::as_f64).unwrap_or_default();
            stats.defense += armor
                .get("plating")
                .and_then(Value::as_f64)
                .unwrap_or_default();
        }
        if let Some(shield) = component.get("shieldSpec") {
            stats.hull += shield.get("hp").and_then(Value::as_f64).unwrap_or_default();
            stats.defense += shield
                .get("absorption")
                .and_then(Value::as_f64)
                .unwrap_or_default();
            stats.defense += shield
                .get("mitigation")
                .and_then(Value::as_f64)
                .unwrap_or_default();
        }
        if let Some(impulse) = component.get("impulseSpec") {
            stats.defense += impulse
                .get("dodge")
                .and_then(Value::as_f64)
                .unwrap_or_default();
        }
    }
    stats
}

fn parse_hull_level(id_str: &str) -> Option<u32> {
    id_str
        .split('_')
        .find_map(|part| part.strip_prefix('L')?.parse::<u32>().ok())
}

fn target_class(hull: &Value, id_str: &str) -> String {
    let hull_type = hull.get("type").and_then(Value::as_str).unwrap_or_default();
    if hull_type == "HULLTYPE_ARMADATARGET" || id_str.contains("_Armada") {
        "armada".to_string()
    } else {
        "hostile".to_string()
    }
}

fn hull_type(hull: &Value, id_str: &str) -> String {
    match hull.get("type").and_then(Value::as_str).unwrap_or_default() {
        "HULLTYPE_BATTLESHIP" => "battleship".to_string(),
        "HULLTYPE_EXPLORER" => "explorer".to_string(),
        "HULLTYPE_SURVEY" => "survey".to_string(),
        "HULLTYPE_ARMADATARGET" => "armada".to_string(),
        "HULLTYPE_DEFENSE" => "defense".to_string(),
        _ if id_str.contains("_Battleship_") => "battleship".to_string(),
        _ if id_str.contains("_Explorer_") => "explorer".to_string(),
        _ if id_str.contains("_Survey_") => "survey".to_string(),
        _ if id_str.contains("_Destroyer_") => "interceptor".to_string(),
        _ => "unknown".to_string(),
    }
}

fn faction_from_hull_name(id_str: &str) -> String {
    if id_str.contains("_Fed_") {
        "federation".to_string()
    } else if id_str.contains("_Klg_") {
        "klingon".to_string()
    } else if id_str.contains("_Rom_") {
        "romulan".to_string()
    } else if id_str.contains("_Brg_") || id_str.contains("_Borg") {
        "borg".to_string()
    } else if id_str.contains("_Mar_") {
        "neutral".to_string()
    } else {
        String::new()
    }
}

fn loca_id(value: &Value) -> Option<String> {
    value
        .pointer("/idRefs/locaId")
        .and_then(|value| scalar_string(Some(value)))
        .filter(|loca_id| !loca_id.trim().is_empty())
}

fn target_family_name(raw_name: &str, id_str: &str) -> String {
    let source = if looks_like_internal_name(raw_name) {
        id_str
    } else {
        raw_name
    };
    if source.contains('_') {
        humanize_internal_name(source)
    } else {
        title_case_words(source)
    }
}

fn target_family_id(
    family_name: &str,
    target_class: &str,
    faction: &str,
    hull_type: &str,
) -> String {
    slug(&format!(
        "{family_name} {target_class} {faction} {hull_type}"
    ))
}

fn ship_display_name(raw_name: &str, id_str: &str) -> String {
    if raw_name.trim().is_empty()
        || raw_name.contains('_')
        || looks_like_internal_name(raw_name)
        || raw_name == id_str
    {
        humanize_ship_internal_name(id_str)
    } else {
        humanize_readable_name(raw_name)
    }
}

fn humanize_ship_internal_name(value: &str) -> String {
    let source = value
        .split('_')
        .filter(|part| !part.starts_with('G') || !part[1..].chars().all(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join("_");
    humanize_internal_name(&source)
}

fn looks_like_internal_name(value: &str) -> bool {
    value.starts_with("Hull_")
        || value.starts_with('L')
            && value
                .chars()
                .skip(1)
                .take_while(|character| character.is_ascii_digit())
                .count()
                > 0
            && value.contains('_')
}

fn humanize_internal_name(value: &str) -> String {
    let words = value
        .split('_')
        .filter(|part| !part.is_empty())
        .filter(|part| !skip_internal_token(part))
        .flat_map(humanize_token)
        .collect::<Vec<_>>();
    if words.is_empty() {
        humanize_readable_name(&value.replace('_', " "))
    } else {
        words.join(" ")
    }
}

fn skip_internal_token(token: &str) -> bool {
    token == "Hull"
        || token.starts_with('L') && token[1..].chars().all(|c| c.is_ascii_digit())
        || token.starts_with('M') && token[1..].chars().all(|c| c.is_ascii_digit())
        || matches!(token, "Battleship" | "Destroyer" | "Explorer" | "Survey")
        || matches!(token, "None" | "Default" | "Static" | "Core")
}

fn humanize_token(token: &str) -> Vec<String> {
    match token {
        "Fed" => return vec!["Federation".to_string()],
        "Klg" => return vec!["Klingon".to_string()],
        "Rom" => return vec!["Romulan".to_string()],
        "Brg" => return vec!["Borg".to_string()],
        "Car" => return vec!["Cardassian".to_string()],
        "Mar" => return Vec::new(),
        "DQ" => return vec!["Delta".to_string(), "Quadrant".to_string()],
        "SB" => return vec!["Starbase".to_string()],
        _ if token.starts_with('G') && token[1..].chars().all(|c| c.is_ascii_digit()) => {
            return vec![token.to_string()]
        }
        _ => {}
    }

    split_word_token(token)
        .into_iter()
        .map(|word| title_case_words(&word))
        .collect()
}

fn humanize_readable_name(value: &str) -> String {
    let words = value
        .split_whitespace()
        .flat_map(|word| word.split('_'))
        .filter(|word| !word.is_empty())
        .flat_map(split_word_token)
        .map(|word| display_word(&word))
        .collect::<Vec<_>>();
    if words.is_empty() {
        value.trim().to_string()
    } else {
        words.join(" ")
    }
}

fn humanize_asset_name(value: &str) -> String {
    let trimmed = value
        .trim()
        .strip_prefix("tex_thumbnail_actor_")
        .unwrap_or(value.trim())
        .strip_suffix("_thumb")
        .unwrap_or_else(|| {
            value
                .trim()
                .strip_prefix("tex_thumbnail_actor_")
                .unwrap_or(value.trim())
        });
    humanize_readable_name(trimmed)
}

fn display_word(word: &str) -> String {
    match word.to_ascii_lowercase().as_str() {
        "tos" => "TOS".to_string(),
        "tng" => "TNG".to_string(),
        "ds9" => "DS9".to_string(),
        "ent" => "ENT".to_string(),
        "stp" => "STP".to_string(),
        "snw" => "SNW".to_string(),
        "ld" => "LD".to_string(),
        _ if word.chars().all(|c| !c.is_ascii_lowercase()) => word.to_string(),
        _ => title_case_words(word),
    }
}

fn split_word_token(token: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_was_lowercase = false;
    let mut previous_was_digit = false;
    for character in token.chars() {
        let is_uppercase = character.is_ascii_uppercase();
        let is_digit = character.is_ascii_digit();
        if !current.is_empty()
            && ((is_uppercase && previous_was_lowercase)
                || (is_digit && !previous_was_digit)
                || (!is_digit && previous_was_digit))
        {
            words.push(current);
            current = String::new();
        }
        current.push(character);
        previous_was_lowercase = character.is_ascii_lowercase();
        previous_was_digit = is_digit;
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn title_case_words(value: &str) -> String {
    value
        .split_whitespace()
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            format!(
                "{}{}",
                first.to_uppercase().collect::<String>(),
                chars.as_str().to_ascii_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn nonzero_or(value: f64, fallback: f64) -> f64 {
    if value > 0.0 {
        value
    } else {
        fallback.max(1.0)
    }
}

fn scalar_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn scalar_f64(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn scalar_u32(value: Option<&Value>) -> Option<u32> {
    match value? {
        Value::Number(number) => number.as_u64().and_then(|value| u32::try_from(value).ok()),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn officer_core_stat_key(value: &str) -> Option<&'static str> {
    match value {
        "1" | "OFFICERCORESTATTYPE_ATTACK" | "ATTACK" => Some("1"),
        "2" | "OFFICERCORESTATTYPE_DEFENSE" | "DEFENSE" => Some("2"),
        "3" | "OFFICERCORESTATTYPE_HEALTH" | "HEALTH" => Some("3"),
        _ => None,
    }
}

fn crew_portrait_display_names() -> BTreeMap<String, String> {
    let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/manifest.json");
    let Ok(manifest) = read_json(&manifest_path) else {
        return BTreeMap::new();
    };
    let Some(exports) = manifest.get("exports").and_then(Value::as_object) else {
        return BTreeMap::new();
    };

    let mut names = BTreeMap::new();
    for asset in exports.values() {
        if asset.get("class").and_then(Value::as_str) != Some("crew") {
            continue;
        }
        let Some(asset_name) = asset.get("asset_name").and_then(Value::as_str) else {
            continue;
        };
        let display_name = humanize_asset_name(asset_name);
        for key in ["internal_id", "art_id"] {
            if let Some(id) = asset.get(key).and_then(Value::as_str) {
                if !id.trim().is_empty() {
                    names.insert(id.to_string(), display_name.clone());
                }
            }
        }
    }
    names
}

fn slug(value: &str) -> String {
    let mut slug = String::new();
    let mut last_was_separator = false;
    for character in value.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            last_was_separator = false;
        } else if !last_was_separator && !slug.is_empty() {
            slug.push('-');
            last_was_separator = true;
        }
    }
    if last_was_separator {
        slug.pop();
    }
    slug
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
    hostile_targets: usize,
    player_ships: usize,
    officers: usize,
    skipped_hulls: usize,
    skipped_officers: usize,
}

impl GenerationStats {
    fn print_summary(&self, catalog: &CompactCatalog) {
        eprintln!(
            "static catalog: research={} modules={} forbidden_tech={} forbidden_tech_tiers={} buffs_by_id={} \
             optimizer(targets={}, ships={}, officers={}) \
             sources(research={}, modules={}, forbidden_tech={}) \
             generated(hostile_targets={}, player_ships={}, officers={}) \
             skipped(missing_effect_refs={}, malformed_effects={}, malformed_tiers={}, malformed_value_entries={}, empty_sources={}, hulls={}, officers={})",
            catalog.research.len(),
            catalog.modules.len(),
            catalog.forbidden_tech.len(),
            catalog
                .forbidden_tech
                .values()
                .map(BTreeMap::len)
                .sum::<usize>(),
            catalog.buffs_by_id.len(),
            catalog.targets.len(),
            catalog.ships.len(),
            catalog.officers.len(),
            self.research_sources,
            self.module_sources,
            self.forbidden_tech_sources,
            self.hostile_targets,
            self.player_ships,
            self.officers,
            self.missing_effect_refs,
            self.malformed_effects,
            self.malformed_tiers,
            self.malformed_value_entries,
            self.empty_sources,
            self.skipped_hulls,
            self.skipped_officers,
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
