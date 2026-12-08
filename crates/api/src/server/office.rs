//! ERP Office: embeds a deployed office document server (the
//! ElixirOffice/ONLYOFFICE-compatible server) for editing question papers.
//!
//! The ERP owns the session: it signs short-lived tokens for the editor page,
//! the document download and the save callback, and builds the editor config
//! signed with the server's shared JWT secret. The office server is configured
//! with `ERP_OFFICE_URL`; `CAMPUS_PUBLIC_URL` is how it reaches us back.

use axum::extract::{Json, Path};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// The editor session lives long enough for one sitting.
pub const EDITOR_TOKEN_HOURS: i64 = 2;
const FILE_TOKEN_MINUTES: i64 = 30;
const CALLBACK_TOKEN_HOURS: i64 = 12;

/// Edited documents are fetched from the office server with a hard cap.
const MAX_OFFICE_FILE_BYTES: usize = 20 * 1024 * 1024;

const DOCX_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

#[derive(Debug, Clone)]
pub struct OfficeConfig {
    /// Base URL of the office document server, without a trailing slash.
    pub url: String,
    /// Shared with the office server (`JWT_SECRET` there).
    pub jwt_secret: String,
    /// Where the office server and browsers reach this ERP.
    pub public_url: String,
}

impl OfficeConfig {
    pub fn from_env() -> Option<Self> {
        let url = std::env::var("ERP_OFFICE_URL")
            .ok()?
            .trim()
            .trim_end_matches('/')
            .to_string();
        if url.is_empty() {
            return None;
        }
        Some(Self {
            url,
            jwt_secret: std::env::var("ERP_OFFICE_JWT_SECRET")
                .unwrap_or_default()
                .trim()
                .to_string(),
            public_url: std::env::var("CAMPUS_PUBLIC_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8080".into())
                .trim()
                .trim_end_matches('/')
                .to_string(),
        })
    }

    /// The integration needs both a server URL and the shared secret.
    pub fn enabled(&self) -> bool {
        !self.jwt_secret.is_empty() && !self.url.is_empty()
    }
}

/// Why a token was issued; a token is only valid for its own purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenPurpose {
    Editor,
    File,
    Callback,
}

