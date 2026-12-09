//! CampusRS application shell, routing and screens.

#![allow(non_snake_case)] // Dioxus components are PascalCase
#![allow(unreachable_code)] // generated router code

pub mod i18n;

use api::{
    AccreditationDataItem, AccreditationFrameworkItem, HostelAllotmentItem, HostelBedItem,
    HostelRoomItem, HostelVisitorInput, HostelVisitorItem, ImportReport, LibraryBookItem,
    LibraryLoanItem, SavedReport, SetupRow, TransportAllocationItem, TransportRouteItem,
    TransportStopItem,
};
use api::{
    AdmissionCycleItem, ApplicantItem, AttendanceSessionItem, AuditItem, CollectPaymentInput,
    CreateUserInput, DashboardSummary, DuesSummaryView, ExamEventItem, InvoiceListItem,
    ListResponse, LoginRequest, MarkRosterItem, NewStudentInput, NotificationItem, PaymentListItem,
    Receipt, ResultListItem, RoleListItem, RosterItem, SessionListEntry, SessionUser,
    StudentDetail as StudentDetailDto, StudentListItem, StudentQuery, UserListItem,
};
use api::{AttemptView, OnlineExamItem, QuestionBankItem};
use api::{
    HelpdeskMessageItem, HelpdeskTicketDetail, HelpdeskTicketItem, PayrollRunItem, PayslipItem,
    PlacementApplicationItem, PlacementDriveItem,
};
use api::{ObeAttainmentItem, ObeMappingItem, ObeOutcomeSet, ObePoAttainmentItem};
use campus_domain::Money;
use campus_ui as ui;
use dioxus::prelude::*;

use i18n::{Locale, t};

// ---------------------------------------------------------------------------
// Session context
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::large_enum_variant)]
pub enum SessionState {
    Loading,
    // Render the sign-in screen immediately (including during SSR); the
    // session check upgrades to the shell when a cookie is present.
    #[default]
    SignedOut,
    SignedIn(SessionUser),
}

#[derive(Clone, Copy)]
struct SessionCtx(Signal<SessionState>);

#[derive(Clone, Copy)]
struct Prefs {
    theme: Signal<bool>, // true = dark
    dense: Signal<bool>,
    /// Low-power mode: no non-essential animation and smaller list pages.
    lite: Signal<bool>,
    locale: Signal<Locale>,
}

impl Prefs {
    fn theme(&self) -> bool {
        (self.theme)()
    }

    fn dense(&self) -> bool {
        (self.dense)()
    }

    fn lite(&self) -> bool {
        (self.lite)()
    }
}

fn use_session() -> Signal<SessionState> {
    use_context::<SessionCtx>().0
}

fn use_prefs() -> Prefs {
    use_context::<Prefs>()
}

// ---------------------------------------------------------------------------
// Root
// ---------------------------------------------------------------------------

#[allow(non_snake_case)]
pub fn App() -> Element {
    let session = use_signal(SessionState::default);
    let theme = use_signal(|| false);
    let dense = use_signal(|| false);
    let lite = use_signal(|| false);
    let locale = use_signal(|| Locale::En);
    use_context_provider(|| SessionCtx(session));
    use_context_provider(|| Prefs {
        theme,
        dense,
        lite,
        locale,
    });

    use_effect(move || {
        spawn(async move {
            let mut session = session;
            match api::current_user().await {
                Ok(Some(user)) => session.set(SessionState::SignedIn(user)),
                _ => session.set(SessionState::SignedOut),
            }
        });
    });

    // Lite mode turns itself on for constrained devices or Save-Data; the
    // user can still toggle it.
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(
                "const memory = navigator.deviceMemory || 8;\n\
                 const cores = navigator.hardwareConcurrency || 8;\n\
                 const saveData = !!(navigator.connection && navigator.connection.saveData);\n\
                 const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;\n\
                 dioxus.send(saveData || memory <= 2 || cores <= 2 || reduced ? 'true' : 'false');",
            );
            if let Ok(value) = eval.recv::<String>().await {
                if value == "true" {
                    let mut lite = lite;
                    lite.set(true);
                }
            }
        });
    });

    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        spawn(async move {
            let _ = dioxus::document::eval(
                "if ('serviceWorker' in navigator) { navigator.serviceWorker.register('/sw.js').catch(console.error); }",
            )
            .await;
        });
    });

    let current = session();
    let body = match current {
        SessionState::Loading => rsx! {
            div { class: "app-boot",
                div { class: "boot-mark", "C" }
                div { "Loading CampusRS…" }
            }
        },
        // The router also serves public routes (application form); the
        // shell shows the login screen for everything else when signed out.
        SessionState::SignedOut | SessionState::SignedIn(_) => rsx! { Router::<Route> {} },
    };

    rsx! {
        ui::Stylesheet {}
        div {
            "data-theme": if theme() { "dark" } else { "light" },
            "data-density": if dense() { "compact" } else { "comfortable" },
            "data-lite": if lite() { "true" } else { "false" },
            dir: locale().direction(),
            {body}
        }
    }
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

#[component]
fn LoginScreen() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut session = use_session();
    let mut email = use_signal(|| "admin@demo.campusrs.test".to_string());
    let mut password = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let request = LoginRequest {
                email: email(),
                password: password(),
                totp_code: None,
                remember_me: true,
            };
            match api::login(request).await {
                Ok(user) => session.set(SessionState::SignedIn(user)),
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "login-page",
            div { class: "login-card",
                div { class: "login-brand",
                    div { class: "rail-mark", "C" }
                    div {
                        div { style: "font-weight:700;letter-spacing:-0.03em", "CampusRS" }
                        div { class: "xs muted", "Ink & Paper Education ERP" }
                    }
                }
                h1 { class: "login-title", {t(locale, "Sign in")} }
                p { class: "login-sub", "Use your institution account to continue." }
                form { class: "login-form", onsubmit: submit,
                    ui::Field { label: t(locale, "Email").to_string(), required: true,
                        ui::TextInput {
                            value: "{email}",
                            kind: "email",
                            autocomplete: "username",
                            oninput: move |value| email.set(value),
                        }
                    }
                    ui::Field { label: t(locale, "Password").to_string(), required: true,
                        ui::TextInput {
                            value: "{password}",
                            kind: "password",
                            autocomplete: "current-password",
                            oninput: move |value| password.set(value),
                        }
                    }
                    if let Some(message) = error() {
                        div { class: "badge badge-danger", role: "alert", "{message}" }
                    }
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(),
                        {if busy() { "Signing in…" } else { t(locale, "Sign in") }}
                    }
                }
                Link { to: Route::Apply {}, class: "btn btn-ghost", style: "margin-top:8px",
                    {t(locale, "Apply for admission")}
                }
                Link { to: Route::Opac {}, class: "btn btn-ghost", style: "margin-top:8px",
                    {t(locale, "Library catalogue")}
                }
                div { class: "login-hint",
                    div { style: "font-weight:600;color:var(--ink-soft);margin-bottom:4px", "Demo accounts · password Campus@123" }
                    div { "admin · registrar · accountant · exam · hod · faculty · librarian · warden · transport · hr · student · parent · applicant" }
                    div { "@demo.campusrs.test" }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------

#[derive(Routable, Clone, PartialEq, Debug)]
#[allow(clippy::unreachable)]
#[rustfmt::skip]
pub enum Route {
    /// Public admission application form (no account required).
    #[route("/apply")]
    Apply {},
    /// Public password reset form (the token comes from an administrator).
    #[route("/reset/:token")]
    Reset { token: String },
    /// Public library catalogue.
    #[route("/opac")]
    Opac {},
    #[layout(Shell)]
    #[route("/")]
    Dashboard {},
    #[route("/students")]
    Students {},
    #[route("/students/:id")]
    StudentDetail { id: String },
    #[route("/fees")]
    Fees {},
    #[route("/attendance")]
    Attendance {},
    #[route("/timetable")]
    Timetable {},
    #[route("/exams")]
    Exams {},
    #[route("/question-papers")]
    QuestionPapers {},
    #[route("/results")]
    Results {},
    #[route("/roles")]
    Roles {},
    #[route("/users")]
    Users {},
    #[route("/reports")]
    Reports {},
    #[route("/setup")]
    Setup {},
    #[route("/library")]
    Library {},
    #[route("/lms")]
    Lms {},
    #[route("/events")]
    Events {},
    #[route("/inventory")]
    Inventory {},
    #[route("/hostel")]
    Hostel {},
    #[route("/transport")]
    Transport {},
    #[route("/payroll")]
    Payroll {},
    #[route("/hr")]
    Hr {},
    #[route("/helpdesk")]
    Helpdesk {},
    #[route("/placement")]
    Placement {},
    #[route("/accreditation")]
    Accreditation {},
    #[route("/obe")]
    Obe {},
    #[route("/online-exams")]
    OnlineExams {},
    #[route("/admissions")]
    Admissions {},
    #[route("/notifications")]
    Notifications {},
    #[route("/audit")]
    Audit {},
    #[route("/settings")]
    Settings {},
    #[route("/m/:module")]
    ModulePage { module: String },
    #[route("/:..segments")]
    NotFound { segments: Vec<String> },
}

#[derive(Clone, PartialEq)]
struct NavItem {
    label: &'static str,
    route: Route,
    permission: &'static str,
    glyph: &'static str,
}

#[derive(Clone, PartialEq)]
struct NavGroup {
    label: &'static str,
    items: Vec<NavItem>,
}

fn nav_groups() -> Vec<NavGroup> {
    vec![
        NavGroup {
            label: "Overview",
            items: vec![
                NavItem {
                    label: "Dashboard",
                    route: Route::Dashboard {},
                    permission: "dashboard:view",
                    glyph: "▦",
                },
                NavItem {
                    label: "Notifications",
                    route: Route::Notifications {},
                    permission: "notifications:view",
                    glyph: "✉",
                },
            ],
        },
        NavGroup {
            label: "Academics",
            items: vec![
                NavItem {
                    label: "Students",
                    route: Route::Students {},
                    permission: "students:view",
                    glyph: "◉",
                },
                NavItem {
                    label: "Admissions",
                    route: Route::Admissions {},
                    permission: "admissions:view",
                    glyph: "✚",
                },
                NavItem {
                    label: "Attendance",
                    route: Route::Attendance {},
                    permission: "attendance:view",
                    glyph: "✓",
                },
                NavItem {
                    label: "Timetable",
                    route: Route::Timetable {},
                    permission: "timetable:view",
                    glyph: "▤",
                },
                NavItem {
                    label: "Exams",
                    route: Route::Exams {},
                    permission: "exams:view",
                    glyph: "✎",
                },
                NavItem {
                    label: "Question papers",
                    route: Route::QuestionPapers {},
                    permission: "question_papers:view",
                    glyph: "❐",
                },
                NavItem {
                    label: "Results",
                    route: Route::Results {},
                    permission: "results:view",
                    glyph: "◈",
                },
            ],
        },
        NavGroup {
            label: "Finance",
            items: vec![
                NavItem {
                    label: "Fees",
                    route: Route::Fees {},
                    permission: "fees:view",
                    glyph: "₹",
                },
                NavItem {
                    label: "Payroll",
                    route: Route::Payroll {},
                    permission: "payroll:view",
                    glyph: "≡",
                },
            ],
        },
        NavGroup {
            label: "Campus",
            items: vec![
                NavItem {
                    label: "Library",
                    route: Route::Library {},
                    permission: "library:view",
                    glyph: "▤",
                },
                NavItem {
                    label: "Hostel",
                    route: Route::Hostel {},
                    permission: "hostel:view",
                    glyph: "⌂",
                },
                NavItem {
                    label: "Transport",
                    route: Route::Transport {},
                    permission: "transport:view",
                    glyph: "⇄",
                },
                NavItem {
                    label: "Events",
                    route: Route::Events {},
                    permission: "events:view",
                    glyph: "◷",
                },
                NavItem {
                    label: "Helpdesk",
                    route: Route::Helpdesk {},
                    permission: "helpdesk:view",
                    glyph: "?",
                },
                NavItem {
                    label: "Inventory",
                    route: Route::Inventory {},
                    permission: "inventory:view",
                    glyph: "▣",
                },
            ],
        },
        NavGroup {
            label: "Learning",
            items: vec![
                NavItem {
                    label: "LMS",
                    route: Route::Lms {},
                    permission: "lms:view",
                    glyph: "◇",
                },
                NavItem {
                    label: "Placement",
                    route: Route::Placement {},
                    permission: "placement:view",
                    glyph: "▥",
                },
                NavItem {
                    label: "OBE",
                    route: Route::Obe {},
                    permission: "obe:view",
                    glyph: "◎",
                },
                NavItem {
                    label: "Online exams",
                    route: Route::OnlineExams {},
                    permission: "online_exams:view",
                    glyph: "▭",
                },
                NavItem {
                    label: "Accreditation",
                    route: Route::Accreditation {},
                    permission: "accreditation:view",
                    glyph: "✪",
                },
            ],
        },
        NavGroup {
            label: "People & system",
            items: vec![
                NavItem {
                    label: "HR",
                    route: Route::Hr {},
                    permission: "hr:view",
                    glyph: "♟",
                },
                NavItem {
                    label: "Users",
                    route: Route::Users {},
                    permission: "users:view",
                    glyph: "☺",
                },
                NavItem {
                    label: "Roles",
                    route: Route::Roles {},
                    permission: "roles:view",
                    glyph: "⚿",
                },
                NavItem {
                    label: "Reports",
                    route: Route::Reports {},
                    permission: "reports:view",
                    glyph: "▤",
                },
                NavItem {
                    label: "Audit log",
                    route: Route::Audit {},
                    permission: "audit:view",
                    glyph: "⌕",
                },
                NavItem {
                    label: "Settings",
                    route: Route::Settings {},
                    permission: "settings:view",
                    glyph: "⚙",
                },
            ],
        },
    ]
}

fn permitted_groups(user: &SessionUser) -> Vec<NavGroup> {
    nav_groups()
        .into_iter()
        .map(|group| NavGroup {
            label: group.label,
            items: group
                .items
                .into_iter()
                .filter(|item| user.can(item.permission))
                .collect(),
        })
        .filter(|group| !group.items.is_empty())
        .collect()
}

/// Public admission application form. Resolves the tenant from its
/// institution code, so no account or session is needed.
#[component]
fn Apply() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut institution_code = use_signal(String::new);
    let mut cycles = use_signal(|| None::<Vec<api::PublicAdmissionCycle>>);
    let mut fields = use_signal(Vec::<api::ApplicationFieldItem>::new);
    let mut answers = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut cycle = use_signal(String::new);
    let mut full_name = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut category = use_signal(|| "general".to_string());
    let mut statement = use_signal(String::new);
    let mut application_no = use_signal(|| None::<String>);
    let mut submitted_email = use_signal(String::new);
    let mut upload_kind = use_signal(|| "marksheet".to_string());
    let mut upload_file = use_signal(|| None::<(String, Vec<u8>)>);
    let mut uploaded = use_signal(Vec::<api::ApplicantDocumentItem>::new);
    let mut upload_revision = use_signal(|| 0u64);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let idempotency_key = use_signal(|| uuid::Uuid::new_v4().to_string());

    let load_cycles = move |_| {
        let code = institution_code();
        error.set(None);
        spawn(async move {
            match api::public_admission_cycles(code.clone()).await {
                Ok(rows) => {
                    if let Some(first) = rows.first() {
                        cycle.set(first.id.clone());
                    }
                    cycles.set(Some(rows));
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::public_application_fields(code).await {
                Ok(list) => fields.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    // Reload the applicant's documents whenever an upload succeeds.
    use_effect(move || {
        let _ = upload_revision();
        let Some(number) = application_no() else {
            return;
        };
        let code = institution_code();
        let applicant_email = submitted_email();
        spawn(async move {
            match api::public_applicant_documents(code, number, applicant_email).await {
                Ok(list) => uploaded.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let input = api::PublicApplicationInput {
                institution_code: institution_code(),
                cycle_id: cycle(),
                full_name: full_name(),
                email: email(),
                phone: (!phone().is_empty()).then_some(phone()),
                category: category(),
                statement: (!statement().is_empty()).then_some(statement()),
                idempotency_key: Some(idempotency_key()),
                custom_fields: answers().into_iter().collect(),
            };
            match api::public_admission_apply(input).await {
                Ok(number) => {
                    submitted_email.set(email());
                    application_no.set(Some(number));
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    let upload = move |_| {
        let Some((file_name, bytes)) = upload_file() else {
            error.set(Some("Choose a file first".into()));
            return;
        };
        let Some(number) = application_no() else {
            return;
        };
        let code = institution_code();
        let applicant_email = submitted_email();
        let kind = upload_kind();
        let data = base64_bytes(&bytes);
        error.set(None);
        spawn(async move {
            match api::public_applicant_upload(code, number, applicant_email, kind, file_name, data)
                .await
            {
                Ok(_) => {
                    message.set(Some("Document uploaded".into()));
                    upload_file.set(None);
                    upload_revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page", style: "max-width:680px;margin:0 auto;padding-top:48px",
            ui::PageHeader {
                eyebrow: t(locale, "Admissions"),
                title: t(locale, "Apply for admission").to_string(),
                subtitle: Some(t(locale, "No account is needed. Use the institution code shared by the admissions office.").to_string()),
            }
            if let Some(number) = application_no() {
                ui::Card { title: t(locale, "Application submitted").to_string(),
                    div { class: "small", {t(locale, "Your application number")} }
                    div { class: "mono", style: "font-size:var(--text-xl);font-weight:650;margin-top:4px", "{number}" }
                    div { class: "small muted", style: "margin-top:8px",
                        {t(locale, "Keep it safe; the admissions office uses it to track your application.")}
                    }
                    div { style: "height:20px" }
                    h3 { class: "section-title", {t(locale, "Supporting documents")} }
                    if let Some(message) = message() {
                        div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" }
                    }
                    if let Some(message) = error() {
                        div { class: "badge badge-danger", style: "margin-bottom:8px", role: "alert", "{message}" }
                    }
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Document kind").to_string(),
                            ui::SelectInput {
                                value: upload_kind(),
                                options: api::APPLICANT_DOCUMENT_KINDS
                                    .iter()
                                    .map(|kind| (kind.to_string(), kind.replace('_', " ")))
                                    .collect::<Vec<_>>(),
                                onchange: move |value| upload_kind.set(value),
                            }
                        }
                        ui::Field { label: t(locale, "File").to_string(), hint: Some(t(locale, "PDF, PNG or JPEG, up to 1 MB").to_string()),
                            input {
                                class: "input",
                                r#type: "file",
                                accept: ".pdf,.png,.jpg,.jpeg",
                                onchange: move |event: FormEvent| {
                                    if let Some(file) = event.files().first() {
                                        let name = file.name();
                                        let file = file.clone();
                                        spawn(async move {
                                            match file.read_bytes().await {
                                                Ok(bytes) => upload_file.set(Some((name, bytes.to_vec()))),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                            }
                        }
                    }
                    if let Some((name, bytes)) = upload_file() {
                        div { class: "small muted", style: "margin-top:4px",
                            "{name} · {format_bytes(bytes.len() as u64)}"
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { onclick: upload, disabled: upload_file().is_none(),
                            {t(locale, "Upload document")}
                        }
                    }
                    if !uploaded().is_empty() {
                        div { class: "table-wrap", style: "margin-top:12px",
                            table { class: "table",
                                thead { tr {
                                    th { {t(locale, "Document")} }
                                    th { {t(locale, "File")} }
                                    th { {t(locale, "Status")} }
                                } }
                                tbody {
                                    for row in uploaded() {
                                        tr { key: "{row.id}",
                                            td { class: "small", {row.kind.replace('_', " ")} }
                                            td { class: "small", "{row.file_name}" }
                                            td {
                                                span {
                                                    class: match row.status.as_str() {
                                                        "verified" => "badge badge-positive",
                                                        "rejected" => "badge badge-danger",
                                                        _ => "badge",
                                                    },
                                                    "{row.status}"
                                                }
                                                if let Some(notes) = row.notes.clone() {
                                                    div { class: "xs muted", "{notes}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Link { to: Route::Dashboard {}, class: "btn", style: "margin-top:12px",
                        {t(locale, "Back to sign in")}
                    }
                }
            } else {
                ui::Card { title: t(locale, "Application form").to_string(),
                    if let Some(message) = error() {
                        div { class: "badge badge-danger", style: "margin-bottom:8px", role: "alert", "{message}" }
                    }
                    div { class: "row", style: "align-items:flex-end;gap:8px",
                        div { style: "flex:1",
                            ui::Field { label: t(locale, "Institution code").to_string(), required: true, hint: Some("e.g. campusrs-demo".into()),
                                ui::TextInput { value: "{institution_code}", oninput: move |v| institution_code.set(v) }
                            }
                        }
                        ui::Button { onclick: load_cycles, {t(locale, "Continue")} }
                    }
                    if let Some(rows) = cycles() {
                        if rows.is_empty() {
                            ui::EmptyState { title: t(locale, "No open admission cycles").to_string(), body: None, action: None }
                        } else {
                            form { onsubmit: submit, style: "margin-top:8px",
                                div { class: "form-row",
                                    ui::Field { label: t(locale, "Admission cycle").to_string(), required: true,
                                        ui::SelectInput {
                                            value: cycle(),
                                            options: rows.iter().map(|c| (c.id.clone(), format!("{} · {} (closes {})", c.name, c.program_name, c.closes_on))).collect::<Vec<_>>(),
                                            onchange: move |value| cycle.set(value),
                                        }
                                    }
                                }
                                div { class: "form-row",
                                    ui::Field { label: t(locale, "Full name").to_string(), required: true,
                                        ui::TextInput { value: "{full_name}", oninput: move |v| full_name.set(v) }
                                    }
                                    ui::Field { label: t(locale, "Email").to_string(), required: true,
                                        ui::TextInput { value: "{email}", kind: "email", oninput: move |v| email.set(v) }
                                    }
                                    ui::Field { label: t(locale, "Phone").to_string(),
                                        ui::TextInput { value: "{phone}", oninput: move |v| phone.set(v) }
                                    }
                                    ui::Field { label: t(locale, "Category").to_string(),
                                        ui::SelectInput {
                                            value: category(),
                                            options: vec![
                                                ("general".into(), "General".into()),
                                                ("obc".into(), "OBC".into()),
                                                ("sc".into(), "SC".into()),
                                                ("st".into(), "ST".into()),
                                                ("ews".into(), "EWS".into()),
                                            ],
                                            onchange: move |value| category.set(value),
                                        }
                                    }
                                }
                                for field in fields() {
                                    DynamicField {
                                        key: "{field.key}",
                                        value: answers().get(&field.key).cloned().unwrap_or_default(),
                                        field: field.clone(),
                                        onchange: move |(key, value): (String, String)| {
                                            answers.write().insert(key, value);
                                        },
                                    }
                                }
                                ui::Field { label: t(locale, "Statement").to_string(),
                                    textarea {
                                        class: "textarea",
                                        rows: "4",
                                        value: "{statement}",
                                        oninput: move |event: FormEvent| statement.set(event.value()),
                                    }
                                }
                                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(),
                                        {t(locale, "Submit application")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One configurable application field, rendered by its configured type.
#[component]
fn DynamicField(
    field: api::ApplicationFieldItem,
    value: String,
    onchange: EventHandler<(String, String)>,
) -> Element {
    let key = field.key.clone();
    let label = field.label.clone();
    let required = field.required;
    if field.field_type == "select" {
        let options = field
            .options
            .iter()
            .map(|option| (option.clone(), option.clone()))
            .collect::<Vec<_>>();
        rsx! {
            ui::Field { label: label.clone(), required,
                ui::SelectInput { value: value.clone(), options,
                    onchange: {
                        let key = key.clone();
                        move |choice| onchange.call((key.clone(), choice))
                    },
                }
            }
        }
    } else if field.field_type == "textarea" {
        rsx! {
            ui::Field { label: label.clone(), required,
                textarea {
                    class: "textarea",
                    rows: "3",
                    value: "{value}",
                    oninput: {
                        let key = key.clone();
                        move |event: FormEvent| onchange.call((key.clone(), event.value()))
                    },
                }
            }
        }
    } else if field.field_type == "checkbox" {
        let checked = value == "true";
        rsx! {
            label { class: "row", style: "gap:6px;align-items:center;margin:8px 0",
                input {
                    r#type: "checkbox",
                    checked,
                    onchange: {
                        let key = key.clone();
                        move |_| onchange.call((key.clone(), if checked { "false".into() } else { "true".into() }))
                    },
                }
                span { class: "small", "{label}" }
                if required { span { " *" } }
            }
        }
    } else {
        rsx! {
            ui::Field { label: label.clone(), required,
                ui::TextInput { value: value.clone(), kind: field.field_type.clone(),
                    oninput: {
                        let key = key.clone();
                        move |v| onchange.call((key.clone(), v))
                    },
                }
            }
        }
    }
}

/// Public password reset form.
#[component]
fn Reset(token: String) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut password = use_signal(String::new);
    let mut confirm = use_signal(String::new);
    let mut done = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let submit = {
        let token = token.clone();
        move |event: FormEvent| {
            event.prevent_default();
            if busy() {
                return;
            }
            if password() != confirm() {
                error.set(Some(t(locale, "The passwords do not match").to_string()));
                return;
            }
            busy.set(true);
            let token = token.clone();
            spawn(async move {
                match api::password_reset_confirm(token, password()).await {
                    Ok(()) => done.set(true),
                    Err(err) => error.set(Some(err.to_string())),
                }
                busy.set(false);
            });
        }
    };

    rsx! {
        div { class: "page", style: "max-width:480px;margin:0 auto;padding-top:64px",
            div { class: "login-brand",
                div { class: "brand-mark", "C" }
                div { class: "brand-name", "CampusRS" }
            }
            if done() {
                ui::Card { title: t(locale, "Password updated").to_string(),
                    div { class: "small", {t(locale, "Sign in with your new password.")} }
                    Link { to: Route::Dashboard {}, class: "btn btn-primary", style: "margin-top:12px",
                        {t(locale, "Sign in")}
                    }
                }
            } else {
                ui::Card { title: t(locale, "Choose a new password").to_string(),
                    if let Some(message) = error() {
                        div { class: "badge badge-danger", style: "margin-bottom:8px", role: "alert", "{message}" }
                    }
                    form { onsubmit: submit,
                        ui::Field { label: t(locale, "New password").to_string(), required: true,
                            ui::TextInput { value: "{password}", kind: "password", autocomplete: "new-password",
                                oninput: move |value| password.set(value)
                            }
                        }
                        ui::Field { label: t(locale, "Confirm password").to_string(), required: true,
                            ui::TextInput { value: "{confirm}", kind: "password", autocomplete: "new-password",
                                oninput: move |value| confirm.set(value)
                            }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(),
                                {t(locale, "Update password")}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Public library catalogue (OPAC): search without an account.
#[component]
fn Opac() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut institution_code = use_signal(String::new);
    let mut query = use_signal(String::new);
    let mut results = use_signal(|| None::<Vec<api::OpacBookItem>>);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let search = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let text = query();
            match api::public_opac_search(institution_code(), (!text.is_empty()).then_some(text))
                .await
            {
                Ok(rows) => results.set(Some(rows)),
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    rsx! {
        div { class: "page", style: "max-width:860px;margin:0 auto;padding-top:48px",
            ui::PageHeader {
                eyebrow: t(locale, "Library"),
                title: t(locale, "Library catalogue").to_string(),
                subtitle: Some(t(locale, "Search the public catalogue by title, author or ISBN.").to_string()),
            }
            ui::Card { title: t(locale, "Search").to_string(),
                if let Some(message) = error() {
                    div { class: "badge badge-danger", style: "margin-bottom:8px", role: "alert", "{message}" }
                }
                form { onsubmit: search,
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Institution code").to_string(), required: true, hint: Some("e.g. campusrs-demo".into()),
                            ui::TextInput { value: "{institution_code}", oninput: move |v| institution_code.set(v) }
                        }
                        ui::Field { label: t(locale, "Search").to_string(),
                            ui::TextInput { value: "{query}", oninput: move |v| query.set(v) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(),
                            {t(locale, "Search catalogue")}
                        }
                    }
                }
                if let Some(rows) = results() {
                    if rows.is_empty() {
                        ui::EmptyState { title: t(locale, "No books found").to_string(), body: None, action: None }
                    } else {
                        div { class: "table-wrap", style: "margin-top:12px",
                            table { class: "table",
                                thead { tr {
                                    th { {t(locale, "Title")} }
                                    th { {t(locale, "Author")} }
                                    th { {t(locale, "ISBN")} }
                                    th { {t(locale, "Category")} }
                                    th { {t(locale, "Available")} }
                                } }
                                tbody {
                                    for book in rows {
                                        tr { key: "{book.id}",
                                            td { style: "font-weight:600", "{book.title}" }
                                            td { "{book.author}" }
                                            td { class: "mono small", {book.isbn.clone().unwrap_or_default()} }
                                            td { span { class: "badge", {book.category.clone().unwrap_or_default()} } }
                                            td { class: "num",
                                                span { class: if book.copies_available > 0 { "badge badge-positive" } else { "badge" },
                                                    {format!("{} / {}", book.copies_available, book.copies_total)}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { style: "margin-top:12px",
                Link { to: Route::Dashboard {}, class: "btn btn-ghost", {t(locale, "Back to sign in")} }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

#[component]
fn Shell() -> Element {
    let mut session = use_session();
    let prefs = use_prefs();
    let mut palette_open = use_signal(|| false);
    let navigator = use_navigator();
    let state = session();
    let SessionState::SignedIn(user) = state else {
        return rsx! { LoginScreen {} };
    };
    let groups = permitted_groups(&user);
    let locale = (prefs.locale)();
    let palette_items: Vec<ui::PaletteItem> = groups
        .iter()
        .flat_map(|group| {
            group.items.iter().map(|item| ui::PaletteItem {
                id: item.label.to_string(),
                label: item.label.to_string(),
                group: group.label.to_string(),
                hint: None,
            })
        })
        .chain(std::iter::once(ui::PaletteItem {
            id: "Sign out".to_string(),
            label: "Sign out".to_string(),
            group: "Account".to_string(),
            hint: None,
        }))
        .collect();
    let palette_routes: Vec<(String, Route)> = groups
        .iter()
        .flat_map(|group| {
            group
                .items
                .iter()
                .map(|item| (item.label.to_string(), item.route.clone()))
        })
        .collect();
    let user_name = user.display_name.clone();
    let user_email = user.email.clone();
    let institution = user.institution_name.clone();

    rsx! {
        div {
            class: "app-shell",
            tabindex: "0",
            onkeydown: move |event: KeyboardEvent| {
                if event.modifiers().contains(Modifiers::CONTROL)
                    && event.key() == Key::Character("k".to_string())
                {
                    palette_open.set(true);
                }
                if event.key() == Key::Escape {
                    palette_open.set(false);
                }
            },
            a { href: "#main", class: "skip-link", "Skip to content" }
            aside { class: "rail",
                div { class: "rail-brand",
                    div { class: "rail-mark", "C" }
                    span { "CampusRS" }
                }
                for group in groups {
                    div { key: "{group.label}", class: "rail-group-label", "{group.label}" }
                    for item in group.items {
                        Link {
                            key: "{item.label}",
                            to: item.route,
                            class: "rail-link",
                            active_class: "active",
                            span { style: "width:18px;text-align:center", "{item.glyph}" }
                            span { "{t(locale, item.label)}" }
                        }
                    }
                }
            }
            div { class: "main-column",
                header { class: "topbar",
                    button {
                        class: "btn btn-ghost btn-sm hide-mobile",
                        r#type: "button",
                        onclick: move |_| palette_open.set(true),
                        span { class: "muted", {t(locale, "Jump to…")} }
                        span { class: "kbd", "Ctrl K" }
                    }
                    div { class: "topbar-spacer" }
                    span { class: "topbar-title hide-mobile", "{institution}" }
                    button {
                        class: "btn btn-icon btn-ghost",
                        title: "Toggle theme",
                        r#type: "button",
                        onclick: move |_| {
                            let mut theme = prefs.theme;
                            theme.toggle();
                        },
                        if prefs.theme() { "☀" } else { "☾" }
                    }
                    button {
                        class: "btn btn-icon btn-ghost",
                        title: "Toggle density",
                        r#type: "button",
                        onclick: move |_| {
                            let mut dense = prefs.dense;
                            dense.toggle();
                        },
                        "≡"
                    }
                    button {
                        class: "btn btn-icon btn-ghost",
                        title: "Toggle lite mode",
                        r#type: "button",
                        onclick: move |_| {
                            let mut lite = prefs.lite;
                            lite.toggle();
                        },
                        if prefs.lite() { "⚡" } else { "☁" }
                    }
                    div { class: "row-tight",
                        ui::Avatar { name: user_name.clone() }
                        div { class: "hide-mobile",
                            div { class: "small", style: "font-weight:600", "{user_name}" }
                            div { class: "xs muted", "{user_email}" }
                        }
                    }
                    button {
                        class: "btn btn-ghost btn-sm",
                        r#type: "button",
                        onclick: move |_| {
                            spawn(async move {
                                let _ = api::logout().await;
                                session.set(SessionState::SignedOut);
                            });
                        },
                        span { class: "hide-mobile", "Sign out" }
                        span { "⏻" }
                    }
                }
                if user.impersonating.is_some() {
                    div { class: "impersonation-bar", role: "status",
                        span { class: "small", {format!("{} {user_name}", t(locale, "Viewing as"))} }
                        span { class: "spacer" }
                        ui::Button {
                            small: true,
                            onclick: move |_| {
                                spawn(async move {
                                    match api::stop_impersonation().await {
                                        Ok(admin) => session.set(SessionState::SignedIn(admin)),
                                        Err(err) => {
                                            let _ = dioxus::document::eval(&format!(
                                                "console.error({})",
                                                serde_json::to_string(&err.to_string()).unwrap_or_default()
                                            ));
                                        }
                                    }
                                });
                            },
                            {t(locale, "Return to your account")}
                        }
                    }
                }
                main { id: "main", Outlet::<Route> {} }
            }
            nav { class: "mobile-tabs", "aria-label": "Primary",
                Link { to: Route::Dashboard {}, class: "mobile-tab", active_class: "active",
                    span { "▦" }
                    span { "Home" }
                }
                Link { to: Route::Students {}, class: "mobile-tab", active_class: "active",
                    span { "◉" }
                    span { "Students" }
                }
                Link { to: Route::Settings {}, class: "mobile-tab", active_class: "active",
                    span { "⚙" }
                    span { "Settings" }
                }
            }
        }
        ui::CommandPalette {
            open: palette_open(),
            items: palette_items,
            onselect: move |id: String| {
                palette_open.set(false);
                if id == "Sign out" {
                    spawn(async move {
                        let _ = api::logout().await;
                        session.set(SessionState::SignedOut);
                    });
                    return;
                }
                if let Some((_, route)) = palette_routes.iter().find(|(label, _)| *label == id) {
                    navigator.push(route.clone());
                }
            },
            onclose: move |_| palette_open.set(false),
        }
    }
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

#[component]
fn Dashboard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut summary = use_signal(|| None::<DashboardSummary>);
    let mut error = use_signal(|| None::<String>);
    use_effect(move || {
        spawn(async move {
            match api::dashboard_summary().await {
                Ok(data) => summary.set(Some(data)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let body = match summary() {
        None => rsx! {
            div { class: "bento",
                div { class: "span-3", ui::Skeleton { height: 96 } }
                div { class: "span-3", ui::Skeleton { height: 96 } }
                div { class: "span-3", ui::Skeleton { height: 96 } }
                div { class: "span-3", ui::Skeleton { height: 96 } }
                div { class: "span-8", ui::Skeleton { height: 240 } }
                div { class: "span-4", ui::Skeleton { height: 240 } }
            }
        },
        Some(data) => {
            let fee_spark: Vec<i64> = data.collection_trend.iter().map(|p| p.value).collect();
            let bar_data: Vec<(String, i64)> = data
                .collection_trend
                .iter()
                .map(|p| (p.label.clone(), p.value))
                .collect();
            rsx! {
                div { class: "bento",
                    ui::StatTile {
                        label: t(locale, "Students").to_string(),
                        value: format!("{}", data.students_total),
                        hint: Some(format!("{} active", data.students_active)),
                    }
                    ui::StatTile {
                        label: t(locale, "Fees collected").to_string(),
                        value: Money::from_minor(data.fee_collected_minor).format_inr(),
                        hint: Some(format!("{} overdue invoices", data.overdue_invoices)),
                        spark: fee_spark,
                    }
                    ui::StatTile {
                        label: t(locale, "Outstanding").to_string(),
                        value: Money::from_minor(data.fee_outstanding_minor).format_inr(),
                        hint: Some("Across all open invoices".into()),
                    }
                    ui::StatTile {
                        label: t(locale, "Attendance today").to_string(),
                        value: data
                            .attendance_today_bp
                            .map(|bp| format!("{:.1}%", f64::from(bp) / 100.0))
                            .unwrap_or_else(|| "No sessions".into()),
                        hint: Some(format!("{} exams upcoming", data.upcoming_exams)),
                    }
                    div { class: "card span-8",
                        div { class: "card-header", h3 { class: "card-title", {t(locale, "Fee collection · last 6 months")} } }
                        if bar_data.is_empty() {
                            ui::EmptyState { title: "No collections yet".to_string(), body: Some("Payments recorded by the accounts desk appear here.".to_string()) }
                        } else {
                            ui::BarChart { data: bar_data }
                        }
                    }
                    div { class: "card span-4",
                        div { class: "card-header", h3 { class: "card-title", {t(locale, "Admission funnel")} } }
                        div { class: "stack",
                            for stage in data.admission_funnel.clone() {
                                div { key: "{stage.stage}", class: "row",
                                    span { class: "small", style: "text-transform:capitalize", "{stage.stage}" }
                                    span { class: "spacer" }
                                    span { class: "badge", "{stage.count}" }
                                }
                            }
                            if data.admission_funnel.is_empty() {
                                div { class: "muted small", "No applications yet." }
                            }
                        }
                    }
                    div { class: "card span-8",
                        div { class: "card-header", h3 { class: "card-title", {t(locale, "Attendance · last 14 days")} } }
                        div { class: "row", style: "gap:4px",
                            for cell in data.attendance_heatmap {
                                div {
                                    key: "{cell.date}",
                                    title: "{cell.date}: {cell.value}%",
                                    style: "flex:1;height:40px;border-radius:3px;border:1px solid var(--rule);background:color-mix(in srgb, var(--accent) {cell.value}%, var(--paper-raised))",
                                }
                            }
                        }
                    }
                    div { class: "card span-4",
                        div { class: "card-header", h3 { class: "card-title", {t(locale, "At a glance")} } }
                        dl { class: "kv",
                            dt { "Staff" } dd { class: "num", "{data.staff_total}" }
                            dt { "Library issued" } dd { class: "num", "{data.library_issued}" }
                            dt { "Open tickets" } dd { class: "num", "{data.open_tickets}" }
                            dt { "Unread" } dd { class: "num", "{data.unread_notifications}" }
                            dt { "Admissions open" } dd { class: "num", "{data.admissions_open}" }
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Overview",
                title: "Dashboard",
                subtitle: Some("What needs attention across the institution today.".into()),
            }
            if let Some(message) = error() {
                div { class: "card", style: "border-color:var(--danger);margin-bottom:16px",
                    div { class: "badge badge-danger", "Could not load dashboard" }
                    div { class: "small muted", style: "margin-top:8px", "{message}" }
                }
            }
            {body}
        }
    }
}

// ---------------------------------------------------------------------------
// Students
// ---------------------------------------------------------------------------

#[component]
fn Students() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut query = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut offset = use_signal(|| 0i64);
    let mut revision = use_signal(|| 0u64);
    let mut data = use_signal(|| None::<ListResponse<StudentListItem>>);
    let mut csv_data = use_signal(|| None::<String>);
    let mut xlsx_data = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);
    let mut show_new = use_signal(|| false);
    let mut show_import = use_signal(|| false);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let result = api::students_list(StudentQuery {
                query: {
                    let q = query();
                    (!q.is_empty()).then_some(q)
                },
                status: {
                    let s = status();
                    (!s.is_empty()).then_some(s)
                },
                limit: Some(25),
                offset: Some(offset()),
                ..Default::default()
            })
            .await;
            match result {
                Ok(page) => data.set(Some(page)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let rows = match data() {
        None => rsx! { tr { td { colspan: "6", ui::Skeleton { height: 32 } } } },
        Some(page) if page.items.is_empty() => rsx! {
            tr { td { colspan: "6",
                ui::EmptyState { title: "No students match".to_string(), body: Some("Adjust the search or add a student.".to_string()) }
            } }
        },
        Some(page) => rsx! {
            for student in page.items {
                tr { key: "{student.id}",
                    td { Link { to: Route::StudentDetail { id: student.id.clone() }, "{student.admission_number}" } }
                    td {
                        div { style: "font-weight:600", "{student.full_name}" }
                        div { class: "xs muted", "{student.email.clone().unwrap_or_default()}" }
                    }
                    td { "{student.program_name.clone().unwrap_or_default()}" }
                    td { "{student.section_name.clone().unwrap_or_default()}" }
                    td { span { class: "badge", "{student.status}" } }
                    td { class: "right",
                        Link { to: Route::StudentDetail { id: student.id.clone() }, class: "btn btn-sm", "Open" }
                    }
                }
            }
        },
    };
    let total = data().and_then(|p| p.total);
    let page_no = offset() / 25 + 1;
    let has_next = total.map(|t| offset() + 25 < t).unwrap_or(false);

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Academics",
                title: t(locale, "Students").to_string(),
                subtitle: Some("Directory of enrolled students.".into()),
                actions: Some(rsx! {
                    ui::Button { onclick: move |_| show_import.set(true), "Import CSV" }
                    ui::Button {
                        variant: ui::ButtonVariant::Primary,
                        onclick: move |_| show_new.set(true),
                        {t(locale, "New student")}
                    }
                }),
            }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            ui::Table {
                headers: vec![
                    t(locale, "Admission no").to_string(),
                    t(locale, "Student").to_string(),
                    t(locale, "Program").to_string(),
                    t(locale, "Section").to_string(),
                    t(locale, "Status").to_string(),
                    String::new(),
                ],
                toolbar: Some(rsx! {
                    input {
                        class: "input",
                        placeholder: t(locale, "Search students…"),
                        "aria-label": t(locale, "Search students…"),
                        value: "{query}",
                        oninput: move |event| query.set(event.value()),
                        onkeydown: move |event: KeyboardEvent| {
                            if event.key() == Key::Enter {
                                offset.set(0);
                                revision += 1;
                            }
                        },
                    }
                    select {
                        class: "select",
                        style: "max-width:180px",
                        value: "{status}",
                        onchange: move |event| {
                            status.set(event.value());
                            offset.set(0);
                            revision += 1;
                        },
                        option { value: "", "Any status" }
                        option { value: "active", "Active" }
                        option { value: "withdrawn", "Withdrawn" }
                        option { value: "graduated", "Graduated" }
                        option { value: "suspended", "Suspended" }
                    }
                    ui::Button { small: true, onclick: move |_| { offset.set(0); revision += 1; }, "Search" }
                    ui::Button {
                        small: true,
                        onclick: move |_| {
                            spawn(async move {
                                let q = query();
                                let st = status();
                                let filter = StudentQuery {
                                    query: (!q.is_empty()).then_some(q),
                                    status: (!st.is_empty()).then_some(st),
                                    ..Default::default()
                                };
                                match api::students_export_csv(filter).await {
                                    Ok(data) => csv_data.set(Some(data)),
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            });
                        },
                        "Export CSV"
                    }
                    ui::Button {
                        small: true,
                        onclick: move |_| {
                            spawn(async move {
                                let q = query();
                                let st = status();
                                let filter = StudentQuery {
                                    query: (!q.is_empty()).then_some(q),
                                    status: (!st.is_empty()).then_some(st),
                                    ..Default::default()
                                };
                                match api::students_export_xlsx(filter).await {
                                    Ok(data) => xlsx_data.set(Some(data)),
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            });
                        },
                        "Export XLSX"
                    }
                }),
                footer: Some(rsx! {
                    div { class: "pagination",
                        span { "Page {page_no}" }
                        if let Some(total) = total { span { class: "muted", "· {total} records" } }
                        span { class: "spacer" }
                        ui::Button { small: true, disabled: offset() == 0,
                            onclick: move |_| { offset.set((offset() - 25).max(0)); revision += 1; },
                            {t(locale, "Previous")}
                        }
                        ui::Button { small: true, disabled: !has_next,
                            onclick: move |_| { offset.set(offset() + 25); revision += 1; },
                            {t(locale, "Next")}
                        }
                    }
                }),
                {rows}
            }
            if let Some(csv) = csv_data() {
                a {
                    class: "btn btn-sm",
                    style: "margin-top:8px",
                    href: "data:text/csv;base64,{csv}",
                    download: "students.csv",
                    "Download CSV"
                }
            }
            if let Some(xlsx) = xlsx_data() {
                a {
                    class: "btn btn-sm",
                    style: "margin-top:8px",
                    href: "data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,{xlsx}",
                    download: "students.xlsx",
                    "Download XLSX"
                }
            }
            if show_new() {
                NewStudentModal {
                    on_close: move |_| show_new.set(false),
                    on_created: move |_| { show_new.set(false); offset.set(0); revision += 1; },
                }
            }
            if show_import() {
                ImportStudentsModal {
                    on_close: move |_| show_import.set(false),
                    on_imported: move |_| { offset.set(0); revision += 1; },
                }
            }
        }
    }
}

#[component]
fn NewStudentModal(on_close: EventHandler<()>, on_created: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut name = use_signal(String::new);
    let mut admission = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut phone = use_signal(String::new);
    let mut guardian = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut program = use_signal(String::new);
    let mut programs = use_signal(Vec::<api::LookupOption>::new);
    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_programs().await {
                programs.set(list);
            }
        });
    });

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let input = NewStudentInput {
                full_name: name(),
                admission_number: admission(),
                roll_number: None,
                email: {
                    let value = email();
                    (!value.is_empty()).then_some(value)
                },
                phone: {
                    let value = phone();
                    (!value.is_empty()).then_some(value)
                },
                date_of_birth: None,
                gender: None,
                category: None,
                program_id: {
                    let value = program();
                    (!value.is_empty()).then_some(value)
                },
                batch_id: None,
                section_id: None,
                guardian_name: {
                    let value = guardian();
                    (!value.is_empty()).then_some(value)
                },
                guardian_phone: None,
            };
            match api::student_create(input).await {
                Ok(_) => on_created.call(()),
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    let program_options = programs()
        .into_iter()
        .map(|p| (p.id, p.label))
        .collect::<Vec<_>>();

    rsx! {
        ui::Modal { title: "New student", open: true, onclose: move |_| on_close.call(()),
            form { onsubmit: submit,
                div { class: "form-row",
                    ui::Field { label: t(locale, "Full name").to_string(), required: true,
                        ui::TextInput { value: "{name}", oninput: move |v| name.set(v) }
                    }
                    ui::Field { label: t(locale, "Admission number").to_string(), required: true,
                        ui::TextInput { value: "{admission}", oninput: move |v| admission.set(v) }
                    }
                    ui::Field { label: "Email",
                        ui::TextInput { value: "{email}", kind: "email", oninput: move |v| email.set(v) }
                    }
                    ui::Field { label: "Phone",
                        ui::TextInput { value: "{phone}", oninput: move |v| phone.set(v) }
                    }
                    ui::Field { label: "Program",
                        ui::SelectInput {
                            value: "{program}",
                            options: program_options,
                            onchange: move |v| program.set(v),
                        }
                    }
                    ui::Field { label: t(locale, "Guardian name").to_string(),
                        ui::TextInput { value: "{guardian}", oninput: move |v| guardian.set(v) }
                    }
                }
                if let Some(message) = error() {
                    div { class: "badge badge-danger", style: "margin-top:12px", "{message}" }
                }
                div { class: "row", style: "justify-content:flex-end;margin-top:16px",
                    ui::Button { onclick: move |_| on_close.call(()), {t(locale, "Cancel")} }
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(), {t(locale, "Create student")} }
                }
            }
        }
    }
}

#[component]
fn ImportStudentsModal(on_close: EventHandler<()>, on_imported: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut text = use_signal(|| {
        "full_name,admission_number,email,phone,category\nAarav Sharma,NIT2026-X001,aarav@example.test,9810000001,general\n".to_string()
    });
    let mut report = use_signal(|| None::<ImportReport>);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let submit = move |_| {
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            match api::students_import_csv(text()).await {
                Ok(result) => {
                    report.set(Some(result));
                    on_imported.call(());
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    rsx! {
        ui::Modal { title: t(locale, "Import students from CSV").to_string(), open: true, onclose: move |_| on_close.call(()),
            div { class: "small muted", style: "margin-bottom:8px",
                "Header row required. Columns: full_name, admission_number, email, phone, category. Existing admission numbers are skipped."
            }
            textarea {
                class: "textarea",
                style: "min-height:180px",
                value: "{text}",
                oninput: move |event| text.set(event.value()),
            }
            if let Some(report) = report() {
                div { class: "card", style: "margin-top:12px",
                    div { class: "row",
                        ui::Badge { tone: "badge-positive", "Created {report.created}" }
                        ui::Badge { tone: "badge-warning", "Skipped {report.skipped}" }
                    }
                    for message in report.errors {
                        div { class: "xs", style: "color:var(--danger)", "{message}" }
                    }
                }
            }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-top:8px", "{message}" }
            }
            div { class: "row", style: "justify-content:flex-end;margin-top:16px",
                ui::Button { onclick: move |_| on_close.call(()), {t(locale, "Close")} }
                ui::Button { variant: ui::ButtonVariant::Primary, disabled: busy(), onclick: submit, {t(locale, "Import")} }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Student detail
// ---------------------------------------------------------------------------

#[component]
fn StudentDetail(id: String) -> Element {
    let mut detail = use_signal(|| None::<Option<StudentDetailDto>>);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut document_pdf = use_signal(|| None::<(String, String)>);
    let mut error = use_signal(|| None::<String>);
    let mut revision = use_signal(|| 0u64);
    let student_id = id.clone();

    use_effect(move || {
        let _ = revision();
        let id = student_id.clone();
        spawn(async move {
            match api::student_get(id).await {
                Ok(value) => detail.set(Some(value)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let body = match detail() {
        None => rsx! { ui::Skeleton { height: 200 } },
        Some(None) => {
            rsx! { ui::EmptyState { title: t(locale, "Student not found").to_string(), body: None } }
        }
        Some(Some(student)) => rsx! {
            div { class: "split",
                div { class: "card",
                    div { class: "row", style: "gap:12px;align-items:flex-start",
                        ui::Avatar { name: student.full_name.clone(), large: true }
                        div {
                            h2 { "{student.full_name}" }
                            div { class: "muted small", "{student.admission_number} · {student.roll_number.clone().unwrap_or_default()}" }
                            div { style: "margin-top:6px", span { class: "badge", "{student.status}" } }
                        }
                    }
                    hr { class: "divider" }
                    dl { class: "kv",
                        dt { {t(locale, "Program")} } dd { "{student.program_name.clone().unwrap_or_default()}" }
                        dt { {t(locale, "Section")} } dd { "{student.section_name.clone().unwrap_or_default()}" }
                        dt { {t(locale, "Batch")} } dd { "{student.batch_name.clone().unwrap_or_default()}" }
                        dt { {t(locale, "Category")} } dd { "{student.category}" }
                        dt { {t(locale, "Email")} } dd { "{student.email.clone().unwrap_or_default()}" }
                        dt { {t(locale, "Phone")} } dd { "{student.phone.clone().unwrap_or_default()}" }
                        dt { {t(locale, "Guardian")} } dd { "{student.guardian_name} · {student.guardian_phone}" }
                        dt { {t(locale, "Admitted")} } dd { {student.admitted_on.map(|d| d.to_string()).unwrap_or_default()} }
                    }
                    hr { class: "divider" }
                    div { class: "row",
                        ui::Button { small: true,
                            onclick: {
                                let id = student.id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        let _ = api::student_change_status(id, "suspended".into(), "Administrative review".into()).await;
                                        revision += 1;
                                    });
                                }
                            },
                            {t(locale, "Suspend")}
                        }
                        ui::Button { small: true,
                            onclick: {
                                let id = student.id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        let _ = api::student_change_status(id, "active".into(), "Reinstated".into()).await;
                                        revision += 1;
                                    });
                                }
                            },
                            {t(locale, "Reactivate")}
                        }
                        ui::Button { small: true,
                            onclick: {
                                let id = student.id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::student_id_card_pdf(id).await {
                                            Ok(data) => document_pdf.set(Some(("student-id-card.pdf".into(), data))),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "ID card")}
                        }
                        ui::Button { small: true,
                            onclick: {
                                let id = student.id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::student_certificate_pdf(id, "bonafide".into()).await {
                                            Ok(data) => document_pdf.set(Some(("bonafide-certificate.pdf".into(), data))),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Bonafide")}
                        }
                        ui::Button {
                            small: true,
                            onclick: {
                                let id = id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::student_transcript_pdf(id).await {
                                            Ok(data) => document_pdf.set(Some(("transcript.pdf".into(), data))),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Transcript")}
                        }
                        ui::Button {
                            small: true,
                            onclick: {
                                let id = id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::library_member_card_pdf(id).await {
                                            Ok(data) => document_pdf.set(Some(("library-card.pdf".into(), data))),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Library card")}
                        }
                        if let Some((file_name, data)) = document_pdf() {
                            a {
                                class: "btn btn-sm",
                                href: "data:application/pdf;base64,{data}",
                                download: "{file_name}",
                                {t(locale, "Download PDF")}
                            }
                        }
                    }
                }
                div { class: "stack",
                }
            }
        },
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: t(locale, "Student record"),
                title: t(locale, "Student detail").to_string(),
                actions: Some(rsx! {
                    Link { to: Route::Students {}, class: "btn", {t(locale, "Back to students")} }
                }),
            }
            if let Some(message) = error() { div { class: "badge badge-danger", "{message}" } }
            {body}
            AttachmentsCard { student_id: id.clone() }
            EnrolmentCard { student_id: id.clone() }
            PrivacyCard { student_id: id.clone() }
        }
    }
}

/// Promotion and transfer of a student between sections and programmes.
#[component]
fn EnrolmentCard(student_id: String) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut sections = use_signal(Vec::<api::LookupOption>::new);
    let mut programs = use_signal(Vec::<api::LookupOption>::new);
    let mut section = use_signal(String::new);
    let mut program = use_signal(String::new);
    let mut message = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_sections().await {
                if section().is_empty()
                    && let Some(first) = list.first()
                {
                    section.set(first.id.clone());
                }
                sections.set(list);
            }
            if let Ok(list) = api::master_programs().await {
                programs.set(list);
            }
        });
    });

    let section_options = sections()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let program_options = std::iter::once((String::new(), t(locale, "Unchanged").to_string()))
        .chain(programs().into_iter().map(|p| (p.id, p.label)))
        .collect::<Vec<_>>();

    let promote_id = student_id.clone();
    let promote = move |_| {
        let id = promote_id.clone();
        let target = section();
        spawn(async move {
            match api::student_promote(vec![id], target).await {
                Ok(changed) => message.set(Some(format!("{changed} student record(s) updated"))),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let transfer_id = student_id.clone();
    let transfer = move |_| {
        let id = transfer_id.clone();
        let target_program = program();
        let target_section = section();
        spawn(async move {
            match api::student_transfer(
                id,
                (!target_program.is_empty()).then_some(target_program),
                (!target_section.is_empty()).then_some(target_section),
            )
            .await
            {
                Ok(_) => message.set(Some("Student transferred".into())),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Enrolment").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Section").to_string(),
                    ui::SelectInput { value: section(), options: section_options, onchange: move |value| section.set(value) }
                }
                ui::Field { label: t(locale, "Programme").to_string(),
                    ui::SelectInput { value: program(), options: program_options, onchange: move |value| program.set(value) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end;gap:8px",
                ui::Button { onclick: promote, {t(locale, "Promote to section")} }
                ui::Button { variant: ui::ButtonVariant::Primary, onclick: transfer, {t(locale, "Transfer")} }
            }
        }
    }
}

/// Human-readable file size for upload hints.
fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Consent records, personal-data export and retention purging.
#[component]
fn PrivacyCard(student_id: String) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut consents = use_signal(Vec::<api::ConsentItem>::new);
    let mut purpose = use_signal(|| "data_processing".to_string());
    let mut granted = use_signal(|| true);
    let mut notes = use_signal(String::new);
    let mut export = use_signal(|| None::<String>);
    let mut retention_days = use_signal(|| "365".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect({
        let student_id = student_id.clone();
        move || {
            let _ = revision();
            let id = student_id.clone();
            spawn(async move {
                match api::student_consents(id).await {
                    Ok(list) => consents.set(list),
                    Err(err) => error.set(Some(err.to_string())),
                }
            });
        }
    });

    let record_id = student_id.clone();
    let record = move |_| {
        let id = record_id.clone();
        let note = notes();
        spawn(async move {
            match api::student_consent_record(
                id,
                purpose(),
                granted(),
                (!note.is_empty()).then_some(note),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Consent recorded".into()));
                    notes.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let export_id = student_id.clone();
    let do_export = move |_| {
        let id = export_id.clone();
        spawn(async move {
            match api::student_data_export(id).await {
                Ok(json) => export.set(Some(json)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let purge = move |_| {
        let days: i32 = retention_days().trim().parse().unwrap_or(365);
        spawn(async move {
            match api::retention_purge(days).await {
                Ok(count) => message.set(Some(format!("{count} record(s) purged"))),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Privacy and consent").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Purpose").to_string(),
                    ui::SelectInput {
                        value: purpose(),
                        options: vec![
                            ("data_processing".into(), t(locale, "Data processing").to_string()),
                            ("photo_use".into(), t(locale, "Photo use").to_string()),
                            ("communication".into(), t(locale, "Communication").to_string()),
                            ("third_party_sharing".into(), t(locale, "Third-party sharing").to_string()),
                        ],
                        onchange: move |value| purpose.set(value),
                    }
                }
                label { class: "row", style: "gap:6px;align-items:center",
                    input { r#type: "checkbox", checked: granted(), onchange: move |_| granted.toggle() }
                    span { class: "small", {t(locale, "Granted")} }
                }
                ui::Field { label: t(locale, "Notes").to_string(),
                    ui::TextInput { value: "{notes}", oninput: move |v| notes.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end;gap:8px",
                ui::Button { onclick: record, {t(locale, "Record consent")} }
                ui::Button { onclick: do_export, {t(locale, "Export personal data")} }
            }
            if let Some(json) = export() {
                a {
                    class: "btn btn-sm",
                    style: "margin-top:8px",
                    href: "data:application/json;base64,{base64_json(json.clone())}",
                    download: "student-data.json",
                    {t(locale, "Download JSON")}
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Purpose")} }
                        th { {t(locale, "Granted")} }
                        th { {t(locale, "Notes")} }
                        th { {t(locale, "When")} }
                    } }
                    tbody {
                        for row in consents() {
                            tr { key: "{row.id}",
                                td { class: "small", "{row.purpose}" }
                                td { span { class: if row.granted { "badge badge-positive" } else { "badge badge-danger" },
                                    if row.granted { {t(locale, "Granted")} } else { {t(locale, "Withheld")} }
                                } }
                                td { class: "xs muted", {row.notes.clone().unwrap_or_default()} }
                                td { class: "xs muted", "{row.recorded_at}" }
                            }
                        }
                    }
                }
            }
            div { class: "row", style: "margin-top:16px;gap:8px;align-items:flex-end",
                ui::Field { label: t(locale, "Retention days").to_string(),
                    ui::TextInput { value: "{retention_days}", kind: "number", oninput: move |v| retention_days.set(v) }
                }
                ui::Button { onclick: purge, {t(locale, "Purge deleted records")} }
            }
        }
    }
}

/// Base64 for a data-URL download (the JSON is already UTF-8 text).
fn base64_json(value: String) -> String {
    base64_bytes(value.as_bytes())
}

fn base64_bytes(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Documents issued for a student (ID cards, certificates) that were stored
/// on the server and can be downloaded again.
#[component]
fn AttachmentsCard(student_id: String) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::AttachmentItem>::new);
    let mut file = use_signal(|| None::<api::AttachmentData>);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let id = student_id.clone();
        spawn(async move {
            match api::student_attachments(id).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Issued documents").to_string(),
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if let Some(data) = file() {
                a {
                    class: "btn btn-sm",
                    style: "margin-bottom:8px",
                    href: "data:{data.content_type};base64,{data.data_base64}",
                    download: "{data.file_name}",
                    {t(locale, "Download PDF")}
                }
            }
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "File")} }
                        th { {t(locale, "Size")} }
                        th { {t(locale, "By")} }
                        th { {t(locale, "When")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { class: "small", "{row.file_name}" }
                                td { class: "num xs muted", {format!("{} KB", (row.size_bytes / 1024).max(1))} }
                                td { class: "xs muted", {row.uploaded_by_name.clone().unwrap_or_default()} }
                                td { class: "xs muted", "{row.created_at}" }
                                td { class: "right",
                                    ui::Button {
                                        small: true,
                                        onclick: {
                                            let id = row.id.clone();
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::attachment_download(id).await {
                                                        Ok(Some(data)) => file.set(Some(data)),
                                                        Ok(None) => error.set(Some("File not found".into())),
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        {t(locale, "Download")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Fees
// ---------------------------------------------------------------------------

#[component]
fn Fees() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut tab = use_signal(|| "invoices".to_string());
    let mut invoices = use_signal(Vec::<InvoiceListItem>::new);
    let [mut payments] = [use_signal(Vec::<PaymentListItem>::new)];
    let mut dues = use_signal(|| None::<DuesSummaryView>);
    let mut error = use_signal(|| None::<String>);
    let mut revision = use_signal(|| 0u64);
    let mut selected = use_signal(|| None::<InvoiceListItem>);
    let mut receipt = use_signal(|| None::<Receipt>);
    let mut receipt_pdf = use_signal(|| None::<(String, String)>);

    use_effect(move || {
        let _ = revision();
        let current = tab();
        spawn(async move {
            if current == "invoices" {
                match api::fees_invoices(None, None, Some(100), Some(0)).await {
                    Ok(page) => invoices.set(page.items),
                    Err(err) => error.set(Some(err.to_string())),
                }
            } else if current == "payments" {
                match api::fees_payments(Some(100), Some(0)).await {
                    Ok(page) => payments.set(page.items),
                    Err(err) => error.set(Some(err.to_string())),
                }
            }
            if let Ok(summary) = api::fees_dues().await {
                dues.set(Some(summary));
            }
        });
    });

    let invoice_rows = invoices()
        .into_iter()
        .map(|invoice| {
            let balance = invoice.total_minor - invoice.paid_minor;
            let collect_target = invoice.clone();
            let pay_target = invoice.id.clone();
            rsx! {
                tr { key: "{invoice.id}",
                    td { span { class: "mono small", "{invoice.invoice_number}" } }
                    td {
                        div { style: "font-weight:600", "{invoice.student_name}" }
                        div { class: "xs muted", "{invoice.admission_number}" }
                    }
                    td { "{invoice.installment_label}" }
                    td { "{invoice.due_on}" }
                    td { class: "right num", {Money::from_minor(invoice.total_minor).format_inr()} }
                    td { class: "right num", {Money::from_minor(balance).format_inr()} }
                    td { span { class: if invoice.status == "paid" { "badge badge-positive" } else if invoice.status == "partially_paid" { "badge badge-warning" } else { "badge" }, "{invoice.status}" } }
                    td { class: "right",
                        ui::Button {
                            small: true,
                            disabled: balance <= 0,
                            onclick: move |_| selected.set(Some(collect_target.clone())),
                            {t(locale, "Collect")}
                        }
                        ui::Button {
                            small: true,
                            disabled: balance <= 0,
                            onclick: {
                                let invoice_id = pay_target.clone();
                                move |_| {
                                    let invoice_id = invoice_id.clone();
                                    spawn(async move {
                                        match api::payment_create_order(invoice_id.clone()).await {
                                            Ok(order) => {
                                                match (order.sandbox_payment_id, order.sandbox_signature) {
                                                    (Some(payment_id), Some(signature)) => {
                                                        match api::payment_settle(invoice_id, order.order_id, payment_id, signature).await {
                                                            Ok(value) => receipt.set(Some(value)),
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    }
                                                    _ => error.set(Some("Complete the checkout with the payment gateway".into())),
                                                }
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Pay online")}
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>();

    let payment_rows = payments()
        .into_iter()
        .map(|payment| {
            rsx! {
                tr { key: "{payment.id}",
                    td { class: "mono small", "{payment.receipt_number}" }
                    td { "{payment.student_name}" }
                    td { "{payment.invoice_number.clone().unwrap_or_default()}" }
                    td { class: "right num", {Money::from_minor(payment.amount_minor).format_inr()} }
                    td { span { class: "badge", "{payment.method}" } }
                    td { class: "xs muted", "{payment.paid_at}" }
                    td { class: "right",
                        ui::Button {
                            small: true,
                            onclick: {
                                let payment_id = payment.id.clone();
                                move |_| {
                                    let payment_id = payment_id.clone();
                                    spawn(async move {
                                        match api::fee_receipt_pdf(payment_id.clone()).await {
                                            Ok(data) => receipt_pdf.set(Some((payment_id, data))),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            "Receipt"
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Finance",
                title: t(locale, "Fees").to_string(),
                subtitle: Some("Invoices, collections and outstanding dues.".into()),
            }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            if let Some(summary) = dues() {
                div { class: "bento", style: "margin-bottom:16px",
                    div { class: "card span-3", div { class: "stat",
                        span { class: "stat-label", "Billed" }
                        span { class: "stat-value", {Money::from_minor(summary.billed_minor).format_inr()} }
                    } }
                    div { class: "card span-3", div { class: "stat",
                        span { class: "stat-label", "Collected" }
                        span { class: "stat-value", {Money::from_minor(summary.collected_minor).format_inr()} }
                    } }
                    div { class: "card span-3", div { class: "stat",
                        span { class: "stat-label", "Outstanding" }
                        span { class: "stat-value", {Money::from_minor(summary.outstanding_minor).format_inr()} }
                    } }
                    div { class: "card span-3", div { class: "stat",
                        span { class: "stat-label", "Students with dues" }
                        span { class: "stat-value num", "{summary.students_with_dues}" }
                    } }
                }
            }
            if let Some(last_receipt) = receipt() {
                div { class: "card", style: "border-color:var(--positive);margin-bottom:16px",
                    div { class: "row",
                        div {
                            div { style: "font-weight:650", "Payment recorded · {last_receipt.receipt_number}" }
                            div { class: "small muted", "{last_receipt.student_name} · {last_receipt.invoice_number} · remaining {Money::from_minor(last_receipt.remaining_minor).format_inr()}" }
                        }
                        span { class: "spacer" }
                        ui::Button { small: true, onclick: move |_| receipt.set(None), {t(locale, "Dismiss")} }
                    }
                }
            }
            ui::Tabs {
                items: vec![
                    ("invoices".into(), t(locale, "Invoices").to_string()),
                    ("payments".into(), t(locale, "Payments").to_string()),
                    ("ledger".into(), t(locale, "Ledger").to_string()),
                    ("concessions".into(), t(locale, "Concessions").to_string()),
                    ("structures".into(), t(locale, "Structures").to_string()),
                ],
                active: tab(),
                onselect: move |value| tab.set(value),
            }
            if tab() == "invoices" {
                ui::Table {
                    headers: vec![
                    t(locale, "Invoice").to_string(),
                    t(locale, "Student").to_string(),
                    t(locale, "Installment").to_string(),
                    t(locale, "Due").to_string(),
                    t(locale, "Total").to_string(),
                    t(locale, "Balance").to_string(),
                    t(locale, "Status").to_string(),
                    String::new(),
                ],
                    {invoice_rows.into_iter()}
                }
            } else if tab() == "payments" {
                div { class: "stack",
                    ui::Table {
                        headers: vec![
                        t(locale, "Receipt").to_string(),
                        t(locale, "Student").to_string(),
                        t(locale, "Invoice").to_string(),
                        t(locale, "Total").to_string(),
                        t(locale, "Method").to_string(),
                        t(locale, "Due").to_string(),
                        String::new(),
                    ],
                        {payment_rows.into_iter()}
                    }
                    if let Some((id, data)) = receipt_pdf() {
                        a {
                            class: "btn btn-sm",
                            href: "data:application/pdf;base64,{data}",
                            download: "receipt-{id}.pdf",
                            "Download receipt PDF"
                        }
                    }
                    RefundsCard { payments: payments(), on_change: move |_| revision += 1 }
                }
            } else if tab() == "ledger" {
                LedgerTab {}
            } else if tab() == "concessions" {
                ConcessionsCard {}
            } else {
                StructuresCard {}
            }
            if let Some(invoice) = selected() {
                CollectModal {
                    invoice: invoice.clone(),
                    on_close: move |_| selected.set(None),
                    on_collected: move |value: Receipt| {
                        selected.set(None);
                        receipt.set(Some(value));
                        revision += 1;
                    },
                }
            }
        }
    }
}

/// Daily cash reconciliation: close a business day with a counted amount.
#[component]
fn CashClosingCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::CashClosingItem>::new);
    let mut date = use_signal(|| chrono::Utc::now().date_naive().to_string());
    let mut counted = use_signal(String::new);
    let mut notes = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::fee_cash_closings(Some(30)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let close = move |_| {
        let counted_value: Option<i64> = counted().trim().parse().ok();
        spawn(async move {
            match api::fee_cash_close(
                date(),
                counted_value,
                (!notes().is_empty()).then_some(notes()),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Cash day closed".into()));
                    counted.set(String::new());
                    notes.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Cash closing").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Date").to_string(), required: true,
                    input { class: "input", r#type: "date", value: "{date}", oninput: move |e: FormEvent| date.set(e.value()) }
                }
                ui::Field { label: t(locale, "Counted (paise)").to_string(),
                    ui::TextInput { value: "{counted}", kind: "number", oninput: move |v| counted.set(v) }
                }
                ui::Field { label: t(locale, "Notes").to_string(),
                    ui::TextInput { value: "{notes}", oninput: move |v| notes.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: close, {t(locale, "Close cash day")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Date")} }
                        th { {t(locale, "Opening")} }
                        th { {t(locale, "Collections")} }
                        th { {t(locale, "Refunds")} }
                        th { {t(locale, "Closing")} }
                        th { {t(locale, "Counted (paise)")} }
                        th { {t(locale, "Variance")} }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { "{row.business_date}" }
                                td { class: "right num", {Money::from_minor(row.opening_minor).format_inr()} }
                                td { class: "right num", {Money::from_minor(row.collections_minor).format_inr()} }
                                td { class: "right num", {Money::from_minor(row.refunds_minor).format_inr()} }
                                td { class: "right num", {Money::from_minor(row.closing_minor).format_inr()} }
                                td { class: "right num", {row.counted_minor.map(|v| Money::from_minor(v).format_inr()).unwrap_or_default()} }
                                td { class: "right num",
                                    if let Some(variance) = row.variance_minor {
                                        span { class: if variance == 0 { "badge badge-positive" } else { "badge badge-warning" },
                                            {Money::from_minor(variance).format_inr()}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Fee structures and bulk invoice generation.
#[component]
fn StructuresCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut structures = use_signal(Vec::<api::FeeStructureItem>::new);
    let mut programs = use_signal(Vec::<api::LookupOption>::new);
    let mut name = use_signal(String::new);
    let mut category = use_signal(String::new);
    let mut program = use_signal(String::new);
    let mut components = use_signal(|| "Tuition = 50000\nLibrary = 2000".to_string());
    let mut due_on = use_signal(|| chrono::Utc::now().date_naive().to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::fee_structures().await {
                Ok(list) => structures.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::master_programs().await {
                programs.set(list);
            }
        });
    });

    let program_options = std::iter::once((String::new(), t(locale, "All programmes").to_string()))
        .chain(programs().into_iter().map(|p| (p.id, p.label)))
        .collect::<Vec<_>>();

    let create = move |_| {
        let parsed = components()
            .lines()
            .filter_map(|line| {
                let (label, amount) = line.split_once('=')?;
                let amount: i64 = amount.trim().parse().ok()?;
                (!label.trim().is_empty()).then(|| api::FeeComponentItem {
                    name: label.trim().to_string(),
                    amount_minor: amount,
                })
            })
            .collect::<Vec<_>>();
        let program_value = program();
        spawn(async move {
            match api::fee_structure_create(
                name(),
                (!category().is_empty()).then_some(category()),
                (!program_value.is_empty()).then_some(program_value),
                parsed,
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Fee structure created".into()));
                    name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let generate = move |id: String| {
        let due = due_on();
        spawn(async move {
            match api::fee_structure_generate(id, due).await {
                Ok(count) => {
                    message.set(Some(format!("{count} invoice(s) generated")));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "stack",
            if let Some(message) = message() { div { class: "badge badge-positive", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", "{message}" } }
            ui::Card { title: t(locale, "New fee structure").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Name").to_string(), required: true,
                        ui::TextInput { value: "{name}", oninput: move |v| name.set(v) }
                    }
                    ui::Field { label: t(locale, "Category").to_string(),
                        ui::TextInput { value: "{category}", oninput: move |v| category.set(v) }
                    }
                    ui::Field { label: t(locale, "Programme").to_string(),
                        ui::SelectInput { value: program(), options: program_options, onchange: move |value| program.set(value) }
                    }
                }
                ui::Field { label: t(locale, "Components").to_string(), hint: Some("One per line: Name = amount in paise".into()),
                    textarea { class: "textarea", rows: "3", value: "{components}", oninput: move |e: FormEvent| components.set(e.value()) }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { onclick: create, {t(locale, "Create structure")} }
                }
            }
            ui::Card { title: t(locale, "Fee structures").to_string(),
                div { class: "row", style: "margin-bottom:8px;gap:8px;align-items:flex-end",
                    ui::Field { label: t(locale, "Invoice due date").to_string(),
                        input { class: "input", r#type: "date", value: "{due_on}", oninput: move |e: FormEvent| due_on.set(e.value()) }
                    }
                }
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Name")} }
                            th { {t(locale, "Programme")} }
                            th { {t(locale, "Components")} }
                            th { {t(locale, "Total")} }
                            th { {t(locale, "Invoices")} }
                            th { "" }
                        } }
                        tbody {
                            for structure in structures() {
                                tr { key: "{structure.id}",
                                    td { style: "font-weight:600", "{structure.name}" }
                                    td { class: "small", {structure.program_name.clone().unwrap_or_default()} }
                                    td { class: "xs muted",
                                        {structure.components.iter().map(|c| format!("{} {}", c.name, Money::from_minor(c.amount_minor).format_inr())).collect::<Vec<_>>().join(" · ")}
                                    }
                                    td { class: "right num", {Money::from_minor(structure.total_minor).format_inr()} }
                                    td { class: "num", "{structure.invoices}" }
                                    td { class: "right",
                                        ui::Button { small: true, disabled: !structure.is_active,
                                            onclick: {
                                                let id = structure.id.clone();
                                                move |_| generate(id.clone())
                                            },
                                            {t(locale, "Generate invoices")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Fee concessions: request, approval and application to open invoices.
#[component]
fn ConcessionsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::FeeConcessionItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| "percent".to_string());
    let mut rate = use_signal(|| "10".to_string());
    let mut fixed = use_signal(String::new);
    let mut valid_from = use_signal(String::new);
    let mut valid_to = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::fee_concessions(None, Some(100)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::student_lookup(None).await {
                if student().is_empty()
                    && let Some(first) = list.first()
                {
                    student.set(first.id.clone());
                }
                students.set(list);
            }
        });
    });

    let student_options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let create = move |_| {
        let is_percent = kind() == "percent";
        let rate_bp = is_percent
            .then(|| (rate().trim().parse::<f64>().unwrap_or(0.0) * 100.0).round() as i32);
        let fixed_minor = (!is_percent).then(|| fixed().trim().parse::<i64>().unwrap_or(0));
        let from = valid_from();
        let to = valid_to();
        spawn(async move {
            match api::fee_concession_create(
                student(),
                name(),
                kind(),
                rate_bp,
                fixed_minor,
                (!from.is_empty()).then_some(from),
                (!to.is_empty()).then_some(to),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Concession requested".into()));
                    name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let decide = move |id: String, approve: bool| {
        spawn(async move {
            match api::fee_concession_decide(id, approve).await {
                Ok(applied) => {
                    message.set(Some(if approve {
                        format!(
                            "Concession approved; {} applied",
                            Money::from_minor(applied).format_inr()
                        )
                    } else {
                        "Concession rejected".into()
                    }));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "stack",
            if let Some(message) = message() { div { class: "badge badge-positive", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", "{message}" } }
            ui::Card { title: t(locale, "New concession").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Student").to_string(), required: true,
                        ui::SelectInput { value: student(), options: student_options, onchange: move |value| student.set(value) }
                    }
                    ui::Field { label: t(locale, "Name").to_string(), required: true,
                        ui::TextInput { value: "{name}", oninput: move |v| name.set(v) }
                    }
                    ui::Field { label: t(locale, "Kind").to_string(),
                        ui::SelectInput {
                            value: kind(),
                            options: vec![
                                ("percent".into(), t(locale, "Percent").to_string()),
                                ("fixed".into(), t(locale, "Fixed amount").to_string()),
                            ],
                            onchange: move |value| kind.set(value),
                        }
                    }
                    if kind() == "percent" {
                        ui::Field { label: t(locale, "Percent").to_string(),
                            ui::TextInput { value: "{rate}", kind: "number", oninput: move |v| rate.set(v) }
                        }
                    } else {
                        ui::Field { label: t(locale, "Amount (paise)").to_string(),
                            ui::TextInput { value: "{fixed}", kind: "number", oninput: move |v| fixed.set(v) }
                        }
                    }
                    ui::Field { label: t(locale, "From").to_string(),
                        input { class: "input", r#type: "date", value: "{valid_from}", oninput: move |e: FormEvent| valid_from.set(e.value()) }
                    }
                    ui::Field { label: t(locale, "To").to_string(),
                        input { class: "input", r#type: "date", value: "{valid_to}", oninput: move |e: FormEvent| valid_to.set(e.value()) }
                    }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { onclick: create, {t(locale, "Request concession")} }
                }
            }
            ui::Card { title: t(locale, "Concessions").to_string(),
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Student")} }
                            th { {t(locale, "Name")} }
                            th { {t(locale, "Kind")} }
                            th { {t(locale, "Value")} }
                            th { {t(locale, "Status")} }
                            th { "" }
                        } }
                        tbody {
                            for row in rows() {
                                tr { key: "{row.id}",
                                    td {
                                        div { style: "font-weight:600", "{row.student_name}" }
                                        div { class: "xs muted", "{row.admission_number}" }
                                    }
                                    td { "{row.name}" }
                                    td { span { class: "badge", "{row.kind}" } }
                                    td { class: "num",
                                        if row.kind == "percent" {
                                            {format!("{:.2}%", row.rate_bp.unwrap_or(0) as f64 / 100.0)}
                                        } else {
                                            {Money::from_minor(row.fixed_minor.unwrap_or(0)).format_inr()}
                                        }
                                    }
                                    td { span { class: if row.status == "approved" { "badge badge-positive" } else if row.status == "rejected" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                    td { class: "right",
                                        if row.status == "pending" {
                                            ui::Button {
                                                small: true,
                                                variant: ui::ButtonVariant::Primary,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| decide(id.clone(), true)
                                                },
                                                {t(locale, "Approve")}
                                            }
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| decide(id.clone(), false)
                                                },
                                                {t(locale, "Reject")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Refund requests against collected payments, with approval.
#[component]
fn RefundsCard(payments: Vec<PaymentListItem>, on_change: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut refunds = use_signal(Vec::<api::FeeRefundItem>::new);
    let mut payment = use_signal(String::new);
    let mut amount = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::fee_refunds(Some(50)).await {
                Ok(rows) => refunds.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let payment_options = payments
        .iter()
        .filter(|p| p.status == "success")
        .map(|p| {
            (
                p.id.clone(),
                format!(
                    "{} · {} · {}",
                    p.receipt_number,
                    p.student_name,
                    Money::from_minor(p.amount_minor).format_inr()
                ),
            )
        })
        .collect::<Vec<_>>();

    let request = move |_| {
        let value: i64 = amount().trim().parse().unwrap_or(0);
        if payment().is_empty() || value <= 0 || reason().trim().is_empty() {
            error.set(Some("Choose a payment, an amount and a reason".into()));
            return;
        }
        spawn(async move {
            match api::fee_refund_request(payment(), value, reason()).await {
                Ok(_) => {
                    message.set(Some("Refund requested".into()));
                    amount.set(String::new());
                    reason.set(String::new());
                    revision += 1;
                    on_change.call(());
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let decide = move |id: String, approve: bool| {
        spawn(async move {
            match api::fee_refund_decide(id, approve).await {
                Ok(_) => {
                    message.set(Some(if approve {
                        "Refund processed".into()
                    } else {
                        "Refund rejected".into()
                    }));
                    revision += 1;
                    on_change.call(());
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Refunds").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Payment").to_string(),
                    ui::SelectInput { value: payment(), options: payment_options, onchange: move |value| payment.set(value) }
                }
                ui::Field { label: t(locale, "Amount (paise)").to_string(),
                    ui::TextInput { value: "{amount}", kind: "number", oninput: move |v| amount.set(v) }
                }
                ui::Field { label: t(locale, "Reason").to_string(),
                    ui::TextInput { value: "{reason}", oninput: move |v| reason.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: request, {t(locale, "Request refund")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Receipt")} }
                        th { {t(locale, "Student")} }
                        th { {t(locale, "Total")} }
                        th { {t(locale, "Reason")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for refund in refunds() {
                            tr { key: "{refund.id}",
                                td { class: "mono small", "{refund.receipt_number}" }
                                td { "{refund.student_name}" }
                                td { class: "right num", {Money::from_minor(refund.amount_minor).format_inr()} }
                                td { "{refund.reason}" }
                                td { span { class: "badge", "{refund.status}" } }
                                td { class: "right",
                                    if refund.status == "pending" {
                                        ui::Button {
                                            small: true,
                                            variant: ui::ButtonVariant::Primary,
                                            onclick: {
                                                let id = refund.id.clone();
                                                move |_| decide(id.clone(), true)
                                            },
                                            {t(locale, "Process")}
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = refund.id.clone();
                                                move |_| decide(id.clone(), false)
                                            },
                                            {t(locale, "Reject")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Chart of accounts, voucher posting and the trial balance.
#[component]
fn LedgerTab() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut heads = use_signal(Vec::<api::AccountHeadItem>::new);
    let mut vouchers = use_signal(Vec::<api::VoucherItem>::new);
    let mut balance = use_signal(|| None::<api::TrialBalance>);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    let mut voucher_date = use_signal(|| chrono::Utc::now().date_naive().to_string());
    let mut narration = use_signal(String::new);
    let mut debit_head = use_signal(String::new);
    let mut credit_head = use_signal(String::new);
    let mut amount = use_signal(String::new);
    let mut head_code = use_signal(String::new);
    let mut head_name = use_signal(String::new);
    let mut head_kind = use_signal(|| "asset".to_string());

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::accounting_heads().await {
                Ok(rows) => {
                    if debit_head().is_empty()
                        && let Some(first) = rows.first()
                    {
                        debit_head.set(first.id.clone());
                    }
                    if credit_head().is_empty()
                        && let Some(first) = rows.first()
                    {
                        credit_head.set(first.id.clone());
                    }
                    heads.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(rows) = api::accounting_vouchers(Some(50)).await {
                vouchers.set(rows);
            }
            if let Ok(data) = api::accounting_trial_balance().await {
                balance.set(Some(data));
            }
        });
    });

    let head_options = heads()
        .into_iter()
        .map(|h| (h.id, format!("{} · {}", h.code, h.name)))
        .collect::<Vec<_>>();

    let post = move |_| {
        let value: i64 = amount().trim().parse().unwrap_or(0);
        if value <= 0 {
            error.set(Some("Enter an amount in paise".into()));
            return;
        }
        if debit_head() == credit_head() {
            error.set(Some("Debit and credit accounts must differ".into()));
            return;
        }
        spawn(async move {
            let lines = vec![
                api::VoucherLineInput {
                    account_head_id: debit_head(),
                    debit_minor: value,
                    credit_minor: 0,
                    narration: None,
                },
                api::VoucherLineInput {
                    account_head_id: credit_head(),
                    debit_minor: 0,
                    credit_minor: value,
                    narration: None,
                },
            ];
            match api::accounting_post_voucher(voucher_date(), narration(), lines).await {
                Ok(_) => {
                    message.set(Some("Voucher posted".into()));
                    narration.set(String::new());
                    amount.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let create_head = move |_| {
        spawn(async move {
            match api::accounting_create_head(head_code(), head_name(), head_kind()).await {
                Ok(_) => {
                    message.set(Some("Account head created".into()));
                    head_code.set(String::new());
                    head_name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
        if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
        div { class: "stack",
            ui::Card { title: t(locale, "Post voucher").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Date").to_string(), required: true,
                        input { class: "input", r#type: "date", value: "{voucher_date}", oninput: move |e: FormEvent| voucher_date.set(e.value()) }
                    }
                    ui::Field { label: t(locale, "Debit").to_string(), required: true,
                        ui::SelectInput { value: debit_head(), options: head_options.clone(), onchange: move |value| debit_head.set(value) }
                    }
                    ui::Field { label: t(locale, "Credit").to_string(), required: true,
                        ui::SelectInput { value: credit_head(), options: head_options.clone(), onchange: move |value| credit_head.set(value) }
                    }
                    ui::Field { label: t(locale, "Amount (paise)").to_string(), required: true,
                        ui::TextInput { value: "{amount}", kind: "number", oninput: move |v| amount.set(v) }
                    }
                    ui::Field { label: t(locale, "Narration").to_string(),
                        ui::TextInput { value: "{narration}", oninput: move |v| narration.set(v) }
                    }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { variant: ui::ButtonVariant::Primary, onclick: post, {t(locale, "Post voucher")} }
                }
            }
            ui::Card { title: t(locale, "Trial balance").to_string(),
                if let Some(data) = balance() {
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr { th { {t(locale, "Code")} } th { {t(locale, "Account head")} } th { {t(locale, "Kind")} } th { {t(locale, "Debit")} } th { {t(locale, "Credit")} } } }
                            tbody {
                                for line in data.lines.clone() {
                                    tr { key: "{line.account_head_id}",
                                        td { class: "mono small", "{line.code}" }
                                        td { "{line.name}" }
                                        td { span { class: "badge", "{line.kind}" } }
                                        td { class: "right num", {Money::from_minor(line.debit_minor).format_inr()} }
                                        td { class: "right num", {Money::from_minor(line.credit_minor).format_inr()} }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "row", style: "margin-top:8px;gap:16px;flex-wrap:wrap",
                        span { class: "small", {format!("{} {}", t(locale, "Debit"), Money::from_minor(data.total_debit_minor).format_inr())} }
                        span { class: "small", {format!("{} {}", t(locale, "Credit"), Money::from_minor(data.total_credit_minor).format_inr())} }
                        span { class: "small", {format!("{} {}", t(locale, "Income"), Money::from_minor(data.income_minor).format_inr())} }
                        span { class: "small", {format!("{} {}", t(locale, "Expense"), Money::from_minor(data.expense_minor).format_inr())} }
                        span { class: "small", {format!("{} {}", t(locale, "Net"), Money::from_minor(data.net_minor).format_inr())} }
                    }
                } else {
                    ui::Skeleton { height: 120 }
                }
            }
            ui::Card { title: t(locale, "Chart of accounts").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Code").to_string(), required: true,
                        ui::TextInput { value: "{head_code}", oninput: move |v| head_code.set(v) }
                    }
                    ui::Field { label: t(locale, "Name").to_string(), required: true,
                        ui::TextInput { value: "{head_name}", oninput: move |v| head_name.set(v) }
                    }
                    ui::Field { label: t(locale, "Kind").to_string(),
                        ui::SelectInput {
                            value: head_kind(),
                            options: vec![
                                ("asset".into(), "Asset".into()),
                                ("liability".into(), "Liability".into()),
                                ("income".into(), "Income".into()),
                                ("expense".into(), "Expense".into()),
                                ("equity".into(), "Equity".into()),
                            ],
                            onchange: move |value| head_kind.set(value),
                        }
                    }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { onclick: create_head, {t(locale, "Add account head")} }
                }
                div { class: "table-wrap", style: "margin-top:12px",
                    table { class: "table",
                        thead { tr { th { {t(locale, "Code")} } th { {t(locale, "Name")} } th { {t(locale, "Kind")} } } }
                        tbody {
                            for head in heads() {
                                tr { key: "{head.id}",
                                    td { class: "mono small", "{head.code}" }
                                    td { "{head.name}" }
                                    td { span { class: "badge", "{head.kind}" } }
                                }
                            }
                        }
                    }
                }
            }
            ui::Card { title: t(locale, "Vouchers").to_string(),
                ui::Table {
                    headers: vec![
                        t(locale, "Voucher").to_string(),
                        t(locale, "Date").to_string(),
                        t(locale, "Narration").to_string(),
                        t(locale, "Total").to_string(),
                        t(locale, "Status").to_string(),
                    ],
                    for voucher in vouchers() {
                        tr { key: "{voucher.id}",
                            td { class: "mono small", "{voucher.voucher_number}" }
                            td { "{voucher.voucher_date}" }
                            td { "{voucher.narration}" }
                            td { class: "right num", {Money::from_minor(voucher.total_minor).format_inr()} }
                            td { span { class: "badge", "{voucher.status}" } }
                        }
                    }
                }
            }
            CashClosingCard {}
        }
    }
}

#[component]
fn CollectModal(
    invoice: InvoiceListItem,
    on_close: EventHandler<()>,
    on_collected: EventHandler<Receipt>,
) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let balance = invoice.total_minor - invoice.paid_minor;
    let mut amount = use_signal(|| Money::from_minor(balance).minor().to_string());
    let mut method = use_signal(|| "upi".to_string());
    let mut reference = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let invoice_id = invoice.id.clone();

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        let invoice_id = invoice_id.clone();
        spawn(async move {
            let parsed = amount()
                .trim()
                .parse::<i64>()
                .map_err(|_| "Enter the amount in paise (for example 150000 = ₹1,500)".to_string());
            match parsed {
                Err(message) => error.set(Some(message)),
                Ok(amount_minor) => {
                    let input = CollectPaymentInput {
                        invoice_id,
                        amount_minor,
                        method: method(),
                        reference: {
                            let value = reference();
                            (!value.is_empty()).then_some(value)
                        },
                        notes: None,
                        client_ref: None,
                    };
                    match api::fees_collect(input).await {
                        Ok(receipt) => on_collected.call(receipt),
                        Err(err) => error.set(Some(err.to_string())),
                    }
                }
            }
            busy.set(false);
        });
    };

    rsx! {
        ui::Modal { title: "Collect payment · {invoice.invoice_number}", open: true, onclose: move |_| on_close.call(()),
            dl { class: "kv",
                dt { "Student" } dd { "{invoice.student_name}" }
                dt { "Outstanding" } dd { class: "num", {Money::from_minor(balance).format_inr()} }
            }
            form { onsubmit: submit,
                div { class: "form-row", style: "margin-top:12px",
                    ui::Field { label: t(locale, "Amount (paise)").to_string(), required: true, hint: Some("150000 paise = ₹1,500".into()),
                        ui::TextInput { value: "{amount}", oninput: move |value| amount.set(value) }
                    }
                    ui::Field { label: t(locale, "Method").to_string(),
                        ui::SelectInput {
                            value: "{method}",
                            options: vec![
                                ("upi".into(), "UPI".into()),
                                ("cash".into(), "Cash".into()),
                                ("cheque".into(), "Cheque".into()),
                                ("dd".into(), "Demand draft".into()),
                                ("card".into(), "Card".into()),
                                ("netbanking".into(), "Net banking".into()),
                            ],
                            onchange: move |value| method.set(value),
                        }
                    }
                    ui::Field { label: t(locale, "Reference").to_string(),
                        ui::TextInput { value: "{reference}", oninput: move |value| reference.set(value) }
                    }
                }
                if let Some(message) = error() {
                    div { class: "badge badge-danger", style: "margin-top:8px", "{message}" }
                }
                div { class: "row", style: "justify-content:flex-end;margin-top:16px",
                    ui::Button { onclick: move |_| on_close.call(()), "Cancel" }
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(), {t(locale, "Record payment")} }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Attendance
// ---------------------------------------------------------------------------

fn default_mark(marks: &std::collections::BTreeMap<String, String>, student_id: &str) -> String {
    marks
        .get(student_id)
        .cloned()
        .unwrap_or_else(|| "present".to_string())
}

#[component]
fn Attendance() -> Element {
    let mut sessions = use_signal(Vec::<AttendanceSessionItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<AttendanceSessionItem>);
    let mut roster = use_signal(Vec::<RosterItem>::new);
    let mut marks = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);

    use_effect(move || {
        spawn(async move {
            match api::attendance_sessions(None, None, Some(50)).await {
                Ok(rows) => sessions.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let detail = match (selected(), roster()) {
        (Some(session), rows) if !rows.is_empty() => {
            let session_id = session.id.clone();
            let legend = ["present", "absent", "late", "excused"];
            rsx! {
                ui::Card { title: "Mark attendance · {session.subject_name} · {session.section_name}",
                    div { class: "xs muted", style: "margin-bottom:8px",
                        "Session {session.session_date} · slot {session.slot_start}–{session.slot_end}"
                    }
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr { th { {t(locale, "Student")} } th { {t(locale, "Admission no")} } th { {t(locale, "Mark")} } } }
                            tbody {
                                for student in rows {
                                    tr { key: "{student.student_id}",
                                        td { "{student.full_name}" }
                                        td { class: "mono small", "{student.admission_number}" }
                                        td {
                                            div { class: "row-tight",
                                                for option in legend {
                                                    button {
                                                        key: "{option}",
                                                        r#type: "button",
                                                        class: if default_mark(&marks(), &student.student_id) == option { "btn btn-sm btn-primary" } else { "btn btn-sm" },
                                                        onclick: {
                                                            let student_id = student.student_id.clone();
                                                            move |_| {
                                                                let mut map = marks();
                                                                map.insert(student_id.clone(), option.to_string());
                                                                marks.set(map);
                                                            }
                                                        },
                                                        "{option}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "row", style: "justify-content:flex-end;margin-top:12px",
                        if saved() { span { class: "badge badge-positive", {t(locale, "Saved")} } }
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            onclick: move |_| {
                                let session_id = session_id.clone();
                                saved.set(false);
                                spawn(async move {
                                    let records: Vec<(String, String)> = marks().into_iter().collect();
                                    match api::attendance_save(session_id, records).await {
                                        Ok(_) => saved.set(true),
                                        Err(err) => error.set(Some(err.to_string())),
                                    }
                                });
                            },
                            {t(locale, "Save attendance")}
                        }
                    }
                }
            }
        }
        (Some(_), _) => rsx! { ui::Skeleton { height: 160 } },
        (None, _) => rsx! {
            ui::EmptyState { title: t(locale, "Select a session").to_string(), body: Some(t(locale, "Choose a class session to mark attendance.").to_string()) }
        },
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Academics",
                title: t(locale, "Attendance").to_string(),
                subtitle: Some("Faculty mark attendance per session; offline writes sync on the native apps.".into()),
            }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            div { class: "split",
                div { class: "master-list",
                    for session in sessions() {
                        button {
                            r#type: "button",
                            key: "{session.id}",
                            class: if selected().map(|s| s.id == session.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let session = session.clone();
                                move |_| {
                                    let id = session.id.clone();
                                    selected.set(Some(session.clone()));
                                    saved.set(false);
                                    spawn(async move {
                                        match api::attendance_roster(id).await {
                                            Ok(rows) => {
                                                let initial = rows
                                                    .iter()
                                                    .map(|r| {
                                                        (r.student_id.clone(), r.mark.clone().unwrap_or_else(|| "present".to_string()))
                                                    })
                                                    .collect();
                                                marks.set(initial);
                                                roster.set(rows);
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small truncate", style: "font-weight:600", "{session.subject_name}" }
                                div { class: "xs muted", "{session.section_name} · {session.session_date}" }
                            }
                            span { class: "badge", "{session.marked}/{session.total_students}" }
                        }
                    }
                    if sessions().is_empty() {
                        div { class: "empty", "No sessions yet" }
                    }
                }
                {detail}
            }
            LeavesCard {}
        }
    }
}

/// Student leave requests: filing and approval.
#[component]
fn LeavesCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::StudentLeaveItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut leave_type = use_signal(|| "medical".to_string());
    let mut starts_on = use_signal(String::new);
    let mut ends_on = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::student_leaves(None, Some(50), Some(0)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::student_lookup(None).await {
                students.set(list);
            }
        });
    });

    let options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let file_leave = move |_| {
        spawn(async move {
            let student_value = student();
            let target = (!student_value.is_empty()).then_some(student_value);
            match api::student_leave_request(target, leave_type(), starts_on(), ends_on(), reason())
                .await
            {
                Ok(_) => {
                    message.set(Some("Leave filed".into()));
                    reason.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Leave requests").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Student").to_string(),
                    ui::SelectInput {
                        value: student(),
                        options: [("".to_string(), t(locale, "Myself").to_string())].into_iter().chain(options).collect::<Vec<_>>(),
                        onchange: move |value| student.set(value),
                    }
                }
                ui::Field { label: t(locale, "Leave type").to_string(),
                    ui::SelectInput {
                        value: leave_type(),
                        options: vec![
                            ("medical".into(), t(locale, "Medical").to_string()),
                            ("casual".into(), t(locale, "Casual").to_string()),
                            ("duty".into(), t(locale, "Duty").to_string()),
                        ],
                        onchange: move |value| leave_type.set(value),
                    }
                }
                ui::Field { label: t(locale, "From").to_string(), required: true,
                    input { class: "input", r#type: "date", value: "{starts_on}", oninput: move |e: FormEvent| starts_on.set(e.value()) }
                }
                ui::Field { label: t(locale, "To").to_string(), required: true,
                    input { class: "input", r#type: "date", value: "{ends_on}", oninput: move |e: FormEvent| ends_on.set(e.value()) }
                }
                ui::Field { label: t(locale, "Reason").to_string(), required: true,
                    ui::TextInput { value: "{reason}", oninput: move |v| reason.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: file_leave, {t(locale, "File leave")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Student")} }
                        th { {t(locale, "Leave type")} }
                        th { {t(locale, "From")} }
                        th { {t(locale, "To")} }
                        th { {t(locale, "Days")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td {
                                    div { style: "font-weight:600", "{row.student_name}" }
                                    div { class: "xs muted", "{row.admission_number}" }
                                }
                                td { span { class: "badge", "{row.leave_type}" } }
                                td { "{row.starts_on}" }
                                td { "{row.ends_on}" }
                                td { class: "num", "{row.days}" }
                                td { span { class: if row.status == "approved" { "badge badge-positive" } else if row.status == "rejected" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                td { class: "right",
                                    if row.status == "pending" {
                                        ui::Button {
                                            small: true,
                                            variant: ui::ButtonVariant::Primary,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::student_leave_decide(id, true).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Approve")}
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::student_leave_decide(id, false).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Reject")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Exams
// ---------------------------------------------------------------------------

#[component]
fn Exams() -> Element {
    let mut events = use_signal(Vec::<ExamEventItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<ExamEventItem>);
    let mut roster = use_signal(Vec::<MarkRosterItem>::new);
    let mut entries = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);

    use_effect(move || {
        spawn(async move {
            match api::exams_events(Some(50)).await {
                Ok(rows) => events.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let grid = if let Some(event) = selected() {
        rsx! {
            ui::Card { title: "Marks entry · {event.name}",
                div { class: "xs muted", style: "margin-bottom:8px", "Max marks {event.max_marks} · {event.subject_name}" }
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr { th { {t(locale, "Student")} } th { {t(locale, "Admission no")} } th { {t(locale, "Marks")} } th { {t(locale, "Max")} } } }
                        tbody {
                            for student in roster() {
                                tr { key: "{student.student_id}",
                                    td { "{student.full_name}" }
                                    td { class: "mono small", "{student.admission_number}" }
                                    td {
                                        input {
                                            class: "input",
                                            style: "max-width:120px",
                                            value: entries().get(&student.student_id).cloned().unwrap_or_default(),
                                            oninput: {
                                                let student_id = student.student_id.clone();
                                                move |event: FormEvent| {
                                                    let mut map = entries();
                                                    map.insert(student_id.clone(), event.value());
                                                    entries.set(map);
                                                }
                                            },
                                        }
                                    }
                                    td { class: "num", "{student.max_marks}" }
                                }
                            }
                        }
                    }
                }
                div { class: "row", style: "justify-content:flex-end;margin-top:12px",
                    if saved() { span { class: "badge badge-positive", {t(locale, "Saved")} } }
                    ui::Button {
                        variant: ui::ButtonVariant::Primary,
                        onclick: {
                            let event_id = event.id.clone();
                            move |_| {
                                let event_id = event_id.clone();
                                saved.set(false);
                                spawn(async move {
                                    let parsed: Vec<(String, Option<f64>)> = entries()
                                        .into_iter()
                                        .map(|(student, value)| (student, value.trim().parse::<f64>().ok()))
                                        .collect();
                                    match api::exams_save_marks(event_id, parsed).await {
                                        Ok(_) => saved.set(true),
                                        Err(err) => error.set(Some(err.to_string())),
                                    }
                                });
                            }
                        },
                        {t(locale, "Save marks")}
                    }
                }
            }
        }
    } else {
        rsx! {
            ui::EmptyState { title: t(locale, "Select an exam").to_string(), body: Some(t(locale, "Choose an exam event to enter marks.").to_string()) }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Academics", title: t(locale, "Exams").to_string(), subtitle: Some("Exam events, marks entry and results.".into()) }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            div { class: "split",
                div { class: "master-list",
                    for event in events() {
                        button {
                            r#type: "button",
                            key: "{event.id}",
                            class: if selected().map(|s| s.id == event.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let event = event.clone();
                                move |_| {
                                    let id = event.id.clone();
                                    selected.set(Some(event.clone()));
                                    saved.set(false);
                                    spawn(async move {
                                        match api::exams_roster(id).await {
                                            Ok(rows) => {
                                                let existing = rows
                                                    .iter()
                                                    .filter_map(|r| r.obtained.map(|v| (r.student_id.clone(), format!("{v}"))))
                                                    .collect();
                                                entries.set(existing);
                                                roster.set(rows);
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small truncate", style: "font-weight:600", "{event.subject_name}" }
                                div { class: "xs muted", "{event.exam_date} · {event.exam_type}" }
                            }
                            span { class: "badge", "{event.status}" }
                        }
                    }
                    if events().is_empty() { div { class: "empty", "No exam events" } }
                }
                {grid}
            }
            ExamConfigCard {}
        }
    }
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

#[component]
fn Notifications() -> Element {
    let mut items = use_signal(Vec::<NotificationItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut revision = use_signal(|| 0u64);
    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(rows) = api::notifications_list().await {
                items.set(rows);
            }
        });
    });
    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Inbox",
                title: t(locale, "Notifications").to_string(),
                actions: Some(rsx! {
                    ui::Button {
                        onclick: move |_| {
                            spawn(async move {
                                let _ = api::notifications_read_all().await;
                                revision += 1;
                            });
                        },
                        "Mark all read"
                    }
                }),
            }
            div { class: "stack",
                for item in items() {
                    div { key: "{item.id}", class: "card",
                        div { class: "row",
                            div {
                                div { style: "font-weight:650", "{item.title}" }
                                div { class: "small muted", "{item.body}" }
                                div { class: "xs muted", "{item.created_at}" }
                            }
                            span { class: "spacer" }
                            if !item.read {
                                ui::Button {
                                    small: true,
                                    onclick: {
                                        let id = item.id.clone();
                                        move |_| {
                                            let id = id.clone();
                                            spawn(async move {
                                                let _ = api::notification_read(id).await;
                                                revision += 1;
                                            });
                                        }
                                    },
                                    "Mark read"
                                }
                            } else {
                                ui::Badge { tone: "badge-positive", "Read" }
                            }
                        }
                    }
                }
                if items().is_empty() {
                    ui::EmptyState { title: {t(locale, "Inbox zero")}.to_string(), body: Some("No notifications yet.".to_string()) }
                }
            }
            TemplatesCard {}
        }
    }
}

// ---------------------------------------------------------------------------
// Audit log
// ---------------------------------------------------------------------------

#[component]
fn Audit() -> Element {
    let mut items = use_signal(Vec::<AuditItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    use_effect(move || {
        spawn(async move {
            if let Ok(rows) = api::audit_recent(Some(100)).await {
                items.set(rows);
            }
        });
    });
    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Administration", title: t(locale, "Audit log").to_string(), subtitle: Some("Every create, update and delete with actor and source.".into()) }
            ui::Table {
                headers: vec![
                    t(locale, "When").to_string(),
                    t(locale, "Actor").to_string(),
                    t(locale, "Action").to_string(),
                    t(locale, "Entity").to_string(),
                    t(locale, "Entity id").to_string(),
                    t(locale, "IP").to_string(),
                ],
                for entry in items() {
                    tr { key: "{entry.id}",
                        td { class: "xs muted nowrap", "{entry.occurred_at}" }
                        td { "{entry.actor_name.clone().unwrap_or_else(|| \"system\".into())}" }
                        td { span { class: "badge", "{entry.action}" } }
                        td { "{entry.entity}" }
                        td { class: "mono xs", "{entry.entity_id.clone().unwrap_or_default()}" }
                        td { class: "xs muted", "{entry.ip.clone().unwrap_or_default()}" }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Generic module page
// ---------------------------------------------------------------------------

struct OpsField {
    key: &'static str,
    label: &'static str,
    kind: &'static str,
    options: Vec<(&'static str, &'static str)>,
}

fn ops_fields(module: &str) -> Vec<OpsField> {
    let f = |key, label, kind| OpsField {
        key,
        label,
        kind,
        options: vec![],
    };
    match module {
        "events" => vec![
            f("title", "Title", "text"),
            f("description", "Description", "textarea"),
            f("starts_at", "Starts at", "datetime-local"),
            f("ends_at", "Ends at", "datetime-local"),
            f("venue", "Venue", "text"),
        ],
        "helpdesk" => vec![
            f("subject", "Subject", "text"),
            f("description", "Description", "textarea"),
            OpsField {
                key: "priority",
                label: "Priority",
                kind: "select",
                options: vec![
                    ("normal", "Normal"),
                    ("high", "High"),
                    ("urgent", "Urgent"),
                    ("low", "Low"),
                ],
            },
        ],
        "library" => vec![
            f("title", "Title", "text"),
            f("author", "Author", "text"),
            f("isbn", "ISBN", "text"),
        ],
        "transport" => vec![
            f("name", "Route name", "text"),
            f("code", "Code", "text"),
            f("fee_minor", "Fee (paise)", "number"),
        ],
        "lms" => vec![
            f("title", "Course title", "text"),
            f("description", "Description", "textarea"),
        ],
        "inventory" => vec![
            f("sku", "SKU", "text"),
            f("name", "Item name", "text"),
            f("category", "Category", "text"),
        ],
        "placement" => vec![f("name", "Company", "text"), f("sector", "Sector", "text")],
        "accreditation" => vec![
            f("name", "Framework", "text"),
            f("version", "Version", "text"),
        ],
        _ => Vec::new(),
    }
}

#[component]
fn OpsInput(
    kind: String,
    options: Vec<(String, String)>,
    value: String,
    onchange: EventHandler<String>,
) -> Element {
    match kind.as_str() {
        "select" => rsx! {
            ui::SelectInput { value: value.clone(), options, onchange: move |v| onchange.call(v) }
        },
        "textarea" => rsx! {
            ui::TextArea { value: value.clone(), oninput: move |v| onchange.call(v) }
        },
        other => {
            let input_type = other.to_string();
            rsx! {
                input {
                    class: "input",
                    r#type: input_type,
                    value: "{value}",
                    oninput: move |event: FormEvent| onchange.call(event.value()),
                }
            }
        }
    }
}

#[component]
fn ModulePage(module: String) -> Element {
    let mut overview = use_signal(|| None::<api::ModuleOverview>);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut error = use_signal(|| None::<String>);
    let mut form = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut edits = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut revision = use_signal(|| 0u64);
    let module_key = module.clone();

    use_effect(move || {
        let _ = revision();
        let key = module_key.clone();
        let limit = if prefs.lite() { 25 } else { 100 };
        spawn(async move {
            match api::module_overview(key, Some(limit)).await {
                Ok(data) => overview.set(Some(data)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let fields = ops_fields(&module);
    let submit = {
        let module = module.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let module = module.clone();
            spawn(async move {
                let values: Vec<(String, String)> = form().into_iter().collect();
                match api::module_create(module, values).await {
                    Ok(_) => {
                        form.set(std::collections::BTreeMap::new());
                        revision += 1;
                    }
                    Err(err) => error.set(Some(err.to_string())),
                }
            });
        }
    };

    let create_card = if fields.is_empty() {
        rsx! {}
    } else {
        rsx! {
            ui::Card { title: "Add record",
                form { onsubmit: submit,
                    div { class: "form-row",
                        for field in fields {
                            ui::Field { key: "{field.key}", label: field.label.to_string(),
                                OpsInput {
                                    kind: field.kind.to_string(),
                                    options: field.options.iter().map(|(value, label)| (value.to_string(), label.to_string())).collect(),
                                    value: form().get(field.key).cloned().unwrap_or_default(),
                                    onchange: {
                                        let key = field.key.to_string();
                                        move |value: String| {
                                            let mut map = form();
                                            map.insert(key.clone(), value);
                                            form.set(map);
                                        }
                                    },
                                }
                            }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Save")} }
                    }
                }
            }
            div { style: "height:16px" }
        }
    };

    let body = match overview() {
        None => rsx! { ui::Skeleton { height: 240 } },
        Some(data) => {
            let records = data.records.clone();
            rsx! {
                ui::PageHeader {
                    eyebrow: "Module".to_string(),
                    title: data.title.clone(),
                    subtitle: Some(format!("{} records", data.count)),
                }
                ui::VirtualTable {
                    headers: vec![
                        t(locale, "Record").to_string(),
                        t(locale, "Detail").to_string(),
                        t(locale, "Status").to_string(),
                    ],
                    rows: data.records.into_iter().map(|r| vec![r.title, r.subtitle, r.status]).collect(),
                }
                div { class: "card", style: "margin-top:12px",
                    div { class: "card-header", h3 { class: "card-title", {t(locale, "Manage records")} } }
                    for record in records {
                        div { key: "{record.id}", class: "row", style: "margin-bottom:8px",
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{record.title}" }
                                div { class: "xs muted", "{record.subtitle}" }
                            }
                            input {
                                class: "input",
                                style: "max-width:260px",
                                placeholder: t(locale, "New value"),
                                "aria-label": t(locale, "New value"),
                                value: edits().get(&record.id).cloned().unwrap_or_default(),
                                oninput: {
                                    let id = record.id.clone();
                                    move |event: FormEvent| {
                                        let mut map = edits();
                                        map.insert(id.clone(), event.value());
                                        edits.set(map);
                                    }
                                },
                            }
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = record.id.clone();
                                    let module = module.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let module = module.clone();
                                        let value = edits().get(&id).cloned().unwrap_or_default();
                                        spawn(async move {
                                            match api::module_update(module, id, value).await {
                                                Ok(_) => revision += 1,
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Save")}
                            }
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = record.id.clone();
                                    let module = module.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let module = module.clone();
                                        spawn(async move {
                                            match api::module_delete(module, id).await {
                                                Ok(_) => revision += 1,
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Delete")}
                            }
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "page",
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            {create_card}
            {body}
        }
    }
}

/// Grading scales and exam schemes.
#[component]
fn ExamConfigCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut scales = use_signal(Vec::<api::GradingScaleItem>::new);
    let mut schemes = use_signal(Vec::<api::ExamSchemeItem>::new);
    let mut programs = use_signal(Vec::<api::LookupOption>::new);
    let mut scale_name = use_signal(String::new);
    let mut bands = use_signal(|| {
        "O = 90-100\nA = 80-89\nB = 70-79\nC = 60-69\nD = 50-59\nF = 0-49".to_string()
    });
    let mut make_default = use_signal(|| true);
    let mut scheme_name = use_signal(String::new);
    let mut scheme_program = use_signal(String::new);
    let mut scheme_scale = use_signal(String::new);
    let mut pass_percent = use_signal(|| "40".to_string());
    let mut scheme_components = use_signal(|| "Internal = 30\nExternal = 70".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::grading_scales().await {
                Ok(list) => {
                    if scheme_scale().is_empty()
                        && let Some(default) = list.iter().find(|s| s.is_default)
                    {
                        scheme_scale.set(default.id.clone());
                    }
                    scales.set(list);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::exam_schemes().await {
                schemes.set(list);
            }
            if let Ok(list) = api::master_programs().await {
                programs.set(list);
            }
        });
    });

    let program_options = std::iter::once((String::new(), t(locale, "All programmes").to_string()))
        .chain(programs().into_iter().map(|p| (p.id, p.label)))
        .collect::<Vec<_>>();
    let scale_options = scales()
        .into_iter()
        .map(|s| (s.id, s.name))
        .collect::<Vec<_>>();

    let create_scale = move |_| {
        let mut parsed = Vec::new();
        for line in bands().lines() {
            let Some((grade, range)) = line.split_once('=') else {
                continue;
            };
            let Some((min, max)) = range.trim().split_once('-') else {
                continue;
            };
            let min: f64 = min.trim().parse().unwrap_or(-1.0);
            let max: f64 = max.trim().parse().unwrap_or(-1.0);
            if min < 0.0 || max < 0.0 {
                continue;
            }
            parsed.push(api::GradeBandItem {
                grade: grade.trim().to_string(),
                min_bp: (min * 100.0).round() as i32,
                max_bp: (max * 100.0).round() as i32,
            });
        }
        let default = make_default();
        spawn(async move {
            match api::grading_scale_create(scale_name(), parsed, default).await {
                Ok(_) => {
                    message.set(Some("Grading scale created".into()));
                    scale_name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let create_scheme = move |_| {
        let mut components = Vec::new();
        for line in scheme_components().lines() {
            let Some((name, weight)) = line.split_once('=') else {
                continue;
            };
            let weight: f64 = weight.trim().parse().unwrap_or(0.0);
            if name.trim().is_empty() || weight <= 0.0 {
                continue;
            }
            components.push(api::SchemeComponentItem {
                name: name.trim().to_string(),
                weight_bp: (weight * 100.0).round() as i32,
            });
        }
        let pass: f64 = pass_percent().trim().parse().unwrap_or(40.0);
        let program = scheme_program();
        let scale = scheme_scale();
        spawn(async move {
            match api::exam_scheme_create(
                scheme_name(),
                (!program.is_empty()).then_some(program),
                components,
                (!scale.is_empty()).then_some(scale),
                (pass * 100.0).round() as i32,
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Exam scheme created".into()));
                    scheme_name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Grading scales").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Name").to_string(), required: true,
                    ui::TextInput { value: "{scale_name}", oninput: move |v| scale_name.set(v) }
                }
                label { class: "row", style: "gap:6px;align-items:center",
                    input { r#type: "checkbox", checked: make_default(), onchange: move |_| make_default.toggle() }
                    span { class: "small", {t(locale, "Default")} }
                }
            }
            ui::Field { label: t(locale, "Bands").to_string(), hint: Some("One per line: Grade = min-max percent".into()),
                textarea { class: "textarea", rows: "4", value: "{bands}", oninput: move |e: FormEvent| bands.set(e.value()) }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: create_scale, {t(locale, "Create grading scale")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Name")} }
                        th { {t(locale, "Bands")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for scale in scales() {
                            tr { key: "{scale.id}",
                                td { style: "font-weight:600", "{scale.name}" }
                                td { class: "xs muted",
                                    {scale.bands.iter().map(|b| format!("{} {:.0}-{:.0}%", b.grade, b.min_bp as f64 / 100.0, b.max_bp as f64 / 100.0)).collect::<Vec<_>>().join(" · ")}
                                }
                                td {
                                    if scale.is_default { span { class: "badge badge-positive", {t(locale, "Default")} } }
                                }
                                td { class: "right",
                                    ui::Button {
                                        small: true,
                                        disabled: scale.is_default,
                                        onclick: {
                                            let id = scale.id.clone();
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::grading_scale_set_default(id).await {
                                                        Ok(_) => revision += 1,
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        {t(locale, "Set default")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Exam schemes").to_string(),
            div { class: "form-row",
                ui::Field { label: t(locale, "Name").to_string(), required: true,
                    ui::TextInput { value: "{scheme_name}", oninput: move |v| scheme_name.set(v) }
                }
                ui::Field { label: t(locale, "Programme").to_string(),
                    ui::SelectInput { value: scheme_program(), options: program_options, onchange: move |value| scheme_program.set(value) }
                }
                ui::Field { label: t(locale, "Grading scale").to_string(),
                    ui::SelectInput { value: scheme_scale(), options: scale_options, onchange: move |value| scheme_scale.set(value) }
                }
                ui::Field { label: t(locale, "Pass percent").to_string(),
                    ui::TextInput { value: "{pass_percent}", kind: "number", oninput: move |v| pass_percent.set(v) }
                }
            }
            ui::Field { label: t(locale, "Components").to_string(), hint: Some("One per line: Name = weight percent".into()),
                textarea { class: "textarea", rows: "2", value: "{scheme_components}", oninput: move |e: FormEvent| scheme_components.set(e.value()) }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: create_scheme, {t(locale, "Create scheme")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Name")} }
                        th { {t(locale, "Programme")} }
                        th { {t(locale, "Components")} }
                        th { {t(locale, "Pass percent")} }
                        th { {t(locale, "Events")} }
                        th { "" }
                    } }
                    tbody {
                        for scheme in schemes() {
                            tr { key: "{scheme.id}",
                                td { style: "font-weight:600", "{scheme.name}" }
                                td { class: "small", {scheme.program_name.clone().unwrap_or_default()} }
                                td { class: "xs muted",
                                    {scheme.components.iter().map(|c| format!("{} {:.0}%", c.name, c.weight_bp as f64 / 100.0)).collect::<Vec<_>>().join(" · ")}
                                }
                                td { class: "num", {format!("{:.0}%", scheme.pass_percent_bp as f64 / 100.0)} }
                                td { class: "num", "{scheme.events}" }
                                td { class: "right",
                                    ui::Button {
                                        small: true,
                                        onclick: {
                                            let id = scheme.id.clone();
                                            let active = scheme.is_active;
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::exam_scheme_set_active(id, !active).await {
                                                        Ok(_) => revision += 1,
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        if scheme.is_active { {t(locale, "Disable")} } else { {t(locale, "Enable")} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Results
// ---------------------------------------------------------------------------

#[component]
fn Results() -> Element {
    let mut rows = use_signal(Vec::<ResultListItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut marksheet = use_signal(|| None::<(String, String)>);
    let mut terms = use_signal(Vec::<api::LookupOption>::new);
    let mut term = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut message = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_terms().await {
                if term().is_empty()
                    && let Some(first) = list.first()
                {
                    term.set(first.id.clone());
                }
                terms.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let term_id = term();
            match api::results_list(
                (!term_id.is_empty()).then_some(term_id),
                None,
                Some(100),
                Some(0),
            )
            .await
            {
                Ok(page) => rows.set(page.items),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let term_options = terms()
        .into_iter()
        .map(|t| (t.id, t.label))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Academics",
                title: t(locale, "Results").to_string(),
                subtitle: Some("Approved results can be published once any embargo has lifted.".into()),
                actions: Some(rsx! {
                    ui::Button {
                        variant: ui::ButtonVariant::Primary,
                        disabled: term().is_empty(),
                        onclick: move |_| {
                            let term_id = term();
                            spawn(async move {
                                match api::results_publish(term_id).await {
                                    Ok(count) => { message.set(Some(format!("Published {count} results"))); revision += 1; }
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            });
                        },
                        {t(locale, "Publish approved")}
                    }
                }),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "table-toolbar", style: "border:1px solid var(--rule);border-radius:var(--radius-lg);margin-bottom:12px",
                span { class: "xs muted", {t(locale, "Term")} }
                ui::SelectInput {
                    value: term(),
                    options: term_options,
                    onchange: move |value| { term.set(value); revision += 1; },
                }
            }
            ui::Table {
                headers: vec![
                    t(locale, "Student").to_string(),
                    t(locale, "Admission no").to_string(),
                    t(locale, "Term").to_string(),
                    t(locale, "SGPA").to_string(),
                    t(locale, "CGPA").to_string(),
                    t(locale, "Status").to_string(),
                    String::new(),
                ],
                for row in rows() {
                    tr { key: "{row.id}",
                        td { style: "font-weight:600", "{row.student_name}" }
                        td { class: "mono small", "{row.admission_number}" }
                        td { "{row.term_name}" }
                        td { class: "num", {row.sgpa_hundredths.map(|v| format!("{:.2}", v as f64 / 100.0)).unwrap_or_default()} }
                        td { class: "num", {row.cgpa_hundredths.map(|v| format!("{:.2}", v as f64 / 100.0)).unwrap_or_default()} }
                        td { span { class: if row.status == "published" { "badge badge-positive" } else { "badge" }, "{row.status}" } }
                        td { class: "right",
                            ui::Button { small: true,
                                onclick: {
                                    let id = row.id.clone();
                                    let admission = row.admission_number.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let admission = admission.clone();
                                        spawn(async move {
                                            match api::result_marksheet_pdf(id).await {
                                                Ok(data) => marksheet.set(Some((format!("marksheet-{admission}.pdf"), data))),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Marksheet")}
                            }
                        }
                    }
                }
            }
            if let Some((file_name, data)) = marksheet() {
                a {
                    class: "btn btn-sm",
                    style: "margin-top:8px",
                    href: "data:application/pdf;base64,{data}",
                    download: "{file_name}",
                    {t(locale, "Download marksheet")}
                }
            }
            RevaluationCard {}
        }
    }
}

/// Revaluation requests: filing, revision and rejection.
#[component]
fn RevaluationCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut requests = use_signal(Vec::<api::RevaluationItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut courses = use_signal(Vec::<api::ResultCourseItem>::new);
    let mut student = use_signal(String::new);
    let [mut course] = [use_signal(String::new)];
    let mut reason = use_signal(String::new);
    let mut fee = use_signal(|| "0".to_string());
    let mut revised = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        let target = student();
        spawn(async move {
            match api::revaluations(None, Some(100)).await {
                Ok(list) => requests.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::student_lookup(None).await {
                students.set(list);
            }
            match api::result_courses((!target.is_empty()).then_some(target)).await {
                Ok(list) => {
                    if let Some(first) = list.first() {
                        course.set(first.id.clone());
                    }
                    courses.set(list);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let student_options = std::iter::once((String::new(), t(locale, "Myself").to_string()))
        .chain(students().into_iter().map(|s| (s.id, s.label)))
        .collect::<Vec<_>>();
    let course_options = courses()
        .into_iter()
        .map(|c| {
            (
                c.id,
                format!(
                    "{} · {} · {:.1}%",
                    c.subject_name,
                    c.grade,
                    c.percentage_bp as f64 / 100.0
                ),
            )
        })
        .collect::<Vec<_>>();

    let request = move |_| {
        let fee_value: i64 = fee().trim().parse().unwrap_or(0);
        let target = student();
        spawn(async move {
            match api::revaluation_request(
                course(),
                (!target.is_empty()).then_some(target),
                reason(),
                fee_value,
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Revaluation requested".into()));
                    reason.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let resolve = move |id: String, revise: bool| {
        let value: Option<i32> = if revise {
            let percent: f64 = revised().trim().parse().unwrap_or(-1.0);
            (percent >= 0.0).then(|| (percent * 100.0).round() as i32)
        } else {
            None
        };
        spawn(async move {
            match api::revaluation_resolve(id, revise, value).await {
                Ok(_) => {
                    message.set(Some(if revise {
                        "Result revised".into()
                    } else {
                        "Revaluation rejected".into()
                    }));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Revaluations").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Student").to_string(),
                    ui::SelectInput { value: student(), options: student_options, onchange: move |value| student.set(value) }
                }
                ui::Field { label: t(locale, "Subject").to_string(), required: true,
                    ui::SelectInput { value: course(), options: course_options, onchange: move |value| course.set(value) }
                }
                ui::Field { label: t(locale, "Reason").to_string(), required: true,
                    ui::TextInput { value: "{reason}", oninput: move |v| reason.set(v) }
                }
                ui::Field { label: t(locale, "Fee (paise)").to_string(),
                    ui::TextInput { value: "{fee}", kind: "number", oninput: move |v| fee.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: request, {t(locale, "Request revaluation")} }
            }
            div { class: "row", style: "margin-top:16px;gap:8px;align-items:flex-end",
                ui::Field { label: t(locale, "Revised percent").to_string(),
                    ui::TextInput { value: "{revised}", kind: "number", oninput: move |v| revised.set(v) }
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Student")} }
                        th { {t(locale, "Subject")} }
                        th { {t(locale, "Original")} }
                        th { {t(locale, "Revised")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for row in requests() {
                            tr { key: "{row.id}",
                                td {
                                    div { style: "font-weight:600", "{row.student_name}" }
                                    div { class: "xs muted", "{row.admission_number}" }
                                }
                                td { "{row.subject_name}" }
                                td { class: "num", {row.original_bp.map(|v| format!("{:.1}%", v as f64 / 100.0)).unwrap_or_default()} }
                                td { class: "num", {row.revised_bp.map(|v| format!("{:.1}%", v as f64 / 100.0)).unwrap_or_default()} }
                                td { span { class: "badge", "{row.state}" } }
                                td { class: "right",
                                    if ["requested", "fee_pending", "under_review"].contains(&row.state.as_str()) {
                                        ui::Button {
                                            small: true,
                                            variant: ui::ButtonVariant::Primary,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| resolve(id.clone(), true)
                                            },
                                            {t(locale, "Revise")}
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| resolve(id.clone(), false)
                                            },
                                            {t(locale, "Reject")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Roles (RBAC editor)
// ---------------------------------------------------------------------------

#[component]
fn PermissionChip(
    code: String,
    label: String,
    active: bool,
    ontoggle: EventHandler<String>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if active { "badge badge-accent" } else { "badge" },
            "aria-pressed": active,
            onclick: move |_| ontoggle.call(code.clone()),
            "{label}"
        }
    }
}

#[component]
fn Roles() -> Element {
    let mut roles = use_signal(Vec::<RoleListItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<RoleListItem>);
    let mut permissions = use_signal(std::collections::BTreeSet::<String>::new);
    let mut message = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);
    let mut revision = use_signal(|| 0u64);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::roles_list().await {
                Ok(rows) => roles.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let editor = match selected() {
        None => rsx! {
            ui::Card { title: t(locale, "Permissions").to_string(),
                ui::EmptyState { title: t(locale, "Select a role").to_string(), body: Some(t(locale, "Choose a role on the left to review its grants.").to_string()) }
            }
        },
        Some(role) => {
            let role_id = role.id.clone();
            rsx! {
                ui::Card {
                    title: "Permissions · {role.label}",
                    actions: Some(rsx! {
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            onclick: move |_| {
                                let role_id = role_id.clone();
                                let granted: Vec<String> = permissions().into_iter().collect();
                                spawn(async move {
                                    match api::role_save(role_id, granted).await {
                                        Ok(_) => { message.set(Some("Permissions saved".into())); revision += 1; }
                                        Err(err) => error.set(Some(err.to_string())),
                                    }
                                });
                            },
                            {t(locale, "Save permissions")}
                        }
                    }),
                    div { class: "xs muted", style: "margin-bottom:8px",
                        "{role.name} · {role.permission_count} grants at load · role id {role.id}"
                    }
                    for module in campus_domain::rbac::Module::ALL {
                        div { key: "{module}", class: "form-section",
                            div { class: "form-section-title", "{module}" }
                            div { class: "row", style: "gap:6px",
                                for action in campus_domain::rbac::Action::ALL {
                                    {
                                        let code = format!("{module}:{action}");
                                        let active = permissions().contains(&code);
                                        rsx! {
                                            PermissionChip {
                                                key: "{code}",
                                                code: code.clone(),
                                                label: action.to_string(),
                                                active,
                                                ontoggle: move |toggled: String| {
                                                    let mut current = permissions();
                                                    if !current.remove(&toggled) {
                                                        current.insert(toggled);
                                                    }
                                                    permissions.set(current);
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Administration",
                title: t(locale, "Roles & permissions").to_string(),
                subtitle: Some("Customisable role-based access control. Built-in roles are templates and can be edited.".into()),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for role in roles() {
                        button {
                            r#type: "button",
                            key: "{role.id}",
                            class: if selected().map(|s| s.id == role.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let role = role.clone();
                                move |_| {
                                    selected.set(Some(role.clone()));
                                    let id = role.id.clone();
                                    spawn(async move {
                                        match api::role_permissions(id).await {
                                            Ok(perms) => permissions.set(perms.into_iter().collect()),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{role.label}" }
                                div { class: "xs muted", "{role.name}" }
                            }
                            span { class: "badge", "{role.permission_count}" }
                        }
                    }
                }
                {editor}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Timetable
// ---------------------------------------------------------------------------

fn weekday_name(day: i16) -> &'static str {
    match day {
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        _ => "Sunday",
    }
}

fn parse_time(value: &str) -> i16 {
    let mut parts = value.split(':');
    let hours: i16 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let minutes: i16 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    hours * 60 + minutes
}

fn format_time(minutes: i16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[component]
fn Timetable() -> Element {
    let mut sections = use_signal(Vec::<api::LookupOption>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut subjects = use_signal(Vec::<api::LookupOption>::new);
    let mut faculty = use_signal(Vec::<api::LookupOption>::new);
    let mut entries = use_signal(Vec::<api::TimetableItem>::new);
    let mut section_id = use_signal(String::new);
    let mut subject_id = use_signal(String::new);
    let mut faculty_id = use_signal(String::new);
    let mut weekday = use_signal(|| 1i16);
    let mut start = use_signal(|| "09:00".to_string());
    let mut end = use_signal(|| "10:00".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_sections().await {
                sections.set(list);
            }
            if let Ok(list) = api::master_subjects().await {
                subjects.set(list);
            }
            if let Ok(list) = api::timetable_faculty().await {
                faculty.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let section = section_id();
            if section.is_empty() {
                entries.set(Vec::new());
                return;
            }
            match api::timetable_list(Some(section), None).await {
                Ok(rows) => entries.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let section_options = sections()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let subject_options = subjects()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let faculty_options = faculty()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let submit = move |event: FormEvent| {
        event.prevent_default();
        error.set(None);
        message.set(None);
        spawn(async move {
            let input = api::TimetableInput {
                section_id: section_id(),
                subject_id: subject_id(),
                faculty_user_id: faculty_id(),
                room_id: None,
                term_id: None,
                weekday: weekday(),
                start_minute: parse_time(&start()),
                end_minute: parse_time(&end()),
                subject_name: None,
            };
            match api::timetable_save(input).await {
                Ok(_) => {
                    message.set(Some("Class added to the timetable".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Academics",
                title: t(locale, "Timetable").to_string(),
                subtitle: Some("Weekly grid with automatic faculty, room and section clash detection.".into()),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Card { title: t(locale, "Add class").to_string(),
                form { onsubmit: submit,
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Section").to_string(), required: true,
                            ui::SelectInput {
                                value: section_id(),
                                options: section_options,
                                onchange: move |value| { section_id.set(value); revision += 1; },
                            }
                        }
                        ui::Field { label: t(locale, "Subject").to_string(), required: true,
                            ui::SelectInput { value: subject_id(), options: subject_options, onchange: move |value| subject_id.set(value) }
                        }
                        ui::Field { label: t(locale, "Faculty").to_string(), required: true,
                            ui::SelectInput { value: faculty_id(), options: faculty_options, onchange: move |value| faculty_id.set(value) }
                        }
                        ui::Field { label: t(locale, "Weekday").to_string(),
                            ui::SelectInput {
                                value: weekday().to_string(),
                                options: (1..=5).map(|d| (d.to_string(), weekday_name(d).to_string())).collect(),
                                onchange: move |value: String| weekday.set(value.parse().unwrap_or(1)),
                            }
                        }
                        ui::Field { label: t(locale, "Start").to_string(),
                            input { class: "input", r#type: "time", value: "{start}", oninput: move |e: FormEvent| start.set(e.value()) }
                        }
                        ui::Field { label: t(locale, "End").to_string(),
                            input { class: "input", r#type: "time", value: "{end}", oninput: move |e: FormEvent| end.set(e.value()) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Add to timetable")} }
                    }
                }
            }
            div { style: "height:16px" }
            ui::Table {
                headers: vec![
                    t(locale, "Day").to_string(),
                    t(locale, "Time").to_string(),
                    t(locale, "Subject").to_string(),
                    t(locale, "Faculty").to_string(),
                    t(locale, "Room").to_string(),
                    String::new(),
                ],
                for entry in entries() {
                    tr { key: "{entry.id}",
                        td { "{weekday_name(entry.weekday)}" }
                        td { class: "num", "{format_time(entry.start_minute)}–{format_time(entry.end_minute)}" }
                        td { style: "font-weight:600", "{entry.subject_name}" }
                        td { "{entry.faculty_name}" }
                        td { "{entry.room_name.clone().unwrap_or_default()}" }
                        td { class: "right",
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = entry.id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        spawn(async move {
                                            let _ = api::timetable_delete(id).await;
                                            revision += 1;
                                        });
                                    }
                                },
                                {t(locale, "Remove")}
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Users
// ---------------------------------------------------------------------------

#[component]
fn Users() -> Element {
    let mut rows = use_signal(|| None::<ListResponse<UserListItem>>);
    let mut session = use_session();
    let caller = match session() {
        SessionState::SignedIn(user) => user,
        _ => return rsx! {},
    };
    let caller_is_super_admin = caller.is_super_admin;
    let caller_id = caller.user_id;
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut query = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut show_create = use_signal(|| false);
    let mut reset_link = use_signal(|| None::<(String, String)>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let q = query();
            let filter = (!q.is_empty()).then_some(q);
            match api::users_list(filter, Some(100), Some(0)).await {
                Ok(page) => rows.set(Some(page)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let table_rows = match rows() {
        None => rsx! { tr { td { colspan: "5", ui::Skeleton { height: 32 } } } },
        Some(page) => {
            let items = page.items;
            rsx! {
                for user in items {
                    tr { key: "{user.id}",
                        td {
                            div { style: "font-weight:600", "{user.display_name}" }
                            div { class: "xs muted", "{user.email}" }
                        }
                        td { class: "small", "{user.roles}" }
                        td { span { class: if user.status == "active" { "badge badge-positive" } else { "badge badge-warning" }, "{user.status}" } }
                        td { class: "xs muted", "{user.last_login_at.clone().unwrap_or_else(|| \"Never\".into())}" }
                        td { class: "right",
                            ui::Button {
                                small: true,
                                disabled: user.is_super_admin,
                                onclick: {
                                    let id = user.id.clone();
                                    let status = user.status.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let next = if status == "active" { "disabled" } else { "active" };
                                        spawn(async move {
                                            match api::user_set_status(id, next.to_string()).await {
                                                Ok(true) => { message.set(Some(format!("User {next}"))); revision += 1; }
                                                Ok(false) => message.set(Some("No change".into())),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                if user.status == "active" { "Disable" } else { "Enable" }
                            }
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = user.id.clone();
                                    let name = user.display_name.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let name = name.clone();
                                        spawn(async move {
                                            match api::password_reset_link(id).await {
                                                Ok(token) => reset_link.set(Some((name, token))),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Reset link")}
                            }
                            ui::Button {
                                small: true,
                                disabled: user.is_super_admin && !caller_is_super_admin
                                    || user.id == caller_id,
                                onclick: {
                                    let id = user.id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        spawn(async move {
                                            match api::impersonate_user(id).await {
                                                Ok(target) => session.set(SessionState::SignedIn(target)),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Impersonate")}
                            }
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Administration",
                title: t(locale, "Users").to_string(),
                subtitle: Some("Staff and portal accounts for this institution.".into()),
                actions: Some(rsx! {
                    ui::Button { variant: ui::ButtonVariant::Primary, onclick: move |_| show_create.set(true), {t(locale, "Invite user")} }
                }),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Table {
                headers: vec![
                    t(locale, "User").to_string(),
                    t(locale, "Roles").to_string(),
                    t(locale, "Status").to_string(),
                    t(locale, "Last login").to_string(),
                    String::new(),
                ],
                toolbar: Some(rsx! {
                    input {
                        class: "input",
                        placeholder: t(locale, "Search name or email…"),
                        "aria-label": t(locale, "Search name or email…"),
                        value: "{query}",
                        oninput: move |event| query.set(event.value()),
                        onkeydown: move |event: KeyboardEvent| {
                            if event.key() == Key::Enter { revision += 1; }
                        },
                    }
                    ui::Button { small: true, onclick: move |_| revision += 1, "Search" }
                }),
                {table_rows}
            }
            if let Some((name, token)) = reset_link() {
                div { class: "card", style: "margin-top:12px;padding:12px",
                    div { style: "font-weight:600", {format!("{} · {name}", t(locale, "Password reset link"))} }
                    div { class: "xs muted", style: "margin-top:4px",
                        {t(locale, "Share this link with the user; it expires in an hour and works once.")}
                    }
                    div { class: "row", style: "margin-top:8px;gap:8px",
                        input { class: "input mono", readonly: true, value: "/reset/{token}", onclick: move |event: MouseEvent| { let _ = event; } }
                        ui::Button {
                            small: true,
                            onclick: move |_| reset_link.set(None),
                            {t(locale, "Dismiss")}
                        }
                    }
                }
            }
            if show_create() {
                CreateUserModal {
                    on_close: move |_| show_create.set(false),
                    on_created: move |_| { show_create.set(false); revision += 1; message.set(Some("User created".into())); },
                }
            }
        }
    }
}

#[component]
fn CreateUserModal(on_close: EventHandler<()>, on_created: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut email = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut role = use_signal(String::new);
    let mut roles = use_signal(Vec::<api::LookupOption>::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::user_role_options().await {
                roles.set(list);
            }
        });
    });

    let submit = move |event: FormEvent| {
        event.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn(async move {
            let input = CreateUserInput {
                email: email(),
                display_name: name(),
                password: password(),
                role_id: {
                    let value = role();
                    (!value.is_empty()).then_some(value)
                },
            };
            match api::user_create(input).await {
                Ok(_) => on_created.call(()),
                Err(err) => error.set(Some(err.to_string())),
            }
            busy.set(false);
        });
    };

    let role_options = roles()
        .into_iter()
        .map(|r| (r.id, r.label))
        .collect::<Vec<_>>();

    rsx! {
        ui::Modal { title: "Invite user", open: true, onclose: move |_| on_close.call(()),
            form { onsubmit: submit,
                div { class: "form-row",
                    ui::Field { label: "Email", required: true,
                        ui::TextInput { value: "{email}", kind: "email", oninput: move |v| email.set(v) }
                    }
                    ui::Field { label: "Display name", required: true,
                        ui::TextInput { value: "{name}", oninput: move |v| name.set(v) }
                    }
                    ui::Field { label: t(locale, "Temporary password").to_string(), required: true, hint: Some("At least 10 characters; user must change it".into()),
                        ui::TextInput { value: "{password}", kind: "password", oninput: move |v| password.set(v) }
                    }
                    ui::Field { label: t(locale, "Role").to_string(),
                        ui::SelectInput { value: role(), options: role_options, onchange: move |v| role.set(v) }
                    }
                }
                if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-top:8px", "{message}" } }
                div { class: "row", style: "justify-content:flex-end;margin-top:16px",
                    ui::Button { onclick: move |_| on_close.call(()), "Cancel" }
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, disabled: busy(), {t(locale, "Create user")} }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Admissions
// ---------------------------------------------------------------------------

#[component]
fn Admissions() -> Element {
    let mut cycles = use_signal(Vec::<AdmissionCycleItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<AdmissionCycleItem>);
    let mut applicants = use_signal(|| None::<ListResponse<ApplicantItem>>);
    let mut sections = use_signal(Vec::<api::LookupOption>::new);
    let mut section_id = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut offer_pdf = use_signal(|| None::<(String, String)>);
    let mut applicant_docs = use_signal(Vec::<api::ApplicantDocumentItem>::new);
    let mut docs_for = use_signal(|| None::<String>);
    let mut applicant_doc_file = use_signal(|| None::<api::AttachmentData>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::admission_cycles().await {
                Ok(rows) => {
                    if selected().is_none()
                        && let Some(first) = rows.first()
                    {
                        selected.set(Some(first.clone()));
                    }
                    cycles.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::master_sections().await {
                if section_id().is_empty()
                    && let Some(first) = list.first()
                {
                    section_id.set(first.id.clone());
                }
                sections.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let Some(cycle) = selected() else {
                applicants.set(None);
                return;
            };
            match api::admission_applicants(cycle.id, None, None, Some(100), Some(0)).await {
                Ok(page) => applicants.set(Some(page)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let section_options = sections()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let selected_id = selected().map(|c| c.id).unwrap_or_default();

    let rows = match applicants() {
        None => rsx! { tr { td { colspan: "7", ui::Skeleton { height: 32 } } } },
        Some(page) => rsx! {
            for applicant in page.items {
                tr { key: "{applicant.id}",
                    td { class: "mono small", "{applicant.application_no}" }
                    td {
                        div { style: "font-weight:600", "{applicant.full_name}" }
                        div { class: "xs muted", "{applicant.email}" }
                        for (key, value) in applicant.custom_fields.clone() {
                            div { class: "xs muted", key: "{key}", "{key}: {value}" }
                        }
                    }
                    td { span { class: "badge", "{applicant.category}" } }
                    td { class: "num", {applicant.merit_score_bp.map(|v| format!("{:.2}%", v as f64 / 100.0)).unwrap_or_default()} }
                    td { class: "num", {applicant.merit_rank.map(|v| v.to_string()).unwrap_or_default()} }
                    td { span { class: if applicant.status == "admitted" { "badge badge-positive" } else if applicant.status == "offered" { "badge badge-accent" } else { "badge" }, "{applicant.status}" } }
                    td { class: "right",
                        if applicant.status == "offered" {
                            ui::Button {
                                small: true,
                                variant: ui::ButtonVariant::Primary,
                                onclick: {
                                    let id = applicant.id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let section = section_id();
                                        spawn(async move {
                                            match api::admission_admit(id, (!section.is_empty()).then_some(section)).await {
                                                Ok(_) => { message.set(Some("Applicant admitted and student record created".into())); revision += 1; }
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Admit")}
                            }
                        } else if matches!(applicant.status.as_str(), "submitted" | "verified" | "merit_listed") {
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = applicant.id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        spawn(async move {
                                            match api::admission_offer(id).await {
                                                Ok(_) => { message.set(Some("Offer issued".into())); revision += 1; }
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Offer")}
                            }
                        }
                        if matches!(applicant.status.as_str(), "offered" | "admitted") {
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = applicant.id.clone();
                                    let application_no = applicant.application_no.clone();
                                    move |_| {
                                        let id = id.clone();
                                        let application_no = application_no.clone();
                                        spawn(async move {
                                            match api::admission_offer_letter_pdf(id).await {
                                                Ok(data) => offer_pdf.set(Some((format!("offer-{application_no}.pdf"), data))),
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                {t(locale, "Offer letter")}
                            }
                        }
                        ui::Button {
                            small: true,
                            onclick: {
                                let id = applicant.id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::applicant_documents(id.clone()).await {
                                            Ok(list) => {
                                                applicant_docs.set(list);
                                                docs_for.set(Some(id));
                                                applicant_doc_file.set(None);
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Documents")}
                        }
                    }
                }
            }
        },
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Academics",
                title: t(locale, "Admissions").to_string(),
                subtitle: Some("Application cycles, merit ranking, offers and admission conversion.".into()),
                actions: Some(rsx! {
                    ui::Button {
                        variant: ui::ButtonVariant::Primary,
                        disabled: selected_id.is_empty(),
                        onclick: {
                            let cycle = selected_id.clone();
                            move |_| {
                                let cycle = cycle.clone();
                                spawn(async move {
                                    match api::admission_generate_merit(cycle).await {
                                        Ok(count) => { message.set(Some(format!("Merit list generated for {count} applicants"))); revision += 1; }
                                        Err(err) => error.set(Some(err.to_string())),
                                    }
                                });
                            }
                        },
                        {t(locale, "Generate merit list")}
                    }
                }),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for cycle in cycles() {
                        button {
                            r#type: "button",
                            key: "{cycle.id}",
                            class: if selected().map(|c| c.id == cycle.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let cycle = cycle.clone();
                                move |_| { selected.set(Some(cycle.clone())); revision += 1; }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small truncate", style: "font-weight:600", "{cycle.name}" }
                                div { class: "xs muted", "{cycle.program_name} · {cycle.academic_year}" }
                            }
                            span { class: "badge", "{cycle.applicant_count}" }
                        }
                    }
                    if cycles().is_empty() { div { class: "empty", "No admission cycles" } }
                }
                div { class: "stack",
                    if let Some(cycle) = selected() {
                        div { class: "card",
                            div { class: "row",
                                div {
                                    div { style: "font-weight:650", "{cycle.name}" }
                                    div { class: "xs muted", "{cycle.opens_on} → {cycle.closes_on} · {cycle.status}" }
                                }
                                span { class: "spacer" }
                                div { style: "min-width:220px",
                                    ui::SelectInput {
                                        value: section_id(),
                                        options: section_options,
                                        onchange: move |value| section_id.set(value),
                                    }
                                }
                            }
                        }
                        SeatMatrixCard { cycle_id: selected_id.clone() }
                        ApplicationFieldsCard {}
                    }
                    ui::Table {
                        headers: vec![
                            t(locale, "Application").to_string(),
                            t(locale, "Applicant").to_string(),
                            t(locale, "Category").to_string(),
                            t(locale, "Merit").to_string(),
                            t(locale, "Rank").to_string(),
                            t(locale, "Status").to_string(),
                            String::new(),
                        ],
                        {rows}
                    }
                    if let Some((file_name, data)) = offer_pdf() {
                        a {
                            class: "btn btn-sm",
                            href: "data:application/pdf;base64,{data}",
                            download: "{file_name}",
                            {t(locale, "Download PDF")}
                        }
                    }
                    if docs_for().is_some() {
                        div { style: "height:16px" }
                        ui::Card { title: t(locale, "Applicant documents").to_string(),
                            if let Some(data) = applicant_doc_file() {
                                a {
                                    class: "btn btn-sm",
                                    style: "margin-bottom:8px",
                                    href: "data:{data.content_type};base64,{data.data_base64}",
                                    download: "{data.file_name}",
                                    {t(locale, "Download PDF")}
                                }
                            }
                            div { class: "table-wrap",
                                table { class: "table",
                                    thead { tr {
                                        th { {t(locale, "File")} }
                                        th { {t(locale, "Kind")} }
                                        th { {t(locale, "Status")} }
                                        th { {t(locale, "When")} }
                                        th { "" }
                                    } }
                                    tbody {
                                        for row in applicant_docs() {
                                            tr { key: "{row.id}",
                                                td { class: "small", "{row.file_name}" }
                                                td { span { class: "badge", "{row.kind}" } }
                                                td { span { class: if row.status == "verified" { "badge badge-positive" } else if row.status == "rejected" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                                td { class: "xs muted", "{row.created_at}" }
                                                td { class: "right",
                                                    ui::Button {
                                                        small: true,
                                                        onclick: {
                                                            let id = row.id.clone();
                                                            move |_| {
                                                                let id = id.clone();
                                                                spawn(async move {
                                                                    match api::applicant_document_download(id).await {
                                                                        Ok(Some(data)) => applicant_doc_file.set(Some(data)),
                                                                        Ok(None) => error.set(Some("File not found".into())),
                                                                        Err(err) => error.set(Some(err.to_string())),
                                                                    }
                                                                });
                                                            }
                                                        },
                                                        {t(locale, "Download")}
                                                    }
                                                    if row.status == "pending" {
                                                        ui::Button {
                                                            small: true,
                                                            variant: ui::ButtonVariant::Primary,
                                                            onclick: {
                                                                let id = row.id.clone();
                                                                move |_| {
                                                                    let id = id.clone();
                                                                    spawn(async move {
                                                                        match api::applicant_document_verify(id, "verified".into(), None).await {
                                                                            Ok(_) => revision += 1,
                                                                            Err(err) => error.set(Some(err.to_string())),
                                                                        }
                                                                    });
                                                                }
                                                            },
                                                            {t(locale, "Verify")}
                                                        }
                                                        ui::Button {
                                                            small: true,
                                                            onclick: {
                                                                let id = row.id.clone();
                                                                move |_| {
                                                                    let id = id.clone();
                                                                    spawn(async move {
                                                                        match api::applicant_document_verify(id, "rejected".into(), None).await {
                                                                            Ok(_) => revision += 1,
                                                                            Err(err) => error.set(Some(err.to_string())),
                                                                        }
                                                                    });
                                                                }
                                                            },
                                                            {t(locale, "Reject")}
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Seat matrix for the selected admission cycle with live offer counts.
#[component]
fn SeatMatrixCard(cycle_id: String) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut total = use_signal(|| "0".to_string());
    let mut categories = use_signal(Vec::<api::SeatCategoryCount>::new);
    let mut reserved = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect({
        let cycle_id = cycle_id.clone();
        move || {
            let _ = revision();
            let id = cycle_id.clone();
            spawn(async move {
                match api::admission_seat_matrix(id).await {
                    Ok(item) => {
                        total.set(item.total.to_string());
                        let mut map = std::collections::BTreeMap::new();
                        for category in &item.categories {
                            if category.category != "general" {
                                map.insert(category.category.clone(), category.seats.to_string());
                            }
                        }
                        reserved.set(map);
                        categories.set(item.categories);
                    }
                    Err(err) => error.set(Some(err.to_string())),
                }
            });
        }
    });

    let save = move |_| {
        let total_value: u32 = total().trim().parse().unwrap_or(0);
        let reserved_values = reserved()
            .into_iter()
            .map(|(category, seats)| (category, seats.trim().parse::<u32>().unwrap_or(0)))
            .collect::<Vec<_>>();
        let id = cycle_id.clone();
        spawn(async move {
            match api::admission_seat_matrix_save(id, total_value, reserved_values).await {
                Ok(_) => {
                    message.set(Some("Seat matrix saved".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:12px" }
        ui::Card { title: t(locale, "Seat matrix").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Total seats").to_string(),
                    input { class: "input", r#type: "number", value: "{total}", oninput: move |e: FormEvent| total.set(e.value()) }
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Category")} }
                        th { {t(locale, "Seats")} }
                        th { {t(locale, "Offered")} }
                        th { {t(locale, "Remaining")} }
                    } }
                    tbody {
                        for category in categories() {
                            tr { key: "{category.category}",
                                td { class: "small", style: "font-weight:600", "{category.category}" }
                                td {
                                    if category.category == "general" {
                                        span { class: "num", "{category.seats}" }
                                    } else {
                                        input {
                                            class: "input",
                                            style: "max-width:110px",
                                            r#type: "number",
                                            value: reserved().get(&category.category).cloned().unwrap_or_default(),
                                            oninput: {
                                                let key = category.category.clone();
                                                move |event: FormEvent| {
                                                    reserved.write().insert(key.clone(), event.value());
                                                }
                                            },
                                        }
                                    }
                                }
                                td { class: "num", "{category.offered}" }
                                td { class: "num",
                                    {(i64::from(category.seats) - category.offered).to_string()}
                                }
                            }
                        }
                    }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: save, {t(locale, "Save seat matrix")} }
            }
        }
    }
}

/// Configures the extra fields shown on the public application form.
#[component]
fn ApplicationFieldsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::ApplicationFieldItem>::new);
    let mut editing = use_signal(|| None::<String>);
    let mut key = use_signal(String::new);
    let mut label = use_signal(String::new);
    let mut field_type = use_signal(|| "text".to_string());
    let mut required = use_signal(|| false);
    let mut options = use_signal(String::new);
    let mut order = use_signal(|| "0".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::application_fields().await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let reset = move |_| {
        editing.set(None);
        key.set(String::new());
        label.set(String::new());
        field_type.set("text".into());
        required.set(false);
        options.set(String::new());
        order.set("0".into());
    };

    let save = move |_| {
        let input = api::ApplicationFieldInput {
            id: editing(),
            key: key(),
            label: label(),
            field_type: field_type(),
            required: required(),
            options: options()
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect(),
            sort_order: order().trim().parse().unwrap_or(0),
        };
        spawn(async move {
            match api::application_field_save(input).await {
                Ok(_) => {
                    message.set(Some("Field saved".into()));
                    editing.set(None);
                    key.set(String::new());
                    label.set(String::new());
                    options.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:12px" }
        ui::Card { title: t(locale, "Application form fields").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if rows().is_empty() {
                div { class: "small muted", style: "margin-bottom:8px",
                    {t(locale, "The public application form has no extra fields yet.")}
                }
            } else {
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Field")} }
                            th { {t(locale, "Type")} }
                            th { {t(locale, "Required")} }
                            th { {t(locale, "Active")} }
                            th { "" }
                        } }
                        tbody {
                            for row in rows() {
                                tr { key: "{row.id}",
                                    td {
                                        div { style: "font-weight:600", "{row.label}" }
                                        div { class: "xs muted mono", "{row.key}" }
                                    }
                                    td { span { class: "badge", "{row.field_type}" } }
                                    td { if row.required { span { class: "badge badge-warning", {t(locale, "Required")} } } }
                                    td { if row.active { span { class: "badge badge-positive", {t(locale, "Active")} } } }
                                    td { class: "right",
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let row = row.clone();
                                                move |_| {
                                                    editing.set(Some(row.id.clone()));
                                                    key.set(row.key.clone());
                                                    label.set(row.label.clone());
                                                    field_type.set(row.field_type.clone());
                                                    required.set(row.required);
                                                    options.set(row.options.join(", "));
                                                    order.set(row.sort_order.to_string());
                                                }
                                            },
                                            {t(locale, "Edit")}
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                let active = row.active;
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::application_field_set_active(id, !active).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            if row.active { {t(locale, "Deactivate")} } else { {t(locale, "Activate")} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "form-row", style: "margin-top:12px",
                ui::Field { label: t(locale, "Key").to_string(), required: true, hint: Some(t(locale, "lowercase_letters_and_underscores").to_string()),
                    ui::TextInput { value: "{key}", oninput: move |v| key.set(v) }
                }
                ui::Field { label: t(locale, "Label").to_string(), required: true,
                    ui::TextInput { value: "{label}", oninput: move |v| label.set(v) }
                }
                ui::Field { label: t(locale, "Type").to_string(),
                    ui::SelectInput {
                        value: field_type(),
                        options: vec![
                            ("text".into(), "Text".into()),
                            ("textarea".into(), "Long text".into()),
                            ("select".into(), "Choice".into()),
                            ("number".into(), "Number".into()),
                            ("date".into(), "Date".into()),
                            ("checkbox".into(), "Yes/no".into()),
                        ],
                        onchange: move |value| field_type.set(value),
                    }
                }
                ui::Field { label: t(locale, "Order").to_string(),
                    ui::TextInput { value: "{order}", kind: "number", oninput: move |v| order.set(v) }
                }
            }
            div { class: "form-row", style: "margin-top:8px",
                ui::Field { label: t(locale, "Options").to_string(), hint: Some(t(locale, "Comma separated, for choice fields").to_string()),
                    ui::TextInput { value: "{options}", oninput: move |v| options.set(v) }
                }
                label { class: "row", style: "gap:6px;align-items:center;margin-top:20px",
                    input { r#type: "checkbox", checked: required(), onchange: move |_| required.toggle() }
                    span { class: "small", {t(locale, "Required")} }
                }
                span { class: "spacer" }
                ui::Button { onclick: reset, {t(locale, "New field")} }
                ui::Button { variant: ui::ButtonVariant::Primary, onclick: save,
                    if editing().is_some() { {t(locale, "Update field")} } else { {t(locale, "Add field")} }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Question papers

/// Reads a file into memory for the paper uploads.
#[component]
fn FilePicker(
    accept: String,
    onpick: EventHandler<(String, Vec<u8>)>,
    onerror: EventHandler<String>,
) -> Element {
    rsx! {
        input {
            class: "input",
            r#type: "file",
            accept,
            onchange: move |event: FormEvent| {
                if let Some(file) = event.files().first() {
                    let name = file.name();
                    let file = file.clone();
                    spawn(async move {
                        match file.read_bytes().await {
                            Ok(bytes) => onpick.call((name, bytes.to_vec())),
                            Err(err) => onerror.call(err.to_string()),
                        }
                    });
                }
            },
        }
    }
}

#[component]
fn QuestionPapers() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Examinations",
                title: t(locale, "Question papers").to_string(),
                subtitle: Some("Subject allocation, expert selection, faculty assignment, scrutiny and exam-session usage.".into()),
            }
            QpSettingsCard {}
            QpNeededCard {}
            QpAssignmentsCard {}
            QpMyPapersCard {}
            QpScrutinyCard {}
            QpReportsCard {}
        }
    }
}

#[component]
fn QpSettingsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_manage = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:manage"));
    let mut settings = use_signal(|| None::<api::QpSettingsItem>);
    let mut semester = use_signal(String::new);
    let mut upload_permission = use_signal(|| false);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::qp_settings().await {
                Ok(item) => {
                    semester.set(item.current_semester.clone());
                    upload_permission.set(item.upload_permission);
                    settings.set(Some(item));
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let save = move |_| {
        let semester = semester();
        let upload = upload_permission();
        spawn(async move {
            match api::qp_settings_update(semester, upload).await {
                Ok(_) => {
                    message.set(Some("Settings saved".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Paper cycle").to_string(),
            if let Some(message) = message() {
                div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" }
            }
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            if can_manage {
                div { class: "form-row",
                    ui::Field { label: t(locale, "Semester").to_string(),
                        ui::SelectInput {
                            value: semester(),
                            options: vec![
                                ("odd".into(), t(locale, "Odd").to_string()),
                                ("even".into(), t(locale, "Even").to_string()),
                            ],
                            onchange: move |value| semester.set(value),
                        }
                    }
                    label { class: "row", style: "gap:6px;align-items:center;margin-top:20px",
                        input {
                            r#type: "checkbox",
                            checked: upload_permission(),
                            onchange: move |_| upload_permission.toggle(),
                        }
                        span { class: "small", {t(locale, "Faculty can upload papers")} }
                    }
                    span { class: "spacer" }
                    ui::Button { onclick: save, {t(locale, "Save settings")} }
                }
            } else if let Some(item) = settings() {
                div { class: "row", style: "gap:8px",
                    span { class: "badge", {format!("{}: {}", t(locale, "Semester"), item.current_semester)} }
                    span {
                        class: if item.upload_permission { "badge badge-positive" } else { "badge" },
                        if item.upload_permission { {t(locale, "Uploads open")} } else { {t(locale, "Uploads closed")} }
                    }
                }
            }
        }
        div { style: "height:12px" }
    }
}

#[component]
fn QpNeededCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_manage = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:manage"));
    let can_approve = can_manage
        || user
            .as_ref()
            .is_some_and(|user| user.can("question_papers:approve"));
    let mut departments = use_signal(Vec::<api::LookupOption>::new);
    let mut department = use_signal(String::new);
    let mut rows = use_signal(Vec::<api::QpNeededSubjectItem>::new);
    let mut expanded = use_signal(|| None::<(String, String)>);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(list) = api::master_departments().await {
                if department().is_empty()
                    && let Some(first) = list.first()
                {
                    department.set(first.id.clone());
                }
                departments.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        let dept = department();
        spawn(async move {
            match api::qp_needed_subjects((!dept.is_empty()).then_some(dept)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let department_options = departments()
        .into_iter()
        .map(|item| (item.id, item.label))
        .collect::<Vec<_>>();

    rsx! {
        ui::Card { title: t(locale, "Subject allocation").to_string(),
            if let Some(message) = error() {
                div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" }
            }
            div { class: "form-row", style: "margin-bottom:12px",
                ui::Field { label: t(locale, "Department").to_string(),
                    ui::SelectInput {
                        value: department(),
                        options: department_options,
                        onchange: move |value| {
                            department.set(value);
                            expanded.set(None);
                        },
                    }
                }
            }
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Subject")} }
                        th { {t(locale, "Needed")} }
                        th { {t(locale, "Experts")} }
                        th { {t(locale, "Assigned")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.subject_id}",
                                td {
                                    div { style: "font-weight:600", "{row.subject_name}" }
                                    div { class: "xs muted", "{row.subject_code} · {row.program_name.clone().unwrap_or_default()} · {row.degree_level.to_uppercase()}" }
                                }
                                td {
                                    if row.needed {
                                        span { class: "badge badge-accent", {t(locale, "Needed")} }
                                    } else {
                                        span { class: "badge", {t(locale, "Not needed")} }
                                    }
                                    if can_manage {
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.subject_id.clone();
                                                let needed = row.needed;
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::qp_needed_toggle(id, !needed, None).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            if row.needed { {t(locale, "Remove")} } else { {t(locale, "Add")} }
                                        }
                                    }
                                }
                                td { class: "num",
                                    span { class: if row.locked { "badge badge-positive" } else { "badge" }, "{row.expert_count}" }
                                    if row.locked { span { class: "xs muted", style: "margin-left:4px", {t(locale, "locked")} } }
                                }
                                td { class: "num", "{row.assigned_count}" }
                                td { class: "right",
                                    if row.needed && row.needed_id.is_some() {
                                        if can_approve {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.subject_id.clone();
                                                    move |_| expanded.set(Some((id.clone(), "experts".into())))
                                                },
                                                {t(locale, "Experts")}
                                            }
                                        }
                                        if can_manage {
                                            ui::Button {
                                                small: true,
                                                variant: ui::ButtonVariant::Primary,
                                                onclick: {
                                                    let id = row.subject_id.clone();
                                                    move |_| expanded.set(Some((id.clone(), "assign".into())))
                                                },
                                                {t(locale, "Assign")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some((subject_id, mode)) = expanded()
                && let Some(row) = rows().into_iter().find(|row| row.subject_id == subject_id)
            {
                div { style: "height:12px" }
                if mode == "experts" {
                    QpExpertPanel {
                        subject: row,
                        on_done: move |_| {
                            expanded.set(None);
                            revision += 1;
                        },
                    }
                } else {
                    QpAssignPanel {
                        subject: row,
                        on_done: move |_| {
                            expanded.set(None);
                            revision += 1;
                        },
                    }
                }
            }
        }
        div { style: "height:12px" }
    }
}

#[component]
fn QpExpertPanel(subject: api::QpNeededSubjectItem, on_done: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_manage = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:manage"));
    let can_approve = can_manage
        || user
            .as_ref()
            .is_some_and(|user| user.can("question_papers:approve"));
    let needed_id = subject.needed_id.clone().unwrap_or_default();
    let mut experts = use_signal(Vec::<api::QpExpertItem>::new);
    let mut faculty = use_signal(Vec::<api::QpFacultyOption>::new);
    let mut selected = use_signal(std::collections::BTreeSet::<String>::new);
    let mut locked = use_signal(|| subject.locked);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect({
        let needed_id = needed_id.clone();
        let department = subject.department_id.clone();
        move || {
            let _ = revision();
            let id = needed_id.clone();
            let department = department.clone();
            spawn(async move {
                match api::qp_experts(id).await {
                    Ok(list) => {
                        selected.set(
                            list.iter()
                                .map(|expert| expert.faculty_user_id.clone())
                                .collect(),
                        );
                        experts.set(list);
                    }
                    Err(err) => error.set(Some(err.to_string())),
                }
                if let Ok(list) = api::qp_faculty_options(department).await {
                    faculty.set(list);
                }
            });
        }
    });

    let save = {
        let needed_id = needed_id.clone();
        move |_| {
            let id = needed_id.clone();
            let faculty = selected().into_iter().collect::<Vec<_>>();
            spawn(async move {
                match api::qp_expert_select(id, faculty).await {
                    Ok(_) => {
                        message.set(Some("Expert selection saved".into()));
                        revision += 1;
                    }
                    Err(err) => error.set(Some(err.to_string())),
                }
            });
        }
    };

    let lock = {
        let needed_id = needed_id.clone();
        move |_| {
            let id = needed_id.clone();
            let faculty = selected().into_iter().collect::<Vec<_>>();
            spawn(async move {
                match api::qp_expert_lock(id, faculty).await {
                    Ok(_) => {
                        locked.set(true);
                        message.set(Some("Expert panel locked".into()));
                        on_done.call(());
                    }
                    Err(err) => error.set(Some(err.to_string())),
                }
            });
        }
    };

    let unlock = move |_| {
        let id = needed_id.clone();
        spawn(async move {
            match api::qp_expert_unlock(id).await {
                Ok(_) => {
                    locked.set(false);
                    message.set(Some("Expert panel unlocked".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Expert selection").to_string(),
            div { class: "small muted", style: "margin-bottom:8px",
                "{subject.subject_name} · {subject.subject_code}"
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if !experts().is_empty() {
                div { class: "row", style: "gap:6px;flex-wrap:wrap;margin-bottom:8px",
                    span { class: "xs muted", {t(locale, "Nominated")} }
                    for expert in experts() {
                        span { class: "badge badge-accent", "{expert.name}" }
                    }
                }
            }
            div { style: "max-height:220px;overflow:auto;border:1px solid var(--border);border-radius:8px;padding:8px",
                for option in faculty() {
                    label { class: "row", style: "gap:8px;align-items:center;padding:4px 0", key: "{option.user_id}",
                        input {
                            r#type: "checkbox",
                            checked: selected().contains(&option.user_id),
                            onchange: {
                                let id = option.user_id.clone();
                                move |_| {
                                    let mut current = selected();
                                    if current.contains(&id) { current.remove(&id); } else if current.len() < 3 { current.insert(id.clone()); }
                                    selected.set(current);
                                }
                            },
                        }
                        span { class: "small", style: "flex:1", "{option.name}" }
                        span { class: "xs muted", "{option.department_name.clone().unwrap_or_default()} · {option.assignment_count}" }
                    }
                }
            }
            div { class: "row", style: "margin-top:12px;gap:8px;justify-content:flex-end",
                if locked() && can_manage {
                    ui::Button { onclick: unlock, {t(locale, "Unlock")} }
                }
                if can_approve {
                    ui::Button { onclick: save, disabled: locked(), {t(locale, "Save selection")} }
                    ui::Button { variant: ui::ButtonVariant::Primary, onclick: lock, disabled: locked(), {t(locale, "Lock panel")} }
                }
            }
        }
    }
}

#[component]
fn QpAssignPanel(subject: api::QpNeededSubjectItem, on_done: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut faculty = use_signal(Vec::<api::QpFacultyOption>::new);
    let mut selected = use_signal(std::collections::BTreeSet::<String>::new);
    let default_deadline =
        (chrono::Utc::now().date_naive() + chrono::Duration::days(14)).to_string();
    let mut deadline = use_signal(move || default_deadline);
    let mut is_update = use_signal(|| false);
    let mut special = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let department = subject.department_id.clone();
        spawn(async move {
            match api::qp_faculty_options(department).await {
                Ok(list) => faculty.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let assign = move |_| {
        let input = api::QpAssignInput {
            subject_id: subject.subject_id.clone(),
            faculty_user_ids: selected().into_iter().collect(),
            deadline: deadline(),
            is_update: is_update(),
            special: special(),
        };
        spawn(async move {
            match api::qp_assign(input).await {
                Ok(_) => on_done.call(()),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Assign faculty").to_string(),
            div { class: "small muted", style: "margin-bottom:8px",
                "{subject.subject_name} · {subject.subject_code}"
            }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { style: "max-height:220px;overflow:auto;border:1px solid var(--border);border-radius:8px;padding:8px",
                for option in faculty() {
                    label { class: "row", style: "gap:8px;align-items:center;padding:4px 0", key: "{option.user_id}",
                        input {
                            r#type: "checkbox",
                            checked: selected().contains(&option.user_id),
                            onchange: {
                                let id = option.user_id.clone();
                                move |_| {
                                    let mut current = selected();
                                    if current.contains(&id) { current.remove(&id); } else { current.insert(id.clone()); }
                                    selected.set(current);
                                }
                            },
                        }
                        span { class: "small", style: "flex:1", "{option.name}" }
                        span { class: "xs muted", "{option.employment_type} · {option.assignment_count}" }
                    }
                }
            }
            div { class: "form-row", style: "margin-top:12px",
                ui::Field { label: t(locale, "Deadline").to_string(), required: true,
                    ui::TextInput { value: "{deadline}", kind: "date", oninput: move |value| deadline.set(value) }
                }
                label { class: "row", style: "gap:6px;align-items:center;margin-top:20px",
                    input { r#type: "checkbox", checked: is_update(), onchange: move |_| is_update.toggle() }
                    span { class: "small", {t(locale, "Update existing")} }
                }
                label { class: "row", style: "gap:6px;align-items:center;margin-top:20px",
                    input { r#type: "checkbox", checked: special(), onchange: move |_| special.toggle() }
                    span { class: "small", {t(locale, "Special assignment")} }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { variant: ui::ButtonVariant::Primary, onclick: assign, {t(locale, "Assign papers")} }
            }
        }
    }
}

#[component]
fn OfficeEditor(path: String, on_close: EventHandler<()>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    rsx! {
        div { class: "card", style: "margin-top:12px;padding:0;overflow:hidden",
            div { class: "row", style: "padding:8px 12px;border-bottom:1px solid var(--border)",
                span { style: "font-weight:600", {t(locale, "ERP Office")} }
                span { class: "spacer" }
                ui::Button { small: true, onclick: move |_| on_close.call(()), {t(locale, "Close editor")} }
            }
            iframe {
                src: "{path}",
                style: "width:100%;height:70vh;border:0;display:block",
                title: "ERP Office",
            }
        }
    }
}

#[component]
fn QpAssignmentsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_manage = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:manage"));
    let can_approve = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:approve"));
    let mut rows = use_signal(Vec::<api::QpPaperItem>::new);
    let mut total = use_signal(|| 0i64);
    let mut query = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut download_file = use_signal(|| None::<(String, String, String)>);
    let mut office_available = use_signal(|| false);
    let mut editor_path = use_signal(|| None::<String>);
    let mut scrutiny_paper = use_signal(|| None::<String>);
    let mut managers = use_signal(Vec::<api::LookupOption>::new);
    let mut manager = use_signal(String::new);
    let mut scrutiny_notes = use_signal(String::new);
    let mut used_paper = use_signal(|| None::<String>);
    let mut used_session = use_signal(String::new);
    let mut used_semester = use_signal(|| "odd".to_string());
    let mut used_degree = use_signal(|| "ug".to_string());
    let mut regulation = use_signal(String::new);

    use_effect(move || {
        let _ = revision();
        if !can_manage {
            return;
        }
        let status_filter = status();
        let search = query();
        spawn(async move {
            match api::qp_papers(
                (!search.is_empty()).then_some(search),
                (!status_filter.is_empty()).then_some(status_filter),
                None,
                None,
                None,
                Some(100),
                Some(0),
            )
            .await
            {
                Ok(page) => {
                    rows.set(page.items);
                    total.set(page.total.unwrap_or(0));
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    if !can_manage {
        return rsx! {};
    }

    use_effect(move || {
        spawn(async move {
            if let Ok(available) = api::qp_office_available().await {
                office_available.set(available);
            }
        });
    });

    let download = move |id: String, name: String| {
        spawn(async move {
            match api::qp_paper_download(id).await {
                Ok(Some(file)) => {
                    download_file.set(Some((name, file.content_type, file.data_base64)))
                }
                Ok(None) => error.set(Some("no file uploaded yet".into())),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Paper assignments").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "row", style: "gap:8px;margin-bottom:12px;flex-wrap:wrap",
                input {
                    class: "input",
                    style: "max-width:280px",
                    placeholder: t(locale, "Reference, subject or faculty…"),
                    value: "{query}",
                    oninput: move |event| query.set(event.value()),
                    onkeydown: move |event: KeyboardEvent| {
                        if event.key() == Key::Enter { revision += 1; }
                    },
                }
                div { style: "min-width:180px",
                    ui::SelectInput {
                        value: status(),
                        options: vec![
                            (String::new(), t(locale, "All statuses").to_string()),
                            ("assigned".into(), t(locale, "Assigned").to_string()),
                            ("uploaded".into(), t(locale, "Uploaded").to_string()),
                            ("completed".into(), t(locale, "Completed").to_string()),
                            ("in_scrutiny".into(), t(locale, "In scrutiny").to_string()),
                            ("changes_completed".into(), t(locale, "Changes completed").to_string()),
                            ("cancelled".into(), t(locale, "Cancelled").to_string()),
                        ],
                        onchange: move |value| { status.set(value); revision += 1; },
                    }
                }
                ui::Button { small: true, onclick: move |_| revision += 1, {t(locale, "Search")} }
                span { class: "spacer" }
                span { class: "xs muted", {format!("{total} {}", t(locale, "papers"))} }
            }
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Reference")} }
                        th { {t(locale, "Subject")} }
                        th { {t(locale, "Faculty")} }
                        th { {t(locale, "Deadline")} }
                        th { {t(locale, "Status")} }
                        th { {t(locale, "File")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { class: "mono small", "{row.ref_no}" }
                                td {
                                    div { style: "font-weight:600", "{row.subject_name}" }
                                    div { class: "xs muted", "{row.subject_code} · {row.department_name.clone().unwrap_or_default()}" }
                                }
                                td {
                                    div { class: "small", "{row.faculty_name}" }
                                    div { class: "xs muted", "{row.faculty_email}" }
                                }
                                td { class: "small", "{row.deadline}" }
                                td {
                                    span {
                                        class: match row.status.as_str() {
                                            "completed" | "changes_completed" => "badge badge-positive",
                                            "cancelled" => "badge badge-danger",
                                            "in_scrutiny" => "badge badge-warning",
                                            _ => "badge",
                                        },
                                        {row.status.replace('_', " ")}
                                    }
                                    if row.usage_status == "used" {
                                        div { class: "xs muted", {t(locale, "used").to_string()} }
                                    }
                                }
                                td { class: "small",
                                    if row.has_file {
                                        if let Some(name) = row.file_name.clone() {
                                            div { class: "xs truncate", style: "max-width:160px", "{name}" }
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                let name = row.file_name.clone().unwrap_or_else(|| "question-paper.pdf".into());
                                                move |_| download(id.clone(), name.clone())
                                            },
                                            {t(locale, "Download")}
                                        }
                                        if office_available() && row.usage_status == "unused" && row.status != "cancelled" {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            match api::qp_paper_edit(id).await {
                                                                Ok(path) => editor_path.set(Some(path)),
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                {t(locale, "Edit in ERP Office")}
                                            }
                                        }
                                    } else {
                                        span { class: "xs muted", "·" }
                                    }
                                }
                                td { class: "right",
                                    if row.status == "completed" {
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    scrutiny_paper.set(Some(id.clone()));
                                                    used_paper.set(None);
                                                    spawn(async move {
                                                        if let Ok(list) = api::qp_scrutiny_managers(None).await {
                                                            if manager().is_empty()
                                                                && let Some(first) = list.first()
                                                            {
                                                                manager.set(first.id.clone());
                                                            }
                                                            managers.set(list);
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Scrutiny")}
                                        }
                                    }
                                    if can_approve
                                        && row.usage_status == "unused"
                                        && matches!(row.status.as_str(), "completed" | "changes_completed")
                                    {
                                        ui::Button {
                                            small: true,
                                            variant: ui::ButtonVariant::Primary,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    scrutiny_paper.set(None);
                                                    used_paper.set(Some(id.clone()));
                                                }
                                            },
                                            {t(locale, "Mark used")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some((name, content_type, data)) = download_file() {
                div { style: "margin-top:8px",
                    a {
                        class: "btn btn-sm",
                        href: "data:{content_type};base64,{data}",
                        download: "{name}",
                        {t(locale, "Save file")}
                    }
                }
            }
            if let Some(paper_id) = scrutiny_paper() {
                div { style: "height:12px" }
                ui::Card { title: t(locale, "Send for scrutiny").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Board manager").to_string(), required: true,
                            ui::SelectInput {
                                value: manager(),
                                options: managers().into_iter().map(|m| (m.id, m.label)).collect::<Vec<_>>(),
                                onchange: move |value| manager.set(value),
                            }
                        }
                        ui::Field { label: t(locale, "Notes").to_string(),
                            ui::TextInput { value: "{scrutiny_notes}", oninput: move |value| scrutiny_notes.set(value) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            onclick: {
                                let paper_id = paper_id.clone();
                                move |_| {
                                    let paper_id = paper_id.clone();
                                    let manager = manager();
                                    let notes = scrutiny_notes();
                                    spawn(async move {
                                        match api::qp_scrutiny_assign(paper_id, manager, (!notes.is_empty()).then_some(notes)).await {
                                            Ok(_) => {
                                                message.set(Some("Paper sent for scrutiny".into()));
                                                scrutiny_paper.set(None);
                                                revision += 1;
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Assign")}
                        }
                    }
                }
            }
            if let Some(paper_id) = used_paper() {
                div { style: "height:12px" }
                ui::Card { title: t(locale, "Mark paper used").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Exam session").to_string(), required: true,
                            ui::TextInput { value: "{used_session}", placeholder: "Nov-Dec 2026".to_string(), oninput: move |value| used_session.set(value) }
                        }
                        ui::Field { label: t(locale, "Semester").to_string(),
                            ui::SelectInput {
                                value: used_semester(),
                                options: vec![("odd".into(), t(locale, "Odd").to_string()), ("even".into(), t(locale, "Even").to_string())],
                                onchange: move |value| used_semester.set(value),
                            }
                        }
                        ui::Field { label: t(locale, "Degree").to_string(),
                            ui::SelectInput {
                                value: used_degree(),
                                options: vec![("ug".into(), "UG".into()), ("pg".into(), "PG".into())],
                                onchange: move |value| used_degree.set(value),
                            }
                        }
                        ui::Field { label: t(locale, "Regulation").to_string(), required: true,
                            ui::TextInput { value: "{regulation}", oninput: move |value| regulation.set(value) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            onclick: {
                                let paper_id = paper_id.clone();
                                move |_| {
                                    let paper_id = paper_id.clone();
                                    spawn(async move {
                                        match api::qp_mark_used(paper_id, used_session(), used_semester(), used_degree(), regulation()).await {
                                            Ok(_) => {
                                                message.set(Some("Paper marked used".into()));
                                                used_paper.set(None);
                                                revision += 1;
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Confirm")}
                        }
                    }
                }
            }
        }
        if let Some(path) = editor_path() {
            OfficeEditor { path, on_close: move |_| editor_path.set(None) }
        }
        div { style: "height:12px" }
    }
}

#[component]
fn QpMyPapersCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_update = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:update"));
    let mut rows = use_signal(Vec::<api::QpPaperItem>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut uploading = use_signal(|| None::<String>);
    let mut picked = use_signal(|| None::<(String, Vec<u8>)>);
    let mut download_file = use_signal(|| None::<(String, String, String)>);
    let mut office_available = use_signal(|| false);
    let mut editor_path = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        if !can_update {
            return;
        }
        spawn(async move {
            match api::qp_my_papers().await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    if !can_update {
        return rsx! {};
    }

    use_effect(move || {
        spawn(async move {
            if let Ok(available) = api::qp_office_available().await {
                office_available.set(available);
            }
        });
    });

    rsx! {
        ui::Card { title: t(locale, "My question papers").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if rows().is_empty() {
                div { class: "small muted", {t(locale, "No papers are assigned to you.")} }
            } else {
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Reference")} }
                            th { {t(locale, "Subject")} }
                            th { {t(locale, "Deadline")} }
                            th { {t(locale, "Status")} }
                            th { "" }
                        } }
                        tbody {
                            for row in rows() {
                                tr { key: "{row.id}",
                                    td { class: "mono small", "{row.ref_no}" }
                                    td {
                                        div { style: "font-weight:600", "{row.subject_name}" }
                                        div { class: "xs muted", "{row.subject_code}" }
                                    }
                                    td { class: "small", "{row.deadline}" }
                                    td { span { class: "badge", {row.status.replace('_', " ")} } }
                                    td { class: "right",
                                        if row.has_file {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    let name = row.file_name.clone().unwrap_or_else(|| "question-paper.pdf".into());
                                                    move |_| {
                                                        let id = id.clone();
                                                        let name = name.clone();
                                                        spawn(async move {
                                                            match api::qp_paper_download(id).await {
                                                                Ok(Some(file)) => download_file.set(Some((name, file.content_type, file.data_base64))),
                                                                Ok(None) => error.set(Some("no file uploaded yet".into())),
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                {t(locale, "Download")}
                                            }
                                        }
                                        if office_available() && row.has_file && row.usage_status == "unused" && row.status != "cancelled" {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            match api::qp_paper_edit(id).await {
                                                                Ok(path) => editor_path.set(Some(path)),
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                {t(locale, "Edit in ERP Office")}
                                            }
                                        }
                                        if matches!(row.status.as_str(), "assigned" | "uploaded") {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| {
                                                        picked.set(None);
                                                        uploading.set(Some(id.clone()));
                                                    }
                                                },
                                                {t(locale, "Upload")}
                                            }
                                        }
                                        if row.status == "uploaded" {
                                            ui::Button {
                                                small: true,
                                                variant: ui::ButtonVariant::Primary,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    move |_| {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            match api::qp_paper_complete(id).await {
                                                                Ok(_) => {
                                                                    message.set(Some("Paper marked complete".into()));
                                                                    revision += 1;
                                                                }
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                {t(locale, "Mark complete")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(paper_id) = uploading() {
                div { style: "margin-top:12px",
                    div { class: "small", style: "margin-bottom:6px", {t(locale, "Upload the paper (DOCX or PDF, up to 10 MB)")} }
                    FilePicker {
                        accept: ".docx,.pdf",
                        onpick: move |(name, bytes): (String, Vec<u8>)| picked.set(Some((name, bytes))),
                        onerror: move |err: String| error.set(Some(err)),
                    }
                    if let Some((name, bytes)) = picked() {
                        div { class: "xs muted", style: "margin-top:4px", "{name} · {format_bytes(bytes.len() as u64)}" }
                    }
                    div { class: "row", style: "margin-top:8px;justify-content:flex-end",
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            disabled: picked().is_none(),
                            onclick: {
                                let paper_id = paper_id.clone();
                                move |_| {
                                    let paper_id = paper_id.clone();
                                    let Some((name, bytes)) = picked() else { return; };
                                    let data = base64_bytes(&bytes);
                                    spawn(async move {
                                        match api::qp_paper_upload(paper_id, name, data).await {
                                            Ok(_) => {
                                                message.set(Some("Paper uploaded".into()));
                                                uploading.set(None);
                                                revision += 1;
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Upload paper")}
                        }
                    }
                }
            }
            if let Some((name, content_type, data)) = download_file() {
                div { style: "margin-top:8px",
                    a {
                        class: "btn btn-sm",
                        href: "data:{content_type};base64,{data}",
                        download: "{name}",
                        {t(locale, "Save file")}
                    }
                }
            }
        }
        if let Some(path) = editor_path() {
            OfficeEditor { path, on_close: move |_| editor_path.set(None) }
        }
        div { style: "height:12px" }
    }
}

#[component]
fn QpScrutinyCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_update = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:update"));
    let mut tasks = use_signal(Vec::<api::QpScrutinyItem>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut uploading = use_signal(|| None::<String>);
    let mut picked = use_signal(|| None::<(String, Vec<u8>)>);
    let mut download_file = use_signal(|| None::<(String, String, String)>);

    use_effect(move || {
        let _ = revision();
        if !can_update {
            return;
        }
        spawn(async move {
            match api::qp_scrutiny_tasks().await {
                Ok(list) => tasks.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    if !can_update {
        return rsx! {};
    }

    rsx! {
        ui::Card { title: t(locale, "Scrutiny").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if tasks().is_empty() {
                div { class: "small muted", {t(locale, "No scrutiny tasks.")} }
            } else {
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Reference")} }
                            th { {t(locale, "Subject")} }
                            th { {t(locale, "Manager")} }
                            th { {t(locale, "Status")} }
                            th { "" }
                        } }
                        tbody {
                            for task in tasks() {
                                tr { key: "{task.id}",
                                    td { class: "mono small", "{task.ref_no}" }
                                    td { class: "small", "{task.subject_name}" }
                                    td { class: "small", "{task.manager_name}" }
                                    td { span { class: if task.status == "completed" { "badge badge-positive" } else { "badge badge-warning" }, "{task.status}" } }
                                    td { class: "right",
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = task.id.clone();
                                                let name = task.file_name.clone().or(task.paper_file_name.clone()).unwrap_or_else(|| "question-paper.pdf".into());
                                                move |_| {
                                                    let id = id.clone();
                                                    let name = name.clone();
                                                    spawn(async move {
                                                        match api::qp_scrutiny_download(id).await {
                                                            Ok(Some(file)) => download_file.set(Some((name, file.content_type, file.data_base64))),
                                                            Ok(None) => error.set(Some("no file uploaded yet".into())),
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Download")}
                                        }
                                        if task.status == "assigned" {
                                            ui::Button {
                                                small: true,
                                                onclick: {
                                                    let id = task.id.clone();
                                                    move |_| {
                                                        picked.set(None);
                                                        uploading.set(Some(id.clone()));
                                                    }
                                                },
                                                {t(locale, "Upload revision")}
                                            }
                                            ui::Button {
                                                small: true,
                                                variant: ui::ButtonVariant::Primary,
                                                onclick: {
                                                    let id = task.id.clone();
                                                    move |_| {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            match api::qp_scrutiny_complete(id).await {
                                                                Ok(_) => {
                                                                    message.set(Some("Scrutiny completed".into()));
                                                                    revision += 1;
                                                                }
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                {t(locale, "Complete")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(scrutiny_id) = uploading() {
                div { style: "margin-top:12px",
                    div { class: "small", style: "margin-bottom:6px", {t(locale, "Upload the scrutinized revision (DOCX or PDF, up to 10 MB)")} }
                    FilePicker {
                        accept: ".docx,.pdf",
                        onpick: move |(name, bytes): (String, Vec<u8>)| picked.set(Some((name, bytes))),
                        onerror: move |err: String| error.set(Some(err)),
                    }
                    if let Some((name, bytes)) = picked() {
                        div { class: "xs muted", style: "margin-top:4px", "{name} · {format_bytes(bytes.len() as u64)}" }
                    }
                    div { class: "row", style: "margin-top:8px;justify-content:flex-end",
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            disabled: picked().is_none(),
                            onclick: {
                                let scrutiny_id = scrutiny_id.clone();
                                move |_| {
                                    let scrutiny_id = scrutiny_id.clone();
                                    let Some((name, bytes)) = picked() else { return; };
                                    let data = base64_bytes(&bytes);
                                    spawn(async move {
                                        match api::qp_scrutiny_upload(scrutiny_id, name, data).await {
                                            Ok(_) => {
                                                message.set(Some("Revision uploaded".into()));
                                                uploading.set(None);
                                                revision += 1;
                                            }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Upload revision")}
                        }
                    }
                }
            }
            if let Some((name, content_type, data)) = download_file() {
                div { style: "margin-top:8px",
                    a {
                        class: "btn btn-sm",
                        href: "data:{content_type};base64,{data}",
                        download: "{name}",
                        {t(locale, "Save file")}
                    }
                }
            }
        }
        div { style: "height:12px" }
    }
}

#[component]
fn QpReportsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let can_manage = user
        .as_ref()
        .is_some_and(|user| user.can("question_papers:manage"));
    let mut report = use_signal(|| None::<api::QpReportItem>);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        if !can_manage {
            return;
        }
        spawn(async move {
            match api::qp_reports().await {
                Ok(item) => report.set(Some(item)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    if !can_manage {
        return rsx! {};
    }

    rsx! {
        ui::Card { title: t(locale, "Paper report").to_string(),
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "row", style: "margin-bottom:8px", ui::Button { small: true, onclick: move |_| revision += 1, {t(locale, "Refresh")} } }
            if let Some(item) = report() {
                div { class: "row", style: "gap:8px;flex-wrap:wrap;margin-bottom:12px",
                    for (label, value) in [
                        (t(locale, "Assigned").to_string(), item.summary.assigned),
                        (t(locale, "Uploaded").to_string(), item.summary.uploaded),
                        (t(locale, "Completed").to_string(), item.summary.completed),
                        (t(locale, "In scrutiny").to_string(), item.summary.in_scrutiny),
                        (t(locale, "Changes completed").to_string(), item.summary.changes_completed),
                        (t(locale, "Used").to_string(), item.summary.used),
                        (t(locale, "Unused").to_string(), item.summary.unused),
                    ] {
                        div { key: "{label}", class: "card", style: "padding:10px 14px;min-width:120px",
                            div { class: "xs muted", "{label}" }
                            div { style: "font-size:var(--text-xl);font-weight:650", "{value}" }
                        }
                    }
                }
                div { class: "table-wrap",
                    table { class: "table",
                        thead { tr {
                            th { {t(locale, "Faculty")} }
                            th { {t(locale, "Department")} }
                            th { {t(locale, "Assigned")} }
                            th { {t(locale, "Completed")} }
                            th { {t(locale, "Used")} }
                        } }
                        tbody {
                            for row in item.faculty {
                                tr { key: "{row.faculty_user_id}",
                                    td { class: "small", "{row.faculty_name}" }
                                    td { class: "small muted", {row.department_name.clone().unwrap_or_default()} }
                                    td { class: "num", "{row.assigned}" }
                                    td { class: "num", "{row.completed}" }
                                    td { class: "num", "{row.used}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------

fn report_module_options() -> Vec<(String, String)> {
    [
        ("students", "Students"),
        ("fees", "Fee invoices"),
        ("admissions", "Admissions"),
        ("attendance", "Attendance"),
        ("exams", "Exam events"),
        ("results", "Results"),
        ("library", "Library"),
        ("hostel", "Hostel"),
        ("transport", "Transport"),
        ("hr", "Human resources"),
        ("helpdesk", "Helpdesk"),
        ("events", "Events"),
    ]
    .iter()
    .map(|(key, label)| (key.to_string(), label.to_string()))
    .collect()
}

#[component]
fn Reports() -> Element {
    let mut module = use_signal(|| "students".to_string());
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut query = use_signal(String::new);
    let mut csv = use_signal(|| None::<String>);
    let mut xlsx = use_signal(|| None::<String>);
    let mut pdf = use_signal(|| None::<String>);
    let mut saved = use_signal(Vec::<SavedReport>::new);
    let mut name = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::reports_saved().await {
                Ok(rows) => saved.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let run = move |module_key: String, search: String| {
        spawn(async move {
            match api::report_run_csv(module_key, (!search.is_empty()).then_some(search)).await {
                Ok(data) => csv.set(Some(data)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let save = move |_| {
        let report_name = name();
        let module_key = module();
        let search = query();
        if report_name.trim().is_empty() {
            error.set(Some("Give the report a name".into()));
            return;
        }
        spawn(async move {
            match api::report_save(
                report_name,
                module_key,
                serde_json::json!({ "query": search }),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Report saved".into()));
                    name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader {
                eyebrow: "Insights",
                title: t(locale, "Reports").to_string(),
                subtitle: Some("Build a filtered view once, save it, and export CSV.".into()),
            }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Card { title: t(locale, "Report builder").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Module").to_string(),
                        ui::SelectInput {
                            value: module(),
                            options: report_module_options(),
                            onchange: move |value| module.set(value),
                        }
                    }
                    ui::Field { label: t(locale, "Filter text").to_string(), hint: Some("Matched against title, subtitle and status".into()),
                        ui::TextInput { value: "{query}", oninput: move |value| query.set(value) }
                    }
                    ui::Field { label: t(locale, "Save as").to_string(),
                        ui::TextInput { value: "{name}", placeholder: "e.g. Active CSE students", oninput: move |value| name.set(value) }
                    }
                }
                div { class: "row", style: "margin-top:12px",
                    ui::Button { onclick: { let module_key = module(); let search = query(); move |_| run(module_key.clone(), search.clone()) }, {t(locale, "Run CSV")} }
                    ui::Button {
                        onclick: move |_| {
                            let module_key = module();
                            let search = query();
                            spawn(async move {
                                match api::report_run_xlsx(module_key, (!search.is_empty()).then_some(search)).await {
                                    Ok(data) => xlsx.set(Some(data)),
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            });
                        },
                        {t(locale, "Run XLSX")}
                    }
                    ui::Button {
                        onclick: move |_| {
                            let module_key = module();
                            let search = query();
                            spawn(async move {
                                match api::report_run_pdf(module_key, (!search.is_empty()).then_some(search)).await {
                                    Ok(data) => pdf.set(Some(data)),
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            });
                        },
                        {t(locale, "Run PDF")}
                    }
                    ui::Button { variant: ui::ButtonVariant::Primary, onclick: save, {t(locale, "Save report")} }
                    if let Some(data) = csv() {
                        a {
                            class: "btn btn-sm",
                            href: "data:text/csv;base64,{data}",
                            download: "campusrs-report.csv",
                            "Download CSV"
                        }
                    }
                    if let Some(data) = xlsx() {
                        a {
                            class: "btn btn-sm",
                            href: "data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,{data}",
                            download: "campusrs-report.xlsx",
                            "Download XLSX"
                        }
                    }
                    if let Some(data) = pdf() {
                        a {
                            class: "btn btn-sm",
                            href: "data:application/pdf;base64,{data}",
                            download: "campusrs-report.pdf",
                            "Download PDF"
                        }
                    }
                }
            }
            div { style: "height:16px" }
            ui::Table {
                headers: vec![
                    t(locale, "Report").to_string(),
                    t(locale, "Module").to_string(),
                    t(locale, "Filters").to_string(),
                    String::new(),
                    String::new(),
                ],
                for report in saved() {
                    tr { key: "{report.id}",
                        td { style: "font-weight:600", "{report.name}" }
                        td { span { class: "badge", "{report.module}" } }
                        td { class: "mono xs", "{report.filters}" }
                        td { class: "right",
                            ui::Button {
                                small: true,
                                onclick: {
                                    let module_key = report.module.clone();
                                    let search = report.filters.get("query").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    move |_| {
                                        module.set(module_key.clone());
                                        query.set(search.clone());
                                        run(module_key.clone(), search.clone());
                                    }
                                },
                                {t(locale, "Run")}
                            }
                        }
                        td { class: "right",
                            ui::Button {
                                small: true,
                                onclick: {
                                    let id = report.id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        spawn(async move {
                                            match api::report_delete(id).await {
                                                Ok(_) => revision += 1,
                                                Err(err) => error.set(Some(err.to_string())),
                                            }
                                        });
                                    }
                                },
                                "Delete"
                            }
                        }
                    }
                }
            }
            ReportRunsCard {}
        }
    }
}

/// History of generated report exports.
#[component]
fn ReportRunsCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut runs = use_signal(Vec::<api::ReportRunItem>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::report_runs(Some(30)).await {
                Ok(list) => runs.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Recent exports").to_string(),
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "row", style: "margin-bottom:8px",
                span { class: "xs muted", {t(locale, "Every CSV, XLSX and PDF export is recorded here.")} }
                span { class: "spacer" }
                ui::Button { small: true, onclick: move |_| revision += 1, {t(locale, "Refresh")} }
            }
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Module")} }
                        th { {t(locale, "Format")} }
                        th { {t(locale, "Rows")} }
                        th { {t(locale, "By")} }
                        th { {t(locale, "When")} }
                    } }
                    tbody {
                        for run in runs() {
                            tr { key: "{run.id}",
                                td { "{run.module.clone().unwrap_or_default()}" }
                                td { span { class: "badge", "{run.format}" } }
                                td { class: "num", {run.row_count.map(|v| v.to_string()).unwrap_or_default()} }
                                td { class: "xs muted", {run.created_by_name.clone().unwrap_or_default()} }
                                td { class: "xs muted", "{run.created_at}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Academic setup
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldType {
    Text,
    Number,
    Date,
    Select(&'static str),
}

struct FieldSpec {
    key: &'static str,
    label: &'static str,
    field_type: FieldType,
}

fn setup_fields(kind: &str) -> Vec<FieldSpec> {
    let f = |key, label, field_type| FieldSpec {
        key,
        label,
        field_type,
    };
    match kind {
        "department" => vec![
            f("name", "Department name", FieldType::Text),
            f("code", "Code", FieldType::Text),
        ],
        "program" => vec![
            f("name", "Program name", FieldType::Text),
            f("code", "Code", FieldType::Text),
            f(
                "department_id",
                "Department",
                FieldType::Select("departments"),
            ),
            f("duration_terms", "Duration (terms)", FieldType::Number),
            f("credits_required", "Credits required", FieldType::Number),
        ],
        "subject" => vec![
            f("name", "Subject name", FieldType::Text),
            f("code", "Code", FieldType::Text),
            f("credits", "Credits", FieldType::Number),
            f("subject_type", "Type", FieldType::Select("subject_types")),
            f("program_id", "Program", FieldType::Select("programs")),
        ],
        "section" => vec![
            f("batch_id", "Batch", FieldType::Select("batches")),
            f("name", "Section name", FieldType::Text),
            f("capacity", "Capacity", FieldType::Number),
        ],
        "holiday" => vec![
            f("name", "Holiday name", FieldType::Text),
            f("holiday_on", "Date", FieldType::Date),
            f("kind", "Kind", FieldType::Select("holiday_kinds")),
        ],
        _ => vec![],
    }
}

fn setup_tabs() -> Vec<(String, String)> {
    ["department", "program", "subject", "section", "holiday"]
        .iter()
        .map(|kind| {
            let label = match *kind {
                "department" => "Departments",
                "program" => "Programs",
                "subject" => "Subjects",
                "section" => "Sections",
                _ => "Holidays",
            };
            (kind.to_string(), label.to_string())
        })
        .collect()
}

#[component]
fn SetupField(
    field_key: String,
    label: String,
    kind: String,
    options: Vec<(String, String)>,
    value: String,
    onchange: EventHandler<String>,
) -> Element {
    let input = match kind.as_str() {
        "select" => rsx! {
            ui::SelectInput { value: value.clone(), options, onchange: move |v| onchange.call(v) }
        },
        "date" => rsx! {
            input {
                class: "input",
                r#type: "date",
                value: "{value}",
                oninput: move |event: FormEvent| onchange.call(event.value()),
            }
        },
        "number" => rsx! {
            ui::TextInput { value: value.clone(), kind: "number", oninput: move |v| onchange.call(v) }
        },
        _ => rsx! {
            ui::TextInput { value: value.clone(), oninput: move |v| onchange.call(v) }
        },
    };
    let _ = field_key;
    rsx! { ui::Field { label, {input} } }
}

#[component]
fn Setup() -> Element {
    let mut tab = use_signal(|| "department".to_string());
    let mut rows = use_signal(Vec::<SetupRow>::new);
    let mut form = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut departments = use_signal(Vec::<api::LookupOption>::new);
    let mut programs = use_signal(Vec::<api::LookupOption>::new);
    let mut batches = use_signal(Vec::<api::LookupOption>::new);
    let mut revision = use_signal(|| 0u64);
    let mut message = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_departments().await {
                departments.set(list);
            }
            if let Ok(list) = api::master_programs().await {
                programs.set(list);
            }
            if let Ok(list) = api::master_batches().await {
                batches.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        let kind = tab();
        spawn(async move {
            match api::setup_rows(kind).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let options_for = move |source: &str| -> Vec<(String, String)> {
        match source {
            "departments" => departments().into_iter().map(|d| (d.id, d.label)).collect(),
            "programs" => programs().into_iter().map(|d| (d.id, d.label)).collect(),
            "batches" => batches().into_iter().map(|d| (d.id, d.label)).collect(),
            "subject_types" => ["core", "lab", "elective", "audit"]
                .iter()
                .map(|v| (v.to_string(), v.to_string()))
                .collect(),
            "holiday_kinds" => ["public", "institutional", "exam", "emergency"]
                .iter()
                .map(|v| (v.to_string(), v.to_string()))
                .collect(),
            _ => Vec::new(),
        }
    };

    let submit = move |event: FormEvent| {
        event.prevent_default();
        message.set(None);
        error.set(None);
        spawn(async move {
            let values: Vec<(String, String)> = form().into_iter().collect();
            match api::setup_create(tab(), values).await {
                Ok(_) => {
                    message.set(Some("Saved".into()));
                    form.set(std::collections::BTreeMap::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let fields = setup_fields(&tab());

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Institution", title: "Academic setup", subtitle: Some("Departments, programs, subjects, sections and calendar.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Tabs {
                items: setup_tabs(),
                active: tab(),
                onselect: move |value| {
                    tab.set(value);
                    form.set(std::collections::BTreeMap::new());
                    revision += 1;
                },
            }
            div { class: "bento", style: "margin-top:12px",
                div { class: "card span-5",
                    div { class: "card-header", h3 { class: "card-title", "Add record" } }
                    form { onsubmit: submit,
                        div { class: "stack",
                            for spec in fields {
                                SetupField {
                                    field_key: spec.key.to_string(),
                                    label: spec.label.to_string(),
                                    kind: match spec.field_type { FieldType::Text => "text", FieldType::Number => "number", FieldType::Date => "date", FieldType::Select(_) => "select" }.to_string(),
                                    options: match spec.field_type { FieldType::Select(source) => options_for(source), _ => Vec::new() },
                                    value: form().get(spec.key).cloned().unwrap_or_default(),
                                    onchange: {
                                        let key = spec.key.to_string();
                                        move |value: String| {
                                            let mut map = form();
                                            map.insert(key.clone(), value);
                                            form.set(map);
                                        }
                                    },
                                }
                            }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, "Save" }
                        }
                    }
                }
                div { class: "span-7",
                    ui::Table {
                        headers: vec!["Record".into(), "Code / reference".into(), "Details".into()],
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { style: "font-weight:600", "{row.primary}" }
                                td { class: "mono small", "{row.secondary}" }
                                td { class: "muted small", "{row.meta}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------
fn issue_book(
    book_id: String,
    member_id: String,
    mut error: Signal<Option<String>>,
    mut message: Signal<Option<String>>,
    mut revision: Signal<u64>,
) {
    if member_id.is_empty() {
        error.set(Some("Select a member before issuing".into()));
        return;
    }
    spawn(async move {
        match api::library_issue(book_id, member_id).await {
            Ok(_) => {
                message.set(Some("Book issued".into()));
                revision += 1;
            }
            Err(err) => error.set(Some(err.to_string())),
        }
    });
}

fn return_book(
    loan_id: String,
    mut error: Signal<Option<String>>,
    mut message: Signal<Option<String>>,
    mut revision: Signal<u64>,
) {
    spawn(async move {
        match api::library_return(loan_id).await {
            Ok(info) => {
                message.set(Some(if info.fine_minor > 0 {
                    format!(
                        "Returned · fine {}",
                        Money::from_minor(info.fine_minor).format_inr()
                    )
                } else {
                    "Returned with no fine".into()
                }));
                revision += 1;
            }
            Err(err) => error.set(Some(err.to_string())),
        }
    });
}

#[component]
fn Library() -> Element {
    let mut tab = use_signal(|| "books".to_string());
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut books = use_signal(|| None::<ListResponse<LibraryBookItem>>);
    let mut loans = use_signal(Vec::<LibraryLoanItem>::new);
    let mut members = use_signal(Vec::<api::LookupOption>::new);
    let mut member = use_signal(String::new);
    let revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let message = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::library_members().await {
                if member().is_empty()
                    && let Some(first) = list.first()
                {
                    member.set(first.id.clone());
                }
                members.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        let current = tab();
        spawn(async move {
            if current == "books" {
                match api::library_books(None, Some(100), Some(0)).await {
                    Ok(page) => books.set(Some(page)),
                    Err(err) => error.set(Some(err.to_string())),
                }
            } else {
                match api::library_loans(None, Some(100)).await {
                    Ok(rows) => loans.set(rows),
                    Err(err) => error.set(Some(err.to_string())),
                }
            }
        });
    });

    let member_options = members()
        .into_iter()
        .map(|m| (m.id, m.label))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Library").to_string(), subtitle: Some("Catalog, copies and circulation.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "card", style: "margin-bottom:12px",
                div { class: "row",
                    span { class: "small muted", {t(locale, "Issue to member")} }
                    div { style: "min-width:280px",
                        ui::SelectInput {
                            value: member(),
                            options: member_options,
                            onchange: move |value| member.set(value),
                        }
                    }
                }
            }
            ui::Tabs {
                items: vec![("books".into(), t(locale, "Catalog").to_string()), ("loans".into(), t(locale, "Loans").to_string())],
                active: tab(),
                onselect: move |value| tab.set(value),
            }
            if tab() == "books" {
                ui::Table {
                    headers: vec![
                        t(locale, "Title").to_string(),
                        t(locale, "Author").to_string(),
                        t(locale, "ISBN").to_string(),
                        t(locale, "Available").to_string(),
                        String::new(),
                    ],
                    for book in books().map(|p| p.items).unwrap_or_default() {
                        tr { key: "{book.id}",
                            td { style: "font-weight:600", "{book.title}" }
                            td { "{book.author}" }
                            td { class: "mono small", "{book.isbn.clone().unwrap_or_default()}" }
                            td { span { class: if book.copies_available > 0 { "badge badge-positive" } else { "badge" }, "{book.copies_available}/{book.copies_total}" } }
                            td { class: "right",
                                ui::Button {
                                    small: true,
                                    disabled: book.copies_available == 0,
                                    onclick: { let id = book.id.clone(); move |_| issue_book(id.clone(), member(), error, message, revision) },
                                    {t(locale, "Issue")}
                                }
                            }
                        }
                    }
                }
            } else {
                ui::Table {
                    headers: vec![
                        t(locale, "Book").to_string(),
                        t(locale, "Member").to_string(),
                        t(locale, "Issued").to_string(),
                        t(locale, "Due").to_string(),
                        t(locale, "Status").to_string(),
                        t(locale, "Fine").to_string(),
                        String::new(),
                    ],
                    for loan in loans() {
                        tr { key: "{loan.id}",
                            td { style: "font-weight:600", "{loan.book_title}" }
                            td { "{loan.member_name}" }
                            td { "{loan.issued_on}" }
                            td { "{loan.due_on}" }
                            td { span { class: "badge", "{loan.status}" } }
                            td { class: "num", {Money::from_minor(loan.fine_minor).format_inr()} }
                            td { class: "right",
                                if loan.status == "issued" || loan.status == "overdue" {
                                    ui::Button {
                                        small: true,
                                        onclick: { let id = loan.id.clone(); move |_| return_book(id.clone(), error, message, revision) },
                                        {t(locale, "Return")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Hostel
// ---------------------------------------------------------------------------

#[component]
fn Hostel() -> Element {
    let mut rooms = use_signal(Vec::<HostelRoomItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut room = use_signal(String::new);
    let mut beds = use_signal(Vec::<HostelBedItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut allotments = use_signal(Vec::<HostelAllotmentItem>::new);
    let mut visitors = use_signal(Vec::<HostelVisitorItem>::new);
    let mut visitor_name = use_signal(String::new);
    let mut relation = use_signal(String::new);
    let mut purpose = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(rows) = api::hostel_rooms().await {
                if room().is_empty()
                    && let Some(first) = rows.first()
                {
                    room.set(first.id.clone());
                }
                rooms.set(rows);
            }
            if let Ok(list) = api::hostel_student_options().await {
                if student().is_empty()
                    && let Some(first) = list.first()
                {
                    student.set(first.id.clone());
                }
                students.set(list);
            }
            if let Ok(rows) = api::hostel_allotments(true).await {
                allotments.set(rows);
            }
            if let Ok(rows) = api::hostel_visitors().await {
                visitors.set(rows);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        let room_id = room();
        spawn(async move {
            if room_id.is_empty() {
                return;
            }
            match api::hostel_beds(room_id).await {
                Ok(rows) => beds.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let student_options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Hostel").to_string(), subtitle: Some("Occupancy, allotment and visitor log.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "card", style: "margin-bottom:12px",
                div { class: "row",
                    span { class: "small muted", {t(locale, "Allot to")} }
                    div { style: "min-width:300px",
                        ui::SelectInput { value: student(), options: student_options, onchange: move |value| student.set(value) }
                    }
                }
            }
            div { class: "split",
                div { class: "master-list",
                    for item in rooms() {
                        button {
                            r#type: "button",
                            key: "{item.id}",
                            class: if room() == item.id { "master-item active" } else { "master-item" },
                            onclick: {
                                let id = item.id.clone();
                                move |_| { room.set(id.clone()); revision += 1; }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{item.building_name} · {item.room_number}" }
                                div { class: "xs muted", "{item.room_type} · {item.occupied}/{item.capacity} beds" }
                            }
                            span { class: "badge", {Money::from_minor(item.fee_minor).format_inr()} }
                        }
                    }
                }
                div { class: "stack",
                    ui::Card { title: t(locale, "Beds").to_string(),
                        div { class: "table-wrap",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Bed")} } th { {t(locale, "Status")} } th { {t(locale, "Occupant")} } th { "" } } }
                                tbody {
                                    for bed in beds() {
                                        tr { key: "{bed.id}",
                                            td { "{bed.bed_label}" }
                                            td { span { class: if bed.status == "vacant" { "badge badge-positive" } else { "badge badge-warning" }, "{bed.status}" } }
                                            td { {bed.occupant_name.clone().unwrap_or_default()} }
                                            td { class: "right",
                                                if bed.status == "vacant" {
                                                    ui::Button { small: true,
                                                        onclick: {
                                                            let bed_id = bed.id.clone();
                                                            move |_| {
                                                                let bed_id = bed_id.clone();
                                                                let student_id = student();
                                                                spawn(async move {
                                                                    match api::hostel_allot(bed_id, student_id).await {
                                                                        Ok(_) => { message.set(Some("Bed allotted".into())); revision += 1; }
                                                                        Err(err) => error.set(Some(err.to_string())),
                                                                    }
                                                                });
                                                            }
                                                        },
                                                        {t(locale, "Allot")}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    ui::Card { title: t(locale, "Active allotments").to_string(),
                        div { class: "table-wrap",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Student")} } th { {t(locale, "Room")} } th { {t(locale, "Bed")} } th { {t(locale, "Since")} } th { "" } } }
                                tbody {
                                    for allotment in allotments() {
                                        tr { key: "{allotment.id}",
                                            td { "{allotment.student_name}" }
                                            td { "{allotment.room_number}" }
                                            td { "{allotment.bed_label}" }
                                            td { "{allotment.allotted_on}" }
                                            td { class: "right",
                                                ui::Button { small: true,
                                                    onclick: {
                                                        let id = allotment.id.clone();
                                                        move |_| {
                                                            let id = id.clone();
                                                            spawn(async move {
                                                                let _ = api::hostel_vacate(id).await;
                                                                revision += 1;
                                                            });
                                                        }
                                                    },
                                                    {t(locale, "Vacate")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    ui::Card { title: t(locale, "Visitor log").to_string(),
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Visitor").to_string(),
                                ui::TextInput { value: "{visitor_name}", oninput: move |v| visitor_name.set(v) }
                            }
                            ui::Field { label: t(locale, "Relation").to_string(),
                                ui::TextInput { value: "{relation}", oninput: move |v| relation.set(v) }
                            }
                            ui::Field { label: t(locale, "Purpose").to_string(),
                                ui::TextInput { value: "{purpose}", oninput: move |v| purpose.set(v) }
                            }
                        }
                        div { class: "row", style: "margin-top:8px;justify-content:flex-end",
                            ui::Button { small: true,
                                onclick: move |_| {
                                    let input = HostelVisitorInput {
                                        student_id: student(),
                                        visitor_name: visitor_name(),
                                        relation: { let v = relation(); (!v.is_empty()).then_some(v) },
                                        phone: None,
                                        purpose: { let v = purpose(); (!v.is_empty()).then_some(v) },
                                    };
                                    spawn(async move {
                                        match api::hostel_log_visitor(input).await {
                                            Ok(_) => { message.set(Some("Visitor logged".into())); visitor_name.set(String::new()); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Log visitor")}
                            }
                        }
                        div { class: "table-wrap", style: "margin-top:8px",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Visitor")} } th { {t(locale, "Student")} } th { {t(locale, "Purpose")} } th { {t(locale, "In")} } th { {t(locale, "Out")} } } }
                                tbody {
                                    for visit in visitors() {
                                        tr { key: "{visit.id}",
                                            td { "{visit.visitor_name}" }
                                            td { "{visit.student_name}" }
                                            td { {visit.purpose.clone().unwrap_or_default()} }
                                            td { class: "xs muted", "{visit.in_at}" }
                                            td { class: "xs muted", {visit.out_at.clone().unwrap_or_else(|| "still in".into())} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            OutpassCard {}
            MessCard {}
        }
    }
}

/// Hostel outpass requests and their approval.
#[component]
fn OutpassCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::HostelOutpassItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut from_at = use_signal(String::new);
    let mut to_at = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::hostel_outpasses(None).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::hostel_student_options().await {
                students.set(list);
            }
        });
    });

    let options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let file_outpass = move |_| {
        spawn(async move {
            let normalize = |value: String| {
                if value.len() == 16 {
                    format!("{value}:00Z")
                } else {
                    value
                }
            };
            let target = (!student().is_empty()).then_some(student());
            match api::hostel_outpass_request(
                target,
                reason(),
                normalize(from_at()),
                normalize(to_at()),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Outpass requested".into()));
                    reason.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Outpasses").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Student").to_string(),
                    ui::SelectInput {
                        value: student(),
                        options: [("".to_string(), t(locale, "Myself").to_string())].into_iter().chain(options).collect::<Vec<_>>(),
                        onchange: move |value| student.set(value),
                    }
                }
                ui::Field { label: t(locale, "From").to_string(), required: true,
                    input { class: "input", r#type: "datetime-local", value: "{from_at}", oninput: move |e: FormEvent| from_at.set(e.value()) }
                }
                ui::Field { label: t(locale, "To").to_string(), required: true,
                    input { class: "input", r#type: "datetime-local", value: "{to_at}", oninput: move |e: FormEvent| to_at.set(e.value()) }
                }
                ui::Field { label: t(locale, "Reason").to_string(), required: true,
                    ui::TextInput { value: "{reason}", oninput: move |v| reason.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: file_outpass, {t(locale, "Request outpass")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Student")} }
                        th { {t(locale, "Reason")} }
                        th { {t(locale, "From")} }
                        th { {t(locale, "To")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td {
                                    div { style: "font-weight:600", "{row.student_name}" }
                                    div { class: "xs muted", "{row.admission_number}" }
                                }
                                td { "{row.reason}" }
                                td { class: "xs muted", "{row.from_at}" }
                                td { class: "xs muted", "{row.to_at}" }
                                td { span { class: if row.status == "approved" { "badge badge-positive" } else if row.status == "rejected" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                td { class: "right",
                                    if row.status == "pending" {
                                        ui::Button {
                                            small: true,
                                            variant: ui::ButtonVariant::Primary,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::hostel_outpass_decide(id, true).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Approve")}
                                        }
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::hostel_outpass_decide(id, false).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Reject")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Mess plans and student subscriptions.
#[component]
fn MessCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut plans = use_signal(Vec::<api::MessPlanItem>::new);
    let mut subscriptions = use_signal(Vec::<api::MessSubscriptionItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut plan = use_signal(String::new);
    let mut starts_on = use_signal(|| chrono::Utc::now().date_naive().to_string());
    let mut plan_name = use_signal(String::new);
    let mut plan_fee = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::hostel_mess_plans().await {
                Ok(rows) => {
                    if plan().is_empty()
                        && let Some(first) = rows.first()
                    {
                        plan.set(first.id.clone());
                    }
                    plans.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(rows) = api::hostel_mess_subscriptions(Some(100)).await {
                subscriptions.set(rows);
            }
            if let Ok(list) = api::hostel_student_options().await {
                if student().is_empty()
                    && let Some(first) = list.first()
                {
                    student.set(first.id.clone());
                }
                students.set(list);
            }
        });
    });

    let student_options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let plan_options = plans()
        .into_iter()
        .filter(|p| p.is_active)
        .map(|p| {
            (
                p.id,
                format!(
                    "{} · {}",
                    p.name,
                    Money::from_minor(p.monthly_minor).format_inr()
                ),
            )
        })
        .collect::<Vec<_>>();

    let subscribe = move |_| {
        spawn(async move {
            match api::hostel_mess_subscribe(student(), plan(), starts_on()).await {
                Ok(_) => {
                    message.set(Some("Subscribed".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let create_plan = move |_| {
        let fee: i64 = plan_fee().trim().parse().unwrap_or(-1);
        spawn(async move {
            match api::hostel_mess_plan_create(plan_name(), fee).await {
                Ok(_) => {
                    message.set(Some("Mess plan created".into()));
                    plan_name.set(String::new());
                    plan_fee.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Mess").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Student").to_string(),
                    ui::SelectInput { value: student(), options: student_options.clone(), onchange: move |value| student.set(value) }
                }
                ui::Field { label: t(locale, "Plan").to_string(),
                    ui::SelectInput { value: plan(), options: plan_options.clone(), onchange: move |value| plan.set(value) }
                }
                ui::Field { label: t(locale, "From").to_string(),
                    input { class: "input", r#type: "date", value: "{starts_on}", oninput: move |e: FormEvent| starts_on.set(e.value()) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: subscribe, {t(locale, "Subscribe")} }
            }
            div { class: "form-row", style: "margin-top:16px",
                ui::Field { label: t(locale, "Plan name").to_string(),
                    ui::TextInput { value: "{plan_name}", oninput: move |v| plan_name.set(v) }
                }
                ui::Field { label: t(locale, "Monthly fee (paise)").to_string(),
                    ui::TextInput { value: "{plan_fee}", kind: "number", oninput: move |v| plan_fee.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: create_plan, {t(locale, "Create plan")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Student")} }
                        th { {t(locale, "Plan")} }
                        th { {t(locale, "From")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for row in subscriptions() {
                            tr { key: "{row.id}",
                                td {
                                    div { style: "font-weight:600", "{row.student_name}" }
                                    div { class: "xs muted", "{row.admission_number}" }
                                }
                                td {
                                    div { "{row.plan_name}" }
                                    div { class: "xs muted", {Money::from_minor(row.monthly_minor).format_inr()} }
                                }
                                td { class: "xs muted", "{row.starts_on}" }
                                td { span { class: if row.status == "active" { "badge badge-positive" } else { "badge" }, "{row.status}" } }
                                td { class: "right",
                                    if row.status == "active" {
                                        ui::Button {
                                            small: true,
                                            onclick: {
                                                let id = row.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        match api::hostel_mess_cancel(id).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            {t(locale, "Cancel")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Transport
// ---------------------------------------------------------------------------

#[component]
fn Transport() -> Element {
    let mut routes = use_signal(Vec::<TransportRouteItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut route = use_signal(String::new);
    let mut stops = use_signal(Vec::<TransportStopItem>::new);
    let mut stop = use_signal(String::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut allocations = use_signal(Vec::<TransportAllocationItem>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(rows) = api::transport_routes().await {
                if route().is_empty()
                    && let Some(first) = rows.first()
                {
                    route.set(first.id.clone());
                }
                routes.set(rows);
            }
            if let Ok(list) = api::transport_student_options().await {
                if student().is_empty()
                    && let Some(first) = list.first()
                {
                    student.set(first.id.clone());
                }
                students.set(list);
            }
            if let Ok(rows) = api::transport_allocations(true).await {
                allocations.set(rows);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        let route_id = route();
        spawn(async move {
            if route_id.is_empty() {
                return;
            }
            if let Ok(rows) = api::transport_stops(route_id).await {
                if stop().is_empty()
                    && let Some(first) = rows.first()
                {
                    stop.set(first.id.clone());
                }
                stops.set(rows);
            }
        });
    });

    let student_options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let stop_options = stops()
        .into_iter()
        .map(|s| (s.id, format!("{} · {}", s.sequence, s.name)))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Transport").to_string(), subtitle: Some("Routes, stops and student allocation.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for item in routes() {
                        button {
                            r#type: "button",
                            key: "{item.id}",
                            class: if route() == item.id { "master-item active" } else { "master-item" },
                            onclick: {
                                let id = item.id.clone();
                                move |_| { route.set(id.clone()); stop.set(String::new()); revision += 1; }
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{item.name}" }
                                div { class: "xs muted", "{item.code} · {item.allocated} students · {item.stops} stops" }
                            }
                            span { class: "badge", {Money::from_minor(item.fee_minor).format_inr()} }
                        }
                    }
                }
                div { class: "stack",
                    ui::Card { title: t(locale, "Allocate student").to_string(),
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Student").to_string(),
                                ui::SelectInput { value: student(), options: student_options, onchange: move |value| student.set(value) }
                            }
                            ui::Field { label: t(locale, "Stop").to_string(),
                                ui::SelectInput { value: stop(), options: stop_options, onchange: move |value| stop.set(value) }
                            }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button {
                                variant: ui::ButtonVariant::Primary,
                                onclick: move |_| {
                                    let route_id = route();
                                    let student_id = student();
                                    let stop_id = stop();
                                    spawn(async move {
                                        match api::transport_allocate(student_id, route_id, (!stop_id.is_empty()).then_some(stop_id)).await {
                                            Ok(_) => { message.set(Some("Student allocated".into())); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Allocate")}
                            }
                        }
                    }
                    ui::Card { title: t(locale, "Active allocations").to_string(),
                        div { class: "table-wrap",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Student")} } th { {t(locale, "Route")} } th { {t(locale, "Stop")} } th { {t(locale, "Status")} } th { "" } } }
                                tbody {
                                    for allocation in allocations() {
                                        tr { key: "{allocation.id}",
                                            td {
                                                div { style: "font-weight:600", "{allocation.student_name}" }
                                                div { class: "xs muted", "{allocation.admission_number}" }
                                            }
                                            td { "{allocation.route_name}" }
                                            td { {allocation.stop_name.clone().unwrap_or_default()} }
                                            td { span { class: "badge", "{allocation.status}" } }
                                            td { class: "right",
                                                ui::Button { small: true,
                                                    onclick: {
                                                        let id = allocation.id.clone();
                                                        move |_| {
                                                            let id = id.clone();
                                                            spawn(async move {
                                                                let _ = api::transport_cancel(id).await;
                                                                revision += 1;
                                                            });
                                                        }
                                                    },
                                                    {t(locale, "Cancel")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            FleetCard {}
        }
    }
}

/// Transport vehicles and drivers.
#[component]
fn FleetCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut vehicles = use_signal(Vec::<api::TransportVehicleItem>::new);
    let mut drivers = use_signal(Vec::<api::TransportDriverItem>::new);
    let mut registration = use_signal(String::new);
    let mut capacity = use_signal(|| "40".to_string());
    let mut model = use_signal(String::new);
    let mut driver_name = use_signal(String::new);
    let mut driver_phone = use_signal(String::new);
    let mut license_no = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::transport_vehicles().await {
                Ok(rows) => vehicles.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::transport_drivers().await {
                Ok(rows) => drivers.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let add_vehicle = move |_| {
        let seats = capacity().trim().parse().unwrap_or(0);
        let vehicle_model = model();
        spawn(async move {
            match api::transport_vehicle_create(
                registration(),
                seats,
                (!vehicle_model.is_empty()).then_some(vehicle_model),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Vehicle added".into()));
                    registration.set(String::new());
                    model.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let add_driver = move |_| {
        let phone = driver_phone();
        spawn(async move {
            match api::transport_driver_create(
                driver_name(),
                (!phone.is_empty()).then_some(phone),
                license_no(),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Driver added".into()));
                    driver_name.set(String::new());
                    driver_phone.set(String::new());
                    license_no.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Fleet").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Registration").to_string(),
                    ui::TextInput { value: "{registration}", oninput: move |v| registration.set(v) }
                }
                ui::Field { label: t(locale, "Capacity").to_string(),
                    ui::TextInput { value: "{capacity}", kind: "number", oninput: move |v| capacity.set(v) }
                }
                ui::Field { label: t(locale, "Model").to_string(),
                    ui::TextInput { value: "{model}", oninput: move |v| model.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: add_vehicle, {t(locale, "Add vehicle")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Registration")} }
                        th { {t(locale, "Model")} }
                        th { {t(locale, "Capacity")} }
                    } }
                    tbody {
                        for vehicle in vehicles() {
                            tr { key: "{vehicle.id}",
                                td { class: "mono small", "{vehicle.registration_no}" }
                                td { {vehicle.model.clone().unwrap_or_default()} }
                                td { class: "num", "{vehicle.capacity}" }
                            }
                        }
                    }
                }
            }
            div { class: "form-row", style: "margin-top:16px",
                ui::Field { label: t(locale, "Driver name").to_string(),
                    ui::TextInput { value: "{driver_name}", oninput: move |v| driver_name.set(v) }
                }
                ui::Field { label: t(locale, "Phone").to_string(),
                    ui::TextInput { value: "{driver_phone}", oninput: move |v| driver_phone.set(v) }
                }
                ui::Field { label: t(locale, "Licence number").to_string(),
                    ui::TextInput { value: "{license_no}", oninput: move |v| license_no.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: add_driver, {t(locale, "Add driver")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Driver name")} }
                        th { {t(locale, "Phone")} }
                        th { {t(locale, "Licence number")} }
                    } }
                    tbody {
                        for driver in drivers() {
                            tr { key: "{driver.id}",
                                td { "{driver.name}" }
                                td { {driver.phone.clone().unwrap_or_default()} }
                                td { class: "mono small", "{driver.license_no}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// HR: staff attendance, leave types and leave requests.
#[component]
fn Hr() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut staff = use_signal(Vec::<api::LookupOption>::new);
    let mut attendance = use_signal(Vec::<api::StaffAttendanceItem>::new);
    let mut leave_types = use_signal(Vec::<api::StaffLeaveTypeItem>::new);
    let mut leaves = use_signal(Vec::<api::StaffLeaveItem>::new);
    let mut attendance_date = use_signal(|| chrono::Utc::now().date_naive().to_string());
    let mut attendance_staff = use_signal(String::new);
    let mut attendance_status = use_signal(|| "present".to_string());
    let mut type_name = use_signal(String::new);
    let mut type_code = use_signal(String::new);
    let mut type_quota = use_signal(|| "12".to_string());
    let mut leave_staff = use_signal(String::new);
    let mut leave_type = use_signal(String::new);
    let mut leave_from = use_signal(String::new);
    let mut leave_to = use_signal(String::new);
    let mut leave_reason = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        let day = attendance_date();
        spawn(async move {
            if let Ok(list) = api::hr_staff_options().await {
                if attendance_staff().is_empty()
                    && let Some(first) = list.first()
                {
                    attendance_staff.set(first.id.clone());
                }
                if leave_staff().is_empty()
                    && let Some(first) = list.first()
                {
                    leave_staff.set(first.id.clone());
                }
                staff.set(list);
            }
            match api::hr_staff_attendance(day).await {
                Ok(rows) => attendance.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::hr_leave_types().await {
                Ok(rows) => {
                    if leave_type().is_empty()
                        && let Some(first) = rows.first()
                    {
                        leave_type.set(first.id.clone());
                    }
                    leave_types.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::hr_staff_leaves(None, Some(100)).await {
                Ok(rows) => leaves.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let staff_options = staff()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let type_options = leave_types()
        .into_iter()
        .map(|t| (t.id, format!("{} ({})", t.name, t.code)))
        .collect::<Vec<_>>();

    let mark = move |_| {
        spawn(async move {
            match api::hr_staff_attendance_mark(
                attendance_staff(),
                attendance_date(),
                attendance_status(),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Attendance saved".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let create_type = move |_| {
        let quota = type_quota().trim().parse().unwrap_or(0);
        spawn(async move {
            match api::hr_leave_type_create(type_name(), type_code(), quota, true).await {
                Ok(_) => {
                    message.set(Some("Leave type created".into()));
                    type_name.set(String::new());
                    type_code.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let request_leave = move |_| {
        spawn(async move {
            match api::hr_staff_leave_request(
                leave_staff(),
                leave_type(),
                leave_from(),
                leave_to(),
                leave_reason(),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Leave requested".into()));
                    leave_reason.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "People", title: t(locale, "Human resources").to_string(), subtitle: Some("Staff attendance and leave.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "stack",
                LeaveBalancesCard {}
                ui::Card { title: t(locale, "Staff attendance").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Date").to_string(),
                            input { class: "input", r#type: "date", value: "{attendance_date}", oninput: move |e: FormEvent| attendance_date.set(e.value()) }
                        }
                        ui::Field { label: t(locale, "Staff").to_string(),
                            ui::SelectInput { value: attendance_staff(), options: staff_options.clone(), onchange: move |value| attendance_staff.set(value) }
                        }
                        ui::Field { label: t(locale, "Status").to_string(),
                            ui::SelectInput {
                                value: attendance_status(),
                                options: vec![
                                    ("present".into(), t(locale, "Present").to_string()),
                                    ("absent".into(), t(locale, "Absent").to_string()),
                                    ("half_day".into(), t(locale, "Half day").to_string()),
                                    ("leave".into(), t(locale, "On leave").to_string()),
                                    ("od".into(), t(locale, "On duty").to_string()),
                                ],
                                onchange: move |value| attendance_status.set(value),
                            }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { onclick: mark, {t(locale, "Mark attendance")} }
                    }
                    div { class: "table-wrap", style: "margin-top:12px",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Employee")} }
                                th { {t(locale, "Status")} }
                                th { {t(locale, "Check in")} }
                                th { {t(locale, "Check out")} }
                            } }
                            tbody {
                                for row in attendance() {
                                    tr { key: "{row.id}",
                                        td {
                                            div { style: "font-weight:600", "{row.staff_name}" }
                                            div { class: "xs muted", "{row.employee_no}" }
                                        }
                                        td { span { class: if row.status == "present" { "badge badge-positive" } else if row.status == "absent" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                        td { class: "xs muted", {row.check_in.clone().unwrap_or_default()} }
                                        td { class: "xs muted", {row.check_out.clone().unwrap_or_default()} }
                                    }
                                }
                            }
                        }
                    }
                }
                ui::Card { title: t(locale, "Leave types").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Name").to_string(),
                            ui::TextInput { value: "{type_name}", oninput: move |v| type_name.set(v) }
                        }
                        ui::Field { label: t(locale, "Code").to_string(),
                            ui::TextInput { value: "{type_code}", oninput: move |v| type_code.set(v) }
                        }
                        ui::Field { label: t(locale, "Annual quota").to_string(),
                            ui::TextInput { value: "{type_quota}", kind: "number", oninput: move |v| type_quota.set(v) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { onclick: create_type, {t(locale, "Add leave type")} }
                    }
                    div { class: "table-wrap", style: "margin-top:12px",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Name")} }
                                th { {t(locale, "Code")} }
                                th { {t(locale, "Annual quota")} }
                            } }
                            tbody {
                                for leave_type in leave_types() {
                                    tr { key: "{leave_type.id}",
                                        td { "{leave_type.name}" }
                                        td { class: "mono small", "{leave_type.code}" }
                                        td { class: "num", "{leave_type.annual_quota}" }
                                    }
                                }
                            }
                        }
                    }
                }
                ui::Card { title: t(locale, "Leave requests").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Staff").to_string(),
                            ui::SelectInput { value: leave_staff(), options: staff_options.clone(), onchange: move |value| leave_staff.set(value) }
                        }
                        ui::Field { label: t(locale, "Leave type").to_string(),
                            ui::SelectInput { value: leave_type(), options: type_options.clone(), onchange: move |value| leave_type.set(value) }
                        }
                        ui::Field { label: t(locale, "From").to_string(),
                            input { class: "input", r#type: "date", value: "{leave_from}", oninput: move |e: FormEvent| leave_from.set(e.value()) }
                        }
                        ui::Field { label: t(locale, "To").to_string(),
                            input { class: "input", r#type: "date", value: "{leave_to}", oninput: move |e: FormEvent| leave_to.set(e.value()) }
                        }
                        ui::Field { label: t(locale, "Reason").to_string(),
                            ui::TextInput { value: "{leave_reason}", oninput: move |v| leave_reason.set(v) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { onclick: request_leave, {t(locale, "Request leave")} }
                    }
                    div { class: "table-wrap", style: "margin-top:12px",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Staff")} }
                                th { {t(locale, "Leave type")} }
                                th { {t(locale, "From")} }
                                th { {t(locale, "To")} }
                                th { {t(locale, "Days")} }
                                th { {t(locale, "Status")} }
                                th { "" }
                            } }
                            tbody {
                                for row in leaves() {
                                    tr { key: "{row.id}",
                                        td {
                                            div { style: "font-weight:600", "{row.staff_name}" }
                                            div { class: "xs muted", "{row.employee_no}" }
                                        }
                                        td { "{row.leave_type}" }
                                        td { "{row.from_date}" }
                                        td { "{row.to_date}" }
                                        td { class: "num", "{row.days}" }
                                        td { span { class: if row.status == "approved" { "badge badge-positive" } else if row.status == "rejected" { "badge badge-danger" } else { "badge" }, "{row.status}" } }
                                        td { class: "right",
                                            if row.status == "pending" {
                                                ui::Button {
                                                    small: true,
                                                    variant: ui::ButtonVariant::Primary,
                                                    onclick: {
                                                        let id = row.id.clone();
                                                        move |_| {
                                                            let id = id.clone();
                                                            spawn(async move {
                                                                match api::hr_staff_leave_decide(id, true).await {
                                                                    Ok(_) => revision += 1,
                                                                    Err(err) => error.set(Some(err.to_string())),
                                                                }
                                                            });
                                                        }
                                                    },
                                                    {t(locale, "Approve")}
                                                }
                                                ui::Button {
                                                    small: true,
                                                    onclick: {
                                                        let id = row.id.clone();
                                                        move |_| {
                                                            let id = id.clone();
                                                            spawn(async move {
                                                                match api::hr_staff_leave_decide(id, false).await {
                                                                    Ok(_) => revision += 1,
                                                                    Err(err) => error.set(Some(err.to_string())),
                                                                }
                                                            });
                                                        }
                                                    },
                                                    {t(locale, "Reject")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Per staff leave balances for the current year.
#[component]
fn LeaveBalancesCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::StaffLeaveBalanceItem>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::hr_leave_balances(None).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    rsx! {
        ui::Card { title: t(locale, "Leave balances").to_string(),
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "row", style: "margin-bottom:8px",
                span { class: "xs muted", {t(locale, "Balances count approved and pending leave for this year.")} }
                span { class: "spacer" }
                ui::Button { small: true, onclick: move |_| revision += 1, {t(locale, "Refresh")} }
            }
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Employee")} }
                        th { {t(locale, "Leave type")} }
                        th { {t(locale, "Quota")} }
                        th { {t(locale, "Approved")} }
                        th { {t(locale, "Pending")} }
                        th { {t(locale, "Remaining")} }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.staff_id}-{row.leave_type_id}",
                                td {
                                    div { style: "font-weight:600", "{row.staff_name}" }
                                    div { class: "xs muted", "{row.employee_no}" }
                                }
                                td { "{row.leave_type}" }
                                td { class: "num", {if row.annual_quota == 0 { t(locale, "Unlimited").to_string() } else { row.annual_quota.to_string() }} }
                                td { class: "num", "{row.approved_days}" }
                                td { class: "num", "{row.pending_days}" }
                                td {
                                    if row.remaining < 0 {
                                        span { class: "badge", {t(locale, "Unlimited")} }
                                    } else {
                                        span { class: if row.remaining == 0 { "badge badge-warning" } else { "badge" }, "{row.remaining}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Payroll
// ---------------------------------------------------------------------------

#[component]
fn Payroll() -> Element {
    let today = chrono::Utc::now().date_naive();
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut runs = use_signal(Vec::<PayrollRunItem>::new);
    let mut selected = use_signal(|| None::<PayrollRunItem>);
    let mut payslips = use_signal(Vec::<PayslipItem>::new);
    let month_start = format!("{}-01", today.format("%Y-%m"));
    let mut period_start = use_signal(|| month_start.clone());
    let mut period_end = use_signal(|| today.to_string());
    let mut pay_date = use_signal(|| today.to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::payroll_runs().await {
                Ok(rows) => {
                    if selected().is_none()
                        && let Some(first) = rows.first()
                    {
                        selected.set(Some(first.clone()));
                    }
                    runs.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let Some(run) = selected() else {
                return;
            };
            match api::payroll_payslips(run.id).await {
                Ok(rows) => payslips.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let generate = move |_| {
        spawn(async move {
            match api::payroll_generate(period_start(), period_end(), pay_date()).await {
                Ok(_) => {
                    message.set(Some("Payroll processed".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "People", title: t(locale, "Payroll").to_string(), subtitle: Some("Monthly runs, payslips and statutory deductions.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Card { title: t(locale, "New payroll run").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Period start").to_string(), required: true,
                        input { class: "input", r#type: "date", value: "{period_start}", oninput: move |e: FormEvent| period_start.set(e.value()) }
                    }
                    ui::Field { label: t(locale, "Period end").to_string(), required: true,
                        input { class: "input", r#type: "date", value: "{period_end}", oninput: move |e: FormEvent| period_end.set(e.value()) }
                    }
                    ui::Field { label: t(locale, "Pay date").to_string(), required: true,
                        input { class: "input", r#type: "date", value: "{pay_date}", oninput: move |e: FormEvent| pay_date.set(e.value()) }
                    }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { variant: ui::ButtonVariant::Primary, onclick: generate, {t(locale, "Process payroll")} }
                }
            }
            div { style: "height:16px" }
            div { class: "split",
                div { class: "master-list",
                    for run in runs() {
                        button {
                            r#type: "button",
                            key: "{run.id}",
                            class: if selected().map(|r| r.id == run.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let run = run.clone();
                                move |_| selected.set(Some(run.clone()))
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{run.period_start} → {run.period_end}" },
                                div { class: "xs muted", "{run.employees} employees · net {Money::from_minor(run.net_minor).format_inr()}" }
                            }
                            span { class: "badge", "{run.status}" }
                        }
                    }
                    if runs().is_empty() { div { class: "empty", "No payroll runs yet" } }
                }
                ui::Card { title: t(locale, "Payslips").to_string(),
                    if let Some(run) = selected() {
                        div { class: "row", style: "margin-bottom:8px",
                            span { class: "badge", "{run.status}" }
                            span { class: "spacer" }
                            ui::Button { small: true, onclick: { let id = run.id.clone(); move |_| { let id = id.clone(); spawn(async move { let _ = api::payroll_set_status(id, "approved".into()).await; revision += 1; }); } }, {t(locale, "Approve")} }
                            ui::Button { small: true, onclick: { let id = run.id.clone(); move |_| { let id = id.clone(); spawn(async move { let _ = api::payroll_set_status(id, "paid".into()).await; revision += 1; }); } }, {t(locale, "Mark paid")} }
                        }
                    }
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr { th { {t(locale, "Staff")} } th { {t(locale, "Employee")} } th { {t(locale, "Gross")} } th { {t(locale, "Deductions")} } th { {t(locale, "Net")} } th { {t(locale, "Status")} } } }
                            tbody {
                                for slip in payslips() {
                                    tr { key: "{slip.id}",
                                        td { "{slip.staff_name}" }
                                        td { class: "mono small", "{slip.employee_no}" }
                                        td { class: "right num", {Money::from_minor(slip.gross_minor).format_inr()} }
                                        td { class: "right num", {Money::from_minor(slip.total_deductions_minor).format_inr()} }
                                        td { class: "right num", {Money::from_minor(slip.net_minor).format_inr()} }
                                        td { span { class: "badge", "{slip.status}" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Helpdesk
// ---------------------------------------------------------------------------

#[component]
fn Helpdesk() -> Element {
    let mut tickets = use_signal(Vec::<HelpdeskTicketItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<HelpdeskTicketItem>);
    let mut detail = use_signal(|| None::<HelpdeskTicketDetail>);
    let mut messages = use_signal(Vec::<HelpdeskMessageItem>::new);
    let mut reply = use_signal(String::new);
    let mut assignees = use_signal(Vec::<api::LookupOption>::new);
    let mut assignee = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::helpdesk_tickets(None, Some(100), Some(0)).await {
                Ok(rows) => {
                    if selected().is_none()
                        && let Some(first) = rows.first()
                    {
                        selected.set(Some(first.clone()));
                    }
                    tickets.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(list) = api::helpdesk_assignees().await {
                assignees.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let Some(ticket) = selected() else {
                return;
            };
            let id = ticket.id.clone();
            if let Ok(Some(row)) = api::helpdesk_ticket(id.clone()).await {
                detail.set(Some(row));
            }
            match api::helpdesk_messages(id).await {
                Ok(rows) => messages.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let assignee_options = assignees()
        .into_iter()
        .map(|a| (a.id, a.label))
        .collect::<Vec<_>>();

    let panel = match detail() {
        None => rsx! { ui::Skeleton { height: 220 } },
        Some(ticket) => {
            let ticket_id = ticket.id.clone();
            rsx! {
                ui::Card { title: "{ticket.subject}",
                    div { class: "row", style: "margin-bottom:8px",
                        span { class: "badge", "{ticket.category}" }
                        span { class: "badge badge-warning", "{ticket.priority}" }
                        span { class: "badge", "{ticket.status}" }
                        if ticket.sla_due_at.is_some() { span { class: "xs muted", "SLA {ticket.sla_due_at.clone().unwrap_or_default()}" } }
                        span { class: "spacer" }
                        ui::Button {
                            small: true,
                            variant: ui::ButtonVariant::Primary,
                            onclick: {
                                let id = ticket_id.clone();
                                move |_| {
                                    let id = id.clone();
                                    spawn(async move {
                                        match api::helpdesk_update(id, Some("resolved".into()), None, None).await {
                                            Ok(_) => { message.set(Some("Ticket resolved".into())); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Resolve")}
                        }
                    }
                    div { class: "small", style: "white-space:pre-wrap", "{ticket.description}" }
                    hr { class: "divider" }
                    div { class: "stack",
                        for item in messages() {
                            div { key: "{item.id}", class: "card", style: "padding:10px",
                                div { class: "row",
                                    span { class: "small", style: "font-weight:600", "{item.author_name.clone().unwrap_or_else(|| \"System\".into())}" }
                                    if item.is_internal { span { class: "badge badge-warning", "internal" } }
                                    span { class: "spacer" }
                                    span { class: "xs muted", "{item.created_at}" }
                                }
                                div { class: "small", style: "margin-top:4px;white-space:pre-wrap", "{item.body}" }
                            }
                        }
                    }
                    div { class: "row", style: "margin-top:12px",
                        div { style: "min-width:200px",
                            ui::SelectInput { value: assignee(), options: assignee_options, onchange: move |value| assignee.set(value) }
                        }
                        ui::Button {
                            small: true,
                            onclick: {
                                let id = ticket_id.clone();
                                move |_| {
                                    let id = id.clone();
                                    let who = assignee();
                                    spawn(async move {
                                        match api::helpdesk_update(id, None, None, Some(who)).await {
                                            Ok(_) => { message.set(Some("Assigned".into())); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Assign")}
                        }
                    }
                    div { class: "row", style: "margin-top:12px",
                        input { class: "input", placeholder: t(locale, "Write a reply…"), "aria-label": t(locale, "Write a reply…"), value: "{reply}", oninput: move |event| reply.set(event.value()) }
                        ui::Button {
                            variant: ui::ButtonVariant::Primary,
                            onclick: {
                                let id = ticket_id.clone();
                                move |_| {
                                    let id = id.clone();
                                    let body = reply();
                                    spawn(async move {
                                        match api::helpdesk_reply(id, body, false).await {
                                            Ok(_) => { reply.set(String::new()); message.set(Some("Reply sent".into())); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                }
                            },
                            {t(locale, "Send")}
                        }
                    }
                }
            }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Helpdesk").to_string(), subtitle: Some("Support tickets with SLA tracking and resolution.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for ticket in tickets() {
                        button {
                            r#type: "button",
                            key: "{ticket.id}",
                            class: if selected().map(|t| t.id == ticket.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let ticket = ticket.clone();
                                move |_| selected.set(Some(ticket.clone()))
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small truncate", style: "font-weight:600", "{ticket.subject}" }
                                div { class: "xs muted", "{ticket.category} · {ticket.message_count} messages" }
                            }
                            span { class: if ticket.sla_breached { "badge badge-danger" } else { "badge" },
                                if ticket.sla_breached { "SLA" } else { "{ticket.status}" }
                            }
                        }
                    }
                }
                {panel}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

fn advance_application(
    id: String,
    status: &'static str,
    round: Option<&'static str>,
    offer: Option<i64>,
    mut error: Signal<Option<String>>,
    mut revision: Signal<u64>,
) {
    spawn(async move {
        match api::placement_update_application(
            id,
            status.to_string(),
            round.map(str::to_string),
            offer,
        )
        .await
        {
            Ok(_) => revision += 1,
            Err(err) => error.set(Some(err.to_string())),
        }
    });
}

#[component]
fn Placement() -> Element {
    let mut drives = use_signal(Vec::<PlacementDriveItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<PlacementDriveItem>);
    let mut applications = use_signal(Vec::<PlacementApplicationItem>::new);
    let mut offer_amount = use_signal(|| "8500000".to_string());
    let revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::placement_drives().await {
                Ok(rows) => {
                    if selected().is_none()
                        && let Some(first) = rows.first()
                    {
                        selected.set(Some(first.clone()));
                    }
                    drives.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let Some(drive) = selected() else {
                return;
            };
            match api::placement_applications(drive.id).await {
                Ok(rows) => applications.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Learning", title: t(locale, "Placement").to_string(), subtitle: Some("Drives, application pipeline and offers.".into()) }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for drive in drives() {
                        button {
                            r#type: "button",
                            key: "{drive.id}",
                            class: if selected().map(|d| d.id == drive.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let drive = drive.clone();
                                move |_| selected.set(Some(drive.clone()))
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small truncate", style: "font-weight:600", "{drive.title}" }
                                div { class: "xs muted", "{drive.company_name} · {drive.drive_date}" }
                            }
                            span { class: "badge", "{drive.offers}/{drive.applications}" }
                        }
                    }
                }
                div { class: "stack",
                    div { class: "card",
                        div { class: "row",
                            span { class: "small muted", "Offer amount (paise)" }
                            div { style: "max-width:180px",
                                input { class: "input", value: "{offer_amount}", oninput: move |event| offer_amount.set(event.value()) }
                            }
                        }
                    }
                    ui::Card { title: t(locale, "Applications").to_string(),
                        div { class: "table-wrap",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Student")} } th { {t(locale, "Status")} } th { {t(locale, "Round")} } th { {t(locale, {t(locale, "Offer")})} } th { "" } } }
                                tbody {
                                    for application in applications() {
                                        tr { key: "{application.id}",
                                            td {
                                                div { style: "font-weight:600", "{application.student_name}" }
                                                div { class: "xs muted", "{application.admission_number}" }
                                            }
                                            td { span { class: if application.status == "offered" { "badge badge-positive" } else if application.status == "rejected" { "badge badge-danger" } else { "badge" }, "{application.status}" } }
                                            td { {application.current_round.clone().unwrap_or_default()} }
                                            td { class: "num", {application.offer_minor.map(|v| Money::from_minor(v).format_inr()).unwrap_or_default()} }
                                            td { class: "right",
                                                div { class: "row-tight", style: "justify-content:flex-end",
                                                    if application.status == "applied" {
                                                        ui::Button { small: true, onclick: { let id = application.id.clone(); move |_| advance_application(id.clone(), "shortlisted", Some("Aptitude"), None, error, revision) }, {t(locale, "Shortlist")} }
                                                    } else if application.status == "shortlisted" {
                                                        ui::Button { small: true, onclick: { let id = application.id.clone(); move |_| advance_application(id.clone(), "interviewed", Some("Technical"), None, error, revision) }, {t(locale, "Interview")} }
                                                    } else if application.status == "interviewed" {
                                                        ui::Button { small: true, variant: ui::ButtonVariant::Primary, onclick: { let id = application.id.clone(); move |_| advance_application(id.clone(), "offered", Some({t(locale, "Offer")}), offer_amount().parse::<i64>().ok(), error, revision) }, {t(locale, "Offer")} }
                                                    }
                                                    if application.status != "offered" && application.status != "rejected" {
                                                        ui::Button { small: true, onclick: { let id = application.id.clone(); move |_| advance_application(id.clone(), "rejected", None, None, error, revision) }, {t(locale, "Reject")} }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Accreditation
// ---------------------------------------------------------------------------

#[component]
fn Accreditation() -> Element {
    let mut frameworks = use_signal(Vec::<AccreditationFrameworkItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut selected = use_signal(|| None::<AccreditationFrameworkItem>);
    let mut entries = use_signal(Vec::<AccreditationDataItem>::new);
    let mut years = use_signal(Vec::<api::LookupOption>::new);
    let mut year = use_signal(String::new);
    let mut section = use_signal(|| "Criterion 1".to_string());
    let mut metric = use_signal(String::new);
    let mut value = use_signal(|| "{}".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(rows) = api::accreditation_frameworks().await {
                if selected().is_none()
                    && let Some(first) = rows.first()
                {
                    selected.set(Some(first.clone()));
                }
                frameworks.set(rows);
            }
            if let Ok(list) = api::master_academic_years().await {
                years.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let Some(framework) = selected() else {
                return;
            };
            match api::accreditation_data(framework.id).await {
                Ok(rows) => entries.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let year_options = years()
        .into_iter()
        .map(|y| (y.id, y.label))
        .collect::<Vec<_>>();

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Quality", title: t(locale, "Accreditation").to_string(), subtitle: Some("Framework data collection, verification and export readiness.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "split",
                div { class: "master-list",
                    for framework in frameworks() {
                        button {
                            r#type: "button",
                            key: "{framework.id}",
                            class: if selected().map(|f| f.id == framework.id).unwrap_or(false) { "master-item active" } else { "master-item" },
                            onclick: {
                                let framework = framework.clone();
                                move |_| selected.set(Some(framework.clone()))
                            },
                            div { style: "flex:1;min-width:0",
                                div { class: "small", style: "font-weight:600", "{framework.name}" }
                                div { class: "xs muted", "{framework.version}" }
                            }
                            span { class: "badge", "{framework.entries}" }
                        }
                    }
                    if frameworks().is_empty() { div { class: "empty", "No frameworks configured" } }
                }
                div { class: "stack",
                    ui::Card { title: t(locale, "Add data point").to_string(),
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Section").to_string(),
                                ui::TextInput { value: "{section}", oninput: move |v| section.set(v) }
                            }
                            ui::Field { label: t(locale, "Metric").to_string(), required: true,
                                ui::TextInput { value: "{metric}", oninput: move |v| metric.set(v) }
                            }
                            ui::Field { label: t(locale, "Academic year").to_string(),
                                ui::SelectInput { value: "{year}", options: year_options, onchange: move |v| year.set(v) }
                            }
                        }
                        ui::Field { label: t(locale, "Value (JSON)").to_string(), hint: Some("e.g. {\"students\": 1200, \"faculty\": 84}".into()),
                            textarea { class: "textarea", value: "{value}", oninput: move |e| value.set(e.value()) }
                        }
                        div { class: "row", style: "margin-top:8px;justify-content:flex-end",
                            ui::Button {
                                variant: ui::ButtonVariant::Primary,
                                onclick: move |_| {
                                    let Some(framework) = selected() else { return; };
                                    let y = year();
                                    let payload = value();
                                    let sec = section();
                                    let met = metric();
                                    spawn(async move {
                                        match api::accreditation_save(framework.id, sec, met, (!y.is_empty()).then_some(y), payload).await {
                                            Ok(_) => { message.set(Some("Data point saved".into())); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Save")}
                            }
                        }
                    }
                    ui::Card { title: t(locale, "Collected data").to_string(),
                        div { class: "table-wrap",
                            table { class: "table",
                                thead { tr { th { {t(locale, "Section")} } th { {t(locale, "Metric")} } th { {t(locale, "Year")} } th { {t(locale, "Value")} } th { {t(locale, "Verified")} } th { "" } } }
                                tbody {
                                    for entry in entries() {
                                        tr { key: "{entry.id}",
                                            td { "{entry.section}" }
                                            td { style: "font-weight:600", "{entry.metric}" }
                                            td { {entry.academic_year.clone().unwrap_or_default()} }
                                            td { class: "mono xs", "{entry.value}" }
                                            td { span { class: if entry.verified { "badge badge-positive" } else { "badge badge-warning" }, if entry.verified { "verified" } else { "pending" } } }
                                            td { class: "right",
                                                div { class: "row-tight", style: "justify-content:flex-end",
                                                    ui::Button { small: true,
                                                        onclick: {
                                                            let id = entry.id.clone();
                                                            let verified = entry.verified;
                                                            move |_| {
                                                                let id = id.clone();
                                                                spawn(async move {
                                                                    let _ = api::accreditation_verify(id, !verified).await;
                                                                    revision += 1;
                                                                });
                                                            }
                                                        },
                                                        if entry.verified { "Unverify" } else { "Verify" }
                                                    }
                                                    ui::Button { small: true,
                                                        onclick: {
                                                            let id = entry.id.clone();
                                                            move |_| {
                                                                let id = id.clone();
                                                                spawn(async move {
                                                                    let _ = api::accreditation_delete(id).await;
                                                                    revision += 1;
                                                                });
                                                            }
                                                        },
                                                        "Delete"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// LMS: assignments, submissions and grading.
#[component]
fn Lms() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut courses = use_signal(Vec::<api::LookupOption>::new);
    let mut assignments = use_signal(Vec::<api::LmsAssignmentItem>::new);
    let mut selected = use_signal(|| None::<api::LmsAssignmentItem>);
    let mut submissions = use_signal(Vec::<api::LmsSubmissionItem>::new);
    let mut grading = use_signal(|| None::<api::LmsSubmissionItem>);
    let mut course = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut instructions = use_signal(String::new);
    let mut due_at = use_signal(String::new);
    let mut max_marks = use_signal(|| "100".to_string());
    let mut submit_assignment = use_signal(String::new);
    let mut content = use_signal(String::new);
    let mut marks = use_signal(String::new);
    let mut feedback = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(list) = api::lms_course_options().await {
                if course().is_empty()
                    && let Some(first) = list.first()
                {
                    course.set(first.id.clone());
                }
                courses.set(list);
            }
            match api::lms_assignments(None, Some(100)).await {
                Ok(rows) => {
                    if submit_assignment().is_empty()
                        && let Some(first) = rows.first()
                    {
                        submit_assignment.set(first.id.clone());
                    }
                    assignments.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    use_effect(move || {
        let Some(assignment) = selected() else {
            submissions.set(Vec::new());
            return;
        };
        spawn(async move {
            match api::lms_submissions(assignment.id).await {
                Ok(rows) => submissions.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let course_options = courses()
        .into_iter()
        .map(|c| (c.id, c.label))
        .collect::<Vec<_>>();
    let assignment_options = assignments()
        .into_iter()
        .map(|a| (a.id, a.title))
        .collect::<Vec<_>>();

    let create = move |event: FormEvent| {
        event.prevent_default();
        spawn(async move {
            let due = due_at();
            let due = if due.is_empty() {
                None
            } else if due.len() == 16 {
                Some(format!("{due}:00Z"))
            } else {
                Some(due)
            };
            let marks_value = max_marks().trim().parse().unwrap_or(100);
            match api::lms_assignment_create(course(), title(), instructions(), due, marks_value)
                .await
            {
                Ok(_) => {
                    message.set(Some("Assignment created".into()));
                    title.set(String::new());
                    instructions.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let submit = move |event: FormEvent| {
        event.prevent_default();
        spawn(async move {
            match api::lms_submit(submit_assignment(), content()).await {
                Ok(_) => {
                    message.set(Some("Work submitted".into()));
                    content.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let grade = move |_| {
        let Some(submission) = grading() else {
            return;
        };
        let value: i32 = marks().trim().parse().unwrap_or(-1);
        spawn(async move {
            match api::lms_grade(submission.id, value, feedback()).await {
                Ok(_) => {
                    message.set(Some("Submission graded".into()));
                    grading.set(None);
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Learning", title: t(locale, "LMS").to_string(), subtitle: Some("Assignments, submissions and grading.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "stack",
                ui::Card { title: t(locale, "New assignment").to_string(),
                    form { onsubmit: create,
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Course").to_string(), required: true,
                                ui::SelectInput { value: course(), options: course_options.clone(), onchange: move |value| course.set(value) }
                            }
                            ui::Field { label: t(locale, "Title").to_string(), required: true,
                                ui::TextInput { value: "{title}", oninput: move |v| title.set(v) }
                            }
                            ui::Field { label: t(locale, "Due date").to_string(),
                                input { class: "input", r#type: "datetime-local", value: "{due_at}", oninput: move |e: FormEvent| due_at.set(e.value()) }
                            }
                            ui::Field { label: t(locale, "Max marks").to_string(),
                                ui::TextInput { value: "{max_marks}", kind: "number", oninput: move |v| max_marks.set(v) }
                            }
                        }
                        ui::Field { label: t(locale, "Instructions").to_string(),
                            textarea { class: "textarea", rows: "3", value: "{instructions}", oninput: move |e: FormEvent| instructions.set(e.value()) }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Create")} }
                        }
                    }
                }
                ui::Card { title: t(locale, "Submit work").to_string(),
                    form { onsubmit: submit,
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Assignment").to_string(),
                                ui::SelectInput { value: submit_assignment(), options: assignment_options.clone(), onchange: move |value| submit_assignment.set(value) }
                            }
                        }
                        ui::Field { label: t(locale, "Answer").to_string(),
                            textarea { class: "textarea", rows: "3", value: "{content}", oninput: move |e: FormEvent| content.set(e.value()) }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Submit work")} }
                        }
                    }
                }
                ui::Card { title: t(locale, "Assignments").to_string(),
                    ui::Table {
                        headers: vec![
                            t(locale, "Title").to_string(),
                            t(locale, "Course").to_string(),
                            t(locale, "Due").to_string(),
                            t(locale, "Max").to_string(),
                            t(locale, "Submissions").to_string(),
                            String::new(),
                        ],
                        for assignment in assignments() {
                            tr { key: "{assignment.id}",
                                td { style: "font-weight:600", "{assignment.title}" }
                                td { "{assignment.course_title}" }
                                td { class: "xs muted", {assignment.due_at.clone().unwrap_or_default()} }
                                td { class: "num", "{assignment.max_marks}" }
                                td { class: "num", "{assignment.submissions}" }
                                td { class: "right",
                                    ui::Button { small: true,
                                        onclick: {
                                            let assignment = assignment.clone();
                                            move |_| selected.set(Some(assignment.clone()))
                                        },
                                        {t(locale, "Open")}
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(assignment) = selected() {
                    ui::Card { title: format!("{} · {}", t(locale, "Submissions"), assignment.title),
                        ui::Table {
                            headers: vec![
                                t(locale, "Student").to_string(),
                                t(locale, "Submitted").to_string(),
                                t(locale, "Marks").to_string(),
                                t(locale, "Feedback").to_string(),
                                String::new(),
                            ],
                            for submission in submissions() {
                                tr { key: "{submission.id}",
                                    td {
                                        div { style: "font-weight:600", "{submission.student_name}" }
                                        div { class: "xs muted", "{submission.admission_number}" }
                                    }
                                    td { class: "xs muted", "{submission.submitted_at}" }
                                    td { class: "num", {submission.marks.map(|m| m.to_string()).unwrap_or_default()} }
                                    td { class: "xs muted", {submission.feedback.clone().unwrap_or_default()} }
                                    td { class: "right",
                                        ui::Button { small: true,
                                            onclick: {
                                                let submission = submission.clone();
                                                move |_| {
                                                    marks.set(submission.marks.map(|m| m.to_string()).unwrap_or_default());
                                                    feedback.set(submission.feedback.clone().unwrap_or_default());
                                                    grading.set(Some(submission.clone()));
                                                }
                                            },
                                            {t(locale, "Grade")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(submission) = grading() {
                    ui::Card { title: format!("{} · {}", t(locale, "Grade"), submission.student_name),
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Marks").to_string(),
                                ui::TextInput { value: "{marks}", kind: "number", oninput: move |v| marks.set(v) }
                            }
                            ui::Field { label: t(locale, "Feedback").to_string(),
                                ui::TextInput { value: "{feedback}", oninput: move |v| feedback.set(v) }
                            }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, onclick: grade, {t(locale, "Save grade")} }
                        }
                    }
                }
                DiscussionsCard {
                    courses: courses().into_iter().map(|c| (c.id, c.label)).collect::<Vec<_>>(),
                }
                QuizzesCard {
                    courses: courses().into_iter().map(|c| (c.id, c.label)).collect::<Vec<_>>(),
                }
                MaterialsCard {
                    courses: courses().into_iter().map(|c| (c.id, c.label)).collect::<Vec<_>>(),
                }
            }
        }
    }
}

/// LMS discussion threads with replies.
#[component]
fn DiscussionsCard(courses: Vec<(String, String)>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::LmsDiscussionItem>::new);
    let mut selected = use_signal(|| None::<api::LmsDiscussionItem>);
    let mut replies = use_signal(Vec::<api::LmsReplyItem>::new);
    let mut course = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut reply = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::lms_discussions(None, Some(100)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    use_effect(move || {
        let Some(discussion) = selected() else {
            replies.set(Vec::new());
            return;
        };
        spawn(async move {
            match api::lms_replies(discussion.id).await {
                Ok(list) => replies.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let course_options = courses;

    let create = move |event: FormEvent| {
        event.prevent_default();
        spawn(async move {
            match api::lms_discussion_create(course(), title(), body()).await {
                Ok(_) => {
                    title.set(String::new());
                    body.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let post_reply = move |_| {
        let Some(discussion) = selected() else {
            return;
        };
        spawn(async move {
            match api::lms_reply_create(discussion.id, reply()).await {
                Ok(_) => {
                    reply.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Discussions").to_string(),
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            form { onsubmit: create,
                div { class: "form-row",
                    ui::Field { label: t(locale, "Course").to_string(), required: true,
                        ui::SelectInput { value: course(), options: course_options, onchange: move |value| course.set(value) }
                    }
                    ui::Field { label: t(locale, "Title").to_string(), required: true,
                        ui::TextInput { value: "{title}", oninput: move |v| title.set(v) }
                    }
                }
                ui::Field { label: t(locale, "Message").to_string(), required: true,
                    textarea { class: "textarea", rows: "2", value: "{body}", oninput: move |e: FormEvent| body.set(e.value()) }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Post discussion")} }
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Discussion")} }
                        th { {t(locale, "Course")} }
                        th { {t(locale, "Replies")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td {
                                    div { style: "font-weight:600", "{row.title}" }
                                    div { class: "xs muted", "{row.body}" }
                                }
                                td { "{row.course_title}" }
                                td { class: "num", "{row.replies}" }
                                td { class: "right",
                                    ui::Button { small: true,
                                        onclick: {
                                            let row = row.clone();
                                            move |_| selected.set(Some(row.clone()))
                                        },
                                        {t(locale, "Open")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(discussion) = selected() {
                div { style: "margin-top:16px",
                    div { style: "font-weight:650", "{discussion.title}" }
                    div { class: "small muted", "{discussion.body}" }
                }
                div { class: "stack", style: "margin-top:8px",
                    for item in replies() {
                        div { key: "{item.id}", class: "card", style: "padding:8px 12px",
                            div { class: "small", "{item.body}" }
                            div { class: "xs muted", "{item.author.clone().unwrap_or_default()} · {item.created_at}" }
                        }
                    }
                }
                div { class: "row", style: "margin-top:8px;gap:8px",
                    input { class: "input", placeholder: t(locale, "Write a reply…"), "aria-label": t(locale, "Write a reply…"), value: "{reply}", oninput: move |event: FormEvent| reply.set(event.value()) }
                    ui::Button { onclick: post_reply, {t(locale, "Reply")} }
                }
            }
        }
    }
}

/// LMS quizzes: a question builder for staff, attempts for students.
#[component]
fn QuizzesCard(courses: Vec<(String, String)>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut quizzes = use_signal(Vec::<api::LmsQuizItem>::new);
    let mut course = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut duration = use_signal(|| "30".to_string());
    let mut max_attempts = use_signal(|| "1".to_string());
    let mut prompt = use_signal(String::new);
    let mut option_a = use_signal(String::new);
    let mut option_b = use_signal(String::new);
    let mut option_c = use_signal(String::new);
    let mut option_d = use_signal(String::new);
    let mut correct = use_signal(|| "0".to_string());
    let mut marks = use_signal(|| "1".to_string());
    let mut pending = use_signal(Vec::<api::LmsQuizQuestionInput>::new);
    let mut attempt = use_signal(|| None::<api::LmsQuizAttemptView>);
    let mut answers = use_signal(std::collections::BTreeMap::<String, u32>::new);
    let mut score = use_signal(|| None::<i32>);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::lms_quizzes(None, Some(100)).await {
                Ok(rows) => quizzes.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let course_options = courses;
    let add_question = move |_| {
        let mut options = vec![option_a(), option_b()];
        for extra in [option_c(), option_d()] {
            if !extra.trim().is_empty() {
                options.push(extra);
            }
        }
        options.retain(|o| !o.trim().is_empty());
        let chosen: u32 = correct().trim().parse().unwrap_or(9);
        if prompt().trim().is_empty() || options.len() < 2 || chosen as usize >= options.len() {
            error.set(Some(
                "A question needs a prompt, at least two options and a valid answer".into(),
            ));
            return;
        }
        let marks_value: i32 = marks().trim().parse().unwrap_or(1).clamp(1, 100);
        pending.write().push(api::LmsQuizQuestionInput {
            prompt: prompt(),
            options,
            correct: chosen,
            marks: marks_value,
        });
        prompt.set(String::new());
        option_a.set(String::new());
        option_b.set(String::new());
        option_c.set(String::new());
        option_d.set(String::new());
        correct.set("0".into());
        error.set(None);
    };

    let create_quiz = move |_| {
        let questions = pending();
        if questions.is_empty() {
            error.set(Some("Add at least one question".into()));
            return;
        }
        let minutes: i32 = duration().trim().parse().unwrap_or(30);
        let attempts: i16 = max_attempts().trim().parse().unwrap_or(1);
        spawn(async move {
            match api::lms_quiz_create(course(), title(), questions, minutes, attempts).await {
                Ok(_) => {
                    message.set(Some("Quiz created".into()));
                    title.set(String::new());
                    pending.set(Vec::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let start = move |id: String| {
        spawn(async move {
            score.set(None);
            answers.set(std::collections::BTreeMap::new());
            match api::lms_quiz_start(id).await {
                Ok(view) => attempt.set(Some(view)),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let submit = move |_| {
        let Some(view) = attempt() else {
            return;
        };
        spawn(async move {
            match api::lms_quiz_submit(view.attempt_id, answers()).await {
                Ok(value) => {
                    score.set(Some(value));
                    attempt.set(None);
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Quizzes").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            if let Some(value) = score() {
                div { class: "badge badge-positive", style: "margin-bottom:8px", {format!("{}: {value}", t(locale, "Score"))} }
            }
            if let Some(view) = attempt() {
                div { class: "card", style: "padding:12px;margin-bottom:12px",
                    div { class: "row",
                        div { style: "font-weight:650", "{view.title}" }
                        span { class: "spacer" }
                        div { class: "xs muted", {format!("{} min", view.duration_minutes)} }
                    }
                    for (index, question) in view.questions.clone().into_iter().enumerate() {
                        div { style: "margin-top:12px",
                            div { style: "font-weight:600", {format!("{}. {}", index + 1, question.prompt)} }
                            for (option_index, option) in question.options.clone().into_iter().enumerate() {
                                label { class: "row", style: "gap:8px;margin-top:4px;align-items:center",
                                    input {
                                        r#type: "radio",
                                        name: "quiz-{index}",
                                        checked: answers().get(&index.to_string()) == Some(&(option_index as u32)),
                                        onchange: move |_| {
                                            answers.write().insert(index.to_string(), option_index as u32);
                                        },
                                    }
                                    span { class: "small", "{option}" }
                                }
                            }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { variant: ui::ButtonVariant::Primary, onclick: submit, {t(locale, "Submit quiz")} }
                    }
                }
            }
            div { class: "form-row",
                ui::Field { label: t(locale, "Course").to_string(), required: true,
                    ui::SelectInput { value: course(), options: course_options.clone(), onchange: move |value| course.set(value) }
                }
                ui::Field { label: t(locale, "Title").to_string(), required: true,
                    ui::TextInput { value: "{title}", oninput: move |v| title.set(v) }
                }
                ui::Field { label: t(locale, "Minutes").to_string(),
                    ui::TextInput { value: "{duration}", kind: "number", oninput: move |v| duration.set(v) }
                }
                ui::Field { label: t(locale, "Max attempts").to_string(),
                    ui::TextInput { value: "{max_attempts}", kind: "number", oninput: move |v| max_attempts.set(v) }
                }
            }
            div { class: "form-row", style: "margin-top:12px",
                ui::Field { label: t(locale, "Question").to_string(),
                    ui::TextInput { value: "{prompt}", oninput: move |v| prompt.set(v) }
                }
                ui::Field { label: t(locale, "Option A").to_string(),
                    ui::TextInput { value: "{option_a}", oninput: move |v| option_a.set(v) }
                }
                ui::Field { label: t(locale, "Option B").to_string(),
                    ui::TextInput { value: "{option_b}", oninput: move |v| option_b.set(v) }
                }
                ui::Field { label: t(locale, "Option C").to_string(),
                    ui::TextInput { value: "{option_c}", oninput: move |v| option_c.set(v) }
                }
                ui::Field { label: t(locale, "Option D").to_string(),
                    ui::TextInput { value: "{option_d}", oninput: move |v| option_d.set(v) }
                }
                ui::Field { label: t(locale, "Correct option").to_string(),
                    ui::SelectInput {
                        value: correct(),
                        options: vec![
                            ("0".into(), "A".into()),
                            ("1".into(), "B".into()),
                            ("2".into(), "C".into()),
                            ("3".into(), "D".into()),
                        ],
                        onchange: move |value| correct.set(value),
                    }
                }
                ui::Field { label: t(locale, "Marks").to_string(),
                    ui::TextInput { value: "{marks}", kind: "number", oninput: move |v| marks.set(v) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end;gap:8px",
                ui::Button { onclick: add_question, {t(locale, "Add question")} }
                ui::Button { variant: ui::ButtonVariant::Primary, onclick: create_quiz,
                    {format!("{} ({})", t(locale, "Create quiz"), pending().len())}
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Quiz")} }
                        th { {t(locale, "Course")} }
                        th { {t(locale, "Questions")} }
                        th { {t(locale, "Minutes")} }
                        th { {t(locale, "Attempts")} }
                        th { "" }
                    } }
                    tbody {
                        for quiz in quizzes() {
                            tr { key: "{quiz.id}",
                                td { style: "font-weight:600", "{quiz.title}" }
                                td { "{quiz.course_title}" }
                                td { class: "num", "{quiz.question_count}" }
                                td { class: "num", "{quiz.duration_minutes}" }
                                td { class: "num", "{quiz.attempts}" }
                                td { class: "right",
                                    ui::Button { small: true,
                                        onclick: {
                                            let id = quiz.id.clone();
                                            move |_| start(id.clone())
                                        },
                                        {t(locale, "Start")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Events with self-registration and an attendance roster.
#[component]
fn Events() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut events = use_signal(Vec::<api::ModuleRecord>::new);
    let mut mine = use_signal(Vec::<api::EventRegistrationItem>::new);
    let mut attendees = use_signal(Vec::<api::EventRegistrationItem>::new);
    let mut selected_event = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::module_overview("events".to_string(), Some(100)).await {
                Ok(overview) => {
                    if selected_event().is_empty()
                        && let Some(first) = overview.records.first()
                    {
                        selected_event.set(first.id.clone());
                    }
                    events.set(overview.records);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::event_my_registrations().await {
                Ok(rows) => mine.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    use_effect(move || {
        let event = selected_event();
        if event.is_empty() {
            attendees.set(Vec::new());
            return;
        }
        spawn(async move {
            match api::event_registrations(event).await {
                Ok(rows) => attendees.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let registered_for = |event_id: &str| {
        mine()
            .iter()
            .any(|r| r.event_id == event_id)
            .then(|| mine().into_iter().find(|r| r.event_id == event_id))
            .flatten()
    };

    let toggle = move |event_id: String, is_registered: bool| {
        spawn(async move {
            let result = if is_registered {
                api::event_unregister(event_id).await.map(|_| ())
            } else {
                api::event_register(event_id).await.map(|_| ())
            };
            match result {
                Ok(()) => {
                    message.set(Some("Registration updated".into()));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Events").to_string(), subtitle: Some("Registrations and attendance.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "stack",
                ui::Card { title: t(locale, "Events").to_string(),
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Event")} }
                                th { {t(locale, "When")} }
                                th { {t(locale, "Status")} }
                                th { "" }
                            } }
                            tbody {
                                for event in events() {
                                    tr { key: "{event.id}",
                                        td { style: "font-weight:600", "{event.title}" }
                                        td { class: "xs muted", "{event.subtitle}" }
                                        td { span { class: "badge", "{event.status}" } }
                                        td { class: "right",
                                            if let Some(registration) = registered_for(&event.id) {
                                                span { class: if registration.attended { "badge badge-positive" } else { "badge" }, style: "margin-right:8px",
                                                    if registration.attended { {t(locale, "Attended")} } else { {t(locale, "Registered")} }
                                                }
                                                ui::Button { small: true, disabled: registration.attended,
                                                    onclick: {
                                                        let id = event.id.clone();
                                                        move |_| toggle(id.clone(), true)
                                                    },
                                                    {t(locale, "Cancel")}
                                                }
                                            } else {
                                                ui::Button { small: true,
                                                    onclick: {
                                                        let id = event.id.clone();
                                                        move |_| toggle(id.clone(), false)
                                                    },
                                                    {t(locale, "Register")}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ui::Card { title: t(locale, "My registrations").to_string(),
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Event")} }
                                th { {t(locale, "When")} }
                                th { {t(locale, "Status")} }
                            } }
                            tbody {
                                for row in mine() {
                                    tr { key: "{row.id}",
                                        td { "{row.event_title}" }
                                        td { class: "xs muted", "{row.starts_at}" }
                                        td { span { class: if row.attended { "badge badge-positive" } else { "badge" },
                                            if row.attended { {t(locale, "Attended")} } else { {t(locale, "Registered")} }
                                        } }
                                    }
                                }
                            }
                        }
                    }
                }
                ui::Card { title: t(locale, "Attendees").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "Event").to_string(),
                            ui::SelectInput {
                                value: selected_event(),
                                options: events().into_iter().map(|e| (e.id, e.title)).collect::<Vec<_>>(),
                                onchange: move |value| selected_event.set(value),
                            }
                        }
                    }
                    div { class: "table-wrap", style: "margin-top:12px",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Attendee")} }
                                th { {t(locale, "Registered")} }
                                th { {t(locale, "Status")} }
                                th { "" }
                            } }
                            tbody {
                                for row in attendees() {
                                    tr { key: "{row.id}",
                                        td { "{row.user_name}" }
                                        td { class: "xs muted", "{row.registered_at}" }
                                        td { span { class: if row.attended { "badge badge-positive" } else { "badge" }, "{row.attended}" } }
                                        td { class: "right",
                                            ui::Button { small: true,
                                                onclick: {
                                                    let id = row.id.clone();
                                                    let attended = row.attended;
                                                    move |_| {
                                                        let id = id.clone();
                                                        spawn(async move {
                                                            match api::event_mark_attended(id, !attended).await {
                                                                Ok(_) => revision += 1,
                                                                Err(err) => error.set(Some(err.to_string())),
                                                            }
                                                        });
                                                    }
                                                },
                                                if row.attended { {t(locale, "Mark absent")} } else { {t(locale, "Mark attended")} }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Course materials: link and text resources per course.
#[component]
fn MaterialsCard(courses: Vec<(String, String)>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::LmsMaterialItem>::new);
    let mut course = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut kind = use_signal(|| "link".to_string());
    let mut url = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::lms_materials(None, Some(100)).await {
                Ok(list) => rows.set(list),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let create = move |event: FormEvent| {
        event.prevent_default();
        let is_link = kind() == "link";
        let url_value = is_link.then_some(url());
        let body_value = (!is_link).then_some(body());
        spawn(async move {
            match api::lms_material_create(course(), title(), kind(), url_value, body_value).await {
                Ok(_) => {
                    message.set(Some("Material added".into()));
                    title.set(String::new());
                    url.set(String::new());
                    body.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        ui::Card { title: t(locale, "Materials").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            form { onsubmit: create,
                div { class: "form-row",
                    ui::Field { label: t(locale, "Course").to_string(), required: true,
                        ui::SelectInput { value: course(), options: courses.clone(), onchange: move |value| course.set(value) }
                    }
                    ui::Field { label: t(locale, "Title").to_string(), required: true,
                        ui::TextInput { value: "{title}", oninput: move |v| title.set(v) }
                    }
                    ui::Field { label: t(locale, "Kind").to_string(),
                        ui::SelectInput {
                            value: kind(),
                            options: vec![
                                ("link".into(), t(locale, "Link").to_string()),
                                ("text".into(), t(locale, "Text").to_string()),
                            ],
                            onchange: move |value| kind.set(value),
                        }
                    }
                }
                if kind() == "link" {
                    ui::Field { label: "URL".to_string(),
                        ui::TextInput { value: "{url}", oninput: move |v| url.set(v) }
                    }
                } else {
                    ui::Field { label: t(locale, "Message").to_string(),
                        textarea { class: "textarea", rows: "2", value: "{body}", oninput: move |e: FormEvent| body.set(e.value()) }
                    }
                }
                div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                    ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Add material")} }
                }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Title")} }
                        th { {t(locale, "Course")} }
                        th { {t(locale, "Kind")} }
                        th { {t(locale, "Content")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { style: "font-weight:600", "{row.title}" }
                                td { "{row.course_title}" }
                                td { span { class: "badge", "{row.kind}" } }
                                td { class: "xs muted",
                                    if row.kind == "link" {
                                        a { href: "{row.url.clone().unwrap_or_default()}", target: "_blank", rel: "noopener", {row.url.clone().unwrap_or_default()} }
                                    } else {
                                        {row.body.clone().unwrap_or_default()}
                                    }
                                }
                                td { class: "right",
                                    ui::Button {
                                        small: true,
                                        onclick: {
                                            let id = row.id.clone();
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::lms_material_delete(id).await {
                                                        Ok(_) => revision += 1,
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        {t(locale, "Delete")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Inventory: stock levels, item creation and movements.
#[component]
fn Inventory() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut stock = use_signal(Vec::<api::InventoryStockItem>::new);
    let mut movements = use_signal(Vec::<api::InventoryMovementItem>::new);
    let mut low_only = use_signal(|| false);
    let mut item = use_signal(String::new);
    let mut kind = use_signal(|| "receipt".to_string());
    let mut quantity = use_signal(|| "1".to_string());
    let mut location = use_signal(|| "main".to_string());
    let mut reference = use_signal(String::new);
    let mut sku = use_signal(String::new);
    let mut name = use_signal(String::new);
    let mut unit = use_signal(|| "unit".to_string());
    let mut reorder = use_signal(|| "5".to_string());
    let mut unit_cost = use_signal(|| "0".to_string());
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        let low = low_only();
        spawn(async move {
            match api::inventory_stock(low, Some(200)).await {
                Ok(rows) => {
                    if item().is_empty()
                        && let Some(first) = rows.first()
                    {
                        item.set(first.item_id.clone());
                    }
                    stock.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(rows) = api::inventory_movements(None, Some(100)).await {
                movements.set(rows);
            }
        });
    });

    let item_options = stock()
        .into_iter()
        .map(|row| {
            (
                row.item_id,
                format!("{} · {} ({})", row.sku, row.name, row.quantity),
            )
        })
        .collect::<Vec<_>>();

    let record = move |event: FormEvent| {
        event.prevent_default();
        let value: i32 = quantity().trim().parse().unwrap_or(0);
        spawn(async move {
            match api::inventory_record_movement(
                item(),
                kind(),
                value,
                location(),
                (!reference().is_empty()).then_some(reference()),
            )
            .await
            {
                Ok(next) => {
                    message.set(Some(format!("Recorded; stock is now {next}")));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let create_item = move |_| {
        let reorder_value: i32 = reorder().trim().parse().unwrap_or(0);
        let cost: i64 = unit_cost().trim().parse().unwrap_or(0);
        spawn(async move {
            match api::inventory_item_create(sku(), name(), None, unit(), reorder_value, cost).await
            {
                Ok(_) => {
                    message.set(Some("Item created".into()));
                    sku.set(String::new());
                    name.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Campus", title: t(locale, "Inventory").to_string(), subtitle: Some("Stock levels and movements.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "stack",
                ui::Card { title: t(locale, "Stock").to_string(),
                    div { class: "row", style: "margin-bottom:8px",
                        label { class: "row", style: "gap:6px;align-items:center",
                            input { r#type: "checkbox", checked: low_only(), onchange: move |_| low_only.toggle() }
                            span { class: "small", {t(locale, "Low stock only")} }
                        }
                    }
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "SKU")} }
                                th { {t(locale, "Name")} }
                                th { {t(locale, "Location")} }
                                th { {t(locale, "Quantity")} }
                                th { {t(locale, "Reorder level")} }
                            } }
                            tbody {
                                for row in stock() {
                                    tr { key: "{row.item_id}-{row.location}",
                                        td { class: "mono small", "{row.sku}" }
                                        td { "{row.name}" }
                                        td { "{row.location}" }
                                        td { class: "num",
                                            span { class: if row.quantity <= i64::from(row.reorder_level) { "badge badge-warning" } else { "badge" }, "{row.quantity} {row.unit}" }
                                        }
                                        td { class: "num", "{row.reorder_level}" }
                                    }
                                }
                            }
                        }
                    }
                }
                ui::Card { title: t(locale, "Record movement").to_string(),
                    form { onsubmit: record,
                        div { class: "form-row",
                            ui::Field { label: t(locale, "Item").to_string(), required: true,
                                ui::SelectInput { value: item(), options: item_options.clone(), onchange: move |value| item.set(value) }
                            }
                            ui::Field { label: t(locale, "Kind").to_string(),
                                ui::SelectInput {
                                    value: kind(),
                                    options: vec![
                                        ("receipt".into(), t(locale, "Receipt").to_string()),
                                        ("issue".into(), t(locale, "Issue").to_string()),
                                        ("adjustment".into(), t(locale, "Adjustment").to_string()),
                                    ],
                                    onchange: move |value| kind.set(value),
                                }
                            }
                            ui::Field { label: t(locale, "Quantity").to_string(), required: true,
                                ui::TextInput { value: "{quantity}", kind: "number", oninput: move |v| quantity.set(v) }
                            }
                            ui::Field { label: t(locale, "Location").to_string(),
                                ui::TextInput { value: "{location}", oninput: move |v| location.set(v) }
                            }
                            ui::Field { label: t(locale, "Reference").to_string(),
                                ui::TextInput { value: "{reference}", oninput: move |v| reference.set(v) }
                            }
                        }
                        div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                            ui::Button { variant: ui::ButtonVariant::Primary, submit: true, {t(locale, "Record movement")} }
                        }
                    }
                }
                ui::Card { title: t(locale, "New item").to_string(),
                    div { class: "form-row",
                        ui::Field { label: t(locale, "SKU").to_string(), required: true,
                            ui::TextInput { value: "{sku}", oninput: move |v| sku.set(v) }
                        }
                        ui::Field { label: t(locale, "Name").to_string(), required: true,
                            ui::TextInput { value: "{name}", oninput: move |v| name.set(v) }
                        }
                        ui::Field { label: t(locale, "Unit").to_string(),
                            ui::TextInput { value: "{unit}", oninput: move |v| unit.set(v) }
                        }
                        ui::Field { label: t(locale, "Reorder level").to_string(),
                            ui::TextInput { value: "{reorder}", kind: "number", oninput: move |v| reorder.set(v) }
                        }
                        ui::Field { label: t(locale, "Unit cost (paise)").to_string(),
                            ui::TextInput { value: "{unit_cost}", kind: "number", oninput: move |v| unit_cost.set(v) }
                        }
                    }
                    div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                        ui::Button { onclick: create_item, {t(locale, "Create item")} }
                    }
                }
                ui::Card { title: t(locale, "Movements").to_string(),
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr {
                                th { {t(locale, "Item")} }
                                th { {t(locale, "Kind")} }
                                th { {t(locale, "Quantity")} }
                                th { {t(locale, "Reference")} }
                                th { {t(locale, "By")} }
                            } }
                            tbody {
                                for row in movements() {
                                    tr { key: "{row.id}",
                                        td {
                                            div { style: "font-weight:600", "{row.item_name}" }
                                            div { class: "xs muted", "{row.sku}" }
                                        }
                                        td { span { class: "badge", "{row.kind}" } }
                                        td { class: "num", "{row.quantity}" }
                                        td { class: "xs muted", {row.reference.clone().unwrap_or_default()} }
                                        td { class: "xs muted", {row.actor.clone().unwrap_or_default()} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Notification templates: maintain them and send one in-app.
#[component]
fn TemplatesCard() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut rows = use_signal(Vec::<api::NotificationTemplateItem>::new);
    let mut users = use_signal(Vec::<api::UserListItem>::new);
    let mut code = use_signal(String::new);
    let mut channel = use_signal(|| "in_app".to_string());
    let mut template_locale = use_signal(|| "en".to_string());
    let mut subject = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut send_template = use_signal(String::new);
    let mut recipient = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::notification_templates(Some(100)).await {
                Ok(list) => {
                    if send_template().is_empty()
                        && let Some(first) =
                            list.iter().find(|t| t.is_active && t.channel == "in_app")
                    {
                        send_template.set(first.id.clone());
                    }
                    rows.set(list);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(page) = api::users_list(None, Some(100), Some(0)).await {
                if recipient().is_empty()
                    && let Some(first) = page.items.first()
                {
                    recipient.set(first.id.clone());
                }
                users.set(page.items);
            }
        });
    });

    let user_options = users()
        .into_iter()
        .map(|u| (u.id, format!("{} · {}", u.display_name, u.email)))
        .collect::<Vec<_>>();
    let template_options = rows()
        .into_iter()
        .filter(|t| t.is_active && t.channel == "in_app")
        .map(|t| (t.id, format!("{} · {}", t.code, t.locale)))
        .collect::<Vec<_>>();

    let create = move |_| {
        spawn(async move {
            match api::notification_template_create(
                code(),
                channel(),
                template_locale(),
                subject(),
                body(),
            )
            .await
            {
                Ok(_) => {
                    message.set(Some("Template saved".into()));
                    code.set(String::new());
                    subject.set(String::new());
                    body.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    let send = move |_| {
        spawn(async move {
            match api::notification_send_template(
                send_template(),
                vec![recipient()],
                std::collections::BTreeMap::new(),
            )
            .await
            {
                Ok(count) => {
                    message.set(Some(format!("Sent to {count} recipient(s)")));
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    rsx! {
        div { style: "height:16px" }
        ui::Card { title: t(locale, "Templates").to_string(),
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "form-row",
                ui::Field { label: t(locale, "Code").to_string(), required: true,
                    ui::TextInput { value: "{code}", oninput: move |v| code.set(v) }
                }
                ui::Field { label: t(locale, "Channel").to_string(),
                    ui::SelectInput {
                        value: channel(),
                        options: vec![
                            ("in_app".into(), "In-app".into()),
                            ("email".into(), "Email".into()),
                            ("sms".into(), "SMS".into()),
                            ("whatsapp".into(), "WhatsApp".into()),
                            ("push".into(), "Push".into()),
                        ],
                        onchange: move |value| channel.set(value),
                    }
                }
                ui::Field { label: t(locale, "Language").to_string(),
                    ui::SelectInput {
                        value: template_locale(),
                        options: vec![
                            ("en".into(), "English".into()),
                            ("hi".into(), "हिन्दी".into()),
                            ("ta".into(), "தமிழ்".into()),
                            ("ar".into(), "العربية".into()),
                        ],
                        onchange: move |value| template_locale.set(value),
                    }
                }
                ui::Field { label: t(locale, "Subject").to_string(),
                    ui::TextInput { value: "{subject}", oninput: move |v| subject.set(v) }
                }
            }
            ui::Field { label: t(locale, "Message").to_string(), required: true,
                textarea { class: "textarea", rows: "2", value: "{body}", oninput: move |e: FormEvent| body.set(e.value()) }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { onclick: create, {t(locale, "Save template")} }
            }
            div { class: "form-row", style: "margin-top:16px",
                ui::Field { label: t(locale, "Template").to_string(),
                    ui::SelectInput { value: send_template(), options: template_options, onchange: move |value| send_template.set(value) }
                }
                ui::Field { label: t(locale, "Recipient").to_string(),
                    ui::SelectInput { value: recipient(), options: user_options, onchange: move |value| recipient.set(value) }
                }
            }
            div { class: "row", style: "margin-top:12px;justify-content:flex-end",
                ui::Button { variant: ui::ButtonVariant::Primary, onclick: send, {t(locale, "Send")} }
            }
            div { class: "table-wrap", style: "margin-top:12px",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "Code")} }
                        th { {t(locale, "Channel")} }
                        th { {t(locale, "Language")} }
                        th { {t(locale, "Subject")} }
                        th { {t(locale, "Status")} }
                        th { "" }
                    } }
                    tbody {
                        for row in rows() {
                            tr { key: "{row.id}",
                                td { class: "mono small", "{row.code}" }
                                td { span { class: "badge", "{row.channel}" } }
                                td { "{row.locale}" }
                                td { "{row.subject}" }
                                td { span { class: if row.is_active { "badge badge-positive" } else { "badge" }, if row.is_active { "active" } else { "inactive" } } }
                                td { class: "right",
                                    ui::Button {
                                        small: true,
                                        onclick: {
                                            let id = row.id.clone();
                                            let active = row.is_active;
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::notification_template_toggle(id, !active).await {
                                                        Ok(_) => revision += 1,
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        if row.is_active { {t(locale, "Disable")} } else { {t(locale, "Enable")} }
                                    }
                                    ui::Button {
                                        small: true,
                                        onclick: {
                                            let id = row.id.clone();
                                            move |_| {
                                                let id = id.clone();
                                                spawn(async move {
                                                    match api::notification_template_delete(id).await {
                                                        Ok(_) => revision += 1,
                                                        Err(err) => error.set(Some(err.to_string())),
                                                    }
                                                });
                                            }
                                        },
                                        {t(locale, "Delete")}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// OBE
// ---------------------------------------------------------------------------

fn obe_level(mappings: &[ObeMappingItem], co: &str, po: &str) -> i16 {
    mappings
        .iter()
        .find(|m| m.course_outcome_id == co && m.program_outcome_id == po)
        .map(|m| m.level)
        .unwrap_or(0)
}

#[component]
fn Obe() -> Element {
    let mut subjects = use_signal(Vec::<api::LookupOption>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut terms = use_signal(Vec::<api::LookupOption>::new);
    let mut subject = use_signal(String::new);
    let mut term = use_signal(String::new);
    let mut outcomes = use_signal(|| None::<ObeOutcomeSet>);
    let mut mappings = use_signal(Vec::<ObeMappingItem>::new);
    let mut attainment = use_signal(Vec::<ObeAttainmentItem>::new);
    let mut summary = use_signal(Vec::<ObePoAttainmentItem>::new);
    let mut scores = use_signal(std::collections::BTreeMap::<String, String>::new);
    let mut revision = use_signal(|| 0u64);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);

    use_effect(move || {
        spawn(async move {
            if let Ok(list) = api::master_subjects().await {
                if subject().is_empty()
                    && let Some(first) = list.first()
                {
                    subject.set(first.id.clone());
                }
                subjects.set(list);
            }
            if let Ok(list) = api::master_terms().await {
                if term().is_empty()
                    && let Some(first) = list.first()
                {
                    term.set(first.id.clone());
                }
                terms.set(list);
            }
        });
    });

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            let subj = subject();
            if subj.is_empty() {
                return;
            }
            let term_id = term();
            let term_arg = (!term_id.is_empty()).then_some(term_id.clone());
            match api::obe_outcomes(None, Some(subj.clone())).await {
                Ok(set) => outcomes.set(Some(set)),
                Err(err) => error.set(Some(err.to_string())),
            }
            if let Ok(rows) = api::obe_mappings(subj.clone()).await {
                mappings.set(rows);
            }
            match api::obe_attainment(subj.clone(), term_arg.clone()).await {
                Ok(rows) => {
                    let editable = rows
                        .iter()
                        .map(|a| (a.course_outcome_id.clone(), a.attainment_bp.to_string()))
                        .collect();
                    scores.set(editable);
                    attainment.set(rows);
                }
                Err(err) => error.set(Some(err.to_string())),
            }
            match api::obe_po_summary(subj, term_arg).await {
                Ok(rows) => summary.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let subject_options = subjects()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();
    let term_options = terms()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let matrix = match outcomes() {
        None => rsx! { ui::Skeleton { height: 180 } },
        Some(set) => rsx! {
            div { class: "table-wrap",
                table { class: "table",
                    thead { tr {
                        th { {t(locale, "CO")} }
                        for po in set.program_outcomes.clone() {
                            th { key: "{po.id}", title: "{po.statement}", "{po.code}" }
                        }
                    } }
                    tbody {
                        for co in set.course_outcomes.clone() {
                            tr { key: "{co.id}",
                                td {
                                    div { style: "font-weight:600", "{co.code}" }
                                    div { class: "xs muted", style: "max-width:280px", "{co.statement}" }
                                }
                                for po in set.program_outcomes.clone() {
                                    td {
                                        button {
                                            key: "{po.id}",
                                            r#type: "button",
                                            class: if obe_level(&mappings(), &co.id, &po.id) > 0 { "badge badge-accent" } else { "badge" },
                                            onclick: {
                                                let co_id = co.id.clone();
                                                let po_id = po.id.clone();
                                                move |_| {
                                                    let co_id = co_id.clone();
                                                    let po_id = po_id.clone();
                                                    let next = (obe_level(&mappings(), &co_id, &po_id) + 1) % 4;
                                                    spawn(async move {
                                                        match api::obe_set_mapping(co_id, po_id, next).await {
                                                            Ok(_) => revision += 1,
                                                            Err(err) => error.set(Some(err.to_string())),
                                                        }
                                                    });
                                                }
                                            },
                                            "{obe_level(&mappings(), &co.id, &po.id)}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Quality", title: t(locale, "Outcome-based education").to_string(), subtitle: Some("CO-PO mapping and attainment roll-up.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            ui::Card { title: t(locale, "Context").to_string(),
                div { class: "form-row",
                    ui::Field { label: t(locale, "Subject").to_string(),
                        ui::SelectInput { value: subject(), options: subject_options, onchange: move |value| subject.set(value) }
                    }
                    ui::Field { label: t(locale, "Term").to_string(),
                        ui::SelectInput { value: term(), options: term_options, onchange: move |value| term.set(value) }
                    }
                }
            }
            div { style: "height:16px" }
            ui::Card { title: t(locale, "CO → PO mapping (click to cycle level 0-3)").to_string(),
                {matrix}
            }
            div { style: "height:16px" }
            div { class: "bento",
                div { class: "card span-7",
                    div { class: "card-header", h3 { class: "card-title", "CO attainment" } }
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr { th { {t(locale, "CO")} } th { {t(locale, "Attainment %")} } th { "" } } }
                            tbody {
                                for co in outcomes().map(|s| s.course_outcomes).unwrap_or_default() {
                                    tr { key: "{co.id}",
                                        td { "{co.code}" }
                                        td {
                                            input {
                                                class: "input",
                                                style: "max-width:120px",
                                                value: scores().get(&co.id).cloned().unwrap_or_default(),
                                                oninput: {
                                                    let co_id = co.id.clone();
                                                    move |event: FormEvent| {
                                                        let mut map = scores();
                                                        map.insert(co_id.clone(), event.value());
                                                        scores.set(map);
                                                    }
                                                },
                                            }
                                        }
                                        td { class: "right",
                                            ui::Button { small: true,
                                                onclick: {
                                                    let co_id = co.id.clone();
                                                    move |_| {
                                                        let co_id = co_id.clone();
                                                        let raw = scores().get(&co_id).cloned().unwrap_or_default();
                                                        let term_id = term();
                                                        spawn(async move {
                                                            match raw.trim().parse::<f64>() {
                                                                Ok(percent) => {
                                                                    let bp = ((percent * 100.0).round() as i32).clamp(0, 10000);
                                                                    match api::obe_save_attainment(term_id, co_id, bp).await {
                                                                        Ok(_) => { message.set(Some("Attainment saved".into())); revision += 1; }
                                                                        Err(err) => error.set(Some(err.to_string())),
                                                                    }
                                                                }
                                                                Err(_) => error.set(Some("Enter a percentage".into())),
                                                            }
                                                        });
                                                    }
                                                },
                                                "Save"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "card span-5",
                    div { class: "card-header", h3 { class: "card-title", "PO attainment (weighted)" } }
                    div { class: "stack",
                        for po in summary() {
                            div { key: "{po.program_outcome_id}", class: "row",
                                span { style: "font-weight:600", "{po.program_outcome_code}" }
                                span { class: "spacer" }
                                div { style: "width:140px;height:8px;border:1px solid var(--rule);border-radius:999px;overflow:hidden", div { style: "height:100%;width:{po.attainment_bp / 100}%;background:var(--accent)" } }
                                span { class: "num small", "{po.attainment_bp / 100}%" }
                            }
                        }
                        if summary().is_empty() {
                            div { class: "muted small", "Map COs and record attainment to see PO attainment." }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Online exams
// ---------------------------------------------------------------------------

#[component]
fn OnlineExams() -> Element {
    let mut tab = use_signal(|| "exams".to_string());
    let mut exams = use_signal(Vec::<OnlineExamItem>::new);
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let mut questions = use_signal(Vec::<QuestionBankItem>::new);
    let mut students = use_signal(Vec::<api::LookupOption>::new);
    let mut student = use_signal(String::new);
    let mut attempt = use_signal(|| None::<AttemptView>);
    let mut answers = use_signal(std::collections::BTreeMap::<String, Vec<u32>>::new);
    let mut score = use_signal(|| None::<i32>);
    // Only mutated by the browser visibility listener (wasm).
    #[allow(unused_mut)]
    let mut tab_switches = use_signal(|| 0i32);
    let mut error = use_signal(|| None::<String>);
    let mut revision = use_signal(|| 0u64);
    let mut q_text = use_signal(String::new);
    let mut q_options = use_signal(|| "Option A, Option B, Option C, Option D".to_string());
    let mut q_correct = use_signal(|| "0".to_string());
    let mut q_marks = use_signal(|| "2".to_string());
    let mut q_kind = use_signal(|| "mcq".to_string());

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            if let Ok(rows) = api::online_exams().await {
                exams.set(rows);
            }
            if let Ok(rows) = api::question_bank(None).await {
                questions.set(rows);
            }
            if let Ok(list) = api::student_lookup(None).await {
                if student().is_empty()
                    && let Some(first) = list.first()
                {
                    student.set(first.id.clone());
                }
                students.set(list);
            }
        });
    });

    let student_options = students()
        .into_iter()
        .map(|s| (s.id, s.label))
        .collect::<Vec<_>>();

    let attempt_panel = if let Some(current) = attempt() {
        let current_id = current.id.clone();
        rsx! {
            ui::Card { title: "Attempt · {current.student_name}",
                if let Some(value) = score() {
                    div { class: "badge badge-positive", style: "margin-bottom:8px", "Submitted · score {value}" }
                }
                for question in current.questions.clone() {
                    div { key: "{question.id}", class: "form-section",
                        div { style: "font-weight:650", "{question.question}" }
                        div { class: "xs muted", "{question.marks} marks · {question.kind}" }
                        div { class: "row", style: "margin-top:8px;gap:6px",
                            for (index, option) in question.options.iter().enumerate() {
                                button {
                                    key: "{index}",
                                    r#type: "button",
                                    class: if answers().get(&question.id).map(|v| v.contains(&(index as u32))).unwrap_or(false) { "badge badge-accent" } else { "badge" },
                                    onclick: {
                                        let qid = question.id.clone();
                                        let multi = question.kind != "mcq";
                                        let attempt_id = current_id.clone();
                                        move |_| {
                                            let mut map = answers();
                                            let entry = map.entry(qid.clone()).or_default();
                                            let idx = index as u32;
                                            if multi {
                                                if entry.contains(&idx) { entry.retain(|v| *v != idx); } else { entry.push(idx); }
                                            } else {
                                                *entry = vec![idx];
                                            }
                                            answers.set(map.clone());
                                            let attempt_id = attempt_id.clone();
                                            let switches = tab_switches();
                                            spawn(async move {
                                                let _ = api::online_exam_save(attempt_id, map, switches).await;
                                            });
                                        }
                                    },
                                    "{option}"
                                }
                            }
                        }
                    }
                }
                div { class: "row", style: "justify-content:flex-end;margin-top:12px",
                    ui::Button {
                        variant: ui::ButtonVariant::Primary,
                        onclick: {
                            let attempt_id = current_id.clone();
                            move |_| {
                                let attempt_id = attempt_id.clone();
                                let submitted = answers();
                                spawn(async move {
                                    match api::online_exam_submit(attempt_id, submitted).await {
                                        Ok(view) => score.set(view.score),
                                        Err(err) => error.set(Some(err.to_string())),
                                    }
                                });
                            }
                        },
                        {t(locale, "Submit exam")}
                    }
                }
            }
        }
    } else {
        rsx! {
            ui::EmptyState { title: t(locale, "No active attempt").to_string(), body: Some(t(locale, "Pick an exam below to start.").to_string()) }
        }
    };

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Learning", title: t(locale, "Online exams").to_string(), subtitle: Some("Timed attempts with autosave and server-side grading.".into()) }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "row", style: "margin-bottom:8px",
                span { class: "small muted", "Attempt as" }
                div { style: "min-width:280px",
                    ui::SelectInput { value: student(), options: student_options, onchange: move |value| student.set(value) }
                }
            }
            ui::Tabs {
                items: vec![("exams".into(), "Exams".into()), ("bank".into(), "Question bank".into())],
                active: tab(),
                onselect: move |value| tab.set(value),
            }
            if tab() == "exams" {
                div { class: "stack", style: "margin-top:12px",
                    for exam in exams() {
                        div { key: "{exam.id}", class: "card",
                            div { class: "row",
                                div {
                                    div { style: "font-weight:650", "{exam.title}" }
                                    div { class: "xs muted", "{exam.duration_minutes} minutes · {exam.questions.len()} questions · {exam.attempts} attempts" }
                                }
                                span { class: "spacer" }
                                ui::Button {
                                    variant: ui::ButtonVariant::Primary,
                                    onclick: {
                                        let exam_id = exam.id.clone();
                                        move |_| {
                                            let exam_id = exam_id.clone();
                                            let student_id = student();
                                            spawn(async move {
                                                match api::online_exam_start(exam_id, student_id).await {
                                                    Ok(view) => { answers.set(view.answers.clone()); attempt.set(Some(view)); score.set(None); }
                                                    Err(err) => error.set(Some(err.to_string())),
                                                }
                                            });
                                        }
                                    },
                                    "Start / resume"
                                }
                            }
                        }
                    }
                    {attempt_panel}
                }
            } else {
                div { class: "bento", style: "margin-top:12px",
                    div { class: "card span-5",
                        div { class: "card-header", h3 { class: "card-title", "Add question" } }
                        div { class: "stack",
                            ui::Field { label: t(locale, "Question").to_string(), required: true,
                                ui::TextArea { value: "{q_text}", oninput: move |v| q_text.set(v) }
                            }
                            ui::Field { label: t(locale, "Options (comma separated)").to_string(), required: true,
                                ui::TextInput { value: "{q_options}", oninput: move |v| q_options.set(v) }
                            }
                            ui::Field { label: t(locale, "Correct option indexes").to_string(), hint: Some("e.g. 0 or 0,2".into()),
                                ui::TextInput { value: "{q_correct}", oninput: move |v| q_correct.set(v) }
                            }
                            div { class: "form-row",
                                ui::Field { label: t(locale, "Kind").to_string(),
                                    ui::SelectInput { value: q_kind(), options: vec![("mcq".into(), t(locale, "Single choice").to_string()), ("multi".into(), t(locale, "Multiple choice").to_string())], onchange: move |v| q_kind.set(v) }
                                }
                                ui::Field { label: t(locale, "Marks").to_string(),
                                    ui::TextInput { value: "{q_marks}", kind: "number", oninput: move |v| q_marks.set(v) }
                                }
                            }
                            ui::Button {
                                variant: ui::ButtonVariant::Primary,
                                onclick: move |_| {
                                    let options: Vec<String> = q_options().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                                    let correct: Vec<u32> = q_correct().split(',').filter_map(|s| s.trim().parse().ok()).collect();
                                    let input = api::QuestionInput {
                                        subject_id: None,
                                        question: q_text(),
                                        kind: q_kind(),
                                        options,
                                        correct,
                                        marks: q_marks().parse().unwrap_or(1),
                                        difficulty: "medium".into(),
                                        tags: Vec::new(),
                                    };
                                    spawn(async move {
                                        match api::question_create(input).await {
                                            Ok(_) => { q_text.set(String::new()); revision += 1; }
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                "Save question"
                            }
                        }
                    }
                    div { class: "span-7",
                        ui::Table {
                            headers: vec![
                        t(locale, "Question").to_string(),
                        t(locale, "Kind").to_string(),
                        t(locale, "Marks").to_string(),
                        t(locale, "Answer").to_string(),
                    ],
                            for question in questions() {
                                tr { key: "{question.id}",
                                    td { "{question.question}" }
                                    td { span { class: "badge", "{question.kind}" } }
                                    td { class: "num", "{question.marks}" }
                                    td { class: "mono xs", "{question.answer}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[component]
fn Settings() -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    let session = use_session();
    let current_user = match session() {
        SessionState::SignedIn(user) => Some(user),
        _ => None,
    };
    let mut totp_setup_data = use_signal(|| None::<(String, String)>);
    let mut totp_code = use_signal(String::new);
    let mut totp_password = use_signal(String::new);
    let mut totp_active = use_signal(|| {
        current_user
            .as_ref()
            .map(|u| u.totp_enabled)
            .unwrap_or(false)
    });
    let mut totp_message = use_signal(|| None::<String>);
    let mut sessions = use_signal(Vec::<SessionListEntry>::new);
    let mut error = use_signal(|| None::<String>);
    let mut message = use_signal(|| None::<String>);
    let mut old_password = use_signal(String::new);
    let mut new_password = use_signal(String::new);
    let mut revision = use_signal(|| 0u64);

    use_effect(move || {
        let _ = revision();
        spawn(async move {
            match api::my_sessions().await {
                Ok(rows) => sessions.set(rows),
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    });

    let change = move |_| {
        spawn(async move {
            match api::change_password(old_password(), new_password()).await {
                Ok(()) => {
                    message.set(Some(
                        "Password changed. Other sessions were signed out.".into(),
                    ));
                    old_password.set(String::new());
                    new_password.set(String::new());
                    revision += 1;
                }
                Err(err) => error.set(Some(err.to_string())),
            }
        });
    };

    #[cfg(target_arch = "wasm32")]
    let push_card = rsx! {
        div { class: "card span-6",
            div { class: "card-header", h3 { class: "card-title", {t(locale, "Push notifications")} } }
            div { class: "small muted", style: "margin-bottom:8px", {t(locale, "Fee, attendance and result alerts on this device.")} }
            ui::Button {
                onclick: move |_| {
                    spawn(async move {
                        const PUSH_JS: &str = r#"
(async () => {
  const key = "__KEY__";
  if (!("serviceWorker" in navigator) || !("PushManager" in window)) {
    dioxus.send("unsupported");
    return;
  }
  const padding = "=".repeat((4 - (key.length % 4)) % 4);
  const base64 = (key + padding).replace(/-/g, "+").replace(/_/g, "/");
  const raw = atob(base64);
  const bytes = Uint8Array.from([...raw].map((c) => c.charCodeAt(0)));
  const registration = await navigator.serviceWorker.ready;
  const subscription = await registration.pushManager.subscribe({
    userVisibleOnly: true,
    applicationServerKey: bytes,
  });
  dioxus.send(JSON.stringify(subscription.toJSON()));
})().catch((error) => dioxus.send("error:" + error));
"#;
                        match api::push_public_key().await {
                            Ok(Some(key)) => {
                                let script = PUSH_JS.replace("__KEY__", &key);
                                let mut eval = dioxus::document::eval(&script);
                                match eval.recv::<String>().await {
                                    Ok(value) if value.starts_with('{') => {
                                        match api::push_register_token(value, "web".into()).await {
                                            Ok(_) => message.set(Some("Push notifications enabled on this device".into())),
                                            Err(err) => error.set(Some(err.to_string())),
                                        }
                                    }
                                    Ok(value) => error.set(Some(format!("Push subscription unavailable: {value}"))),
                                    Err(err) => error.set(Some(err.to_string())),
                                }
                            }
                            Ok(None) => error.set(Some("Push is not configured on the server".into())),
                            Err(err) => error.set(Some(err.to_string())),
                        }
                    });
                },
                {t(locale, "Enable push notifications")}
            }
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let push_card = rsx! {};

    rsx! {
        div { class: "page",
            ui::PageHeader { eyebrow: "Account", title: t(locale, "Settings").to_string(), subtitle: Some("Appearance, security and active sessions.".into()) }
            if let Some(message) = message() { div { class: "badge badge-positive", style: "margin-bottom:8px", "{message}" } }
            if let Some(message) = error() { div { class: "badge badge-danger", style: "margin-bottom:8px", "{message}" } }
            div { class: "bento",
                div { class: "card span-6",
                    div { class: "card-header", h3 { class: "card-title", "Appearance" } }
                    div { class: "form-row",
                        ui::Field { label: "Theme",
                            ui::SelectInput {
                                value: (if prefs.theme() { "dark" } else { "light" }).to_string(),
                                options: vec![("light".into(), t(locale, "Light · Paper").to_string()), ("dark".into(), t(locale, "Dark · Graphite").to_string())],
                                onchange: move |value| {
                                    let mut theme = prefs.theme;
                                    theme.set(value == "dark");
                                },
                            }
                        }
                        ui::Field { label: "Density",
                            ui::SelectInput {
                                value: (if prefs.dense() { "compact" } else { "comfortable" }).to_string(),
                                options: vec![("comfortable".into(), t(locale, "Comfortable").to_string()), ("compact".into(), t(locale, "Compact").to_string())],
                                onchange: move |value| {
                                    let mut dense = prefs.dense;
                                    dense.set(value == "compact");
                                },
                            }
                        }
                        ui::Field { label: "Lite mode",
                            ui::SelectInput {
                                value: (if prefs.lite() { "on" } else { "off" }).to_string(),
                                options: vec![
                                    ("off".into(), t(locale, "Off").to_string()),
                                    ("on".into(), t(locale, "On · reduced motion and smaller pages").to_string()),
                                ],
                                onchange: move |value| {
                                    let mut lite = prefs.lite;
                                    lite.set(value == "on");
                                },
                            }
                        }
                        ui::Field { label: "Language",
                            ui::SelectInput {
                                value: (prefs.locale)().code().to_string(),
                                options: Locale::ALL.iter().map(|l| (l.code().to_string(), l.label().to_string())).collect(),
                                onchange: move |value: String| {
                                    let mut locale = prefs.locale;
                                    locale.set(Locale::from_code(&value));
                                },
                            }
                        }
                    }
                }
                div { class: "card span-6",
                    div { class: "card-header", h3 { class: "card-title", "Change password" } }
                    div { class: "stack",
                        ui::Field { label: "Current password",
                            ui::TextInput { value: "{old_password}", kind: "password", oninput: move |v| old_password.set(v) }
                        }
                        ui::Field { label: "New password", hint: Some("At least 10 characters".into()),
                            ui::TextInput { value: "{new_password}", kind: "password", oninput: move |v| new_password.set(v) }
                        }
                        div { ui::Button { variant: ui::ButtonVariant::Primary, onclick: change, "Update password" } }
                    }
                }
                div { class: "card span-6",
                    div { class: "card-header", h3 { class: "card-title", {t(locale, "Two-factor authentication")} } }
                    if totp_active() {
                        div { class: "stack",
                            ui::Badge { tone: "badge-positive", {t(locale, "Enabled")} }
                            ui::Field { label: t(locale, "Password to disable").to_string(),
                                ui::TextInput { value: "{totp_password}", kind: "password", oninput: move |v| totp_password.set(v) }
                            }
                            ui::Button {
                                onclick: move |_| {
                                    spawn(async move {
                                        match api::totp_disable(totp_password()).await {
                                            Ok(()) => { totp_active.set(false); totp_message.set(Some("Two-factor authentication disabled".into())); }
                                            Err(err) => totp_message.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Disable 2FA")}
                            }
                        }
                    } else if let Some((secret, uri)) = totp_setup_data() {
                        div { class: "stack",
                            div { class: "small", "Add this account to your authenticator app, then enter the 6-digit code." }
                            code { class: "mono small", style: "word-break:break-all;background:var(--paper-sunken);padding:8px;border-radius:4px", "{secret}" }
                            div { class: "xs muted", style: "word-break:break-all", "{uri}" }
                            ui::Field { label: t(locale, "6-digit code").to_string(),
                                ui::TextInput { value: "{totp_code}", oninput: move |v| totp_code.set(v) }
                            }
                            ui::Button {
                                variant: ui::ButtonVariant::Primary,
                                onclick: move |_| {
                                    spawn(async move {
                                        match api::totp_enable(totp_code()).await {
                                            Ok(_) => { totp_active.set(true); totp_setup_data.set(None); totp_message.set(Some("Two-factor authentication enabled".into())); }
                                            Err(err) => totp_message.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Enable 2FA")}
                            }
                        }
                    } else {
                        div { class: "stack",
                            div { class: "small muted", "Protect your account with an authenticator app." }
                            ui::Button {
                                onclick: move |_| {
                                    spawn(async move {
                                        match api::totp_setup().await {
                                            Ok(data) => totp_setup_data.set(Some(data)),
                                            Err(err) => totp_message.set(Some(err.to_string())),
                                        }
                                    });
                                },
                                {t(locale, "Set up 2FA")}
                            }
                        }
                    }
                    if let Some(message) = totp_message() {
                        div { class: "xs", style: "margin-top:8px", "{message}" }
                    }
                }
                {push_card}
                div { class: "card span-12",
                    div { class: "card-header", h3 { class: "card-title", "Active sessions" } }
                    div { class: "table-wrap",
                        table { class: "table",
                            thead { tr { th { {t(locale, "Session")} } th { {t(locale, "Kind")} } th { {t(locale, "Expires")} } th { "" } } }
                            tbody {
                                for session in sessions() {
                                    tr { key: "{session.id}",
                                        td { class: "mono small", "{session.id}" }
                                        td { span { class: "badge", "{session.kind}" } }
                                        td { class: "xs muted", "{session.expires_at}" }
                                        td { class: "right",
                                            ui::Button { small: true, onclick: {
                                                let id = session.id.clone();
                                                move |_| {
                                                    let id = id.clone();
                                                    spawn(async move {
                                                        let _ = api::revoke_session(id).await;
                                                        revision += 1;
                                                    });
                                                }
                                            }, {t(locale, "Revoke")} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Not found
// ---------------------------------------------------------------------------

#[component]
fn NotFound(segments: Vec<String>) -> Element {
    let prefs = use_prefs();
    let locale = (prefs.locale)();
    rsx! {
        div { class: "page",
            ui::EmptyState {
                title: t(locale, "Page not found").to_string(),
                body: Some(format!("/{} does not exist.", segments.join("/"))),
                action: Some(rsx! { Link { to: Route::Dashboard {}, class: "btn btn-primary", {t(locale, "Go to dashboard")} } }),
            }
        }
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;

    #[component]
    fn Harness(children: Element, locale: Locale) -> Element {
        let session = use_signal(SessionState::default);
        let theme = use_signal(|| false);
        let dense = use_signal(|| false);
        let lite = use_signal(|| false);
        let locale_signal = use_signal(|| locale);
        use_context_provider(|| SessionCtx(session));
        use_context_provider(|| Prefs {
            theme,
            dense,
            lite,
            locale: locale_signal,
        });
        rsx! { {children} }
    }

    fn render_login(locale: Locale) -> String {
        dioxus_ssr::render_element(rsx! {
            Harness { locale,
                LoginScreen {}
            }
        })
    }

    #[test]
    fn login_is_labelled_and_localized() {
        let hindi = render_login(Locale::Hi);
        assert!(hindi.contains("साइन इन"), "{hindi}");
        assert!(hindi.contains("ईमेल"), "{hindi}");
        assert!(hindi.contains("पासवर्ड"), "{hindi}");
        assert!(hindi.contains("<label"), "inputs must be labelled: {hindi}");
        assert!(hindi.contains("type=\"password\""), "{hindi}");

        let arabic = render_login(Locale::Ar);
        assert!(arabic.contains("كلمة المرور"), "{arabic}");

        let english = render_login(Locale::En);
        assert!(english.contains("Sign in"), "{english}");
        assert!(english.contains("Email"), "{english}");
    }

    #[test]
    fn attendance_and_marks_helpers() {
        let mut marks = std::collections::BTreeMap::new();
        assert_eq!(default_mark(&marks, "s1"), "present");
        marks.insert("s1".to_string(), "late".to_string());
        assert_eq!(default_mark(&marks, "s1"), "late");

        assert_eq!(parse_time("09:30"), 570);
        assert_eq!(parse_time("bad"), 0);
        assert_eq!(format_time(570), "09:30");
        assert_eq!(weekday_name(1), "Monday");
        assert_eq!(weekday_name(7), "Sunday");
    }
}
