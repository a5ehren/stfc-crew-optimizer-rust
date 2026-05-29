use crate::views::Route;
use dioxus::prelude::*;
use stfc_crew_optimizer_rust::i18n::{Language, TextKey, Translator};

const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");
const LCARS_LOWER_DECKS_CSS: Asset = asset!("/assets/styling/lcars-lower-decks.css");

#[component]
pub fn About() -> Element {
    let language = use_context::<Signal<Language>>();
    let translator = Translator::new(language());
    let about = translator.text(TextKey::About).to_string();
    let app_title = translator.text(TextKey::AppTitle).to_string();
    let subtitle = translator.text(TextKey::AboutSubtitle).to_string();
    let dashboard = translator.text(TextKey::Dashboard).to_string();
    let attributions = translator.text(TextKey::Attributions).to_string();
    let lcars_term = translator.text(TextKey::AttributionLcarsTerm).to_string();
    let lcars_attribution = translator.text(TextKey::AttributionLcarsDescription);
    let lcars_attribution_parts = lcars_attribution
        .split_once("www.TheLCARS.com")
        .map(|(prefix, suffix)| (prefix.to_string(), suffix.to_string()));
    let antonio_term = translator.text(TextKey::AttributionAntonioTerm).to_string();
    let antonio_description = translator
        .text(TextKey::AttributionAntonioDescription)
        .to_string();
    let dioxus_term = translator.text(TextKey::AttributionDioxusTerm).to_string();
    let dioxus_description = translator.text(TextKey::AttributionDioxusDescription);
    let star_trek_term = translator
        .text(TextKey::AttributionStarTrekTerm)
        .to_string();
    let star_trek_description = translator
        .text(TextKey::AttributionStarTrekDescription)
        .to_string();

    rsx! {
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }
        document::Link { rel: "stylesheet", href: LCARS_LOWER_DECKS_CSS }

        main { class: "dashboard-shell lcars-screen about-screen",
            div { class: "about-frame",
                header { class: "about-header",
                    div {
                        span { class: "tile-label", "{about}" }
                        h1 { "{app_title}" }
                        p { "{subtitle}" }
                    }
                    Link {
                        class: "lcars-nav-button",
                        to: Route::Dashboard {},
                        "{dashboard}"
                    }
                }

                section { class: "panel about-panel",
                    div { class: "panel-heading",
                        h2 { "{attributions}" }
                    }
                    dl { class: "about-attribution-list",
                        div {
                            dt { "{lcars_term}" }
                            dd {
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
                        div {
                            dt { "{antonio_term}" }
                            dd {
                                "{antonio_description}"
                            }
                        }
                        div {
                            dt { "{dioxus_term}" }
                            dd {
                                "{dioxus_description}"
                            }
                        }
                        div {
                            dt { "{star_trek_term}" }
                            dd {
                                "{star_trek_description}"
                            }
                        }
                    }
                }
            }
        }
    }
}
