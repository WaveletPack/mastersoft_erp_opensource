//! Minimal PDF writer and institutional documents.
//!
//! The writer emits uncompressed PDF 1.4 with the standard Helvetica fonts, so
//! receipts and certificates need no external toolchain and stay fully Rust.
//! Text is escaped; non-WinAnsi characters are transliterated to `?` because
//! the base-14 fonts cannot represent them.

use campus_domain::Money;
use chrono::{DateTime, Utc};

const PAGE_WIDTH: f64 = 595.0; // A4
const PAGE_HEIGHT: f64 = 842.0;

struct Page {
    content: String,
}

/// Incremental PDF document builder.
pub struct PdfBuilder {
    pages: Vec<Page>,
    current: String,
}

impl Default for PdfBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfBuilder {
    pub fn new() -> Self {
        Self {
            pages: Vec::new(),
            current: String::new(),
        }
    }

    fn flush_page(&mut self) {
        if !self.current.is_empty() {
            self.pages.push(Page {
                content: std::mem::take(&mut self.current),
            });
        }
    }

    /// Starts a new page. Draw the next page's header yourself.
    pub fn page_break(&mut self) {
        self.flush_page();
    }

    /// Draws single-line text. Coordinates are from the bottom-left corner.
    pub fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, value: &str) {
        let font = if bold { "F2" } else { "F1" };
        let escaped = escape_pdf_text(value);
        self.current.push_str(&format!(
            "BT /{font} {size} Tf {x:.2} {y:.2} Td ({escaped}) Tj ET\n"
        ));
    }

    /// Right-aligned text.
    pub fn text_right(&mut self, right_x: f64, y: f64, size: f64, bold: bool, value: &str) {
        // Helvetica average glyph width ~0.5em; good enough for alignment.
        let width = value.chars().count() as f64 * size * 0.5;
        self.text((right_x - width).max(0.0), y, size, bold, value);
    }

    pub fn rule(&mut self, x1: f64, y: f64, x2: f64, width: f64) {
        self.current
            .push_str(&format!("{width} w {x1:.2} {y:.2} m {x2:.2} {y:.2} l S\n"));
    }

    /// Wraps text to `max_chars` and returns the y coordinate after drawing.
    pub fn paragraph(
        &mut self,
        x: f64,
        mut y: f64,
        size: f64,
        max_chars: usize,
        value: &str,
    ) -> f64 {
        for chunk in wrap(value, max_chars) {
            self.text(x, y, size, false, &chunk);
            y -= size + 4.0;
        }
        y
    }

    /// Serializes the document to PDF bytes.
    pub fn build(mut self) -> Vec<u8> {
        self.flush_page();
        if self.pages.is_empty() {
            self.pages.push(Page {
                content: String::new(),
            });
        }

        let page_count = self.pages.len();
        // Object numbering: 1 catalog, 2 pages, 3 font F1, 4 font F2,
        // then (page, content) pairs starting at 5.
        let first_page_obj = 5;
        let mut kids = String::new();
        for index in 0..page_count {
            let page_obj = first_page_obj + index * 2;
            kids.push_str(&format!("{page_obj} 0 R "));
        }

        let mut objects: Vec<String> = Vec::new();
        objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
        objects.push(format!(
            "<< /Type /Pages /Kids [{kids}] /Count {page_count} >>"
        ));
        objects.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_string(),
        );
        objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_string());

        for page in &self.pages {
            let content_obj = objects.len() + 2;
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_obj} 0 R >>"
            ));
            objects.push(format!(
                "<< /Length {} >>\nstream\n{}endstream",
                page.content.len(),
                page.content
            ));
        }

        let mut out = String::from("%PDF-1.4\n%\u{00e2}\u{00e3}\u{00cf}\u{00d3}\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
        }
        let xref_offset = out.len();
        out.push_str(&format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len() + 1
        ));
        for offset in &offsets {
            out.push_str(&format!("{offset:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        ));
        out.into_bytes()
    }
}

fn escape_pdf_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            '\n' | '\r' => out.push(' '),
            c if (c as u32) < 256 => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn wrap(value: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in value.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Data printed on a fee receipt.
#[derive(Debug, Clone)]
pub struct ReceiptDocument {
    pub institution: String,
    pub address: String,
    pub receipt_number: String,
    pub student_name: String,
    pub admission_number: String,
    pub invoice_number: String,
    pub amount: Money,
    pub method: String,
    pub paid_at: DateTime<Utc>,
    pub recorded_by: Option<String>,
    pub remaining: Money,
}

/// Renders an A4 fee receipt with header, amount box and footer.
pub fn receipt_pdf(document: &ReceiptDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 790.0, 20.0, true, &document.institution);
    pdf.text(50.0, 770.0, 9.0, false, &document.address);
    pdf.text_right(545.0, 790.0, 10.0, false, "FEE RECEIPT");
    pdf.rule(50.0, 758.0, 545.0, 1.0);

    pdf.text(50.0, 730.0, 11.0, true, "Receipt number");
    pdf.text(200.0, 730.0, 11.0, false, &document.receipt_number);
    pdf.text(
        50.0,
        710.0,
        10.0,
        false,
        &format!(
            "Paid on: {}",
            document.paid_at.format("%d %b %Y, %H:%M UTC")
        ),
    );
    pdf.text(
        50.0,
        690.0,
        10.0,
        false,
        &format!("Method: {}", document.method),
    );

    pdf.rule(50.0, 675.0, 545.0, 0.5);

    pdf.text(50.0, 650.0, 11.0, true, "Student");
    pdf.text(200.0, 650.0, 11.0, false, &document.student_name);
    pdf.text(50.0, 630.0, 11.0, true, "Admission number");
    pdf.text(200.0, 630.0, 11.0, false, &document.admission_number);
    pdf.text(50.0, 610.0, 11.0, true, "Invoice");
    pdf.text(200.0, 610.0, 11.0, false, &document.invoice_number);

    pdf.rule(50.0, 595.0, 545.0, 0.5);

    pdf.text(50.0, 565.0, 13.0, true, "Amount received");
    pdf.text_right(545.0, 565.0, 16.0, true, &document.amount.format_inr());
    pdf.text_right(
        545.0,
        540.0,
        10.0,
        false,
        &format!("Balance after payment: {}", document.remaining.format_inr()),
    );

    pdf.rule(50.0, 515.0, 545.0, 0.5);

    pdf.text(
        50.0,
        490.0,
        9.0,
        false,
        "This is a computer-generated receipt.",
    );
    if let Some(recorded_by) = &document.recorded_by {
        pdf.text(
            50.0,
            476.0,
            9.0,
            false,
            &format!("Recorded by: {recorded_by}"),
        );
    }
    pdf.text(50.0, 100.0, 9.0, false, "Authorised signatory");
    pdf.rule(50.0, 95.0, 220.0, 0.5);

    pdf.build()
}

/// A4 hall ticket for one exam event and student.
#[derive(Debug, Clone)]
pub struct HallTicketDocument {
    pub institution: String,
    pub exam_name: String,
    pub subject: String,
    pub exam_date: chrono::NaiveDate,
    pub start_time: Option<String>,
    pub room: Option<String>,
    pub student_name: String,
    pub admission_number: String,
    pub roll_number: Option<String>,
    pub seat_number: Option<String>,
    pub instructions: Vec<String>,
}

pub fn hall_ticket_pdf(document: &HallTicketDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 800.0, 18.0, true, &document.institution);
    pdf.text_right(545.0, 800.0, 10.0, false, "HALL TICKET");
    pdf.rule(50.0, 790.0, 545.0, 1.0);
    pdf.text(50.0, 765.0, 12.0, true, &document.exam_name);
    pdf.text(
        50.0,
        748.0,
        10.0,
        false,
        &format!("Subject: {}", document.subject),
    );
    pdf.text(
        50.0,
        732.0,
        10.0,
        false,
        &format!("Date: {}", document.exam_date),
    );
    if let Some(time) = &document.start_time {
        pdf.text(250.0, 732.0, 10.0, false, &format!("Time: {time}"));
    }
    if let Some(room) = &document.room {
        pdf.text(400.0, 732.0, 10.0, false, &format!("Room: {room}"));
    }

    pdf.rule(50.0, 720.0, 545.0, 0.5);
    pdf.text(50.0, 698.0, 11.0, true, &document.student_name);
    pdf.text(
        50.0,
        682.0,
        10.0,
        false,
        &format!("Admission no: {}", document.admission_number),
    );
    if let Some(roll) = &document.roll_number {
        pdf.text(250.0, 682.0, 10.0, false, &format!("Roll no: {roll}"));
    }
    if let Some(seat) = &document.seat_number {
        pdf.text(420.0, 682.0, 10.0, false, &format!("Seat: {seat}"));
    }

    pdf.rule(50.0, 670.0, 545.0, 0.5);
    pdf.text(50.0, 650.0, 11.0, true, "Instructions");
    let mut y = 632.0;
    for (index, instruction) in document.instructions.iter().enumerate() {
        y = pdf.paragraph(50.0, y, 9.0, 100, &format!("{}. {instruction}", index + 1));
    }
    pdf.text(50.0, 120.0, 9.0, false, "Candidate signature");
    pdf.rule(50.0, 115.0, 220.0, 0.5);
    pdf.text(350.0, 120.0, 9.0, false, "Controller of Examinations");
    pdf.rule(350.0, 115.0, 545.0, 0.5);
    pdf.build()
}

