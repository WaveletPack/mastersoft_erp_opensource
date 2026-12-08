//! Minimal S3-compatible object storage client for RustFS/MinIO.
//!
//! Only the operations CampusRS needs are implemented (put, get, remove) with
//! AWS Signature Version 4, using path-style addressing. The deployment
//! supplies the endpoint and credentials through the environment; when
//! `CAMPUS_S3_ENDPOINT` is unset the local filesystem backend is used instead.

use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};

type HmacSha256 = Hmac<Sha256>;

/// Connection settings for an S3-compatible store.
#[derive(Debug, Clone)]
pub struct S3Config {
    /// Base URL without a trailing slash, e.g. `http://127.0.0.1:9000`.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

fn env_or(name: &str, fallback: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

impl S3Config {
    /// Reads the deployment configuration. Returns `None` when no endpoint is
    /// configured, which selects the local filesystem backend.
    pub fn from_env() -> Option<Self> {
        let endpoint = std::env::var("CAMPUS_S3_ENDPOINT")
            .ok()?
            .trim()
            .trim_end_matches('/')
            .to_string();
        if endpoint.is_empty() {
            return None;
        }
        Some(Self {
            endpoint,
            region: env_or("CAMPUS_S3_REGION", "us-east-1"),
            bucket: env_or("CAMPUS_S3_BUCKET", "campusrs"),
            access_key: env_or("CAMPUS_S3_ACCESS_KEY", ""),
            secret_key: env_or("CAMPUS_S3_SECRET_KEY", ""),
        })
    }

    /// Host header value (`host[:port]`) derived from the endpoint.
    pub fn host(&self) -> &str {
        self.endpoint
            .split_once("://")
            .map(|(_, rest)| rest)
            .unwrap_or(&self.endpoint)
            .split('/')
            .next()
            .unwrap_or_default()
    }
}

/// RFC 3986 percent-encoding; `/` is kept when encoding an object path.
fn uri_encode(value: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b'/' if keep_slash => out.push('/'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = match HmacSha256::new_from_slice(key) {
        Ok(mac) => mac,
        Err(_) => return Vec::new(),
    };
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// The date-scoped key that signs every request for one region and service.
fn signing_key(secret: &str, date: &str, region: &str, service: &str) -> Vec<u8> {
    let date_key = hmac(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let region_key = hmac(&date_key, region.as_bytes());
    let service_key = hmac(&region_key, service.as_bytes());
    hmac(&service_key, b"aws4_request")
}

/// Everything a signed request needs in its headers.
#[derive(Debug)]
pub struct SignedRequest {
    pub canonical_uri: String,
    pub host: String,
    pub amz_date: String,
    pub payload_hash: String,
    pub authorization: String,
}

/// Signs one request. Exposed for tests; `put`/`get`/`remove` use it.
pub fn sign(
    config: &S3Config,
    method: &str,
    key: &str,
    payload: &[u8],
    now: DateTime<Utc>,
) -> SignedRequest {
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date = now.format("%Y%m%d").to_string();
    let host = config.host().to_string();
    let payload_hash = sha256_hex(payload);
    let canonical_uri = format!(
        "/{}/{}",
        uri_encode(&config.bucket, false),
        uri_encode(key, true)
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_headers =
        format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
    let canonical_request = format!(
        "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let scope = format!("{date}/{}/s3/aws4_request", config.region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let key = signing_key(&config.secret_key, &date, &config.region, "s3");
    let signature = hex(&hmac(&key, string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        config.access_key
    );
    SignedRequest {
        canonical_uri,
        host,
        amz_date,
        payload_hash,
        authorization,
    }
}

async fn send(
    config: &S3Config,
    method: &str,
    key: &str,
    payload: Option<Vec<u8>>,
) -> ApiResult<reqwest::Response> {
    let body = payload.unwrap_or_default();
    let signed = sign(config, method, key, &body, Utc::now());
    let client = reqwest::Client::new();
    let url = format!("{}{}", config.endpoint, signed.canonical_uri);
    let mut request = match method {
        "GET" => client.get(url),
        "PUT" => client.put(url).body(body),
        "DELETE" => client.delete(url),
        other => {
            return Err(ApiError::Internal(format!(
                "object storage: unsupported method {other}"
            )));
        }
    };
    request = request
        .header("x-amz-date", signed.amz_date)
        .header("x-amz-content-sha256", signed.payload_hash)
        .header("Authorization", signed.authorization);
    request
        .send()
        .await
        .map_err(|error| ApiError::Internal(format!("object storage: {error}")))
}

/// Writes an object, overwriting any existing value.
pub async fn put(config: &S3Config, key: &str, bytes: &[u8]) -> ApiResult<()> {
    let response = send(config, "PUT", key, Some(bytes.to_vec())).await?;
    if !response.status().is_success() {
        return Err(ApiError::Internal(format!(
            "object storage: put failed with {}",
            response.status()
        )));
    }
    Ok(())
}

/// Reads an object back.
pub async fn get(config: &S3Config, key: &str) -> ApiResult<Vec<u8>> {
    let response = send(config, "GET", key, None).await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(ApiError::NotFound);
    }
    if !response.status().is_success() {
        return Err(ApiError::Internal(format!(
            "object storage: get failed with {}",
            response.status()
        )));
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|error| ApiError::Internal(format!("object storage: {error}")))
}

/// Removes an object; a missing object is not an error.
pub async fn remove(config: &S3Config, key: &str) -> ApiResult<()> {
    let response = send(config, "DELETE", key, None).await?;
    if response.status().is_success() || response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(());
    }
    Err(ApiError::Internal(format!(
        "object storage: delete failed with {}",
        response.status()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> S3Config {
        S3Config {
            endpoint: "http://127.0.0.1:9000".into(),
            region: "us-east-1".into(),
            bucket: "campusrs".into(),
            access_key: "campus".into(),
            secret_key: "secret".into(),
        }
    }

    fn at() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-08-01T10:20:30Z")
            .unwrap_or_default()
            .with_timezone(&Utc)
    }

    #[test]
    fn host_is_taken_from_the_endpoint() {
        assert_eq!(config().host(), "127.0.0.1:9000");
        let mut bare = config();
        bare.endpoint = "storage.internal".into();
        assert_eq!(bare.host(), "storage.internal");
    }

    #[test]
    fn paths_are_percent_encoded() {
        assert_eq!(uri_encode("a b/c", true), "a%20b/c");
        assert_eq!(uri_encode("a b/c", false), "a%20b%2Fc");
        assert_eq!(uri_encode("safe-key_1.2~3", true), "safe-key_1.2~3");
        assert_eq!(uri_encode("é", true), "%C3%A9");
    }

    #[test]
    fn signatures_are_deterministic_and_keyed() {
        let first = sign(&config(), "PUT", "tenant/owner/file.pdf", b"hello", at());
        let second = sign(&config(), "PUT", "tenant/owner/file.pdf", b"hello", at());
        assert_eq!(first.authorization, second.authorization);
        assert_eq!(first.canonical_uri, "/campusrs/tenant/owner/file.pdf");
        assert_eq!(first.amz_date, "20260801T102030Z");
        let mut other = config();
        other.secret_key = "different".into();
        let third = sign(&other, "PUT", "tenant/owner/file.pdf", b"hello", at());
        assert_ne!(first.authorization, third.authorization);
        // The payload is part of the signature.
        let changed = sign(&config(), "PUT", "tenant/owner/file.pdf", b"bye", at());
        assert_ne!(first.payload_hash, changed.payload_hash);
        assert!(
            first
                .authorization
                .contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date")
        );
        assert!(
            first
                .authorization
                .contains("Credential=campus/20260801/us-east-1/s3/aws4_request")
        );
    }

    #[test]
    fn signing_keys_are_stable() {
        let first = signing_key("secret", "20260801", "us-east-1", "s3");
        let second = signing_key("secret", "20260801", "us-east-1", "s3");
        assert_eq!(first, second);
        assert_eq!(first.len(), 32);
        assert_ne!(first, signing_key("secret", "20260802", "us-east-1", "s3"));
    }
}
