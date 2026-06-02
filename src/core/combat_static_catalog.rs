use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const EMBEDDED_COMBAT_CATALOG: &str = include_str!("../static_catalog/combat.compact.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticCatalog {
    pub build_label: String,
    pub hulls: BTreeMap<String, CombatStaticHull>,
    pub components: BTreeMap<String, CombatStaticComponent>,
    #[serde(default)]
    pub ship_tier_modifiers: BTreeMap<String, BTreeMap<String, CombatBaseStats>>,
    #[serde(default)]
    pub client_ship_stat_lookup: BTreeMap<String, BTreeMap<String, CombatBaseStats>>,
    #[serde(default)]
    pub officer_core_stat_thresholds: BTreeMap<String, Vec<CombatCoreStatThreshold>>,
    #[serde(default)]
    pub modifier_effects: BTreeMap<String, Vec<CombatModifierEffect>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticHull {
    pub id: String,
    pub name: String,
    pub hull_type: HullType,
    #[serde(default)]
    pub default_component_ids: Vec<String>,
    #[serde(default)]
    pub ship_bonus_ids: Vec<String>,
    #[serde(default)]
    pub core_stat_modifiers: Vec<CombatCoreStatModifier>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CombatCoreStatThreshold {
    pub threshold: f64,
    pub bonus: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatCoreStatModifier {
    pub stat: String,
    #[serde(default)]
    pub bonus: f64,
    #[serde(default)]
    pub threshold: f64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum HullType {
    #[serde(rename = "HULLTYPE_ARMADATARGET")]
    Armada,
    #[serde(rename = "HULLTYPE_BATTLESHIP")]
    Battleship,
    #[serde(rename = "HULLTYPE_DESTROYER")]
    Destroyer,
    #[serde(rename = "HULLTYPE_EXPLORER")]
    Explorer,
    #[serde(rename = "HULLTYPE_INTERCEPTOR")]
    Interceptor,
    #[serde(rename = "HULLTYPE_SURVEY")]
    Survey,
    #[serde(rename = "HULLTYPE_STATION")]
    Station,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
pub enum CombatComponentType {
    #[serde(rename = "COMPONENTTYPE_ARMOR")]
    Armor,
    #[serde(rename = "COMPONENTTYPE_SHIELD")]
    Shield,
    #[serde(rename = "COMPONENTTYPE_IMPULSE")]
    Impulse,
    #[serde(rename = "COMPONENTTYPE_WARP")]
    Warp,
    #[serde(rename = "COMPONENTTYPE_WEAPON")]
    Weapon,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticComponent {
    pub id: String,
    pub name: String,
    pub component_type: CombatComponentType,
    #[serde(flatten)]
    pub stats: CombatBaseStats,
    #[serde(default)]
    pub weapon: Option<CombatStaticWeapon>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CombatBaseStats {
    #[serde(default)]
    pub hull_hp: f64,
    #[serde(default)]
    pub shield_hp: f64,
    #[serde(default)]
    pub armor_plating: f64,
    #[serde(default)]
    pub shield_absorption: f64,
    #[serde(default)]
    pub shield_mitigation: f64,
    #[serde(default)]
    pub dodge: f64,
    #[serde(default)]
    pub accuracy: f64,
    #[serde(default)]
    pub armor_piercing: f64,
    #[serde(default)]
    pub shield_piercing: f64,
    #[serde(default)]
    pub hull_piercing: f64,
    #[serde(default)]
    pub crit_chance: f64,
    #[serde(default)]
    pub crit_modifier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticWeapon {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub minimum_damage: f64,
    #[serde(default)]
    pub maximum_damage: f64,
    #[serde(default)]
    pub shots: f64,
    #[serde(default)]
    pub warm_up: i64,
    #[serde(default)]
    pub cooldown: i64,
    #[serde(default)]
    pub accuracy: f64,
    #[serde(default)]
    pub penetration: f64,
    #[serde(default)]
    pub modulation: f64,
    #[serde(default)]
    pub crit_chance: f64,
    #[serde(default)]
    pub crit_modifier: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatModifierEffect {
    pub source_id: String,
    pub source_name: String,
    pub modifier_code: String,
    pub modifier_label: String,
    pub op: String,
    pub values: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_code: Option<String>,
    #[serde(default)]
    pub condition_codes: Vec<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub show_percentage: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombatStaticShip {
    pub hull: CombatStaticHull,
    pub base: CombatBaseStats,
    pub client_ship_lookup_base: Option<CombatBaseStats>,
    pub officer_core_stat_thresholds: BTreeMap<String, Vec<CombatCoreStatThreshold>>,
    pub components: Vec<CombatStaticComponent>,
    pub weapons: Vec<CombatStaticWeapon>,
}

#[derive(Debug, Error)]
pub enum CombatStaticCatalogError {
    #[error("decode combat static catalog: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("invalid combat static catalog: {0}")]
    InvalidData(String),
    #[error("missing static hull {0}")]
    MissingHull(String),
    #[error("missing static component {0}")]
    MissingComponent(String),
}

impl CombatStaticCatalog {
    pub fn embedded() -> Result<Self, CombatStaticCatalogError> {
        Self::from_json(EMBEDDED_COMBAT_CATALOG)
    }

    pub fn from_json(json: &str) -> Result<Self, CombatStaticCatalogError> {
        let catalog = serde_json::from_str::<Self>(json)?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn static_ship(
        &self,
        hull_id: &str,
        component_ids: &[String],
        tier: i64,
        level: i64,
    ) -> Result<CombatStaticShip, CombatStaticCatalogError> {
        let hull = self
            .hulls
            .get(hull_id)
            .cloned()
            .ok_or_else(|| CombatStaticCatalogError::MissingHull(hull_id.to_string()))?;
        let selected_component_ids = if component_ids.is_empty() {
            hull.default_component_ids.as_slice()
        } else {
            component_ids
        };

        let mut base = CombatBaseStats::default();
        let mut components = Vec::with_capacity(selected_component_ids.len());
        let mut weapons = Vec::new();
        for component_id in selected_component_ids {
            if component_id == "-1" || component_id.is_empty() {
                continue;
            }
            let component = self.components.get(component_id).cloned().ok_or_else(|| {
                CombatStaticCatalogError::MissingComponent(component_id.to_string())
            })?;
            base.add(component.stats);
            if let Some(mut weapon) = component.weapon.clone() {
                if weapon.id.is_empty() {
                    weapon.id = component.id.clone();
                }
                if weapon.name.is_empty() {
                    weapon.name = component.name.clone();
                }
                base.add_weapon(&weapon);
                weapons.push(weapon);
            }
            components.push(component);
        }

        if let Some(tiers) = self.ship_tier_modifiers.get(hull_id) {
            if let Some(modifier) = tiers.get(&tier.to_string()) {
                base.add(*modifier);
            }
        }

        Ok(CombatStaticShip {
            client_ship_lookup_base: self
                .client_ship_stat_lookup
                .get(&level.to_string())
                .and_then(|lookup| lookup.get(hull_type_catalog_key(hull.hull_type)))
                .copied(),
            officer_core_stat_thresholds: self.officer_core_stat_thresholds.clone(),
            hull,
            base,
            components,
            weapons,
        })
    }

    fn validate(&self) -> Result<(), CombatStaticCatalogError> {
        for (hull_key, hull) in &self.hulls {
            validate_non_empty("hull id", &hull.id)?;
            if hull_key != &hull.id {
                return invalid(format!(
                    "hull key {hull_key} does not match hull id {}",
                    hull.id
                ));
            }
        }

        for (component_key, component) in &self.components {
            validate_non_empty("component id", &component.id)?;
            if component_key != &component.id {
                return invalid(format!(
                    "component key {component_key} does not match component id {}",
                    component.id
                ));
            }
            validate_base_stats(&format!("component {}", component.id), component.stats)?;
            if let Some(weapon) = &component.weapon {
                validate_weapon(&component.id, weapon)?;
            }
        }

        for (hull_id, tiers) in &self.ship_tier_modifiers {
            validate_non_empty("ship tier hull id", hull_id)?;
            for (tier, stats) in tiers {
                if tier.parse::<i64>().ok().filter(|tier| *tier > 0).is_none() {
                    return invalid(format!("ship tier {hull_id}/{tier} must be positive"));
                }
                validate_base_stats(&format!("ship tier {hull_id}/{tier}"), *stats)?;
            }
        }

        for (level, by_hull_type) in &self.client_ship_stat_lookup {
            if level
                .parse::<i64>()
                .ok()
                .filter(|level| *level > 0)
                .is_none()
            {
                return invalid(format!(
                    "client ship stat lookup level {level} must be positive"
                ));
            }
            for (hull_type, stats) in by_hull_type {
                validate_non_empty("client ship stat lookup hull type", hull_type)?;
                validate_base_stats(
                    &format!("client ship stat lookup {level}/{hull_type}"),
                    *stats,
                )?;
            }
        }

        for effects in self.modifier_effects.values() {
            for effect in effects {
                validate_non_empty("modifier source id", &effect.source_id)?;
                validate_non_empty("modifier code", &effect.modifier_code)?;
                for value in &effect.values {
                    validate_finite(
                        &format!(
                            "modifier {} value for source {}",
                            effect.modifier_code, effect.source_id
                        ),
                        *value,
                    )?;
                }
            }
        }

        Ok(())
    }
}

fn hull_type_catalog_key(hull_type: HullType) -> &'static str {
    match hull_type {
        HullType::Armada => "HULLTYPE_ARMADATARGET",
        HullType::Battleship => "HULLTYPE_BATTLESHIP",
        HullType::Destroyer => "HULLTYPE_DESTROYER",
        HullType::Explorer => "HULLTYPE_EXPLORER",
        HullType::Interceptor => "HULLTYPE_INTERCEPTOR",
        HullType::Survey => "HULLTYPE_SURVEY",
        HullType::Station => "HULLTYPE_STATION",
        HullType::Unknown => "HULLTYPE_UNKNOWN",
    }
}

fn validate_weapon(
    fallback_id: &str,
    weapon: &CombatStaticWeapon,
) -> Result<(), CombatStaticCatalogError> {
    let weapon_id = if weapon.id.trim().is_empty() {
        fallback_id
    } else {
        &weapon.id
    };
    validate_nonnegative_finite(
        &format!("weapon {weapon_id} minimum_damage"),
        weapon.minimum_damage,
    )?;
    validate_nonnegative_finite(
        &format!("weapon {weapon_id} maximum_damage"),
        weapon.maximum_damage,
    )?;
    validate_positive_finite(&format!("weapon {weapon_id} shots"), weapon.shots)?;
    if weapon.warm_up < 0 {
        return invalid(format!("weapon {weapon_id} warm_up must be nonnegative"));
    }
    if weapon.cooldown <= 0 {
        return invalid(format!("weapon {weapon_id} cooldown must be positive"));
    }
    validate_nonnegative_finite(&format!("weapon {weapon_id} accuracy"), weapon.accuracy)?;
    validate_nonnegative_finite(
        &format!("weapon {weapon_id} penetration"),
        weapon.penetration,
    )?;
    validate_nonnegative_finite(&format!("weapon {weapon_id} modulation"), weapon.modulation)?;
    validate_nonnegative_finite(
        &format!("weapon {weapon_id} crit_chance"),
        weapon.crit_chance,
    )?;
    validate_nonnegative_finite(
        &format!("weapon {weapon_id} crit_modifier"),
        weapon.crit_modifier,
    )?;
    Ok(())
}

fn validate_base_stats(
    label: &str,
    stats: CombatBaseStats,
) -> Result<(), CombatStaticCatalogError> {
    validate_nonnegative_finite(&format!("{label} hull_hp"), stats.hull_hp)?;
    validate_nonnegative_finite(&format!("{label} shield_hp"), stats.shield_hp)?;
    validate_nonnegative_finite(&format!("{label} armor_plating"), stats.armor_plating)?;
    validate_nonnegative_finite(
        &format!("{label} shield_absorption"),
        stats.shield_absorption,
    )?;
    validate_nonnegative_finite(
        &format!("{label} shield_mitigation"),
        stats.shield_mitigation,
    )?;
    validate_nonnegative_finite(&format!("{label} dodge"), stats.dodge)?;
    validate_nonnegative_finite(&format!("{label} accuracy"), stats.accuracy)?;
    validate_nonnegative_finite(&format!("{label} armor_piercing"), stats.armor_piercing)?;
    validate_nonnegative_finite(&format!("{label} shield_piercing"), stats.shield_piercing)?;
    validate_nonnegative_finite(&format!("{label} hull_piercing"), stats.hull_piercing)?;
    validate_nonnegative_finite(&format!("{label} crit_chance"), stats.crit_chance)?;
    validate_nonnegative_finite(&format!("{label} crit_modifier"), stats.crit_modifier)?;
    Ok(())
}

fn validate_non_empty(label: &str, value: &str) -> Result<(), CombatStaticCatalogError> {
    if value.trim().is_empty() {
        invalid(format!("{label} must not be empty"))
    } else {
        Ok(())
    }
}

fn validate_positive_finite(label: &str, value: f64) -> Result<(), CombatStaticCatalogError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        invalid(format!("{label} must be positive and finite"))
    }
}

fn validate_nonnegative_finite(label: &str, value: f64) -> Result<(), CombatStaticCatalogError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        invalid(format!("{label} must be nonnegative and finite"))
    }
}

fn validate_finite(label: &str, value: f64) -> Result<(), CombatStaticCatalogError> {
    if value.is_finite() {
        Ok(())
    } else {
        invalid(format!("{label} must be finite"))
    }
}

fn invalid<T>(message: String) -> Result<T, CombatStaticCatalogError> {
    Err(CombatStaticCatalogError::InvalidData(message))
}

impl CombatBaseStats {
    fn add(&mut self, other: Self) {
        self.hull_hp += other.hull_hp;
        self.shield_hp += other.shield_hp;
        self.armor_plating += other.armor_plating;
        self.shield_absorption += other.shield_absorption;
        self.shield_mitigation += other.shield_mitigation;
        self.dodge += other.dodge;
        self.accuracy += other.accuracy;
        self.armor_piercing += other.armor_piercing;
        self.shield_piercing += other.shield_piercing;
        self.hull_piercing += other.hull_piercing;
        self.crit_chance += other.crit_chance;
        self.crit_modifier += other.crit_modifier;
    }

    fn add_weapon(&mut self, weapon: &CombatStaticWeapon) {
        self.accuracy += weapon.accuracy;
        self.armor_piercing += weapon.penetration;
        self.shield_piercing += weapon.modulation;
    }
}
