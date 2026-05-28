use std::collections::HashSet;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::card::Card;
use crate::components::collapsible::{Collapsible, CollapsibleContent, CollapsibleTrigger};
use crate::components::input::Input;
use crate::components::select::{Select, SelectGroup, SelectGroupLabel, SelectOption};
use crate::components::toggle_group::{ToggleGroup, ToggleItem};
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::{AppHandle, DashboardModel};
use stfc_crew_optimizer_rust::core::buff_summary::{
    BuffSourceRow, BuffSummaryGroup, SourceCategory,
};
use stfc_crew_optimizer_rust::core::optimizer::{
    CrewSet, Objective, OptimizationReport, OptimizationRequest, OptimizationResult,
};
use stfc_crew_optimizer_rust::core::player_profile::OwnedOfficer;
use stfc_crew_optimizer_rust::core::static_catalog::TargetFamily;

const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");
const CREW_ASSET_DIR: Asset = asset!("/assets/crew");
const HOSTILE_ASSET_DIR: Asset = asset!("/assets/hostile");
const SHIP_ASSET_DIR: Asset = asset!("/assets/ship");

#[component]
pub fn Dashboard() -> Element {
    let app = use_context::<AppHandle>();
    let initial_app = app.clone();
    let mut model = use_signal(move || initial_app.dashboard());
    let mut target_query = use_signal(String::new);
    let mut selected_family_id_signal = use_signal(|| None::<String>);
    let mut selected_target_id_signal = use_signal(|| None::<String>);
    let mut objective = use_signal(|| Objective::StandardLoot);
    let current = model();
    let query = target_query();
    let target_families = app.search_target_families(&query);
    let selected_family_id = selected_family_id_signal()
        .filter(|family_id| target_families.iter().any(|family| family.id == *family_id))
        .or_else(|| target_families.first().map(|family| family.id.clone()));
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
    let report = selected_id.as_ref().map(|target_id| {
        app.optimize_target(OptimizationRequest::new(target_id.clone(), objective()))
    });

    rsx! {
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }

        main { class: "dashboard-shell",
            header { class: "dashboard-header",
                div { class: "dashboard-title",
                    h1 { "STFC Crew Optimizer" }
                    p { "PvE target search, crew scoring, and current sync state" }
                }
                Button {
                    class: "refresh-button",
                    size: ButtonSize::Default,
                    variant: ButtonVariant::Primary,
                    onclick: move |_| model.set(app.dashboard()),
                    "Refresh"
                }
            }

            if let Some(error) = current.last_error.as_ref() {
                div { class: "error-banner",
                    strong { "Last error" }
                    span { "{error}" }
                }
            }

            SyncDashboardPanel { model: current.clone() }
            OptimizerPanel {
                query,
                target_families,
                selected_family,
                selected_family_id,
                selected_target_id: selected_id,
                objective: objective(),
                report,
                on_query: move |value: String| target_query.set(value),
                on_select_family: move |family_id: String| {
                    selected_family_id_signal.set(Some(family_id));
                    selected_target_id_signal.set(None);
                },
                on_select_target: move |target_id: String| {
                    selected_target_id_signal.set(Some(target_id));
                },
                on_objective: move |next: Objective| objective.set(next),
            }
        }
    }
}

