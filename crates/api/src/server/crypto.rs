//! AES-256-GCM encryption for sensitive fields at rest.

use aes_gcm::aead::{Aead, KeyInit, OsRng, rand_core::RngCore};
use aes_gcm::{Aes256Gcm, Key, Nonce};

use crate::error::ApiError;

const NONCE_LEN: usize = 12;

fn cipher(key: &[u8]) -> Result<Aes256Gcm, ApiError> {
    if key.len() != 32 {
        return Err(ApiError::Internal("encryption key must be 32 bytes".into()));
    }
    Ok(Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key)))
}

/// Encrypts bytes; output is `nonce || ciphertext`.
pub fn encrypt(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, ApiError> {
    let cipher = cipher(key)?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| ApiError::Internal("encryption failed".into()))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt(key: &[u8], data: &[u8]) -> Result<Vec<u8>, ApiError> {
    if data.len() <= NONCE_LEN {
        return Err(ApiError::Internal("ciphertext too short".into()));
    }
    let cipher = cipher(key)?;
    let (nonce, ciphertext) = data.split_at(NONCE_LEN);
    cipher
        .decrypt(Nonce::from_slice(nonce), ciphertext)
        .map_err(|_| ApiError::Internal("decryption failed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"campusrs-dev-key-32-bytes-long!!";

    #[test]
    fn roundtrips_and_detects_tampering() {
        let encrypted = encrypt(KEY, b"national-id-1234").unwrap();
        assert_ne!(&encrypted[12..], b"national-id-1234");
        assert_eq!(decrypt(KEY, &encrypted).unwrap(), b"national-id-1234");

        let mut tampered = encrypted.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(decrypt(KEY, &tampered).is_err());
    }

    #[test]
    fn rejects_bad_key() {
        assert!(encrypt(b"short", b"x").is_err());
    }
}
