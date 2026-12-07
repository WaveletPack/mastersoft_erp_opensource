-- M2 operations: HR/payroll, library, hostel, transport, inventory, events,
-- helpdesk and alumni.

CREATE TABLE staff (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid REFERENCES users(id) ON DELETE SET NULL,
    campus_id      uuid REFERENCES campuses(id) ON DELETE SET NULL,
    department_id  uuid REFERENCES departments(id) ON DELETE SET NULL,
    employee_no    text NOT NULL,
    designation    text NOT NULL,
    employment_type text NOT NULL DEFAULT 'full_time'
                   CHECK (employment_type IN ('full_time','part_time','contract','visiting')),
    joining_date   date NOT NULL,
    relieving_date date,
    status         text NOT NULL DEFAULT 'active'
                   CHECK (status IN ('probation','active','on_leave','resigned','retired','terminated')),
    qualification  text,
    phone          text,
    pan_encrypted  bytea,
    bank_details_encrypted bytea,
    pf_number      text,
    esi_number     text,
    metadata       jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, employee_no)
);
CREATE INDEX staff_institution_idx ON staff (institution_id, status);
CREATE INDEX staff_department_idx ON staff (institution_id, department_id);

CREATE TABLE leave_types (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    code           text NOT NULL,
    annual_quota   integer NOT NULL DEFAULT 0 CHECK (annual_quota >= 0),
    is_paid        boolean NOT NULL DEFAULT true,
    carry_forward  boolean NOT NULL DEFAULT false,
    UNIQUE (institution_id, code)
);

CREATE TABLE leave_requests (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    staff_id       uuid NOT NULL REFERENCES staff(id) ON DELETE CASCADE,
    leave_type_id  uuid NOT NULL REFERENCES leave_types(id) ON DELETE RESTRICT,
    from_date      date NOT NULL,
    to_date        date NOT NULL,
    days           integer NOT NULL CHECK (days > 0),
    reason         text NOT NULL,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected','cancelled')),
    approved_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    decided_at     timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    CHECK (to_date >= from_date)
);
CREATE INDEX leave_requests_staff_idx ON leave_requests (institution_id, staff_id, status);

CREATE TABLE staff_attendance (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    staff_id       uuid NOT NULL REFERENCES staff(id) ON DELETE CASCADE,
    attendance_date date NOT NULL,
    status         text NOT NULL DEFAULT 'present' CHECK (status IN ('present','absent','half_day','leave','holiday','od')),
    check_in       time,
    check_out      time,
    source         text NOT NULL DEFAULT 'manual',
    UNIQUE (staff_id, attendance_date)
);
CREATE INDEX staff_attendance_date_idx ON staff_attendance (institution_id, attendance_date);

