use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::raw_snapshot::RawSnapshot;
use crate::core::static_catalog::{OfficerSpec, ShipSpec, StaticCatalog};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OwnedShip {
    pub ship_id: String,
    pub spec: ShipSpec,
    pub level: u32,
    pub tier: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OwnedOfficer {
    pub officer_id: String,
    pub display_name: String,
    pub spec: OfficerSpec,
    pub level: u32,
    pub rank: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerProfile {
    pub owned_ships: Vec<OwnedShip>,
    pub owned_officers: Vec<OwnedOfficer>,
    pub missing_inputs: Vec<String>,
}

impl PlayerProfile {
    pub fn from_snapshot(snapshot: &RawSnapshot, catalog: &StaticCatalog) -> Self {
        let mut missing_inputs = Vec::new();
        let mut owned_ships = snapshot
            .rows("ship")
            .into_iter()
            .filter_map(|row| resolve_ship(row, catalog, &mut missing_inputs))
            .collect::<Vec<_>>();
        owned_ships.sort_by(|a, b| {
            a.spec
                .display_name
                .cmp(&b.spec.display_name)
                .then_with(|| a.ship_id.cmp(&b.ship_id))
        });

        let mut owned_officers = snapshot
            .rows("officer")
            .into_iter()
            .filter_map(|row| resolve_officer(row, catalog, &mut missing_inputs))
            .collect::<Vec<_>>();
        owned_officers.sort_by(|a, b| a.officer_id.cmp(&b.officer_id));

        if owned_ships.is_empty() {
            missing_inputs.push("no owned ships are available from sync".to_string());
        }
        if owned_officers.is_empty() {
            missing_inputs.push("no owned officers are available from sync".to_string());
        }

        Self {
            owned_ships,
            owned_officers,
            missing_inputs,
        }
    }
}

fn resolve_ship(
    row: &Value,
    catalog: &StaticCatalog,
    missing_inputs: &mut Vec<String>,
) -> Option<OwnedShip> {
    let ship_id = field_string(row, &["psid", "id", "ship_id"]).unwrap_or_else(|| {
        missing_inputs.push("ship row is missing a player ship id".to_string());
        "unknown".to_string()
    });
    let Some(spec_id) = field_string(row, &["hull", "hull_id", "sid", "ship_spec_id"]) else {
        missing_inputs.push(format!("ship {ship_id} is missing a static hull id"));
        return None;
    };
    let Some(spec) = catalog.ship_by_sync_hull_id(&spec_id).cloned() else {
        missing_inputs.push(format!(
            "ship {ship_id} references unknown static hull {spec_id}"
        ));
        return None;
    };

    Some(OwnedShip {
        ship_id,
        spec,
        level: field_u32(row, &["level"]).unwrap_or(1),
        tier: field_u32(row, &["tier"]).unwrap_or(1),
    })
}

fn resolve_officer(
    row: &Value,
    catalog: &StaticCatalog,
    missing_inputs: &mut Vec<String>,
) -> Option<OwnedOfficer> {
    let Some(officer_id) = field_string(row, &["oid", "id", "officer_id"]) else {
        missing_inputs.push("officer row is missing an officer id".to_string());
        return None;
    };
    let Some(spec) = catalog.officer_by_id(&officer_id).cloned() else {
        if catalog.is_non_crew_officer_id(&officer_id) {
            return None;
        }
        missing_inputs.push(format!(
            "officer {officer_id} is missing from the static catalog"
        ));
        return None;
    };

    let rank = field_u32(row, &["rank"]).unwrap_or(1);
    if rank == 0 {
        return None;
    }

    Some(OwnedOfficer {
        officer_id,
        display_name: spec.display_name.clone(),
        spec,
        level: field_u32(row, &["level"]).unwrap_or(1),
        rank,
    })
}

fn field_string(row: &Value, fields: &[&str]) -> Option<String> {
    fields.iter().find_map(|field| match row.get(*field)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    })
}

fn field_u32(row: &Value, fields: &[&str]) -> Option<u32> {
    fields.iter().find_map(|field| match row.get(*field)? {
        Value::Number(number) => number.as_u64().and_then(|value| u32::try_from(value).ok()),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}
