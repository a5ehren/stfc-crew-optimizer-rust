use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use serde_json::json;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::receiver::{router, spawn_receiver, SyncToken};
use stfc_crew_optimizer_rust::core::snapshot_store::{load_snapshot, save_snapshot};
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use tower::ServiceExt;

const TEST_SYNC_TOKEN: &str = "shared-test-token";

#[tokio::test]
async fn accepts_sync_post_with_configured_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());
    let response = post_sync(
        app.clone(),
        br#"[{"type":"research","rid":42,"level":1}]"#,
        None,
        Some(TEST_SYNC_TOKEN),
    )
    .await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response_text(response).await, "ok\n");
    let dashboard = app.dashboard();
    assert_eq!(dashboard.counts, vec![("research".to_string(), 1)]);
    assert!(dashboard.last_error.is_none());
}

#[tokio::test]
async fn rejects_sync_post_without_configured_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());
    let response = post_sync(
        app.clone(),
        br#"[{"type":"research","rid":42,"level":1}]"#,
        None,
        None,
    )
    .await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(app.dashboard().counts.is_empty());
}

#[tokio::test]
async fn rejects_sync_post_with_wrong_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());
    let response = post_sync(
        app.clone(),
        br#"[{"type":"research","rid":42,"level":1}]"#,
        None,
        Some("wrong-token"),
    )
    .await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(app.dashboard().counts.is_empty());
}

#[tokio::test]
async fn rejects_bad_json_without_changing_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_research_snapshot(&path, 42, 1);
    let app = AppHandle::load(path, empty_catalog(), "http://127.0.0.1:0".to_string());
    let response = post_sync(app.clone(), br#"not json"#, None, Some(TEST_SYNC_TOKEN)).await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(app.dashboard().counts, vec![("research".to_string(), 1)]);
}

#[tokio::test]
async fn records_prime_sync_header() {
    let true_dir = tempfile::tempdir().unwrap();
    let true_path = true_dir.path().join("latest-sync-snapshot.json");
    let true_app = AppHandle::load(
        true_path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    let true_response = post_sync(
        true_app,
        br#"[{"type":"research","rid":42,"level":1}]"#,
        Some("2"),
        Some(TEST_SYNC_TOKEN),
    )
    .await;

    assert_eq!(true_response.status(), StatusCode::OK);
    assert!(load_snapshot(&true_path).unwrap().last_prime_sync);

    let false_dir = tempfile::tempdir().unwrap();
    let false_path = false_dir.path().join("latest-sync-snapshot.json");
    let mut initial = RawSnapshot {
        version: 1,
        last_prime_sync: true,
        ..RawSnapshot::default()
    };
    initial
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            "42".to_string(),
            json!({"type":"research","rid":42,"level":1}),
        );
    save_snapshot(&false_path, &initial).unwrap();
    let false_app = AppHandle::load(
        false_path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    let false_response = post_sync(
        false_app,
        br#"[{"type":"research","rid":43,"level":1}]"#,
        Some("1"),
        Some(TEST_SYNC_TOKEN),
    )
    .await;

    assert_eq!(false_response.status(), StatusCode::OK);
    assert!(!load_snapshot(&false_path).unwrap().last_prime_sync);
}

#[cfg(unix)]
#[tokio::test]
async fn persistence_failure_returns_500_and_leaves_counts_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    save_research_snapshot(&path, 42, 1);
    let app = AppHandle::load(
        path.clone(),
        empty_catalog(),
        "http://127.0.0.1:0".to_string(),
    );
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();

    let response = post_sync(
        app.clone(),
        br#"[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":1}]"#,
        None,
        Some(TEST_SYNC_TOKEN),
    )
    .await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let dashboard = app.dashboard();
    assert_eq!(dashboard.counts, vec![("research".to_string(), 1)]);
    assert!(dashboard.last_error.is_some());
}

#[test]
fn spawn_receiver_returns_bind_errors_without_spawning() {
    let occupied = TcpListener::bind("127.0.0.1:0").unwrap();
    let bind_addr = occupied.local_addr().unwrap().to_string();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest-sync-snapshot.json");
    let app = AppHandle::load(path, empty_catalog(), format!("http://{bind_addr}"));

    let error = spawn_receiver(app, bind_addr, sync_token())
        .expect_err("occupied port should fail to bind");

    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
}

async fn post_sync(
    app: AppHandle,
    body: &'static [u8],
    prime_sync: Option<&str>,
    token_header: Option<&str>,
) -> axum::response::Response {
    let mut builder = Request::builder().method("POST").uri("/sync");
    if let Some(prime_sync) = prime_sync {
        builder = builder.header("X-PRIME-SYNC", prime_sync);
    }
    if let Some(token_header) = token_header {
        builder = builder.header("stfc-sync-token", token_header);
    }

    router(app, sync_token())
        .oneshot(builder.body(Body::from(body)).unwrap())
        .await
        .unwrap()
}

async fn response_text(response: axum::response::Response) -> String {
    let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn save_research_snapshot(path: &Path, rid: u64, level: u64) {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            rid.to_string(),
            json!({"type":"research","rid":rid,"level":level}),
        );
    save_snapshot(path, &snapshot).unwrap();
}

fn empty_catalog() -> StaticCatalog {
    StaticCatalog {
        build_label: "test".to_string(),
        game_data_version: String::new(),
        research: BTreeMap::new(),
        modules: BTreeMap::new(),
        forbidden_tech: BTreeMap::new(),
        buffs_by_id: BTreeMap::new(),
        targets: Vec::new(),
        ships: Vec::new(),
        officers: Vec::new(),
        non_crew_officer_ids: Vec::new(),
        officer_core_stat_multipliers: BTreeMap::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    }
}

fn sync_token() -> SyncToken {
    SyncToken::new(TEST_SYNC_TOKEN).expect("test sync token is valid")
}
