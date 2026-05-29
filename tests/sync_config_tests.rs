use stfc_crew_optimizer_rust::core::sync_config::{
    load_or_create_sync_receiver_config, load_sync_receiver_config,
};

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

#[test]
fn missing_config_generates_shared_token_and_patch_settings_snippet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data").join("sync-receiver-config.json");
    let receiver_url = "http://127.0.0.1:38571/sync";

    let loaded = load_or_create_sync_receiver_config(&path, receiver_url)
        .expect("missing config generates a token");
    let setup = loaded
        .community_patch_setup
        .expect("startup setup notice is returned");

    assert_eq!(setup.url, receiver_url);
    assert_eq!(setup.token, loaded.config.sync_token);
    assert_generated_token_shape(&setup.token);
    assert_eq!(
        setup.snippet(),
        format!(
            "[sync.targets.crewoptimizer]\n\
             ### Token for crew-optimizer endpoint. this must match the token in the crew-optimizer config\n\
             token = '{}'\n\
             url = '{}'\n",
            setup.token, receiver_url
        )
    );

    let persisted = load_sync_receiver_config(&path).expect("generated config is persisted");
    assert_eq!(persisted.sync_token, setup.token);
}

#[test]
fn empty_config_token_generates_replacement_token_and_patch_settings_snippet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync-receiver-config.json");
    let receiver_url = "http://127.0.0.1:38571/sync";
    std::fs::write(&path, r#"{"sync_token":"  "}"#).unwrap();

    let loaded = load_or_create_sync_receiver_config(&path, receiver_url)
        .expect("empty config token is treated as unconfigured");
    let setup = loaded
        .community_patch_setup
        .expect("startup setup notice is returned");

    assert_generated_token_shape(&setup.token);
    assert_eq!(setup.url, receiver_url);

    let persisted = load_sync_receiver_config(&path).expect("replacement config is persisted");
    assert_eq!(persisted.sync_token, setup.token);
}

#[test]
fn existing_config_does_not_emit_patch_settings_notice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync-receiver-config.json");
    std::fs::write(&path, r#"{"sync_token":"shared-token"}"#).unwrap();

    let loaded = load_or_create_sync_receiver_config(&path, "http://127.0.0.1:38571/sync")
        .expect("existing config loads");

    assert_eq!(loaded.config.sync_token, "shared-token");
    assert!(loaded.community_patch_setup.is_none());
}

fn assert_generated_token_shape(token: &str) {
    let suffix = token
        .strip_prefix("crewopt_")
        .expect("token has crew optimizer prefix");
    assert_eq!(suffix.len(), 64);
    assert!(suffix
        .chars()
        .all(|character| character.is_ascii_hexdigit()));
}