#[derive(Debug, Clone)]
pub struct MarksheetCourse {
    pub code: String,
    pub title: String,
    pub credits: i32,
    pub grade: String,
    pub points: Option<f64>,
    pub status: String,
}

/// A4 semester marksheet.
#[derive(Debug, Clone)]
pub struct MarksheetDocument {
    pub institution: String,
    pub student_name: String,
    pub admission_number: String,
    pub program: String,
    pub term: String,
    pub courses: Vec<MarksheetCourse>,
    pub sgpa: Option<f64>,
    pub cgpa: Option<f64>,
    pub status: String,
    pub published_on: Option<DateTime<Utc>>,
}

pub fn marksheet_pdf(document: &MarksheetDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 800.0, 18.0, true, &document.institution);
    pdf.text_right(545.0, 800.0, 10.0, false, "GRADE SHEET");
    pdf.rule(50.0, 790.0, 545.0, 1.0);
    pdf.text(50.0, 765.0, 11.0, true, &document.student_name);
    pdf.text(
        50.0,
        748.0,
        9.0,
        false,
        &format!("{} · {}", document.admission_number, document.program),
    );
    pdf.text(50.0, 732.0, 9.0, false, &document.term);

    let mut y = 705.0;
    pdf.text(50.0, y, 9.0, true, "Code");
    pdf.text(120.0, y, 9.0, true, "Course");
    pdf.text(390.0, y, 9.0, true, "Cr");
    pdf.text(425.0, y, 9.0, true, "Grade");
    pdf.text(480.0, y, 9.0, true, "Points");
    y -= 4.0;
    pdf.rule(50.0, y, 545.0, 0.5);
    y -= 16.0;
    for course in &document.courses {
        pdf.text(50.0, y, 9.0, false, &course.code);
        pdf.text(
            120.0,
            y,
            9.0,
            false,
            &course.title.chars().take(45).collect::<String>(),
        );
        pdf.text(390.0, y, 9.0, false, &course.credits.to_string());
        pdf.text(425.0, y, 9.0, false, &course.grade);
        pdf.text(
            480.0,
            y,
            9.0,
            false,
            &course
                .points
                .map(|p| format!("{p:.2}"))
                .unwrap_or_else(|| "-".into()),
        );
        y -= 16.0;
    }
    pdf.rule(50.0, y + 6.0, 545.0, 0.5);
    y -= 10.0;
    pdf.text(
        50.0,
        y,
        11.0,
        true,
        &format!(
            "SGPA: {}",
            document
                .sgpa
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "-".into())
        ),
    );
    pdf.text(
        250.0,
        y,
        11.0,
        true,
        &format!(
            "CGPA: {}",
            document
                .cgpa
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "-".into())
        ),
    );
    pdf.text(430.0, y, 9.0, false, &document.status);
    if let Some(published) = document.published_on {
        pdf.text(
            50.0,
            90.0,
            8.0,
            false,
            &format!("Published {}", published.format("%d %b %Y")),
        );
    }
    pdf.text(350.0, 90.0, 9.0, false, "Registrar");
    pdf.rule(350.0, 85.0, 545.0, 0.5);
    pdf.build()
}

