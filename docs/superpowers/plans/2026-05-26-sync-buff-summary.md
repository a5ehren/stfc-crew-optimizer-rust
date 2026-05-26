# Sync Buff Summary Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a local Dioxus desktop app that accepts current `stfc-mod` sync payloads, maintains one latest raw snapshot, derives a static-catalog-backed buff summary, and displays overview plus drilldown.

**Architecture:** Keep the desktop app as a single process. Run an embedded Axum localhost receiver beside the Dioxus UI, merge POSTed sync rows into a latest-by-type snapshot, atomically persist that snapshot, and derive dashboard data from snapshot plus an embedded compact static catalog. Keep parsing, merging, storage, catalog loading, and summary generation in testable non-UI modules.

**Tech Stack:** Rust 2021, Dioxus 0.7, Axum 0.8, Tokio 1.x, Serde/serde_json, temp files for tests, Tower ServiceExt for receiver tests.

---

## Scope Check

This is one vertical slice, not four independent projects. Each task produces a working, testable layer:

- Parse existing sync JSON arrays.
- Merge rows into one latest raw snapshot.
- Save and load that snapshot atomically.
- Embed a compact generated static catalog.
- Derive buff overview and source drilldown.
- Accept POSTs without requiring `stfc-sync-token`.
- Replace starter UI with the dashboard.

Combat formulas, hosted deployment, token authentication, and sync payload changes are outside this plan.

## File Structure

- Modify `Cargo.toml`: add runtime and test dependencies.
- Modify `src/main.rs`: replace template routing with app boot, shared app handle, receiver startup, and dashboard mount.
- Modify `src/views/mod.rs`: export the dashboard view and remove starter blog/home exports during UI replacement.
- Create `src/views/dashboard.rs`: Dioxus dashboard.
- Create `assets/styling/dashboard.css`: work-focused dashboard styles.
- Create `src/core/mod.rs`: core module exports.
- Create `src/core/sync_payload.rs`: parse raw request bodies into sync rows.
- Create `src/core/raw_snapshot.rs`: latest-by-type merge state.
- Create `src/core/snapshot_store.rs`: atomic snapshot persistence.
- Create `src/core/static_catalog.rs`: embedded catalog model and lookup helpers.
- Create `src/core/buff_summary.rs`: derived overview and drilldown rows.
- Create `src/core/app_state.rs`: shared runtime state for receiver and UI.
- Create `src/core/receiver.rs`: Axum router, handler, and background server.
- Create `src/static_catalog/catalog.compact.json`: checked-in compact generated catalog.
- Create `src/bin/build_static_catalog.rs`: repeatable generator from decoded-static JSON files.
- Create `tests/sync_payload_tests.rs`, `tests/raw_snapshot_tests.rs`, `tests/snapshot_store_tests.rs`, `tests/static_catalog_tests.rs`, `tests/buff_summary_tests.rs`, and `tests/receiver_tests.rs`: focused integration tests for core behavior.
- Modify `README.md`: document the local receiver URL and `stfc-mod` sync target shape.

## Task 1: Dependencies And Module Shell

**Files:**
- Modify: `Cargo.toml`
- Create: `src/lib.rs`
- Create: `src/core/mod.rs`
- Create: `src/core/app_state.rs`
- Create: `src/core/buff_summary.rs`
- Create: `src/core/raw_snapshot.rs`
- Create: `src/core/receiver.rs`
- Create: `src/core/snapshot_store.rs`
- Create: `src/core/static_catalog.rs`
- Create: `src/core/sync_payload.rs`

- [ ] **Step 1: Add dependencies**

Update `Cargo.toml` dependencies to this shape, preserving the existing package metadata:

```toml
[dependencies]
axum = "0.8"
bytes = "1"
dioxus = { version = "0.7.9", features = ["router", "fullstack"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
tokio = { version = "1", features = ["fs", "macros", "net", "rt-multi-thread", "sync", "time"] }

[dev-dependencies]
tempfile = "3"
tower = { version = "0.5", features = ["util"] }
```

- [ ] **Step 2: Create library and core module shell**

Create `src/lib.rs`:

```rust
pub mod core;
```

Create `src/core/mod.rs`:

```rust
pub mod app_state;
pub mod buff_summary;
pub mod raw_snapshot;
pub mod receiver;
pub mod snapshot_store;
pub mod static_catalog;
pub mod sync_payload;
```

Create these empty module files so `cargo check` passes before each module is filled in:

```text
src/core/app_state.rs
src/core/buff_summary.rs
src/core/raw_snapshot.rs
src/core/receiver.rs
src/core/snapshot_store.rs
src/core/static_catalog.rs
src/core/sync_payload.rs
```

Each empty file should contain:

```rust
// Module stub for staged implementation; Task 1 keeps the crate compiling.
```

- [ ] **Step 3: Verify dependencies resolve**

Run:

```bash
cargo check
```

Expected: the project compiles, with no errors caused by the new dependencies or `core` module declaration.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml Cargo.lock src/lib.rs src/core
git commit -m "chore: add sync core dependencies"
```

## Task 2: Sync Payload Parser

**Files:**
- Create: `src/core/sync_payload.rs`
- Create: `tests/sync_payload_tests.rs`

- [ ] **Step 1: Write parser tests**

Create `tests/sync_payload_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::sync_payload::{parse_sync_body, ParsedRowKind};

