use std::{collections::HashSet, sync::Arc};

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::card::Card;
use crate::components::collapsible::{Collapsible, CollapsibleContent, CollapsibleTrigger};
use crate::components::input::Input;
use crate::components::select::{Select, SelectGroup, SelectGroupLabel, SelectOption};
use crate::components::toggle_group::{ToggleGroup, ToggleItem};
use crate::views::Route;
use crate::LocalizationCacheDir;
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::{AppHandle, DashboardModel};
use stfc_crew_optimizer_rust::core::buff_summary::{BuffSourceRow, BuffSummaryGroup};
use stfc_crew_optimizer_rust::core::optimizer::{
    CrewSet, Objective, OptimizationReport, OptimizationRequest, OptimizationResult,
};
use stfc_crew_optimizer_rust::core::player_profile::OwnedOfficer;
use stfc_crew_optimizer_rust::core::static_catalog::{
    TargetFamily, TargetFilterOption, TargetFilterOptions,
};
use stfc_crew_optimizer_rust::core::stfc_localization::StfcLocalizationClient;
use stfc_crew_optimizer_rust::core::sync_config::CommunityPatchSetup;
use stfc_crew_optimizer_rust::i18n::{GameText, Language, TextKey, Translator};

const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");
const LCARS_LOWER_DECKS_CSS: Asset = asset!("/assets/styling/lcars-lower-decks.css");
const CREW_ASSET_DIR: Asset = asset!("/assets/crew");
const HOSTILE_ASSET_DIR: Asset = asset!("/assets/hostile");
const SHIP_ASSET_DIR: Asset = asset!("/assets/ship");

const LCARS_DATA_COLUMNS: [[&str; 4]; 16] = [
    ["03", "69", "84", "54"],
    ["416", "508", "752", "629"],
    ["397", "513", "218", "403"],
    ["56", "04", "40", "35"],
    ["61", "68", "47", "29"],
    ["00", "21", "79", "00"],
    ["81", "07", "38", "62"],
    ["416", "001", "888", "442"],
    ["8622", "3104", "7488", "5404"],
    ["10", "80", "31", "85"],
    ["87", "71", "40", "26"],
    ["00", "56", "28", "00"],
    ["98", "63", "52", "71"],
    ["118", "270", "395", "260"],
    ["8675", "7952", "9282", "4981"],
    ["38", "62", "97", "42"],
];

const LCARS_SIDE_PANELS: [&str; 5] = ["03-111968", "04-41969", "05-1701D", "06-081966", "07-31"];

