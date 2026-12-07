-- LMS, placement, OBE, online exams, accreditation and mobile push tokens.

-- ----------------------------------------------------------------------- LMS
CREATE TABLE lms_courses (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    subject_id     uuid REFERENCES subjects(id) ON DELETE SET NULL,
    section_id     uuid REFERENCES sections(id) ON DELETE SET NULL,
    term_id        uuid REFERENCES terms(id) ON DELETE SET NULL,
    faculty_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    title          text NOT NULL,
    description    text NOT NULL DEFAULT '',
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_courses_institution_idx ON lms_courses (institution_id, term_id);

CREATE TABLE lms_materials (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    course_id      uuid NOT NULL REFERENCES lms_courses(id) ON DELETE CASCADE,
    title          text NOT NULL,
    kind           text NOT NULL DEFAULT 'file' CHECK (kind IN ('file','link','text')),
    storage_key    text,
    url            text,
    body           text,
    created_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_materials_course_idx ON lms_materials (institution_id, course_id);

CREATE TABLE lms_assignments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    course_id      uuid NOT NULL REFERENCES lms_courses(id) ON DELETE CASCADE,
    title          text NOT NULL,
    instructions   text NOT NULL DEFAULT '',
    due_at         timestamptz,
    max_marks      integer NOT NULL DEFAULT 100 CHECK (max_marks > 0),
    attachment_key text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_assignments_course_idx ON lms_assignments (institution_id, course_id);

CREATE TABLE lms_submissions (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    assignment_id  uuid NOT NULL REFERENCES lms_assignments(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    content        text,
    file_key       text,
    submitted_at   timestamptz NOT NULL DEFAULT now(),
    marks          integer,
    feedback       text,
    graded_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    graded_at      timestamptz,
    UNIQUE (assignment_id, student_id)
);

CREATE TABLE lms_quizzes (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    course_id        uuid NOT NULL REFERENCES lms_courses(id) ON DELETE CASCADE,
    title            text NOT NULL,
    questions        jsonb NOT NULL DEFAULT '[]'::jsonb,
    opens_at         timestamptz,
    closes_at        timestamptz,
    duration_minutes integer NOT NULL DEFAULT 30 CHECK (duration_minutes > 0),
    max_attempts     smallint NOT NULL DEFAULT 1,
    shuffle          boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_quizzes_course_idx ON lms_quizzes (institution_id, course_id);

CREATE TABLE lms_quiz_attempts (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    quiz_id        uuid NOT NULL REFERENCES lms_quizzes(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    started_at     timestamptz NOT NULL DEFAULT now(),
    submitted_at   timestamptz,
    score          integer,
    answers        jsonb NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX lms_quiz_attempts_student_idx ON lms_quiz_attempts (institution_id, student_id);

CREATE TABLE lms_discussions (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    course_id      uuid NOT NULL REFERENCES lms_courses(id) ON DELETE CASCADE,
    title          text NOT NULL,
    body           text NOT NULL,
    author_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    pinned         boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_discussions_course_idx ON lms_discussions (institution_id, course_id, created_at DESC);

CREATE TABLE lms_discussion_replies (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    discussion_id  uuid NOT NULL REFERENCES lms_discussions(id) ON DELETE CASCADE,
    parent_id      uuid REFERENCES lms_discussion_replies(id) ON DELETE CASCADE,
    body           text NOT NULL,
    author_user_id uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX lms_replies_discussion_idx ON lms_discussion_replies (institution_id, discussion_id, created_at);

-- ----------------------------------------------------------------- placement
CREATE TABLE placement_companies (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    sector         text,
    website        text,
    description    text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE placement_drives (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    company_id     uuid NOT NULL REFERENCES placement_companies(id) ON DELETE CASCADE,
    title          text NOT NULL,
    drive_date     date NOT NULL,
    eligibility    jsonb NOT NULL DEFAULT '{}'::jsonb,
    positions      jsonb NOT NULL DEFAULT '[]'::jsonb,
    status         text NOT NULL DEFAULT 'planned' CHECK (status IN ('planned','open','in_progress','completed','cancelled')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX placement_drives_date_idx ON placement_drives (institution_id, drive_date);

CREATE TABLE placement_applications (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    drive_id       uuid NOT NULL REFERENCES placement_drives(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    status         text NOT NULL DEFAULT 'applied'
                   CHECK (status IN ('applied','shortlisted','interviewed','offered','rejected','withdrawn')),
    current_round  text,
    offer_minor    bigint,
    applied_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (drive_id, student_id)
);
CREATE INDEX placement_applications_drive_idx ON placement_applications (institution_id, drive_id, status);

-- ----------------------------------------------------------------------- OBE
CREATE TABLE obe_program_outcomes (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id     uuid NOT NULL REFERENCES programs(id) ON DELETE CASCADE,
    code           text NOT NULL,
    statement      text NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, program_id, code)
);

CREATE TABLE obe_course_outcomes (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    subject_id     uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    code           text NOT NULL,
    statement      text NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, subject_id, code)
);

CREATE TABLE obe_co_po_mappings (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    course_outcome_id uuid NOT NULL REFERENCES obe_course_outcomes(id) ON DELETE CASCADE,
    program_outcome_id uuid NOT NULL REFERENCES obe_program_outcomes(id) ON DELETE CASCADE,
    level           smallint NOT NULL CHECK (level BETWEEN 1 AND 3),
    UNIQUE (course_outcome_id, program_outcome_id)
);

CREATE TABLE obe_attainment (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    term_id          uuid REFERENCES terms(id) ON DELETE SET NULL,
    subject_id       uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    course_outcome_id uuid NOT NULL REFERENCES obe_course_outcomes(id) ON DELETE CASCADE,
    attainment_bp    integer NOT NULL,
    method           text NOT NULL DEFAULT 'direct',
    computed_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (term_id, course_outcome_id)
);

-- -------------------------------------------------------- online exam mode
CREATE TABLE question_bank (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    subject_id     uuid REFERENCES subjects(id) ON DELETE SET NULL,
    question       text NOT NULL,
    kind           text NOT NULL DEFAULT 'mcq' CHECK (kind IN ('mcq','multi','descriptive')),
    options        jsonb NOT NULL DEFAULT '[]'::jsonb,
    answer         jsonb NOT NULL DEFAULT 'null'::jsonb,
    marks          integer NOT NULL DEFAULT 1 CHECK (marks > 0),
    difficulty     text NOT NULL DEFAULT 'medium' CHECK (difficulty IN ('easy','medium','hard')),
    tags           text[] NOT NULL DEFAULT '{}',
    created_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX question_bank_subject_idx ON question_bank (institution_id, subject_id);
CREATE INDEX question_bank_tags_idx ON question_bank USING gin (tags);

CREATE TABLE online_exams (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    exam_event_id    uuid REFERENCES exam_events(id) ON DELETE SET NULL,
    title            text NOT NULL,
    questions        jsonb NOT NULL DEFAULT '[]'::jsonb,
    duration_minutes integer NOT NULL CHECK (duration_minutes > 0),
    opens_at         timestamptz NOT NULL,
    closes_at        timestamptz NOT NULL,
    shuffle          boolean NOT NULL DEFAULT true,
    proctoring       jsonb NOT NULL DEFAULT '{"tab_switch_logging": true}'::jsonb,
    created_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (closes_at > opens_at)
);

CREATE TABLE online_exam_attempts (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    online_exam_id uuid NOT NULL REFERENCES online_exams(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    started_at     timestamptz NOT NULL DEFAULT now(),
    submitted_at   timestamptz,
    answers        jsonb NOT NULL DEFAULT '{}'::jsonb,
    score          integer,
    tab_switches   integer NOT NULL DEFAULT 0,
    last_saved_at  timestamptz,
    status         text NOT NULL DEFAULT 'in_progress' CHECK (status IN ('in_progress','submitted','expired','auto_submitted')),
    UNIQUE (online_exam_id, student_id)
);
CREATE INDEX online_exam_attempts_exam_idx ON online_exam_attempts (institution_id, online_exam_id, status);

-- ------------------------------------------------------------ accreditation
CREATE TABLE accreditation_frameworks (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    version        text NOT NULL,
    sections       jsonb NOT NULL DEFAULT '[]'::jsonb,
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, name, version)
);

CREATE TABLE accreditation_data (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    framework_id   uuid NOT NULL REFERENCES accreditation_frameworks(id) ON DELETE CASCADE,
    section        text NOT NULL,
    metric         text NOT NULL,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    value          jsonb NOT NULL DEFAULT '{}'::jsonb,
    collected_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    collected_at   timestamptz NOT NULL DEFAULT now(),
    verified       boolean NOT NULL DEFAULT false,
    UNIQUE (framework_id, section, metric, academic_year_id)
);

-- ------------------------------------------------------- mobile push tokens
CREATE TABLE push_tokens (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    platform       text NOT NULL CHECK (platform IN ('android','ios','web')),
    token          text NOT NULL UNIQUE,
    created_at     timestamptz NOT NULL DEFAULT now(),
    last_seen_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX push_tokens_user_idx ON push_tokens (institution_id, user_id);
