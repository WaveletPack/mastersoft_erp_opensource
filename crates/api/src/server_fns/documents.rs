//! Document server functions: ID cards, certificates, hall tickets and
//! marksheets, returned as base64 PDFs for download.

use dioxus::prelude::*;

use crate::dto::{ApplicantDocumentItem, AttachmentData, AttachmentItem};

#[cfg(feature = "server")]
fn parse_id(value: &str) -> Result<uuid::Uuid, ServerFnError> {
    uuid::Uuid::parse_str(value).map_err(|_| ServerFnError::new("invalid identifier"))
}

/// Stores a generated PDF on disk and records it in `attachments`, so issued
/// documents remain retrievable after the download.
#[cfg(feature = "server")]
async fn persist_document(
    context: &crate::server::auth::AuthContext,
    owner_entity: &str,
    owner_id: uuid::Uuid,
    file_name: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<(), ServerFnError> {
    use crate::server::storage;
    let object = storage::put(context.institution.id, owner_entity, file_name, bytes).await?;
    let mut tx = crate::server_fns::data::tenant_tx(context).await?;
    let inserted = campus_db::attachments::insert_attachment(
        &mut tx,
        context.institution.id,
        owner_entity,
        owner_id,
        file_name,
        &object.storage_key,
        content_type,
        object.size_bytes,
        Some(&object.checksum),
        context.user.id,
    )
    .await;
    match inserted {
        Ok(_) => {
            tx.commit().await.map_err(crate::server_fns::api_err)?;
            Ok(())
        }
        Err(err) => {
            let _ = storage::remove(&object.storage_key).await;
            Err(crate::server_fns::api_err(err))
        }
    }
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
    persist_document(
        &context,
        "student",
        id,
        "id-card.pdf",
        "application/pdf",
        &pdf,
    )
    .await?;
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
    let file_name = format!("{kind}-{}.pdf", serial.0);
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
    persist_document(&context, "student", id, &file_name, "application/pdf", &pdf).await?;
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
    let file_name = format!("offer-{application_no}.pdf");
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
    let object =
        crate::server::storage::put(context.institution.id, "applicant", &file_name, &pdf).await?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let inserted = campus_db::admissions::insert_applicant_document(
        &mut tx,
        context.institution.id,
        id,
        "offer_letter",
        &file_name,
        &object.storage_key,
        "application/pdf",
        object.size_bytes,
        Some("Generated offer letter"),
    )
    .await;
    match inserted {
        Ok(_) => tx.commit().await.map_err(crate::server_fns::api_err)?,
        Err(err) => {
            let _ = crate::server::storage::remove(&object.storage_key).await;
            return Err(crate::server_fns::api_err(err));
        }
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

#[server]
pub async fn student_attachments(student_id: String) -> Result<Vec<AttachmentItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows =
        campus_db::attachments::list_attachments(&mut tx, context.institution.id, "student", id)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| AttachmentItem {
            id: row.id.to_string(),
            owner_entity: row.owner_entity,
            owner_id: row.owner_id.to_string(),
            file_name: row.file_name,
            content_type: row.content_type,
            size_bytes: row.size_bytes,
            uploaded_by_name: row.uploaded_by_name,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn attachment_download(
    attachment_id: String,
) -> Result<Option<AttachmentData>, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&attachment_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row = campus_db::attachments::get_attachment(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let bytes = storage::get(&row.storage_key).await?;
    Ok(Some(AttachmentData {
        file_name: row.file_name,
        content_type: row.content_type,
        data_base64: {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.encode(bytes)
        },
    }))
}

#[server]
pub async fn applicant_documents(
    applicant_id: String,
) -> Result<Vec<ApplicantDocumentItem>, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Admissions, Action::View)).await?;
    let id = parse_id(&applicant_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let rows = campus_db::admissions::list_applicant_documents(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| ApplicantDocumentItem {
            id: row.id.to_string(),
            applicant_id: row.applicant_id.to_string(),
            kind: row.kind,
            file_name: row.file_name,
            content_type: row.content_type,
            size_bytes: row.size_bytes,
            status: row.status,
            notes: row.notes,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

#[server]
pub async fn applicant_document_download(
    document_id: String,
) -> Result<Option<AttachmentData>, ServerFnError> {
    use crate::server::{auth, storage};
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Admissions, Action::View)).await?;
    let id = parse_id(&document_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let row = campus_db::admissions::get_applicant_document(&mut tx, context.institution.id, id)
        .await
        .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let bytes = storage::get(&row.storage_key).await?;
    Ok(Some(AttachmentData {
        file_name: row.file_name,
        content_type: row.content_type,
        data_base64: {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.encode(bytes)
        },
    }))
}

#[server]
pub async fn applicant_document_verify(
    document_id: String,
    status: String,
    notes: Option<String>,
) -> Result<bool, ServerFnError> {
    use crate::server::auth;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Admissions, Action::Update)).await?;
    let id = parse_id(&document_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let changed = campus_db::admissions::set_applicant_document_status(
        &mut tx,
        context.institution.id,
        id,
        &status,
        notes.as_deref(),
        context.user.id,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(changed)
}

/// Consolidated transcript across every published term, as a base64 PDF.
#[server]
#[allow(clippy::type_complexity)]
pub async fn student_transcript_pdf(student_id: String) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{MarksheetCourse, TranscriptDocument, TranscriptTerm, transcript_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Students, Action::View)).await?;
    let id = parse_id(&student_id)?;
    let mut tx = crate::server_fns::data::tenant_tx(&context).await?;
    let student: Option<(String, String, Option<String>)> = sqlx::query_as(
        r#"SELECT s.full_name, s.admission_number, p.name
           FROM students s LEFT JOIN programs p ON p.id = s.program_id
           WHERE s.institution_id = $1 AND s.id = $2 AND s.deleted_at IS NULL"#,
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((name, admission, program)) = student else {
        return Err(ServerFnError::new("student not found"));
    };
    let results: Vec<(uuid::Uuid, String, Option<i32>, Option<i32>)> = sqlx::query_as(
        "SELECT r.id, t.name, r.sgpa_hundredths, r.cgpa_hundredths
         FROM results r JOIN terms t ON t.id = r.term_id
         WHERE r.institution_id = $1 AND r.student_id = $2 AND r.status = 'published'
         ORDER BY t.starts_on, t.sequence",
    )
    .bind(context.institution.id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    if results.is_empty() {
        return Err(ServerFnError::new(
            "no published results yet; a transcript needs at least one",
        ));
    }
    let cgpa = results
        .iter()
        .rev()
        .find_map(|(_, _, _, cgpa)| *cgpa)
        .map(|hundredths| f64::from(hundredths) / 100.0);
    let mut terms = Vec::new();
    for (result_id, term, sgpa, _) in &results {
        let courses: Vec<(String, String, i16, Option<String>, Option<i16>, String)> =
            sqlx::query_as(
                "SELECT sub.code, sub.name, rc.credits, rc.grade, rc.points,
                        CASE WHEN rc.is_pass THEN 'pass' ELSE 'fail' END
                 FROM result_courses rc JOIN subjects sub ON sub.id = rc.subject_id
                 WHERE rc.institution_id = $1 AND rc.result_id = $2
                 ORDER BY sub.code",
            )
            .bind(context.institution.id)
            .bind(result_id)
            .fetch_all(&mut *tx)
            .await
            .map_err(crate::server_fns::api_err)?;
        terms.push(TranscriptTerm {
            term: term.clone(),
            courses: courses
                .into_iter()
                .map(
                    |(code, title, credits, grade, points, status)| MarksheetCourse {
                        code,
                        title,
                        credits: i32::from(credits),
                        grade: grade.unwrap_or_default(),
                        points: points.map(f64::from),
                        status,
                    },
                )
                .collect(),
            sgpa: sgpa.map(|hundredths| f64::from(hundredths) / 100.0),
        });
    }
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let pdf = transcript_pdf(&TranscriptDocument {
        institution: context.institution.name.clone(),
        student_name: name,
        admission_number: admission,
        program: program.unwrap_or_default(),
        cgpa,
        terms,
    });
    let file_name = format!("transcript-{}.pdf", student_id);
    persist_document(&context, "student", id, &file_name, "application/pdf", &pdf).await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

/// Library membership card for a student, as a base64 PDF.
#[server]
pub async fn library_member_card_pdf(student_id: String) -> Result<String, ServerFnError> {
    use crate::server::{
        auth,
        documents::{LibraryCardDocument, library_card_pdf},
    };
    use base64::Engine;
    use campus_domain::rbac::{Action, Module, Permission};
    let context = auth::require(Permission::new(Module::Library, Action::View)).await?;
    let id = parse_id(&student_id)?;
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
    let valid_until: Option<(chrono::NaiveDate,)> = sqlx::query_as(
        "SELECT ends_on FROM academic_years WHERE institution_id = $1 ORDER BY is_current DESC, ends_on DESC LIMIT 1",
    )
    .bind(context.institution.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    let member_no = format!("LIB-{admission}");
    let pdf = library_card_pdf(&LibraryCardDocument {
        institution: context.institution.name.clone(),
        student_name: name,
        admission_number: admission,
        program: program.unwrap_or_default(),
        member_no,
        valid_until: valid_until
            .map(|(d,)| d.format("%d %b %Y").to_string())
            .unwrap_or_else(|| "On graduation".into()),
    });
    persist_document(
        &context,
        "student",
        id,
        "library-card.pdf",
        "application/pdf",
        &pdf,
    )
    .await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(pdf))
}

/// The kinds of supporting document an applicant can upload.
pub const APPLICANT_DOCUMENT_KINDS: [&str; 5] =
    ["photo", "id_proof", "marksheet", "certificate", "other"];

/// One megabyte keeps the base64 payload inside the server's request limit.
#[cfg(feature = "server")]
const MAX_APPLICANT_UPLOAD_BYTES: usize = 1_000_000;

/// Identifies a document by its leading bytes; the client's claimed type is
/// never trusted.
#[cfg(feature = "server")]
fn sniff_document(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else {
        None
    }
}

#[cfg(feature = "server")]
fn safe_stem(file_name: &str, fallback: &str) -> String {
    let stem = file_name
        .rsplit('/')
        .next()
        .and_then(|name| name.split('.').next())
        .unwrap_or("");
    let cleaned: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(60)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Documents an applicant has uploaded, by application number and email.
#[server]
pub async fn public_applicant_documents(
    institution_code: String,
    application_no: String,
    email: String,
) -> Result<Vec<ApplicantDocumentItem>, ServerFnError> {
    let (institution_id, mut tx) =
        crate::server_fns::admissions::public_tenant(&institution_code).await?;
    let applicant = campus_db::admissions::find_public_applicant(
        &mut tx,
        institution_id,
        &application_no,
        &email,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((applicant_id, _)) = applicant else {
        tx.commit().await.map_err(crate::server_fns::api_err)?;
        return Err(ServerFnError::new(
            "no application matches that number and email",
        ));
    };
    let rows =
        campus_db::admissions::list_applicant_documents(&mut tx, institution_id, applicant_id)
            .await
            .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(rows
        .into_iter()
        .map(|row| ApplicantDocumentItem {
            id: row.id.to_string(),
            applicant_id: row.applicant_id.to_string(),
            kind: row.kind,
            file_name: row.file_name,
            content_type: row.content_type,
            size_bytes: row.size_bytes,
            status: row.status,
            notes: row.notes,
            created_at: row.created_at.to_rfc3339(),
        })
        .collect())
}

/// Uploads a supporting document (PDF, PNG or JPEG, at most 1 MB) for an
/// application. The application number plus its email act as the credential.
#[server]
pub async fn public_applicant_upload(
    institution_code: String,
    application_no: String,
    email: String,
    kind: String,
    file_name: String,
    data_base64: String,
) -> Result<String, ServerFnError> {
    use crate::server::storage;
    use base64::Engine;
    if !APPLICANT_DOCUMENT_KINDS.contains(&kind.as_str()) {
        return Err(ServerFnError::new("unknown document kind"));
    }
    if data_base64.len() > MAX_APPLICANT_UPLOAD_BYTES / 3 * 4 + 8 {
        return Err(ServerFnError::new("the file must be at most 1 MB"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64.as_bytes())
        .map_err(|_| ServerFnError::new("the file could not be read"))?;
    if bytes.is_empty() || bytes.len() > MAX_APPLICANT_UPLOAD_BYTES {
        return Err(ServerFnError::new(
            "the file must be between 1 byte and 1 MB",
        ));
    }
    let Some((content_type, extension)) = sniff_document(&bytes) else {
        return Err(ServerFnError::new(
            "only PDF, PNG and JPEG files are accepted",
        ));
    };
    let (institution_id, mut tx) =
        crate::server_fns::admissions::public_tenant(&institution_code).await?;
    let applicant = campus_db::admissions::find_public_applicant(
        &mut tx,
        institution_id,
        &application_no,
        &email,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    let Some((applicant_id, _)) = applicant else {
        tx.commit().await.map_err(crate::server_fns::api_err)?;
        return Err(ServerFnError::new(
            "no application matches that number and email",
        ));
    };
    let file_name = format!("{}.{extension}", safe_stem(&file_name, &kind));
    let stored = storage::put(
        institution_id,
        &format!("applicant-{applicant_id}"),
        &file_name,
        &bytes,
    )
    .await?;
    let id = campus_db::admissions::insert_applicant_document(
        &mut tx,
        institution_id,
        applicant_id,
        &kind,
        &file_name,
        &stored.storage_key,
        content_type,
        stored.size_bytes,
        None,
    )
    .await
    .map_err(crate::server_fns::api_err)?;
    tx.commit().await.map_err(crate::server_fns::api_err)?;
    Ok(id.to_string())
}