#[test]
fn parses_known_rows_without_requiring_headers() {
    let body = br#"[
        {"type":"research","rid":42,"level":7},
        {"type":"module","bid":59,"level":22},
        {"type":"ship","psid":100,"hull_id":200,"tier":3,"level":15,"level_percentage":0.5,"components":[1,2]},
        {"type":"buff","bid":123,"level":4,"expiry_time":null},
        {"type":"expired_buff","bid":456}
    ]"#;

    let parsed = parse_sync_body(body).expect("valid sync array");

    assert_eq!(parsed.rows.len(), 5);
    assert_eq!(parsed.rows[0].kind, ParsedRowKind::Known);
    assert_eq!(parsed.rows[1].row_type.as_deref(), Some("module"));
    assert_eq!(parsed.rows[4].row_type.as_deref(), Some("expired_buff"));
}

#[test]
fn retains_unknown_rows() {
    let body = br#"[{"type":"new_surface","id":99,"value":"kept"}]"#;

    let parsed = parse_sync_body(body).expect("valid sync array");

    assert_eq!(parsed.rows.len(), 1);
    assert_eq!(parsed.rows[0].kind, ParsedRowKind::Unknown);
    assert_eq!(parsed.rows[0].raw["value"], "kept");
}

#[test]
fn rejects_malformed_json() {
    let err = parse_sync_body(br#"[{"type":"research"}"#).expect_err("malformed json fails");

    assert!(err.to_string().contains("invalid JSON"));
}

#[test]
fn rejects_non_array_json() {
    let err = parse_sync_body(br#"{"type":"research"}"#).expect_err("object body fails");

    assert!(err.to_string().contains("expected sync array"));
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test sync_payload_tests
```

Expected: FAIL because `sync_payload` items are not defined.

- [ ] **Step 3: Implement parser**

Create `src/core/sync_payload.rs`:

```rust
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
            Some("battlelog")
            | Some("buff")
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
```

- [ ] **Step 4: Verify parser tests pass**

Run:

```bash
cargo test --test sync_payload_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/core/sync_payload.rs tests/sync_payload_tests.rs
git commit -m "feat: parse stfc sync payloads"
```

## Task 3: Latest Raw Snapshot Merge

**Files:**
- Create: `src/core/raw_snapshot.rs`
- Create: `tests/raw_snapshot_tests.rs`

- [ ] **Step 1: Write merge tests**

Create `tests/raw_snapshot_tests.rs`:

```rust
use serde_json::json;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn merges_latest_rows_by_sync_type_and_key() {
    let mut snapshot = RawSnapshot::default();
    let first = parse_sync_body(br#"[{"type":"research","rid":42,"level":1}]"#).unwrap();
    let second = parse_sync_body(br#"[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":22}]"#).unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("research").len(), 1);
    assert_eq!(snapshot.rows("research")[0]["level"], 2);
    assert_eq!(snapshot.rows("module")[0]["bid"], 59);
}

#[test]
fn removes_active_buffs_when_expired_buff_arrives() {
    let mut snapshot = RawSnapshot::default();
    let add = parse_sync_body(br#"[{"type":"buff","bid":123,"level":4,"expiry_time":null}]"#).unwrap();
    let expire = parse_sync_body(br#"[{"type":"expired_buff","bid":123}]"#).unwrap();

    snapshot.apply_batch(&add, None);
    snapshot.apply_batch(&expire, None);

    assert!(snapshot.rows("buff").is_empty());
}

#[test]
fn keeps_unknown_rows_for_inspection() {
    let mut snapshot = RawSnapshot::default();
    let batch = parse_sync_body(br#"[{"type":"new_surface","id":99,"value":"kept"}]"#).unwrap();

    snapshot.apply_batch(&batch, None);

    assert_eq!(snapshot.unknown_rows.len(), 1);
    assert_eq!(snapshot.unknown_rows[0]["value"], "kept");
}

#[test]
fn uses_stable_keys_for_known_current_sync_shapes() {
    assert_eq!(RawSnapshot::row_key(&json!({"type":"research","rid":42})).as_deref(), Some("42"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"module","bid":59})).as_deref(), Some("59"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"ship","psid":100})).as_deref(), Some("100"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"officer","oid":7})).as_deref(), Some("7"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"ft","fid":8})).as_deref(), Some("8"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"trait","oid":7,"tid":9})).as_deref(), Some("7:9"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"inventory","item_type":1,"refid":55})).as_deref(), Some("1:55"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"slot","sid":66})).as_deref(), Some("66"));
    assert_eq!(RawSnapshot::row_key(&json!({"type":"buff","bid":123})).as_deref(), Some("123"));
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test raw_snapshot_tests
```

Expected: FAIL because `raw_snapshot` is not defined.

- [ ] **Step 3: Implement raw snapshot**

Create `src/core/raw_snapshot.rs`:

```rust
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

        for row in &batch.rows {
            if row.kind == ParsedRowKind::Unknown {
                self.unknown_rows.push(row.raw.clone());
                continue;
            }

            match row.row_type.as_deref() {
                Some("expired_buff") => {
                    if let Some(key) = Self::field_key(&row.raw, "bid") {
                        if let Some(buffs) = self.by_type.get_mut("buff") {
                            buffs.remove(&key);
                        }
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
    }

    pub fn rows(&self, row_type: &str) -> Vec<&Value> {
        self.by_type
            .get(row_type)
            .map(|rows| rows.values().collect())
            .unwrap_or_default()
    }

    pub fn row_key(row: &Value) -> Option<String> {
        match row.get("type").and_then(Value::as_str) {
            Some("research") => Self::field_key(row, "rid"),
            Some("module") => Self::field_key(row, "bid"),
            Some("ship") => Self::field_key(row, "psid"),
            Some("officer") => Self::field_key(row, "oid"),
            Some("ft") => Self::field_key(row, "fid"),
            Some("trait") => Some(format!("{}:{}", Self::field_key(row, "oid")?, Self::field_key(row, "tid")?)),
            Some("inventory") => Some(format!(
                "{}:{}",
                Self::field_key(row, "item_type")?,
                Self::field_key(row, "refid")?
            )),
            Some("slot") => Self::field_key(row, "sid"),
            Some("buff") => Self::field_key(row, "bid"),
            Some("battlelog") => Self::field_key(row, "bid").or_else(|| Self::field_key(row, "id")),
            Some("emerald_chain") => Self::field_key(row, "bid").or_else(|| Self::field_key(row, "id")),
            Some("job") => Self::field_key(row, "id").or_else(|| Self::field_key(row, "jid")),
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
```

- [ ] **Step 4: Verify merge tests pass**

Run:

```bash
cargo test --test raw_snapshot_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/core/raw_snapshot.rs tests/raw_snapshot_tests.rs
git commit -m "feat: merge latest sync snapshot"
```

## Task 4: Atomic Snapshot Store

**Files:**
- Create: `src/core/snapshot_store.rs`
- Create: `tests/snapshot_store_tests.rs`

- [ ] **Step 1: Write store tests**

Create `tests/snapshot_store_tests.rs`:

```rust
use serde_json::json;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::snapshot_store::{load_snapshot, save_snapshot};

#[test]
fn missing_snapshot_loads_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");

    let loaded = load_snapshot(&path).expect("missing file is not fatal");

    assert_eq!(loaded, RawSnapshot::default());
}

#[test]
fn saves_and_loads_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert("42".to_string(), json!({"type":"research","rid":42,"level":7}));

    save_snapshot(&path, &snapshot).expect("save succeeds");
    let loaded = load_snapshot(&path).expect("load succeeds");

    assert_eq!(loaded.rows("research")[0]["level"], 7);
}

#[test]
fn corrupt_snapshot_returns_error_without_deleting_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    std::fs::write(&path, b"{not json").unwrap();

    let err = load_snapshot(&path).expect_err("corrupt json fails");

    assert!(err.to_string().contains("read snapshot"));
    assert!(path.exists());
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test snapshot_store_tests
```

Expected: FAIL because `snapshot_store` is not defined.

- [ ] **Step 3: Implement atomic load/save**

Create `src/core/snapshot_store.rs`:

```rust
use std::io::Write;
use std::path::Path;

use thiserror::Error;

use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Error)]
pub enum SnapshotStoreError {
    #[error("create snapshot directory {path}: {source}")]
    CreateDir {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("read snapshot {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("read snapshot {path}: {source}")]
    Decode {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("write snapshot {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

pub fn load_snapshot(path: &Path) -> Result<RawSnapshot, SnapshotStoreError> {
    if !path.exists() {
        return Ok(RawSnapshot::default());
    }

    let bytes = std::fs::read(path).map_err(|source| SnapshotStoreError::Read {
        path: path.display().to_string(),
        source,
    })?;

    serde_json::from_slice(&bytes).map_err(|source| SnapshotStoreError::Decode {
        path: path.display().to_string(),
        source,
    })
}

pub fn save_snapshot(path: &Path, snapshot: &RawSnapshot) -> Result<(), SnapshotStoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SnapshotStoreError::CreateDir {
            path: parent.display().to_string(),
            source,
        })?;
    }

    let tmp_path = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(snapshot).map_err(|source| SnapshotStoreError::Decode {
        path: path.display().to_string(),
        source,
    })?;

    {
        let mut file = std::fs::File::create(&tmp_path).map_err(|source| SnapshotStoreError::Write {
            path: tmp_path.display().to_string(),
            source,
        })?;
        file.write_all(&bytes).map_err(|source| SnapshotStoreError::Write {
            path: tmp_path.display().to_string(),
            source,
        })?;
        file.sync_all().map_err(|source| SnapshotStoreError::Write {
            path: tmp_path.display().to_string(),
            source,
        })?;
    }

    std::fs::rename(&tmp_path, path).map_err(|source| SnapshotStoreError::Write {
        path: path.display().to_string(),
        source,
    })
}
```

- [ ] **Step 4: Verify store tests pass**

Run:

```bash
cargo test --test snapshot_store_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/core/snapshot_store.rs tests/snapshot_store_tests.rs
git commit -m "feat: persist latest sync snapshot"
```

## Task 5: Embedded Static Catalog

**Files:**
- Create: `src/core/static_catalog.rs`
- Create: `src/bin/build_static_catalog.rs`
- Create: `src/static_catalog/catalog.compact.json`
- Create: `tests/static_catalog_tests.rs`

- [ ] **Step 1: Write catalog tests**

Create `tests/static_catalog_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::static_catalog::{CatalogEffect, StaticCatalog};

#[test]
fn loads_embedded_catalog() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    assert!(!catalog.build_label.is_empty());
}

#[test]
fn resolves_fixture_research_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.research_effects("42");

    assert_eq!(effects, vec![CatalogEffect {
        source_id: "42".to_string(),
        source_name: "loca:research-42".to_string(),
        modifier_code: "64".to_string(),
        modifier_label: "Modifier 64".to_string(),
        op: "BUFFOPERATION_ADD".to_string(),
        values: vec![10.0, 20.0],
        show_percentage: false,
    }]);
}

#[test]
fn resolves_fixture_module_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.module_effects("59");

    assert_eq!(effects[0].source_name, "loca:module-59");
    assert_eq!(effects[0].modifier_code, "135");
    assert_eq!(effects[0].values[1], 110.0);
}

