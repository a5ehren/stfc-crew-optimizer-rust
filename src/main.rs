use std::sync::OnceLock;

use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::receiver::spawn_receiver;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

use views::Dashboard;

mod views;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
enum Route {
    #[route("/")]
    Dashboard {},
}

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/styling/main.css");

fn main() {
    let bind_addr = "127.0.0.1:38571".to_string();
    let receiver_url = format!("http://{bind_addr}/sync");
    let snapshot_path = std::env::current_dir()
        .expect("read current directory")
        .join("data")
        .join("latest-sync-snapshot.json");
    let catalog = StaticCatalog::embedded().expect("load embedded static catalog");
    let app_handle = AppHandle::load(snapshot_path, catalog, receiver_url);
    let _receiver = match spawn_receiver(app_handle.clone(), bind_addr.clone()) {
        Ok(handle) => Some(handle),
        Err(error) => {
            app_handle
                .record_runtime_error(format!("start local sync receiver at {bind_addr}: {error}"));
            None
        }
    };

    APP_HANDLE.set(app_handle).expect("set app handle");
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let app_handle = APP_HANDLE.get().expect("app handle initialized").clone();
    use_context_provider(move || app_handle.clone());

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        Router::<Route> {}
    }
}
