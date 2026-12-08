//! Document server functions: ID cards, certificates, hall tickets and
//! marksheets, returned as base64 PDFs for download.

use dioxus::prelude::*;

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

#[server]
#[allow(clippy::type_complexity)]
pub async fn student_id_card_pdf(student_id: String) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{IdCardDocument, id_card_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"SELECT s.full_name, s.admission_number, p.name, sec.name,
                      s.metadata->>'blood_group', s.emergency_contact->>'phone'
               FROM students s
               LEFT JOIN programs p ON p.id = s.program_id
               LEFT JOIN sections sec ON sec.id = s.section_id
               WHERE s.institution_id = $1 AND s.id = $2 AND s.deleted_at IS NULL"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((name, admission, program, section, blood, emergency)) = row else {
        return Err(ServerFnError::new("student not found"));
    };
    let valid_until: Option<(chrono::NaiveDate,)> = sqlx::query_as(
        "SELECT ends_on FROM academic_years WHERE institution_id = $1 ORDER BY is_current DESC, ends_on DESC LIMIT 1",
    )
    .bind(context.institution.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let pdf = id_card_pdf(&IdCardDocument {
        institution: context.institution.name.clone(),
        student_name: name,
        admission_number: admission,
        program: program.unwrap_or_default(),
        section,
        blood_group: blood,
        valid_until: valid_until
            .map(|(d,)| d.format("%d %b %Y").to_string())
            .unwrap_or_else(|| "On graduation".into()),
        emergency_contact: emergency,
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

#[server]
pub async fn student_certificate_pdf(
    student_id: String,
    kind: String,
) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{CertificateDocument, certificate_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let allowed = ["bonafide", "transfer", "character", "conduct"];
    if !allowed.contains(&kind.as_str()) {
        return Err(ServerFnError::new("unknown certificate kind"));
    }
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        r#"SELECT s.full_name, s.admission_number, p.name
           FROM students s LEFT JOIN programs p ON p.id = s.program_id
           WHERE s.institution_id = $1 AND s.id = $2 AND s.deleted_at IS NULL"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((name, admission, program)) = row else {
        return Err(ServerFnError::new("student not found"));
    };
    let issued_on = chrono::Utc::now().date_naive();
    let serial: (String,) = sqlx::query_as(
        "INSERT INTO certificates (institution_id, student_id, kind, serial_no, issued_on, issued_by)
         VALUES ($1,$2,$3,'CERT-' || to_char(now(),'YYYYMMDD') || '-' || upper(substr(replace(gen_random_uuid()::text,'-',''),1,6)), $4, $5)
         RETURNING serial_no",
    )
    .bind(context.institution.id)
    .bind(id)
    .bind(&kind)
    .bind(issued_on)
    .bind(context.user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let program = program.unwrap_or_else(|| "the program".into());
    let (title, body) = match kind.as_str() {
        "bonafide" => (
            "Bonafide Certificate",
            format!("is a bonafide student of this institution, currently enrolled in {program}."),
        ),
        "transfer" => (
            "Transfer Certificate",
            format!(
                "has been a student of {program} at this institution and is being transferred with all dues settled."
            ),
        ),
        "character" => (
            "Character Certificate",
            format!(
                "was a student of {program} at this institution and bears a good moral character."
            ),
        ),
        _ => (
            "Conduct Certificate",
            format!(
                "is a student of {program} and has maintained good conduct during their studies."
            ),
        ),
    };
    let pdf = certificate_pdf(&CertificateDocument {
        institution: context.institution.name.clone(),
        title: title.into(),
        serial: serial.0,
        student_name: name,
        admission_number: admission,
        body,
        issued_on,
        signatory: "Registrar".into(),
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

#[server]
#[allow(clippy::type_complexity)]
pub async fn exam_hall_ticket_pdf(
    event_id: String,
    student_id: String,
) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{HallTicketDocument, hall_ticket_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Exams, Action::View)).await?;
    let event = parse_id(&event_id)?;
    let student = parse_id(&student_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(
        String,
        String,
        chrono::NaiveDate,
        Option<chrono::NaiveTime>,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        r#"SELECT e.name, sub.name, e.exam_date, e.start_time,
                      st.full_name, st.admission_number, st.roll_number,
                      er.seat_no, er.room
               FROM exam_events e
               JOIN subjects sub ON sub.id = e.subject_id
               JOIN students st ON st.institution_id = e.institution_id AND st.id = $2
               LEFT JOIN exam_registrations er ON er.exam_event_id = e.id AND er.student_id = st.id
               WHERE e.institution_id = $1 AND e.id = $3"#,
    )
    .bind(context.institution.id)
    .bind(student)
    .bind(event)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((exam_name, subject, exam_date, start_time, name, admission, roll, seat, room)) = row
    else {
        return Err(ServerFnError::new("exam or student not found"));
    };
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let pdf = hall_ticket_pdf(&HallTicketDocument {
        institution: context.institution.name.clone(),
        exam_name,
        subject,
        exam_date,
        start_time: start_time.map(|t| t.format("%H:%M").to_string()),
        room,
        student_name: name,
        admission_number: admission,
        roll_number: roll,
        seat_number: seat,
        instructions: vec![
            "Carry this hall ticket and a photo ID to the examination hall.".into(),
            "Electronic devices are not permitted.".into(),
            "Report 30 minutes before the scheduled start.".into(),
        ],
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

#[server]
#[allow(clippy::type_complexity)]
pub async fn result_marksheet_pdf(result_id: String) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{MarksheetCourse, MarksheetDocument, marksheet_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Results, Action::View)).await?;
    let id = parse_id(&result_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(
        String,
        String,
        Option<String>,
        String,
        Option<i32>,
        Option<i32>,
        String,
        Option<chrono::DateTime<chrono::Utc>>,
    )> = sqlx::query_as(
        r#"SELECT st.full_name, st.admission_number, p.name, t.name,
                      r.sgpa_hundredths, r.cgpa_hundredths, r.status, r.published_at
               FROM results r
               JOIN students st ON st.id = r.student_id
               JOIN terms t ON t.id = r.term_id
               LEFT JOIN programs p ON p.id = st.program_id
               WHERE r.institution_id = $1 AND r.id = $2"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((name, admission, program, term, sgpa, cgpa, status, published)) = row else {
        return Err(ServerFnError::new("result not found"));
    };
    let courses: Vec<(String, String, i16, Option<String>, Option<i16>, String)> = sqlx::query_as(
        "SELECT sub.code, sub.name, rc.credits, rc.grade, rc.points,
                CASE WHEN rc.is_pass THEN 'pass' ELSE 'fail' END
         FROM result_courses rc JOIN subjects sub ON sub.id = rc.subject_id
         WHERE rc.institution_id = $1 AND rc.result_id = $2
         ORDER BY sub.code",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let pdf = marksheet_pdf(&MarksheetDocument {
        institution: context.institution.name.clone(),
        student_name: name,
        admission_number: admission,
        program: program.unwrap_or_default(),
        term,
        courses: courses
            .into_iter()
            .map(
                |(code, title, credits, grade, points, status)| MarksheetCourse {
                    code,
                    title,
                    credits: i32::from(credits),
                    grade: grade.unwrap_or_else(|| "-".into()),
                    points: points.map(f64::from),
                    status,
                },
            )
            .collect(),
        sgpa: sgpa.map(|v| f64::from(v) / 100.0),
        cgpa: cgpa.map(|v| f64::from(v) / 100.0),
        status,
        published_on: published,
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

#[server]
#[allow(clippy::type_complexity)]
pub async fn admission_offer_letter_pdf(applicant_id: String) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{OfferLetterDocument, offer_letter_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Admissions, Action::View)).await?;
    let id = parse_id(&applicant_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row: Option<(
        String,
        String,
        String,
        String,
        String,
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        r#"SELECT a.full_name, a.application_no, c.name, p.name,
                  o.seat_category, o.seat_kind, o.offered_at, o.expires_at
           FROM applicants a
           JOIN admission_cycles c ON c.id = a.cycle_id
           JOIN admission_offers o ON o.applicant_id = a.id AND o.institution_id = a.institution_id
           JOIN programs p ON p.id = o.program_id
           WHERE a.institution_id = $1 AND a.id = $2"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((
        name,
        application_no,
        cycle,
        program,
        seat_category,
        seat_kind,
        offered_on,
        expires_on,
    )) = row
    else {
        return Err(ServerFnError::new("no offer exists for this applicant"));
    };
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let pdf = offer_letter_pdf(&OfferLetterDocument {
        institution: context.institution.name.clone(),
        cycle_name: cycle,
        applicant_name: name,
        application_no,
        program,
        seat_category,
        seat_kind,
        offered_on,
        expires_on,
    });
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}
