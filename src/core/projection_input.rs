use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_static_catalog::{
    CombatStaticCatalog, CombatStaticCatalogError, CombatStaticShip, HullType,
};
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionGap {
    pub code: String,
    pub subject: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionSources {
    pub player_ships: Vec<PlayerShipProfile>,
    pub gaps: Vec<ProjectionGap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerShipProfile {
    pub player_ship_id: String,
    pub hull_id: String,
    pub tier: i64,
    pub level: i64,
    pub component_ids: Vec<String>,
    pub static_ship: CombatStaticShip,
}

pub fn build_projection_sources(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> ProjectionSources {
    let mut player_ships = Vec::new();
    let mut gaps = Vec::new();

    for row in snapshot.rows("ship") {
        let Some(player_ship_id) = string_field(row, "psid") else {
            gaps.push(gap(
                "missing_player_ship_id",
                "ship",
                "ship row missing psid",
            ));
            continue;
        };
        let Some(hull_id) = string_field(row, "hull_id") else {
            gaps.push(gap(
                "missing_hull_id",
                &player_ship_id,
                "ship row missing hull_id",
            ));
            continue;
        };
        let tier = match integer_field(row, "tier") {
            Some(tier) => tier,
            None => {
                gaps.push(gap(
                    "missing_ship_tier",
                    &player_ship_id,
                    "ship row missing tier",
                ));
                -1
            }
        };
        let level = match integer_field(row, "level") {
            Some(level) => level,
            None => {
                gaps.push(gap(
                    "missing_ship_level",
                    &player_ship_id,
                    "ship row missing level",
                ));
                -1
            }
        };
        if tier < 0 || level < 0 {
            continue;
        }

        let component_ids = row
            .get("components")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(value_to_string).collect::<Vec<_>>())
            .unwrap_or_default();

        match catalog.static_ship(&hull_id, &component_ids, tier, level) {
            Ok(static_ship) => {
                if !is_supported_projection_hull_type(static_ship.hull.hull_type) {
                    gaps.push(gap(
                        "unsupported_hull_type",
                        &player_ship_id,
                        &format!("unsupported static hull type for {hull_id}"),
                    ));
                    continue;
                }
                player_ships.push(PlayerShipProfile {
                    player_ship_id,
                    hull_id,
                    tier,
                    level,
                    component_ids,
                    static_ship,
                });
            }
            Err(error) => gaps.push(static_catalog_gap(&player_ship_id, error)),
        }
    }

    ProjectionSources { player_ships, gaps }
}

fn static_catalog_gap(subject: &str, error: CombatStaticCatalogError) -> ProjectionGap {
    let code = match error {
        CombatStaticCatalogError::Decode(_) | CombatStaticCatalogError::InvalidData(_) => {
            "invalid_static_catalog"
        }
        CombatStaticCatalogError::MissingHull(_) => "missing_static_hull",
        CombatStaticCatalogError::MissingComponent(_) => "missing_static_component",
    };
    gap(code, subject, &error.to_string())
}

fn gap(code: &str, subject: &str, detail: &str) -> ProjectionGap {
    ProjectionGap {
        code: code.to_string(),
        subject: subject.to_string(),
        detail: detail.to_string(),
    }
}

fn string_field(row: &Value, key: &str) -> Option<String> {
    row.get(key).and_then(value_to_string)
}

fn integer_field(row: &Value, key: &str) -> Option<i64> {
    match row.get(key)? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn is_supported_projection_hull_type(hull_type: HullType) -> bool {
    matches!(
        hull_type,
        HullType::Armada
            | HullType::Battleship
            | HullType::Destroyer
            | HullType::Explorer
            | HullType::Interceptor
            | HullType::Survey
    )
}