/// Student identity card (drawn on A4 for standard printing).
#[derive(Debug, Clone)]
pub struct IdCardDocument {
    pub institution: String,
    pub student_name: String,
    pub admission_number: String,
    pub program: String,
    pub section: Option<String>,
    pub blood_group: Option<String>,
    pub valid_until: String,
    pub emergency_contact: Option<String>,
}

pub fn id_card_pdf(document: &IdCardDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    // Card outline.
    pdf.rule(60.0, 700.0, 535.0, 1.0);
    pdf.text(70.0, 675.0, 14.0, true, &document.institution);
    pdf.text(70.0, 658.0, 8.0, false, "STUDENT IDENTITY CARD");
    pdf.rule(70.0, 650.0, 525.0, 0.5);
    pdf.text(70.0, 625.0, 13.0, true, &document.student_name);
    pdf.text(
        70.0,
        608.0,
        9.0,
        false,
        &format!("Admission no: {}", document.admission_number),
    );
    pdf.text(
        70.0,
        592.0,
        9.0,
        false,
        &format!("Program: {}", document.program),
    );
    if let Some(section) = &document.section {
        pdf.text(70.0, 576.0, 9.0, false, &format!("Section: {section}"));
    }
    if let Some(blood) = &document.blood_group {
        pdf.text(70.0, 560.0, 9.0, false, &format!("Blood group: {blood}"));
    }
    if let Some(emergency) = &document.emergency_contact {
        pdf.text(70.0, 544.0, 9.0, false, &format!("Emergency: {emergency}"));
    }
    pdf.text(
        70.0,
        510.0,
        8.0,
        false,
        &format!("Valid until {}", document.valid_until),
    );
    // Photo placeholder.
    pdf.rule(400.0, 560.0, 520.0, 0.5);
    pdf.text(430.0, 540.0, 8.0, false, "Photo");
    pdf.rule(60.0, 495.0, 535.0, 1.0);
    pdf.build()
}

