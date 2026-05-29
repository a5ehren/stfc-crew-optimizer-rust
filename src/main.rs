use std::path::PathBuf;
use std::sync::OnceLock;

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use dioxus::desktop::{icon_from_memory, tao::window::Icon, Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::core::app_state::AppHandle;
use stfc_crew_optimizer_rust::core::receiver::{spawn_receiver, SyncToken};
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;
use stfc_crew_optimizer_rust::core::sync_config::{
    load_or_create_sync_receiver_config, CommunityPatchSetup,
};
use stfc_crew_optimizer_rust::i18n::{Language, TextKey, Translator};

use views::Route;

mod components;
mod views;

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();
static SYNC_SETUP: OnceLock<CommunityPatchSetup> = OnceLock::new();
static STARTUP_SYNC_SETUP: OnceLock<Option<CommunityPatchSetup>> = OnceLock::new();
static LOCALIZATION_CACHE_DIR: OnceLock<LocalizationCacheDir> = OnceLock::new();

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LocalizationCacheDir(pub PathBuf);

const FAVICON: Asset = asset!("/assets/favicon.ico");
const DX_COMPONENTS_THEME: Asset = asset!("/assets/dx-components-theme.css");
const MAIN_CSS: Asset = asset!("/assets/styling/main.css");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-icon.png");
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
    let localization_cache_dir = data_dir.join("stfc-localization-cache");
    let sync_config = load_or_create_sync_receiver_config(&sync_config_path, &receiver_url)
        .expect("load or create sync receiver config");
    let community_patch_setup = sync_config.community_patch_setup.clone();
    let sync_setup = CommunityPatchSetup {
        token: sync_config.config.sync_token.clone(),
        url: receiver_url.clone(),
    };
    let sync_token = SyncToken::new(sync_config.config.sync_token).expect("validate sync token");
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
    SYNC_SETUP.set(sync_setup).expect("set sync setup");
    STARTUP_SYNC_SETUP
        .set(community_patch_setup)
        .expect("set startup sync setup notice");
    LOCALIZATION_CACHE_DIR
        .set(LocalizationCacheDir(localization_cache_dir))
        .expect("set localization cache dir");
    launch_desktop_app();
}

fn launch_desktop_app() {
    LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(desktop_window_builder())
                .with_icon(app_window_icon()),
        )
        .launch(App);
}

fn app_window_icon() -> Icon {
    icon_from_memory(APP_ICON_PNG).expect("load application window icon")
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
    let sync_setup = SYNC_SETUP.get().expect("sync setup initialized").clone();
    let startup_sync_setup = STARTUP_SYNC_SETUP.get().cloned().flatten();
    let localization_cache_dir = LOCALIZATION_CACHE_DIR
        .get()
        .expect("localization cache dir initialized")
        .clone();
    let mut setup_notice = use_signal(move || startup_sync_setup.clone());
    let language = use_signal(|| Language::English);
    let translator = Translator::new(language());
    use_context_provider(move || app_handle.clone());
    use_context_provider(move || sync_setup.clone());
    use_context_provider(move || localization_cache_dir.clone());
    use_context_provider(move || language);

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: DX_COMPONENTS_THEME }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        Router::<Route> {}
        if let Some(setup) = setup_notice() {
            StartupSyncSetupModal {
                setup,
                translator,
                on_close: move |_| setup_notice.set(None),
            }
        }
    }
}

#[component]
fn StartupSyncSetupModal(
    setup: CommunityPatchSetup,
    translator: Translator,
    on_close: EventHandler<()>,
) -> Element {
    let snippet = setup.snippet();
    let copy_script = clipboard_copy_script(&snippet);
    let mut copied = use_signal(|| false);
    let required_prerequisite = translator.text(TextKey::StartupRequiredPrerequisite);
    let configure_title = translator.text(TextKey::StartupConfigureTitle).to_string();
    let dismiss = translator.text(TextKey::Dismiss).to_string();
    let mod_prereq_prefix = translator.text(TextKey::StartupModPrereqPrefix).to_string();
    let mod_releases_link = translator.text(TextKey::StartupModReleasesLink).to_string();
    let token_missing_before_file = translator.text(TextKey::StartupTokenMissingBeforeFile);
    let token_missing_after_file = translator.text(TextKey::StartupTokenMissingAfterFile);
    let copied_label = translator.text(TextKey::Copied).to_string();
    let copy_label = translator.text(TextKey::CopySettings).to_string();

    rsx! {
        div { class: "startup-modal-backdrop",
            section {
                class: "startup-modal",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "startup-sync-title",
                div { class: "startup-modal-header",
                    div {
                        span { class: "startup-modal-kicker", "{required_prerequisite}" }
                        h2 { id: "startup-sync-title", "{configure_title}" }
                    }
                    Button {
                        class: "startup-modal-close",
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        onclick: move |_| on_close.call(()),
                        "{dismiss}"
                    }
                }
                p {
                    "{mod_prereq_prefix} "
                    a { href: "https://github.com/netniV/stfc-mod/releases", "{mod_releases_link}" }
                    "."
                }
                p {
                    "{token_missing_before_file} "
                    code { "community_patch_settings.toml" }
                    "{token_missing_after_file}"
                }
                div { class: "startup-modal-copy-row",
                    Button {
                        class: "startup-modal-copy",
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
                pre { code { "{snippet}" } }
            }
        }
    }
}

fn clipboard_copy_script(text: &str) -> String {
    let encoded = serde_json::to_string(text).expect("encode clipboard text for JavaScript");
    format!(
        r#"
const text = {encoded};
if (navigator.clipboard && navigator.clipboard.writeText) {{
    await navigator.clipboard.writeText(text);
}} else {{
    const textArea = document.createElement("textarea");
    textArea.value = text;
    textArea.setAttribute("readonly", "");
    textArea.style.position = "fixed";
    textArea.style.opacity = "0";
    document.body.appendChild(textArea);
    textArea.select();
    document.execCommand("copy");
    textArea.remove();
}}
"#
    )
}
