-- CampusRS core schema: institutions, academic structure, identity, RBAC,
-- sessions and audit. Every tenant-scoped table carries institution_id, and a
-- later migration enables row-level security on all of them.

CREATE TABLE institutions (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    slug          text NOT NULL UNIQUE,
    name          text NOT NULL,
    short_name    text,
    timezone      text NOT NULL DEFAULT 'Asia/Kolkata',
    currency      text NOT NULL DEFAULT 'INR',
    locale        text NOT NULL DEFAULT 'en-IN',
    term_label    text NOT NULL DEFAULT 'Semester',
    address       jsonb NOT NULL DEFAULT '{}'::jsonb,
    settings      jsonb NOT NULL DEFAULT '{}'::jsonb,
    is_active     boolean NOT NULL DEFAULT true,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE campuses (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    code           text NOT NULL,
    address        jsonb NOT NULL DEFAULT '{}'::jsonb,
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);
CREATE INDEX campuses_institution_idx ON campuses (institution_id);

CREATE TABLE academic_years (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    label          text NOT NULL,
    starts_on      date NOT NULL,
    ends_on        date NOT NULL,
    is_current     boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, label),
    CHECK (ends_on > starts_on)
);
CREATE INDEX academic_years_institution_idx ON academic_years (institution_id, starts_on DESC);

CREATE TABLE terms (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    academic_year_id uuid NOT NULL REFERENCES academic_years(id) ON DELETE CASCADE,
    name             text NOT NULL,
    sequence         smallint NOT NULL,
    starts_on        date NOT NULL,
    ends_on          date NOT NULL,
    is_current       boolean NOT NULL DEFAULT false,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, academic_year_id, sequence),
    CHECK (ends_on > starts_on)
);
CREATE INDEX terms_institution_idx ON terms (institution_id, academic_year_id);

CREATE TABLE departments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    campus_id      uuid REFERENCES campuses(id) ON DELETE SET NULL,
    name           text NOT NULL,
    code           text NOT NULL,
    hod_staff_id   uuid,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);
CREATE INDEX departments_institution_idx ON departments (institution_id);

CREATE TABLE programs (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    department_id  uuid NOT NULL REFERENCES departments(id) ON DELETE RESTRICT,
    name           text NOT NULL,
    code           text NOT NULL,
    level          text NOT NULL DEFAULT 'undergraduate'
                   CHECK (level IN ('school','undergraduate','postgraduate','diploma','certificate','doctorate')),
    duration_terms smallint NOT NULL DEFAULT 8 CHECK (duration_terms > 0),
    credits_required integer NOT NULL DEFAULT 160 CHECK (credits_required >= 0),
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);
CREATE INDEX programs_institution_dept_idx ON programs (institution_id, department_id);

CREATE TABLE batches (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id       uuid NOT NULL REFERENCES programs(id) ON DELETE CASCADE,
    academic_year_id uuid NOT NULL REFERENCES academic_years(id) ON DELETE RESTRICT,
    name             text NOT NULL,
    start_term       smallint NOT NULL DEFAULT 1,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, program_id, name)
);
CREATE INDEX batches_institution_idx ON batches (institution_id, program_id);

CREATE TABLE sections (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    batch_id       uuid NOT NULL REFERENCES batches(id) ON DELETE CASCADE,
    name           text NOT NULL,
    capacity       integer NOT NULL DEFAULT 60 CHECK (capacity > 0),
    room_id        uuid,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, batch_id, name)
);
CREATE INDEX sections_institution_idx ON sections (institution_id, batch_id);

CREATE TABLE subjects (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id     uuid REFERENCES programs(id) ON DELETE SET NULL,
    name           text NOT NULL,
    code           text NOT NULL,
    credits        smallint NOT NULL DEFAULT 3 CHECK (credits >= 0),
    subject_type   text NOT NULL DEFAULT 'core' CHECK (subject_type IN ('core','elective','lab','project','audit')),
    theory_max     integer NOT NULL DEFAULT 100,
    internal_max   integer NOT NULL DEFAULT 30,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);
CREATE INDEX subjects_institution_idx ON subjects (institution_id, program_id);

CREATE TABLE holidays (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    holiday_on     date NOT NULL,
    kind           text NOT NULL DEFAULT 'public' CHECK (kind IN ('public','institutional','exam','emergency')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, holiday_on, name)
);
CREATE INDEX holidays_institution_idx ON holidays (institution_id, holiday_on);

