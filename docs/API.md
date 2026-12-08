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
| `password_reset_link(user_id)` | `users:update` | One-time token for an administrator to share |
| `password_reset_confirm(token, new_password)` | public | Sets the password and revokes all sessions |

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

## Documents, attachments and applicant files

Generated PDFs are also stored server-side under `CAMPUS_UPLOAD_DIR`
(default `data/uploads`) so they can be retrieved later.

| Function | Permission | Notes |
| --- | --- | --- |
| `student_attachments(student_id)` | `students:view` | Issued documents |
| `attachment_download(attachment_id)` | `students:view` | Base64 bytes |
| `applicant_documents(applicant_id)` | `admissions:view` | Documents on file |
| `applicant_document_download(document_id)` | `admissions:view` | Base64 bytes |
| `applicant_document_verify(document_id, status, notes)` | `admissions:update` | `pending`, `verified`, `rejected` |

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

## Fees and accounting

| Function | Permission | Notes |
| --- | --- | --- |
| `fee_refunds(limit)` | `fees:view` | Refund requests with payment details |
| `fee_refund_request(payment_id, amount_minor, reason)` | `fees:update` | Capped at the unrefunded balance, audited |
| `fee_refund_decide(refund_id, approve)` | `fees:approve` | Processing restores the invoice and may mark the payment refunded |
| `accounting_heads()` | `accounting:view` | Chart of accounts |
| `accounting_create_head(code, name, kind)` | `accounting:create` | `asset`, `liability`, `income`, `expense`, `equity` |
| `accounting_vouchers(limit)` | `accounting:view` | Posted vouchers |
| `accounting_post_voucher(date, narration, lines)` | `accounting:create` | Lines must balance and reference active heads |
| `accounting_trial_balance()` | `accounting:view` | Debits/credits per head plus income/expense/net |

## Admissions application form

| Function | Permission | Notes |
| --- | --- | --- |
| `public_application_fields(institution_code)` | Public | Active fields for the public form |
| `application_fields()` | `admissions:view` | All fields, including inactive |
| `application_field_save(input)` | `admissions:update` | Create or update; validated; audited |
| `application_field_set_active(id, active)` | `admissions:update` | Show or hide a field |
| `public_applicant_documents(institution_code, application_no, email)` | Public | Uploaded documents and their status |
| `public_applicant_upload(institution_code, application_no, email, kind, file_name, data_base64)` | Public | PDF/PNG/JPEG sniffed server-side, at most 1 MB |

`public_admission_apply` accepts `custom_fields` (key/value pairs) which are
validated against the institution's active field configuration; required
fields are enforced server-side.

## Admissions seats

| Function | Permission | Notes |
| --- | --- | --- |
| `admission_seat_matrix(cycle_id)` | `admissions:view` | Total, per-category seats and offers |
| `admission_seat_matrix_save(cycle_id, total, reserved)` | `admissions:update` | Validated; offers enforce it |

## Question papers

