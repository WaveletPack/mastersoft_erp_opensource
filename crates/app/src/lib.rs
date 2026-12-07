//! Screens and routing shared by web, desktop and mobile targets.

use dioxus::prelude::*;

/// Root application component.
#[component]
pub fn App() -> Element {
    rsx! {
        div { class: "app-root", "CampusRS" }
    }
}
