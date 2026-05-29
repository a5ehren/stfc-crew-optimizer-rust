use crate::views::Route;
use dioxus::prelude::*;

const DASHBOARD_CSS: Asset = asset!("/assets/styling/dashboard.css");
const LCARS_LOWER_DECKS_CSS: Asset = asset!("/assets/styling/lcars-lower-decks.css");

#[component]
pub fn About() -> Element {
    rsx! {
        document::Link { rel: "stylesheet", href: DASHBOARD_CSS }
        document::Link { rel: "stylesheet", href: LCARS_LOWER_DECKS_CSS }

        main { class: "dashboard-shell lcars-screen about-screen",
            div { class: "about-frame",
                header { class: "about-header",
                    div {
                        span { class: "tile-label", "About" }
                        h1 { "STFC Crew Optimizer" }
                        p { "Local desktop tooling for inspecting STFC account state and derived buff summaries." }
                    }
                    Link {
                        class: "lcars-nav-button",
                        to: Route::Dashboard {},
                        "Dashboard"
                    }
                }

                section { class: "panel about-panel",
                    div { class: "panel-heading",
                        h2 { "Attributions" }
                    }
                    dl { class: "about-attribution-list",
                        div {
                            dt { "LCARS visual template" }
                            dd {
                                "LCARS Inspired Website Template by "
                                a { href: "https://www.thelcars.com", "www.TheLCARS.com" }
                                "."
                            }
                        }
                        div {
                            dt { "Antonio typeface" }
                            dd {
                                "Antonio font by Vernon Adams and the Antonio Project Authors, licensed under the SIL Open Font License 1.1."
                            }
                        }
                        div {
                            dt { "UI framework" }
                            dd {
                                "UI Framework is Dioxus: https://dioxuslabs.com/"
                            }
                        }
                        div {
                            dt { "Star Trek and STFC references" }
                            dd {
                                "Star Trek, Star Trek Fleet Command, LCARS, and related names or assets are property of their respective owners. This project is unofficial and unaffiliated."
                            }
                        }
                    }
                }
            }
        }
    }
}