#[component]
fn Overview(model: DashboardModel) -> Element {
    let last_sync = model
        .last_sync_unix_ms
        .map(|value| value.to_string())
        .unwrap_or_else(|| "No sync captured".to_string());
    let total_rows = model.counts.iter().map(|(_, count)| count).sum::<usize>();
    let group_count = model.summary.groups.len();

    rsx! {
        section { class: "overview-grid",
            MetadataTile { label: "Receiver URL".to_string(), value: model.receiver_url }
            MetadataTile { label: "Snapshot Path".to_string(), value: model.snapshot_path }
            MetadataTile { label: "Static Catalog".to_string(), value: model.catalog_label }
            MetadataTile { label: "Last Sync".to_string(), value: last_sync }
            StatTile { label: "Captured Rows".to_string(), value: total_rows.to_string() }
            StatTile { label: "Buff Modifiers".to_string(), value: group_count.to_string() }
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
fn SyncDashboardPanel(model: DashboardModel) -> Element {
    rsx! {
        Collapsible { class: "sync-dashboard-panel", default_open: true,
            CollapsibleTrigger { class: "sync-dashboard-summary",
                h2 { "Sync Dashboard" }
                span { class: "summary-note", "latest capture and buff state" }
            }
            CollapsibleContent { class: "sync-dashboard-content",
                Overview { model: model.clone() }
                CombatProjectionPanel {
                    ready_ship_count: model.combat_ready_ship_count,
                    gap_count: model.combat_gap_count,
                    gaps: model.combat_gaps.clone(),
                }
                CountsPanel { counts: model.counts.clone() }
                BuffSummaryPanel { groups: model.summary.groups.clone(), unresolved_sources: model.summary.unresolved_sources }
            }
        }
    }
}

#[component]
fn CombatProjectionPanel(ready_ship_count: usize, gap_count: usize, gaps: Vec<String>) -> Element {
    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "Combat Projection" }
            }
            div { class: "stat-grid",
                MetadataTile { label: "Ready Ships".to_string(), value: ready_ship_count.to_string() }
                MetadataTile { label: "Readiness Gaps".to_string(), value: gap_count.to_string() }
            }
            if gaps.is_empty() {
                p { class: "empty-state", "No combat projection gaps are available." }
            } else {
                ul { class: "detail-list",
                    for gap in gaps.iter() {
                        li { "{gap}" }
                    }
                }
            }
        }
    }
}

#[component]
fn OptimizerPanel(
    query: String,
    target_families: Vec<TargetFamily>,
    selected_family: Option<TargetFamily>,
    selected_family_id: Option<String>,
    selected_target_id: Option<String>,
    objective: Objective,
    report: Option<OptimizationReport>,
    on_query: EventHandler<String>,
    on_select_family: EventHandler<String>,
    on_select_target: EventHandler<String>,
    on_objective: EventHandler<Objective>,
) -> Element {
    rsx! {
        section { class: "optimizer-layout",
            div { class: "target-pane panel",
                div { class: "panel-heading",
                    h2 { "Target Search" }
                    span { class: "summary-note", "{target_families.len()} matches" }
                }
                Input {
                    class: "target-search",
                    r#type: "search",
                    placeholder: "Search by in-game name",
                    value: "{query}",
                    oninput: move |event: FormEvent| on_query.call(event.value()),
                }

                if target_families.is_empty() {
                    p { class: "empty-state", "No matching targets in the compiled catalog." }
                } else {
                    div { class: "target-list",
                        for family in target_families.iter() {
                            TargetFamilyRow {
                                family: family.clone(),
                                selected: selected_family_id.as_deref() == Some(family.id.as_str()),
                                on_select: on_select_family,
                            }
                        }
                    }
                }

                if let Some(family) = selected_family {
                    TargetLevelSelector {
                        family,
                        selected_target_id,
                        on_select_target,
                    }
                }
            }

            div { class: "results-pane panel",
                div { class: "panel-heading",
                    h2 { "Crew Optimizer" }
                    span { class: "summary-note", "{objective_label(objective)}" }
                }
                ObjectiveSelector { objective, on_objective }

                match report {
                    Some(report) => rsx! { OptimizerResults { report } },
                    None => rsx! { p { class: "empty-state", "Select a target to run an optimization." } },
                }
            }
        }
    }
}

#[component]
fn TargetFamilyRow(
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
    let portrait_path = family.portrait_path.as_deref().map(portrait_src);
    let level_summary = level_summary(&family);

    rsx! {
        Button {
            class: "{class_name}",
            variant: ButtonVariant::Outline,
            onclick: move |_| on_select.call(family_id.clone()),
            if let Some(path) = portrait_path {
                img {
                    class: "target-portrait",
                    src: "{path}",
                    alt: "{family.display_name}",
                }
            } else {
                div { class: "target-portrait target-portrait-placeholder" }
            }
            div {
                strong { "{family.display_name}" }
                span { "{level_summary}" }
            }
        }
    }
}