const FIXTURE: &str = r#"{
  "build_label": "test-fixture",
  "research": {
    "42": [{
      "source_id": "42",
      "source_name": "loca:research-42",
      "modifier_code": "64",
      "modifier_label": "Modifier 64",
      "op": "BUFFOPERATION_ADD",
      "values": [10.0, 20.0],
      "show_percentage": false
    }]
  },
  "modules": {
    "59": [{
      "source_id": "59",
      "source_name": "loca:module-59",
      "modifier_code": "135",
      "modifier_label": "Modifier 135",
      "op": "BUFFOPERATION_ADD",
      "values": [90.0, 110.0],
      "show_percentage": false
    }]
  },
  "forbidden_tech": {},
  "buffs_by_id": {}
}"#;
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test static_catalog_tests
```

Expected: FAIL because `static_catalog` is not defined and the embedded catalog file does not exist.

- [ ] **Step 3: Implement catalog model and embedded loader**

Create `src/core/static_catalog.rs`:

```rust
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
    pub forbidden_tech: BTreeMap<String, Vec<CatalogEffect>>,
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

    pub fn forbidden_tech_effects(&self, tech_id: &str) -> Vec<CatalogEffect> {
        self.forbidden_tech.get(tech_id).cloned().unwrap_or_default()
    }

    pub fn buff_effects(&self, buff_id: &str) -> Vec<CatalogEffect> {
        self.buffs_by_id.get(buff_id).cloned().unwrap_or_default()
    }
}
```

- [ ] **Step 4: Add a minimal embedded catalog**

Create `src/static_catalog/catalog.compact.json`:

```json
{
  "build_label": "bootstrap-empty",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {}
}
```

- [ ] **Step 5: Add repeatable generator**

Create `src/bin/build_static_catalog.rs`. It reads decoded-static files and writes the compact JSON file. The generator intentionally emits `loca:<id>` labels until localization is added.

```rust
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
    let decoded_dir = PathBuf::from(args.next().expect("usage: build_static_catalog <decoded-static-dir> <out-json>"));
    let out_path = PathBuf::from(args.next().expect("usage: build_static_catalog <decoded-static-dir> <out-json>"));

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
    let Some(projects) = specs.get("researchProjects").and_then(Value::as_object) else { return; };
    let effects = specs.get("researchEffects").unwrap_or(&Value::Null);

    for (project_id, project) in projects {
        let mut rows = Vec::new();
        let source_name = source_name(project, project_id);
        if let Some(effect_ids) = project.get("buffEffectsIds").and_then(Value::as_array) {
            for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                if let Some(effect) = effects.get(effect_id) {
                    if let Some(row) = compact_effect(project_id, &source_name, effect) {
                        catalog.buffs_by_id.entry(effect_id.to_string()).or_default().push(row.clone());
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
    let Some(buffs) = specs.get("starbaseBuffsSpecs").and_then(Value::as_object) else { return; };
    for (buff_id, effect) in buffs {
        let module_id = effect
            .pointer("/attributes/moduleId")
            .and_then(Value::as_str)
            .unwrap_or(buff_id);
        let source = source_name(effect, module_id);
        if let Some(row) = compact_effect(module_id, &source, effect) {
            catalog.modules.entry(module_id.to_string()).or_default().push(row.clone());
            catalog.buffs_by_id.entry(buff_id.to_string()).or_default().push(row);
        }
    }
}

fn add_forbidden_tech(catalog: &mut CompactCatalog, tech_specs: &Value, buff_specs: &Value) {
    let Some(techs) = tech_specs.get("forbiddenTechSpecs").and_then(Value::as_array) else { return; };
    let effects = buff_specs.get("forbiddenTechBuffsSpecs").unwrap_or(&Value::Null);

    for tech in techs {
        let Some(tech_id) = tech.get("id").and_then(Value::as_str) else { continue; };
        let source = source_name(tech, tech_id);
        let mut rows = Vec::new();
        if let Some(tiers) = tech.get("tiers").and_then(Value::as_array) {
            for tier in tiers {
                if let Some(effect_ids) = tier.get("buffEffectsIds").and_then(Value::as_array) {
                    for effect_id in effect_ids.iter().filter_map(Value::as_str) {
                        if let Some(effect) = effects.get(effect_id) {
                            if let Some(row) = compact_effect(tech_id, &source, effect) {
                                catalog.buffs_by_id.entry(effect_id.to_string()).or_default().push(row.clone());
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
        op: effect.get("op").and_then(Value::as_str).unwrap_or("BUFFOPERATION_UNKNOWN").to_string(),
        values,
        show_percentage: effect.get("showPercentage").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn source_name(value: &Value, fallback_id: &str) -> String {
    value
        .pointer("/idRefs/locaId")
        .and_then(Value::as_str)
        .map(|loca| format!("loca:{loca}"))
        .unwrap_or_else(|| format!("id:{fallback_id}"))
}
```

- [ ] **Step 6: Run catalog tests**

Run:

```bash
cargo test --test static_catalog_tests
```

Expected: PASS.

- [ ] **Step 7: Generate the real compact catalog when decoded statics are available**

Run this with the current local decoded statics path:

```bash
cargo run --bin build_static_catalog -- \
  /Users/ebendler/projects/stfc-mod/reports/combat-model/decoded-static \
  src/static_catalog/catalog.compact.json
```

Expected: `src/static_catalog/catalog.compact.json` contains non-empty `research`, `modules`, `forbidden_tech`, and `buffs_by_id` maps.

- [ ] **Step 8: Commit**

```bash
git add src/core/static_catalog.rs src/bin/build_static_catalog.rs src/static_catalog/catalog.compact.json tests/static_catalog_tests.rs
git commit -m "feat: embed compact static catalog"
```

## Task 6: Buff Summary Derivation

**Files:**
- Create: `src/core/buff_summary.rs`
- Create: `tests/buff_summary_tests.rs`

- [ ] **Step 1: Write summary tests**

Create `tests/buff_summary_tests.rs`:

```rust
use serde_json::json;
use stfc_crew_optimizer_rust::core::buff_summary::{build_buff_summary, SourceCategory};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[test]
fn summarizes_known_research_and_module_effects() {
    let catalog = StaticCatalog::from_json(FIXTURE).unwrap();
    let mut snapshot = RawSnapshot::default();
    snapshot.by_type.entry("research".to_string()).or_default().insert(
        "42".to_string(),
        json!({"type":"research","rid":42,"level":2}),
    );
    snapshot.by_type.entry("module".to_string()).or_default().insert(
        "59".to_string(),
        json!({"type":"module","bid":59,"level":2}),
    );

    let summary = build_buff_summary(&snapshot, &catalog);

    assert_eq!(summary.groups.len(), 2);
    assert_eq!(summary.groups[0].modifier_code, "135");
    assert_eq!(summary.groups[0].known_total, 110.0);
    assert_eq!(summary.groups[0].sources[0].category, SourceCategory::Building);
    assert_eq!(summary.groups[1].modifier_code, "64");
    assert_eq!(summary.groups[1].known_total, 20.0);
}

#[test]
fn shows_unresolved_rows_in_drilldown() {
    let catalog = StaticCatalog::from_json(FIXTURE).unwrap();
    let mut snapshot = RawSnapshot::default();
    snapshot.by_type.entry("research".to_string()).or_default().insert(
        "99".to_string(),
        json!({"type":"research","rid":99,"level":1}),
    );

    let summary = build_buff_summary(&snapshot, &catalog);

    assert_eq!(summary.unresolved_sources, 1);
    assert_eq!(summary.groups[0].sources[0].unresolved_reason.as_deref(), Some("catalog miss"));
}

const FIXTURE: &str = r#"{
  "build_label": "summary-fixture",
  "research": {
    "42": [{
      "source_id": "42",
      "source_name": "loca:research-42",
      "modifier_code": "64",
      "modifier_label": "Modifier 64",
      "op": "BUFFOPERATION_ADD",
      "values": [10.0, 20.0],
      "show_percentage": false
    }]
  },
  "modules": {
    "59": [{
      "source_id": "59",
      "source_name": "loca:module-59",
      "modifier_code": "135",
      "modifier_label": "Modifier 135",
      "op": "BUFFOPERATION_ADD",
      "values": [90.0, 110.0],
      "show_percentage": false
    }]
  },
  "forbidden_tech": {},
  "buffs_by_id": {}
}"#;
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test buff_summary_tests
```

Expected: FAIL because `buff_summary` is not defined.

- [ ] **Step 3: Implement summary types and builder**

Create `src/core/buff_summary.rs`:

```rust
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::raw_snapshot::RawSnapshot;
use crate::core::static_catalog::{CatalogEffect, StaticCatalog};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SourceCategory {
    Building,
    Research,
    GlobalBuff,
    ForbiddenTech,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSourceRow {
    pub category: SourceCategory,
    pub source_id: String,
    pub source_name: String,
    pub level: Option<i64>,
    pub effect_value: Option<f64>,
    pub unresolved_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSummaryGroup {
    pub modifier_code: String,
    pub modifier_label: String,
    pub known_total: f64,
    pub source_count: usize,
    pub unresolved_count: usize,
    pub sources: Vec<BuffSourceRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuffSummary {
    pub groups: Vec<BuffSummaryGroup>,
    pub unresolved_sources: usize,
}

pub fn build_buff_summary(snapshot: &RawSnapshot, catalog: &StaticCatalog) -> BuffSummary {
    let mut groups: BTreeMap<String, BuffSummaryGroup> = BTreeMap::new();

    collect_rows(&mut groups, SourceCategory::Building, snapshot.rows("module"), |id| {
        catalog.module_effects(id)
    });
    collect_rows(&mut groups, SourceCategory::Research, snapshot.rows("research"), |id| {
        catalog.research_effects(id)
    });
    collect_rows(&mut groups, SourceCategory::GlobalBuff, snapshot.rows("buff"), |id| {
        catalog.buff_effects(id)
    });
    collect_rows(&mut groups, SourceCategory::ForbiddenTech, snapshot.rows("ft"), |id| {
        catalog.forbidden_tech_effects(id)
    });

    let unresolved_sources = groups.values().map(|group| group.unresolved_count).sum();

    BuffSummary {
        groups: groups.into_values().collect(),
        unresolved_sources,
    }
}

fn collect_rows<F>(groups: &mut BTreeMap<String, BuffSummaryGroup>, category: SourceCategory, rows: Vec<&Value>, lookup: F)
where
    F: Fn(&str) -> Vec<CatalogEffect>,
{
    for row in rows {
        let source_id = source_id_for(category, row).unwrap_or_else(|| "unknown".to_string());
        let level = row.get("level").and_then(Value::as_i64);
        let effects = lookup(&source_id);

        if effects.is_empty() {
            let key = "unresolved".to_string();
            let group = groups.entry(key.clone()).or_insert_with(|| BuffSummaryGroup {
                modifier_code: key,
                modifier_label: "Unresolved".to_string(),
                known_total: 0.0,
                source_count: 0,
                unresolved_count: 0,
                sources: Vec::new(),
            });
            group.source_count += 1;
            group.unresolved_count += 1;
            group.sources.push(BuffSourceRow {
                category,
                source_id,
                source_name: "Unresolved source".to_string(),
                level,
                effect_value: None,
                unresolved_reason: Some("catalog miss".to_string()),
            });
            continue;
        }

        for effect in effects {
            let value = level.and_then(|level| value_at_level(&effect.values, level));
            let group = groups
                .entry(effect.modifier_code.clone())
                .or_insert_with(|| BuffSummaryGroup {
                    modifier_code: effect.modifier_code.clone(),
                    modifier_label: effect.modifier_label.clone(),
                    known_total: 0.0,
                    source_count: 0,
                    unresolved_count: 0,
                    sources: Vec::new(),
                });
            group.source_count += 1;
            if let Some(value) = value {
                group.known_total += value;
            } else {
                group.unresolved_count += 1;
            }
            group.sources.push(BuffSourceRow {
                category,
                source_id: source_id.clone(),
                source_name: effect.source_name,
                level,
                effect_value: value,
                unresolved_reason: value.is_none().then(|| "level outside ranked values".to_string()),
            });
        }
    }
}

fn source_id_for(category: SourceCategory, row: &Value) -> Option<String> {
    let field = match category {
        SourceCategory::Building => "bid",
        SourceCategory::Research => "rid",
        SourceCategory::GlobalBuff => "bid",
        SourceCategory::ForbiddenTech => "fid",
        SourceCategory::Unknown => return None,
    };
    row.get(field).and_then(value_to_string)
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn value_at_level(values: &[f64], level: i64) -> Option<f64> {
    let index = usize::try_from(level.checked_sub(1)?).ok()?;
    values.get(index).copied()
}
```

- [ ] **Step 4: Verify summary tests pass**

Run:

```bash
cargo test --test buff_summary_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/core/buff_summary.rs tests/buff_summary_tests.rs
git commit -m "feat: summarize synced buffs"
```

## Task 7: Shared App State

**Files:**
- Create: `src/core/app_state.rs`

- [ ] **Step 1: Add app state wrapper**

Create `src/core/app_state.rs`:

```rust
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::core::buff_summary::{build_buff_summary, BuffSummary};
use crate::core::raw_snapshot::RawSnapshot;
use crate::core::snapshot_store::{load_snapshot, save_snapshot};
use crate::core::static_catalog::StaticCatalog;
use crate::core::sync_payload::ParsedBatch;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardModel {
    pub receiver_url: String,
    pub last_sync_unix_ms: Option<u128>,
    pub last_error: Option<String>,
    pub snapshot_path: String,
    pub catalog_label: String,
    pub counts: Vec<(String, usize)>,
    pub summary: BuffSummary,
}

#[derive(Debug)]
struct AppStateInner {
    snapshot: RawSnapshot,
    last_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AppHandle {
    inner: Arc<RwLock<AppStateInner>>,
    snapshot_path: PathBuf,
    catalog: StaticCatalog,
    receiver_url: String,
}

impl AppHandle {
    pub fn load(snapshot_path: PathBuf, catalog: StaticCatalog, receiver_url: String) -> Self {
        let (snapshot, last_error) = match load_snapshot(&snapshot_path) {
            Ok(snapshot) => (snapshot, None),
            Err(error) => (RawSnapshot::default(), Some(error.to_string())),
        };

        Self {
            inner: Arc::new(RwLock::new(AppStateInner { snapshot, last_error })),
            snapshot_path,
            catalog,
            receiver_url,
        }
    }

    pub fn apply_batch(&self, batch: &ParsedBatch, prime_sync: Option<bool>) {
        let mut guard = self.inner.write().expect("app state lock poisoned");
        guard.snapshot.apply_batch(batch, prime_sync);
        if let Err(error) = save_snapshot(&self.snapshot_path, &guard.snapshot) {
            guard.last_error = Some(error.to_string());
        } else {
            guard.last_error = None;
        }
    }

    pub fn dashboard(&self) -> DashboardModel {
        let guard = self.inner.read().expect("app state lock poisoned");
        let mut counts = guard
            .snapshot
            .by_type
            .iter()
            .map(|(row_type, rows)| (row_type.clone(), rows.len()))
            .collect::<Vec<_>>();
        counts.sort_by(|a, b| a.0.cmp(&b.0));

        DashboardModel {
            receiver_url: self.receiver_url.clone(),
            last_sync_unix_ms: guard.snapshot.last_sync_unix_ms,
            last_error: guard.last_error.clone(),
            snapshot_path: self.snapshot_path.display().to_string(),
            catalog_label: self.catalog.build_label.clone(),
            counts,
            summary: build_buff_summary(&guard.snapshot, &self.catalog),
        }
    }
}
```

- [ ] **Step 2: Verify app state compiles**

Run:

```bash
cargo check
```

Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add src/core/app_state.rs
git commit -m "feat: add shared sync app state"
```

## Task 8: Local Axum Receiver

**Files:**
- Create: `src/core/receiver.rs`
- Create: `tests/receiver_tests.rs`

- [ ] **Step 1: Write receiver tests**

Create `tests/receiver_tests.rs`:

```rust
use axum::body::Body;
use axum::http::{Request, StatusCode};
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::receiver::router;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use tower::ServiceExt;

#[tokio::test]
async fn accepts_sync_post_without_token() {
    let dir = tempfile::tempdir().unwrap();
    let app = AppHandle::load(
        dir.path().join("latest-sync-snapshot.json"),
        StaticCatalog::from_json(EMPTY_CATALOG).unwrap(),
        "http://127.0.0.1:0/sync".to_string(),
    );
    let router = router(app.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/sync")
                .header("content-type", "application/json")
                .body(Body::from(r#"[{"type":"research","rid":42,"level":7}]"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(app.dashboard().counts, vec![("research".to_string(), 1)]);
}

#[tokio::test]
async fn rejects_bad_json_without_changing_state() {
    let dir = tempfile::tempdir().unwrap();
    let app = AppHandle::load(
        dir.path().join("latest-sync-snapshot.json"),
        StaticCatalog::from_json(EMPTY_CATALOG).unwrap(),
        "http://127.0.0.1:0/sync".to_string(),
    );
    let router = router(app.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/sync")
                .body(Body::from(r#"[{"type":"research"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(app.dashboard().counts.is_empty());
}

const EMPTY_CATALOG: &str = r#"{
  "build_label": "empty-test",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {}
}"#;
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
cargo test --test receiver_tests
```

Expected: FAIL because `receiver` is not defined.

- [ ] **Step 3: Implement receiver router and server spawn**

Create `src/core/receiver.rs`:

```rust
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::Router;
use tokio::net::TcpListener;

use crate::core::app_state::AppHandle;
use crate::core::sync_payload::parse_sync_body;

pub fn router(app: AppHandle) -> Router {
    Router::new().route("/sync", post(sync_post)).with_state(app)
}

pub fn spawn_receiver(app: AppHandle, bind_addr: String) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("stfc-sync-receiver")
            .build()
            .expect("receiver tokio runtime");

        runtime.block_on(async move {
            let listener = TcpListener::bind(&bind_addr)
                .await
                .expect("bind local sync receiver");
            axum::serve(listener, router(app))
                .await
                .expect("run local sync receiver");
        });
    });
}

async fn sync_post(
    State(app): State<AppHandle>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<&'static str, (StatusCode, String)> {
    let parsed = parse_sync_body(&body).map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))?;
    let prime_sync = headers
        .get("X-PRIME-SYNC")
        .and_then(|value| value.to_str().ok())
        .map(|value| value == "2");
    app.apply_batch(&parsed, prime_sync);
    Ok("ok")
}
```

- [ ] **Step 4: Verify receiver tests pass**

Run:

```bash
cargo test --test receiver_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/core/receiver.rs tests/receiver_tests.rs
git commit -m "feat: receive local sync posts"
```

## Task 9: Dashboard UI

**Files:**
- Modify: `src/main.rs`
- Modify: `src/views/mod.rs`
- Create: `src/views/dashboard.rs`
- Create: `assets/styling/dashboard.css`

- [ ] **Step 1: Replace starter routes with dashboard route**

Modify `src/main.rs` so `Route` has a single dashboard route:

```rust
use dioxus::prelude::*;
use std::path::PathBuf;
use std::sync::OnceLock;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::receiver::spawn_receiver;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use views::Dashboard;

mod views;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

#[derive(Debug, Clone, Routable, PartialEq)]
enum Route {
    #[route("/")]
    Dashboard {},
}

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/styling/main.css");
const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");

fn main() {
    let bind_addr = "127.0.0.1:38571".to_string();
    let receiver_url = format!("http://{bind_addr}/sync");
    let snapshot_path = default_snapshot_path();
    let catalog = StaticCatalog::embedded().expect("embedded static catalog");
    let app_handle = AppHandle::load(snapshot_path, catalog, receiver_url);
    spawn_receiver(app_handle.clone(), bind_addr);
    APP_HANDLE.set(app_handle).expect("set app handle once");

    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    use_context_provider(|| APP_HANDLE.get().expect("app handle initialized").clone());

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }
        Router::<Route> {}
    }
}

fn default_snapshot_path() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("data")
        .join("latest-sync-snapshot.json")
}
```

- [ ] **Step 2: Export dashboard view**

Replace `src/views/mod.rs` exports with:

```rust
mod dashboard;
pub use dashboard::Dashboard;
```

- [ ] **Step 3: Create dashboard component**

Create `src/views/dashboard.rs`:

```rust
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::{AppHandle, DashboardModel};

#[component]
pub fn Dashboard() -> Element {
    let app = use_context::<AppHandle>();
    let mut model = use_signal(|| app.dashboard());

    rsx! {
        main { class: "dashboard",
            section { class: "status-bar",
                StatusTile { label: "Receiver".to_string(), value: model().receiver_url }
                StatusTile { label: "Snapshot".to_string(), value: model().snapshot_path }
                StatusTile { label: "Static Catalog".to_string(), value: model().catalog_label }
                button {
                    class: "refresh-button",
                    onclick: move |_| model.set(app.dashboard()),
                    "Refresh"
                }
            }

            if let Some(error) = model().last_error {
                div { class: "error-banner", "{error}" }
            }

            section { class: "content-grid",
                div { class: "panel",
                    h2 { "Sync State" }
                    p { class: "muted", "Last sync: {format_last_sync(&model())}" }
                    table { class: "counts-table",
                        thead {
                            tr {
                                th { "Type" }
                                th { "Rows" }
                            }
                        }
                        tbody {
                            for (row_type, count) in model().counts {
                                tr {
                                    td { "{row_type}" }
                                    td { "{count}" }
                                }
                            }
                        }
                    }
                }

                div { class: "panel summary-panel",
                    h2 { "Buff Summary" }
                    table { class: "summary-table",
                        thead {
                            tr {
                                th { "Modifier" }
                                th { "Known Total" }
                                th { "Sources" }
                                th { "Unresolved" }
                            }
                        }
                        tbody {
                            for group in model().summary.groups {
                                tr { class: "group-row",
                                    td { "{group.modifier_label} ({group.modifier_code})" }
                                    td { "{group.known_total}" }
                                    td { "{group.source_count}" }
                                    td { "{group.unresolved_count}" }
                                }
                                tr {
                                    td { colspan: "4",
                                        div { class: "source-list",
                                            for source in group.sources {
                                                div { class: "source-row",
                                                    span { class: "source-category", "{source.category:?}" }
                                                    span { class: "source-name", "{source.source_name}" }
                                                    span { class: "source-level", "{format_level(source.level)}" }
                                                    span { class: "source-value", "{format_effect(source.effect_value, source.unresolved_reason)}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn StatusTile(label: String, value: String) -> Element {
    rsx! {
        div { class: "status-tile",
            span { class: "status-label", "{label}" }
            span { class: "status-value", "{value}" }
        }
    }
}

fn format_last_sync(model: &DashboardModel) -> String {
    model
        .last_sync_unix_ms
        .map(|millis| millis.to_string())
        .unwrap_or_else(|| "never".to_string())
}

fn format_level(level: Option<i64>) -> String {
    level.map(|level| format!("level {level}")).unwrap_or_else(|| "no level".to_string())
}

fn format_effect(value: Option<f64>, reason: Option<String>) -> String {
    match (value, reason) {
        (Some(value), _) => value.to_string(),
        (None, Some(reason)) => reason,
        (None, None) => "unresolved".to_string(),
    }
}
```

- [ ] **Step 4: Create dashboard CSS**

Create `assets/styling/dashboard.css`:

```css
.dashboard {
  min-height: 100vh;
  background: #f7f7f4;
  color: #1f2328;
  font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
}

.status-bar {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr)) auto;
  gap: 12px;
  padding: 16px;
  border-bottom: 1px solid #d8d8d0;
  background: #ffffff;
}

.status-tile {
  min-width: 0;
  display: grid;
  gap: 4px;
}

.status-label {
  font-size: 12px;
  color: #687076;
}

.status-value {
  overflow-wrap: anywhere;
  font-size: 13px;
  font-weight: 600;
}

.refresh-button {
  align-self: center;
  border: 1px solid #2f6f73;
  background: #2f6f73;
  color: #ffffff;
  border-radius: 6px;
  padding: 8px 12px;
  font-weight: 700;
}

.error-banner {
  margin: 16px;
  padding: 10px 12px;
  border: 1px solid #ba3a3a;
  border-radius: 6px;
  background: #fff0f0;
  color: #842020;
}

.content-grid {
  display: grid;
  grid-template-columns: minmax(260px, 360px) minmax(0, 1fr);
  gap: 16px;
  padding: 16px;
}

.panel {
  background: #ffffff;
  border: 1px solid #d8d8d0;
  border-radius: 8px;
  padding: 14px;
}

.panel h2 {
  margin: 0 0 12px;
  font-size: 16px;
}

.muted {
  color: #687076;
  font-size: 13px;
}

.counts-table,
.summary-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}

.counts-table th,
.counts-table td,
.summary-table th,
.summary-table td {
  border-bottom: 1px solid #ecece7;
  padding: 8px;
  text-align: left;
  vertical-align: top;
}

.source-list {
  display: grid;
  gap: 6px;
  padding: 4px 0 8px;
}

.source-row {
  display: grid;
  grid-template-columns: 120px minmax(0, 1fr) 90px 120px;
  gap: 8px;
  color: #3f464c;
}

.source-name,
.source-value {
  overflow-wrap: anywhere;
}

@media (max-width: 840px) {
  .status-bar,
  .content-grid,
  .source-row {
    grid-template-columns: 1fr;
  }
}
```

- [ ] **Step 5: Remove unused starter modules**

After the dashboard compiles, remove `src/views/blog.rs`, `src/views/home.rs`, `src/views/navbar.rs`, `src/components/echo.rs`, and `src/components/hero.rs` only if no route imports them. Keep `src/components/mod.rs` as an empty module or delete it with the `mod components;` line from `src/main.rs`.

- [ ] **Step 6: Verify desktop check**

Run:

```bash
cargo check
```

Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/main.rs src/views/mod.rs src/views/dashboard.rs assets/styling/dashboard.css src/components src/views
git commit -m "feat: show sync buff dashboard"
```

## Task 10: Documentation And Smoke Verification

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document local sync target**

Add this section to `README.md`:

```markdown
## Local STFC Mod Sync

The desktop app starts a local sync receiver at:

```text
http://127.0.0.1:38571/sync
```

Configure `stfc-mod` with a sync target URL pointing at that endpoint. The receiver accepts the existing `stfc-mod` JSON array payloads as-is and does not require `stfc-sync-token`.

The app stores one latest raw snapshot at:

```text
data/latest-sync-snapshot.json
```

The snapshot is not a history. Each accepted sync row replaces the previous row for the same entity key, grouped by sync type.
```

- [ ] **Step 2: Run the full Rust test set**

Run:

```bash
cargo test
```

Expected: PASS.

- [ ] **Step 3: Run formatting and lint checks**

Run:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Expected: PASS. If clippy flags generated catalog code for complexity, simplify the flagged function in `src/bin/build_static_catalog.rs` instead of suppressing the lint.

- [ ] **Step 4: Run Dioxus desktop smoke check**

Run:

```bash
dx serve --platform desktop
```

Expected: the desktop window opens and shows receiver URL, snapshot path, static catalog label, sync counts, and buff summary table. Stop the server with `Ctrl-C` after confirming the UI renders.

- [ ] **Step 5: POST a manual sync payload**

While the app is running, send:

```bash
curl -i \
  -H 'Content-Type: application/json' \
  --data '[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":2}]' \
  http://127.0.0.1:38571/sync
```

Expected: HTTP `200 OK`. Click `Refresh` in the dashboard and confirm `research` and `module` counts appear. If the embedded catalog contains those IDs, the buff summary shows resolved modifier rows; otherwise it shows unresolved rows.

- [ ] **Step 6: Commit**

```bash
git add README.md
git commit -m "docs: document local sync receiver"
```

## Final Verification

Run:

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
git diff --check
```

Expected: all commands pass.

Run the desktop smoke check once:

```bash
dx serve --platform desktop
```

Expected: the dashboard renders, accepts a local POST without token, persists `data/latest-sync-snapshot.json`, and reloads that snapshot after app restart.
