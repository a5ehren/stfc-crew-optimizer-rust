use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::{AppHandle, DashboardModel};
use stfc_crew_optimizer_rust::core::buff_summary::{
    BuffSourceRow, BuffSummaryGroup, SourceCategory,
};

const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");

#[component]
pub fn Dashboard() -> Element {
    let app = use_context::<AppHandle>();
    let initial_app = app.clone();
    let mut model = use_signal(move || initial_app.dashboard());
    let current = model();

    rsx! {
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }

        main { class: "dashboard-shell",
            header { class: "dashboard-header",
                div { class: "dashboard-title",
                    h1 { "Sync Buff Dashboard" }
                    p { "Local receiver and current captured STFC state" }
                }
                button {
                    class: "refresh-button",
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

            Overview { model: current.clone() }
            CountsPanel { counts: current.counts.clone() }
            BuffSummaryPanel { groups: current.summary.groups.clone(), unresolved_sources: current.summary.unresolved_sources }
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
        div { class: "metadata-tile",
            span { class: "tile-label", "{label}" }
            code { "{value}" }
        }
    }
}

#[component]
fn StatTile(label: String, value: String) -> Element {
    rsx! {
        div { class: "stat-tile",
            span { class: "tile-label", "{label}" }
            strong { "{value}" }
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
        article { class: "buff-group",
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
