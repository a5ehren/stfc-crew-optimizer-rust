use stfc_crew_optimizer_rust::core::sync_config::load_sync_receiver_config;

#[test]
fn loads_shared_sync_token_from_config_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync-receiver-config.json");
    std::fs::write(&path, r#"{"sync_token":"shared-token"}"#).unwrap();

    let config = load_sync_receiver_config(&path).expect("config loads");

    assert_eq!(config.sync_token, "shared-token");
}

#[test]
fn rejects_empty_sync_token_in_config_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync-receiver-config.json");
    std::fs::write(&path, r#"{"sync_token":"  "}"#).unwrap();

    let error = load_sync_receiver_config(&path).expect_err("empty token is invalid");

    assert!(error.to_string().contains("sync token must not be empty"));
}
