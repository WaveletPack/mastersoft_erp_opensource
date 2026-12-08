# CampusRS user guide

CampusRS is a multi-tenant campus ERP. This guide walks each role through the
screens it uses day to day. The demo institution is seeded with data for every
module, so everything described here can be tried immediately.

## Getting started

1. Start the app (see [RUNBOOK.md](RUNBOOK.md)) and open
   `http://127.0.0.1:8080`.
2. Sign in with a demo account. The password for every demo user is
   `Campus@123`:

   | Email | Role |
   | --- | --- |
   | `admin@demo.campusrs.test` | Super Admin |
   | `registrar@demo.campusrs.test` | Registrar / Admissions Officer |
   | `accountant@demo.campusrs.test` | Accountant |
   | `exam@demo.campusrs.test` | Exam Controller |
   | `hod@demo.campusrs.test` | Head of Department |
   | `faculty@demo.campusrs.test` | Faculty |
   | `librarian@demo.campusrs.test` | Librarian |
   | `warden@demo.campusrs.test` | Hostel Warden |
   | `transport@demo.campusrs.test` | Transport Manager |
   | `hr@demo.campusrs.test` | HR Manager |
   | `student@demo.campusrs.test` | Student |
   | `parent@demo.campusrs.test` | Parent |
   | `applicant@demo.campusrs.test` | Applicant |

### Navigation

- The left rail lists every module; the same list becomes a bottom tab bar on
  phones.
- **Ctrl/Cmd+K** opens the command palette: jump to any screen or run an
  action by typing.
- The top bar has the search, the notification bell and the account menu.
- **Settings** holds theme (Ink & Paper light / Graphite dark), density
  (Comfortable / Compact), language (English, हिन्दी, தமிழ், العربية) and
  security options. Arabic switches the whole layout to right-to-left.

### Roles and permissions

Every action is checked against a permission of the form `module:action`
(`view`, `create`, `update`, `delete`, `approve`, `export`, `import`,
`manage`, `execute`). Built-in roles are templates; an administrator can edit
their grants in **Roles & permissions**. Users can hold several roles at
once.

---

## Super Admin / Institution Admin

Administrators can do everything within the institution, plus platform
administration.

- **Academic setup**: departments, programs, subjects, sections, holidays.
- **Users**: invite a user (temporary password, role), enable/disable,
  reset a password.
- **Roles & permissions**: tick permissions per module for each role, then
  save. Changes apply to the next request.
- **Audit log**: every create, update and delete with actor, entity and IP.
- **Settings**: change your password, set up TOTP two-factor
  authentication, review and revoke active sessions.
- **Reports** and **Notifications** are available for institution-wide
  communication.

Impersonation is audited: actions taken while impersonating record both the
impersonated user and the administrator.

## Exam Controller

- **Question papers → Paper cycle**: choose the semester and open or close
  faculty uploads. The semester scopes every report and reference number.
- **Subject allocation**: mark subjects as needing papers per department,
  review the experts a department locked, and assign faculty (deadline,
  reference numbers generated automatically). *Update existing* cancels the
  subject's outstanding assignments first; *Special assignment* skips the
  department lock.
- **Paper assignments**: filter and download papers, send completed papers to
  a board manager for scrutiny, and mark a scrutinized paper used in an exam
  session (session, semester, degree, regulation).
- **Paper report**: status counts and per-faculty load for the semester.

## Registrar / Admissions Officer

- **Admissions**: pick a cycle on the left. *Generate merit list* ranks
  applicants with the configured rules. Each applicant row offers
  *Offer* (issue an offer letter) or *Admit* (create the student record and
  fee liability), and *Documents* opens the verification panel for uploaded
  files (verify or reject with notes). Answers to the extra application
  fields appear under the applicant's name.
- **Application form fields** (Admissions): add fields to the public form
  (text, long text, choice, number, date or yes/no), mark them required,
  reorder them, edit them or deactivate them. Choice fields take a comma
  separated option list.
- **Seat matrix**: set the total seats and each reserved category for the
  cycle; offers are refused once a category is full. The matrix table shows
  seats, offers already issued and what remains.
- **Students**: search, filter and open a record. Create students manually or
  import a CSV (`full_name, admission_number, email, phone, category`).
  Export CSV/XLSX from the toolbar.
- **Student record**: identity, program, guardian and documents. Actions:
  suspend/reactivate, download the ID card, library card, bonafide
  certificate or full transcript.
- **Privacy and consent** (on the student record): record consent per
  purpose, export the student's personal data as JSON, and purge students
  deleted more than the retention window ago (administrators).
