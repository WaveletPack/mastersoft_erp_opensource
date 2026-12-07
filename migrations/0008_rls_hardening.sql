-- Multi-tenancy hardening: RLS on every tenant-owned table, trigram search
-- indexes, current-year uniqueness and updated_at triggers.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE OR REPLACE FUNCTION current_tenant() RETURNS uuid AS $$
    SELECT nullif(current_setting('app.tenant_id', true), '')::uuid
$$ LANGUAGE sql STABLE;

-- Enable and force tenant isolation on every table that carries
-- institution_id. The application connects as a non-owner role in production;
-- tests connect as a role without BYPASSRLS to prove the policy.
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
          -- Auth/session lookups happen before a tenant is known, and the job
          -- worker is a privileged service. Both filter explicitly in SQL.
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

-- Keep updated_at fresh everywhere.
DO $$
DECLARE t text;
BEGIN
    FOR t IN
        SELECT table_name FROM information_schema.columns
        WHERE table_schema = 'public' AND column_name = 'updated_at'
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS trg_%I_updated_at ON %I', t, t);
        EXECUTE format(
            'CREATE TRIGGER trg_%I_updated_at BEFORE UPDATE ON %I FOR EACH ROW EXECUTE FUNCTION set_updated_at()',
            t, t);
    END LOOP;
END $$;

-- Fast fuzzy search for the two biggest directory tables.
CREATE INDEX IF NOT EXISTS students_name_trgm_idx ON students USING gin (full_name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS applicants_name_trgm_idx ON applicants USING gin (full_name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS staff_designation_idx ON staff (institution_id, lower(designation));

-- Exactly one current academic year and term per institution.
CREATE UNIQUE INDEX IF NOT EXISTS academic_years_current_unique
    ON academic_years (institution_id) WHERE is_current;
CREATE UNIQUE INDEX IF NOT EXISTS terms_current_unique
    ON terms (institution_id) WHERE is_current;

-- Hot-path composite indexes.
CREATE INDEX IF NOT EXISTS marks_event_student_idx ON marks (institution_id, exam_event_id, student_id);
CREATE INDEX IF NOT EXISTS invoices_due_status_idx ON fee_invoices (institution_id, due_on) WHERE status IN ('issued','partially_paid','overdue');
CREATE INDEX IF NOT EXISTS attendance_session_idx ON attendance_records (institution_id, session_id);
CREATE INDEX IF NOT EXISTS notifications_user_created_idx ON notifications (institution_id, recipient_user_id, created_at DESC);
