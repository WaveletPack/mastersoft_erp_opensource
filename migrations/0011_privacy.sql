-- Consent records for personal-data processing. The latest row per
-- (student, purpose) is the effective consent.
CREATE TABLE consent_records (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    purpose        text NOT NULL,
    granted        boolean NOT NULL,
    notes          text,
    recorded_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    recorded_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX consent_records_student_idx
    ON consent_records (institution_id, student_id, purpose, recorded_at DESC);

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
