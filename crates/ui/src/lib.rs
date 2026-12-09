//! CampusRS design system: "Ink & Paper".
//!
//! Small, composable Dioxus components built on semantic HTML, styled by
//! `assets/main.css`. No icon fonts (inline SVG only), no CSS-in-JS.

pub mod tokens;

use dioxus::prelude::*;

/// The product stylesheet, inlined so every target (web SSR, desktop,
/// mobile) renders identically without an asset pipeline dependency.
pub const APP_CSS: &str = include_str!("../../../assets/main.css");

/// Injects the stylesheet once at the root of the app.
///
/// The CSS is written through `dangerous_inner_html` (it is a trusted
/// compile-time constant): interpolating it as a text node makes SSR wrap it
/// in hydration markers, and the leading `<!--node-id-->` would turn the
/// `:root` token block into an invalid selector.
#[allow(non_snake_case)]
pub fn Stylesheet() -> Element {
    rsx! {
        style { dangerous_inner_html: APP_CSS }
    }
}

// ---------------------------------------------------------------- primitives

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Secondary,
    Primary,
    Ghost,
    Danger,
}

impl ButtonVariant {
    fn class(self) -> &'static str {
        match self {
            Self::Secondary => "btn",
            Self::Primary => "btn btn-primary",
            Self::Ghost => "btn btn-ghost",
            Self::Danger => "btn btn-danger",
        }
    }
}

#[component]
pub fn Button(
    #[props(default)] variant: ButtonVariant,
    #[props(default = false)] disabled: bool,
    #[props(default = false)] small: bool,
    /// Renders `type="submit"` so the button submits its surrounding form.
    #[props(default = false)]
    submit: bool,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let mut class = variant.class().to_string();
    if small {
        class.push_str(" btn-sm");
    }
    rsx! {
        button {
            class,
            r#type: if submit { "submit" } else { "button" },
            disabled,
            onclick: move |event| {
                if let Some(handler) = onclick {
                    handler.call(event);
                }
            },
            {children}
        }
    }
}

#[component]
pub fn IconButton(
    label: String,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    #[props(default = false)] active: bool,
    children: Element,
) -> Element {
    rsx! {
        button {
            class: if active { "btn btn-icon btn-primary" } else { "btn btn-icon btn-ghost" },
            r#type: "button",
            "aria-label": "{label}",
            title: "{label}",
            onclick: move |event| {
                if let Some(handler) = onclick {
                    handler.call(event);
                }
            },
            {children}
        }
    }
}

#[component]
pub fn Badge(#[props(default)] tone: String, children: Element) -> Element {
    rsx! {
        span { class: "badge {tone}", {children} }
    }
}

#[component]
pub fn Card(
    #[props(default)] title: Option<String>,
    #[props(default)] actions: Option<Element>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    rsx! {
        section { class: "card {class}",
            if let Some(title) = title {
                header { class: "card-header",
                    h3 { class: "card-title", "{title}" }
                    if let Some(actions) = actions { {actions} }
                }
            }
            {children}
        }
    }
}

#[component]
pub fn PageHeader(
    title: String,
    #[props(default)] eyebrow: Option<String>,
    #[props(default)] subtitle: Option<String>,
    #[props(default)] actions: Option<Element>,
) -> Element {
    rsx! {
        header { class: "page-header",
            div {
                if let Some(eyebrow) = eyebrow {
                    div { class: "eyebrow", "{eyebrow}" }
                }
                h1 { "{title}" }
                if let Some(subtitle) = subtitle {
                    div { class: "subtitle", "{subtitle}" }
                }
            }
            if let Some(actions) = actions {
                div { class: "page-actions", {actions} }
            }
        }
    }
}

#[component]
pub fn StatTile(
    label: String,
    value: String,
    #[props(default)] hint: Option<String>,
    #[props(default)] spark: Vec<i64>,
) -> Element {
    rsx! {
        div { class: "card span-3",
            div { class: "stat",
                span { class: "stat-label", "{label}" }
                span { class: "stat-value num", "{value}" }
                if let Some(hint) = hint {
                    span { class: "stat-delta", "{hint}" }
                }
            }
            if !spark.is_empty() {
                Sparkline { values: spark }
            }
        }
    }
}

#[component]
pub fn Avatar(name: String, #[props(default = false)] large: bool) -> Element {
    let initials: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    rsx! {
        span { class: if large { "avatar avatar-lg" } else { "avatar" }, "{initials}" }
    }
}