-- ---------------------------------------------------------------------------
-- Identity
-- ---------------------------------------------------------------------------

CREATE TABLE users (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id        uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    email                 text NOT NULL,
    phone                 text,
    display_name          text NOT NULL,
    password_hash         text NOT NULL,
    is_super_admin        boolean NOT NULL DEFAULT false,
    status                text NOT NULL DEFAULT 'active'
                          CHECK (status IN ('active','invited','suspended','deactivated')),
    must_change_password  boolean NOT NULL DEFAULT false,
    totp_secret_encrypted bytea,
    totp_enabled          boolean NOT NULL DEFAULT false,
    last_login_at         timestamptz,
    locked_until          timestamptz,
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    deleted_at            timestamptz
);
CREATE UNIQUE INDEX users_email_unique ON users (lower(email)) WHERE deleted_at IS NULL;
CREATE INDEX users_institution_idx ON users (institution_id) WHERE deleted_at IS NULL;

CREATE TABLE roles (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    name           text NOT NULL,
    label          text NOT NULL,
    is_system      boolean NOT NULL DEFAULT false,
    template       text NOT NULL DEFAULT 'custom',
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, name)
);
CREATE INDEX roles_institution_idx ON roles (institution_id);

CREATE TABLE role_permissions (
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    role_id        uuid NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission     text NOT NULL,
    PRIMARY KEY (role_id, permission)
);
CREATE INDEX role_permissions_institution_idx ON role_permissions (institution_id);
CREATE INDEX role_permissions_permission_idx ON role_permissions (permission);

CREATE TABLE user_roles (
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id        uuid NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    scope          jsonb NOT NULL DEFAULT '{}'::jsonb,
    granted_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, role_id)
);
CREATE INDEX user_roles_institution_idx ON user_roles (institution_id);
CREATE INDEX user_roles_role_idx ON user_roles (role_id);

CREATE TABLE sessions (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id          uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash       bytea NOT NULL UNIQUE,
    kind             text NOT NULL DEFAULT 'web' CHECK (kind IN ('web','native','api')),
    user_agent       text,
    ip               inet,
    impersonated_by  uuid REFERENCES users(id) ON DELETE SET NULL,
    expires_at       timestamptz NOT NULL,
    last_seen_at     timestamptz NOT NULL DEFAULT now(),
    revoked_at       timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_idx ON sessions (user_id) WHERE revoked_at IS NULL;
CREATE INDEX sessions_expiry_idx ON sessions (expires_at) WHERE revoked_at IS NULL;

CREATE TABLE login_attempts (
    id             bigserial PRIMARY KEY,
    institution_id uuid REFERENCES institutions(id) ON DELETE CASCADE,
    email          text NOT NULL,
    ip             inet,
    succeeded      boolean NOT NULL,
    attempted_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX login_attempts_email_idx ON login_attempts (lower(email), attempted_at DESC);
CREATE INDEX login_attempts_ip_idx ON login_attempts (ip, attempted_at DESC);

CREATE TABLE password_reset_tokens (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash     bytea NOT NULL UNIQUE,
    expires_at     timestamptz NOT NULL,
    used_at        timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE audit_log (
    id               bigserial PRIMARY KEY,
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    actor_user_id    uuid REFERENCES users(id) ON DELETE SET NULL,
    impersonator_id  uuid REFERENCES users(id) ON DELETE SET NULL,
    action           text NOT NULL,
    entity           text NOT NULL,
    entity_id        text,
    before           jsonb,
    after            jsonb,
    ip               inet,
    user_agent       text,
    occurred_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_institution_time_idx ON audit_log (institution_id, occurred_at DESC);
CREATE INDEX audit_log_entity_idx ON audit_log (entity, entity_id);

-- Shared updated_at trigger.
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DO $$
DECLARE t text;
BEGIN
    FOR t IN
        SELECT table_name FROM information_schema.columns
        WHERE table_schema = 'public' AND column_name = 'updated_at'
    LOOP
        EXECUTE format('CREATE TRIGGER %I_updated_at BEFORE UPDATE ON %I FOR EACH ROW EXECUTE FUNCTION set_updated_at()', t, t);
    END LOOP;
END $$;
