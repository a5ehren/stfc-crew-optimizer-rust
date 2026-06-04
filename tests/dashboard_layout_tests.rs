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
    assert!(
        dashboard.contains("use stfc_crew_optimizer_rust::core::sync_config::CommunityPatchSetup;")
    );
    assert!(dashboard.contains("let sync_setup = use_context::<CommunityPatchSetup>();"));
    assert!(
        dashboard.contains("SyncDashboardPanel { model: current.clone(), translator, sync_setup }")
    );
    assert!(dashboard.contains("fn SyncDashboardPanel("));
    assert!(dashboard.contains("sync_setup: CommunityPatchSetup"));
    assert!(dashboard.contains("SyncSettingsCopyPanel { setup: sync_setup, translator }"));
    assert!(dashboard.contains(
        "fn SyncSettingsCopyPanel(setup: CommunityPatchSetup, translator: Translator) -> Element"
    ));
    assert!(dashboard.contains("TextKey::CommunityModSettings"));
    assert!(dashboard.contains("TextKey::SyncSettingsCopyInstruction"));
    assert!(dashboard.contains("TextKey::CopySettings"));
    assert!(dashboard.contains("TextKey::Copied"));
    assert!(dashboard.contains("TextKey::About"));
    assert!(dashboard.contains("TextKey::StfcLocalization"));
    assert!(dashboard.contains("TextKey::AttributionLcarsDescription"));
    assert!(!dashboard.contains("\"Community Mod Settings\""));
    assert!(!dashboard.contains("\"Copy this target into community_patch_settings.toml.\""));
    assert!(!dashboard.contains("\"STFC localization\""));
    assert!(!dashboard.contains("\"LCARS Inspired Website Template by \""));
    assert!(dashboard.contains("clipboard_copy_script"));
    assert!(dashboard.contains("Button {"));
    assert!(dashboard.contains("Input {"));
    assert!(dashboard.contains(
        "use stfc_crew_optimizer_rust::i18n::{GameText, Language, TextKey, Translator};"
    ));
    assert!(dashboard.contains("let translator = Translator::new(language());"));
    assert!(dashboard.contains("let localization_resource = use_resource"));
    assert!(dashboard.contains("let _dashboard_refresh = use_resource"));
    assert!(dashboard.contains("let mut revision_receiver = refresh_app.subscribe_revision();"));
    assert!(dashboard.contains("revision_receiver.changed().await"));
    assert!(dashboard.contains("refresh_model.set(refresh_app.dashboard());"));
    assert!(dashboard.contains("reload_dashboard_from_disk(&app, &mut model)"));
    assert!(dashboard.contains("fn reload_dashboard_from_disk("));
    assert!(dashboard.contains("app.reload_snapshot_from_disk()"));
    assert!(dashboard.contains("StfcLocalizationClient::new"));
    assert!(dashboard.contains("GameText::new"));
    assert!(dashboard.contains("LanguageSelector { language }"));
    assert!(dashboard.contains("game_text.target_family_name"));
    assert!(dashboard.contains("game_text.target_name"));
    assert!(dashboard.contains("game_text.ship_name"));
    assert!(dashboard.contains("game_text.officer_name"));
    assert!(dashboard.contains("class: \"language-select\""));
    assert!(dashboard.contains("value: Some(selected_value.into())"));
    assert!(!dashboard.contains("default_value: Some(selected)"));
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
    assert!(dashboard.contains("exact crew search"));
    assert!(dashboard.contains("const LCARS_LOWER_DECKS_CSS: Asset"));
    assert!(dashboard.contains("href: LCARS_LOWER_DECKS_CSS"));
    assert!(dashboard.contains("class: \"dashboard-shell lcars-screen\""));
    assert!(dashboard.contains("LcarsDataCascade {}"));
    assert!(dashboard.contains("class: \"lcars-left-frame\""));
    assert!(dashboard.contains("Link {"));
    assert!(dashboard.contains("to: Route::About {}"));
    assert!(dashboard.contains("href: \"https://www.thelcars.com\""));
    assert!(!dashboard.contains("code { \"{target.id}\" }"));
    assert!(!dashboard.contains("details { class: \"sync-dashboard-panel\""));
    assert!(!dashboard.contains("summary { class: \"sync-dashboard-summary\""));
    assert!(!dashboard.contains("input {\n                    class: \"target-search\""));
    assert!(!dashboard.contains("button {\n                    class: \"refresh-button\""));
    assert!(css.contains(".optimizer-layout"));
    assert!(css.contains(".sync-settings-heading"));
    assert!(css.contains(".sync-settings-copy-button"));
    assert!(css.contains(".sync-settings-snippet"));
    assert!(css.contains("grid-template-columns: minmax(320px, 380px) minmax(640px, 1fr);"));
    assert!(css.contains(".header-actions"));
    assert!(css.contains(".language-control"));
    assert!(css.contains("min-width: 184px;"));
    assert!(css.contains(".dashboard-shell .language-select"));
    assert!(css.contains(".dashboard-shell .target-search"));
    assert!(css.contains(".target-level-control"));
    assert!(css.contains(".dashboard-shell .target-level-select"));
    assert!(css.contains("min-width: max-content;"));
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
fn lower_decks_theme_assets_are_scoped_to_dashboard() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let lcars_css =
        std::fs::read_to_string(manifest_dir.join("assets/styling/lcars-lower-decks.css"))
            .expect("read LCARS lower decks styles");

    assert!(manifest_dir
        .join("assets/fonts/Antonio-Regular.woff2")
        .exists());
    assert!(manifest_dir
        .join("assets/fonts/Antonio-Bold.woff2")
        .exists());
    assert!(lcars_css.contains("@font-face"));
    assert!(lcars_css.contains("../fonts/Antonio-Regular.woff2"));
    assert!(lcars_css.contains("--lcars-october-sunset: #f40;"));
    assert!(lcars_css.contains(".lcars-screen"));
    assert!(lcars_css.contains(".lcars-left-frame"));
    assert!(lcars_css.contains(".lcars-data-cascade"));
    assert!(!lcars_css.contains("\nbody {"));
    assert!(!lcars_css.contains("\nbutton {"));
    assert!(!lcars_css.contains("\nnav {"));
}

