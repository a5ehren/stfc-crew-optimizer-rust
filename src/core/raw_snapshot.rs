use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::sync_payload::{ParsedBatch, ParsedRowKind};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RawSnapshot {
    pub version: u32,
    pub last_sync_unix_ms: Option<u128>,
    pub last_prime_sync: bool,
    pub by_type: BTreeMap<String, BTreeMap<String, Value>>,
    pub unknown_rows: Vec<Value>,
}

impl RawSnapshot {
    pub fn apply_batch(&mut self, batch: &ParsedBatch, prime_sync: Option<bool>) {
        self.version = 1;
        if let Some(prime_sync) = prime_sync {
            self.last_prime_sync = prime_sync;
        }
        self.last_sync_unix_ms = Some(current_unix_ms());

        let mut active_missions: Option<BTreeMap<String, Value>> = None;

        for row in &batch.rows {
            if row.kind == ParsedRowKind::Unknown {
                self.unknown_rows.push(row.raw.clone());
                continue;
            }

            match row.row_type.as_deref() {
                Some("completed_job") => {
                    if let Some(key) = Self::row_key(&row.raw) {
                        if let Some(jobs) = self.by_type.get_mut("job") {
                            jobs.remove(&key);
                        }
                    } else {
                        self.unknown_rows.push(row.raw.clone());
                    }
                }
                Some("active_mission") => {
                    if let Some(key) = Self::row_key(&row.raw) {
                        active_missions
                            .get_or_insert_with(BTreeMap::new)
                            .insert(key, row.raw.clone());
                    } else {
                        self.unknown_rows.push(row.raw.clone());
                    }
                }
                Some("expired_buff") => {
                    if let Some(key) = Self::field_key(&row.raw, "bid") {
                        if let Some(buffs) = self.by_type.get_mut("buff") {
                            buffs.remove(&key);
                        }
                    } else {
                        self.unknown_rows.push(row.raw.clone());
                    }
                }
                Some("mission") => {
                    if let Some(key) = Self::row_key(&row.raw) {
                        if let Some(active_missions) = self.by_type.get_mut("active_mission") {
                            active_missions.remove(&key);
                        }
                        self.by_type
                            .entry("mission".to_owned())
                            .or_default()
                            .insert(key, row.raw.clone());
                    } else {
                        self.unknown_rows.push(row.raw.clone());
                    }
                }
                Some(row_type) => {
                    if let Some(key) = Self::row_key(&row.raw) {
                        self.by_type
                            .entry(row_type.to_owned())
                            .or_default()
                            .insert(key, row.raw.clone());
                    } else {
                        self.unknown_rows.push(row.raw.clone());
                    }
                }
                None => self.unknown_rows.push(row.raw.clone()),
            }
        }

        if let Some(active_missions) = active_missions {
            self.by_type
                .insert("active_mission".to_owned(), active_missions);
        }
    }

    pub fn rows(&self, row_type: &str) -> Vec<&Value> {
        self.by_type
            .get(row_type)
            .map(|rows| rows.values().collect())
            .unwrap_or_default()
    }

    pub fn row_key(row: &Value) -> Option<String> {
        match row.get("type").and_then(Value::as_str) {
            Some("active_mission") => Self::field_key(row, "mid"),
            Some("research") => Self::field_key(row, "rid"),
            Some("module") => Self::field_key(row, "bid"),
            Some("ship") => Self::field_key(row, "psid"),
            Some("officer") => Self::field_key(row, "oid"),
            Some("ft") => Self::field_key(row, "fid"),
            Some("trait") => Some(format!(
                "{}:{}",
                Self::field_key(row, "oid")?,
                Self::field_key(row, "tid")?
            )),
            Some("inventory") => Some(format!(
                "{}:{}",
                Self::field_key(row, "item_type")?,
                Self::field_key(row, "refid")?
            )),
            Some("slot") => Self::field_key(row, "sid"),
            Some("buff") => Self::field_key(row, "bid"),
            Some("battlelog") => Self::field_key(row, "bid")
                .or_else(|| Self::field_key(row, "id"))
                .or_else(|| {
                    row.get("journal")
                        .and_then(|journal| Self::field_key(journal, "id"))
                }),
            Some("completed_job") => Self::field_key(row, "uuid"),
            Some("emerald_chain") => Self::field_key(row, "bid")
                .or_else(|| Self::field_key(row, "id"))
                .or_else(|| Some("current".to_owned())),
            Some("job") => Self::field_key(row, "uuid")
                .or_else(|| Self::field_key(row, "id"))
                .or_else(|| Self::field_key(row, "jid")),
            Some("mission") => Self::field_key(row, "mid"),
            Some("resource") => Self::field_key(row, "rid").or_else(|| Self::field_key(row, "id")),
            _ => None,
        }
    }

    fn field_key(row: &Value, field: &str) -> Option<String> {
        let value = row.get(field)?;
        match value {
            Value::Number(number) => Some(number.to_string()),
            Value::String(text) => Some(text.clone()),
            _ => None,
        }
    }
}

fn current_unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
