use std::sync::OnceLock;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::receiver::{spawn_receiver, SyncToken};
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use stfc_crew_optimizer_rust::core::sync_config::load_sync_receiver_config;
use stfc_crew_optimizer_rust::i18n::Language;

use views::Dashboard;

mod components;
mod views;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
enum Route {
    #[route("/")]
    Dashboard {},
}

const FAVICON: Asset = asset!("/assets/favicon.ico");
const DX_COMPONENTS_THEME: Asset = asset!("/assets/dx-components-theme.css");
const MAIN_CSS: Asset = asset!("/assets/styling/main.css");
const MIN_WINDOW_WIDTH: f64 = 1100.0;
const MIN_WINDOW_HEIGHT: f64 = 680.0;
const DEFAULT_WINDOW_WIDTH: f64 = 1180.0;
const DEFAULT_WINDOW_HEIGHT: f64 = 820.0;

fn main() {
    let bind_addr = "127.0.0.1:38571".to_string();
    let receiver_url = format!("http://{bind_addr}/sync");
    let data_dir = std::env::current_dir()
        .expect("read current directory")
        .join("data");
    let snapshot_path = data_dir.join("latest-sync-snapshot.json");
    let sync_config_path = data_dir.join("sync-receiver-config.json");
    let sync_config =
        load_sync_receiver_config(&sync_config_path).expect("load sync receiver config");
    let sync_token = SyncToken::new(sync_config.sync_token).expect("validate sync token");
    let catalog = StaticCatalog::embedded().expect("load embedded static catalog");
    let app_handle = AppHandle::load(snapshot_path, catalog, receiver_url);
    let _receiver = match spawn_receiver(app_handle.clone(), bind_addr.clone(), sync_token) {
        Ok(handle) => Some(handle),
        Err(error) => {
            app_handle
                .record_runtime_error(format!("start local sync receiver at {bind_addr}: {error}"));
            None
        }
    };

    APP_HANDLE.set(app_handle).expect("set app handle");
    launch_desktop_app();
}

fn launch_desktop_app() {
    LaunchBuilder::desktop()
        .with_cfg(Config::new().with_window(desktop_window_builder()))
        .launch(App);
}

fn desktop_window_builder() -> WindowBuilder {
    WindowBuilder::new()
        .with_title("STFC Crew Optimizer")
        .with_inner_size(LogicalSize::new(
            DEFAULT_WINDOW_WIDTH,
            DEFAULT_WINDOW_HEIGHT,
        ))
        .with_min_inner_size(LogicalSize::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT))
}

#[component]
fn App() -> Element {
    let app_handle = APP_HANDLE.get().expect("app handle initialized").clone();
    let language = use_signal(|| Language::English);
    use_context_provider(move || app_handle.clone());
    use_context_provider(move || language);

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: DX_COMPONENTS_THEME }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        Router::<Route> {}
    }
}
