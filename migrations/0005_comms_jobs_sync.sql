-- Notifications, announcements, background jobs, saved reports, attachments,
-- idempotency and offline sync.

CREATE TABLE notification_templates (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    code           text NOT NULL,
    channel        text NOT NULL CHECK (channel IN ('in_app','email','sms','whatsapp','push')),
    locale         text NOT NULL DEFAULT 'en',
    subject        text NOT NULL DEFAULT '',
    body           text NOT NULL,
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code, channel, locale)
);

CREATE TABLE notifications (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    recipient_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title            text NOT NULL,
    body             text NOT NULL DEFAULT '',
    category         text NOT NULL DEFAULT 'general',
    link             text,
    read_at          timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notifications_recipient_idx ON notifications (institution_id, recipient_user_id, created_at DESC);
CREATE INDEX notifications_unread_idx ON notifications (recipient_user_id) WHERE read_at IS NULL;

CREATE TABLE announcements (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    title          text NOT NULL,
    body           text NOT NULL,
    audience       jsonb NOT NULL DEFAULT '{"roles":["all"]}'::jsonb,
    publish_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz,
    created_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX announcements_publish_idx ON announcements (institution_id, publish_at DESC);

CREATE TABLE notification_deliveries (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    channel        text NOT NULL CHECK (channel IN ('in_app','email','sms','whatsapp','push')),
    recipient      text NOT NULL,
    template_code  text,
    payload        jsonb NOT NULL DEFAULT '{}'::jsonb,
    status         text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','sending','sent','failed','cancelled')),
    attempts       integer NOT NULL DEFAULT 0,
    scheduled_at   timestamptz NOT NULL DEFAULT now(),
    sent_at        timestamptz,
    error          text,
    provider_ref   text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX deliveries_status_idx ON notification_deliveries (institution_id, status, scheduled_at);

CREATE TABLE jobs (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid REFERENCES institutions(id) ON DELETE CASCADE,
    kind           text NOT NULL,
    payload        jsonb NOT NULL DEFAULT '{}'::jsonb,
    status         text NOT NULL DEFAULT 'queued'
                   CHECK (status IN ('queued','running','retry','succeeded','failed','cancelled')),
    priority       smallint NOT NULL DEFAULT 100,
    run_at         timestamptz NOT NULL DEFAULT now(),
    attempts       integer NOT NULL DEFAULT 0,
    max_attempts   integer NOT NULL DEFAULT 5,
    locked_by      text,
    locked_at      timestamptz,
    last_error     text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX jobs_ready_idx ON jobs (run_at, priority) WHERE status IN ('queued','retry');
CREATE INDEX jobs_institution_idx ON jobs (institution_id, created_at DESC);

CREATE TABLE saved_reports (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    owner_user_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name           text NOT NULL,
    module         text NOT NULL,
    filters        jsonb NOT NULL DEFAULT '{}'::jsonb,
    columns        jsonb NOT NULL DEFAULT '[]'::jsonb,
    sort           jsonb NOT NULL DEFAULT '[]'::jsonb,
    is_shared      boolean NOT NULL DEFAULT false,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX saved_reports_institution_idx ON saved_reports (institution_id, module);

CREATE TABLE report_runs (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    saved_report_id uuid REFERENCES saved_reports(id) ON DELETE SET NULL,
    format          text NOT NULL CHECK (format IN ('pdf','xlsx','csv')),
    status          text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','ready','failed','expired')),
    storage_key     text,
    row_count       integer,
    created_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    completed_at    timestamptz
);
CREATE INDEX report_runs_institution_idx ON report_runs (institution_id, created_at DESC);

CREATE TABLE attachments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    owner_entity   text NOT NULL,
    owner_id       uuid NOT NULL,
    file_name      text NOT NULL,
    storage_key    text NOT NULL,
    content_type   text NOT NULL,
    size_bytes     bigint NOT NULL CHECK (size_bytes >= 0),
    checksum       text,
    uploaded_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX attachments_owner_idx ON attachments (institution_id, owner_entity, owner_id);

CREATE TABLE idempotency_keys (
    key            text PRIMARY KEY,
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    user_id        uuid REFERENCES users(id) ON DELETE CASCADE,
    response       jsonb,
    created_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz NOT NULL DEFAULT now() + interval '24 hours'
);

-- Offline sync: per-device outbox and human-resolvable conflicts.
CREATE TABLE sync_outbox (
    id             uuid PRIMARY KEY,
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    device_id      text NOT NULL,
    entity         text NOT NULL,
    operation      text NOT NULL,
    payload        jsonb NOT NULL,
    state          text NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','sending','synced','conflict','failed')),
    attempts       integer NOT NULL DEFAULT 0,
    last_error     text,
    client_version bigint NOT NULL DEFAULT 0,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sync_outbox_device_idx ON sync_outbox (institution_id, device_id, state);

CREATE TABLE sync_conflicts (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    entity         text NOT NULL,
    entity_id      uuid NOT NULL,
    field          text NOT NULL,
    local_value    jsonb,
    remote_value   jsonb,
    local_version  bigint NOT NULL,
    remote_version bigint NOT NULL,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','resolved')),
    resolution     jsonb,
    resolved_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    resolved_at    timestamptz
);
CREATE INDEX sync_conflicts_pending_idx ON sync_conflicts (institution_id, status);