impl TokenPurpose {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::File => "file",
            Self::Callback => "callback",
        }
    }

    fn from_code(value: &str) -> Option<Self> {
        match value {
            "editor" => Some(Self::Editor),
            "file" => Some(Self::File),
            "callback" => Some(Self::Callback),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfficeClaims {
    pub purpose: TokenPurpose,
    pub institution_id: Uuid,
    pub paper_id: Uuid,
    pub user_id: Uuid,
    pub expires_at: i64,
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let Ok(mut mac) = HmacSha256::new_from_slice(key) else {
        return Vec::new();
    };
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Issues a signed, expiring token for one paper and user.
pub fn sign_token(
    config: &OfficeConfig,
    purpose: TokenPurpose,
    institution_id: Uuid,
    paper_id: Uuid,
    user_id: Uuid,
    lifetime: chrono::Duration,
) -> String {
    let expires_at = (Utc::now() + lifetime).timestamp();
    let payload = format!(
        "v1|{}|{institution_id}|{paper_id}|{user_id}|{expires_at}",
        purpose.as_str()
    );
    let signature = hmac_sha256(config.jwt_secret.as_bytes(), payload.as_bytes());
    format!("{}.{}", b64(payload.as_bytes()), b64(&signature))
}

/// Verifies the signature, the purpose and the expiry.
pub fn verify_token(
    config: &OfficeConfig,
    token: &str,
    expected: TokenPurpose,
) -> Option<OfficeClaims> {
    let (payload, signature) = token.split_once('.')?;
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()?;
    let signature = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(signature)
        .ok()?;
    let mut mac = HmacSha256::new_from_slice(config.jwt_secret.as_bytes()).ok()?;
    mac.update(&payload);
    mac.verify_slice(&signature).ok()?;
    let payload = String::from_utf8(payload).ok()?;
    let mut parts = payload.split('|');
    if parts.next()? != "v1" {
        return None;
    }
    let purpose = TokenPurpose::from_code(parts.next()?)?;
    let institution_id = Uuid::parse_str(parts.next()?).ok()?;
    let paper_id = Uuid::parse_str(parts.next()?).ok()?;
    let user_id = Uuid::parse_str(parts.next()?).ok()?;
    let expires_at = parts.next()?.parse::<i64>().ok()?;
    if parts.next().is_some() || purpose != expected || expires_at < Utc::now().timestamp() {
        return None;
    }
    Some(OfficeClaims {
        purpose,
        institution_id,
        paper_id,
        user_id,
        expires_at,
    })
}

/// HS256 JWT used by the office server to trust the editor config.
fn jwt_hs256(secret: &str, claims: &serde_json::Value) -> String {
    let header = serde_json::json!({ "alg": "HS256", "typ": "JWT" });
    let header = b64(&serde_json::to_vec(&header).unwrap_or_default());
    let payload = b64(&serde_json::to_vec(claims).unwrap_or_default());
    let signing_input = format!("{header}.{payload}");
    let signature = hmac_sha256(secret.as_bytes(), signing_input.as_bytes());
    format!("{signing_input}.{}", b64(&signature))
}

/// Builds the editor configuration (ONLYOFFICE API shape) signed for the
/// office server. The document is fetched from us with `file_token` and saved
/// back through `callback_token`.
pub fn editor_config(
    config: &OfficeConfig,
    paper_id: Uuid,
    file_name: &str,
    user_id: Uuid,
    user_name: &str,
    file_token: &str,
    callback_token: &str,
) -> serde_json::Value {
    let mut editor = serde_json::json!({
        "document": {
            "fileType": "docx",
            "key": format!("{paper_id}-{}", Uuid::new_v4()),
            "title": file_name,
            "url": format!("{}/office/files/{file_token}", config.public_url),
            "permissions": { "download": true, "edit": true, "print": true }
        },
        "documentType": "word",
        "editorConfig": {
            "callbackUrl": format!("{}/office/callback/{callback_token}", config.public_url),
            "lang": "en",
            "mode": "edit",
            "user": { "id": user_id.to_string(), "name": user_name },
            "customization": {
                "about": false,
                "autosave": true,
                "forcesave": true,
                "goback": { "url": format!("{}/question-papers", config.public_url) },
                "logo": { "visible": false }
            }
        },
        "height": "100%",
        "width": "100%"
    });
    let token = jwt_hs256(&config.jwt_secret, &editor);
    editor["token"] = serde_json::Value::String(token);
    editor
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const EDITOR_PAGE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ERP Office · __TITLE__</title>
<style>
  html, body { height: 100%; margin: 0; background: #f4f1ea; }
  #editor { height: 100%; }
  .fallback { font-family: system-ui, sans-serif; color: #3b3a36; padding: 24px; }
</style>
</head>
<body>
<div id="editor"></div>
<script src="__OFFICE__/web-apps/apps/api/documents/api.js"></script>
<script>
  const config = __CONFIG__;
  try {
    new DocsAPI.DocEditor("editor", config);
  } catch (error) {
    document.getElementById("editor").innerHTML =
      '<div class="fallback">The ERP Office document server could not start the editor. ' +
      'Check ERP_OFFICE_URL and ERP_OFFICE_JWT_SECRET.</div>';
  }
</script>
</body>
</html>
"#;

fn render_editor_page(config: &OfficeConfig, title: &str, editor: &serde_json::Value) -> String {
    // `</script>` inside a JSON string would close the script element early.
    let json = serde_json::to_string(editor)
        .unwrap_or_else(|_| "{}".into())
        .replace("</", "<\\/");
    EDITOR_PAGE
        .replace("__TITLE__", &html_escape(title))
        .replace("__OFFICE__", &html_escape(&config.url))
        .replace("__CONFIG__", &json)
}

async fn app_state() -> Result<&'static crate::server::state::AppState, StatusCode> {
    crate::server::state::AppState::get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn office_config() -> Result<OfficeConfig, StatusCode> {
    OfficeConfig::from_env()
        .filter(OfficeConfig::enabled)
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)
}

/// Path the UI iframes for a paper editing session.
pub fn editor_path(
    config: &OfficeConfig,
    institution_id: Uuid,
    paper_id: Uuid,
    user_id: Uuid,
) -> String {
    let token = sign_token(
        config,
        TokenPurpose::Editor,
        institution_id,
        paper_id,
        user_id,
        chrono::Duration::hours(EDITOR_TOKEN_HOURS),
    );
    format!("/office/editor/{token}")
}

/// Serves the editor page that boots the office document server.
pub async fn editor_page(Path(token): Path<String>) -> Result<Html<String>, StatusCode> {
    let config = office_config()?;
    let claims =
        verify_token(&config, &token, TokenPurpose::Editor).ok_or(StatusCode::UNAUTHORIZED)?;
    let state = app_state().await?;
    let mut tx = state
        .db
        .begin_tenant(claims.institution_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let paper =
        campus_db::question_papers::get_paper(&mut tx, claims.institution_id, claims.paper_id)
            .await
            .map_err(|_| StatusCode::NOT_FOUND)?;
    let user: Option<(String,)> = sqlx::query_as(
        "SELECT display_name FROM users
         WHERE institution_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(claims.institution_id)
    .bind(claims.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((user_name,)) = user else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    if !paper.has_file {
        return Err(StatusCode::CONFLICT);
    }
    let file_name = paper
        .file_name
        .unwrap_or_else(|| "question-paper.docx".into());
    if !file_name.to_lowercase().ends_with(".docx") {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    if paper.usage_status == "used" || paper.status == "cancelled" {
        return Err(StatusCode::CONFLICT);
    }
    let file_token = sign_token(
        &config,
        TokenPurpose::File,
        claims.institution_id,
        claims.paper_id,
        claims.user_id,
        chrono::Duration::minutes(FILE_TOKEN_MINUTES),
    );
    let callback_token = sign_token(
        &config,
        TokenPurpose::Callback,
        claims.institution_id,
        claims.paper_id,
        claims.user_id,
        chrono::Duration::hours(CALLBACK_TOKEN_HOURS),
    );
    let editor = editor_config(
        &config,
        claims.paper_id,
        &file_name,
        claims.user_id,
        &user_name,
        &file_token,
        &callback_token,
    );
    Ok(Html(render_editor_page(&config, &file_name, &editor)))
}

fn header_value(value: &str, fallback: &'static str) -> HeaderValue {
    HeaderValue::from_str(value).unwrap_or_else(|_| HeaderValue::from_static(fallback))
}

fn safe_header_name(file_name: &str) -> String {
    let cleaned: String = file_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "question-paper.docx".into()
    } else {
        cleaned
    }
}

/// Streams the paper file to the office server.
pub async fn download(Path(token): Path<String>) -> Result<Response, StatusCode> {
    let config = office_config()?;
    let claims =
        verify_token(&config, &token, TokenPurpose::File).ok_or(StatusCode::UNAUTHORIZED)?;
    let state = app_state().await?;
    let mut tx = state
        .db
        .begin_tenant(claims.institution_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let file =
        campus_db::question_papers::paper_file(&mut tx, claims.institution_id, claims.paper_id)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((key, file_name, content_type)) = file else {
        return Err(StatusCode::NOT_FOUND);
    };
    let bytes = crate::server::storage::get(&key)
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let disposition = format!("inline; filename=\"{}\"", safe_header_name(&file_name));
    Ok((
        [
            (
                header::CONTENT_TYPE,
                header_value(&content_type, "application/octet-stream"),
            ),
            (
                header::CONTENT_DISPOSITION,
                header_value(&disposition, "inline"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    )
        .into_response())
}

#[derive(Debug, serde::Deserialize)]
pub struct OfficeCallbackBody {
    pub status: i64,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
}

/// Receives the office server's save callback.
pub async fn callback(
    Path(token): Path<String>,
    Json(body): Json<OfficeCallbackBody>,
) -> Json<serde_json::Value> {
    match handle_callback(&token, &body).await {
        Ok(()) => Json(serde_json::json!({ "error": 0 })),
        Err(error) => {
            tracing::warn!(%error, "ERP Office callback failed");
            Json(serde_json::json!({ "error": 1 }))
        }
    }
}

async fn handle_callback(token: &str, body: &OfficeCallbackBody) -> Result<(), String> {
    // Status 2 = closed and ready to save, 6 = forced save. Other statuses
    // (editing, closed without changes) carry no document.
    if !matches!(body.status, 2 | 6) {
        return Ok(());
    }
    let Some(url) = body.url.as_deref().filter(|url| !url.is_empty()) else {
        return Ok(());
    };
    let config = OfficeConfig::from_env()
        .filter(OfficeConfig::enabled)
        .ok_or("ERP Office is not configured")?;
    let claims = verify_token(&config, token, TokenPurpose::Callback)
        .ok_or("invalid or expired callback token")?;
    let bytes = fetch_office_file(&config, url).await?;
    let state = crate::server::state::AppState::get()
        .await
        .map_err(|error| error.to_string())?;
    let mut tx = state
        .db
        .begin_tenant(claims.institution_id)
        .await
        .map_err(|error| error.to_string())?;
    let paper =
        campus_db::question_papers::get_paper(&mut tx, claims.institution_id, claims.paper_id)
            .await
            .map_err(|error| error.to_string())?;
    let stem = paper
        .file_name
        .as_deref()
        .and_then(|name| name.rsplit_once('.').map(|(stem, _)| stem))
        .unwrap_or("question-paper");
    let file_name = format!("{stem}.docx");
    let stored =
        crate::server::storage::put(claims.institution_id, "question-papers", &file_name, &bytes)
            .await
            .map_err(|error| error.to_string())?;
    campus_db::question_papers::update_paper_file_from_office(
        &mut tx,
        claims.institution_id,
        claims.paper_id,
        &stored.storage_key,
        &file_name,
        DOCX_CONTENT_TYPE,
        stored.size_bytes,
    )
    .await
    .map_err(|error| error.to_string())?;
    campus_db::auth::write_audit(
        &mut tx,
        claims.institution_id,
        Some(claims.user_id),
        None,
        "update",
        "question_paper",
        Some(&claims.paper_id.to_string()),
        None,
        Some(&serde_json::json!({ "source": "erp_office", "file_name": file_name })),
        None,
        None,
    )
    .await
    .map_err(|error| error.to_string())?;
    tx.commit().await.map_err(|error| error.to_string())?;
    Ok(())
}

/// Fetches the edited document from the office server. The URL must point at
/// the configured office host, so a malicious callback cannot make us fetch
/// arbitrary addresses.
async fn fetch_office_file(config: &OfficeConfig, url: &str) -> Result<Vec<u8>, String> {
    let target = reqwest::Url::parse(url).map_err(|_| "invalid document url".to_string())?;
    let office = reqwest::Url::parse(&config.url).map_err(|_| "invalid office url".to_string())?;
    if target.host_str() != office.host_str()
        || target.port_or_known_default() != office.port_or_known_default()
    {
        return Err("the document url is not on the office server".into());
    }
    let response = reqwest::Client::new()
        .get(target)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("office download failed with {}", response.status()));
    }
    if response.content_length().unwrap_or(0) as usize > MAX_OFFICE_FILE_BYTES {
        return Err("the edited file is too large".into());
    }
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    if bytes.len() > MAX_OFFICE_FILE_BYTES {
        return Err("the edited file is too large".into());
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> OfficeConfig {
        OfficeConfig {
            url: "http://127.0.0.1:8081".into(),
            jwt_secret: "shared-secret".into(),
            public_url: "http://127.0.0.1:8080".into(),
        }
    }

    #[test]
    fn tokens_round_trip_and_expire() {
        let config = config();
        let institution = Uuid::new_v4();
        let paper = Uuid::new_v4();
        let user = Uuid::new_v4();
        let token = sign_token(
            &config,
            TokenPurpose::Editor,
            institution,
            paper,
            user,
            chrono::Duration::hours(1),
        );
        let claims = verify_token(&config, &token, TokenPurpose::Editor).expect("valid token");
        assert_eq!(claims.institution_id, institution);
        assert_eq!(claims.paper_id, paper);
        assert_eq!(claims.user_id, user);
        // The same token cannot be reused for another purpose.
        assert!(verify_token(&config, &token, TokenPurpose::File).is_none());
        // A different secret rejects it.
        let mut other = config.clone();
        other.jwt_secret = "other".into();
        assert!(verify_token(&other, &token, TokenPurpose::Editor).is_none());
        // Tampering with the payload rejects it.
        let mut parts = token.split('.');
        let payload = parts.next().unwrap_or_default();
        let signature = parts.next().unwrap_or_default();
        let tampered = format!("{}x.{signature}", &payload[..payload.len() - 1]);
        assert!(verify_token(&config, &tampered, TokenPurpose::Editor).is_none());
        // Expired tokens are rejected.
        let expired = sign_token(
            &config,
            TokenPurpose::Editor,
            institution,
            paper,
            user,
            chrono::Duration::seconds(-5),
        );
        assert!(verify_token(&config, &expired, TokenPurpose::Editor).is_none());
    }

    #[test]
    fn editor_config_is_signed_and_namespaced() {
        let config = config();
        let paper = Uuid::new_v4();
        let user = Uuid::new_v4();
        let editor = editor_config(
            &config,
            paper,
            "unit-1.docx",
            user,
            "Arjun Nair",
            "file-token",
            "callback-token",
        );
        assert_eq!(editor["documentType"], "word");
        assert_eq!(editor["document"]["fileType"], "docx");
        assert_eq!(
            editor["document"]["url"],
            "http://127.0.0.1:8080/office/files/file-token"
        );
        assert_eq!(
            editor["editorConfig"]["callbackUrl"],
            "http://127.0.0.1:8080/office/callback/callback-token"
        );
        assert_eq!(editor["editorConfig"]["user"]["name"], "Arjun Nair");
        let token = editor["token"].as_str().unwrap_or_default();
        assert_eq!(token.split('.').count(), 3);
    }

    #[test]
    fn editor_page_escapes_the_title_and_config() {
        let config = config();
        let editor = editor_config(
            &config,
            Uuid::new_v4(),
            "a</script><b>.docx",
            Uuid::new_v4(),
            "User",
            "f",
            "c",
        );
        let page = render_editor_page(&config, "a</script><b>.docx", &editor);
        assert!(!page.contains("</script><b>"));
        assert!(page.contains("&lt;/script&gt;") || page.contains("<\\/script>"));
        assert!(page.contains("new DocsAPI.DocEditor"));
    }

    #[test]
    fn configuration_requires_a_server_and_secret() {
        let mut config = config();
        assert!(config.enabled());
        config.jwt_secret.clear();
        assert!(!config.enabled());
    }
}
