use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const EMBEDDED_CATALOG: &str = include_str!("../static_catalog/catalog.compact.json");
const EMBEDDED_PORTRAIT_MANIFEST: &str = include_str!("../../assets/manifest.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CatalogEffect {
    pub source_id: String,
    pub source_name: String,
    pub modifier_code: String,
    pub modifier_label: String,
    pub op: String,
    pub values: Vec<f64>,
    pub show_percentage: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StaticCatalog {
    pub build_label: String,
    #[serde(default)]
    pub game_data_version: String,
    pub research: BTreeMap<String, Vec<CatalogEffect>>,
    pub modules: BTreeMap<String, Vec<CatalogEffect>>,
    pub forbidden_tech: BTreeMap<String, BTreeMap<String, Vec<CatalogEffect>>>,
    pub buffs_by_id: BTreeMap<String, Vec<CatalogEffect>>,
    #[serde(default)]
    pub targets: Vec<TargetSpec>,
    #[serde(default)]
    pub ships: Vec<ShipSpec>,
    #[serde(default)]
    pub officers: Vec<OfficerSpec>,
    #[serde(default)]
    pub non_crew_officer_ids: Vec<String>,
    #[serde(default)]
    pub officer_core_stat_multipliers: BTreeMap<u32, BTreeMap<String, f64>>,
    #[serde(default)]
    pub officer_core_stat_thresholds: BTreeMap<String, Vec<CoreStatThreshold>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TargetSpec {
    pub id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loca_id: Option<String>,
    #[serde(default)]
    pub family_id: String,
    #[serde(default)]
    pub family_name: String,
    #[serde(rename = "class")]
    pub target_class: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub faction: String,
    #[serde(default)]
    pub hull_type: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub faction_filter_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub faction_filter_label: String,
    #[serde(default)]
    pub attack: f64,
    #[serde(default)]
    pub defense: f64,
    #[serde(default)]
    pub hull: f64,
    #[serde(default)]
    pub standard_loot: f64,
    #[serde(default)]
    pub chest_loot: f64,
    #[serde(default)]
    pub faction_reputation: f64,
    #[serde(default = "default_ship_slots")]
    pub ship_slots: usize,
    #[serde(default)]
    pub specialty_ship_id: Option<String>,
    #[serde(default)]
    pub specialty_ship_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_art_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_internal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_asset_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_identifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShipSpec {
    pub id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loca_id: Option<String>,
    #[serde(default)]
    pub sync_hull_ids: Vec<String>,
    #[serde(default)]
    pub hull_type: String,
    #[serde(default)]
    pub attack: f64,
    #[serde(default)]
    pub defense: f64,
    #[serde(default)]
    pub hull: f64,
    #[serde(default)]
    pub specialty_target_ids: Vec<String>,
    #[serde(default)]
    pub core_stat_modifiers: Vec<CoreStatModifier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_art_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_internal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_asset_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_identifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OfficerSpec {
    pub id: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loca_id: Option<String>,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub core_attack: f64,
    #[serde(default)]
    pub core_defense: f64,
    #[serde(default)]
    pub core_health: f64,
    #[serde(default)]
    pub attack_bonus: f64,
    #[serde(default)]
    pub defense_bonus: f64,
    /// Officer/below-deck ability loot bonus indexed by rank (rank 1 = index 0).
    #[serde(default)]
    pub loot_bonus_by_rank: Vec<f64>,
    /// Officer/below-deck ability rep bonus indexed by rank (rank 1 = index 0).
    #[serde(default)]
    pub rep_bonus_by_rank: Vec<f64>,
    /// Captain ability loot: [base, per_bridge_at_1_bar, per_bridge_at_2_bars, unused, unused].
    /// Each matching bridge officer contributes synergy[bars] independently.
    #[serde(default)]
    pub loot_captain_synergy: Vec<f64>,
    /// Synergy group ID used to match bridge officers for synergy bar computation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synergy_id: Option<String>,
    /// Officer class/specialty for synergy computation (e.g., "command", "science", "engineering", "medical", "security")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub officer_class: Option<String>,
    /// Captain ability synergy bonuses by modifier code.
    /// Format per modifier: [base, per_bridge_at_1_bar, per_bridge_at_2_bars, unused, unused]
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub captain_synergy: BTreeMap<String, Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captain_ability_id: Option<String>,
    #[serde(default)]
    pub captain_ability_pvp_only: bool,
    #[serde(default)]
    pub captain_ability_non_combat_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub officer_ability_id: Option<String>,
    #[serde(default)]
    pub officer_ability_pvp_only: bool,
    #[serde(default)]
    pub officer_ability_non_combat_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below_deck_ability_id: Option<String>,
    #[serde(default)]
    pub below_deck_ability_pvp_only: bool,
    #[serde(default)]
    pub below_deck_ability_non_combat_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_art_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_internal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_asset_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait_identifier: Option<String>,
}

impl OfficerSpec {
    /// Returns the captain loot bonus given two bridge officers' synergy bar counts.
    ///
    /// Format: [base, per_bridge_at_1_bar, per_bridge_at_2_bars, unused, unused]
    /// Each bridge officer contributes synergy[bars] independently (0 if bars == 0).
    /// Max bars per bridge is 2, so max total = base + 2×synergy[2].
    ///
    /// Example (Enterprise-E Picard [0.6, 0.2, 0.4, 0, 0]):
    ///   2 matching bridges at 2 bars each → 0.6 + 0.4 + 0.4 = 1.4 (140%)
    pub fn loot_captain_at_synergy(&self, bridge1_bars: u32, bridge2_bars: u32) -> f64 {
        let base = self.loot_captain_synergy.first().copied().unwrap_or(0.0);
        let bridge_bonus = |bars: u32| -> f64 {
            if bars == 0 {
                return 0.0;
            }
            self.loot_captain_synergy
                .get(bars as usize)
                .copied()
                .unwrap_or(0.0)
        };
        base + bridge_bonus(bridge1_bars) + bridge_bonus(bridge2_bars)
    }

    /// Returns the maximum possible captain loot bonus (both bridges at 2 bars each).
    pub fn max_captain_loot_bonus(&self) -> f64 {
        self.loot_captain_at_synergy(2, 2)
    }

    pub fn loot_bonus_at_rank(&self, rank: u32) -> f64 {
        ranked_bonus(&self.loot_bonus_by_rank, rank)
    }

    pub fn rep_bonus_at_rank(&self, rank: u32) -> f64 {
        ranked_bonus(&self.rep_bonus_by_rank, rank)
    }

    pub fn max_loot_bonus(&self) -> f64 {
        self.loot_bonus_by_rank
            .iter()
            .cloned()
            .fold(0.0_f64, f64::max)
    }

    pub fn max_rep_bonus(&self) -> f64 {
        self.rep_bonus_by_rank
            .iter()
            .cloned()
            .fold(0.0_f64, f64::max)
    }
}

fn ranked_bonus(by_rank: &[f64], rank: u32) -> f64 {
    if by_rank.is_empty() || rank == 0 {
        return 0.0;
    }
    let idx = (rank as usize - 1).min(by_rank.len() - 1);
    by_rank[idx]
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoreStatThreshold {
    pub threshold: f64,
    pub bonus: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CoreStatModifier {
    pub stat: String,
    #[serde(default)]
    pub bonus: f64,
    #[serde(default)]
    pub threshold: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetFamily {
    pub id: String,
    pub display_name: String,
    pub loca_id: Option<String>,
    pub target_class: String,
    pub faction: String,
    pub hull_type: String,
    pub faction_filter_id: String,
    pub faction_filter_label: String,
    pub target_type_filter_id: String,
    pub target_type_filter_label: String,
    pub portrait_path: Option<String>,
    pub levels: Vec<TargetLevelOption>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetLevelOption {
    pub target_id: String,
    pub level: u32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetFilterOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetFilterOptions {
    pub factions: Vec<TargetFilterOption>,
    pub target_types: Vec<TargetFilterOption>,
}

#[derive(Debug, Clone, Deserialize)]
struct PortraitManifest {
    #[serde(default)]
    exports: BTreeMap<String, PortraitAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct PortraitAsset {
    #[serde(default, rename = "class")]
    asset_class: String,
    #[serde(default)]
    art_id: String,
    #[serde(default)]
    internal_id: String,
    #[serde(default)]
    asset_name: String,
    #[serde(default)]
    identifiers: Vec<String>,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    name_prefixes: Vec<String>,
}

#[derive(Debug, Error)]
pub enum StaticCatalogError {
    #[error("decode static catalog: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("invalid static catalog: {0}")]
    InvalidData(String),
}

impl StaticCatalog {
    pub fn embedded() -> Result<Self, StaticCatalogError> {
        Self::from_json(EMBEDDED_CATALOG)
    }

    pub fn from_json(json: &str) -> Result<Self, StaticCatalogError> {
        let mut catalog = serde_json::from_str::<Self>(json)?;
        catalog.normalize_specialty_counters();
        catalog.validate()?;
        catalog.attach_target_families();
        catalog.attach_portrait_paths();
        Ok(catalog)
    }

    pub fn research_effects(&self, research_id: &str) -> Vec<CatalogEffect> {
        self.research.get(research_id).cloned().unwrap_or_default()
    }

    pub fn module_effects(&self, module_id: &str) -> Vec<CatalogEffect> {
        self.modules.get(module_id).cloned().unwrap_or_default()
    }

    pub fn forbidden_tech_effects(&self, tech_id: &str, unlocked_tier: i64) -> Vec<CatalogEffect> {
        let Some(tiers) = self.forbidden_tech.get(tech_id) else {
            return Vec::new();
        };

        let mut unlocked_effects = tiers
            .iter()
            .filter_map(|(tier, effects)| {
                let tier = tier.parse::<i64>().ok()?;
                (tier <= unlocked_tier).then_some((tier, effects))
            })
            .collect::<Vec<_>>();
        unlocked_effects.sort_by_key(|(tier, _)| *tier);

        unlocked_effects
            .into_iter()
            .flat_map(|(_, effects)| effects.iter().cloned())
            .collect()
    }

    pub fn buff_effects(&self, buff_id: &str) -> Vec<CatalogEffect> {
        self.buffs_by_id.get(buff_id).cloned().unwrap_or_default()
    }

    pub fn search_targets(&self, query: &str) -> Vec<TargetSpec> {
        let query = query.trim().to_lowercase();
        let mut matches = self
            .targets
            .iter()
            .filter(|target| {
                query.is_empty() || target.display_name.to_lowercase().contains(&query)
            })
            .cloned()
            .collect::<Vec<_>>();
        matches.sort_by(|a, b| {
            a.display_name
                .cmp(&b.display_name)
                .then_with(|| a.id.cmp(&b.id))
        });
        matches
    }

    pub fn search_target_families(&self, query: &str) -> Vec<TargetFamily> {
        self.search_target_families_filtered(query, "all", "all")
    }

    pub fn search_target_families_filtered(
        &self,
        query: &str,
        faction_filter_id: &str,
        target_type_filter_id: &str,
    ) -> Vec<TargetFamily> {
        let query = query.trim().to_lowercase();
        let mut families = BTreeMap::<String, TargetFamily>::new();

        for target in &self.targets {
            let family_name = target_family_name(target);
            if !query.is_empty() && !family_name.to_lowercase().contains(&query) {
                continue;
            }
            let faction_filter = target_faction_filter(target);
            if faction_filter_id != "all" && faction_filter.id != faction_filter_id {
                continue;
            }
            let target_type_filter = target_type_filter(target);
            if target_type_filter_id != "all" && target_type_filter.id != target_type_filter_id {
                continue;
            }

            let family_id = target_family_id(target);
            let family = families
                .entry(family_id.clone())
                .or_insert_with(|| TargetFamily {
                    id: family_id,
                    display_name: family_name,
                    loca_id: target.loca_id.clone(),
                    target_class: target.target_class.clone(),
                    faction: target.faction.clone(),
                    hull_type: target.hull_type.clone(),
                    faction_filter_id: faction_filter.id.clone(),
                    faction_filter_label: faction_filter.label.clone(),
                    target_type_filter_id: target_type_filter.id.clone(),
                    target_type_filter_label: target_type_filter.label.clone(),
                    portrait_path: target.portrait_path.clone(),
                    levels: Vec::new(),
                });
            if family.loca_id.is_none() {
                family.loca_id = target.loca_id.clone();
            }
            if family.portrait_path.is_none() {
                family.portrait_path = target.portrait_path.clone();
            }
            family.levels.push(TargetLevelOption {
                target_id: target.id.clone(),
                level: target.level,
                label: target_level_label(target),
            });
        }

        let mut matches = families.into_values().collect::<Vec<_>>();
        for family in &mut matches {
            family.levels.sort_by(|a, b| {
                a.level
                    .cmp(&b.level)
                    .then_with(|| a.label.cmp(&b.label))
                    .then_with(|| a.target_id.cmp(&b.target_id))
            });
        }
        matches.sort_by(|a, b| {
            a.display_name
                .cmp(&b.display_name)
                .then_with(|| a.id.cmp(&b.id))
        });
        matches
    }

    pub fn target_filter_options(&self) -> TargetFilterOptions {
        let mut factions = BTreeMap::<String, String>::new();
        let mut target_types = BTreeMap::<String, String>::new();

        for target in &self.targets {
            let faction = target_faction_filter(target);
            factions.entry(faction.id).or_insert(faction.label);

            let target_type = target_type_filter(target);
            if is_selectable_target_type(&target_type.id) {
                target_types
                    .entry(target_type.id)
                    .or_insert(target_type.label);
            }
        }

        TargetFilterOptions {
            factions: factions
                .into_iter()
                .map(|(id, label)| TargetFilterOption { id, label })
                .collect(),
            target_types: target_types
                .into_iter()
                .map(|(id, label)| TargetFilterOption { id, label })
                .collect(),
        }
    }

    pub fn target_by_id(&self, target_id: &str) -> Option<&TargetSpec> {
        self.targets.iter().find(|target| target.id == target_id)
    }

    pub fn ship_by_id(&self, ship_id: &str) -> Option<&ShipSpec> {
        self.ships.iter().find(|ship| ship.id == ship_id)
    }

    pub fn ship_by_sync_hull_id(&self, sync_hull_id: &str) -> Option<&ShipSpec> {
        self.ships.iter().find(|ship| {
            ship.id == sync_hull_id || ship.sync_hull_ids.iter().any(|id| id == sync_hull_id)
        })
    }

    pub fn officer_by_id(&self, officer_id: &str) -> Option<&OfficerSpec> {
        self.officers
            .iter()
            .find(|officer| officer.id == officer_id)
    }

    pub fn is_non_crew_officer_id(&self, officer_id: &str) -> bool {
        self.non_crew_officer_ids
            .iter()
            .any(|known_id| known_id == officer_id)
    }

    fn attach_portrait_paths(&mut self) {
        let manifest = portrait_manifest();
        for target in &mut self.targets {
            if target.portrait_path.is_none() {
                let candidates = target_portrait_candidates(target);
                target.portrait_path = manifest
                    .path_for("hostile", &candidates)
                    .or_else(|| manifest.path_for("ship", &candidates));
            }
        }
        for ship in &mut self.ships {
            if ship.portrait_path.is_none() {
                ship.portrait_path = manifest.path_for("ship", &ship_portrait_candidates(ship));
            }
        }
        for officer in &mut self.officers {
            if officer.portrait_path.is_none() {
                officer.portrait_path =
                    manifest.path_for("crew", &officer_portrait_candidates(officer));
            }
        }
    }

    fn attach_target_families(&mut self) {
        for target in &mut self.targets {
            if target.family_name.trim().is_empty() {
                target.family_name = infer_target_family_name(&target.display_name, target.level);
            }
            if target.family_id.trim().is_empty() {
                target.family_id = target_family_slug(target);
            }
        }
    }

    fn normalize_specialty_counters(&mut self) {
        let mut ship_ids_by_target_id = BTreeMap::<String, BTreeSet<String>>::new();
        for ship in &self.ships {
            for target_id in &ship.specialty_target_ids {
                ship_ids_by_target_id
                    .entry(target_id.clone())
                    .or_default()
                    .insert(ship.id.clone());
            }
        }

        for target in &mut self.targets {
            let mut ship_ids = target
                .specialty_ship_ids
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>();
            if let Some(ship_id) = target.specialty_ship_id.as_deref() {
                ship_ids.insert(ship_id.to_string());
            }
            if let Some(mirrored_ship_ids) = ship_ids_by_target_id.get(&target.id) {
                ship_ids.extend(mirrored_ship_ids.iter().cloned());
            }

            target.specialty_ship_ids = ship_ids.into_iter().collect();
            if target.specialty_ship_id.is_none() {
                target.specialty_ship_id = target.specialty_ship_ids.first().cloned();
            }
        }
    }

    fn validate(&self) -> Result<(), StaticCatalogError> {
        for effects in self
            .research
            .values()
            .chain(self.modules.values())
            .chain(self.buffs_by_id.values())
        {
            validate_catalog_effects(effects)?;
        }
        for tiers in self.forbidden_tech.values() {
            for effects in tiers.values() {
                validate_catalog_effects(effects)?;
            }
        }
        for target in &self.targets {
            validate_nonnegative_finite(&format!("target {} attack", target.id), target.attack)?;
            validate_nonnegative_finite(&format!("target {} defense", target.id), target.defense)?;
            validate_nonnegative_finite(&format!("target {} hull", target.id), target.hull)?;
            validate_nonnegative_finite(
                &format!("target {} standard_loot", target.id),
                target.standard_loot,
            )?;
            validate_nonnegative_finite(
                &format!("target {} chest_loot", target.id),
                target.chest_loot,
            )?;
            validate_nonnegative_finite(
                &format!("target {} faction_reputation", target.id),
                target.faction_reputation,
            )?;
        }
        for ship in &self.ships {
            validate_nonnegative_finite(&format!("ship {} attack", ship.id), ship.attack)?;
            validate_nonnegative_finite(&format!("ship {} defense", ship.id), ship.defense)?;
            validate_nonnegative_finite(&format!("ship {} hull", ship.id), ship.hull)?;
            for modifier in &ship.core_stat_modifiers {
                validate_nonnegative_finite(
                    &format!("ship {} core stat bonus {}", ship.id, modifier.stat),
                    modifier.bonus,
                )?;
                validate_nonnegative_finite(
                    &format!("ship {} core stat threshold {}", ship.id, modifier.stat),
                    modifier.threshold,
                )?;
            }
        }
        for officer in &self.officers {
            validate_nonnegative_finite(
                &format!("officer {} core_attack", officer.id),
                officer.core_attack,
            )?;
            validate_nonnegative_finite(
                &format!("officer {} core_defense", officer.id),
                officer.core_defense,
            )?;
            validate_nonnegative_finite(
                &format!("officer {} core_health", officer.id),
                officer.core_health,
            )?;
            validate_nonnegative_finite(
                &format!("officer {} attack_bonus", officer.id),
                officer.attack_bonus,
            )?;
            validate_nonnegative_finite(
                &format!("officer {} defense_bonus", officer.id),
                officer.defense_bonus,
            )?;
            for (i, &v) in officer.loot_bonus_by_rank.iter().enumerate() {
                validate_nonnegative_finite(
                    &format!("officer {} loot_bonus_by_rank[{}]", officer.id, i),
                    v,
                )?;
            }
            for (i, &v) in officer.rep_bonus_by_rank.iter().enumerate() {
                validate_nonnegative_finite(
                    &format!("officer {} rep_bonus_by_rank[{}]", officer.id, i),
                    v,
                )?;
            }
            for (i, &v) in officer.loot_captain_synergy.iter().enumerate() {
                validate_nonnegative_finite(
                    &format!("officer {} loot_captain_synergy[{}]", officer.id, i),
                    v,
                )?;
            }
        }
        for (level, rarity_multipliers) in &self.officer_core_stat_multipliers {
            if *level == 0 {
                return Err(StaticCatalogError::InvalidData(
                    "officer core stat multiplier level must be positive".to_string(),
                ));
            }
            for (rarity, multiplier) in rarity_multipliers {
                validate_nonnegative_finite(
                    &format!("officer core stat multiplier level {level} rarity {rarity}"),
                    *multiplier,
                )?;
            }
        }
        for (stat, thresholds) in &self.officer_core_stat_thresholds {
            for threshold in thresholds {
                validate_nonnegative_finite(
                    &format!("officer core stat threshold {stat}"),
                    threshold.threshold,
                )?;
                validate_nonnegative_finite(
                    &format!("officer core stat bonus {stat}"),
                    threshold.bonus,
                )?;
            }
        }
        Ok(())
    }
}

fn validate_catalog_effects(effects: &[CatalogEffect]) -> Result<(), StaticCatalogError> {
    for effect in effects {
        for value in &effect.values {
            validate_finite(
                &format!(
                    "effect {} value for source {}",
                    effect.modifier_code, effect.source_id
                ),
                *value,
            )?;
        }
    }
    Ok(())
}

fn validate_finite(label: &str, value: f64) -> Result<(), StaticCatalogError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(StaticCatalogError::InvalidData(format!(
            "{label} must be finite"
        )))
    }
}

fn validate_nonnegative_finite(label: &str, value: f64) -> Result<(), StaticCatalogError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(StaticCatalogError::InvalidData(format!(
            "{label} must be nonnegative and finite"
        )))
    }
}

fn default_ship_slots() -> usize {
    1
}

fn target_family_id(target: &TargetSpec) -> String {
    if target.family_id.trim().is_empty() {
        target_family_slug(target)
    } else {
        target.family_id.clone()
    }
}

fn target_family_slug(target: &TargetSpec) -> String {
    slug(&format!(
        "{} {} {} {}",
        target_family_name(target),
        target.target_class,
        target.faction,
        target.hull_type
    ))
}

fn target_family_name(target: &TargetSpec) -> String {
    if target.family_name.trim().is_empty() {
        infer_target_family_name(&target.display_name, target.level)
    } else {
        target.family_name.clone()
    }
}

fn target_level_label(target: &TargetSpec) -> String {
    if target.level == 0 {
        target.display_name.clone()
    } else {
        format!("Level {}", target.level)
    }
}

fn target_faction_filter(target: &TargetSpec) -> TargetFilterOption {
    let id = target.faction_filter_id.trim();
    if !id.is_empty() {
        let label = target.faction_filter_label.trim();
        return TargetFilterOption {
            id: id.to_string(),
            label: if label.is_empty() {
                humanize_filter_label(id)
            } else {
                label.to_string()
            },
        };
    }

    generic_target_filter_option()
}

fn generic_target_filter_option() -> TargetFilterOption {
    TargetFilterOption {
        id: "generic".to_string(),
        label: "Generic".to_string(),
    }
}

fn target_type_filter(target: &TargetSpec) -> TargetFilterOption {
    let id = target.hull_type.trim().to_lowercase();
    let id = if id.is_empty() {
        "unknown".to_string()
    } else {
        id
    };

    TargetFilterOption {
        label: humanize_filter_label(&id),
        id,
    }
}

fn is_selectable_target_type(target_type_id: &str) -> bool {
    matches!(
        target_type_id,
        "armada" | "battleship" | "explorer" | "interceptor" | "survey"
    )
}

fn humanize_filter_label(value: &str) -> String {
    value
        .split(|ch: char| ch == '-' || ch == '_' || ch.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            let mut word = String::new();
            word.extend(first.to_uppercase());
            word.push_str(&chars.as_str().to_lowercase());
            word
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn infer_target_family_name(display_name: &str, level: u32) -> String {
    let level_suffix = format!(" {level}");
    display_name
        .strip_suffix(&level_suffix)
        .unwrap_or(display_name)
        .trim()
        .to_string()
}

fn portrait_manifest() -> &'static PortraitManifest {
    static MANIFEST: OnceLock<PortraitManifest> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        serde_json::from_str(EMBEDDED_PORTRAIT_MANIFEST).expect("embedded portrait manifest parses")
    })
}

fn target_portrait_candidates(target: &TargetSpec) -> Vec<String> {
    let mut candidates = base_portrait_candidates(
        &target.id,
        &target.display_name,
        &target.portrait_art_id,
        &target.portrait_internal_id,
        &target.portrait_asset_name,
        &target.portrait_identifier,
    );
    if let Some(art_id) = target.portrait_art_id.as_deref() {
        push_candidate(&mut candidates, format!("Character/{art_id}"));
    }
    candidates
}

fn ship_portrait_candidates(ship: &ShipSpec) -> Vec<String> {
    let mut candidates = base_portrait_candidates(
        &ship.id,
        &ship.display_name,
        &ship.portrait_art_id,
        &ship.portrait_internal_id,
        &ship.portrait_asset_name,
        &ship.portrait_identifier,
    );
    for sync_id in &ship.sync_hull_ids {
        push_candidate(&mut candidates, sync_id.clone());
    }
    if let Some(art_id) = ship.portrait_art_id.as_deref() {
        push_candidate(&mut candidates, format!("Ships/prefab_ship_{art_id}"));
    }
    candidates
}

fn officer_portrait_candidates(officer: &OfficerSpec) -> Vec<String> {
    let mut candidates = base_portrait_candidates(
        &officer.id,
        &officer.display_name,
        &officer.portrait_art_id,
        &officer.portrait_internal_id,
        &officer.portrait_asset_name,
        &officer.portrait_identifier,
    );
    let art_id = officer.portrait_art_id.as_deref().unwrap_or(&officer.id);
    push_candidate(&mut candidates, format!("Character/{art_id}"));
    candidates
}

fn base_portrait_candidates(
    id: &str,
    display_name: &str,
    portrait_art_id: &Option<String>,
    portrait_internal_id: &Option<String>,
    portrait_asset_name: &Option<String>,
    portrait_identifier: &Option<String>,
) -> Vec<String> {
    let mut candidates = Vec::new();
    push_candidate(&mut candidates, id.to_string());
    push_candidate(&mut candidates, display_name.to_string());
    if let Some(value) = portrait_art_id {
        push_candidate(&mut candidates, value.clone());
    }
    if let Some(value) = portrait_internal_id {
        push_candidate(&mut candidates, value.clone());
    }
    if let Some(value) = portrait_asset_name {
        push_candidate(&mut candidates, value.clone());
    }
    if let Some(value) = portrait_identifier {
        push_candidate(&mut candidates, value.clone());
    }
    candidates
}

fn push_candidate(candidates: &mut Vec<String>, value: String) {
    let value = value.trim();
    if !value.is_empty() {
        candidates.push(value.to_string());
    }
}

impl PortraitManifest {
    fn path_for(&self, asset_class: &str, candidates: &[String]) -> Option<String> {
        let candidates = candidates
            .iter()
            .map(|candidate| normalize(candidate))
            .filter(|candidate| !candidate.is_empty())
            .collect::<Vec<_>>();
        let mut best: Option<(&str, u8)> = None;

        for (path, asset) in &self.exports {
            let score = asset.match_score(path, asset_class, &candidates);
            if score == 0 {
                continue;
            }
            match best {
                Some((best_path, best_score))
                    if score < best_score
                        || (score == best_score && path.as_str() >= best_path) => {}
                _ => best = Some((path.as_str(), score)),
            }
        }

        best.map(|(path, _)| format!("/assets/{path}"))
    }
}

impl PortraitAsset {
    fn match_score(&self, path: &str, asset_class: &str, candidates: &[String]) -> u8 {
        if normalize(&self.asset_class) != normalize(asset_class) {
            return 0;
        }

        let mut score = 0;
        score = score.max(score_field(path, candidates, 120));
        score = score.max(score_field(file_stem(path), candidates, 110));
        score = score.max(score_field(&self.art_id, candidates, 100));
        score = score.max(score_field(&self.internal_id, candidates, 100));
        score = score.max(score_field(&self.asset_name, candidates, 80));
        for identifier in &self.identifiers {
            score = score.max(score_field(identifier, candidates, 90));
        }
        for name in &self.names {
            score = score.max(score_field(name, candidates, 70));
        }
        for name_prefix in &self.name_prefixes {
            score = score.max(score_field(name_prefix, candidates, 60));
        }
        score
    }
}

fn score_field(value: &str, candidates: &[String], score: u8) -> u8 {
    let value = normalize(value);
    if !value.is_empty() && candidates.iter().any(|candidate| candidate == &value) {
        score
    } else {
        0
    }
}

fn file_stem(path: &str) -> &str {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    file_name.strip_suffix(".png").unwrap_or(file_name)
}

fn normalize(value: &str) -> String {
    value.trim().to_ascii_lowercase()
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
