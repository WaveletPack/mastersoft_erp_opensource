//! CampusRS design system: "Ink & Paper".
//!
//! Small, accessible Dioxus components built on semantic HTML, styled by
//! `assets/main.css`. No icon fonts (inline SVG only), no CSS-in-JS.

pub mod tokens;

use dioxus::prelude::*;

/// Inline SVG icon set. Icons are 24x24 stroke paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconName {
    #[default]
    Dot,
    Dashboard,
    Students,
    Admissions,
    Fees,
    Attendance,
    Timetable,
    Exams,
    Results,
    Library,
    Hostel,
    Transport,
    Lms,
    Placement,
    Hr,
    Payroll,
    Reports,
    Notifications,
    Settings,
    Audit,
    Helpdesk,
    Events,
    Alumni,
    Inventory,
    Obe,
    OnlineExam,
    Accreditation,
    Users,
    Roles,
    Menu,
    Search,
    Close,
    Plus,
    ChevronRight,
    ChevronLeft,
    Download,
    Upload,
    Check,
    Warning,
    Logout,
    Sun,
    Moon,
    Wifi,
    WifiOff,
    Clock,
    Print,
    Edit,
    Trash,
    Filter,
    Refresh,
    Command,
    Lock,
    Shield,
    Book,
    Money,
    Calendar,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Mail,
    Phone,
    IdCard,
    Sparkle,
}

impl IconName {
    pub fn path(self) -> &'static str {
        match self {
            IconName::Dot => "M12 12h.01",
            IconName::Dashboard => "M4 4h7v7H4zM13 4h7v4h-7zM13 10h7v10h-7zM4 13h7v7H4z",
            IconName::Students => "M17 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75",
            IconName::Admissions => "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1zM8 12h8M8 16h5",
            IconName::Fees => "M2 7h20v10H2zM12 14a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM5 10h.01M19 14h.01",
            IconName::Attendance => "M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11",
            IconName::Timetable => "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            IconName::Exams => "M4 19.5A2.5 2.5 0 0 1 6.5 17H20M4 19.5A2.5 2.5 0 0 0 6.5 22H20V2H6.5A2.5 2.5 0 0 0 4 4.5zM8 7h8M8 11h5",
            IconName::Results => "M3 3v18h18M7 16l4-5 4 3 5-7",
            IconName::Library => "M4 19.5A2.5 2.5 0 0 1 6.5 17H20M4 19.5A2.5 2.5 0 0 0 6.5 22H20V2H6.5A2.5 2.5 0 0 0 4 4.5zM9 7h7",
            IconName::Hostel => "M3 21h18M5 21V7l7-4 7 4v14M9 9h.01M15 9h.01M9 13h.01M15 13h.01M10 21v-4h4v4",
            IconName::Transport => "M5 17h14M5 17a2 2 0 1 0 4 0M15 17a2 2 0 1 0 4 0M3 13V6a2 2 0 0 1 2-2h11l3 4v5M3 13h18",
            IconName::Lms => "M12 3 2 8l10 5 10-5-10-5zM2 16l10 5 10-5M2 12l10 5 10-5",
            IconName::Placement => "M20 7H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2zM16 21V5a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16",
            IconName::Hr => "M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
            IconName::Payroll => "M12 1v22M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
            IconName::Reports => "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h5",
            IconName::Notifications => "M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9M13.73 21a2 2 0 0 1-3.46 0",
            IconName::Settings => "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
            IconName::Audit => "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M9 15l2 2 4-4",
            IconName::Helpdesk => "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z",
            IconName::Events => "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            IconName::Alumni => "M22 10 12 5 2 10l10 5 10-5zM6 12v5c0 1 2.7 3 6 3s6-2 6-3v-5",
            IconName::Inventory => "M21 8V21H3V8M1 3h22v5H1zM10 12h4",
            IconName::Obe => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM22 12h-4M6 12H2M12 6V2M12 22v-4M12 14a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
            IconName::OnlineExam => "M2 3h20v14H2zM8 21h8M12 17v4M7 8l2 2 3-3",
            IconName::Accreditation => "M12 15a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM8.2 13.9 7 23l5-3 5 3-1.2-9.1",
            IconName::Users => "M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM23 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75",
            IconName::Roles => "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10zM9 12l2 2 4-4",
            IconName::Menu => "M3 12h18M3 6h18M3 18h18",
            IconName::Search => "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.35-4.35",
            IconName::Close => "M18 6 6 18M6 6l12 12",
            IconName::Plus => "M12 5v14M5 12h14",
            IconName::ChevronRight => "m9 18 6-6-6-6",
            IconName::ChevronLeft => "m15 18-6-6 6-6",
            IconName::Download => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
            IconName::Upload => "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12",
            IconName::Check => "M20 6 9 17l-5-5",
            IconName::Warning => "M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01",
            IconName::Logout => "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9",
            IconName::Sun => "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10zM12 1v2M12 21v2M4.2 4.2l1.4 1.4M18.4 18.4l1.4 1.4M1 12h2M21 12h2M4.2 19.8l1.4-1.4M18.4 5.6l1.4-1.4",
            IconName::Moon => "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z",
            IconName::Wifi => "M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 20 0M12 20h.01",
            IconName::WifiOff => "M1 1l22 22M16.7 11.7A10 10 0 0 1 19 12.5M5 12.5a10 10 0 0 1 5.2-2.7M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 4.6-2.9M12 20h.01",
            IconName::Clock => "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 6v6l4 2",
            IconName::Print => "M6 9V2h12v7M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2M6 14h12v8H6z",
            IconName::Edit => "M17 3a2.8 2.8 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5z",
            IconName::Trash => "M3 6h18M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6",
            IconName::Filter => "M22 3H2l8 9.5V19l4 2v-8.5z",
            IconName::Refresh => "M23 4v6h-6M1 20v-6h6M3.5 9a9 9 0 0 1 14.9-3.4L23 10M1 14l4.6 4.4A9 9 0 0 0 20.5 15",
            IconName::Command => "M18 3a3 3 0 0 0-3 3v12a3 3 0 0 0 3 3 3 3 0 0 0 3-3 3 3 0 0 0-3-3H6a3 3 0 0 0-3 3 3 3 0 0 0 3 3 3 3 0 0 0 3-3V6a3 3 0 0 0-3-3 3 3 0 0 0-3 3 3 3 0 0 0 3 3h12a3 3 0 0 0 3-3 3 3 0 0 0-3-3z",
            IconName::Lock => "M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4",
            IconName::Shield => "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z",
            IconName::Book => "M4 19.5A2.5 2.5 0 0 1 6.5 17H20M4 19.5A2.5 2.5 0 0 0 6.5 22H20V2H6.5A2.5 2.5 0 0 0 4 4.5z",
            IconName::Money => "M12 1v22M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
            IconName::Calendar => "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            IconName::ArrowRight => "M5 12h14M12 5l7 7-7 7",
            IconName::ArrowUp => "M12 19V5M5 12l7-7 7 7",
            IconName::ArrowDown => "M12 5v14M19 12l-7 7-7-7",
            IconName::Mail => "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM22 6l-10 7L2 6",
            IconName::Phone => "M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3.1 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2.1 4.2 2 2 0 0 1 4.1 2h3a2 2 0 0 1 2 1.7c.1 1 .4 1.9.7 2.8a2 2 0 0 1-.4 2.1L8.1 9.9a16 16 0 0 0 6 6l1.3-1.3a2 2 0 0 1 2.1-.4c.9.3 1.8.6 2.8.7a2 2 0 0 1 1.7 2z",
            IconName::IdCard => "M2 5h20v14H2zM7 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM14 9h5M14 12h5M14 15h3",
            IconName::Sparkle => "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9zM19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z",
        }
    }
}

