-- Attendance, timetable, rooms, exams, marks and results.

CREATE TABLE rooms (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    campus_id      uuid REFERENCES campuses(id) ON DELETE SET NULL,
    name           text NOT NULL,
    code           text NOT NULL,
    capacity       integer NOT NULL DEFAULT 60 CHECK (capacity > 0),
    kind           text NOT NULL DEFAULT 'classroom' CHECK (kind IN ('classroom','lab','seminar','exam_hall','other')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);

CREATE TABLE timetable_entries (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    term_id          uuid NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    section_id       uuid NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    subject_id       uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    faculty_user_id  uuid NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    room_id          uuid REFERENCES rooms(id) ON DELETE SET NULL,
    weekday          smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    start_minute     smallint NOT NULL CHECK (start_minute BETWEEN 0 AND 1439),
    end_minute       smallint NOT NULL CHECK (end_minute BETWEEN 1 AND 1440),
    effective_from   date,
    effective_to     date,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (end_minute > start_minute)
);
CREATE INDEX timetable_section_idx ON timetable_entries (institution_id, section_id, weekday, start_minute);
CREATE INDEX timetable_faculty_idx ON timetable_entries (institution_id, faculty_user_id, weekday, start_minute);
CREATE INDEX timetable_room_idx ON timetable_entries (institution_id, room_id, weekday, start_minute);

CREATE TABLE attendance_sessions (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    timetable_entry_id uuid REFERENCES timetable_entries(id) ON DELETE SET NULL,
    section_id      uuid NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    subject_id      uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    faculty_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    session_date    date NOT NULL,
    slot_start      smallint NOT NULL DEFAULT 0,
    slot_end        smallint NOT NULL DEFAULT 60,
    status          text NOT NULL DEFAULT 'open' CHECK (status IN ('open','submitted','locked')),
    marked_at       timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (section_id, subject_id, session_date, slot_start)
);
CREATE INDEX attendance_sessions_date_idx ON attendance_sessions (institution_id, session_date DESC);
CREATE INDEX attendance_sessions_section_idx ON attendance_sessions (institution_id, section_id, session_date);

CREATE TABLE attendance_records (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    session_id     uuid NOT NULL REFERENCES attendance_sessions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    mark           text NOT NULL CHECK (mark IN ('present','absent','late','excused')),
    remarks        text,
    recorded_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    -- Offline idempotency: a device-generated id for the record.
    client_id      text,
    version        bigint NOT NULL DEFAULT 1,
    UNIQUE (session_id, student_id)
);
CREATE UNIQUE INDEX attendance_records_client_unique ON attendance_records (institution_id, client_id)
    WHERE client_id IS NOT NULL;
CREATE INDEX attendance_records_student_idx ON attendance_records (institution_id, student_id);

CREATE TABLE student_leaves (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    leave_type     text NOT NULL DEFAULT 'medical',
    starts_on      date NOT NULL,
    ends_on        date NOT NULL,
    days           integer NOT NULL CHECK (days > 0),
    reason         text NOT NULL,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected','cancelled')),
    approved_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    decided_at     timestamptz,
    attachment     jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    CHECK (ends_on >= starts_on)
);
CREATE INDEX student_leaves_student_idx ON student_leaves (institution_id, student_id, starts_on DESC);

-- --------------------------------------------------------------------- exams
CREATE TABLE grading_scales (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    bands          jsonb NOT NULL DEFAULT '[]'::jsonb,
    is_default     boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, name)
);

