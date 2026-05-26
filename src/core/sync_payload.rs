use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParsedRowKind {
    Known,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedRow {
    pub row_type: Option<String>,
    pub kind: ParsedRowKind,
    pub raw: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedBatch {
    pub rows: Vec<ParsedRow>,
}

#[derive(Debug, Error)]
pub enum SyncPayloadError {
    #[error("invalid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("expected sync array at request body root")]
    ExpectedArray,
    #[error("expected sync row object at array index {0}")]
    ExpectedObject(usize),
}

pub fn parse_sync_body(body: &[u8]) -> Result<ParsedBatch, SyncPayloadError> {
    let value: Value = serde_json::from_slice(body)?;
    let rows = value.as_array().ok_or(SyncPayloadError::ExpectedArray)?;

    let mut parsed_rows = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let object = row
            .as_object()
            .ok_or(SyncPayloadError::ExpectedObject(index))?;
        let row_type = string_field(object, "type");
        let kind = match row_type.as_deref() {
            Some("active_mission")
            | Some("battlelog")
            | Some("buff")
            | Some("completed_job")
            | Some("emerald_chain")
            | Some("expired_buff")
            | Some("ft")
            | Some("inventory")
            | Some("job")
            | Some("mission")
            | Some("module")
            | Some("officer")
            | Some("research")
            | Some("resource")
            | Some("ship")
            | Some("slot")
            | Some("trait") => ParsedRowKind::Known,
            _ => ParsedRowKind::Unknown,
        };

        parsed_rows.push(ParsedRow {
            row_type,
            kind,
            raw: row.clone(),
        });
    }

    Ok(ParsedBatch { rows: parsed_rows })
}

fn string_field(object: &Map<String, Value>, key: &str) -> Option<String> {
    object.get(key).and_then(Value::as_str).map(str::to_owned)
}
