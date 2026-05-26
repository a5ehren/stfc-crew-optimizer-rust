use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const EMBEDDED_CATALOG: &str = include_str!("../static_catalog/catalog.compact.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogEffect {
    pub source_id: String,
    pub source_name: String,
    pub modifier_code: String,
    pub modifier_label: String,
    pub op: String,
    pub values: Vec<f64>,
    pub show_percentage: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaticCatalog {
    pub build_label: String,
    pub research: BTreeMap<String, Vec<CatalogEffect>>,
    pub modules: BTreeMap<String, Vec<CatalogEffect>>,
    pub forbidden_tech: BTreeMap<String, BTreeMap<String, Vec<CatalogEffect>>>,
    pub buffs_by_id: BTreeMap<String, Vec<CatalogEffect>>,
}

#[derive(Debug, Error)]
pub enum StaticCatalogError {
    #[error("decode static catalog: {0}")]
    Decode(#[from] serde_json::Error),
}

impl StaticCatalog {
    pub fn embedded() -> Result<Self, StaticCatalogError> {
        Self::from_json(EMBEDDED_CATALOG)
    }

    pub fn from_json(json: &str) -> Result<Self, StaticCatalogError> {
        Ok(serde_json::from_str(json)?)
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
}
