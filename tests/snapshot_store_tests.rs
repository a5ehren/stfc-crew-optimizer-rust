use serde_json::json;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::snapshot_store::{
    load_snapshot, save_snapshot, SnapshotStoreError,
};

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
        .insert(
            "42".to_string(),
            json!({"type":"research","rid":42,"level":7}),
        );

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

#[cfg(unix)]
#[test]
fn unreadable_snapshot_path_returns_read_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    std::os::unix::fs::symlink(&path, &path).unwrap();

    let err = load_snapshot(&path).expect_err("read errors are not treated as missing files");

    assert!(matches!(err, SnapshotStoreError::Read { .. }));
}