| Function | Permission | Notes |
| --- | --- | --- |
| `qp_settings()` / `qp_settings_update(semester, upload_permission)` | `question_papers:view` / `:manage` | Current semester and the faculty upload gate |
| `qp_needed_subjects(department_id)` | `question_papers:view` | Subjects with needed/lock/assignment state |
| `qp_needed_toggle(subject_id, needed, deadline)` | `question_papers:manage` | Marks a subject as needing papers |
| `qp_faculty_options(department_id)` | `question_papers:view` | Faculty with current paper load |
| `qp_experts(needed_id)` / `qp_expert_select(...)` / `qp_expert_lock(...)` | `question_papers:view` / `:approve` | Expert panel (up to 3, lock requires all 3) |
| `qp_expert_unlock(needed_id)` | `question_papers:manage` | Reopens a locked panel |
| `qp_assign(input)` | `question_papers:manage` | Creates one paper per faculty with a generated reference number |
| `qp_papers(...)` | `question_papers:manage` | Filtered paper list |
| `qp_my_papers()` | `question_papers:view` | The caller's own assignments |
| `qp_paper_upload(paper_id, file_name, data_base64)` | `question_papers:update` | DOCX/PDF sniffed server-side, at most 10 MB, assignee only |
| `qp_paper_complete(paper_id)` | `question_papers:update` | Assignee marks the uploaded paper complete |
| `qp_paper_download(paper_id)` | `question_papers:view` | Base64 file; assignee or manager |
| `qp_scrutiny_assign(paper_id, manager_user_id, notes)` | `question_papers:manage` | Sends a completed paper to a board manager |
| `qp_scrutiny_tasks()` | `question_papers:view` | All tasks for managers, own tasks otherwise |
| `qp_scrutiny_upload(scrutiny_id, file_name, data_base64)` / `qp_scrutiny_complete(scrutiny_id)` | `question_papers:update` | Manager revises and completes |
| `qp_scrutiny_download(scrutiny_id)` | `question_papers:view` | Manager or manager-permission |
| `qp_scrutiny_managers(department_id)` | `question_papers:manage` | HOD accounts available for scrutiny |
| `qp_mark_used(paper_id, session, semester, degree, regulation)` | `question_papers:manage` | Records the exam session once |
| `qp_reports()` | `question_papers:manage` | Status summary and per-faculty load |
| `qp_office_available()` | `question_papers:view` | Whether an office document server is configured |
| `qp_paper_edit(paper_id)` | `question_papers:update` | Returns the `/office/editor/{token}` path to embed; assignee or manager, DOCX only |

The editor talks to the office server, which fetches the paper from
`GET /office/files/{token}` and posts saved documents to
`POST /office/callback/{token}`. Tokens are HMAC-signed, purpose-bound and
short-lived; the callback only fetches documents from the configured office
host.

## HR

| Function | Permission | Notes |
| --- | --- | --- |
| `hr_staff_options()` | `hr:view` | Staff lookup |
| `hr_leave_types()` / `hr_leave_type_create(name, code, quota, paid)` | `hr:view` / `hr:create` | Leave type catalogue |
| `hr_staff_leaves(status, limit)` | `hr:view` | Leave requests |
| `hr_staff_leave_request(staff, type, from, to, reason)` | `hr:create` | Overlaps refused, audited |
| `hr_staff_leave_decide(id, approve)` | `hr:approve` | Pending only |
| `hr_staff_attendance(date)` | `hr:view` | One day |
| `hr_staff_attendance_mark(staff, date, status)` | `hr:update` | Upsert per staff/day |
| `hr_leave_balances(staff)` | `hr:view` | Quota, approved, pending and remaining (quota 0 = unlimited) |

## LMS

| Function | Permission | Notes |
| --- | --- | --- |
| `lms_assignments(course, limit)` / `lms_assignment_create(...)` | `lms:view` / `lms:create` | Assignments |
| `lms_submit(assignment, content)` | `lms:create` | The caller's own student record |
| `lms_submissions(assignment)` / `lms_grade(submission, marks, feedback)` | `lms:view` / `lms:update` | Grading capped at max marks |
| `lms_discussions(course, limit)` / `lms_discussion_create(...)` | `lms:view` / `lms:create` | Threads |
| `lms_replies(id)` / `lms_reply_create(id, body)` | `lms:view` / `lms:create` | Replies |
| `lms_quizzes(course, limit)` / `lms_quiz_create(...)` | `lms:view` / `lms:create` | Question builder |
| `lms_quiz_start(quiz)` | `lms:create` | Student attempt; answer key stripped |
| `lms_quiz_submit(attempt, answers)` | `lms:create` | Server-side auto-grading |

## Privacy

| Function | Permission | Notes |
| --- | --- | --- |
| `student_consents(student_id)` | `students:view` | Latest consent per purpose |
| `student_consent_record(student_id, purpose, granted, notes)` | `students:update` | Audited |
| `student_data_export(student_id)` | `students:view` | JSON of profile, guardians, fees, results, leaves, consents |
| `retention_purge(older_than_days)` | `institution:manage` | Hard-deletes long-soft-deleted students (min 30 days), audited |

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