#[component]
pub fn Icon(name: IconName, #[props(default = 18)] size: u32) -> Element {
    rsx! {
        svg {
            class: "icon",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: name.path() }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Secondary,
    Primary,
    Ghost,
    Danger,
}

impl ButtonVariant {
    pub fn class(self) -> &'static str {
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
    #[props(default)] kind: Option<String>,
    onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let mut class = variant.class().to_string();
    if small {
        class.push_str(" btn-sm");
    }
    rsx! {
        button {
            class,
            r#type: kind.clone().unwrap_or_else(|| "button".to_string()),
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
    icon: IconName,
    label: String,
    onclick: Option<EventHandler<MouseEvent>>,
    #[props(default)] active: bool,
) -> Element {
    rsx! {
        button {
            class: if active { "btn btn-icon btn-primary" } else { "btn btn-icon btn-ghost" },
            r#type: "button",
            title: "{label}",
            "aria-label": "{label}",
            onclick: move |event| {
                if let Some(handler) = onclick {
                    handler.call(event);
                }
            },
            Icon { name: icon }
        }
    }
}

#[component]
pub fn Badge(
    #[props(default = "".to_string())] tone: String,
    children: Element,
) -> Element {
    rsx! {
        span { class: "badge {tone}", {children} }
    }
}

#[component]
pub fn Card(
    #[props(default)] title: Option<String>,
    #[props(default)] actions: Option<Element>,
    #[props(default = "".to_string())] class: String,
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
pub fn Stat(
    label: String,
    value: String,
    #[props(default)] hint: Option<String>,
    #[props(default)] trend: Option<(String, bool)>,
) -> Element {
    rsx! {
        div { class: "stat",
            span { class: "stat-label", "{label}" }
            span { class: "stat-value", "{value}" }
            if let Some((text, up)) = trend {
                span { class: if up { "stat-delta up" } else { "stat-delta down" }, "{text}" }
            } else if let Some(hint) = hint {
                span { class: "stat-delta", "{hint}" }
            }
        }
    }
}

#[component]
pub fn Field(
    label: String,
    #[props(default)] error: Option<String>,
    #[props(default)] hint: Option<String>,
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
    #[props(default)] value: String,
    #[props(default)] placeholder: String,
    #[props(default)] kind: String,
    #[props(default)] name: String,
    #[props(default)] autocomplete: String,
    #[props(default)] invalid: bool,
    #[props(default)] disabled: bool,
    on_input: Option<EventHandler<String>>,
) -> Element {
    rsx! {
        input {
            class: "input",
            r#type: if kind.is_empty() { "text" } else { kind.as_str() },
            name,
            value,
            placeholder,
            autocomplete,
            disabled,
            "aria-invalid": invalid,
            oninput: move |event| {
                if let Some(handler) = on_input {
                    handler.call(event.value());
                }
            }
        }
    }
}

#[component]
pub fn SelectInput(
    value: String,
    options: Vec<(String, String)>,
    #[props(default)] placeholder: Option<String>,
    on_change: Option<EventHandler<String>>,
) -> Element {
    rsx! {
        select {
            class: "select",
            value: "{value}",
            onchange: move |event| {
                if let Some(handler) = on_change {
                    handler.call(event.value());
                }
            },
            if let Some(placeholder) = placeholder {
                option { value: "", "{placeholder}" }
            }
            for (value, label) in options {
                option { value: "{value}", selected: value == value, "{label}" }
            }
        }
    }
}

#[component]
pub fn TextArea(
    #[props(default)] value: String,
    #[props(default)] placeholder: String,
    #[props(default = 4)] rows: u32,
    on_input: Option<EventHandler<String>>,
) -> Element {
    rsx! {
        textarea {
            class: "textarea",
            rows: "{rows}",
            placeholder,
            oninput: move |event| {
                if let Some(handler) = on_input {
                    handler.call(event.value());
                }
            },
            "{value}"
        }
    }
}

#[component]
pub fn EmptyState(
    title: String,
    #[props(default)] description: Option<String>,
    #[props(default)] action: Option<Element>,
    #[props(default = IconName::Dot)] icon: IconName,
) -> Element {
    rsx! {
        div { class: "empty",
            Icon { name: icon, size: 28 }
            div { class: "empty-title", "{title}" }
            if let Some(description) = description {
                p { class: "small muted", "{description}" }
            }
            if let Some(action) = action { {action} }
        }
    }
}

#[component]
pub fn Skeleton(#[props(default = 16)] height: u32, #[props(default)] width: Option<String>) -> Element {
    rsx! {
        div {
            class: "skeleton",
            style: "height:{height}px;width:{width.unwrap_or_else(|| \"100%\".into())}"
        }
    }
}

#[component]
pub fn Modal(
    title: String,
    on_close: EventHandler<()>,
    children: Element,
    #[props(default)] footer: Option<Element>,
) -> Element {
    rsx! {
        div {
            class: "modal-backdrop",
            role: "presentation",
            onclick: move |_| on_close.call(()),
            div {
                class: "modal",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{title}",
                onclick: move |event| event.stop_propagation(),
                header { class: "modal-header",
                    h2 { "{title}" }
                    IconButton { icon: IconName::Close, label: "Close", onclick: move |_| on_close.call(()) }
                }
                {children}
                if let Some(footer) = footer {
                    div { class: "row", style: "margin-top:16px;justify-content:flex-end", {footer} }
                }
            }
        }
    }
}

#[component]
pub fn ToastStack(toasts: Vec<(u64, String, bool)>, on_dismiss: EventHandler<u64>) -> Element {
    rsx! {
        div { class: "toast-stack", role: "status", "aria-live": "polite",
            for (id, message, is_error) in toasts {
                div {
                    key: "{id}",
                    class: if is_error { "toast toast-error" } else { "toast" },
                    span { class: "spacer", "{message}" }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        onclick: move |_| on_dismiss.call(id),
                        Icon { name: IconName::Close, size: 14 }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Pagination(
    page: i64,
    #[props(default)] total: Option<i64>,
    has_prev: bool,
    has_next: bool,
    on_prev: EventHandler<()>,
    on_next: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "pagination",
            span { "Page {page}" }
            if let Some(total) = total {
                span { class: "muted", "· {total} records" }
            }
            span { class: "spacer" }
            Button { small: true, disabled: !has_prev, onclick: move |_| on_prev.call(()), "Previous" }
            Button { small: true, disabled: !has_next, onclick: move |_| on_next.call(()), "Next" }
        }
    }
}

#[component]
pub fn Tabs(
    items: Vec<(String, String)>,
    active: String,
    on_select: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "tabs", role: "tablist",
            for (value, label) in items {
                button {
                    key: "{value}",
                    r#type: "button",
                    role: "tab",
                    class: if value == active { "tab active" } else { "tab" },
                    "aria-selected": value == active,
                    onclick: {
                        let value = value.clone();
                        move |_| on_select.call(value.clone())
                    },
                    "{label}"
                }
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

/// Inline SVG sparkline for bento tiles.
#[component]
pub fn Sparkline(values: Vec<i64>, #[props(default = 100)] width: i64, #[props(default = 36)] height: i64) -> Element {
    let path = sparkline_path(&values, width, height);
    rsx! {
        svg { class: "sparkline", view_box: "0 0 {width} {height}", preserve_aspect_ratio: "none", "aria-hidden": "true",
            path { class: "area", d: "{path.1}" }
            path { class: "line", d: "{path.0}" }
        }
    }
}

/// Returns (line path, area path).
pub fn sparkline_path(values: &[i64], width: i64, height: i64) -> (String, String) {
    if values.is_empty() {
        return (String::new(), String::new());
    }
    let min = *values.iter().min().unwrap_or(&0);
    let max = *values.iter().max().unwrap_or(&0);
    let range = (max - min).max(1);
    let step = if values.len() > 1 {
        (width as f64) / ((values.len() - 1) as f64)
    } else {
        0.0
    };
    let points: Vec<(f64, f64)> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let x = i as f64 * step;
            let y = (height as f64) - (((*value - min) as f64) / (range as f64)) * (height as f64 - 4.0) - 2.0;
            (x, y)
        })
        .collect();
    let mut line = format!("M{:.1},{:.1}", points[0].0, points[0].1);
    for (x, y) in points.iter().skip(1) {
        line.push_str(&format!(" L{x:.1},{y:.1}"));
    }
    let area = format!(
        "{line} L{:.1},{height} L0,{height} Z",
        points.last().map(|p| p.0).unwrap_or(0.0)
    );
    (line, area)
}

/// Accessible inline bar chart.
#[component]
pub fn BarChart(data: Vec<(String, i64)>) -> Element {
    let max = data.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1);
    rsx! {
        div { class: "chart-bars", role: "img", "aria-label": "Bar chart",
            for (label, value) in data {
                div { key: "{label}", style: "flex:1;display:flex;flex-direction:column;justify-content:flex-end;height:100%",
                    div {
                        class: "chart-bar",
                        style: "height:{max((value * 100 / max) as i64, 2)}%",
                        title: "{label}: {value}"
                    }
                    div { class: "chart-bar-label", "{label}" }
                }
            }
        }
    }
}

/// Accessible progress bar.
#[component]
pub fn ProgressBar(value: i64, #[props(default = 100)] max: i64, #[props(default)] label: Option<String>) -> Element {
    let pct = if max <= 0 { 0 } else { (value.clamp(0, max) * 100 / max) };
    rsx! {
        div {
            role: "progressbar",
            "aria-valuenow": "{value}",
            "aria-valuemin": "0",
            "aria-valuemax": "{max}",
            if let Some(label) = &label { "aria-label": "{label}" },
            style: "height:8px;border:1px solid var(--rule);border-radius:999px;overflow:hidden;background:var(--paper-sunken)",
            div { style: "height:100%;width:{pct}%;background:var(--accent)" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparkline_handles_edge_cases() {
        assert_eq!(sparkline_path(&[], 100, 36), (String::new(), String::new()));
        let (line, area) = sparkline_path(&[5], 100, 36);
        assert!(line.starts_with("M0.0"));
        assert!(area.ends_with("Z"));
        let (line, _) = sparkline_path(&[1, 2, 3], 100, 36);
        assert_eq!(line.matches('L').count(), 2);
    }

    #[test]
    fn icon_paths_are_non_empty() {
        for name in [
            IconName::Dashboard,
            IconName::Students,
            IconName::Fees,
            IconName::Exams,
        ] {
            assert!(!name.path().is_empty());
        }
    }
}
