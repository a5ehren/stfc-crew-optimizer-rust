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
    let cargo_config =
        std::fs::read_to_string(manifest_dir.join(".cargo/config.toml")).expect("read cargo config");
    let dioxus_toml =
        std::fs::read_to_string(manifest_dir.join("Dioxus.toml")).expect("read Dioxus config");
    let universal_build_script = std::fs::read_to_string(
        manifest_dir.join("scripts/build-macos-universal.sh"),
    )
    .expect("read macOS universal build script");
    let universal_app_script = std::fs::read_to_string(
        manifest_dir.join("scripts/package-macos-universal-app.sh"),
    )
    .expect("read macOS universal app packaging script");
    let ci_workflow =
        std::fs::read_to_string(manifest_dir.join(".github/workflows/ci.yml")).expect("read CI workflow");
    let release_workflow = std::fs::read_to_string(
        manifest_dir.join(".github/workflows/release.yml"),
    )
    .expect("read release workflow");
    let dependabot_config = std::fs::read_to_string(
        manifest_dir.join(".github/dependabot.yml"),
    )
    .expect("read dependabot config");

    assert!(manifest_dir.join("assets/app-icon.png").exists());
    assert!(manifest_dir.join("assets/favicon.ico").exists());
    assert!(
        main_rs.contains("const APP_ICON_PNG: &[u8] = include_bytes!(\"../assets/app-icon.png\");")
    );
    assert!(main_rs.contains("fn app_window_icon() -> Icon"));
    assert!(main_rs.contains(".with_icon(app_window_icon())"));
    assert!(main_rs.contains("document::Link { rel: \"icon\", href: FAVICON }"));
    assert!(dioxus_toml.contains("[bundle]"));
    assert!(dioxus_toml.contains("[bundle.macos]"));
    assert!(dioxus_toml.contains("minimum_system_version = \"13.5\""));
    assert!(dioxus_toml.contains("identifier = \"com.ebendler.stfc-crew-optimizer\""));
    assert!(dioxus_toml.contains("icon = [\"assets/app-icon.png\", \"assets/favicon.ico\"]"));
    assert!(cargo_config.contains("MACOSX_DEPLOYMENT_TARGET = \"13.5\""));
    assert!(universal_build_script.contains("aarch64-apple-darwin"));
    assert!(universal_build_script.contains("x86_64-apple-darwin"));
    assert!(universal_build_script.contains("lipo -create"));
    assert!(universal_app_script.contains("build-macos-universal.sh"));
    assert!(universal_app_script.contains("dx bundle --platform mac --release"));
    assert!(release_workflow.contains("release:\n    types:\n      - published"));
    assert!(release_workflow.contains("permissions: {}"));
    assert!(release_workflow.contains("permissions:\n      contents: write"));
    assert!(release_workflow.contains("x86_64-pc-windows-msvc"));
    assert!(release_workflow.contains("aarch64-pc-windows-msvc"));
    assert!(release_workflow.contains("dx bundle --platform windows --target \"${{ matrix.target }}\" --package-types msi --release"));
    assert!(release_workflow.contains("./scripts/package-macos-universal-app.sh"));
    assert!(release_workflow.contains("gh release upload \"${{ github.event.release.tag_name }}\""));
    assert!(ci_workflow.contains("permissions:\n  contents: read"));
    assert!(ci_workflow.contains("actions/checkout@df4cb1c069e1874edd31b4311f1884172cec0e10"));
    assert!(ci_workflow.contains("dtolnay/rust-toolchain@3c5f7ea28cd621ae0bf5283f0e981fb97b8a7af9"));
    assert!(ci_workflow.contains("swatinem/rust-cache@bc2d2e71bd35c5549942babaa51a89c586b981d1"));
    assert!(release_workflow.contains("actions/checkout@df4cb1c069e1874edd31b4311f1884172cec0e10"));
    assert!(release_workflow.contains("dtolnay/rust-toolchain@3c5f7ea28cd621ae0bf5283f0e981fb97b8a7af9"));
    assert!(release_workflow.contains("swatinem/rust-cache@bc2d2e71bd35c5549942babaa51a89c586b981d1"));
    assert!(ci_workflow.contains("cargo fmt --all --check"));
    assert!(ci_workflow.contains("cargo clippy --all-targets --all-features -- -D warnings"));
    assert!(ci_workflow.contains("cargo check --all-targets --all-features --locked"));
    assert!(dependabot_config.contains("package-ecosystem: \"cargo\""));
    assert!(dependabot_config.contains("package-ecosystem: \"github-actions\""));
    assert!(dependabot_config.contains("interval: \"weekly\""));
}