/// Generic certificate (bonafide, transfer, character, ...).
#[derive(Debug, Clone)]
pub struct CertificateDocument {
    pub institution: String,
    pub title: String,
    pub serial: String,
    pub student_name: String,
    pub admission_number: String,
    pub body: String,
    pub issued_on: chrono::NaiveDate,
    pub signatory: String,
}

pub fn certificate_pdf(document: &CertificateDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 790.0, 18.0, true, &document.institution);
    pdf.text_right(545.0, 790.0, 9.0, false, &document.serial);
    pdf.rule(50.0, 780.0, 545.0, 1.0);
    pdf.text_right(545.0, 745.0, 16.0, true, &document.title.to_uppercase());
    let mut y = 700.0;
    y = pdf.paragraph(
        50.0,
        y,
        11.0,
        92,
        &format!(
            "This is to certify that {} (Admission no. {}),",
            document.student_name, document.admission_number
        ),
    );
    y -= 10.0;
    for chunk in wrap_public(&document.body, 92) {
        pdf.text(50.0, y, 11.0, false, &chunk);
        y -= 19.0;
    }
    pdf.text(
        50.0,
        140.0,
        10.0,
        false,
        &format!("Issued on {}", document.issued_on),
    );
    pdf.text(350.0, 140.0, 10.0, false, &document.signatory);
    pdf.rule(350.0, 135.0, 545.0, 0.5);
    pdf.build()
}

/// Offer of admission letter for an applicant.
#[derive(Debug, Clone)]
pub struct OfferLetterDocument {
    pub institution: String,
    pub cycle_name: String,
    pub applicant_name: String,
    pub application_no: String,
    pub program: String,
    pub seat_category: String,
    pub seat_kind: String,
    pub offered_on: DateTime<Utc>,
    pub expires_on: DateTime<Utc>,
}

