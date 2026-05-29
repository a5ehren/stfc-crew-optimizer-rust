#[test]
fn desktop_window_is_wide_enough_for_horizontal_optimizer_panes() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs =
        std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("read desktop entrypoint");

    assert!(main_rs.contains("const MIN_WINDOW_WIDTH: f64 = 1100.0;"));
    assert!(main_rs.contains("LaunchBuilder::desktop()"));
    assert!(main_rs
        .contains(".with_min_inner_size(LogicalSize::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT))"));
}

#[test]
fn app_icon_is_wired_for_runtime_and_bundles() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs =
        std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("read desktop entrypoint");
    let dioxus_toml =
        std::fs::read_to_string(manifest_dir.join("Dioxus.toml")).expect("read Dioxus config");

    assert!(manifest_dir.join("assets/app-icon.png").exists());
    assert!(manifest_dir.join("assets/favicon.ico").exists());
    assert!(
        main_rs.contains("const APP_ICON_PNG: &[u8] = include_bytes!(\"../assets/app-icon.png\");")
    );
    assert!(main_rs.contains("fn app_window_icon() -> Icon"));
    assert!(main_rs.contains(".with_icon(app_window_icon())"));
    assert!(main_rs.contains("document::Link { rel: \"icon\", href: FAVICON }"));
    assert!(dioxus_toml.contains("[bundle]"));
    assert!(dioxus_toml.contains("identifier = \"com.ebendler.stfc-crew-optimizer\""));
    assert!(dioxus_toml.contains("icon = [\"assets/app-icon.png\", \"assets/favicon.ico\"]"));
}
