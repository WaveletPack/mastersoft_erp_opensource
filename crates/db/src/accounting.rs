//! Chart of accounts, vouchers and the trial balance.

use chrono::NaiveDate;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{DbError, DbResult};

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct AccountHeadRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct VoucherRow {
    pub id: Uuid,
    pub voucher_number: String,
    pub voucher_date: NaiveDate,
    pub narration: String,
    pub total_minor: i64,
    pub status: String,
    pub lines: i64,
}

#[derive(Debug, Clone, sqlx::FromRow, serde::Serialize, serde::Deserialize)]
pub struct TrialBalanceRow {
    pub account_head_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub debit_minor: i64,
    pub credit_minor: i64,
}

/// One side of a voucher line. Exactly one of debit/credit must be positive.
#[derive(Debug, Clone)]
pub struct NewVoucherLine {
    pub account_head_id: Uuid,
    pub debit_minor: i64,
    pub credit_minor: i64,
    pub narration: Option<String>,
}

pub async fn list_heads(conn: &mut PgConnection, tenant: Uuid) -> DbResult<Vec<AccountHeadRow>> {
    Ok(sqlx::query_as::<_, AccountHeadRow>(
        "SELECT id, code, name, kind, is_active
         FROM account_heads
         WHERE institution_id = $1
         ORDER BY code",
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}

pub async fn create_head(
    conn: &mut PgConnection,
    tenant: Uuid,
    code: &str,
    name: &str,
    kind: &str,
) -> DbResult<Uuid> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO account_heads (institution_id, code, name, kind)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(tenant)
    .bind(code.trim())
    .bind(name.trim())
    .bind(kind)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "account head"))?;
    Ok(id)
}

pub async fn list_vouchers(
    conn: &mut PgConnection,
    tenant: Uuid,
    limit: i64,
) -> DbResult<Vec<VoucherRow>> {
    Ok(sqlx::query_as::<_, VoucherRow>(
        "SELECT v.id, v.voucher_number, v.voucher_date, v.narration,
                v.total_minor, v.status,
                (SELECT count(*) FROM voucher_lines l WHERE l.voucher_id = v.id)::bigint AS lines
         FROM vouchers v
         WHERE v.institution_id = $1
         ORDER BY v.voucher_date DESC, v.voucher_number DESC
         LIMIT $2",
    )
    .bind(tenant)
    .bind(limit.clamp(1, 200))
    .fetch_all(conn)
    .await?)
}

/// Posts a balanced voucher. The caller supplies the tenant-scoped connection,
/// so RLS applies on top of the explicit institution filters.
pub async fn post_voucher(
    conn: &mut PgConnection,
    tenant: Uuid,
    voucher_date: NaiveDate,
    narration: &str,
    created_by: Uuid,
    lines: &[NewVoucherLine],
) -> DbResult<Uuid> {
    use campus_domain::DomainError;

    if lines.len() < 2 {
        return Err(DbError::Domain(DomainError::validation(
            "a voucher needs at least two lines",
        )));
    }
    let mut debit: i64 = 0;
    let mut credit: i64 = 0;
    for line in lines {
        if line.debit_minor < 0 || line.credit_minor < 0 {
            return Err(DbError::Domain(DomainError::validation(
                "voucher amounts cannot be negative",
            )));
        }
        if (line.debit_minor > 0) == (line.credit_minor > 0) {
            return Err(DbError::Domain(DomainError::validation(
                "each voucher line must be either a debit or a credit",
            )));
        }
        debit += line.debit_minor;
        credit += line.credit_minor;
    }
    if debit != credit || debit == 0 {
        return Err(DbError::Domain(DomainError::validation(
            "voucher debits and credits must balance and be non-zero",
        )));
    }
    for line in lines {
        let exists: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM account_heads
             WHERE institution_id = $1 AND id = $2 AND is_active",
        )
        .bind(tenant)
        .bind(line.account_head_id)
        .fetch_optional(&mut *conn)
        .await?;
        if exists.is_none() {
            return Err(DbError::Domain(DomainError::not_found("account head")));
        }
    }

    // Serialise voucher numbering per institution.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1::text))")
        .bind(tenant.to_string())
        .execute(&mut *conn)
        .await?;
    let (sequence,): (i64,) = sqlx::query_as(
        "SELECT count(*) + 1 FROM vouchers
         WHERE institution_id = $1 AND voucher_date = $2",
    )
    .bind(tenant)
    .bind(voucher_date)
    .fetch_one(&mut *conn)
    .await?;
    let number = format!("V-{}-{sequence:03}", voucher_date.format("%Y%m%d"));

    let (voucher_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO vouchers
           (institution_id, voucher_number, voucher_date, narration, total_minor, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(tenant)
    .bind(&number)
    .bind(voucher_date)
    .bind(narration.trim())
    .bind(debit)
    .bind(created_by)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| DbError::from_sqlx(e, "voucher"))?;

    for line in lines {
        sqlx::query(
            "INSERT INTO voucher_lines
               (institution_id, voucher_id, account_head_id, debit_minor, credit_minor, narration)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(tenant)
        .bind(voucher_id)
        .bind(line.account_head_id)
        .bind(line.debit_minor)
        .bind(line.credit_minor)
        .bind(line.narration.as_deref())
        .execute(&mut *conn)
        .await?;
    }
    Ok(voucher_id)
}

/// Posted debits and credits per account head.
pub async fn trial_balance(
    conn: &mut PgConnection,
    tenant: Uuid,
) -> DbResult<Vec<TrialBalanceRow>> {
    Ok(sqlx::query_as::<_, TrialBalanceRow>(
        r#"SELECT h.id AS account_head_id, h.code, h.name, h.kind,
                  coalesce(sum(l.debit_minor), 0)::bigint AS debit_minor,
                  coalesce(sum(l.credit_minor), 0)::bigint AS credit_minor
           FROM account_heads h
           LEFT JOIN (
               SELECT vl.account_head_id, vl.debit_minor, vl.credit_minor
               FROM voucher_lines vl
               JOIN vouchers v ON v.id = vl.voucher_id AND v.status = 'posted'
               WHERE vl.institution_id = $1
           ) l ON l.account_head_id = h.id
           WHERE h.institution_id = $1
           GROUP BY h.id, h.code, h.name, h.kind
           ORDER BY h.code"#,
    )
    .bind(tenant)
    .fetch_all(conn)
    .await?)
}
