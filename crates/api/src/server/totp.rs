//! TOTP (RFC 6238) with SHA-1, 30-second steps and 6 digits.

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

pub const STEP_SECONDS: u64 = 30;
pub const DIGITS: u32 = 6;

/// Generates a random 160-bit base32 secret.
pub fn generate_secret() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut bytes);
    BASE32_NOPAD.encode(&bytes)
}

fn hotp(secret: &[u8], counter: u64) -> Option<u32> {
    let mut mac = HmacSha1::new_from_slice(secret).ok()?;
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    if offset + 4 > digest.len() {
        return None;
    }
    let binary = (u32::from(digest[offset]) & 0x7f) << 24
        | u32::from(digest[offset + 1]) << 16
        | u32::from(digest[offset + 2]) << 8
        | u32::from(digest[offset + 3]);
    Some(binary % 10u32.pow(DIGITS))
}

fn decode_secret(secret: &str) -> Option<Vec<u8>> {
    let normalized: String = secret
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    BASE32_NOPAD.decode(normalized.as_bytes()).ok()
}

/// The code for a unix timestamp.
pub fn code_at(secret: &str, unix_seconds: u64) -> Option<String> {
    let key = decode_secret(secret)?;
    hotp(&key, unix_seconds / STEP_SECONDS).map(|v| format!("{v:06}"))
}

/// Verifies allowing one step of clock drift either way.
pub fn verify(secret: &str, code: &str, unix_seconds: u64) -> bool {
    let code = code.trim();
    if code.len() != DIGITS as usize || !code.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let Some(key) = decode_secret(secret) else {
        return false;
    };
    let counter = unix_seconds / STEP_SECONDS;
    [-1i64, 0, 1].iter().any(|offset| {
        counter
            .checked_add_signed(*offset)
            .and_then(|c| hotp(&key, c))
            .map(|v| format!("{v:06}") == code)
            .unwrap_or(false)
    })
}

/// `otpauth://` URI for authenticator apps.
pub fn provisioning_uri(secret: &str, issuer: &str, account: &str) -> String {
    format!(
        "otpauth://totp/{issuer}:{account}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_vector() {
        // "12345678901234567890" in base32, RFC 6238 test vector at 59s.
        let secret = BASE32_NOPAD.encode(b"12345678901234567890");
        assert_eq!(code_at(&secret, 59).unwrap(), "287082");
        assert!(verify(&secret, "287082", 59));
        assert!(verify(&secret, "287082", 89)); // one step drift
        assert!(!verify(&secret, "287082", 119)); // two steps drift
        assert!(!verify(&secret, "000000", 59));
        assert!(!verify(&secret, "abc", 59));
    }

    #[test]
    fn generated_secrets_roundtrip() {
        let secret = generate_secret();
        let code = code_at(&secret, 1_700_000_000).unwrap();
        assert!(verify(&secret, &code, 1_700_000_000));
    }

    #[test]
    fn uri_is_well_formed() {
        let uri = provisioning_uri("ABC234", "CampusRS", "admin@example.edu");
        assert!(uri.starts_with("otpauth://totp/CampusRS:admin@example.edu?secret=ABC234"));
        assert!(uri.contains("issuer=CampusRS"));
    }
}
