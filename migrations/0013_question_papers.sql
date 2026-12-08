-- Question paper management: settings, needed subjects, expert selection,
-- faculty assignments, scrutiny and exam-session usage.

CREATE TABLE qp_settings (
    institution_id    uuid PRIMARY KEY REFERENCES institutions(id) ON DELETE CASCADE,
    current_semester  text NOT NULL DEFAULT 'odd' CHECK (current_semester IN ('odd','even')),
    upload_permission boolean NOT NULL DEFAULT false,
    updated_by        uuid REFERENCES users(id) ON DELETE SET NULL,
    updated_at        timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE qp_needed_subjects (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    subject_id      uuid NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    department_id   uuid REFERENCES departments(id) ON DELETE SET NULL,
    needed          boolean NOT NULL DEFAULT true,
    deadline        date,
    selected_by     text CHECK (selected_by IN ('hob','coe')),
    locked          boolean NOT NULL DEFAULT false,
    locked_at       timestamptz,
    assigned_locked boolean NOT NULL DEFAULT false,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, subject_id)
);
CREATE INDEX qp_needed_department_idx
    ON qp_needed_subjects (institution_id, department_id) WHERE needed;

CREATE TABLE qp_needed_experts (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    needed_id       uuid NOT NULL REFERENCES qp_needed_subjects(id) ON DELETE CASCADE,
    faculty_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    slot            smallint NOT NULL CHECK (slot BETWEEN 1 AND 3),
    source          text NOT NULL DEFAULT 'hob' CHECK (source IN ('hob','coe')),
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (needed_id, faculty_user_id),
    UNIQUE (needed_id, slot)
);
CREATE INDEX qp_needed_experts_faculty_idx
    ON qp_needed_experts (institution_id, faculty_user_id);

CREATE TABLE question_papers (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    ref_no           text NOT NULL,
    subject_id       uuid NOT NULL REFERENCES subjects(id) ON DELETE RESTRICT,
    department_id    uuid REFERENCES departments(id) ON DELETE SET NULL,
    faculty_user_id  uuid NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
    deadline         date NOT NULL,
    status           text NOT NULL DEFAULT 'assigned'
                     CHECK (status IN ('assigned','uploaded','completed','in_scrutiny','changes_completed','cancelled')),
    usage_status     text NOT NULL DEFAULT 'unused' CHECK (usage_status IN ('unused','used')),
    semester         text NOT NULL DEFAULT 'odd' CHECK (semester IN ('odd','even')),
    degree_level     text NOT NULL DEFAULT 'ug' CHECK (degree_level IN ('ug','pg')),
    paper_type       text NOT NULL DEFAULT 'internal' CHECK (paper_type IN ('internal','external')),
    review           smallint NOT NULL DEFAULT 0 CHECK (review BETWEEN 0 AND 2),
    file_key         text,
    file_name        text,
    content_type     text,
    file_size        bigint CHECK (file_size >= 0),
    submitted_at     timestamptz,
    locked_at        timestamptz,
    used_session     text,
    used_semester    text,
    used_degree      text,
    regulation_used  text,
    used_at          timestamptz,
    used_by          uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, ref_no)
);
CREATE INDEX question_papers_subject_idx
    ON question_papers (institution_id, subject_id, status);
CREATE INDEX question_papers_faculty_idx
    ON question_papers (institution_id, faculty_user_id, status);
CREATE INDEX question_papers_usage_idx
    ON question_papers (institution_id, usage_status, semester);

CREATE TABLE qp_scrutiny (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    paper_id        uuid NOT NULL REFERENCES question_papers(id) ON DELETE CASCADE,
    manager_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status          text NOT NULL DEFAULT 'assigned' CHECK (status IN ('assigned','completed')),
    original_key    text NOT NULL,
    file_key        text,
    file_name       text,
    content_type    text,
    file_size       bigint CHECK (file_size >= 0),
    notes           text,
    assigned_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    assigned_at     timestamptz NOT NULL DEFAULT now(),
    completed_at    timestamptz
);
CREATE INDEX qp_scrutiny_manager_idx ON qp_scrutiny (institution_id, manager_user_id, status);
CREATE INDEX qp_scrutiny_paper_idx ON qp_scrutiny (institution_id, paper_id);

-- New tenant-owned tables need the same isolation as the rest of the schema.
DO $$
DECLARE
    t record;
BEGIN
    FOR t IN
        SELECT c.table_name
        FROM information_schema.columns c
        JOIN information_schema.tables tb
          ON tb.table_name = c.table_name AND tb.table_schema = c.table_schema
        WHERE c.table_schema = 'public'
          AND c.column_name = 'institution_id'
          AND tb.table_type = 'BASE TABLE'
          AND c.table_name NOT IN ('users', 'sessions', 'login_attempts', 'password_reset_tokens', 'jobs', 'idempotency_keys')
    LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t.table_name);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', t.table_name);
        EXECUTE format('DROP POLICY IF EXISTS tenant_isolation ON %I', t.table_name);
        EXECUTE format(
            'CREATE POLICY tenant_isolation ON %I USING (institution_id = current_tenant()) WITH CHECK (institution_id = current_tenant())',
            t.table_name);
    END LOOP;
END $$;
