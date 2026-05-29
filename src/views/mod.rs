//! Dashboard views for the local STFC sync receiver.

use dioxus::prelude::*;

mod about;
mod dashboard;
pub use about::About;
pub use dashboard::Dashboard;

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[route("/")]
    Dashboard {},
    #[route("/about")]
    About {},
}