CREATE TABLE salary_structures (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    staff_id       uuid NOT NULL REFERENCES staff(id) ON DELETE CASCADE,
    name           text NOT NULL DEFAULT 'Default',
    earnings       jsonb NOT NULL DEFAULT '[]'::jsonb,
    deductions     jsonb NOT NULL DEFAULT '[]'::jsonb,
    effective_from date NOT NULL,
    effective_to   date,
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX salary_structures_staff_idx ON salary_structures (institution_id, staff_id) WHERE is_active;

CREATE TABLE statutory_rules (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    config         jsonb NOT NULL,
    effective_from date NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE payroll_runs (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    period_start   date NOT NULL,
    period_end     date NOT NULL,
    pay_date       date NOT NULL,
    status         text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','processing','approved','paid','cancelled')),
    totals         jsonb NOT NULL DEFAULT '{}'::jsonb,
    processed_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    processed_at   timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, period_start, period_end)
);

CREATE TABLE payslips (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    payroll_run_id uuid NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    staff_id       uuid NOT NULL REFERENCES staff(id) ON DELETE CASCADE,
    gross_minor    bigint NOT NULL,
    total_deductions_minor bigint NOT NULL,
    net_minor      bigint NOT NULL,
    breakdown      jsonb NOT NULL DEFAULT '{}'::jsonb,
    status         text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','approved','paid')),
    paid_at        timestamptz,
    UNIQUE (payroll_run_id, staff_id)
);
CREATE INDEX payslips_staff_idx ON payslips (institution_id, staff_id);

-- ------------------------------------------------------------------- library
CREATE TABLE library_books (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    isbn           text,
    title          text NOT NULL,
    author         text NOT NULL DEFAULT '',
    publisher      text,
    edition        text,
    published_year integer,
    category       text,
    metadata       jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX library_books_title_idx ON library_books (institution_id, lower(title));
CREATE INDEX library_books_isbn_idx ON library_books (institution_id, isbn);

CREATE TABLE library_copies (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    book_id        uuid NOT NULL REFERENCES library_books(id) ON DELETE CASCADE,
    barcode        text NOT NULL,
    accession_no   text NOT NULL,
    status         text NOT NULL DEFAULT 'available'
                   CHECK (status IN ('available','issued','reserved','lost','damaged','withdrawn')),
    condition      text NOT NULL DEFAULT 'good',
    acquired_on    date,
    price_minor    bigint NOT NULL DEFAULT 0,
    UNIQUE (institution_id, barcode),
    UNIQUE (institution_id, accession_no)
);
CREATE INDEX library_copies_book_idx ON library_copies (institution_id, book_id, status);

CREATE TABLE library_members (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    member_type    text NOT NULL DEFAULT 'student' CHECK (member_type IN ('student','staff','external')),
    card_no        text NOT NULL,
    status         text NOT NULL DEFAULT 'active' CHECK (status IN ('active','suspended','expired')),
    valid_from     date NOT NULL DEFAULT CURRENT_DATE,
    valid_to       date,
    UNIQUE (institution_id, card_no),
    UNIQUE (institution_id, user_id)
);

CREATE TABLE library_loans (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    copy_id        uuid NOT NULL REFERENCES library_copies(id) ON DELETE RESTRICT,
    member_id      uuid NOT NULL REFERENCES library_members(id) ON DELETE RESTRICT,
    issued_on      date NOT NULL DEFAULT CURRENT_DATE,
    due_on         date NOT NULL,
    returned_on    date,
    fine_minor     bigint NOT NULL DEFAULT 0,
    fine_paid_minor bigint NOT NULL DEFAULT 0,
    renewal_count  integer NOT NULL DEFAULT 0,
    issued_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    returned_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    status         text NOT NULL DEFAULT 'issued' CHECK (status IN ('issued','returned','overdue','lost')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX library_loans_member_idx ON library_loans (institution_id, member_id, status);
CREATE INDEX library_loans_due_idx ON library_loans (institution_id, due_on) WHERE status = 'issued';

CREATE TABLE library_reservations (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    book_id        uuid NOT NULL REFERENCES library_books(id) ON DELETE CASCADE,
    member_id      uuid NOT NULL REFERENCES library_members(id) ON DELETE CASCADE,
    queued_at      timestamptz NOT NULL DEFAULT now(),
    priority       integer NOT NULL DEFAULT 0,
    status         text NOT NULL DEFAULT 'waiting' CHECK (status IN ('waiting','ready','fulfilled','cancelled','expired')),
    expires_at     timestamptz
);
CREATE INDEX library_reservations_queue_idx ON library_reservations (institution_id, book_id, status, queued_at);

-- -------------------------------------------------------------------- hostel
CREATE TABLE hostel_buildings (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    campus_id      uuid REFERENCES campuses(id) ON DELETE SET NULL,
    name           text NOT NULL,
    code           text NOT NULL,
    gender         text NOT NULL DEFAULT 'mixed' CHECK (gender IN ('male','female','mixed')),
    warden_staff_id uuid REFERENCES staff(id) ON DELETE SET NULL,
    UNIQUE (institution_id, code)
);

CREATE TABLE hostel_rooms (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    building_id    uuid NOT NULL REFERENCES hostel_buildings(id) ON DELETE CASCADE,
    room_number    text NOT NULL,
    floor          smallint NOT NULL DEFAULT 0,
    capacity       smallint NOT NULL CHECK (capacity > 0),
    room_type      text NOT NULL DEFAULT 'shared',
    fee_minor      bigint NOT NULL DEFAULT 0,
    UNIQUE (institution_id, building_id, room_number)
);

CREATE TABLE hostel_beds (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    room_id        uuid NOT NULL REFERENCES hostel_rooms(id) ON DELETE CASCADE,
    bed_label      text NOT NULL,
    status         text NOT NULL DEFAULT 'vacant' CHECK (status IN ('vacant','occupied','maintenance')),
    UNIQUE (room_id, bed_label)
);

CREATE TABLE hostel_allotments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    bed_id         uuid NOT NULL REFERENCES hostel_beds(id) ON DELETE RESTRICT,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    allotted_on    date NOT NULL DEFAULT CURRENT_DATE,
    vacated_on     date,
    status         text NOT NULL DEFAULT 'active' CHECK (status IN ('active','vacated','cancelled')),
    invoice_id     uuid REFERENCES fee_invoices(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX hostel_allotments_student_idx ON hostel_allotments (institution_id, student_id, status);

CREATE TABLE mess_plans (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    monthly_minor  bigint NOT NULL DEFAULT 0,
    meals          jsonb NOT NULL DEFAULT '[]'::jsonb,
    is_active      boolean NOT NULL DEFAULT true
);

CREATE TABLE mess_subscriptions (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    mess_plan_id   uuid NOT NULL REFERENCES mess_plans(id) ON DELETE RESTRICT,
    starts_on      date NOT NULL,
    ends_on        date,
    status         text NOT NULL DEFAULT 'active' CHECK (status IN ('active','paused','cancelled'))
);

CREATE TABLE hostel_visitors (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    visitor_name   text NOT NULL,
    relation       text,
    phone          text,
    purpose        text,
    in_at          timestamptz NOT NULL DEFAULT now(),
    out_at         timestamptz,
    recorded_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    client_id      text,
    UNIQUE (institution_id, client_id)
);
CREATE INDEX hostel_visitors_student_idx ON hostel_visitors (institution_id, student_id, in_at DESC);

CREATE TABLE hostel_outpasses (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    reason         text NOT NULL,
    from_at        timestamptz NOT NULL,
    to_at          timestamptz NOT NULL,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected','returned','overdue')),
    approved_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    decided_at     timestamptz,
    CHECK (to_at > from_at)
);
CREATE INDEX hostel_outpasses_student_idx ON hostel_outpasses (institution_id, student_id, status);

-- ------------------------------------------------------------------ transport
CREATE TABLE transport_routes (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    code           text NOT NULL,
    start_point    text,
    end_point      text,
    fee_minor      bigint NOT NULL DEFAULT 0,
    is_active      boolean NOT NULL DEFAULT true,
    UNIQUE (institution_id, code)
);

CREATE TABLE transport_stops (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    route_id       uuid NOT NULL REFERENCES transport_routes(id) ON DELETE CASCADE,
    name           text NOT NULL,
    sequence       smallint NOT NULL,
    pickup_time    time,
    drop_time      time,
    latitude       double precision,
    longitude      double precision,
    UNIQUE (route_id, sequence)
);

CREATE TABLE transport_vehicles (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    registration_no text NOT NULL,
    capacity       integer NOT NULL CHECK (capacity > 0),
    model          text,
    insurance_expiry date,
    fitness_expiry date,
    UNIQUE (institution_id, registration_no)
);

CREATE TABLE transport_drivers (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    phone          text,
    license_no     text NOT NULL,
    license_expiry date,
    UNIQUE (institution_id, license_no)
);

CREATE TABLE transport_allocations (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id       uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    route_id         uuid NOT NULL REFERENCES transport_routes(id) ON DELETE CASCADE,
    stop_id          uuid REFERENCES transport_stops(id) ON DELETE SET NULL,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    status           text NOT NULL DEFAULT 'active' CHECK (status IN ('active','cancelled')),
    invoice_id       uuid REFERENCES fee_invoices(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX transport_allocations_student_idx ON transport_allocations (institution_id, student_id, status);

-- ------------------------------------------------------- inventory / events / helpdesk / alumni
CREATE TABLE inventory_items (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    sku            text NOT NULL,
    name           text NOT NULL,
    category       text,
    unit           text NOT NULL DEFAULT 'unit',
    reorder_level  integer NOT NULL DEFAULT 0,
    unit_cost_minor bigint NOT NULL DEFAULT 0,
    UNIQUE (institution_id, sku)
);

CREATE TABLE inventory_stock (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    item_id        uuid NOT NULL REFERENCES inventory_items(id) ON DELETE CASCADE,
    location       text NOT NULL DEFAULT 'main',
    quantity       integer NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (item_id, location)
);

CREATE TABLE inventory_movements (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    item_id        uuid NOT NULL REFERENCES inventory_items(id) ON DELETE CASCADE,
    kind           text NOT NULL CHECK (kind IN ('receipt','issue','transfer','adjustment')),
    quantity       integer NOT NULL CHECK (quantity <> 0),
    reference      text,
    actor_user_id  uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX inventory_movements_item_idx ON inventory_movements (institution_id, item_id, created_at DESC);

CREATE TABLE events (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    title          text NOT NULL,
    description    text NOT NULL DEFAULT '',
    starts_at      timestamptz NOT NULL,
    ends_at        timestamptz NOT NULL,
    venue          text,
    audience       jsonb NOT NULL DEFAULT '{"roles":["all"]}'::jsonb,
    created_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    CHECK (ends_at >= starts_at)
);
CREATE INDEX events_start_idx ON events (institution_id, starts_at DESC);

CREATE TABLE event_registrations (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    event_id       uuid NOT NULL REFERENCES events(id) ON DELETE CASCADE,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    registered_at  timestamptz NOT NULL DEFAULT now(),
    attended       boolean NOT NULL DEFAULT false,
    UNIQUE (event_id, user_id)
);

CREATE TABLE helpdesk_tickets (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    requester_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    category         text NOT NULL DEFAULT 'general',
    subject          text NOT NULL,
    description      text NOT NULL DEFAULT '',
    priority         text NOT NULL DEFAULT 'normal' CHECK (priority IN ('low','normal','high','urgent')),
    status           text NOT NULL DEFAULT 'open' CHECK (status IN ('open','in_progress','waiting','resolved','closed')),
    assignee_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    sla_due_at       timestamptz,
    resolved_at      timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX helpdesk_tickets_status_idx ON helpdesk_tickets (institution_id, status, created_at DESC);
CREATE INDEX helpdesk_tickets_sla_idx ON helpdesk_tickets (institution_id, sla_due_at) WHERE status NOT IN ('resolved','closed');

CREATE TABLE helpdesk_messages (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    ticket_id      uuid NOT NULL REFERENCES helpdesk_tickets(id) ON DELETE CASCADE,
    author_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    body           text NOT NULL,
    is_internal    boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX helpdesk_messages_ticket_idx ON helpdesk_messages (institution_id, ticket_id, created_at);

CREATE TABLE alumni_records (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid REFERENCES students(id) ON DELETE SET NULL,
    graduation_term_id uuid REFERENCES terms(id) ON DELETE SET NULL,
    degree         text,
    current_company text,
    designation    text,
    city           text,
    email          text,
    phone          text,
    linkedin       text,
    is_mentor      boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX alumni_records_institution_idx ON alumni_records (institution_id, graduation_term_id);