#[test]
fn dashboard_requires_affirmative_target_selection_after_search_input() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dashboard = std::fs::read_to_string(manifest_dir.join("src/views/dashboard.rs"))
        .expect("read dashboard view");

    assert!(dashboard.contains("on_query: move |value: String| {"));
    assert!(dashboard.contains("target_query.set(value);"));
    assert!(dashboard.contains("selected_family_id_signal.set(None);"));
    assert!(dashboard.contains("selected_target_id_signal.set(None);"));
    assert!(
        !dashboard.contains(".or_else(|| target_families.first().map(|family| family.id.clone()))")
    );
}

#[test]
fn dashboard_renders_target_filter_controls_and_clears_selection_on_filter_changes() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dashboard = std::fs::read_to_string(manifest_dir.join("src/views/dashboard.rs"))
        .expect("read dashboard view");
    let app_state = std::fs::read_to_string(manifest_dir.join("src/core/app_state.rs"))
        .expect("read app state");
    let css = std::fs::read_to_string(manifest_dir.join("assets/styling/dashboard.css"))
        .expect("read dashboard styles");

    assert!(
        dashboard.contains("let mut selected_faction_filter = use_signal(|| \"all\".to_string());")
    );
    assert!(
        dashboard.contains("let mut selected_type_filter = use_signal(|| \"all\".to_string());")
    );
    assert!(dashboard.contains("let target_filter_options = app.target_filter_options();"));
    assert!(dashboard.contains("app.search_target_families_filtered("));
    assert!(dashboard.contains("class: \"target-filter-row\""));
    assert!(dashboard.contains("class: \"target-faction-select\""));
    assert!(dashboard.contains("class: \"target-type-select\""));
    assert!(dashboard.contains("on_faction_filter: move |filter_id: String| {"));
    assert!(dashboard.contains("selected_faction_filter.set(filter_id);"));
    assert!(dashboard.contains("on_type_filter: move |filter_id: String| {"));
    assert!(dashboard.contains("selected_type_filter.set(filter_id);"));
    assert!(app_state.contains("pub fn target_filter_options(&self)"));
    assert!(app_state.contains("pub fn search_target_families_filtered("));
    assert!(css.contains(".target-filter-row"));
    assert!(css.contains(".dashboard-shell .target-faction-select"));
    assert!(css.contains(".dashboard-shell .target-type-select"));
}