#[component]
pub fn Skeleton(
    #[props(default = 14)] height: u32,
    #[props(default)] width: Option<String>,
) -> Element {
    let width = width.unwrap_or_else(|| "100%".into());
    rsx! {
        div { class: "skeleton", style: "height:{height}px; width:{width}" }
    }
}

#[component]
pub fn EmptyState(
    title: String,
    #[props(default)] body: Option<String>,
    #[props(default)] action: Option<Element>,
) -> Element {
    rsx! {
        div { class: "empty",
            div { class: "empty-title", "{title}" }
            if let Some(body) = body {
                div { class: "small", "{body}" }
            }
            if let Some(action) = action { {action} }
        }
    }
}

// ------------------------------------------------------------------- forms

#[component]
pub fn Field(
    label: String,
    #[props(default)] hint: Option<String>,
    #[props(default)] error: Option<String>,
    #[props(default)] required: bool,
    children: Element,
) -> Element {
    rsx! {
        label { class: "field",
            span { class: "field-label",
                "{label}"
                if required { span { " *" } }
            }
            {children}
            if let Some(error) = error {
                span { class: "field-error", role: "alert", "{error}" }
            } else if let Some(hint) = hint {
                span { class: "field-hint", "{hint}" }
            }
        }
    }
}

#[component]
pub fn TextInput(
    value: String,
    #[props(default)] oninput: Option<EventHandler<String>>,
    #[props(default = "text".to_string())] kind: String,
    #[props(default)] placeholder: String,
    #[props(default)] name: String,
    #[props(default = false)] invalid: bool,
    #[props(default)] autocomplete: String,
) -> Element {
    rsx! {
        input {
            class: "input",
            r#type: kind,
            name,
            value,
            placeholder,
            autocomplete,
            "aria-invalid": invalid,
            oninput: move |event| {
                if let Some(handler) = oninput {
                    handler.call(event.value());
                }
            },
        }
    }
}

#[component]
pub fn SelectInput(
    value: String,
    options: Vec<(String, String)>,
    #[props(default)] onchange: Option<EventHandler<String>>,
) -> Element {
    rsx! {
        select {
            class: "select",
            value,
            onchange: move |event| {
                if let Some(handler) = onchange {
                    handler.call(event.value());
                }
            },
            for (option_value, label) in options {
                option { key: "{option_value}", value: "{option_value}", "{label}" }
            }
        }
    }
}

#[component]
pub fn TextArea(
    value: String,
    #[props(default)] oninput: Option<EventHandler<String>>,
    #[props(default)] placeholder: String,
) -> Element {
    rsx! {
        textarea {
            class: "textarea",
            value,
            placeholder,
            oninput: move |event| {
                if let Some(handler) = oninput {
                    handler.call(event.value());
                }
            },
        }
    }
}

// ------------------------------------------------------------------- modal

#[component]
pub fn Modal(
    title: String,
    #[props(default)] open: bool,
    onclose: EventHandler<()>,
    children: Element,
) -> Element {
    if !open {
        return rsx! {};
    }
    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| onclose.call(()),
            div {
                class: "modal",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{title}",
                tabindex: "-1",
                autofocus: true,
                onkeydown: move |event: KeyboardEvent| {
                    if event.key() == Key::Escape {
                        onclose.call(());
                    }
                },
                onclick: move |event| event.stop_propagation(),
                div { class: "modal-header",
                    h2 { "{title}" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        "aria-label": "Close",
                        onclick: move |_| onclose.call(()),
                        "✕"
                    }
                }
                {children}
            }
        }
    }
}

// ------------------------------------------------------------------- toast

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastMessage {
    pub id: u64,
    pub text: String,
    pub error: bool,
}

