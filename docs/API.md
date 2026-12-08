# API

The backend is a set of typed Dioxus server functions in `crates/api`. Each is a
POST endpoint under `/api/<name><build-hash>` on the server and an async Rust
function for the UI.

## Error envelope

Server functions return `Result<T, ServerFnError>`. Failures are
`ServerFnError::ServerError` with:

```json
{
  "message": "human readable",
  "code": 422,
  "details": { "code": "validation_error", "message": "...", "fields": { "email": "..." } }
}
```

Codes: `unauthorized`, `forbidden`, `rate_limited`, `not_found`,
`validation_error`, `conflict`, `internal`.

## Auth

| Function | Permission | Notes |
| --- | --- | --- |
| `login(LoginRequest)` | public | Argon2id verify, TOTP, rate limit, session. Web: httpOnly cookie. Native: returns token. |
| `current_user()` | public | `Option<SessionUser>` |
| `logout()` | signed in | Revokes the session, clears the cookie |
| `my_sessions()` | signed in | Active sessions |
| `revoke_session(id)` | signed in | Revokes one of the caller's sessions |
| `revoke_other_sessions()` | signed in | Revokes all others |
| `change_password(old, new)` | signed in | Rehashes and revokes other sessions |

`SessionUser`: `user_id`, `institution_id`, `institution_name`, `email`,
`display_name`, `roles`, `permissions` (`*` for super admins),
`is_super_admin`, `must_change_password`, `totp_enabled`, `impersonating`.

## Students

| Function | Permission | Notes |
| --- | --- | --- |
| `students_list(StudentQuery)` | `students:view` | Search/status/program/section/batch, limit/offset |
| `student_get(id)` | `students:view` | Profile |
| `student_create(NewStudentInput)` | `students:create` | Audited |
| `student_change_status(id, status, reason)` | `students:update` | Status history + audit |
| `student_lookup(query)` | `students:view` | Typeahead |

## Master data

`master_programs`, `master_sections`, `master_subjects`, `master_terms`,
`master_academic_years` – all require `academic:view` and return
`LookupOption { id, label }`.

## Dashboard

`dashboard_summary()` requires `dashboard:view` and returns counters, a
six-month fee trend, the admission funnel and a 14-day attendance heatmap.

## Documents (PDF, returned as base64)

| Function | Permission | Notes |
| --- | --- | --- |
| `student_id_card_pdf(student_id)` | `students:view` | Identity card |
| `student_certificate_pdf(student_id, kind)` | `students:view` | `bonafide`, `transfer`, `character`, `conduct`; records a serial |
| `exam_hall_ticket_pdf(event_id, student_id)` | `exams:view` | Seat and room from registrations |
| `result_marksheet_pdf(result_id)` | `results:view` | Grade sheet with SGPA/CGPA |

## Reports

| Function | Permission | Notes |
| --- | --- | --- |
| `reports_saved()` / `report_save(...)` / `report_delete(id)` | `reports:view` | Saved filters |
| `report_run_csv(module, query)` | `reports:view` | Base64 CSV |
| `report_run_xlsx(module, query)` | `reports:view` | Base64 XLSX |
| `report_run_pdf(module, query)` | `reports:view` | Base64 PDF, first 45 rows |

## Modules and operations

| Function | Permission | Notes |
| --- | --- | --- |
| `module_overview(key, limit)` | module-specific view | Directory records |
| `module_create(key, values)` | module-specific create | Audited |
| `module_update(key, id, value)` | module-specific update | Primary editable field, audited |
| `module_delete(key, id)` | module-specific delete | Audited |

## Push and sync

| Function | Permission | Notes |
| --- | --- | --- |
| `push_public_key()` | signed in | VAPID public key for `PushManager.subscribe` |
| `push_register_token(token, platform)` | `notifications:view` | Stores a web-push subscription JSON or native token |
| `push_send(title, body, user_id)` | `notifications:create` | Queues one push job per stored token |
| `sync_push(operations)` | module-specific | Replays the offline outbox and reports conflicts |

## Transport

- Web: same-origin cookie (`campus_session`, `SameSite=Lax`, httpOnly, Secure
  outside development).
- Native: `Authorization: Bearer <token>` with `x-client-platform: native`.
- Cookie-authenticated calls are origin-checked; no CORS is enabled by default.