- **Setup**: keep programs and sections current so admissions can place
  students.

## Accountant

- **Fees**: invoices with due dates and balances. *Collect* records an
  offline payment (cash, cheque, DD, UPI reference); *Pay online* creates a
  gateway order and settles it through the sandbox provider.
- Every receipt can be downloaded as a PDF.
- The dues tiles show billed, collected, outstanding and students with dues.
- **Refunds**: in the payments tab, choose a successful payment, enter an
  amount (paise) and a reason, then *Request refund*. An approver processes or
  rejects it; processing reduces the invoice's paid amount and recomputes its
  status.
- **Ledger** tab: maintain the chart of accounts, post balanced vouchers
  (debit account, credit account, amount) and read the trial balance with
  income, expense and net totals.
- **Structures**: define a fee structure (components with amounts) and
  generate one invoice per eligible student with a due date; generating twice
  for the same structure creates nothing new.
- **Ledger → Cash closing**: close a business day with an optional counted
  amount; the closing reconciles opening + collections - refunds and shows
  the variance.
- Saved filters in **Reports** export fee data to CSV/XLSX/PDF; every export
  is recorded under **Recent exports**.

## Exam Controller

- **Exams**: choose an exam event, then enter marks in the roster grid and
  save. Marks are validated against the maximum.
- **Results**: filter by term. *Publish approved* releases every approved
  result once an embargo has lifted. Each row can download the student's PDF
  marksheet.
- **Online exams**: maintain the question bank (single or multiple choice,
  marks, correct options) and monitor timed attempts.
- **Accreditation**: collect metric values per framework and year, verify
  them and delete mistakes.
- **Exam configuration** (bottom of Exams): define grading scales with bands
  and a default, and exam schemes with weighted components and a pass
  percentage.
- **Results → Revaluations**: file a revaluation for a subject (reason and
  fee). An approver enters the revised percentage and revises, or rejects;
  a revision updates the result course percentage and pass flag.

## Head of Department

- **Question papers → Subject allocation**: for subjects that need a paper,
  nominate up to three faculty experts and lock the panel. Locked panels are
  what the exam cell assigns from.
- **Question papers → Scrutiny**: revise papers the exam cell sends for
  review (download, edit, upload the revision, complete).
- **Academic setup** to maintain subjects, programs and sections.
- **Timetable**: build the weekly grid per section. Clashes on faculty, room
  or section are rejected with a clear message.
- **Results** and **Reports** for departmental review.
- **OBE**: map course outcomes to program outcomes and read attainment.

## Faculty

- **Question papers → My question papers**: upload a paper (DOCX or PDF, up to
  10 MB) when the exam cell opens uploads, then mark it complete. When the
  institution runs ERP Office, *Edit in ERP Office* opens the document editor
  in the page and saves back to the paper when you close it.
- **Attendance**: pick a session, mark each student present/absent/late/
  excused (the default is present) and save. Marking works offline on native
  apps and syncs automatically.
- **Exams**: enter marks for the subjects assigned to you.
- **Timetable**: read your weekly schedule.
- **Online exams**: attempt and grade as configured.

## Faculty (LMS)

- **LMS**: create assignments per course (title, instructions, due date, max
  marks), open an assignment to review submissions, and grade each one with
  marks and feedback. Marks are capped at the assignment maximum.
- Students use the same screen to submit their answer for an assignment; a
  submission replaces their earlier one until the due date passes.
- **Discussions**: start a thread per course, open it and reply.
- **Quizzes**: build a quiz from questions (prompt, options, correct answer,
  marks), set minutes and attempts, then students start an attempt, answer
  and submit for an automatic score. The answer key is never sent to the
  student's device.

## Librarian

- **Library**: the catalog tab lists copies with available/total counts.
  Choose a member and *Issue* a book. The loans tab shows issued and overdue
  loans; *Return* computes and records any capped fine and promotes the next
  reservation.

## Hostel Warden

- **Hostel**: rooms on the left with occupancy and fees. For a selected room,
  allot a vacant bed to a student, vacate an allotment, and log visitors
  (name, relation, purpose) with in/out times.
- **Outpasses**: file an outpass (student, from/to, reason) and approve or
  reject pending ones.
- **Mess**: create mess plans with a monthly fee, subscribe students and
  cancel active subscriptions. A student can hold one active subscription.

## Transport Manager

- **Transport**: routes on the left with stops and fees. Allocate a student to
  a route and stop, or cancel an allocation. Allocations appear in the active
  table.