#[component]
pub fn ToastStack(messages: Vec<ToastMessage>, ondismiss: EventHandler<u64>) -> Element {
    rsx! {
        div { class: "toast-stack", "aria-live": "polite",
            for message in messages {
                div {
                    key: "{message.id}",
                    class: if message.error { "toast toast-error" } else { "toast" },
                    span { class: "spacer", "{message.text}" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        style: "color:inherit",
                        onclick: move |_| ondismiss.call(message.id),
                        "Dismiss"
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------- tabs

#[component]
pub fn Tabs(
    items: Vec<(String, String)>,
    active: String,
    onselect: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "tabs", role: "tablist",
            for (value, label) in items {
                button {
                    key: "{value}",
                    class: if value == active { "tab active" } else { "tab" },
                    role: "tab",
                    "aria-selected": if value == active { "true" } else { "false" },
                    onclick: {
                        let value = value.clone();
                        move |_| onselect.call(value.clone())
                    },
                    "{label}"
                }
            }
        }
    }
}

// ---------------------------------------------------------------- table shell

#[component]
pub fn Table(
    headers: Vec<String>,
    #[props(default)] toolbar: Option<Element>,
    #[props(default)] footer: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "table-wrap",
            if let Some(toolbar) = toolbar {
                div { class: "table-toolbar", {toolbar} }
            }
            table { class: "table",
                thead {
                    tr {
                        for header in headers {
                            th { scope: "col", "{header}" }
                        }
                    }
                }
                tbody { {children} }
            }
            if let Some(footer) = footer {
                {footer}
            }
        }
    }
}

// ---------------------------------------------------------------- charts

/// Inline SVG sparkline; no chart library needed.
#[component]
pub fn Sparkline(values: Vec<i64>) -> Element {
    let width = 220.0f64;
    let height = 36.0f64;
    let max = values.iter().copied().max().unwrap_or(1).max(1) as f64;
    let min = values.iter().copied().min().unwrap_or(0).min(0) as f64;
    let span = (max - min).max(1.0);
    let step = if values.len() > 1 {
        width / (values.len() - 1) as f64
    } else {
        0.0
    };
    let points: Vec<(f64, f64)> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let x = i as f64 * step;
            let y = height - ((*value as f64 - min) / span) * (height - 4.0) - 2.0;
            (x, y)
        })
        .collect();
    let line: String = points
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let area = if points.is_empty() {
        String::new()
    } else {
        format!("0,{height} {line} {width},{height}")
    };
    rsx! {
        svg { class: "sparkline", view_box: "0 0 {width} {height}", preserve_aspect_ratio: "none", "aria-hidden": "true",
            polyline { class: "area", points: "{area}", fill: "var(--accent-soft)" }
            polyline { class: "line", points: "{line}", fill: "none", stroke: "var(--accent)", stroke_width: "1.5" }
        }
    }
}

/// Simple accessible bar chart from (label, value) pairs.
#[component]
pub fn BarChart(data: Vec<(String, i64)>) -> Element {
    let max = data.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1) as f64;
    rsx! {
        div { class: "chart-bars", role: "img", "aria-label": "Bar chart",
            for (label, value) in data {
                div { key: "{label}", style: "flex:1; display:flex; flex-direction:column; justify-content:flex-end; height:100%",
                    div {
                        class: "chart-bar",
                        style: "height:{(value as f64 / max * 100.0).max(2.0):.0}%",
                        title: "{label}: {value}"
                    }
                    div { class: "chart-bar-label", "{label}" }
                }
            }
        }
    }
}

// ------------------------------------------------------------- command palette

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub id: String,
    pub label: String,
    pub group: String,
    pub hint: Option<String>,
}