pub fn offer_letter_pdf(document: &OfferLetterDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.text(50.0, 800.0, 18.0, true, &document.institution);
    pdf.text_right(545.0, 800.0, 10.0, false, "OFFER OF ADMISSION");
    pdf.rule(50.0, 790.0, 545.0, 1.0);
    pdf.text(
        50.0,
        765.0,
        10.0,
        false,
        &format!("Application no: {}", document.application_no),
    );
    pdf.text_right(
        545.0,
        765.0,
        10.0,
        false,
        &format!("Date: {}", document.offered_on.format("%d %b %Y")),
    );
    pdf.text(
        50.0,
        740.0,
        11.0,
        true,
        &format!("Dear {},", document.applicant_name),
    );

    let mut y = 716.0;
    for line in wrap(
        &format!(
            "We are pleased to offer you admission to {} for the {} admission cycle. \
             Your application has been evaluated on merit and you have been selected in \
             the {} category ({} seats).",
            document.program, document.cycle_name, document.seat_category, document.seat_kind
        ),
        90,
    ) {
        pdf.text(50.0, y, 10.0, false, &line);
        y -= 17.0;
    }

    y -= 6.0;
    pdf.text(50.0, y, 10.0, true, "Programme");
    pdf.text(180.0, y, 10.0, false, &document.program);
    y -= 16.0;
    pdf.text(50.0, y, 10.0, true, "Seat category");
    pdf.text(
        180.0,
        y,
        10.0,
        false,
        &format!("{} ({})", document.seat_category, document.seat_kind),
    );
    y -= 16.0;
    pdf.text(50.0, y, 10.0, true, "Offer valid until");
    pdf.text(
        180.0,
        y,
        10.0,
        false,
        &document
            .expires_on
            .format("%d %b %Y, %H:%M UTC")
            .to_string(),
    );

    y -= 30.0;
    pdf.text(50.0, y, 10.0, true, "Next steps");
    y -= 16.0;
    for (index, step) in [
        "Accept the offer from your applicant dashboard before the validity date.",
        "Pay the admission fee to confirm your seat.",
        "Upload any pending documents for verification.",
        "Report to the campus for enrolment and ID card issuance.",
    ]
    .iter()
    .enumerate()
    {
        y = pdf.paragraph(50.0, y, 9.0, 92, &format!("{}. {step}", index + 1));
        y -= 2.0;
    }

    y -= 10.0;
    for line in wrap(
        "This offer is subject to verification of the documents submitted with your \
         application. The institution reserves the right to withdraw the offer if any \
         information is found to be incorrect.",
        92,
    ) {
        pdf.text(50.0, y, 8.0, false, &line);
        y -= 13.0;
    }

    pdf.text(50.0, 120.0, 9.0, false, "Applicant signature");
    pdf.rule(50.0, 115.0, 220.0, 0.5);
    pdf.text(350.0, 120.0, 9.0, false, "Registrar / Admissions Officer");
    pdf.rule(350.0, 115.0, 545.0, 0.5);
    pdf.build()
}

/// One term of a student's transcript.
#[derive(Debug, Clone)]
pub struct TranscriptTerm {
    pub term: String,
    pub courses: Vec<MarksheetCourse>,
    pub sgpa: Option<f64>,
}

/// Consolidated grade transcript across every published term.
#[derive(Debug, Clone)]
pub struct TranscriptDocument {
    pub institution: String,
    pub student_name: String,
    pub admission_number: String,
    pub program: String,
    pub cgpa: Option<f64>,
    pub terms: Vec<TranscriptTerm>,
}

