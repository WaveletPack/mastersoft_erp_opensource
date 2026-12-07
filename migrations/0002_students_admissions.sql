-- Students, guardians, documents, admissions and certificates.

CREATE TABLE students (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id        uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id               uuid REFERENCES users(id) ON DELETE SET NULL,
    campus_id             uuid REFERENCES campuses(id) ON DELETE SET NULL,
    program_id            uuid REFERENCES programs(id) ON DELETE SET NULL,
    batch_id              uuid REFERENCES batches(id) ON DELETE SET NULL,
    section_id            uuid REFERENCES sections(id) ON DELETE SET NULL,
    admission_number      text NOT NULL,
    roll_number           text,
    full_name             text NOT NULL,
    date_of_birth         date,
    gender                text CHECK (gender IN ('female','male','other','undisclosed')),
    email                 text,
    phone                 text,
    category              text NOT NULL DEFAULT 'general',
    status                text NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active','on_leave','graduated','withdrawn','transferred','suspended','alumni')),
    admitted_on           date,
    photo_url             text,
    address               jsonb NOT NULL DEFAULT '{}'::jsonb,
    emergency_contact     jsonb NOT NULL DEFAULT '{}'::jsonb,
    -- Encrypted at rest by the API with AES-256-GCM before insert.
    national_id_encrypted bytea,
    bank_details_encrypted bytea,
    metadata              jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    deleted_at            timestamptz,
    UNIQUE (institution_id, admission_number)
);
CREATE UNIQUE INDEX students_roll_unique ON students (institution_id, roll_number)
    WHERE roll_number IS NOT NULL AND deleted_at IS NULL;
CREATE INDEX students_institution_status_idx ON students (institution_id, status) WHERE deleted_at IS NULL;
CREATE INDEX students_institution_program_idx ON students (institution_id, program_id) WHERE deleted_at IS NULL;
CREATE INDEX students_institution_batch_idx ON students (institution_id, batch_id) WHERE deleted_at IS NULL;
CREATE INDEX students_name_search_idx ON students (institution_id, lower(full_name)) WHERE deleted_at IS NULL;
CREATE INDEX students_email_search_idx ON students (institution_id, lower(email)) WHERE email IS NOT NULL AND deleted_at IS NULL;

CREATE TABLE student_guardians (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    name           text NOT NULL,
    relation       text NOT NULL DEFAULT 'parent',
    phone          text,
    email          text,
    occupation     text,
    is_primary     boolean NOT NULL DEFAULT false,
    address        jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX student_guardians_student_idx ON student_guardians (institution_id, student_id);

CREATE TABLE student_documents (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    kind           text NOT NULL,
    file_name      text NOT NULL,
    storage_key    text NOT NULL,
    content_type   text NOT NULL,
    size_bytes     bigint NOT NULL CHECK (size_bytes >= 0),
    checksum       text,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','verified','rejected')),
    notes          text,
    verified_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    verified_at    timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX student_documents_student_idx ON student_documents (institution_id, student_id);
CREATE INDEX student_documents_status_idx ON student_documents (institution_id, status);

CREATE TABLE student_status_history (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    from_status    text,
    to_status      text NOT NULL,
    reason         text,
    effective_on   date NOT NULL,
    actor_user_id  uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX student_status_history_student_idx ON student_status_history (institution_id, student_id, created_at DESC);

CREATE TABLE certificates (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    kind           text NOT NULL,
    template       text NOT NULL DEFAULT 'default',
    serial_no      text NOT NULL,
    issued_on      date NOT NULL,
    issued_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    data           jsonb NOT NULL DEFAULT '{}'::jsonb,
    pdf_storage_key text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, serial_no)
);
CREATE INDEX certificates_student_idx ON certificates (institution_id, student_id);

-- ---------------------------------------------------------------------------
-- Admissions
-- ---------------------------------------------------------------------------

CREATE TABLE admission_cycles (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id       uuid NOT NULL REFERENCES programs(id) ON DELETE RESTRICT,
    academic_year_id uuid NOT NULL REFERENCES academic_years(id) ON DELETE RESTRICT,
    name             text NOT NULL,
    application_fee  bigint NOT NULL DEFAULT 0 CHECK (application_fee >= 0),
    opens_on         date NOT NULL,
    closes_on        date NOT NULL,
    seat_matrix      jsonb NOT NULL DEFAULT '{}'::jsonb,
    merit_rules      jsonb NOT NULL DEFAULT '{}'::jsonb,
    form_schema      jsonb NOT NULL DEFAULT '[]'::jsonb,
    status           text NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','open','closed','merit_published','completed')),
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (closes_on >= opens_on)
);
CREATE INDEX admission_cycles_institution_idx ON admission_cycles (institution_id, status);

CREATE TABLE applicants (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    cycle_id         uuid NOT NULL REFERENCES admission_cycles(id) ON DELETE CASCADE,
    user_id          uuid REFERENCES users(id) ON DELETE SET NULL,
    application_no   text NOT NULL,
    full_name        text NOT NULL,
    email            text NOT NULL,
    phone            text,
    date_of_birth    date,
    category         text NOT NULL DEFAULT 'general',
    gender           text,
    academic_scores  jsonb NOT NULL DEFAULT '{}'::jsonb,
    entrance_score   integer,
    interview_score  integer,
    merit_score_bp   integer,
    merit_rank       integer,
    status           text NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft','submitted','under_review','documents_pending','verified','merit_listed','offered','admitted','waitlisted','rejected')),
    submitted_at     timestamptz,
    verified_at      timestamptz,
    remarks          text,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, application_no)
);
CREATE INDEX applicants_cycle_status_idx ON applicants (institution_id, cycle_id, status);
CREATE INDEX applicants_email_idx ON applicants (institution_id, lower(email));
CREATE INDEX applicants_rank_idx ON applicants (institution_id, cycle_id, merit_rank);

CREATE TABLE applicant_documents (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    applicant_id   uuid NOT NULL REFERENCES applicants(id) ON DELETE CASCADE,
    kind           text NOT NULL,
    file_name      text NOT NULL,
    storage_key    text NOT NULL,
    content_type   text NOT NULL,
    size_bytes     bigint NOT NULL CHECK (size_bytes >= 0),
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','verified','rejected')),
    notes          text,
    verified_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    verified_at    timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX applicant_documents_applicant_idx ON applicant_documents (institution_id, applicant_id);

CREATE TABLE admission_offers (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    applicant_id   uuid NOT NULL REFERENCES applicants(id) ON DELETE CASCADE,
    program_id     uuid NOT NULL REFERENCES programs(id) ON DELETE RESTRICT,
    seat_category  text NOT NULL,
    seat_kind      text NOT NULL CHECK (seat_kind IN ('open','reserved')),
    offered_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz NOT NULL,
    accepted_at    timestamptz,
    status         text NOT NULL DEFAULT 'offered' CHECK (status IN ('offered','accepted','declined','expired','withdrawn')),
    offer_letter_key text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX admission_offers_applicant_idx ON admission_offers (institution_id, applicant_id);
CREATE INDEX admission_offers_status_idx ON admission_offers (institution_id, status);