CREATE TABLE exam_schemes (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id       uuid REFERENCES programs(id) ON DELETE CASCADE,
    term_id          uuid REFERENCES terms(id) ON DELETE CASCADE,
    name             text NOT NULL,
    components       jsonb NOT NULL DEFAULT '[]'::jsonb,
    grading_scale_id uuid REFERENCES grading_scales(id) ON DELETE SET NULL,
    pass_percent_bp  integer NOT NULL DEFAULT 4000,
    is_active        boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX exam_schemes_program_idx ON exam_schemes (institution_id, program_id, term_id);

CREATE TABLE exam_events (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    scheme_id        uuid NOT NULL REFERENCES exam_schemes(id) ON DELETE CASCADE,
    subject_id       uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    name             text NOT NULL,
    exam_date        date NOT NULL,
    start_time       time,
    duration_minutes integer NOT NULL DEFAULT 180 CHECK (duration_minutes > 0),
    max_marks        integer NOT NULL DEFAULT 100 CHECK (max_marks > 0),
    exam_type        text NOT NULL DEFAULT 'external' CHECK (exam_type IN ('internal','external','practical','viva')),
    status           text NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled','ongoing','completed','cancelled')),
    seating          jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX exam_events_date_idx ON exam_events (institution_id, exam_date);

CREATE TABLE exam_registrations (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    exam_event_id  uuid NOT NULL REFERENCES exam_events(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    hall_ticket_no text,
    seat_no        text,
    room           text,
    status         text NOT NULL DEFAULT 'registered' CHECK (status IN ('registered','eligible','ineligible','attended','absent','cancelled')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (exam_event_id, student_id)
);
CREATE INDEX exam_registrations_student_idx ON exam_registrations (institution_id, student_id);

CREATE TABLE marks (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    exam_event_id   uuid NOT NULL REFERENCES exam_events(id) ON DELETE CASCADE,
    student_id      uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    component       text NOT NULL DEFAULT 'external',
    obtained        numeric(7,2),
    max_marks       numeric(7,2) NOT NULL DEFAULT 100,
    moderated       numeric(7,2),
    entered_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    entered_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    client_id       text,
    version         bigint NOT NULL DEFAULT 1,
    UNIQUE (exam_event_id, student_id, component),
    CHECK (obtained IS NULL OR (obtained >= 0 AND obtained <= max_marks))
);
CREATE UNIQUE INDEX marks_client_unique ON marks (institution_id, client_id) WHERE client_id IS NOT NULL;
CREATE INDEX marks_student_idx ON marks (institution_id, student_id);
CREATE INDEX marks_event_idx ON marks (institution_id, exam_event_id);

CREATE TABLE results (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id       uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    term_id          uuid NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    sgpa_hundredths  integer,
    cgpa_hundredths  integer,
    credits_earned   integer NOT NULL DEFAULT 0,
    status           text NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','moderation','approved','published','withheld')),
    embargo_until    timestamptz,
    published_at     timestamptz,
    published_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    remarks          text,
    version          bigint NOT NULL DEFAULT 1,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (student_id, term_id)
);
CREATE INDEX results_term_status_idx ON results (institution_id, term_id, status);

CREATE TABLE result_courses (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    result_id      uuid NOT NULL REFERENCES results(id) ON DELETE CASCADE,
    subject_id     uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    credits        smallint NOT NULL DEFAULT 0,
    grade          text NOT NULL DEFAULT 'F',
    points         smallint NOT NULL DEFAULT 0,
    percentage_bp  integer NOT NULL DEFAULT 0,
    is_pass        boolean NOT NULL DEFAULT false,
    UNIQUE (result_id, subject_id)
);
CREATE INDEX result_courses_result_idx ON result_courses (institution_id, result_id);

CREATE TABLE revaluation_requests (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    result_course_id uuid NOT NULL REFERENCES result_courses(id) ON DELETE CASCADE,
    student_id      uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    state           text NOT NULL DEFAULT 'requested'
                    CHECK (state IN ('requested','fee_pending','under_review','revised','rejected','closed')),
    fee_minor       bigint NOT NULL DEFAULT 0,
    reason          text,
    original_bp     integer,
    revised_bp      integer,
    requested_at    timestamptz NOT NULL DEFAULT now(),
    resolved_at     timestamptz
);
CREATE INDEX revaluation_requests_student_idx ON revaluation_requests (institution_id, student_id);