- **Fleet**: register vehicles (registration number, capacity, model) and
  drivers (name, phone, licence number).

## HR Manager

- **Payroll**: create a run for a period (start, end, pay date) with *Process
  payroll*. Payslips show gross, statutory deductions (PF/ESI/PT/TDS) and net.
  Approve a run and mark it paid when disbursed.
- **HR**: mark staff attendance for a day, maintain leave types with annual
  quotas, and file leave requests that an approver approves or rejects.
  Overlapping requests for the same staff member are refused, and a request
  that would exceed the annual quota is refused (quota 0 means unlimited).
  The leave-balances table shows quota, approved, pending and remaining days.

## Events and inventory

- **Events**: register or cancel for an event, see your registrations, and
  staff can open the attendee roster to mark attendance.
- **Inventory**: create items (SKU, unit, reorder level, unit cost), record
  receipts, issues and adjustments per location, and watch low stock. Stock
  can never go negative.

## Notifications and account recovery

- **Notifications → Templates**: maintain message templates (code, channel,
  locale, subject, body with `{{placeholders}}`), toggle them, and send an
  in-app template to a recipient.
- **Forgot password**: an administrator opens **Users**, issues a **Reset
  link** for the account and shares it. The user opens `/reset/<token>`,
  chooses a new password, and every old session is revoked. Links expire
  after an hour and work once.

## Student

- **Dashboard**: attendance, dues and notices at a glance.
- **Attendance**, **Timetable**, **Results** and **Fees**: your own data.
  Pay fees online or download receipts.
- **Online exams**: start a timed attempt; answers autosave. Switching browser
  tabs is counted and reported. Submit to see the auto-graded score.
- **Notifications**: announcements and personal notices.

## Parent

- Same read-only views as the student for your children: attendance,
  timetable, results, fees and notices. Fee payment is available when the
  student role grants it.

## Applicant

- **Public application form** at `/apply` (linked from the sign-in screen): no
  account is needed. Enter the institution code (the demo is
  `campusrs-demo`), continue, and fill the form for an open admission cycle.
  The institution can add its own fields (see the admissions office section),
  and they appear on this form automatically.
- The submission returns an application number to keep. On the same page you
  can upload supporting documents (PDF, PNG or JPEG, up to 1 MB each) using the
  application number and the email you applied with, and see each document's
  verification status.
- Signed-in applicants can track the status (submitted, verified,
  merit-listed, offered, admitted) from the admissions screen. Once admitted,
  the applicant becomes a student.
- Document verification is handled by the admissions office; offers and
  admission confirmation update the application status.

---

## Key workflows

### Admit a student
1. Registrar opens **Admissions** and selects a cycle.
2. *Generate merit list* ranks applicants.
3. Issue an *Offer*, then *Admit* with a section.
4. The student record appears under **Students** with an ID card and
   certificates available.

### Collect a fee
1. Accountant opens **Fees** and finds the invoice.
2. *Collect* records an offline payment, or *Pay online* runs the sandbox
   gateway.
3. Download the PDF receipt.

### Mark attendance
1. Faculty opens **Attendance** and selects a session.
2. Mark students (default present) and save. Offline saves queue in the
   outbox and sync when the connection returns.

### Publish results
1. Exam Controller enters marks in **Exams**.
2. Results are approved, then published from **Results** after any embargo.
3. Students see them and can download marksheets.

## Offline and sync

Native apps keep a SQLite cache and an outbox for attendance, marks, library
circulation and visitor logs. When offline, writes queue and replay
automatically. Conflicts are never silently overwritten for marks or fees: a
conflict screen asks you to choose. The sync-status indicator in the shell
shows offline, pending and synced states.

## Keyboard and accessibility

- **Ctrl/Cmd+K**: command palette.
- Forms: Tab/Shift+Tab move between fields; Enter submits.
- Marks and attendance grids are keyboard-first: type a value,
  Tab to the next cell.
- The interface targets WCAG 2.2 AA: visible focus rings, 44 px touch
  targets, status is never conveyed by colour alone, and reduced-motion and
  print stylesheets are respected.

## Troubleshooting

- **Nothing loads after sign-in**: check the server log; the database may be
  down (`/health` reports `ok` or `unavailable`).
- **A menu item is missing**: your role lacks `view` for that module; ask an
  administrator to adjust it in **Roles & permissions**.
- **A save failed with "conflict"**: someone changed the same record. Open the
  conflict screen, compare both values and choose.
- **PDF/XLSX download does nothing**: the browser may block `data:` URLs for
  downloads; use a current Chrome, Firefox or Edge.