#[component]
pub fn CommandPalette(
    open: bool,
    items: Vec<PaletteItem>,
    onselect: EventHandler<String>,
    onclose: EventHandler<()>,
) -> Element {
    let mut query = use_signal(String::new);
    if !open {
        return rsx! {};
    }
    let filtered: Vec<PaletteItem> = items
        .iter()
        .filter(|item| {
            let q = query().to_lowercase();
            q.is_empty()
                || item.label.to_lowercase().contains(&q)
                || item.group.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    rsx! {
        div {
            class: "palette-backdrop",
            onclick: move |_| onclose.call(()),
            div {
                class: "palette",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Command palette",
                onclick: move |event| event.stop_propagation(),
                input {
                    class: "palette-input",
                    autofocus: true,
                    placeholder: "Jump to a screen, student, receipt or action…",
                    value: "{query}",
                    oninput: move |event| query.set(event.value()),
                    onkeydown: move |event| {
                        if event.key() == Key::Escape {
                            onclose.call(());
                        }
                    },
                }
                div { class: "palette-list",
                    for item in filtered {
                        div {
                            key: "{item.id}",
                            class: "palette-item",
                            role: "option",
                            onclick: {
                                let id = item.id.clone();
                                move |_| onselect.call(id.clone())
                            },
                            span { "{item.label}" }
                            span { class: "muted xs", "{item.group}" }
                            if let Some(hint) = item.hint {
                                span { class: "kbd", "{hint}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_variants_have_distinct_classes() {
        assert_ne!(ButtonVariant::Primary.class(), ButtonVariant::Ghost.class());
        assert_eq!(ButtonVariant::default(), ButtonVariant::Secondary);
    }

    #[test]
    fn stylesheet_renders_without_hydration_markers() {
        let html = dioxus_ssr::render_element(rsx! { Stylesheet {} });
        assert!(html.contains(":root"));
        assert!(html.contains("--paper"));
        // Interpolated SSR text nodes get <!--node-id--> markers, which would
        // turn `:root` into an invalid selector and drop every design token.
        assert!(!html.contains("<!--"));
    }
}

// ------------------------------------------------------------- virtual table

/// Computes the visible row window for a virtualized list. Returns a
/// half-open range `[first, last)` with one overscan row on each side.
pub fn visible_range(
    scroll_top: f64,
    row_height: u32,
    viewport_height: u32,
    total_rows: usize,
) -> (usize, usize) {
    let row_height = row_height.max(1) as f64;
    if total_rows == 0 {
        return (0, 0);
    }
    let first_visible = (scroll_top.max(0.0) / row_height).floor() as usize;
    let visible_count = (viewport_height as f64 / row_height).ceil() as usize + 1;
    let first = first_visible.saturating_sub(1);
    let last = (first + visible_count + 2).min(total_rows);
    (first.min(total_rows), last)
}

/// Windowed table: only the visible rows are mounted, so 10k+ row datasets
/// scroll at a constant DOM size. Rows are plain text cells.
#[component]
pub fn VirtualTable(
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    #[props(default = 44)] row_height: u32,
    #[props(default = 520)] viewport_height: u32,
    #[props(default = "".to_string())] empty_label: String,
) -> Element {
    let mut scroll_top = use_signal(|| 0.0f64);
    let total = rows.len();
    let (first, last) = visible_range(scroll_top(), row_height, viewport_height, total);
    let template = format!(
        "grid-template-columns: repeat({}, minmax(0, 1fr));",
        headers.len().max(1)
    );
    if total == 0 {
        let label = if empty_label.is_empty() {
            "No records".to_string()
        } else {
            empty_label.clone()
        };
        return rsx! {
            div { class: "empty",
                div { class: "empty-title", "{label}" }
            }
        };
    }
    let total_height = total * row_height as usize;
    rsx! {
        div { class: "table-wrap",
            div { class: "virtual-head", style: "{template}",
                for header in headers {
                    div { key: "{header}", class: "virtual-th", "{header}" }
                }
            }
            div {
                style: "height:{viewport_height}px; overflow:auto; contain: strict;",
                onscroll: move |event: ScrollEvent| scroll_top.set(event.scroll_top()),
                div { style: "height:{total_height}px; position:relative;",
                    for (index, row) in rows.iter().enumerate().skip(first).take(last.saturating_sub(first)) {
                        div {
                            key: "{index}",
                            class: "virtual-row",
                            style: "position:absolute; left:0; right:0; top:calc({row_height}px * {index}); height:{row_height}px; display:grid; {template}; align-items:center;",
                            for (cell_index, cell) in row.iter().enumerate() {
                                div { key: "{cell_index}", class: "virtual-td truncate", "{cell}" }
                            }
                        }
                    }
                }
            }
            div { class: "pagination",
                span { "{total} rows · windowed rendering" }
            }
        }
    }
}

#[cfg(test)]
mod virtual_tests {
    use super::visible_range;

    #[test]
    fn window_is_bounded_for_ten_thousand_rows() {
        let (first, last) = visible_range(0.0, 44, 520, 10_000);
        assert_eq!(first, 0);
        assert!(last <= 16, "only a screenful is mounted, got {last}");
    }

    #[test]
    fn window_follows_scroll_position() {
        let (first, last) = visible_range(44.0 * 5_000.0, 44, 520, 10_000);
        assert!(first >= 4_998);
        assert!(last - first <= 16);
    }

    #[test]
    fn window_clamps_at_the_edges() {
        assert_eq!(visible_range(0.0, 44, 520, 0), (0, 0));
        let (first, last) = visible_range(1_000_000.0, 44, 520, 100);
        assert!(first <= 100);
        assert_eq!(last, 100);
    }

    #[test]
    fn zero_row_height_does_not_panic() {
        let (first, last) = visible_range(10.0, 0, 520, 100);
        assert!(first < last);
    }
}