pub fn transcript_pdf(document: &TranscriptDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    let mut y = 800.0;
    pdf.text(50.0, y, 18.0, true, &document.institution);
    pdf.text_right(545.0, y, 10.0, false, "ACADEMIC TRANSCRIPT");
    y -= 10.0;
    pdf.rule(50.0, y, 545.0, 1.0);
    y -= 25.0;
    pdf.text(50.0, y, 11.0, true, &document.student_name);
    y -= 17.0;
    pdf.text(
        50.0,
        y,
        9.0,
        false,
        &format!("{} · {}", document.admission_number, document.program),
    );
    y -= 17.0;
    pdf.text(
        50.0,
        y,
        10.0,
        true,
        &format!(
            "Cumulative grade point average: {}",
            document
                .cgpa
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "-".into())
        ),
    );
    y -= 26.0;

    for term in &document.terms {
        if y < 150.0 {
            pdf.page_break();
            y = 800.0;
            pdf.text(50.0, y, 12.0, true, &document.institution);
            y -= 10.0;
            pdf.rule(50.0, y, 545.0, 0.5);
            y -= 22.0;
        }
        pdf.text(50.0, y, 11.0, true, &term.term);
        pdf.text_right(
            545.0,
            y,
            10.0,
            false,
            &format!(
                "SGPA {}",
                term.sgpa
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_else(|| "-".into())
            ),
        );
        y -= 16.0;
        pdf.text(50.0, y, 8.0, true, "Code");
        pdf.text(120.0, y, 8.0, true, "Course");
        pdf.text(390.0, y, 8.0, true, "Cr");
        pdf.text(425.0, y, 8.0, true, "Grade");
        pdf.text(480.0, y, 8.0, true, "Points");
        y -= 4.0;
        pdf.rule(50.0, y, 545.0, 0.5);
        y -= 14.0;
        for course in &term.courses {
            if y < 110.0 {
                pdf.page_break();
                y = 800.0;
                pdf.text(
                    50.0,
                    y,
                    12.0,
                    true,
                    &format!("{} · {}", document.institution, term.term),
                );
                y -= 10.0;
                pdf.rule(50.0, y, 545.0, 0.5);
                y -= 22.0;
            }
            pdf.text(50.0, y, 9.0, false, &course.code);
            pdf.text(
                120.0,
                y,
                9.0,
                false,
                &course.title.chars().take(45).collect::<String>(),
            );
            pdf.text(390.0, y, 9.0, false, &course.credits.to_string());
            pdf.text(425.0, y, 9.0, false, &course.grade);
            pdf.text(
                480.0,
                y,
                9.0,
                false,
                &course
                    .points
                    .map(|p| format!("{p:.2}"))
                    .unwrap_or_else(|| "-".into()),
            );
            y -= 15.0;
        }
        let credits: i32 = term.courses.iter().map(|c| c.credits).sum();
        pdf.rule(50.0, y + 5.0, 545.0, 0.5);
        y -= 6.0;
        pdf.text(50.0, y, 8.0, false, &format!("Term credits: {credits}"));
        y -= 22.0;
    }

    if y < 130.0 {
        pdf.page_break();
        y = 800.0;
    }
    pdf.text(
        50.0,
        y,
        8.0,
        false,
        "This is a computer-generated transcript.",
    );
    pdf.text(350.0, 90.0, 9.0, false, "Registrar");
    pdf.rule(350.0, 85.0, 545.0, 0.5);
    pdf.build()
}

/// Library membership card.
#[derive(Debug, Clone)]
pub struct LibraryCardDocument {
    pub institution: String,
    pub student_name: String,
    pub admission_number: String,
    pub program: String,
    pub member_no: String,
    pub valid_until: String,
}

pub fn library_card_pdf(document: &LibraryCardDocument) -> Vec<u8> {
    let mut pdf = PdfBuilder::new();
    pdf.rule(60.0, 700.0, 535.0, 1.0);
    pdf.text(70.0, 675.0, 14.0, true, &document.institution);
    pdf.text(70.0, 658.0, 8.0, false, "LIBRARY MEMBER CARD");
    pdf.rule(70.0, 650.0, 525.0, 0.5);
    pdf.text(70.0, 625.0, 13.0, true, &document.student_name);
    pdf.text(
        70.0,
        608.0,
        9.0,
        false,
        &format!("Member no: {}", document.member_no),
    );
    pdf.text(
        70.0,
        592.0,
        9.0,
        false,
        &format!("Admission no: {}", document.admission_number),
    );
    pdf.text(
        70.0,
        576.0,
        9.0,
        false,
        &format!("Program: {}", document.program),
    );
    pdf.text(
        70.0,
        510.0,
        8.0,
        false,
        &format!("Valid until {}", document.valid_until),
    );
    // The member number doubles as the scannable identifier printed on the
    // card; the library desk looks it up in the catalog.
    pdf.text(400.0, 545.0, 10.0, true, &document.member_no);
    pdf.rule(60.0, 495.0, 535.0, 1.0);
    pdf.build()
}

