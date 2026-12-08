-- Configurable public application-form fields and applicant-supplied values.

CREATE TABLE application_form_fields (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    key            text NOT NULL,
    label          text NOT NULL,
    field_type     text NOT NULL DEFAULT 'text'
                   CHECK (field_type IN ('text','textarea','select','date','number','checkbox')),
    required       boolean NOT NULL DEFAULT false,
    options        jsonb NOT NULL DEFAULT '[]'::jsonb,
    sort_order     integer NOT NULL DEFAULT 0,
    active         boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, key)
);
CREATE INDEX application_form_fields_order_idx
    ON application_form_fields (institution_id, sort_order) WHERE active;

-- Answers to the configurable fields, keyed by field key.
ALTER TABLE applicants ADD COLUMN custom_fields jsonb NOT NULL DEFAULT '{}'::jsonb;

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
