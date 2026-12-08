# Architecture

## 1. Shape of the system

CampusRS is a Rust workspace with a strict dependency direction:

```
crates/domain   pure types + business rules (no I/O, no async, no clock)
crates/db       PostgreSQL schema access through SQLx repositories
crates/api      server functions + server services (auth, RBAC, integrations)
crates/ui       design system: CSS tokens and Dioxus components
crates/app      routes and screens, shared by web/desktop/mobile
apps/web        Axum server (SSR) + wasm client
apps/desktop    Dioxus desktop launcher
apps/mobile     Dioxus mobile launcher
```

`domain` is the only crate that owns business invariants. `db` and `api` depend
on it; `ui` and `app` never depend on server crates directly, so the same
screens compile to WebAssembly.

## 2. Request lifecycle

1. A screen calls a typed server function, e.g. `api::students_list(query)`.
2. Dioxus dispatches the call to an Axum route registered by the
   `#[server]` macro. On the client the same signature is a fetch stub.
3. The server body calls `crate::server::auth::require(permission)`, which:
   - resolves the session token from the `campus_session` httpOnly cookie or
     an `Authorization: Bearer` header;
   - looks up the SHA-256 token hash in `sessions` (excluding revoked/expired);
   - checks origin for cookie-authenticated calls (CSRF defence in depth);
   - loads the user's permission set from their custom roles.
4. The handler opens a **tenant transaction**:
   `SET LOCAL app.tenant_id = '<uuid>'`.
5. A repository function runs with the tenant id bound explicitly in SQL.
   Postgres row-level security re-checks `institution_id = current_tenant()`.
6. Mutations write an `audit_log` row with actor, before/after JSON, IP and
   user agent.
7. The result is serialized back as a typed DTO. Failures become
   `ServerFnError::ServerError` with a stable code and HTTP status; internal
   messages are redacted.

## 3. Multi-tenancy

- Every tenant-owned row carries `institution_id`.
- 109 tables have `ENABLE` + `FORCE ROW LEVEL SECURITY` and a
  `tenant_isolation` policy keyed on `current_setting('app.tenant_id')`.
- Auth tables (`users`, `sessions`, `login_attempts`, password resets) are
  deliberately excluded: they are queried by identity/token before a tenant is
  known, and the application filters by user explicitly.
- The production app role is non-owner so RLS applies; the owner/migration
  role is separate (see RUNBOOK).
- Cross-tenant access is tested by running a query as a non-owner role with a
  different `app.tenant_id` (see `docs/RUNBOOK.md`).

## 4. Authentication and authorization

- Argon2id password hashes (default parameters from the `argon2` crate).
- 32-byte random session tokens; only SHA-256 hashes are stored. Cookie
  sessions for web, bearer tokens for native/API clients.
- Login attempts are persisted and rate limited per email/IP within a window;
  accounts lock after repeated failures.
- TOTP 2FA (RFC 6238) with encrypted secrets (AES-256-GCM, key from
  `CAMPUS_ENCRYPTION_KEY`).
- Permissions are `module:action` strings resolved from roles on every request.
  Built-in role templates live in `domain::rbac`; institutions may create
  custom roles in `roles`/`role_permissions`.
- Impersonation creates a session with `impersonated_by` set, and is audited.

## 5. Data model

The migrations create the schema (118 application tables in the dev
database) grouped as:

| Group | Tables |
| --- | --- |
| Institution & academic | institutions, campuses, years, terms, departments, programs, batches, sections, subjects, holidays |
| Identity & access | users, roles, role_permissions, user_roles, sessions, login_attempts, password resets, audit_log |
| Students & admissions | students, guardians, documents, status history, certificates, admission cycles, applicants, applicant documents, offers |
| Finance | fee structures, concessions, invoices, payments, refunds, account heads, vouchers, voucher lines, cash closings |
| Teaching | rooms, timetable, attendance sessions/records/leaves, grading scales, exam schemes/events/registrations, marks, results, revaluation |
| Platform | notification templates/deliveries/inbox, announcements, jobs, saved reports, report runs, attachments, idempotency, sync outbox/conflicts |
| M2 operations | staff, leave, payroll, library, hostel, transport, LMS, placement, alumni, inventory, events, helpdesk |
| M3 quality | OBE outcomes/mappings/attainment, question bank, online exams/attempts, accreditation, push tokens |
| Question papers | qp_settings, qp_needed_subjects, qp_needed_experts, question_papers, qp_scrutiny |
| Privacy | consent_records |

Money is `BIGINT` minor units (paise). Marks use `numeric(7,2)`. Audit and
configuration payloads use `jsonb`.

## 6. Offline-first design

`domain::sync` defines the merge policy: per-field last-writer-wins using
monotonic versions for ordinary fields, and mandatory manual resolution for
sensitive fields (marks, fees, payments, payroll). `sync_outbox` and
`sync_conflicts` mirror the native SQLite outbox on the server. The native
SQLite cache/outbox itself is not yet wired into the apps (see FINAL_REPORT).

## 7. Frontend

- Dioxus 0.7.10, pinned. Web uses SSR + hydration; desktop and mobile use the
  same screens via their launchers.
- "Ink & Paper" design system: warm paper, ink text, one vermilion accent,
  hairline rules. Light/dark themes, comfortable/compact density, lite mode,
  RTL-ready layout, print styles, reduced-motion support.
- Hand-written CSS variables in `assets/main.css`; Dioxus components in
  `crates/ui`; routes and screens in `crates/app`.
- Navigation: collapsible rail on desktop, bottom tabs on mobile, command
  palette over the route list.

## 8. Performance strategy

- Server-side pagination/filtering/sorting; keyset-capable indexes.
- Tenant + status indexes; trigram index for student search.
- No N+1: repositories use single aggregate statements or explicit joins.
- SSR first paint; wasm hydration.
- No shadows/blur/gradients; transform/opacity transitions only; lite mode
  disables animation entirely.

Measured numbers and the remaining budget work are in `docs/PERFORMANCE.md`.

## 9. Security posture

- Parameterized SQL only; dynamic SQL uses static, allow-listed table and
  column expressions (module directory).
- Input validation at the domain boundary; HTML escaping by Dioxus rendering.
- CSP/security headers: planned in the Axum layer (see FINAL_REPORT).
- Secrets only through environment variables; `.env` is git-ignored.
- Personal data: soft delete on students, audit trail, encrypted sensitive
  columns, retention policy documented in RUNBOOK.

## 10. Stored documents

Issued PDFs, applicant documents and question papers live in object storage
through `server::storage`. By default that is the local filesystem under
`CAMPUS_UPLOAD_DIR`; when `CAMPUS_S3_ENDPOINT` is set the same opaque keys are
written to an S3-compatible store (RustFS/MinIO) signed with AWS Signature V4.
The database stores only keys and metadata, so a deployment can switch
backends by moving the objects.