#[test]
fn app_imports_upstream_component_module_and_theme() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs = std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("read main");
    let views_rs =
        std::fs::read_to_string(manifest_dir.join("src/views/mod.rs")).expect("read views module");
    let about_rs =
        std::fs::read_to_string(manifest_dir.join("src/views/about.rs")).expect("read about view");
    let readme = std::fs::read_to_string(manifest_dir.join("README.md")).expect("read README");

    assert!(main_rs.contains("mod components;"));
    assert!(
        main_rs.contains("use stfc_crew_optimizer_rust::i18n::{Language, TextKey, Translator};")
    );
    assert!(main_rs.contains("let language = use_signal(|| Language::English);"));
    assert!(main_rs.contains("let translator = Translator::new(language());"));
    assert!(main_rs.contains("use_context_provider(move || language);"));
    assert!(main_rs.contains("static SYNC_SETUP: OnceLock<CommunityPatchSetup>"));
    assert!(main_rs.contains("use_context_provider(move || sync_setup.clone());"));
    assert!(main_rs.contains("StartupSyncSetupModal"));
    assert!(main_rs.contains("translator: Translator"));
    assert!(main_rs.contains("translator.text(TextKey::StartupRequiredPrerequisite)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupConfigureTitle)"));
    assert!(main_rs.contains("translator.text(TextKey::Dismiss)"));
    assert!(main_rs.contains("https://github.com/netniV/stfc-mod/releases"));
    assert!(main_rs.contains("community_patch_settings.toml"));
    assert!(main_rs.contains("translator.text(TextKey::CopySettings)"));
    assert!(main_rs.contains("translator.text(TextKey::Copied)"));
    assert!(main_rs.contains("navigator.clipboard.writeText"));
    assert!(main_rs.contains("setup_notice.set(None)"));
    assert!(main_rs.contains("const DX_COMPONENTS_THEME: Asset"));
    assert!(main_rs.contains("href: DX_COMPONENTS_THEME"));
    assert!(main_rs.contains("use views::Route;"));
    assert!(main_rs.contains("Router::<Route> {}"));
    assert!(views_rs.contains("pub enum Route"));
    assert!(views_rs.contains("#[route(\"/\")]"));
    assert!(views_rs.contains("Dashboard {}"));
    assert!(views_rs.contains("#[route(\"/about\")]"));
    assert!(views_rs.contains("About {}"));
    assert!(about_rs.contains("pub fn About() -> Element"));
    assert!(about_rs.contains("Translator::new(language())"));
    assert!(about_rs.contains("TextKey::AttributionLcarsTerm"));
    assert!(about_rs.contains("TextKey::AttributionLcarsDescription"));
    assert!(about_rs.contains("TextKey::AttributionAntonioTerm"));
    assert!(about_rs.contains("TextKey::AttributionAntonioDescription"));
    assert!(about_rs.contains("TextKey::AttributionDioxusTerm"));
    assert!(about_rs.contains("TextKey::AttributionDioxusDescription"));
    assert!(about_rs.contains("TextKey::AttributionStarTrekTerm"));
    assert!(about_rs.contains("TextKey::AttributionStarTrekDescription"));
    assert!(about_rs.contains("to: Route::Dashboard {}"));
    assert!(readme.contains("## Attributions"));
    assert!(readme.contains("LCARS Inspired Website Template by"));
    assert!(readme.contains("www.TheLCARS.com"));
    assert!(readme.contains("Antonio"));
    assert!(readme.contains("SIL Open Font License"));
    assert!(readme.contains("UI Framework is Dioxus: https://dioxuslabs.com/"));
}
