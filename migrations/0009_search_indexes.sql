-- Search performance: trigram indexes for every column the student search
-- touches, so the OR-ed ILIKE predicates can each use a bitmap index scan.
CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS students_admission_trgm_idx
    ON students USING gin (admission_number gin_trgm_ops);
CREATE INDEX IF NOT EXISTS students_roll_trgm_idx
    ON students USING gin (coalesce(roll_number, '') gin_trgm_ops);
CREATE INDEX IF NOT EXISTS students_email_trgm_idx
    ON students USING gin (coalesce(email, '') gin_trgm_ops);

-- Fee collection and dues dashboards filter by student and due date.
CREATE INDEX IF NOT EXISTS fee_invoices_student_status_idx
    ON fee_invoices (institution_id, student_id, status);
CREATE INDEX IF NOT EXISTS fee_payments_student_paid_idx
    ON fee_payments (institution_id, student_id, paid_at DESC);

-- Notification inbox and audit views.
CREATE INDEX IF NOT EXISTS notifications_recipient_time_idx
    ON notifications (institution_id, recipient_user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS audit_institution_time_idx
    ON audit_log (institution_id, occurred_at DESC);
