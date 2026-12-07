-- Fees, payments, concessions, refunds and double-entry accounting.
-- All money columns are BIGINT minor units (paise).

CREATE TABLE fee_structures (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    program_id       uuid REFERENCES programs(id) ON DELETE SET NULL,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    name             text NOT NULL,
    category         text,
    components       jsonb NOT NULL DEFAULT '[]'::jsonb,
    tax_lines        jsonb NOT NULL DEFAULT '[]'::jsonb,
    is_active        boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX fee_structures_lookup_idx ON fee_structures (institution_id, program_id, academic_year_id)
    WHERE is_active;

CREATE TABLE fee_invoices (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id       uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    structure_id     uuid REFERENCES fee_structures(id) ON DELETE SET NULL,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    term_id          uuid REFERENCES terms(id) ON DELETE SET NULL,
    installment_label text NOT NULL DEFAULT 'Full year',
    invoice_number   text NOT NULL,
    issued_on        date NOT NULL DEFAULT CURRENT_DATE,
    due_on           date NOT NULL,
    base_minor       bigint NOT NULL DEFAULT 0,
    concession_minor bigint NOT NULL DEFAULT 0,
    tax_minor        bigint NOT NULL DEFAULT 0,
    fine_minor       bigint NOT NULL DEFAULT 0,
    total_minor      bigint NOT NULL DEFAULT 0,
    paid_minor       bigint NOT NULL DEFAULT 0,
    status           text NOT NULL DEFAULT 'issued'
                     CHECK (status IN ('draft','issued','partially_paid','paid','overdue','cancelled','refunded')),
    lines            jsonb NOT NULL DEFAULT '[]'::jsonb,
    version          bigint NOT NULL DEFAULT 0,
    created_by       uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, invoice_number),
    CHECK (total_minor >= 0),
    CHECK (paid_minor >= 0)
);
CREATE INDEX fee_invoices_student_idx ON fee_invoices (institution_id, student_id, due_on);
CREATE INDEX fee_invoices_status_idx ON fee_invoices (institution_id, status, due_on);
CREATE INDEX fee_invoices_due_idx ON fee_invoices (institution_id, due_on) WHERE status <> 'paid';

CREATE TABLE fee_invoice_lines (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    invoice_id     uuid NOT NULL REFERENCES fee_invoices(id) ON DELETE CASCADE,
    name           text NOT NULL,
    base_minor     bigint NOT NULL DEFAULT 0,
    concession_minor bigint NOT NULL DEFAULT 0,
    tax_minor      bigint NOT NULL DEFAULT 0,
    total_minor    bigint NOT NULL DEFAULT 0,
    metadata       jsonb NOT NULL DEFAULT '{}'::jsonb
);
CREATE INDEX fee_invoice_lines_invoice_idx ON fee_invoice_lines (institution_id, invoice_id);

CREATE TABLE fee_payments (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    invoice_id     uuid REFERENCES fee_invoices(id) ON DELETE SET NULL,
    student_id     uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    receipt_number text NOT NULL,
    amount_minor   bigint NOT NULL CHECK (amount_minor > 0),
    method         text NOT NULL CHECK (method IN ('cash','cheque','dd','upi','card','netbanking','gateway','adjustment')),
    reference      text,
    gateway        text,
    gateway_order_id text,
    gateway_payment_id text,
    status         text NOT NULL DEFAULT 'success'
                   CHECK (status IN ('pending','success','failed','refunded')),
    paid_at        timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    notes          text,
    -- Stable client-generated reference so offline retries are idempotent.
    client_ref     text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, receipt_number)
);
CREATE UNIQUE INDEX fee_payments_client_ref_unique ON fee_payments (institution_id, client_ref)
    WHERE client_ref IS NOT NULL;
CREATE INDEX fee_payments_student_idx ON fee_payments (institution_id, student_id, paid_at DESC);
CREATE INDEX fee_payments_invoice_idx ON fee_payments (institution_id, invoice_id);
CREATE INDEX fee_payments_paid_at_idx ON fee_payments (institution_id, paid_at DESC);

CREATE TABLE fee_refunds (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    payment_id     uuid NOT NULL REFERENCES fee_payments(id) ON DELETE CASCADE,
    amount_minor   bigint NOT NULL CHECK (amount_minor > 0),
    reason         text NOT NULL,
    status         text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','processed','rejected')),
    requested_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    processed_by   uuid REFERENCES users(id) ON DELETE SET NULL,
    processed_at   timestamptz,
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX fee_refunds_payment_idx ON fee_refunds (institution_id, payment_id);

CREATE TABLE fee_concessions (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id   uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    student_id       uuid NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    academic_year_id uuid REFERENCES academic_years(id) ON DELETE SET NULL,
    name             text NOT NULL,
    kind             text NOT NULL CHECK (kind IN ('percent','fixed')),
    rate_bp          integer,
    fixed_minor      bigint,
    scope            text,
    status           text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','rejected','expired')),
    approved_by      uuid REFERENCES users(id) ON DELETE SET NULL,
    valid_from       date,
    valid_to         date,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK ((kind = 'percent' AND rate_bp IS NOT NULL) OR (kind = 'fixed' AND fixed_minor IS NOT NULL))
);
CREATE INDEX fee_concessions_student_idx ON fee_concessions (institution_id, student_id, status);

-- ---------------------------------------------------------------- accounting
CREATE TABLE account_heads (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    code           text NOT NULL,
    name           text NOT NULL,
    kind           text NOT NULL CHECK (kind IN ('asset','liability','income','expense','equity')),
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, code)
);
CREATE INDEX account_heads_kind_idx ON account_heads (institution_id, kind);

CREATE TABLE vouchers (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    voucher_number text NOT NULL,
    voucher_date   date NOT NULL,
    narration      text NOT NULL DEFAULT '',
    total_minor    bigint NOT NULL DEFAULT 0,
    status         text NOT NULL DEFAULT 'posted' CHECK (status IN ('draft','posted','void')),
    created_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (institution_id, voucher_number)
);
CREATE INDEX vouchers_date_idx ON vouchers (institution_id, voucher_date DESC);

CREATE TABLE voucher_lines (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    voucher_id      uuid NOT NULL REFERENCES vouchers(id) ON DELETE CASCADE,
    account_head_id uuid NOT NULL REFERENCES account_heads(id) ON DELETE RESTRICT,
    debit_minor     bigint NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor    bigint NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    narration       text,
    CHECK ((debit_minor > 0 AND credit_minor = 0) OR (credit_minor > 0 AND debit_minor = 0))
);
CREATE INDEX voucher_lines_voucher_idx ON voucher_lines (institution_id, voucher_id);
CREATE INDEX voucher_lines_account_idx ON voucher_lines (institution_id, account_head_id);

CREATE TABLE cash_closings (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    institution_id  uuid NOT NULL REFERENCES institutions(id) ON DELETE CASCADE,
    business_date   date NOT NULL,
    opening_minor   bigint NOT NULL DEFAULT 0,
    collections_minor bigint NOT NULL DEFAULT 0,
    refunds_minor   bigint NOT NULL DEFAULT 0,
    closing_minor   bigint NOT NULL DEFAULT 0,
    counted_minor   bigint,
    variance_minor  bigint,
    closed_by       uuid REFERENCES users(id) ON DELETE SET NULL,
    closed_at       timestamptz,
    notes           text,
    UNIQUE (institution_id, business_date)
);
CREATE INDEX cash_closings_date_idx ON cash_closings (institution_id, business_date DESC);