#[component]
fn TargetLevelSelector(
    family: TargetFamily,
    selected_target_id: Option<String>,
    on_select_target: EventHandler<String>,
) -> Element {
    let selected =
        selected_target_id.or_else(|| family.levels.first().map(|level| level.target_id.clone()));

    rsx! {
        div { class: "target-level-control",
            span { class: "tile-label", "Hostile level" }
            Select::<String> {
                class: "target-level-select",
                default_value: selected,
                on_value_change: move |target_id: Option<String>| {
                    if let Some(target_id) = target_id {
                        on_select_target.call(target_id);
                    }
                },
                SelectGroup {
                    SelectGroupLabel { "{family.display_name}" }
                    for (index, level) in family.levels.iter().enumerate() {
                        SelectOption::<String> {
                            index,
                            value: level.target_id.clone(),
                            text_value: "{level.label}",
                            "{level.label}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ObjectiveSelector(objective: Objective, on_objective: EventHandler<Objective>) -> Element {
    let objectives = [
        Objective::StandardLoot,
        Objective::StandardLootPerKill,
        Objective::ChestLoot,
        Objective::FactionReputation,
        Objective::KillsPerHull,
    ];
    let pressed = Some(HashSet::from([objective_index(objective)]));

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
            for (index, next) in objectives.into_iter().enumerate() {
                ToggleItem {
                    class: "objective-tab",
                    index,
                    aria_label: objective_label(next),
                    "{objective_label(next)}"
                }
            }
        }
    }
}

#[component]
fn OptimizerResults(report: OptimizationReport) -> Element {
    let target_name = report
        .target
        .as_ref()
        .map(|target| target.display_name.clone())
        .unwrap_or_else(|| "Unknown target".to_string());
    let target_portrait_path = report
        .target
        .as_ref()
        .and_then(|target| target.portrait_path.as_deref().map(portrait_src));
    let has_warnings = !report.warnings.is_empty() || !report.missing_inputs.is_empty();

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
                    span { class: "tile-label", "Selected target" }
                    h3 { "{target_name}" }
                }
            }

            if has_warnings {
                div { class: "warning-list",
                    for warning in report.warnings.iter() {
                        p { "{warning}" }
                    }
                    for missing in report.missing_inputs.iter() {
                        p { "{missing}" }
                    }
                }
            }

            if report.results.is_empty() {
                p { class: "empty-state", "No viable crew sets yet. Sync ship and officer data to improve coverage." }
            } else {
                div { class: "result-list",
                    for (index, result) in report.results.iter().enumerate() {
                        ResultCard { rank: index + 1, result: result.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn ResultCard(rank: usize, result: OptimizationResult) -> Element {
    let score = format_number(result.score);
    let hull_spent = format_number(result.projection.hull_spent_per_kill);
    let kills = format_number(result.projection.kills_per_hull);
    let side_officers = result
        .crew
        .officers
        .iter()
        .map(|officer| officer.display_name.as_str())
        .collect::<Vec<_>>()
        .join(" / ");

    rsx! {
        Card { class: "result-card",
            div { class: "result-rank", "#{rank}" }
            div { class: "result-main",
                h3 { "{result.ship.spec.display_name}" }
                CrewPortraitRow { crew: result.crew.clone() }
                p { class: "crew-line",
                    strong { "{result.crew.captain.display_name}" }
                    span { " with {side_officers}" }
                }
                dl { class: "result-metrics",
                    div {
                        dt { "{result.score_label}" }
                        dd { "{score}" }
                    }
                    div {
                        dt { "Hull spent" }
                        dd { "{hull_spent}" }
                    }
                    div {
                        dt { "Kills/hull" }
                        dd { "{kills}" }
                    }
                }
                ul { class: "explanation-list",
                    for line in result.explanation.iter() {
                        li { "{line}" }
                    }
                }
                p { class: "confidence-note", "{result.confidence}" }
            }
        }
    }
}

#[component]
fn CrewPortraitRow(crew: CrewSet) -> Element {
    rsx! {
        div { class: "crew-portrait-row",
            OfficerPortrait { officer: crew.captain.clone(), role: "Captain".to_string() }
            for officer in crew.officers.iter() {
                OfficerPortrait { officer: officer.clone(), role: "Officer".to_string() }
            }
        }
    }
}

#[component]
fn OfficerPortrait(officer: OwnedOfficer, role: String) -> Element {
    let portrait_path = officer.spec.portrait_path.as_deref().map(portrait_src);
    let initials = initials(&officer.display_name);

    rsx! {
        div { class: "officer-chip",
            if let Some(path) = portrait_path {
                img {
                    class: "officer-portrait",
                    src: "{path}",
                    alt: "{officer.display_name}",
                }
            } else {
                div { class: "officer-portrait officer-portrait-placeholder",
                    "{initials}"
                }
            }
            div { class: "officer-copy",
                span { class: "officer-name", "{officer.display_name}" }
                span { class: "officer-role", "{role}" }
            }
        }
    }
}

#[component]
fn CountsPanel(counts: Vec<(String, usize)>) -> Element {
    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "Captured Sync Types" }
            }

            if counts.is_empty() {
                p { class: "empty-state", "No sync rows have been captured yet." }
            } else {
                div { class: "table-scroll",
                    table { class: "counts-table",
                        thead {
                            tr {
                                th { "Sync type" }
                                th { "Rows" }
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
fn BuffSummaryPanel(groups: Vec<BuffSummaryGroup>, unresolved_sources: usize) -> Element {
    rsx! {
        section { class: "panel",
            div { class: "panel-heading",
                h2 { "Buff Summary" }
                span { class: "summary-note", "{unresolved_sources} unresolved sources" }
            }

            if groups.is_empty() {
                p { class: "empty-state", "No building, research, global buff, or forbidden tech rows are available yet." }
            } else {
                div { class: "buff-groups",
                    for group in groups.iter() {
                        BuffGroup { group: group.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn BuffGroup(group: BuffSummaryGroup) -> Element {
    let total = format_number(group.known_total);

    rsx! {
        Card { class: "buff-group",
            div { class: "buff-group-header",
                div {
                    h3 { "{group.modifier_label}" }
                    code { "{group.modifier_code}" }
                }
                dl { class: "group-metrics",
                    div {
                        dt { "Known total" }
                        dd { "{total}" }
                    }
                    div {
                        dt { "Sources" }
                        dd { "{group.source_count}" }
                    }
                    div {
                        dt { "Unresolved" }
                        dd { "{group.unresolved_count}" }
                    }
                }
            }

            div { class: "table-scroll",
                table { class: "sources-table",
                    thead {
                        tr {
                            th { "Category" }
                            th { "Source" }
                            th { "Level" }
                            th { "Value" }
                            th { "Status" }
                        }
                    }
                    tbody {
                        for source in group.sources.iter() {
                            SourceRow { source: source.clone() }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SourceRow(source: BuffSourceRow) -> Element {
    let category = category_label(source.category);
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
        .unwrap_or_else(|| "resolved".to_string());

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

fn category_label(category: SourceCategory) -> &'static str {
    match category {
        SourceCategory::Building => "Building",
        SourceCategory::Research => "Research",
        SourceCategory::GlobalBuff => "Global buff",
        SourceCategory::ForbiddenTech => "Forbidden tech",
        SourceCategory::Unknown => "Unknown",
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

fn level_summary(family: &TargetFamily) -> String {
    let descriptor = match (family.hull_type.as_str(), family.target_class.as_str()) {
        ("", target_class) => target_class.to_string(),
        ("unknown", target_class) => target_class.to_string(),
        (hull_type, target_class) => format!("{hull_type} {target_class}"),
    };
    match (family.levels.first(), family.levels.last()) {
        (Some(first), Some(last)) if first.level != last.level => {
            format!("Levels {}-{} {}", first.level, last.level, descriptor)
        }
        (Some(first), _) => format!("Level {} {}", first.level, descriptor),
        _ => descriptor,
    }
}

fn objective_label(objective: Objective) -> &'static str {
    match objective {
        Objective::StandardLoot => "Standard loot / hull",
        Objective::StandardLootPerKill => "Standard loot / kill",
        Objective::ChestLoot => "Chest loot",
        Objective::FactionReputation => "Faction reputation",
        Objective::KillsPerHull => "Kills per hull",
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
