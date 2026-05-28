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
