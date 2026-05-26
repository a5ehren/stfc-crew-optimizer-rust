#![cfg(unix)]

use std::collections::BTreeMap;

use serde_json::json;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::snapshot_store::{save_snapshot, SnapshotStoreError};
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn failed_save_does_not_update_in_memory_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            "42".to_string(),
            json!({"type":"research","rid":42,"level":1}),
        );
    save_snapshot(&path, &snapshot).expect("initial save succeeds");

    let app = AppHandle::load(
        path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();

    let batch = parse_sync_body(
        br#"[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":1}]"#,
    )
    .unwrap();
    let error = app
        .apply_batch(&batch, None)
        .expect_err("save failure returns an error");

    assert!(matches!(error, SnapshotStoreError::Write { .. }));
    let dashboard = app.dashboard();
    assert_eq!(dashboard.counts, vec![("research".to_string(), 1)]);
    assert!(dashboard.last_error.is_some());
}

#[test]
fn runtime_error_is_visible_on_dashboard() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(
        path,
        empty_catalog(),
        "http://127.0.0.1:38571/sync".to_string(),
    );

    app.record_runtime_error("start local sync receiver: address already in use");

    assert_eq!(
        app.dashboard().last_error,
        Some("start local sync receiver: address already in use".to_string())
    );
}

fn empty_catalog() -> StaticCatalog {
    StaticCatalog {
        build_label: "test".to_string(),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
    }
}
