//! Integration tests against a real Postgres.
//!
//! Requires `DATABASE_URL`; skipped otherwise. The demo institution is seeded
//! idempotently and all mutations run inside a transaction that is rolled back.

use campus_db::Db;
use campus_db::seed::SeedSummary;
use uuid::Uuid;

async fn setup() -> Option<(Db, SeedSummary)> {
    let url = std::env::var("DATABASE_URL").ok()?;
    let db = Db::connect(&url, 5).await.ok()?;
    db.migrate().await.ok()?;
    let mut conn = db.pool().acquire().await.ok()?;
    let summary = campus_db::seed::ensure_demo_data(&mut conn).await.ok()?;
    Some((db, summary))
}

#[tokio::test]
async fn core_repositories_work_against_postgres() {
    let Some((db, seed)) = setup().await else {
        eprintln!("DATABASE_URL not set; skipping Postgres integration test");
        return;
    };
    let tenant = seed.institution_id;
    let mut tx = db.pool().begin().await.expect("transaction");
    sqlx::query("SELECT set_config('app.tenant_id', $1, true)")
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await
        .expect("tenant context");

    // ---------------------------------------------------------------- auth
    let admin = campus_db::auth::find_user_by_email(&mut tx, "admin@demo.campusrs.test")
        .await
        .expect("auth query")
        .expect("seeded admin");
    assert!(admin.is_super_admin);
    let roles = campus_db::auth::role_names(&mut tx, admin.id)
        .await
        .unwrap();
    assert!(roles.iter().any(|r| r.contains("Super")));
    let permissions = campus_db::auth::permissions_for_user(&mut tx, admin.id)
        .await
        .unwrap();
    assert!(!permissions.is_empty(), "super admin role has permissions");
    // Login bookkeeping (needs the failed-login counter column): a success
    // clears the lockout, failures set it.
    campus_db::auth::mark_login_success(&mut tx, admin.id)
        .await
        .unwrap();
    let locked = campus_db::auth::register_failed_login(&mut tx, admin.id, 1)
        .await
        .unwrap();
    assert!(locked);
    let after_failure = campus_db::auth::find_user_by_id(&mut tx, admin.id)
        .await
        .unwrap()
        .expect("admin");
    assert!(after_failure.locked_until.is_some());
    campus_db::auth::mark_login_success(&mut tx, admin.id)
        .await
        .unwrap();
    let after_success = campus_db::auth::find_user_by_id(&mut tx, admin.id)
        .await
        .unwrap()
        .expect("admin");
    assert!(after_success.locked_until.is_none());

    // ------------------------------------------------------------ academic
    let programs = campus_db::academic::list_programs(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!programs.is_empty());
    let terms = campus_db::academic::list_terms(&mut tx, tenant, None)
        .await
        .unwrap();
    assert!(!terms.is_empty());
    let sections = campus_db::academic::section_lookup(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!sections.is_empty());

    // ------------------------------------------------------------ students
    let (students, total) = campus_db::students::list_students(
        &mut tx,
        tenant,
        &campus_db::students::StudentFilter::default(),
        10,
        0,
        true,
    )
    .await
    .unwrap();
    assert!(!students.is_empty());
    assert!(total.unwrap_or(0) >= students.len() as i64);
    let detail = campus_db::students::get_student(&mut tx, tenant, students[0].id)
        .await
        .unwrap()
        .expect("student detail");
    assert!(!detail.full_name.is_empty());
    let _guardians = campus_db::students::list_guardians(&mut tx, tenant, students[0].id)
        .await
        .unwrap();
    let _documents = campus_db::students::list_documents(&mut tx, tenant, students[0].id)
        .await
        .unwrap();

    let admission_no = format!("TEST-{}", &Uuid::new_v4().simple().to_string()[..8]);
    let new_id = campus_db::students::create_student(
        &mut tx,
        tenant,
        &campus_db::students::NewStudent {
            full_name: "Integration Test Student",
            admission_number: &admission_no,
            roll_number: None,
            email: Some("integration@test.local"),
            phone: None,
            date_of_birth: None,
            gender: None,
            category: "general",
            program_id: Some(programs[0].id),
            batch_id: None,
            section_id: None,
            admitted_on: chrono::Utc::now().date_naive(),
            guardian_name: "Test Guardian",
            guardian_phone: "9999999999",
        },
    )
    .await
    .unwrap();
    campus_db::students::update_student_status(
        &mut tx,
        tenant,
        new_id,
        "suspended",
        "integration test",
        chrono::Utc::now().date_naive(),
        Some(admin.id),
    )
    .await
    .unwrap();
    // Promotion moves the student into the target section and batch.
    let all_sections = campus_db::academic::list_sections(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!all_sections.is_empty());
    let target_section = all_sections[0].id;
    let target_section_name = all_sections[0].name.clone();
    let promoted =
        campus_db::students::promote_students(&mut tx, tenant, &[new_id], target_section)
            .await
            .unwrap();
    assert_eq!(promoted, 1);
    let moved = campus_db::students::get_student(&mut tx, tenant, new_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        moved.section_name.as_deref(),
        Some(target_section_name.as_str())
    );
    // Transfer changes the programme.
    campus_db::students::transfer_student(&mut tx, tenant, new_id, Some(programs[0].id), None)
        .await
        .unwrap();
    let transferred = campus_db::students::get_student(&mut tx, tenant, new_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        transferred.program_name.as_deref(),
        Some(programs[0].name.as_str())
    );
    assert!(
        campus_db::students::promote_students(&mut tx, tenant, &[], target_section)
            .await
            .is_err()
    );

    // ---------------------------------------------------------------- fees
    let invoices = campus_db::fees::list_invoices(&mut tx, tenant, None, None, 20, 0)
        .await
        .unwrap();
    assert!(!invoices.is_empty());
    let dues = campus_db::fees::dues_summary(&mut tx, tenant)
        .await
        .unwrap();
    assert!(dues.billed_minor >= dues.collected_minor);
    let open = invoices
        .iter()
        .find(|i| i.total_minor > i.paid_minor)
        .expect("an open invoice");
    let receipt = campus_db::fees::collect_payment(
        &mut tx,
        tenant,
        &campus_db::fees::NewPayment {
            invoice_id: open.id,
            amount_minor: 100,
            method: "cash",
            reference: Some("IT-1"),
            notes: None,
            client_ref: Some("it-client-ref-1"),
            recorded_by: admin.id,
        },
    )
    .await
    .unwrap();
    assert_eq!(receipt.amount_minor, 100);
    // Idempotent replay with the same client reference.
    let replay = campus_db::fees::collect_payment(
        &mut tx,
        tenant,
        &campus_db::fees::NewPayment {
            invoice_id: open.id,
            amount_minor: 100,
            method: "cash",
            reference: Some("IT-1"),
            notes: None,
            client_ref: Some("it-client-ref-1"),
            recorded_by: admin.id,
        },
    )
    .await
    .unwrap();
    assert_eq!(replay.payment_id, receipt.payment_id);
    let payments = campus_db::fees::list_payments(&mut tx, tenant, None, None, 20)
        .await
        .unwrap();
    assert!(!payments.is_empty());
    let _day_book = campus_db::fees::day_book(&mut tx, tenant, chrono::Utc::now().date_naive())
        .await
        .unwrap();

    // Refund the payment just collected; approving it restores the invoice.
    let invoice_before = invoices
        .iter()
        .find(|i| i.id == open.id)
        .unwrap()
        .paid_minor;
    let refund = campus_db::fees::request_refund(
        &mut tx,
        tenant,
        receipt.payment_id,
        100,
        "Integration refund",
        admin.id,
    )
    .await
    .unwrap();
    let refunds = campus_db::fees::list_refunds(&mut tx, tenant, 20)
        .await
        .unwrap();
    assert!(
        refunds
            .iter()
            .any(|r| r.id == refund && r.status == "pending")
    );
    // Over-refunding the same payment is rejected.
    assert!(
        campus_db::fees::request_refund(
            &mut tx,
            tenant,
            receipt.payment_id,
            100,
            "Too much",
            admin.id,
        )
        .await
        .is_err()
    );
    assert!(
        campus_db::fees::decide_refund(&mut tx, tenant, refund, true, admin.id)
            .await
            .unwrap()
    );
    let refunded = campus_db::fees::list_refunds(&mut tx, tenant, 20)
        .await
        .unwrap();
    assert!(
        refunded
            .iter()
            .any(|r| r.id == refund && r.status == "processed")
    );
    let after = campus_db::fees::list_invoices(&mut tx, tenant, None, None, 20, 0)
        .await
        .unwrap();
    let invoice_after = after.iter().find(|i| i.id == open.id).unwrap();
    assert!(invoice_after.paid_minor <= invoice_before);

    // ------------------------------------------------------- fee structures
    let structure = campus_db::fees::create_structure(
        &mut tx,
        tenant,
        "Integration structure",
        Some("academic"),
        None,
        None,
        &[
            campus_db::fees::StructureComponent {
                name: "Tuition".into(),
                amount_minor: 5_000,
            },
            campus_db::fees::StructureComponent {
                name: "Library".into(),
                amount_minor: 500,
            },
        ],
    )
    .await
    .unwrap();
    let structures = campus_db::fees::list_structures(&mut tx, tenant)
        .await
        .unwrap();
    assert!(structures.iter().any(|s| s.id == structure));
    let generated = campus_db::fees::generate_invoices(
        &mut tx,
        tenant,
        structure,
        chrono::Utc::now().date_naive() + chrono::Duration::days(30),
        admin.id,
    )
    .await
    .unwrap();
    assert!(generated > 0, "invoices are generated for active students");
    // Regenerating for the same structure is a no-op.
    let again = campus_db::fees::generate_invoices(
        &mut tx,
        tenant,
        structure,
        chrono::Utc::now().date_naive() + chrono::Duration::days(30),
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(again, 0);
    let (generated_invoice,): (Uuid,) = sqlx::query_as(
        "SELECT id FROM fee_invoices WHERE institution_id = $1 AND structure_id = $2 LIMIT 1",
    )
    .bind(tenant)
    .bind(structure)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let lines = campus_db::fees::list_invoice_lines(&mut tx, tenant, generated_invoice)
        .await
        .unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines.iter().map(|l| l.base_minor).sum::<i64>(), 5_500);
    // A structure with a zero total is rejected.
    assert!(
        campus_db::fees::create_structure(
            &mut tx,
            tenant,
            "Empty structure",
            None,
            None,
            None,
            &[campus_db::fees::StructureComponent {
                name: "Free".into(),
                amount_minor: 0
            }],
        )
        .await
        .is_err()
    );

    // --------------------------------------------------------- cash closing
    let today = chrono::Utc::now().date_naive();
    let closing = campus_db::fees::close_cash_day(
        &mut tx,
        tenant,
        today,
        Some(0),
        Some("IT close"),
        admin.id,
    )
    .await
    .unwrap();
    let closings = campus_db::fees::list_cash_closings(&mut tx, tenant, 10)
        .await
        .unwrap();
    let row = closings.iter().find(|c| c.id == closing).unwrap();
    // The earlier payment was fully refunded, so it is a refund, not a
    // collection, for this day.
    assert!(row.refunds_minor >= 100, "the earlier refund is counted");
    assert_eq!(
        row.closing_minor,
        row.opening_minor + row.collections_minor - row.refunds_minor
    );
    assert_eq!(row.variance_minor, Some(0 - row.closing_minor));
    // A day can only be closed once.
    assert!(
        campus_db::fees::close_cash_day(&mut tx, tenant, today, None, None, admin.id)
            .await
            .is_err()
    );

    // --------------------------------------------------------- concessions
    sqlx::query(
        "INSERT INTO fee_invoices
           (institution_id, student_id, invoice_number, due_on, base_minor, total_minor)
         VALUES ($1, $2, 'IT-CONC-1', CURRENT_DATE + 30, 10000, 10000)",
    )
    .bind(tenant)
    .bind(new_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    let concession = campus_db::fees::create_concession(
        &mut tx,
        tenant,
        new_id,
        "Integration concession",
        "percent",
        Some(1000),
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let listed = campus_db::fees::list_concessions(&mut tx, tenant, Some("pending"), 20)
        .await
        .unwrap();
    assert!(listed.iter().any(|c| c.id == concession));
    let applied = campus_db::fees::decide_concession(&mut tx, tenant, concession, true, admin.id)
        .await
        .unwrap();
    assert_eq!(applied, 1000, "10% of 10,000 paise");
    let invoice: (i64, i64) = sqlx::query_as(
        "SELECT total_minor, concession_minor FROM fee_invoices
         WHERE institution_id = $1 AND invoice_number = 'IT-CONC-1'",
    )
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(invoice, (9000, 1000));
    // A decided concession cannot be decided again.
    assert!(
        campus_db::fees::decide_concession(&mut tx, tenant, concession, true, admin.id)
            .await
            .is_err()
    );

    // ---------------------------------------------------------- accounting

    // ---------------------------------------------------------- attendance
    let sessions = campus_db::attendance::list_sessions(&mut tx, tenant, None, None, 20)
        .await
        .unwrap();
    assert!(!sessions.is_empty());
    let roster = campus_db::attendance::roster(&mut tx, tenant, sessions[0].id)
        .await
        .unwrap();
    assert!(!roster.is_empty());
    let written = campus_db::attendance::save_records(
        &mut tx,
        tenant,
        sessions[0].id,
        &[(roster[0].student_id, "present".to_string())],
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(written, 1);

    // --------------------------------------------------------------- exams
    let events = campus_db::exams::list_events(&mut tx, tenant, None, 20)
        .await
        .unwrap();
    assert!(!events.is_empty());
    let marks = campus_db::exams::mark_roster(&mut tx, tenant, events[0].id)
        .await
        .unwrap();
    assert!(!marks.is_empty());
    let saved = campus_db::exams::save_marks(
        &mut tx,
        tenant,
        events[0].id,
        &[(marks[0].student_id, Some(55.0))],
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(saved, 1);
    let results = campus_db::exams::list_results(&mut tx, tenant, None, None, 20, 0)
        .await
        .unwrap();
    assert!(!results.is_empty());

    // ----------------------------------------------------------- dashboard
    let dashboard = campus_db::dashboard::summary(&mut tx, tenant, admin.id)
        .await
        .unwrap();
    assert!(dashboard.students_total >= 40);
    let _activity = campus_db::dashboard::recent_activity(&mut tx, tenant, 5)
        .await
        .unwrap();

    // ------------------------------------------------------- notifications
    let notifications = campus_db::notifications::list_for_user(&mut tx, tenant, admin.id, 20)
        .await
        .unwrap();
    assert!(!notifications.is_empty());
    let _audit = campus_db::auth::list_audit(&mut tx, tenant, None, None, 20, 0)
        .await
        .unwrap();

    // ------------------------------------------------------ operations create
    let mut event_values = std::collections::BTreeMap::new();
    event_values.insert("title".to_string(), "Integration event".to_string());
    event_values.insert("starts_at".to_string(), "2026-12-01T10:00".to_string());
    event_values.insert("ends_at".to_string(), "2026-12-01T12:00".to_string());
    event_values.insert("venue".to_string(), "Main hall".to_string());
    let event_id =
        campus_db::operations::create(&mut tx, tenant, "events", &event_values, Some(admin.id))
            .await
            .unwrap();
    assert_ne!(event_id, Uuid::nil());
    let mut ticket_values = std::collections::BTreeMap::new();
    ticket_values.insert("subject".to_string(), "Integration ticket".to_string());
    ticket_values.insert("priority".to_string(), "high".to_string());
    let ticket_id =
        campus_db::operations::create(&mut tx, tenant, "helpdesk", &ticket_values, Some(admin.id))
            .await
            .unwrap();
    assert_ne!(ticket_id, Uuid::nil());

    // --------------------------------------------------------------- library
    let (books, book_total) = campus_db::library::list_books(&mut tx, tenant, None, 5, 0)
        .await
        .unwrap();
    assert!(!books.is_empty());
    assert!(book_total > 0);
    let members = campus_db::library::member_options(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!members.is_empty());
    let copies = campus_db::library::list_copies(&mut tx, tenant, None, true, 5)
        .await
        .unwrap();
    assert!(!copies.is_empty());
    let due = chrono::Utc::now().date_naive() + chrono::Duration::days(14);
    let loan = campus_db::library::issue_loan(
        &mut tx,
        tenant,
        copies[0].id,
        members[0].id,
        due,
        Some(admin.id),
    )
    .await
    .unwrap();
    let loans = campus_db::library::list_loans(&mut tx, tenant, Some("issued"), 10)
        .await
        .unwrap();
    assert!(loans.iter().any(|l| l.id == loan));
    let barcode = campus_db::library::return_loan(&mut tx, tenant, loan, 0, Some(admin.id))
        .await
        .unwrap();
    assert_eq!(barcode, copies[0].barcode);

    // --------------------------------------------------------------- hostel
    let hostel_rooms = campus_db::hostel::list_rooms(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!hostel_rooms.is_empty());
    let hostel_beds = campus_db::hostel::list_beds(&mut tx, tenant, hostel_rooms[0].id)
        .await
        .unwrap();
    assert!(!hostel_beds.is_empty());
    let vacant = hostel_beds.iter().find(|b| b.status == "vacant");
    if let Some(bed) = vacant {
        let allotment = campus_db::hostel::allot(
            &mut tx,
            tenant,
            bed.id,
            students[0].id,
            None,
            Some(admin.id),
        )
        .await
        .unwrap();
        let active = campus_db::hostel::list_allotments(&mut tx, tenant, true, 50)
            .await
            .unwrap();
        assert!(active.iter().any(|a| a.id == allotment));
        assert!(
            campus_db::hostel::vacate(&mut tx, tenant, allotment)
                .await
                .unwrap()
        );
    }
    let visitor = campus_db::hostel::log_visitor(
        &mut tx,
        tenant,
        students[0].id,
        "Test Visitor",
        Some("parent"),
        None,
        Some("Visit"),
        Some(admin.id),
    )
    .await
    .unwrap();
    assert_ne!(visitor, Uuid::nil());
    assert!(
        campus_db::hostel::checkout_visitor(&mut tx, tenant, visitor)
            .await
            .unwrap()
    );
    let visitors = campus_db::hostel::list_visitors(&mut tx, tenant, 10)
        .await
        .unwrap();
    assert!(!visitors.is_empty());

    // ------------------------------------------------------------- transport
    let routes = campus_db::transport::list_routes(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!routes.is_empty());
    let stops = campus_db::transport::list_stops(&mut tx, tenant, routes[0].id)
        .await
        .unwrap();
    let years = campus_db::academic::list_academic_years(&mut tx, tenant)
        .await
        .unwrap();
    let allocation = campus_db::transport::allocate(
        &mut tx,
        tenant,
        students[students.len() - 1].id,
        routes[0].id,
        stops.first().map(|s| s.id),
        years.first().map(|y| y.id),
    )
    .await
    .unwrap();
    let allocations = campus_db::transport::list_allocations(&mut tx, tenant, true, 20)
        .await
        .unwrap();
    assert!(allocations.iter().any(|a| a.id == allocation));
    assert!(
        campus_db::transport::cancel_allocation(&mut tx, tenant, allocation)
            .await
            .unwrap()
    );

    // --------------------------------------------------------------- payroll
    let salaries = campus_db::hr::active_salaries(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!salaries.is_empty());
    assert!(
        campus_db::hr::latest_statutory(&mut tx, tenant)
            .await
            .unwrap()
            .is_some()
    );
    let today = chrono::Utc::now().date_naive();
    let run = campus_db::hr::create_run(
        &mut tx,
        tenant,
        today - chrono::Duration::days(30),
        today,
        today + chrono::Duration::days(3),
        Some(admin.id),
    )
    .await
    .unwrap();
    let slip = campus_db::hr::insert_payslip(
        &mut tx,
        tenant,
        run,
        salaries[0].staff_id,
        100_000,
        10_000,
        90_000,
        &serde_json::json!({"gross": 100000}),
    )
    .await
    .unwrap();
    assert_ne!(slip, Uuid::nil());
    let slips = campus_db::hr::list_payslips(&mut tx, tenant, run)
        .await
        .unwrap();
    assert_eq!(slips.len(), 1);
    let runs = campus_db::hr::list_runs(&mut tx, tenant, 10).await.unwrap();
    assert!(runs.iter().any(|r| r.id == run));
    assert!(
        campus_db::hr::set_run_status(&mut tx, tenant, run, "approved")
            .await
            .unwrap()
    );

    // ------------------------------------------------------------- helpdesk
    let tickets = campus_db::helpdesk::list_tickets(&mut tx, tenant, None, 10, 0)
        .await
        .unwrap();
    assert!(!tickets.is_empty());
    assert!(
        campus_db::helpdesk::get_ticket(&mut tx, tenant, tickets[0].id)
            .await
            .unwrap()
            .is_some()
    );
    let message = campus_db::helpdesk::add_message(
        &mut tx,
        tenant,
        tickets[0].id,
        Some(admin.id),
        "Integration reply",
        false,
    )
    .await
    .unwrap();
    assert_ne!(message, Uuid::nil());
    let messages = campus_db::helpdesk::list_messages(&mut tx, tenant, tickets[0].id)
        .await
        .unwrap();
    assert!(!messages.is_empty());
    assert!(
        campus_db::helpdesk::update_ticket(
            &mut tx,
            tenant,
            tickets[0].id,
            Some("resolved"),
            None,
            Some(admin.id)
        )
        .await
        .unwrap()
    );
    let assignees = campus_db::helpdesk::assignee_options(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!assignees.is_empty());

    // ------------------------------------------------------------ placement
    let drives = campus_db::placement::list_drives(&mut tx, tenant, 10)
        .await
        .unwrap();
    assert!(!drives.is_empty());
    let applications = campus_db::placement::list_applications(&mut tx, tenant, drives[0].id)
        .await
        .unwrap();
    assert!(!applications.is_empty());
    assert!(
        campus_db::placement::update_application(
            &mut tx,
            tenant,
            applications[0].id,
            "shortlisted",
            Some("Aptitude"),
            None
        )
        .await
        .unwrap()
    );
    assert!(
        campus_db::placement::update_application(
            &mut tx,
            tenant,
            applications[0].id,
            "not-a-status",
            None,
            None
        )
        .await
        .is_err()
    );

    // -------------------------------------------------------- accreditation
    let (framework,): (Uuid,) = sqlx::query_as(
        "INSERT INTO accreditation_frameworks (institution_id, name, version)
         VALUES ($1, 'NAAC', '2026') RETURNING id",
    )
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let data_id = campus_db::accreditation::upsert_data(
        &mut tx,
        tenant,
        framework,
        "Criterion 1",
        "Student strength",
        None,
        &serde_json::json!({"students": 40}),
        Some(admin.id),
    )
    .await
    .unwrap();
    let entries = campus_db::accreditation::list_data(&mut tx, tenant, framework)
        .await
        .unwrap();
    assert!(entries.iter().any(|d| d.id == data_id));
    assert!(
        campus_db::accreditation::set_verified(&mut tx, tenant, data_id, true)
            .await
            .unwrap()
    );
    assert!(
        campus_db::accreditation::delete_data(&mut tx, tenant, data_id)
            .await
            .unwrap()
    );

    // ------------------------------------------------------------------ OBE
    let obe_subject = Uuid::parse_str("aaaaaaaa-0000-4000-8000-000000000601").unwrap();
    let obe_term = Uuid::parse_str("aaaaaaaa-0000-4000-8000-000000000202").unwrap();
    let pos = campus_db::obe::list_program_outcomes(&mut tx, tenant, None)
        .await
        .unwrap();
    assert!(!pos.is_empty());
    let cos = campus_db::obe::list_course_outcomes(&mut tx, tenant, Some(obe_subject))
        .await
        .unwrap();
    assert!(!cos.is_empty());
    let mappings = campus_db::obe::list_mappings(&mut tx, tenant, obe_subject)
        .await
        .unwrap();
    assert!(!mappings.is_empty());
    assert!(
        campus_db::obe::set_mapping(&mut tx, tenant, cos[0].id, pos[0].id, 2)
            .await
            .unwrap()
    );
    assert!(
        !campus_db::obe::list_attainment(&mut tx, tenant, obe_subject, Some(obe_term))
            .await
            .unwrap()
            .is_empty()
    );
    let attainment =
        campus_db::obe::upsert_attainment(&mut tx, tenant, obe_term, obe_subject, cos[0].id, 7_500)
            .await
            .unwrap();
    assert_ne!(attainment, Uuid::nil());

    // --------------------------------------------------------- online exams
    let bank = campus_db::online_exams::list_questions(&mut tx, tenant, None, 10)
        .await
        .unwrap();
    assert!(!bank.is_empty());
    let new_question = campus_db::online_exams::create_question(
        &mut tx,
        tenant,
        Some(obe_subject),
        "Which is a linear structure?",
        "mcq",
        &serde_json::json!(["Array", "Tree"]),
        &serde_json::json!({"correct": [0]}),
        2,
        "easy",
        &[],
        Some(admin.id),
    )
    .await
    .unwrap();
    let snapshot = serde_json::json!([{
        "id": new_question.to_string(),
        "question": "Which is a linear structure?",
        "kind": "mcq",
        "options": ["Array", "Tree"],
        "correct": [0],
        "marks": 2
    }]);
    let exam = campus_db::online_exams::create_online_exam(
        &mut tx,
        tenant,
        None,
        "Integration Quiz",
        &snapshot,
        30,
        chrono::Utc::now() - chrono::Duration::hours(1),
        chrono::Utc::now() + chrono::Duration::hours(1),
        true,
    )
    .await
    .unwrap();
    let attempt = campus_db::online_exams::start_attempt(&mut tx, tenant, exam, students[0].id)
        .await
        .unwrap();
    assert_eq!(attempt.status, "in_progress");
    let answers = serde_json::json!({ new_question.to_string(): [0] });
    assert!(
        campus_db::online_exams::save_attempt(&mut tx, tenant, attempt.id, &answers, 1)
            .await
            .unwrap()
    );
    assert!(
        campus_db::online_exams::submit_attempt(&mut tx, tenant, attempt.id, &answers, 2)
            .await
            .unwrap()
    );
    assert!(
        !campus_db::online_exams::submit_attempt(&mut tx, tenant, attempt.id, &answers, 2)
            .await
            .unwrap(),
        "cannot submit twice"
    );
    let attempts = campus_db::online_exams::list_attempts(&mut tx, tenant, exam)
        .await
        .unwrap();
    assert!(!attempts.is_empty());

    // ------------------------------------------------------------- job queue
    let job = campus_db::jobs::enqueue(
        &mut tx,
        Some(tenant),
        "notification",
        &serde_json::json!({"channel":"in_app","recipient":"it@test.local","subject":"T","body":"B"}),
        100,
    )
    .await
    .unwrap();
    let claimed = campus_db::jobs::claim(&mut tx, "integration-worker", 10)
        .await
        .unwrap();
    assert!(claimed.iter().any(|row| row.id == job));
    campus_db::jobs::mark_succeeded(&mut tx, job).await.unwrap();
    let depth = campus_db::jobs::queue_depth(&mut tx).await.unwrap();
    assert!(depth.succeeded >= 1);

    // ------------------------------------------------------ academic setup
    let departments = campus_db::academic::list_departments(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!departments.is_empty());
    let _holidays = campus_db::academic::list_holidays(&mut tx, tenant)
        .await
        .unwrap();
    let new_department =
        campus_db::academic::create_department(&mut tx, tenant, "Integration Dept", "ITD")
            .await
            .unwrap();
    assert_ne!(new_department, Uuid::nil());
    let batches = campus_db::academic::list_batches(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!batches.is_empty());
    let new_section =
        campus_db::academic::create_section(&mut tx, tenant, batches[0].id, "IT1", 30)
            .await
            .unwrap();
    assert_ne!(new_section, Uuid::nil());

    // ---------------------------------------------------------- admissions
    let cycles = campus_db::admissions::list_cycles(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!cycles.is_empty());
    let candidates = campus_db::admissions::merit_candidates(&mut tx, tenant, cycles[0].id)
        .await
        .unwrap();
    assert!(!candidates.is_empty());
    let updates: Vec<(Uuid, i32, i32)> = candidates
        .iter()
        .enumerate()
        .map(|(index, candidate)| (candidate.id, index as i32 + 1, 5_000))
        .collect();
    let ranked = campus_db::admissions::apply_merit(&mut tx, tenant, cycles[0].id, &updates)
        .await
        .unwrap();
    assert_eq!(ranked as usize, updates.len());
    let (applicant_rows, applicant_total) =
        campus_db::admissions::list_applicants(&mut tx, tenant, cycles[0].id, None, None, 10, 0)
            .await
            .unwrap();
    assert!(applicant_total > 0);
    assert!(applicant_rows[0].merit_rank.is_some());
    let offer =
        campus_db::admissions::create_offer(&mut tx, tenant, applicant_rows[0].id, "general")
            .await
            .unwrap();
    assert_ne!(offer, Uuid::nil());
    let admitted =
        campus_db::admissions::confirm_admission(&mut tx, tenant, applicant_rows[0].id, None)
            .await
            .unwrap();
    assert_ne!(admitted, Uuid::nil());

    // ---------------------------------------------------------- seat matrix
    use campus_domain::admissions::{ReservationCategory, SeatMatrix};
    // The demo seed already configures a matrix for this cycle.
    let _initial = campus_db::admissions::get_seat_matrix(&mut tx, tenant, cycles[0].id)
        .await
        .unwrap();
    let matrix = SeatMatrix {
        total: 10,
        reserved: [(ReservationCategory::Sc, 3)].into(),
    };
    assert!(
        campus_db::admissions::save_seat_matrix(&mut tx, tenant, cycles[0].id, &matrix)
            .await
            .unwrap()
    );
    let loaded = campus_db::admissions::get_seat_matrix(&mut tx, tenant, cycles[0].id)
        .await
        .unwrap();
    assert_eq!(loaded.total, 10);
    assert_eq!(loaded.open_seats(), 7);
    let _usage = campus_db::admissions::seat_usage(&mut tx, tenant, cycles[0].id)
        .await
        .unwrap();
    // Reserved seats cannot exceed the total.
    let invalid = SeatMatrix {
        total: 2,
        reserved: [(ReservationCategory::Sc, 3)].into(),
    };
    assert!(
        campus_db::admissions::save_seat_matrix(&mut tx, tenant, cycles[0].id, &invalid)
            .await
            .is_err()
    );

    // ---------------------------------------------- application form fields
    let field_id = campus_db::admissions::save_application_field(
        &mut tx,
        tenant,
        None,
        "previous_school",
        "Previous school",
        "text",
        true,
        &[],
        1,
    )
    .await
    .unwrap();
    let active_fields = campus_db::admissions::list_application_fields(&mut tx, tenant, true)
        .await
        .unwrap();
    let configured = active_fields.iter().find(|f| f.id == field_id).unwrap();
    assert_eq!(configured.key, "previous_school");
    assert!(configured.required);
    // Keys are lowercase snake case.
    assert!(
        campus_db::admissions::save_application_field(
            &mut tx,
            tenant,
            None,
            "Bad Key",
            "Bad",
            "text",
            false,
            &[],
            0,
        )
        .await
        .is_err()
    );
    assert!(
        campus_db::admissions::set_application_field_active(&mut tx, tenant, field_id, false)
            .await
            .unwrap()
    );
    assert!(
        campus_db::admissions::list_application_fields(&mut tx, tenant, true)
            .await
            .unwrap()
            .iter()
            .all(|f| f.id != field_id)
    );
    // The upload credential is the exact application number and email.
    let applicant = &applicant_rows[0];
    assert!(
        campus_db::admissions::find_public_applicant(
            &mut tx,
            tenant,
            &applicant.application_no,
            &applicant.email,
        )
        .await
        .unwrap()
        .is_some()
    );
    assert!(
        campus_db::admissions::find_public_applicant(
            &mut tx,
            tenant,
            &applicant.application_no,
            "nobody@example.com",
        )
        .await
        .unwrap()
        .is_none()
    );

    // --------------------------------------------------------- question papers
    use campus_domain::question_papers::{
        DegreeLevel, PaperStatus, PaperUse, Semester, UsageStatus, can_mark_used,
        paper_reference_number, reference_prefix,
    };
    let _initial = campus_db::question_papers::settings(&mut tx, tenant)
        .await
        .unwrap();
    campus_db::question_papers::update_settings(&mut tx, tenant, "odd", true, admin.id)
        .await
        .unwrap();
    let qp_settings = campus_db::question_papers::settings(&mut tx, tenant)
        .await
        .unwrap();
    assert_eq!(qp_settings.current_semester, "odd");
    assert!(qp_settings.upload_permission);

    let qp_subjects = campus_db::academic::list_subjects(&mut tx, tenant)
        .await
        .unwrap();
    assert!(!qp_subjects.is_empty());
    let qp_subject = qp_subjects[0].id;
    let deadline = chrono::Utc::now().date_naive() + chrono::Duration::days(14);
    let needed_id = campus_db::question_papers::upsert_needed(
        &mut tx,
        tenant,
        qp_subject,
        true,
        Some(deadline),
    )
    .await
    .unwrap();
    let needed = campus_db::question_papers::list_needed(&mut tx, tenant, None, true)
        .await
        .unwrap();
    assert!(needed.iter().any(|row| row.needed_id == Some(needed_id)));

    // A department nominates three experts and locks the panel.
    let faculty = campus_db::question_papers::faculty_options(&mut tx, tenant, None)
        .await
        .unwrap();
    assert!(faculty.len() >= 3, "the demo seeds three faculty accounts");
    let experts = faculty
        .iter()
        .take(3)
        .map(|option| option.user_id)
        .collect::<Vec<_>>();
    campus_db::question_papers::set_experts(&mut tx, tenant, needed_id, &experts, "hob")
        .await
        .unwrap();
    assert_eq!(
        campus_db::question_papers::list_experts(&mut tx, tenant, needed_id)
            .await
            .unwrap()
            .len(),
        3
    );
    campus_db::question_papers::lock_experts(&mut tx, tenant, needed_id, "hob")
        .await
        .unwrap();

    // Reference numbers continue the shared sequence.
    let today = chrono::Utc::now().date_naive();
    let prefix = reference_prefix(today, Semester::Odd, DegreeLevel::Ug);
    let start = campus_db::question_papers::max_ref_sequence(&mut tx, tenant, &prefix)
        .await
        .unwrap();
    let ref_no = paper_reference_number(
        today,
        Semester::Odd,
        DegreeLevel::Ug,
        campus_domain::question_papers::FacultyType::Internal,
        start + 1,
    )
    .unwrap();
    let inserted = campus_db::question_papers::insert_assignments(
        &mut tx,
        tenant,
        &[campus_db::question_papers::NewPaper {
            ref_no: ref_no.clone(),
            subject_id: qp_subject,
            department_id: None,
            faculty_user_id: experts[0],
            deadline,
            semester: "odd".into(),
            degree_level: "ug".into(),
            paper_type: "internal".into(),
        }],
    )
    .await
    .unwrap();
    assert_eq!(inserted, 1);
    let (papers, paper_total) = campus_db::question_papers::list_papers(
        &mut tx,
        tenant,
        Some(experts[0]),
        None,
        None,
        None,
        None,
        Some(&ref_no),
        10,
        0,
    )
    .await
    .unwrap();
    assert_eq!(paper_total, 1);
    let paper_id = papers[0].id;

    // The assignee uploads, then marks it complete.
    campus_db::question_papers::save_paper_file(
        &mut tx,
        tenant,
        paper_id,
        experts[0],
        "tenant/question-papers/test.docx",
        "test.docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        2048,
    )
    .await
    .unwrap();
    // Somebody else cannot upload for them.
    assert!(
        campus_db::question_papers::save_paper_file(
            &mut tx,
            tenant,
            paper_id,
            experts[1],
            "tenant/question-papers/other.docx",
            "other.docx",
            "application/pdf",
            10,
        )
        .await
        .is_err()
    );
    campus_db::question_papers::mark_completed(&mut tx, tenant, paper_id, experts[0])
        .await
        .unwrap();
    let completed = campus_db::question_papers::get_paper(&mut tx, tenant, paper_id)
        .await
        .unwrap();
    assert_eq!(completed.status, "completed");
    assert!(PaperStatus::from_code(&completed.status).is_some());
    assert!(can_mark_used(PaperStatus::Completed, UsageStatus::Unused));

    // Scrutiny: the exam cell sends it to a board manager, who revises it.
    let managers = campus_db::question_papers::scrutiny_managers(&mut tx, tenant, None)
        .await
        .unwrap();
    assert!(!managers.is_empty());
    let scrutiny_id = campus_db::question_papers::assign_scrutiny(
        &mut tx,
        tenant,
        paper_id,
        managers[0].0,
        admin.id,
        Some("check unit distribution"),
    )
    .await
    .unwrap();
    campus_db::question_papers::save_scrutiny_file(
        &mut tx,
        tenant,
        scrutiny_id,
        managers[0].0,
        "tenant/scrutiny/revised.docx",
        "revised.docx",
        "application/pdf",
        4096,
        Some("second unit rewritten"),
    )
    .await
    .unwrap();
    campus_db::question_papers::complete_scrutiny(&mut tx, tenant, scrutiny_id, managers[0].0)
        .await
        .unwrap();
    let revised = campus_db::question_papers::get_paper(&mut tx, tenant, paper_id)
        .await
        .unwrap();
    assert_eq!(revised.status, "changes_completed");
    assert_eq!(revised.review, 2);

    // Marking used records the exam session exactly once.
    let paper_use = PaperUse {
        session: "Nov-Dec 2026".into(),
        semester: Semester::Odd,
        degree: DegreeLevel::Ug,
        regulation: "2023".into(),
    };
    paper_use.validate().unwrap();
    campus_db::question_papers::mark_used(
        &mut tx,
        tenant,
        paper_id,
        &paper_use.session,
        paper_use.semester.as_str(),
        paper_use.degree.as_str(),
        &paper_use.regulation,
        admin.id,
    )
    .await
    .unwrap();
    let used = campus_db::question_papers::get_paper(&mut tx, tenant, paper_id)
        .await
        .unwrap();
    assert_eq!(used.usage_status, "used");
    assert_eq!(used.used_session.as_deref(), Some("Nov-Dec 2026"));
    assert!(
        campus_db::question_papers::mark_used(
            &mut tx,
            tenant,
            paper_id,
            "Nov-Dec 2026",
            "odd",
            "ug",
            "2023",
            admin.id,
        )
        .await
        .is_err()
    );

    // Reports reflect the paper.
    let summary = campus_db::question_papers::status_summary(&mut tx, tenant, "odd")
        .await
        .unwrap();
    assert!(summary.used >= 1);
    assert!(summary.unused >= 0);
    let load = campus_db::question_papers::faculty_load(&mut tx, tenant, "odd")
        .await
        .unwrap();
    assert!(load.iter().any(|row| row.faculty_user_id == experts[0]));

    // ---------------------------------------------------------- accounting
    let asset =
        campus_db::accounting::create_head(&mut tx, tenant, "TEST-1000", "Test cash", "asset")
            .await
            .unwrap();
    let income =
        campus_db::accounting::create_head(&mut tx, tenant, "TEST-4000", "Test income", "income")
            .await
            .unwrap();
    let heads = campus_db::accounting::list_heads(&mut tx, tenant)
        .await
        .unwrap();
    assert!(heads.iter().any(|h| h.id == asset));
    let balanced = [
        campus_db::accounting::NewVoucherLine {
            account_head_id: asset,
            debit_minor: 25_000,
            credit_minor: 0,
            narration: None,
        },
        campus_db::accounting::NewVoucherLine {
            account_head_id: income,
            debit_minor: 0,
            credit_minor: 25_000,
            narration: None,
        },
    ];
    let admin_user = admin.id;
    let voucher = campus_db::accounting::post_voucher(
        &mut tx,
        tenant,
        chrono::NaiveDate::from_ymd_opt(2026, 1, 15).unwrap_or_default(),
        "Integration voucher",
        admin_user,
        &balanced,
    )
    .await
    .unwrap();
    assert_ne!(voucher, Uuid::nil());
    let unbalanced = [
        campus_db::accounting::NewVoucherLine {
            account_head_id: asset,
            debit_minor: 25_000,
            credit_minor: 0,
            narration: None,
        },
        campus_db::accounting::NewVoucherLine {
            account_head_id: income,
            debit_minor: 0,
            credit_minor: 10_000,
            narration: None,
        },
    ];
    assert!(
        campus_db::accounting::post_voucher(
            &mut tx,
            tenant,
            chrono::NaiveDate::from_ymd_opt(2026, 1, 15).unwrap_or_default(),
            "Unbalanced",
            admin_user,
            &unbalanced,
        )
        .await
        .is_err()
    );
    let vouchers = campus_db::accounting::list_vouchers(&mut tx, tenant, 50)
        .await
        .unwrap();
    assert!(vouchers.iter().any(|v| v.id == voucher));
    let trial = campus_db::accounting::trial_balance(&mut tx, tenant)
        .await
        .unwrap();
    let asset_line = trial.iter().find(|l| l.account_head_id == asset).unwrap();
    let income_line = trial.iter().find(|l| l.account_head_id == income).unwrap();
    assert_eq!(asset_line.debit_minor, 25_000);
    assert_eq!(income_line.credit_minor, 25_000);
    let debits: i64 = trial.iter().map(|l| l.debit_minor).sum();
    let credits: i64 = trial.iter().map(|l| l.credit_minor).sum();
    assert_eq!(debits, credits, "trial balance must balance");

    // -------------------------------------------------------- student leaves
    let leave = campus_db::leaves::request_student_leave(
        &mut tx,
        tenant,
        new_id,
        "medical",
        chrono::NaiveDate::from_ymd_opt(2026, 2, 2).unwrap_or_default(),
        chrono::NaiveDate::from_ymd_opt(2026, 2, 4).unwrap_or_default(),
        "Integration leave",
    )
    .await
    .unwrap();
    let leaves = campus_db::leaves::list_student_leaves(&mut tx, tenant, None, 20, 0)
        .await
        .unwrap();
    let filed = leaves.iter().find(|l| l.id == leave).unwrap();
    assert_eq!(filed.days, 3);
    assert_eq!(filed.status, "pending");
    assert!(
        campus_db::leaves::decide_student_leave(&mut tx, tenant, leave, true, admin.id)
            .await
            .unwrap()
    );
    let decided = campus_db::leaves::list_student_leaves(&mut tx, tenant, Some("approved"), 20, 0)
        .await
        .unwrap();
    assert!(decided.iter().any(|l| l.id == leave));
    // An invalid range is rejected.
    assert!(
        campus_db::leaves::request_student_leave(
            &mut tx,
            tenant,
            new_id,
            "medical",
            chrono::NaiveDate::from_ymd_opt(2026, 2, 5).unwrap_or_default(),
            chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap_or_default(),
            "Backwards",
        )
        .await
        .is_err()
    );

    // ------------------------------------------------------------------- lms
    let (course_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO lms_courses (institution_id, title)
         VALUES ($1, 'Integration course') RETURNING id",
    )
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let assignment = campus_db::lms::create_assignment(
        &mut tx,
        tenant,
        course_id,
        "Integration assignment",
        "Do the work",
        None,
        50,
    )
    .await
    .unwrap();
    let submission =
        campus_db::lms::submit_assignment(&mut tx, tenant, assignment, new_id, "My answer")
            .await
            .unwrap();
    assert!(
        campus_db::lms::grade_submission(&mut tx, tenant, submission, 40, "Good", admin.id)
            .await
            .unwrap()
    );
    // Marks above the assignment maximum are rejected.
    assert!(
        campus_db::lms::grade_submission(&mut tx, tenant, submission, 60, "Too high", admin.id)
            .await
            .is_err()
    );
    let graded = campus_db::lms::list_submissions(&mut tx, tenant, assignment)
        .await
        .unwrap();
    assert_eq!(graded[0].marks, Some(40));
    let discussion = campus_db::lms::create_discussion(
        &mut tx,
        tenant,
        course_id,
        "Integration thread",
        "Question?",
        admin.id,
    )
    .await
    .unwrap();
    let reply =
        campus_db::lms::reply_to_discussion(&mut tx, tenant, discussion, "Answer.", admin.id)
            .await
            .unwrap();
    let replies = campus_db::lms::list_discussion_replies(&mut tx, tenant, discussion)
        .await
        .unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].id, reply);
    let threads = campus_db::lms::list_discussions(&mut tx, tenant, Some(course_id), 20)
        .await
        .unwrap();
    assert!(threads.iter().any(|t| t.id == discussion && t.replies == 1));
    let quiz_questions = serde_json::json!([
        { "prompt": "2 + 2?", "options": ["3", "4", "5"], "correct": 1, "marks": 2 },
        { "prompt": "Capital of India?", "options": ["Mumbai", "Delhi"], "correct": 1, "marks": 1 }
    ]);
    let quiz = campus_db::lms::create_quiz(
        &mut tx,
        tenant,
        course_id,
        "Integration quiz",
        &quiz_questions,
        15,
        1,
    )
    .await
    .unwrap();
    // Questions without a valid answer key are rejected.
    assert!(
        campus_db::lms::create_quiz(
            &mut tx,
            tenant,
            course_id,
            "Bad quiz",
            &serde_json::json!([{ "prompt": "Q", "options": ["a"], "correct": 3 }]),
            10,
            1,
        )
        .await
        .is_err()
    );
    let attempt = campus_db::lms::start_quiz_attempt(&mut tx, tenant, quiz, new_id)
        .await
        .unwrap();
    // The answer key never leaves the server.
    let leaked = attempt
        .questions
        .as_array()
        .unwrap()
        .iter()
        .any(|q| q.get("correct").is_some());
    assert!(!leaked);
    let answers = serde_json::json!({ "0": 1, "1": 0 });
    let score =
        campus_db::lms::submit_quiz_attempt(&mut tx, tenant, attempt.attempt_id, new_id, &answers)
            .await
            .unwrap();
    assert_eq!(score, 2, "only the first answer is correct");
    // Resubmitting the same attempt is rejected.
    assert!(
        campus_db::lms::submit_quiz_attempt(&mut tx, tenant, attempt.attempt_id, new_id, &answers,)
            .await
            .is_err()
    );
    // The single allowed attempt was used.
    assert!(
        campus_db::lms::start_quiz_attempt(&mut tx, tenant, quiz, new_id)
            .await
            .is_err()
    );
    let quizzes = campus_db::lms::list_quizzes(&mut tx, tenant, Some(course_id), 20)
        .await
        .unwrap();
    assert!(
        quizzes
            .iter()
            .any(|q| q.id == quiz && q.question_count == 2 && q.attempts == 1)
    );
    let material = campus_db::lms::create_material(
        &mut tx,
        tenant,
        course_id,
        "Integration notes",
        "link",
        Some("https://example.com/notes"),
        None,
        admin.id,
    )
    .await
    .unwrap();
    // A link without a URL is rejected.
    assert!(
        campus_db::lms::create_material(
            &mut tx, tenant, course_id, "Bad link", "link", None, None, admin.id,
        )
        .await
        .is_err()
    );
    let materials = campus_db::lms::list_materials(&mut tx, tenant, Some(course_id), 20)
        .await
        .unwrap();
    assert!(materials.iter().any(|m| m.id == material));
    assert!(
        campus_db::lms::delete_material(&mut tx, tenant, material)
            .await
            .unwrap()
    );

    // ------------------------------------------------------ hostel outpasses
    let outpass = campus_db::hostel::request_outpass(
        &mut tx,
        tenant,
        new_id,
        "Family function",
        chrono::Utc::now(),
        chrono::Utc::now() + chrono::Duration::hours(6),
    )
    .await
    .unwrap();
    let pending = campus_db::hostel::list_outpasses(&mut tx, tenant, Some("pending"), 20)
        .await
        .unwrap();
    assert!(pending.iter().any(|o| o.id == outpass));
    assert!(
        campus_db::hostel::decide_outpass(&mut tx, tenant, outpass, true, admin.id)
            .await
            .unwrap()
    );
    // A backwards range is rejected.
    assert!(
        campus_db::hostel::request_outpass(
            &mut tx,
            tenant,
            new_id,
            "Backwards",
            chrono::Utc::now(),
            chrono::Utc::now() - chrono::Duration::hours(1),
        )
        .await
        .is_err()
    );

    // ------------------------------------------------------------------ mess
    let mess_plan =
        campus_db::hostel::create_mess_plan(&mut tx, tenant, "Integration mess", 250_000)
            .await
            .unwrap();
    let plans = campus_db::hostel::list_mess_plans(&mut tx, tenant)
        .await
        .unwrap();
    assert!(plans.iter().any(|p| p.id == mess_plan));
    let subscription = campus_db::hostel::subscribe_mess(
        &mut tx,
        tenant,
        new_id,
        mess_plan,
        chrono::Utc::now().date_naive(),
    )
    .await
    .unwrap();
    // A second active subscription for the same student is a conflict.
    assert!(
        campus_db::hostel::subscribe_mess(
            &mut tx,
            tenant,
            new_id,
            mess_plan,
            chrono::Utc::now().date_naive(),
        )
        .await
        .is_err()
    );
    let subscriptions = campus_db::hostel::list_mess_subscriptions(&mut tx, tenant, 20)
        .await
        .unwrap();
    assert!(
        subscriptions
            .iter()
            .any(|s| s.id == subscription && s.status == "active")
    );
    assert!(
        campus_db::hostel::cancel_mess_subscription(
            &mut tx,
            tenant,
            subscription,
            chrono::Utc::now().date_naive(),
        )
        .await
        .unwrap()
    );
    // Cancelled subscriptions cannot be cancelled twice.
    assert!(
        !campus_db::hostel::cancel_mess_subscription(
            &mut tx,
            tenant,
            subscription,
            chrono::Utc::now().date_naive(),
        )
        .await
        .unwrap()
    );

    // ------------------------------------------------------------ fleet
    let vehicle = campus_db::transport::create_vehicle(
        &mut tx,
        tenant,
        "KA-01-IT-9999",
        42,
        Some("Test bus"),
    )
    .await
    .unwrap();
    let vehicles = campus_db::transport::list_vehicles(&mut tx, tenant)
        .await
        .unwrap();
    assert!(vehicles.iter().any(|v| v.id == vehicle && v.capacity == 42));
    // The registration number is unique per institution. The failed insert
    // aborts the transaction, so it runs inside a savepoint.
    sqlx::query("SAVEPOINT fleet_duplicate")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        campus_db::transport::create_vehicle(&mut tx, tenant, "KA-01-IT-9999", 10, None)
            .await
            .is_err()
    );
    sqlx::query("ROLLBACK TO SAVEPOINT fleet_duplicate")
        .execute(&mut *tx)
        .await
        .unwrap();
    let driver = campus_db::transport::create_driver(
        &mut tx,
        tenant,
        "Integration Driver",
        Some("9999988888"),
        "DL-IT-0001",
    )
    .await
    .unwrap();
    let drivers = campus_db::transport::list_drivers(&mut tx, tenant)
        .await
        .unwrap();
    assert!(
        drivers
            .iter()
            .any(|d| d.id == driver && d.license_no == "DL-IT-0001")
    );

    // ---------------------------------------------------------------- hr
    let staff_rows = campus_db::hr::list_staff(&mut tx, tenant, 5).await.unwrap();
    assert!(!staff_rows.is_empty());
    let leave_type =
        campus_db::hr::create_leave_type(&mut tx, tenant, "Integration leave", "ITL", 12, true)
            .await
            .unwrap();
    let types = campus_db::hr::list_leave_types(&mut tx, tenant)
        .await
        .unwrap();
    assert!(types.iter().any(|t| t.id == leave_type));
    let staff_leave = campus_db::hr::request_staff_leave(
        &mut tx,
        tenant,
        staff_rows[0].id,
        leave_type,
        chrono::NaiveDate::from_ymd_opt(2026, 3, 2).unwrap_or_default(),
        chrono::NaiveDate::from_ymd_opt(2026, 3, 4).unwrap_or_default(),
        "Integration staff leave",
    )
    .await
    .unwrap();
    let leaves = campus_db::hr::list_staff_leaves(&mut tx, tenant, Some("pending"), 20)
        .await
        .unwrap();
    assert!(leaves.iter().any(|l| l.id == staff_leave && l.days == 3));
    assert!(
        campus_db::hr::decide_staff_leave(&mut tx, tenant, staff_leave, true, admin.id)
            .await
            .unwrap()
    );
    let attendance_day = chrono::NaiveDate::from_ymd_opt(2026, 3, 2).unwrap_or_default();
    let marked = campus_db::hr::mark_staff_attendance(
        &mut tx,
        tenant,
        staff_rows[0].id,
        attendance_day,
        "present",
    )
    .await
    .unwrap();
    // Marking the same day again updates instead of duplicating.
    let remarked = campus_db::hr::mark_staff_attendance(
        &mut tx,
        tenant,
        staff_rows[0].id,
        attendance_day,
        "half_day",
    )
    .await
    .unwrap();
    assert_eq!(marked, remarked);
    let attendance = campus_db::hr::list_staff_attendance(&mut tx, tenant, attendance_day)
        .await
        .unwrap();
    assert!(
        attendance
            .iter()
            .any(|a| a.id == marked && a.status == "half_day")
    );
    // The approved 3-day leave shows in the balance (quota 12).
    let balances = campus_db::hr::leave_balances(&mut tx, tenant, Some(staff_rows[0].id))
        .await
        .unwrap();
    let balance = balances
        .iter()
        .find(|b| b.leave_type_id == leave_type)
        .unwrap();
    assert_eq!(balance.annual_quota, 12);
    assert_eq!(balance.approved_days, 3);
    assert_eq!(balance.remaining, 9);
    // A small quota is enforced across pending and approved requests.
    let small_type =
        campus_db::hr::create_leave_type(&mut tx, tenant, "Small quota", "SMQ", 2, true)
            .await
            .unwrap();
    campus_db::hr::request_staff_leave(
        &mut tx,
        tenant,
        staff_rows[0].id,
        small_type,
        chrono::NaiveDate::from_ymd_opt(2026, 4, 1).unwrap_or_default(),
        chrono::NaiveDate::from_ymd_opt(2026, 4, 2).unwrap_or_default(),
        "Two days",
    )
    .await
    .unwrap();
    assert!(
        campus_db::hr::request_staff_leave(
            &mut tx,
            tenant,
            staff_rows[0].id,
            small_type,
            chrono::NaiveDate::from_ymd_opt(2026, 4, 5).unwrap_or_default(),
            chrono::NaiveDate::from_ymd_opt(2026, 4, 5).unwrap_or_default(),
            "One more",
        )
        .await
        .is_err()
    );
    // Quota 0 means unlimited.
    let unlimited_type =
        campus_db::hr::create_leave_type(&mut tx, tenant, "Unlimited", "UNL", 0, false)
            .await
            .unwrap();
    campus_db::hr::request_staff_leave(
        &mut tx,
        tenant,
        staff_rows[0].id,
        unlimited_type,
        chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap_or_default(),
        chrono::NaiveDate::from_ymd_opt(2026, 5, 10).unwrap_or_default(),
        "Long leave",
    )
    .await
    .unwrap();

    // ------------------------------------------------------ event registrations
    let (event_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO events (institution_id, title, starts_at, ends_at, venue)
         VALUES ($1, 'Integration event', now() + interval '1 day', now() + interval '1 day 2 hours', 'Hall')
         RETURNING id",
    )
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let registration = campus_db::operations::register_event(&mut tx, tenant, event_id, admin.id)
        .await
        .unwrap();
    // Registering twice is idempotent.
    let again = campus_db::operations::register_event(&mut tx, tenant, event_id, admin.id)
        .await
        .unwrap();
    assert_eq!(registration, again);
    let roster =
        campus_db::operations::list_event_registrations(&mut tx, tenant, Some(event_id), None, 50)
            .await
            .unwrap();
    assert_eq!(roster.len(), 1);
    assert!(
        campus_db::operations::mark_event_attended(&mut tx, tenant, registration, true)
            .await
            .unwrap()
    );
    // An attended registration cannot be cancelled.
    assert!(
        !campus_db::operations::unregister_event(&mut tx, tenant, event_id, admin.id)
            .await
            .unwrap()
    );
    assert!(
        campus_db::operations::mark_event_attended(&mut tx, tenant, registration, false)
            .await
            .unwrap()
    );
    assert!(
        campus_db::operations::unregister_event(&mut tx, tenant, event_id, admin.id)
            .await
            .unwrap()
    );

    // ------------------------------------------------------------ inventory
    let inventory_item = campus_db::inventory::create_item(
        &mut tx,
        tenant,
        "IT-001",
        "Integration item",
        Some("consumable"),
        "pcs",
        5,
        1_200,
    )
    .await
    .unwrap();
    let initial = campus_db::inventory::list_stock(&mut tx, tenant, false, 100)
        .await
        .unwrap();
    assert!(
        initial
            .iter()
            .any(|s| s.item_id == inventory_item && s.quantity == 0)
    );
    let after_receipt = campus_db::inventory::record_movement(
        &mut tx,
        tenant,
        inventory_item,
        "receipt",
        10,
        "main",
        Some("PO-1"),
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(after_receipt, 10);
    let after_issue = campus_db::inventory::record_movement(
        &mut tx,
        tenant,
        inventory_item,
        "issue",
        4,
        "main",
        None,
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(after_issue, 6);
    // Issuing more than is available fails and leaves the stock untouched.
    assert!(
        campus_db::inventory::record_movement(
            &mut tx,
            tenant,
            inventory_item,
            "issue",
            7,
            "main",
            None,
            admin.id,
        )
        .await
        .is_err()
    );
    let after_adjustment = campus_db::inventory::record_movement(
        &mut tx,
        tenant,
        inventory_item,
        "adjustment",
        -1,
        "main",
        Some("stock count"),
        admin.id,
    )
    .await
    .unwrap();
    assert_eq!(after_adjustment, 5);
    // At the reorder level it appears in the low-stock filter.
    let low = campus_db::inventory::list_stock(&mut tx, tenant, true, 100)
        .await
        .unwrap();
    assert!(low.iter().any(|s| s.item_id == inventory_item));
    let movements = campus_db::inventory::list_movements(&mut tx, tenant, Some(inventory_item), 20)
        .await
        .unwrap();
    assert_eq!(movements.len(), 3);

    // --------------------------------------------------- notification templates
    let template = campus_db::notifications::create_template(
        &mut tx,
        tenant,
        "welcome",
        "in_app",
        "en",
        "Welcome {{name}}",
        "Hello {{name}}, your account is ready.",
    )
    .await
    .unwrap();
    let templates = campus_db::notifications::list_templates(&mut tx, tenant, 50)
        .await
        .unwrap();
    assert!(templates.iter().any(|t| t.id == template));
    let vars = [("name".to_string(), "Aarav".to_string())]
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    let (channel, subject, body) =
        campus_db::notifications::render_template(&mut tx, tenant, template, &vars)
            .await
            .unwrap();
    assert_eq!(channel, "in_app");
    assert_eq!(subject, "Welcome Aarav");
    assert_eq!(body, "Hello Aarav, your account is ready.");
    assert!(
        campus_db::notifications::set_template_active(&mut tx, tenant, template, false)
            .await
            .unwrap()
    );
    // Inactive templates cannot be rendered.
    assert!(
        campus_db::notifications::render_template(&mut tx, tenant, template, &vars)
            .await
            .is_err()
    );
    assert!(
        campus_db::notifications::delete_template(&mut tx, tenant, template)
            .await
            .unwrap()
    );

    // ------------------------------------------------------ report runs
    let admin_user = admin.id;
    let run = campus_db::reports::record_run(&mut tx, tenant, "students", "csv", 42, admin_user)
        .await
        .unwrap();
    let runs = campus_db::reports::list_runs(&mut tx, tenant, 10)
        .await
        .unwrap();
    let recorded = runs.iter().find(|r| r.id == run).unwrap();
    assert_eq!(recorded.module.as_deref(), Some("students"));
    assert_eq!(recorded.format, "csv");
    assert_eq!(recorded.row_count, Some(42));
    assert_eq!(recorded.status, "ready");

    // ----------------------------------------------------- password resets
    let token_hash = b"integration-reset-token-hash";
    let reset = campus_db::auth::store_password_reset_token(
        &mut tx,
        tenant,
        admin.id,
        token_hash,
        chrono::Utc::now() + chrono::Duration::minutes(30),
    )
    .await
    .unwrap();
    assert_ne!(reset, Uuid::nil());
    let institution = campus_db::auth::password_reset_institution(&mut tx, token_hash)
        .await
        .unwrap();
    assert_eq!(institution, Some(tenant));
    let consumed = campus_db::auth::consume_password_reset_token(&mut tx, token_hash)
        .await
        .unwrap();
    assert_eq!(consumed, Some(admin.id));
    // A token works once.
    assert_eq!(
        campus_db::auth::consume_password_reset_token(&mut tx, token_hash)
            .await
            .unwrap(),
        None
    );
    // Expired tokens are not resolvable.
    let expired_hash = b"integration-expired-hash";
    campus_db::auth::store_password_reset_token(
        &mut tx,
        tenant,
        admin.id,
        expired_hash,
        chrono::Utc::now() - chrono::Duration::minutes(5),
    )
    .await
    .unwrap();
    assert_eq!(
        campus_db::auth::password_reset_institution(&mut tx, expired_hash)
            .await
            .unwrap(),
        None
    );

    // ------------------------------------------------------ exam configuration
    let scale = campus_db::exams::create_grading_scale(
        &mut tx,
        tenant,
        "Integration scale",
        &[
            campus_db::exams::GradeBand {
                grade: "A".into(),
                min_bp: 8_000,
                max_bp: 10_000,
            },
            campus_db::exams::GradeBand {
                grade: "F".into(),
                min_bp: 0,
                max_bp: 7_999,
            },
        ],
        true,
    )
    .await
    .unwrap();
    let scales = campus_db::exams::list_grading_scales(&mut tx, tenant)
        .await
        .unwrap();
    assert!(scales.iter().any(|s| s.id == scale && s.is_default));
    // Overlapping bands are rejected before touching the database.
    assert!(
        campus_db::exams::create_grading_scale(
            &mut tx,
            tenant,
            "Overlapping",
            &[
                campus_db::exams::GradeBand {
                    grade: "A".into(),
                    min_bp: 5_000,
                    max_bp: 9_000
                },
                campus_db::exams::GradeBand {
                    grade: "B".into(),
                    min_bp: 8_000,
                    max_bp: 10_000
                },
            ],
            false,
        )
        .await
        .is_err()
    );
    let scheme = campus_db::exams::create_exam_scheme(
        &mut tx,
        tenant,
        "Integration scheme",
        None,
        None,
        &[
            serde_json::json!({ "name": "Internal", "weight_bp": 3_000 }),
            serde_json::json!({ "name": "External", "weight_bp": 7_000 }),
        ],
        Some(scale),
        4_000,
    )
    .await
    .unwrap();
    let schemes = campus_db::exams::list_exam_schemes(&mut tx, tenant)
        .await
        .unwrap();
    assert!(schemes.iter().any(|s| s.id == scheme && s.is_active));
    // Component weights must total 100%.
    assert!(
        campus_db::exams::create_exam_scheme(
            &mut tx,
            tenant,
            "Bad weights",
            None,
            None,
            &[serde_json::json!({ "name": "Internal", "weight_bp": 2_000 })],
            None,
            4_000,
        )
        .await
        .is_err()
    );
    assert!(
        campus_db::exams::set_exam_scheme_active(&mut tx, tenant, scheme, false)
            .await
            .unwrap()
    );

    // ------------------------------------------------------- revaluations
    let (result_course,): (Uuid,) = sqlx::query_as(
        "WITH r AS (
             INSERT INTO results (institution_id, student_id, term_id)
             VALUES ($1, $2, (SELECT id FROM terms WHERE institution_id = $1 LIMIT 1))
             RETURNING id
         )
         INSERT INTO result_courses
           (institution_id, result_id, subject_id, credits, grade, points, percentage_bp, is_pass)
         SELECT $1, r.id, (SELECT id FROM subjects WHERE institution_id = $1 LIMIT 1),
                3, 'C', 5, 5500, true
         FROM r
         RETURNING id",
    )
    .bind(tenant)
    .bind(new_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let courses = campus_db::exams::list_result_courses(&mut tx, tenant, Some(new_id), 10)
        .await
        .unwrap();
    assert!(courses.iter().any(|c| c.id == result_course));
    let revaluation = campus_db::exams::request_revaluation(
        &mut tx,
        tenant,
        result_course,
        new_id,
        "Recount requested",
        500,
    )
    .await
    .unwrap();
    // A second open request for the same subject is refused.
    assert!(
        campus_db::exams::request_revaluation(
            &mut tx,
            tenant,
            result_course,
            new_id,
            "Again",
            500,
        )
        .await
        .is_err()
    );
    let open = campus_db::exams::list_revaluations(&mut tx, tenant, Some("requested"), 10)
        .await
        .unwrap();
    assert!(
        open.iter()
            .any(|r| r.id == revaluation && r.original_bp == Some(5_500))
    );
    // Revising updates the result course.
    assert!(
        campus_db::exams::resolve_revaluation(&mut tx, tenant, revaluation, true, Some(7_200))
            .await
            .unwrap()
    );
    let (percentage, pass): (i32, bool) = sqlx::query_as(
        "SELECT percentage_bp, is_pass FROM result_courses
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(result_course)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(percentage, 7_200);
    assert!(pass);
    // A resolved request cannot be resolved again.
    assert!(
        campus_db::exams::resolve_revaluation(&mut tx, tenant, revaluation, false, None)
            .await
            .is_err()
    );

    // --------------------------------------------------------- attachments
    let attachment = campus_db::attachments::insert_attachment(
        &mut tx,
        tenant,
        "student",
        new_id,
        "id-card.pdf",
        "test/student/id-card.pdf",
        "application/pdf",
        1_024,
        Some("checksum"),
        admin.id,
    )
    .await
    .unwrap();
    let attachments = campus_db::attachments::list_attachments(&mut tx, tenant, "student", new_id)
        .await
        .unwrap();
    assert!(
        attachments
            .iter()
            .any(|a| a.id == attachment && a.file_name == "id-card.pdf")
    );
    let fetched = campus_db::attachments::get_attachment(&mut tx, tenant, attachment)
        .await
        .unwrap();
    assert_eq!(fetched.unwrap().size_bytes, 1_024);

    // ------------------------------------------------- applicant documents
    let applicant = applicant_rows[0].id;
    let applicant_doc = campus_db::admissions::insert_applicant_document(
        &mut tx,
        tenant,
        applicant,
        "offer_letter",
        "offer.pdf",
        "test/applicant/offer.pdf",
        "application/pdf",
        2_048,
        Some("Generated offer letter"),
    )
    .await
    .unwrap();
    let applicant_docs =
        campus_db::admissions::list_applicant_documents(&mut tx, tenant, applicant)
            .await
            .unwrap();
    assert!(
        applicant_docs
            .iter()
            .any(|d| d.id == applicant_doc && d.status == "pending")
    );
    assert!(
        campus_db::admissions::set_applicant_document_status(
            &mut tx,
            tenant,
            applicant_doc,
            "verified",
            Some("Checked"),
            admin.id,
        )
        .await
        .unwrap()
    );
    let verified = campus_db::admissions::get_applicant_document(&mut tx, tenant, applicant_doc)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(verified.status, "verified");
    assert_eq!(verified.notes.as_deref(), Some("Checked"));

    // --------------------------------------------------------- idempotency
    let idem_key = "it-idempotency-key-1";
    assert_eq!(
        campus_db::idempotency::claim(&mut tx, tenant, Some(admin.id), idem_key)
            .await
            .unwrap(),
        campus_db::idempotency::Claim::Fresh
    );
    // While the first request holds the key it is in flight.
    assert_eq!(
        campus_db::idempotency::claim(&mut tx, tenant, Some(admin.id), idem_key)
            .await
            .unwrap(),
        campus_db::idempotency::Claim::InFlight
    );
    let response = serde_json::json!({ "application_no": "APP-IT-1" });
    campus_db::idempotency::complete(&mut tx, tenant, idem_key, &response)
        .await
        .unwrap();
    assert_eq!(
        campus_db::idempotency::claim(&mut tx, tenant, Some(admin.id), idem_key)
            .await
            .unwrap(),
        campus_db::idempotency::Claim::Replay(response)
    );
    // Another institution cannot reuse the key.
    assert!(
        campus_db::idempotency::claim(&mut tx, Uuid::new_v4(), None, idem_key)
            .await
            .is_err()
    );
    // Too-short keys are rejected.
    assert!(
        campus_db::idempotency::claim(&mut tx, tenant, None, "short")
            .await
            .is_err()
    );

    // ------------------------------------------------ cross-tenant isolation
    // A second institution with its own student. RLS must hide it from the
    // demo tenant even when a query names the other institution explicitly.
    let other_tenant = Uuid::new_v4();
    let mut other_tx = db.begin_tenant(other_tenant).await.unwrap();
    sqlx::query("INSERT INTO institutions (id, slug, name) VALUES ($1, $2, 'Other Institute')")
        .bind(other_tenant)
        .bind(format!("other-{other_tenant}"))
        .execute(&mut *other_tx)
        .await
        .unwrap();
    let other_student = campus_db::students::create_student(
        &mut other_tx,
        other_tenant,
        &campus_db::students::NewStudent {
            full_name: "Other Tenant Student",
            admission_number: "OTHER-0001",
            roll_number: None,
            email: None,
            phone: None,
            date_of_birth: None,
            gender: None,
            category: "general",
            program_id: None,
            batch_id: None,
            section_id: None,
            admitted_on: chrono::Utc::now().date_naive(),
            guardian_name: "Other Guardian",
            guardian_phone: "9999999999",
        },
    )
    .await
    .unwrap();
    let filter = campus_db::students::StudentFilter {
        query: Some("OTHER-0001".into()),
        status: None,
        program_id: None,
        section_id: None,
        batch_id: None,
    };
    let (leaked, _) = campus_db::students::list_students(&mut tx, tenant, &filter, 20, 0, false)
        .await
        .unwrap();
    assert!(leaked.is_empty(), "RLS must hide other tenants' students");
    assert!(
        campus_db::students::get_student(&mut tx, tenant, other_student)
            .await
            .unwrap()
            .is_none(),
        "a direct id lookup must not cross tenants"
    );
    let (forced, _) = campus_db::students::list_students(
        &mut tx,
        other_tenant,
        &campus_db::students::StudentFilter::default(),
        20,
        0,
        false,
    )
    .await
    .unwrap();
    assert!(
        forced.is_empty(),
        "naming another institution cannot bypass RLS"
    );
    other_tx.rollback().await.unwrap();

    // -------------------------------------------------------------- privacy
    let consent_a = campus_db::privacy::record_consent(
        &mut tx,
        tenant,
        new_id,
        "communication",
        true,
        Some("opt in"),
        admin.id,
    )
    .await
    .unwrap();
    let consent_b = campus_db::privacy::record_consent(
        &mut tx,
        tenant,
        new_id,
        "communication",
        false,
        Some("opt out"),
        admin.id,
    )
    .await
    .unwrap();
    assert_ne!(consent_a, consent_b);
    // Only the latest consent per purpose is effective.
    let consents = campus_db::privacy::list_consents(&mut tx, tenant, new_id)
        .await
        .unwrap();
    let communication = consents
        .iter()
        .find(|c| c.purpose == "communication")
        .unwrap();
    assert_eq!(communication.id, consent_b);
    assert!(!communication.granted);
    // The personal-data export includes the profile and consents.
    let export = campus_db::privacy::export_student_data(&mut tx, tenant, new_id)
        .await
        .unwrap();
    assert!(export.get("student").is_some());
    assert!(export.get("consents").is_some());
    assert!(export.get("fee_invoices").is_some());
    // Retention: a short window is refused; a long one purges old soft deletes.
    let disposable = campus_db::students::create_student(
        &mut tx,
        tenant,
        &campus_db::students::NewStudent {
            full_name: "Disposable Student",
            admission_number: "DISP-0001",
            roll_number: None,
            email: None,
            phone: None,
            date_of_birth: None,
            gender: None,
            category: "general",
            program_id: None,
            batch_id: None,
            section_id: None,
            admitted_on: chrono::Utc::now().date_naive(),
            guardian_name: "Guardian",
            guardian_phone: "9999999999",
        },
    )
    .await
    .unwrap();
    campus_db::students::soft_delete_student(&mut tx, tenant, disposable)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE students SET deleted_at = now() - interval '400 days'
         WHERE institution_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(disposable)
    .execute(&mut *tx)
    .await
    .unwrap();
    assert!(
        campus_db::privacy::purge_soft_deleted_students(&mut tx, tenant, 10)
            .await
            .is_err()
    );
    let purged = campus_db::privacy::purge_soft_deleted_students(&mut tx, tenant, 365)
        .await
        .unwrap();
    assert!(purged >= 1);

    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn seed_is_idempotent() {
    let Some((db, first)) = setup().await else {
        eprintln!("DATABASE_URL not set; skipping Postgres integration test");
        return;
    };
    let mut conn = db.pool().acquire().await.unwrap();
    let second = campus_db::seed::ensure_demo_data(&mut conn).await.unwrap();
    assert_eq!(first.institution_id, second.institution_id);
    assert_eq!(first.students, second.students);
    let (institutions,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM institutions WHERE slug = 'campusrs-demo'")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(institutions, 1);
}
