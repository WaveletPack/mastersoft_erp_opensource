//! Server-rendered component tests: semantics, ARIA and DOM windowing.

use campus_ui::{
    Badge, Button, ButtonVariant, CommandPalette, EmptyState, Field, Modal, PaletteItem, Tabs,
    TextInput, VirtualTable,
};
use dioxus::prelude::*;

fn render(element: Element) -> String {
    dioxus_ssr::render_element(element)
}

#[test]
fn button_has_type_and_visible_label() {
    let html = render(rsx! { Button { variant: ButtonVariant::Primary, "Save changes" } });
    assert!(html.contains("type=\"button\""), "{html}");
    assert!(html.contains("Save changes"));
    assert!(html.contains("btn-primary"));
}

#[test]
fn field_wraps_input_in_a_label() {
    let html = render(rsx! {
        Field { label: "Email", required: true,
            TextInput { value: "user@example.test" }
        }
    });
    assert!(html.contains("<label"), "{html}");
    assert!(html.contains("Email"));
    assert!(html.contains("user@example.test"));
}

#[component]
fn ModalFixture() -> Element {
    rsx! {
        Modal { title: "Confirm payment", open: true, onclose: move |_| {},
            div { "Body" }
        }
    }
}

#[test]
fn modal_is_an_accessible_dialog() {
    let html = render(rsx! { ModalFixture {} });
    assert!(html.contains("role=\"dialog\""));
    assert!(html.contains("aria-modal=\"true\""));
    assert!(html.contains("aria-label=\"Confirm payment\""));
}

#[component]
fn TabsFixture() -> Element {
    rsx! {
        Tabs {
            items: vec![("a".to_string(), "First".to_string()), ("b".to_string(), "Second".to_string())],
            active: "a".to_string(),
            onselect: move |_| {},
        }
    }
}

#[test]
fn tabs_expose_tablist_state() {
    let html = render(rsx! { TabsFixture {} });
    assert!(html.contains("role=\"tablist\""));
    assert!(html.contains("role=\"tab\""));
    assert!(html.contains("aria-selected=\"true\""));
}

#[component]
fn PaletteFixture() -> Element {
    rsx! {
        CommandPalette {
            open: true,
            items: vec![PaletteItem { id: "students".into(), label: "Students".into(), group: "Navigate".into(), hint: None }],
            onselect: move |_| {},
            onclose: move |_| {},
        }
    }
}

#[test]
fn command_palette_is_labelled_and_lists_items() {
    let html = render(rsx! { PaletteFixture {} });
    assert!(html.contains("aria-label=\"Command palette\""));
    assert!(html.contains("Students"));
}

#[test]
fn empty_state_and_badge_render_text() {
    let html = render(rsx! {
        div {
            EmptyState { title: "Nothing here".to_string(), body: Some("Add a record".to_string()), action: None }
            Badge { tone: "badge-positive", "Active" }
        }
    });
    assert!(html.contains("Nothing here"));
    assert!(html.contains("Add a record"));
    assert!(html.contains("badge-positive"));
}

#[test]
fn virtual_table_mounts_only_a_window_for_ten_thousand_rows() {
    let rows: Vec<Vec<String>> = (0..10_000)
        .map(|index| {
            vec![
                format!("Student {index}"),
                "CSE".to_string(),
                "active".to_string(),
            ]
        })
        .collect();
    let html = render(rsx! {
        VirtualTable {
            headers: vec!["Name".to_string(), "Program".to_string(), "Status".to_string()],
            rows,
            row_height: 44,
            viewport_height: 520,
        }
    });
    let mounted = html.matches("virtual-row").count();
    assert!(mounted <= 20, "mounted {mounted} rows out of 10,000");
    assert!(mounted >= 5);
    assert!(html.contains("10000 rows") || html.contains("10,000 rows") || html.contains("10000"));
    // Full scroll height is reserved so the scrollbar represents all rows.
    assert!(
        html.contains("440000px"),
        "expected 10,000 * 44px scroll height"
    );
    assert!(html.contains("Student 0"));
    assert!(!html.contains("Student 999"));
}
