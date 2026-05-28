#[test]
fn sync_dashboard_is_collapsible_above_horizontal_optimizer_panes() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dashboard = std::fs::read_to_string(manifest_dir.join("src/views/dashboard.rs"))
        .expect("read dashboard view");
    let css = std::fs::read_to_string(manifest_dir.join("assets/styling/dashboard.css"))
        .expect("read dashboard styles");
    let input = std::fs::read_to_string(manifest_dir.join("src/components/input/component.rs"))
        .expect("read input component");

    let sync_position = dashboard
        .find("SyncDashboardPanel {")
        .expect("sync dashboard panel is rendered");
    let optimizer_position = dashboard
        .find("OptimizerPanel {")
        .expect("optimizer panel is rendered");

    assert!(sync_position < optimizer_position);
    assert!(dashboard.contains("Collapsible { class: \"sync-dashboard-panel\""));
    assert!(dashboard.contains("CollapsibleTrigger { class: \"sync-dashboard-summary\""));
    assert!(dashboard.contains("CollapsibleContent { class: \"sync-dashboard-content\""));
    assert!(dashboard.contains("Button {"));
    assert!(dashboard.contains("Input {"));
    assert!(
        dashboard.contains("use stfc_crew_optimizer_rust::i18n::{Language, TextKey, Translator};")
    );
    assert!(dashboard.contains("let translator = Translator::new(language());"));
    assert!(dashboard.contains("LanguageSelector { language }"));
    assert!(dashboard.contains("class: \"language-select\""));
    assert!(dashboard.contains(
        "use crate::components::select::{Select, SelectGroup, SelectGroupLabel, SelectOption};"
    ));
    assert!(dashboard.contains("TargetLevelSelector {"));
    assert!(dashboard.contains("class: \"target-level-control\""));
    assert!(dashboard.contains("class: \"target-level-select\""));
    assert!(dashboard.contains("class: \"target-search\""));
    assert!(dashboard.contains("ToggleGroup {"));
    assert!(dashboard.contains("Card { class: \"metadata-tile\""));
    assert!(dashboard.contains("Card { class: \"stat-tile\""));
    assert!(dashboard.contains("Card { class: \"result-card\""));
    assert!(dashboard.contains("const CREW_ASSET_DIR: Asset = asset!(\"/assets/crew\");"));
    assert!(dashboard.contains("const HOSTILE_ASSET_DIR: Asset = asset!(\"/assets/hostile\");"));
    assert!(dashboard.contains("const SHIP_ASSET_DIR: Asset = asset!(\"/assets/ship\");"));
    assert!(dashboard.contains("class: \"target-portrait\""));
    assert!(dashboard.contains("class: \"officer-portrait\""));
    assert!(dashboard.contains("src: \"{path}\""));
    assert!(!dashboard.contains("code { \"{target.id}\" }"));
    assert!(!dashboard.contains("details { class: \"sync-dashboard-panel\""));
    assert!(!dashboard.contains("summary { class: \"sync-dashboard-summary\""));
    assert!(!dashboard.contains("input {\n                    class: \"target-search\""));
    assert!(!dashboard.contains("button {\n                    class: \"refresh-button\""));
    assert!(css.contains(".optimizer-layout"));
    assert!(css.contains("grid-template-columns: minmax(320px, 380px) minmax(640px, 1fr);"));
    assert!(css.contains(".header-actions"));
    assert!(css.contains(".language-control"));
    assert!(css.contains(".dashboard-shell .language-select"));
    assert!(css.contains(".dashboard-shell .target-search"));
    assert!(css.contains(".target-level-control"));
    assert!(css.contains(".dashboard-shell .target-level-select"));
    assert!(css.contains("caret-color: #18202a;"));
    assert!(css.contains(".dashboard-shell .target-row[data-size=\"default\"]"));
    assert!(css.contains("height: auto;"));
    assert!(css.contains("white-space: normal;"));
    assert!(css.contains(".target-portrait"));
    assert!(css.contains(".crew-portrait-row"));
    assert!(css.contains(".officer-portrait"));
    assert!(css.contains(".dashboard-shell .metadata-tile,\n.dashboard-shell .stat-tile {"));
    assert!(css.contains("display: block;"));
    assert!(css.contains(".result-main {\n    min-width: 0;"));
    assert!(css.contains("justify-items: start;"));
    assert!(css.contains(".objective-tab[data-state=\"on\"]"));
    assert!(!css.contains(".objective-tab.selected"));
    assert!(!css.contains(".optimizer-layout {\n        grid-template-columns: 1fr;"));
    assert!(input.contains("merge_attributes"));
    assert!(input.contains("..merged"));
}

#[test]
fn app_imports_upstream_component_module_and_theme() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs = std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("read main");

    assert!(main_rs.contains("mod components;"));
    assert!(main_rs.contains("use stfc_crew_optimizer_rust::i18n::Language;"));
    assert!(main_rs.contains("let language = use_signal(|| Language::English);"));
    assert!(main_rs.contains("use_context_provider(move || language);"));
    assert!(main_rs.contains("const DX_COMPONENTS_THEME: Asset"));
    assert!(main_rs.contains("href: DX_COMPONENTS_THEME"));
}