fn wrap_public(value: &str, max_chars: usize) -> Vec<String> {
    wrap(value, max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped() {
        assert_eq!(escape_pdf_text("A (B) \\ C"), "A \\(B\\) \\\\ C");
        assert_eq!(escape_pdf_text("₹ 100"), "? 100");
        assert_eq!(escape_pdf_text("line\nbreak"), "line break");
    }

    #[test]
    fn wraps_on_word_boundaries() {
        let lines = wrap("one two three four", 9);
        assert_eq!(lines, vec!["one two", "three", "four"]);
        assert!(wrap("", 5).is_empty());
    }

    #[test]
    fn receipt_is_a_well_formed_pdf() {
        let bytes = receipt_pdf(&ReceiptDocument {
            institution: "Nalanda Institute of Technology".into(),
            address: "Pune, Maharashtra".into(),
            receipt_number: "RCPT-2026-0001".into(),
            student_name: "Aarav (Sharma)".into(),
            admission_number: "NIT20260001".into(),
            invoice_number: "INV-2026-00001".into(),
            amount: Money::from_minor(150_000),
            method: "upi".into(),
            paid_at: Utc::now(),
            recorded_by: Some("Priya Iyer".into()),
            remaining: Money::from_minor(50_000),
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.ends_with("%%EOF\n"));
        assert!(text.contains("/Type /Catalog"));
        assert!(text.contains("/Count 1"));
        assert!(text.contains("Aarav \\(Sharma\\)"));
        assert!(!text.contains('₹'));
        assert!(text.contains("?1,500.00"));
        // xref offset must point inside the file.
        let startxref = text
            .rsplit("startxref\n")
            .next()
            .and_then(|tail| tail.split('\n').next())
            .and_then(|value| value.trim().parse::<usize>().ok())
            .expect("startxref offset");
        assert!(startxref < bytes.len());
        assert!(text[startxref..].starts_with("xref"));
    }

    #[test]
    fn hall_ticket_renders() {
        let bytes = hall_ticket_pdf(&HallTicketDocument {
            institution: "Nalanda Institute of Technology".into(),
            exam_name: "Semester 1 End Examination".into(),
            subject: "Data Structures".into(),
            exam_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            start_time: Some("10:00".into()),
            room: Some("LH-201".into()),
            student_name: "Ishaan Verma".into(),
            admission_number: "NIT20260001".into(),
            roll_number: Some("CSE26001".into()),
            seat_number: Some("A-14".into()),
            instructions: vec!["Carry this ticket.".into(), "No electronic devices.".into()],
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("HALL TICKET"));
        assert!(text.contains("Ishaan Verma"));
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn marksheet_renders_courses() {
        let bytes = marksheet_pdf(&MarksheetDocument {
            institution: "Nalanda Institute of Technology".into(),
            student_name: "Ananya Nair".into(),
            admission_number: "NIT20260002".into(),
            program: "B.Tech CSE".into(),
            term: "Semester 1".into(),
            courses: vec![MarksheetCourse {
                code: "CS201".into(),
                title: "Data Structures".into(),
                credits: 4,
                grade: "A".into(),
                points: Some(8.0),
                status: "pass".into(),
            }],
            sgpa: Some(8.0),
            cgpa: Some(7.9),
            status: "published".into(),
            published_on: Some(Utc::now()),
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("GRADE SHEET"));
        assert!(text.contains("CS201"));
        assert!(text.contains("SGPA: 8.00"));
    }

    #[test]
    fn id_card_and_certificate_render() {
        let card = id_card_pdf(&IdCardDocument {
            institution: "NIT".into(),
            student_name: "Aarav Sharma".into(),
            admission_number: "NIT20260003".into(),
            program: "B.Tech CSE".into(),
            section: Some("A".into()),
            blood_group: Some("O+".into()),
            valid_until: "30 Jun 2027".into(),
            emergency_contact: Some("+91 9876543210".into()),
        });
        let text = String::from_utf8_lossy(&card);
        assert!(text.contains("STUDENT IDENTITY CARD"));
        assert!(text.contains("O+"));

        let certificate = certificate_pdf(&CertificateDocument {
            institution: "Nalanda Institute of Technology".into(),
            title: "Bonafide Certificate".into(),
            serial: "CERT-2026-0001".into(),
            student_name: "Ishaan Verma".into(),
            admission_number: "NIT20260001".into(),
            body: "is a bonafide student of this institution for the academic year 2026-2027."
                .into(),
            issued_on: chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            signatory: "Registrar".into(),
        });
        let text = String::from_utf8_lossy(&certificate);
        assert!(text.contains("BONAFIDE CERTIFICATE"));
        assert!(text.contains("CERT-2026-0001"));
    }

    #[test]
    fn transcript_renders_terms_and_cgpa() {
        let bytes = transcript_pdf(&TranscriptDocument {
            institution: "Nalanda Institute of Technology".into(),
            student_name: "Ananya Nair".into(),
            admission_number: "NIT20260002".into(),
            program: "B.Tech CSE".into(),
            cgpa: Some(8.42),
            terms: vec![
                TranscriptTerm {
                    term: "Semester 1".into(),
                    courses: vec![MarksheetCourse {
                        code: "CS101".into(),
                        title: "Programming".into(),
                        credits: 4,
                        grade: "A".into(),
                        points: Some(9.0),
                        status: "pass".into(),
                    }],
                    sgpa: Some(9.0),
                },
                TranscriptTerm {
                    term: "Semester 2".into(),
                    courses: vec![MarksheetCourse {
                        code: "CS201".into(),
                        title: "Data Structures".into(),
                        credits: 4,
                        grade: "B".into(),
                        points: Some(7.0),
                        status: "pass".into(),
                    }],
                    sgpa: Some(7.0),
                },
            ],
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("ACADEMIC TRANSCRIPT"));
        assert!(text.contains("Semester 1"));
        assert!(text.contains("Semester 2"));
        assert!(text.contains("8.42"));
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn library_card_renders() {
        let bytes = library_card_pdf(&LibraryCardDocument {
            institution: "Nalanda Institute of Technology".into(),
            student_name: "Ananya Nair".into(),
            admission_number: "NIT20260002".into(),
            program: "B.Tech CSE".into(),
            member_no: "LIB-NIT20260002".into(),
            valid_until: "31 May 2027".into(),
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("LIBRARY MEMBER CARD"));
        assert!(text.contains("LIB-NIT20260002"));
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn offer_letter_renders() {
        let offered =
            chrono::DateTime::from_timestamp(1_767_225_600, 0).unwrap_or_else(chrono::Utc::now);
        let bytes = offer_letter_pdf(&OfferLetterDocument {
            institution: "Nalanda Institute of Technology".into(),
            cycle_name: "2026 intake".into(),
            applicant_name: "Aarav Singh".into(),
            application_no: "APP-2026-0042".into(),
            program: "B.Tech Computer Science".into(),
            seat_category: "general".into(),
            seat_kind: "open".into(),
            offered_on: offered,
            expires_on: offered + chrono::Duration::days(14),
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("OFFER OF ADMISSION"));
        assert!(text.contains("Aarav Singh"));
        assert!(text.contains("APP-2026-0042"));
        assert!(text.ends_with("%%EOF\n"));
    }

    #[test]
    fn empty_document_still_has_one_page() {
        let bytes = PdfBuilder::new().build();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Count 1"));
        assert!(text.ends_with("%%EOF\n"));
    }
}