#[component]
pub fn Dashboard() -> Element {
    let app = use_context::<AppHandle>();
    let initial_app = app.clone();
    let mut model = use_signal(move || initial_app.dashboard());
    let refresh_app = app.clone();
    let mut refresh_model = model;
    let _dashboard_refresh = use_resource(move || {
        let refresh_app = refresh_app.clone();
        let mut revision_receiver = refresh_app.subscribe_revision();
        async move {
            while revision_receiver.changed().await.is_ok() {
                refresh_model.set(refresh_app.dashboard());
            }
        }
    });
    let mut target_query = use_signal(String::new);
    let mut selected_faction_filter = use_signal(|| "all".to_string());
    let mut selected_type_filter = use_signal(|| "all".to_string());
    let mut selected_family_id_signal = use_signal(|| None::<String>);
    let mut selected_target_id_signal = use_signal(|| None::<String>);
    let mut objective = use_signal(|| Objective::StandardLoot);
    let language = use_context::<Signal<Language>>();
    let localization_cache_dir = use_context::<LocalizationCacheDir>();
    let sync_setup = use_context::<CommunityPatchSetup>();
    let localization_resource = use_resource(move || {
        let cache_dir = localization_cache_dir.0.clone();
        let selected_language = language();
        async move {
            let Some(stfc_language) = selected_language.stfc_language() else {
                return Ok(None);
            };
            if selected_language == Language::English {
                return Ok(None);
            }
            StfcLocalizationClient::new(cache_dir)
                .load_or_fetch_language(stfc_language)
                .await
                .map(Some)
                .map_err(|error| error.to_string())
        }
    });
    let translator = Translator::new(language());
    let localization_state = localization_resource.read();
    let game_text = GameText::new(
        language(),
        localization_state
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .and_then(|localization| localization.as_ref())
            .cloned()
            .map(Arc::new),
    );
    let localization_error = localization_state
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .cloned();
    let language_code = translator.language().app_locale().to_string();
    let app_title = translator.text(TextKey::AppTitle).to_string();
    let app_subtitle = translator.text(TextKey::AppSubtitle).to_string();
    let refresh_label = translator.text(TextKey::Refresh).to_string();
    let last_error_label = translator.text(TextKey::LastError).to_string();
    let about_label = translator.text(TextKey::About).to_string();
    let stfc_localization_label = translator.text(TextKey::StfcLocalization).to_string();
    let lcars_attribution = translator
        .text(TextKey::AttributionLcarsDescription)
        .to_string();
    let lcars_attribution_parts = lcars_attribution
        .split_once("www.TheLCARS.com")
        .map(|(prefix, suffix)| (prefix.to_string(), suffix.to_string()));
    let current = model();
    let query = target_query();
    let faction_filter_id = selected_faction_filter();
    let target_type_filter_id = selected_type_filter();
    let target_filter_options = app.target_filter_options();
    let query_filter = query.trim().to_lowercase();
    let mut target_families =
        app.search_target_families_filtered("", &faction_filter_id, &target_type_filter_id);
    target_families.retain(|family| {
        query_filter.is_empty()
            || game_text
                .target_family_name(family)
                .to_lowercase()
                .contains(&query_filter)
    });
    target_families.sort_by(|a, b| {
        game_text
            .target_family_name(a)
            .cmp(&game_text.target_family_name(b))
            .then_with(|| a.id.cmp(&b.id))
    });
    let selected_family_id = selected_family_id_signal()
        .filter(|family_id| target_families.iter().any(|family| family.id == *family_id));
    let selected_family = selected_family_id
        .as_ref()
        .and_then(|family_id| {
            target_families
                .iter()
                .find(|family| family.id == *family_id)
        })
        .cloned();
    let selected_id = selected_family.as_ref().and_then(|family| {
        selected_target_id_signal()
            .filter(|target_id| {
                family
                    .levels
                    .iter()
                    .any(|level| level.target_id == *target_id)
            })
            .or_else(|| family.levels.first().map(|level| level.target_id.clone()))
    });
    let player_level = app.player_level();
    let report = selected_id.as_ref().map(|target_id| {
        app.optimize_target(OptimizationRequest::new(target_id.clone(), objective()))
    });

    rsx! {
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }
        document::Link { rel: "stylesheet", href: LCARS_LOWER_DECKS_CSS }

        main { class: "dashboard-shell lcars-screen",
            lang: "{language_code}",
            "data-language": "{language_code}",
            div { class: "lcars-wrap lcars-top-wrap",
                div { class: "lcars-left-frame-top",
                    div { class: "lcars-panel-one", "STFC" }
                    div { class: "lcars-panel-two", "02-38571" }
                }
                div { class: "lcars-right-frame-top",
                    div { class: "lcars-header-panel",
                        header { class: "dashboard-header",
                            div { class: "dashboard-title",
                                h1 { "{app_title}" }
                                p { "{app_subtitle}" }
                            }
                            div { class: "header-actions",
                                Link {
                                    class: "lcars-nav-button",
                                    to: Route::About {},
                                    "{about_label}"
                                }
                                LanguageSelector { language }
                                Button {
                                    class: "refresh-button",
                                    size: ButtonSize::Default,
                                    variant: ButtonVariant::Primary,
                                    onclick: move |_| reload_dashboard_from_disk(&app, &mut model),
                                    "{refresh_label}"
                                }
                            }
                        }
                        LcarsDataCascade {}
                    }
                    LcarsBarPanel {}
                }
            }

            div { class: "lcars-wrap lcars-body-wrap",
                LcarsLeftFrame {}
                div { class: "lcars-right-frame",
                    LcarsBodyBarPanel {}
                    div { class: "lcars-content-frame",
                        if let Some(error) = current.last_error.as_ref() {
                            div { class: "error-banner",
                                strong { "{last_error_label}" }
                                span { "{error}" }
                            }
                        }
                        if let Some(error) = localization_error.as_ref() {
                            div { class: "error-banner",
                                strong { "{stfc_localization_label}" }
                                span { "{error}" }
                            }
                        }

                        SyncDashboardPanel { model: current.clone(), translator, sync_setup }
                        OptimizerPanel {
                            translator,
                            game_text,
                            query,
                            target_filter_options,
                            selected_faction_filter: faction_filter_id,
                            selected_type_filter: target_type_filter_id,
                            target_families,
                            selected_family,
                            selected_family_id,
                            selected_target_id: selected_id,
                            objective: objective(),
                            report,
                            player_level,
                            on_query: move |value: String| {
                                target_query.set(value);
                                selected_family_id_signal.set(None);
                                selected_target_id_signal.set(None);
                            },
                            on_faction_filter: move |filter_id: String| {
                                selected_faction_filter.set(filter_id);
                                selected_family_id_signal.set(None);
                                selected_target_id_signal.set(None);
                            },
                            on_type_filter: move |filter_id: String| {
                                selected_type_filter.set(filter_id);
                                selected_family_id_signal.set(None);
                                selected_target_id_signal.set(None);
                            },
                            on_select_family: move |family_id: String| {
                                selected_family_id_signal.set(Some(family_id));
                                selected_target_id_signal.set(None);
                            },
                            on_select_target: move |target_id: String| {
                                selected_target_id_signal.set(Some(target_id));
                            },
                            on_objective: move |next: Objective| objective.set(next),
                        }
                        footer { class: "lcars-attribution",
                            if let Some((prefix, suffix)) = lcars_attribution_parts.as_ref() {
                                "{prefix}"
                                a { href: "https://www.thelcars.com", "www.TheLCARS.com" }
                                "{suffix}"
                            } else {
                                "{lcars_attribution}"
                                " "
                                a { href: "https://www.thelcars.com", "www.TheLCARS.com" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn reload_dashboard_from_disk(app: &AppHandle, model: &mut Signal<DashboardModel>) {
    let _ = app.reload_snapshot_from_disk();
    model.set(app.dashboard());
}

#[component]
fn LcarsDataCascade() -> Element {
    rsx! {
        div { class: "lcars-data-cascade",
            for column in LCARS_DATA_COLUMNS.iter() {
                div { class: "lcars-data-column",
                    for value in column.iter() {
                        span { "{value}" }
                    }
                }
            }
        }
    }
}

#[component]
fn LcarsBarPanel() -> Element {
    rsx! {
        div { class: "lcars-bar-panel",
            span {}
            span {}
            span {}
            span {}
        }
    }
}

#[component]
fn LcarsBodyBarPanel() -> Element {
    rsx! {
        div { class: "lcars-bar-panel lcars-body-bar",
            span {}
            span {}
            span {}
            span {}
        }
    }
}

#[component]
fn LcarsLeftFrame() -> Element {
    rsx! {
        aside { class: "lcars-left-frame",
            div { class: "lcars-side-panels",
                for panel in LCARS_SIDE_PANELS.iter() {
                    div { class: "lcars-side-panel", "{panel}" }
                }
            }
            div { class: "lcars-side-footer", "31-1701D" }
        }
    }
}

#[component]
fn LanguageSelector(mut language: Signal<Language>) -> Element {
    let selected = language();
    let selected_value = use_memo(move || Some(language()));
    let translator = Translator::new(selected);
    let label = translator.text(TextKey::Language).to_string();
    let options = Language::all()
        .iter()
        .copied()
        .enumerate()
        .map(|(index, language)| (index, language, language.label().to_string()))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "language-control",
            span { class: "tile-label", "{label}" }
            Select::<Language> {
                class: "language-select",
                value: Some(selected_value.into()),
                on_value_change: move |next: Option<Language>| {
                    if let Some(next) = next {
                        language.set(next);
                    }
                },
                SelectGroup {
                    SelectGroupLabel { "{label}" }
                    for (index, option, option_label) in options {
                        SelectOption::<Language> {
                            index,
                            value: option,
                            text_value: option_label.clone(),
                            "{option_label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Overview(model: DashboardModel, translator: Translator) -> Element {
    let last_sync = model
        .last_sync_unix_ms
        .map(|value| value.to_string())
        .unwrap_or_else(|| translator.text(TextKey::NoSyncCaptured).to_string());
    let total_rows = model.counts.iter().map(|(_, count)| count).sum::<usize>();
    let group_count = model.summary.groups.len();

    rsx! {
        section { class: "overview-grid",
            MetadataTile { label: translator.text(TextKey::ReceiverUrl).to_string(), value: model.receiver_url }
            MetadataTile { label: translator.text(TextKey::SnapshotPath).to_string(), value: model.snapshot_path }
            MetadataTile { label: translator.text(TextKey::StaticCatalog).to_string(), value: model.catalog_label }
            MetadataTile { label: translator.text(TextKey::LastSync).to_string(), value: last_sync }
            StatTile { label: translator.text(TextKey::CapturedRows).to_string(), value: total_rows.to_string() }
            StatTile { label: translator.text(TextKey::BuffModifiers).to_string(), value: group_count.to_string() }
        }
    }
}

#[component]
fn MetadataTile(label: String, value: String) -> Element {
    rsx! {
        Card { class: "metadata-tile",
            span { class: "tile-label", "{label}" }
            code { "{value}" }
        }
    }
}

#[component]
fn StatTile(label: String, value: String) -> Element {
    rsx! {
        Card { class: "stat-tile",
            span { class: "tile-label", "{label}" }
            strong { "{value}" }
        }
    }
}

#[component]
fn SyncDashboardPanel(
    model: DashboardModel,
    translator: Translator,
    sync_setup: CommunityPatchSetup,
) -> Element {
    let title = translator.text(TextKey::SyncDashboard).to_string();
    let subtitle = translator.text(TextKey::SyncDashboardSubtitle).to_string();

    rsx! {
        Collapsible { class: "sync-dashboard-panel", default_open: false,
            CollapsibleTrigger { class: "sync-dashboard-summary",
                h2 { "{title}" }
                span { class: "summary-note", "{subtitle}" }
            }
            CollapsibleContent { class: "sync-dashboard-content",
                Overview { model: model.clone(), translator }
                SyncSettingsCopyPanel { setup: sync_setup, translator }
                CombatProjectionPanel {
                    translator,
                    ready_ship_count: model.combat_ready_ship_count,
                    gap_count: model.combat_gap_count,
                    gaps: model.combat_gaps.clone(),
                    modifier_gap_count: model.modifier_gap_count,
                    modifier_gaps: model.modifier_gaps.clone(),
                }
                CountsPanel { counts: model.counts.clone(), translator }
                BuffSummaryPanel {
                    groups: model.summary.groups.clone(),
                    unresolved_sources: model.summary.unresolved_sources,
                    translator,
                }
            }
        }
    }
}

#[component]
fn SyncSettingsCopyPanel(setup: CommunityPatchSetup, translator: Translator) -> Element {
    let snippet = setup.snippet();
    let copy_script = crate::clipboard_copy_script(&snippet);
    let mut copied = use_signal(|| false);
    let title = translator.text(TextKey::CommunityModSettings).to_string();
    let instruction = translator
        .text(TextKey::SyncSettingsCopyInstruction)
        .to_string();
    let copied_label = translator.text(TextKey::Copied).to_string();
    let copy_label = translator.text(TextKey::CopySettings).to_string();

    rsx! {
        section { class: "panel sync-settings-panel",
            div { class: "panel-heading sync-settings-heading",
                div {
                    h2 { "{title}" }
                    span { class: "summary-note", "{instruction}" }
                }
                Button {
                    class: "sync-settings-copy-button",
                    variant: ButtonVariant::Secondary,
                    size: ButtonSize::Sm,
                    onclick: move |_| {
                        let script = copy_script.clone();
                        copied.set(true);
                        spawn(async move {
                            let _ = document::eval(&script).await;
                        });
                    },
                    if copied() {
                        "{copied_label}"
                    } else {
                        "{copy_label}"
                    }
                }
            }
            pre { class: "sync-settings-snippet",
                code { "{snippet}" }
            }
        }
    }
}

#[component]
fn CombatProjectionPanel(
    translator: Translator,
    ready_ship_count: usize,
    gap_count: usize,
    gaps: Vec<String>,
    modifier_gap_count: usize,
    modifier_gaps: Vec<String>,
) -> Element {
    let title = translator.text(TextKey::CombatProjection).to_string();
    let no_gaps = translator.text(TextKey::NoCombatGaps).to_string();
    let readiness_gaps_label = translator.text(TextKey::ReadinessGaps).to_string();
    let modifier_gaps_label = translator.text(TextKey::ModifierGaps).to_string();
    let gaps = gaps
        .iter()
        .map(|gap| translator.diagnostic(gap))
        .collect::<Vec<_>>();
    let modifier_gaps = modifier_gaps
        .iter()
        .map(|gap| translator.diagnostic(gap))
        .collect::<Vec<_>>();

    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "{title}" }
            }
            div { class: "stat-grid",
                MetadataTile { label: translator.text(TextKey::ReadyShips).to_string(), value: ready_ship_count.to_string() }
                MetadataTile { label: readiness_gaps_label.clone(), value: gap_count.to_string() }
                MetadataTile { label: modifier_gaps_label.clone(), value: modifier_gap_count.to_string() }
            }
            if gaps.is_empty() && modifier_gaps.is_empty() {
                p { class: "empty-state", "{no_gaps}" }
            } else {
                if !gaps.is_empty() {
                    h3 { "{readiness_gaps_label}" }
                    ul { class: "detail-list",
                        for gap in gaps.iter() {
                            li { "{gap}" }
                        }
                    }
                }
                if !modifier_gaps.is_empty() {
                    h3 { "{modifier_gaps_label}" }
                    ul { class: "detail-list",
                        for gap in modifier_gaps.iter() {
                            li { "{gap}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn OptimizerPanel(
    translator: Translator,
    game_text: GameText,
    query: String,
    target_filter_options: TargetFilterOptions,
    selected_faction_filter: String,
    selected_type_filter: String,
    target_families: Vec<TargetFamily>,
    selected_family: Option<TargetFamily>,
    selected_family_id: Option<String>,
    selected_target_id: Option<String>,
    objective: Objective,
    report: Option<OptimizationReport>,
    player_level: Option<u32>,
    on_query: EventHandler<String>,
    on_faction_filter: EventHandler<String>,
    on_type_filter: EventHandler<String>,
    on_select_family: EventHandler<String>,
    on_select_target: EventHandler<String>,
    on_objective: EventHandler<Objective>,
) -> Element {
    let target_search_title = translator.text(TextKey::TargetSearch).to_string();
    let target_matches = translator.target_matches(target_families.len());
    let target_search_placeholder = translator.text(TextKey::SearchByInGameName).to_string();
    let no_targets = translator.text(TextKey::NoMatchingTargets).to_string();
    let optimizer_title = translator.text(TextKey::CrewOptimizer).to_string();
    let objective_summary = translator.objective_label(objective).to_string();
    let select_target = translator.text(TextKey::SelectTarget).to_string();

    rsx! {
        section { class: "optimizer-layout",
            div { class: "target-pane panel",
                div { class: "panel-heading",
                    h2 { "{target_search_title}" }
                    span { class: "summary-note", "{target_matches}" }
                }
                Input {
                    class: "target-search",
                    r#type: "search",
                    placeholder: "{target_search_placeholder}",
                    value: "{query}",
                    oninput: move |event: FormEvent| on_query.call(event.value()),
                }
                TargetFilterControls {
                    translator,
                    options: target_filter_options,
                    selected_faction_filter,
                    selected_type_filter,
                    on_faction_filter,
                    on_type_filter,
                }

                if target_families.is_empty() {
                    p { class: "empty-state", "{no_targets}" }
                } else {
                    div { class: "target-list",
                        for family in target_families.iter() {
                            TargetFamilyRow {
                                translator,
                                game_text: game_text.clone(),
                                family: family.clone(),
                                selected: selected_family_id.as_deref() == Some(family.id.as_str()),
                                on_select: on_select_family,
                            }
                        }
                    }
                }

                if let Some(family) = selected_family {
                    TargetLevelSelector {
                        translator,
                        game_text: game_text.clone(),
                        family,
                        selected_target_id,
                        on_select_target,
                        player_level,
                    }
                }
            }

            div { class: "results-pane panel",
                div { class: "panel-heading",
                    h2 { "{optimizer_title}" }
                    span { class: "summary-note", "{objective_summary}" }
                }
                ObjectiveSelector { translator, objective, on_objective }

                match report {
                    Some(report) => rsx! { OptimizerResults { report, translator, game_text } },
                    None => rsx! { p { class: "empty-state", "{select_target}" } },
                }
            }
        }
    }
}

#[component]
fn TargetFilterControls(
    translator: Translator,
    options: TargetFilterOptions,
    selected_faction_filter: String,
    selected_type_filter: String,
    on_faction_filter: EventHandler<String>,
    on_type_filter: EventHandler<String>,
) -> Element {
    let faction_label = translator.text(TextKey::TargetFaction).to_string();
    let type_label = translator.text(TextKey::TargetType).to_string();
    let all_factions = translator.text(TextKey::AllFactions).to_string();
    let all_types = translator.text(TextKey::AllTypes).to_string();
    let faction_options = filter_options_with_all(
        TargetFilterOption {
            id: "all".to_string(),
            label: all_factions,
        },
        options.factions,
        translator,
    );
    let target_type_options = filter_options_with_all(
        TargetFilterOption {
            id: "all".to_string(),
            label: all_types,
        },
        options.target_types,
        translator,
    );

    rsx! {
        div { class: "target-filter-row",
            div { class: "target-filter-control",
                span { class: "tile-label", "{faction_label}" }
                Select::<String> {
                    class: "target-faction-select",
                    default_value: Some(selected_faction_filter),
                    on_value_change: move |filter_id: Option<String>| {
                        if let Some(filter_id) = filter_id {
                            on_faction_filter.call(filter_id);
                        }
                    },
                    SelectGroup {
                        SelectGroupLabel { "{faction_label}" }
                        for (index, option) in faction_options.iter().enumerate() {
                            SelectOption::<String> {
                                index,
                                value: option.id.clone(),
                                text_value: option.label.clone(),
                                "{option.label}"
                            }
                        }
                    }
                }
            }
            div { class: "target-filter-control",
                span { class: "tile-label", "{type_label}" }
                Select::<String> {
                    class: "target-type-select",
                    default_value: Some(selected_type_filter),
                    on_value_change: move |filter_id: Option<String>| {
                        if let Some(filter_id) = filter_id {
                            on_type_filter.call(filter_id);
                        }
                    },
                    SelectGroup {
                        SelectGroupLabel { "{type_label}" }
                        for (index, option) in target_type_options.iter().enumerate() {
                            SelectOption::<String> {
                                index,
                                value: option.id.clone(),
                                text_value: option.label.clone(),
                                "{option.label}"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn filter_options_with_all(
    all_option: TargetFilterOption,
    mut options: Vec<TargetFilterOption>,
    translator: Translator,
) -> Vec<TargetFilterOption> {
    for option in &mut options {
        if option.id == "generic" {
            option.label = translator.text(TextKey::GenericFaction).to_string();
        }
    }

    let mut with_all = Vec::with_capacity(options.len() + 1);
    with_all.push(all_option);
    with_all.extend(options);
    with_all
}

#[component]
fn TargetFamilyRow(
    translator: Translator,
    game_text: GameText,
    family: TargetFamily,
    selected: bool,
    on_select: EventHandler<String>,
) -> Element {
    let class_name = if selected {
        "target-row selected"
    } else {
        "target-row"
    };
    let family_id = family.id.clone();
    let family_name = game_text.target_family_name(&family);
    let portrait_path = family.portrait_path.as_deref().map(portrait_src);
    let level_summary = level_summary(&family, translator);

    rsx! {
        Button {
            class: "{class_name}",
            variant: ButtonVariant::Outline,
            onclick: move |_| on_select.call(family_id.clone()),
            if let Some(path) = portrait_path {
                img {
                    class: "target-portrait",
                    src: "{path}",
                    alt: "{family_name}",
                }
            } else {
                div { class: "target-portrait target-portrait-placeholder" }
            }
            div {
                strong { "{family_name}" }
                span { "{level_summary}" }
            }
        }
    }
}

#[component]
fn TargetLevelSelector(
    translator: Translator,
    game_text: GameText,
    family: TargetFamily,
    selected_target_id: Option<String>,
    on_select_target: EventHandler<String>,
    player_level: Option<u32>,
) -> Element {
    // Algorithm to pick initial level choice:
    // 1. If exact match to player level -> pick that, done
    // 2. If max_hostile_level is less than player level -> pick that, done
    // 3. If min_hostile_level is greater than player level -> pick that, done
    // 4. If player level falls in the range but no exact match, pick next level UP from player level (usually +1)
    let selected = selected_target_id.or_else(|| {
        player_level
            .and_then(|pl| {
                let levels = &family.levels;
                if levels.is_empty() {
                    return None;
                }
                // Find exact match
                if let Some(level) = levels.iter().find(|l| l.level == pl) {
                    return Some(level.target_id.clone());
                }
                // Find min and max hostile levels
                let min_level = levels.iter().map(|l| l.level).min().unwrap_or(0);
                let max_level = levels.iter().map(|l| l.level).max().unwrap_or(0);
                // If max_hostile_level < player_level -> pick max
                if max_level < pl {
                    return levels
                        .iter()
                        .find(|l| l.level == max_level)
                        .map(|l| l.target_id.clone());
                }
                // If min_hostile_level > player_level -> pick min
                if min_level > pl {
                    return levels
                        .iter()
                        .find(|l| l.level == min_level)
                        .map(|l| l.target_id.clone());
                }
                // Player level falls in range but no exact match -> pick next level UP
                levels
                    .iter()
                    .filter(|l| l.level > pl)
                    .min_by_key(|l| l.level)
                    .map(|l| l.target_id.clone())
            })
            .or_else(|| family.levels.first().map(|level| level.target_id.clone()))
    });
    let label = translator.text(TextKey::HostileLevel).to_string();
    let family_name = game_text.target_family_name(&family);
    let level_options = family
        .levels
        .iter()
        .enumerate()
        .map(|(index, level)| {
            let label = if level.level == 0 {
                level.label.clone()
            } else {
                translator.level_label(level.level)
            };
            (index, level.target_id.clone(), label)
        })
        .collect::<Vec<_>>();

    rsx! {
        div { class: "target-level-control",
            span { class: "tile-label", "{label}" }
            Select::<String> {
                class: "target-level-select",
                default_value: selected,
                on_value_change: move |target_id: Option<String>| {
                    if let Some(target_id) = target_id {
                        on_select_target.call(target_id);
                    }
                },
                SelectGroup {
                    SelectGroupLabel { "{family_name}" }
                    for (index, target_id, level_label) in level_options {
                        SelectOption::<String> {
                            index,
                            value: target_id,
                            text_value: level_label.clone(),
                            "{level_label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ObjectiveSelector(
    translator: Translator,
    objective: Objective,
    on_objective: EventHandler<Objective>,
) -> Element {
    let objectives = [
        Objective::StandardLoot,
        Objective::StandardLootPerKill,
        Objective::ChestLoot,
        Objective::FactionReputation,
        Objective::KillsPerHull,
    ];
    let pressed = Some(HashSet::from([objective_index(objective)]));
    let objective_options = objectives
        .iter()
        .copied()
        .enumerate()
        .map(|(index, objective)| (index, translator.objective_label(objective).to_string()))
        .collect::<Vec<_>>();

    rsx! {
        ToggleGroup {
            class: "objective-tabs",
            horizontal: true,
            pressed,
            on_pressed_change: move |pressed: HashSet<usize>| {
                if let Some(index) = pressed.iter().copied().min() {
                    if let Some(next) = objectives.get(index).copied() {
                        on_objective.call(next);
                    }
                }
            },
            for (index, label) in objective_options {
                ToggleItem {
                    class: "objective-tab",
                    index,
                    aria_label: label.clone(),
                    "{label}"
                }
            }
        }
    }
}

#[component]
fn OptimizerResults(
    report: OptimizationReport,
    translator: Translator,
    game_text: GameText,
) -> Element {
    let target_name = report
        .target
        .as_ref()
        .map(|target| game_text.target_name(target))
        .unwrap_or_else(|| translator.text(TextKey::UnknownTarget).to_string());
    let target_portrait_path = report
        .target
        .as_ref()
        .and_then(|target| target.portrait_path.as_deref().map(portrait_src));
    let selected_target = translator.text(TextKey::SelectedTarget).to_string();
    let no_results = translator.text(TextKey::NoViableCrewSets).to_string();
    let warnings = report
        .warnings
        .iter()
        .map(|warning| translator.diagnostic(warning))
        .collect::<Vec<_>>();
    let missing_inputs = report
        .missing_inputs
        .iter()
        .map(|missing| translator.diagnostic(missing))
        .collect::<Vec<_>>();
    let mut audit_notes = Vec::new();
    if let Some(audit) = report.audit.as_ref() {
        audit_notes.push(format!(
            "exact crew search: {:?}, elapsed {}ms, bridge crews {}, below-deck branches {}",
            audit.exactness_status,
            audit.elapsed_ms,
            audit.bridge_combinations_evaluated,
            audit.below_deck_branches_evaluated
        ));
        if audit.advisory_threshold_crossed {
            audit_notes.push("exact crew search exceeded 15s target".to_string());
        }
        for note in &audit.notes {
            if !audit_notes.contains(note) {
                audit_notes.push(note.clone());
            }
        }
    }
    let has_warnings =
        !report.warnings.is_empty() || !report.missing_inputs.is_empty() || !audit_notes.is_empty();

    rsx! {
        div { class: "optimizer-results",
            div { class: "selected-target-summary",
                if let Some(path) = target_portrait_path {
                    img {
                        class: "selected-target-portrait",
                        src: "{path}",
                        alt: "{target_name}",
                    }
                } else {
                    div { class: "selected-target-portrait target-portrait-placeholder" }
                }
                div {
                    span { class: "tile-label", "{selected_target}" }
                    h3 { "{target_name}" }
                }
            }

            if has_warnings {
                div { class: "warning-list",
                    for warning in warnings.iter() {
                        p { "{warning}" }
                    }
                    for missing in missing_inputs.iter() {
                        p { "{missing}" }
                    }
                    for note in audit_notes.iter() {
                        p { "{note}" }
                    }
                }
            }

            if report.results.is_empty() {
                p { class: "empty-state", "{no_results}" }
            } else {
                div { class: "result-list",
                    for (index, result) in report.results.iter().enumerate() {
                        ResultCard { rank: index + 1, result: result.clone(), objective: report.request.objective, translator, game_text: game_text.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn ResultCard(
    rank: usize,
    result: OptimizationResult,
    objective: Objective,
    translator: Translator,
    game_text: GameText,
) -> Element {
    let ship_name = game_text.ship_name(&result.ship.spec);
    let captain_name = game_text.officer_name(&result.crew.captain.spec);
    let score = format_number(result.score);
    let hull_spent = format_number(result.projection.hull_spent_per_kill);
    let kills = format_number(result.projection.kills_per_hull);
    let score_label = translator.objective_score_label(objective).to_string();
    let hull_spent_label = translator.text(TextKey::HullSpent).to_string();
    let kills_per_hull_label = translator.text(TextKey::KillsPerHullMetric).to_string();
    let side_officers = result
        .crew
        .officers
        .iter()
        .map(|officer| game_text.officer_name(&officer.spec))
        .collect::<Vec<_>>()
        .join(" / ");
    let crew_line = translator.crew_with(&side_officers);
    let explanation = result
        .explanation
        .iter()
        .map(|line| translator.diagnostic(line))
        .collect::<Vec<_>>();
    let confidence = translator.diagnostic(&result.confidence);

    rsx! {
        Card { class: "result-card",
            div { class: "result-rank", "#{rank}" }
            div { class: "result-main",
                h3 { "{ship_name}" }
                CrewPortraitRow { crew: result.crew.clone(), translator, game_text: game_text.clone() }
                p { class: "crew-line",
                    strong { "{captain_name}" }
                    span { " {crew_line}" }
                }
                dl { class: "result-metrics",
                    div {
                        dt { "{score_label}" }
                        dd { "{score}" }
                    }
                    div {
                        dt { "{hull_spent_label}" }
                        dd { "{hull_spent}" }
                    }
                    div {
                        dt { "{kills_per_hull_label}" }
                        dd { "{kills}" }
                    }
                }
                ul { class: "explanation-list",
                    for line in explanation.iter() {
                        li { "{line}" }
                    }
                }
                p { class: "confidence-note", "{confidence}" }
            }
        }
    }
}

#[component]
fn CrewPortraitRow(crew: CrewSet, translator: Translator, game_text: GameText) -> Element {
    let captain_label = translator.text(TextKey::Captain).to_string();
    let officer_label = translator.text(TextKey::Officer).to_string();
    let below_deck_label = "Below deck".to_string();

    rsx! {
        div { class: "crew-portrait-row",
            OfficerPortrait { officer: crew.captain.clone(), role: captain_label, game_text: game_text.clone() }
            for officer in crew.officers.iter() {
                OfficerPortrait { officer: officer.clone(), role: officer_label.clone(), game_text: game_text.clone() }
            }
            for officer in crew.below_deck.iter() {
                OfficerPortrait { officer: officer.clone(), role: below_deck_label.clone(), game_text: game_text.clone() }
            }
        }
    }
}

#[component]
fn OfficerPortrait(officer: OwnedOfficer, role: String, game_text: GameText) -> Element {
    let officer_name = game_text.officer_name(&officer.spec);
    let portrait_path = officer.spec.portrait_path.as_deref().map(portrait_src);
    let initials = initials(&officer_name);

    rsx! {
        div { class: "officer-chip",
            if let Some(path) = portrait_path {
                img {
                    class: "officer-portrait",
                    src: "{path}",
                    alt: "{officer_name}",
                }
            } else {
                div { class: "officer-portrait officer-portrait-placeholder",
                    "{initials}"
                }
            }
            div { class: "officer-copy",
                span { class: "officer-name", "{officer_name}" }
                span { class: "officer-role", "{role}" }
            }
        }
    }
}

#[component]
fn CountsPanel(counts: Vec<(String, usize)>, translator: Translator) -> Element {
    let title = translator.text(TextKey::CapturedSyncTypes).to_string();
    let empty = translator.text(TextKey::NoSyncRows).to_string();
    let sync_type = translator.text(TextKey::SyncType).to_string();
    let rows = translator.text(TextKey::Rows).to_string();

    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "{title}" }
            }

            if counts.is_empty() {
                p { class: "empty-state", "{empty}" }
            } else {
                div { class: "table-scroll",
                    table { class: "counts-table",
                        thead {
                            tr {
                                th { "{sync_type}" }
                                th { "{rows}" }
                            }
                        }
                        tbody {
                            for (row_type, count) in counts.iter() {
                                tr {
                                    td { "{row_type}" }
                                    td { "{count}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn BuffSummaryPanel(
    groups: Vec<BuffSummaryGroup>,
    unresolved_sources: usize,
    translator: Translator,
) -> Element {
    let title = translator.text(TextKey::BuffSummary).to_string();
    let unresolved = translator.unresolved_sources(unresolved_sources);
    let empty = translator.text(TextKey::NoBuffRows).to_string();

    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "{title}" }
                span { class: "summary-note", "{unresolved}" }
            }

            if groups.is_empty() {
                p { class: "empty-state", "{empty}" }
            } else {
                div { class: "buff-groups",
                    for group in groups.iter() {
                        BuffGroup { group: group.clone(), translator }
                    }
                }
            }
        }
    }
}

#[component]
fn BuffGroup(group: BuffSummaryGroup, translator: Translator) -> Element {
    let total = format_number(group.known_total);
    let known_total = translator.text(TextKey::KnownTotal).to_string();
    let sources = translator.text(TextKey::Sources).to_string();
    let unresolved = translator.text(TextKey::Unresolved).to_string();
    let category = translator.text(TextKey::Category).to_string();
    let source_label = translator.text(TextKey::Source).to_string();
    let level = translator.text(TextKey::Level).to_string();
    let value = translator.text(TextKey::Value).to_string();
    let status = translator.text(TextKey::Status).to_string();

    rsx! {
        Card { class: "buff-group",
            div { class: "buff-group-header",
                div {
                    h3 { "{group.modifier_label}" }
                    code { "{group.modifier_code}" }
                }
                dl { class: "group-metrics",
                    div {
                        dt { "{known_total}" }
                        dd { "{total}" }
                    }
                    div {
                        dt { "{sources}" }
                        dd { "{group.source_count}" }
                    }
                    div {
                        dt { "{unresolved}" }
                        dd { "{group.unresolved_count}" }
                    }
                }
            }

            div { class: "table-scroll",
                table { class: "sources-table",
                    thead {
                        tr {
                            th { "{category}" }
                            th { "{source_label}" }
                            th { "{level}" }
                            th { "{value}" }
                            th { "{status}" }
                        }
                    }
                    tbody {
                        for source in group.sources.iter() {
                            SourceRow { source: source.clone(), translator }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SourceRow(source: BuffSourceRow, translator: Translator) -> Element {
    let category = translator.category_label(source.category).to_string();
    let level = source
        .level
        .map(|level| level.to_string())
        .unwrap_or_else(|| "-".to_string());
    let value = source
        .effect_value
        .map(format_number)
        .unwrap_or_else(|| "-".to_string());
    let status = source
        .unresolved_reason
        .clone()
        .map(|reason| translator.diagnostic(&reason))
        .unwrap_or_else(|| translator.text(TextKey::Resolved).to_string());

    rsx! {
        tr {
            td { "{category}" }
            td {
                div { class: "source-name", "{source.source_name}" }
                code { "{source.source_id}" }
            }
            td { "{level}" }
            td { "{value}" }
            td { "{status}" }
        }
    }
}

fn format_number(value: f64) -> String {
    if value.abs() >= 100.0 {
        format!("{value:.0}")
    } else if value.abs() >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

fn initials(display_name: &str) -> String {
    let initials = display_name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    if initials.is_empty() {
        "?".to_string()
    } else {
        initials
    }
}

fn portrait_src(path: &str) -> String {
    let Some(asset_path) = path.strip_prefix("/assets/") else {
        return path.to_string();
    };
    if let Some(file_name) = asset_path.strip_prefix("crew/") {
        return format!("{CREW_ASSET_DIR}/{file_name}");
    }
    if let Some(file_name) = asset_path.strip_prefix("hostile/") {
        return format!("{HOSTILE_ASSET_DIR}/{file_name}");
    }
    if let Some(file_name) = asset_path.strip_prefix("ship/") {
        return format!("{SHIP_ASSET_DIR}/{file_name}");
    }
    path.to_string()
}

fn level_summary(family: &TargetFamily, translator: Translator) -> String {
    let descriptor = match (family.hull_type.as_str(), family.target_class.as_str()) {
        ("", target_class) => target_class.to_string(),
        ("unknown", target_class) => target_class.to_string(),
        (hull_type, target_class) => format!("{hull_type} {target_class}"),
    };
    match (family.levels.first(), family.levels.last()) {
        (Some(first), Some(last)) => translator.level_summary(first.level, last.level, &descriptor),
        _ => descriptor,
    }
}

fn objective_index(objective: Objective) -> usize {
    match objective {
        Objective::StandardLoot => 0,
        Objective::StandardLootPerKill => 1,
        Objective::ChestLoot => 2,
        Objective::FactionReputation => 3,
        Objective::KillsPerHull => 4,
    }
}
