# CampusRS

A fast, modern, cross-platform education ERP written in Rust: multi-tenant
campus management for schools, colleges and universities with a calm
"Ink & Paper" interface.

## Stack

| Layer | Technology |
| --- | --- |
| UI | Dioxus 0.7.10 (web SSR + hydration; desktop and mobile from the same screens) |
| Backend | Axum via Dioxus fullstack server functions |
| Database | PostgreSQL 16 through SQLx, with row-level security |
| Offline cache | SQLite (native) with an outbox and conflict rules in the domain |
| Auth | Argon2id passwords, httpOnly cookie sessions (web), bearer sessions (native), TOTP 2FA |
| Documents | PDF receipts/certificates and XLSX/CSV import-export (server modules) |

## Repository layout

```
crates/domain   pure business logic and shared types (no I/O)
crates/db       migrations, SQLx repositories, demo seed
crates/api      server functions, auth, RBAC, payments, documents
crates/ui       Ink & Paper design system (tokens + Dioxus components)
crates/app      routes and screens shared by every target
apps/web        SSR web server + wasm client
apps/desktop    desktop launcher (Dioxus desktop)
apps/mobile     mobile launcher (Dioxus mobile)
migrations/     PostgreSQL schema (117 tables, 8 migrations)
seed/           demo dataset (one institution)
docs/           architecture, decisions, API, runbook, performance, user guide
```

Dependency direction: `domain <- db <- api <- app <- apps/*`, and
`domain <- ui <- app`. The domain crate never performs I/O.

## Quick start

Prerequisites: Rust 1.90+ (edition 2024), Docker, and a `dx` CLI for WebAssembly.

```bash
# 1. Start PostgreSQL
docker compose up -d postgres

# 2. Configure
cp .env.example .env
export DATABASE_URL=postgres://campus:campus@127.0.0.1:5433/campus

# 3. Migrate and seed the demo institution
sqlx migrate run --source migrations
cargo run -p campus-db --example seed_demo

# 4. Run the web server (SSR) on http://127.0.0.1:8080
cargo run -p campus-web --features server

# For the interactive wasm client, install dx and run:
dx serve --package campus-web
```

`/health` returns `ok` when the server and database are healthy;
`/metrics` exposes a Prometheus text endpoint.

## Demo accounts

The demo seed creates one institution (Nalanda Institute of Technology) with a
user for every persona. The password for all of them is `Campus@123`:

`admin`, `registrar`, `accountant`, `exam`, `hod`, `faculty`, `librarian`,
`warden`, `transport`, `hr`, `student`, `parent`, `applicant`
`@demo.campusrs.test`

## Platform builds

| Target | Command |
| --- | --- |
| Web (SSR + wasm) | `dx serve --package campus-web` |
| Web server only | `cargo run -p campus-web --features server` |
| Desktop | `dx build --package campus-desktop --features desktop --platform desktop` |
| Android | `dx build --package campus-mobile --platform android` |
| iOS | `dx build --package campus-mobile --platform ios` |

Desktop and mobile launchers require the platform SDKs (WebKitGTK, Android
NDK, Xcode) and are not buildable in a headless Linux CI container.

## Checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p campus-web --features server
cargo check -p campus-web --features web --target wasm32-unknown-unknown
```

## Status

The application builds and runs end to end: every module has real screens
backed by server functions and Postgres, with RLS, RBAC, audit logging,
offline sync, payments, payroll, document generation and i18n
(en/hi/ta/ar). What cannot be verified in this Linux container is native
desktop/mobile builds, live browser push delivery and browser-driven UI
automation; see [docs/FINAL_REPORT.md](docs/FINAL_REPORT.md) for the
checklist and [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for role-by-role
usage.

# mastersoft_erp_opensource
