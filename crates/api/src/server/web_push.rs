//! Web Push delivery: RFC 8291 payload encryption and RFC 8292 VAPID.
//!
//! Browsers subscribe through the service worker `PushManager` and send the
//! resulting subscription (endpoint + p256dh + auth) to `push_register_token`
//! as JSON. The job worker hands that token to [`deliver`], which encrypts the
//! payload and posts it to the browser's push service. VAPID keys come from
//! `VAPID_PRIVATE_KEY` / `VAPID_PUBLIC_KEY`; when they are absent, ephemeral
//! development keys are generated so subscriptions still work for this
//! process lifetime (they are logged and do not survive a restart).

use std::sync::OnceLock;

use aes_gcm::aead::Aead;
use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

use super::notifications::{LogOnlyPushProvider, PushMessage, PushProvider};

/// A browser push subscription as produced by `PushSubscription.toJSON()`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WebPushSubscription {
    pub endpoint: String,
    pub keys: WebPushSubscriptionKeys,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WebPushSubscriptionKeys {
    /// Base64url-encoded uncompressed P-256 public key.
    pub p256dh: String,
    /// Base64url-encoded 16-byte authentication secret.
    pub auth: String,
}

/// VAPID application-server identity.
#[derive(Debug, Clone)]
pub struct VapidKeys {
    private: SecretKey,
    public: Vec<u8>,
    subject: String,
}

impl VapidKeys {
    /// Reads `VAPID_PRIVATE_KEY`, `VAPID_PUBLIC_KEY` and `VAPID_SUBJECT`.
    pub fn from_env() -> Option<Self> {
        let private = std::env::var("VAPID_PRIVATE_KEY").ok()?;
        let public = std::env::var("VAPID_PUBLIC_KEY").ok()?;
        let subject = std::env::var("VAPID_SUBJECT")
            .unwrap_or_else(|_| "mailto:admin@campusrs.local".to_string());
        Self::from_base64(&private, &public, &subject).ok()
    }

    /// Builds keys from base64url private scalar and public point.
    pub fn from_base64(private: &str, public: &str, subject: &str) -> Result<Self, String> {
        let private_bytes = URL_SAFE_NO_PAD
            .decode(private)
            .map_err(|_| "VAPID_PRIVATE_KEY is not base64url".to_string())?;
        let private = SecretKey::from_slice(&private_bytes)
            .map_err(|_| "VAPID_PRIVATE_KEY is not a P-256 scalar".to_string())?;
        let public = URL_SAFE_NO_PAD
            .decode(public)
            .map_err(|_| "VAPID_PUBLIC_KEY is not base64url".to_string())?;
        if public.len() != 65 || public.first() != Some(&0x04) {
            return Err("VAPID_PUBLIC_KEY must be a 65-byte uncompressed point".into());
        }
        let expected = private.public_key().as_affine().to_sec1_point(false);
        if expected.as_bytes() != public.as_slice() {
            return Err("VAPID_PUBLIC_KEY does not match the private key".into());
        }
        Ok(Self {
            private,
            public,
            subject: subject.to_string(),
        })
    }

    /// Generates a fresh key pair (development only).
    pub fn generate(subject: String) -> Result<Self, String> {
        let private = random_secret()?;
        let public = private.public_key().as_affine().to_sec1_point(false);
        Ok(Self {
            private,
            public: public.as_bytes().to_vec(),
            subject,
        })
    }

    /// Base64url uncompressed public key, the value a browser needs.
    pub fn public_base64(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.public)
    }
}

fn random_secret() -> Result<SecretKey, String> {
    use rand::RngCore;
    let mut rng = rand::thread_rng();
    for _ in 0..64 {
        let mut bytes = [0u8; 32];
        rng.fill_bytes(&mut bytes);
        if let Ok(secret) = SecretKey::from_slice(&bytes) {
            return Ok(secret);
        }
    }
    Err("could not generate a P-256 scalar".into())
}

/// Process-wide VAPID keys: from the environment, or ephemeral development keys.
pub fn vapid_keys() -> Option<VapidKeys> {
    static KEYS: OnceLock<Option<VapidKeys>> = OnceLock::new();
    KEYS.get_or_init(|| {
        if let Some(keys) = VapidKeys::from_env() {
            return Some(keys);
        }
        match VapidKeys::generate("mailto:admin@campusrs.local".to_string()) {
            Ok(keys) => {
                tracing::warn!(
                    public_key = %keys.public_base64(),
                    "VAPID keys are not configured; generated ephemeral development keys"
                );
                Some(keys)
            }
            Err(error) => {
                tracing::warn!(%error, "could not generate VAPID keys; push falls back to logging");
                None
            }
        }
    })
    .clone()
}

fn endpoint_origin(endpoint: &str) -> Result<String, String> {
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| "push endpoint is not a URL".to_string())?;
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .filter(|authority| !authority.is_empty())
        .ok_or_else(|| "push endpoint has no host".to_string())?;
    Ok(format!("{scheme}://{authority}"))
}

/// Builds the `Authorization: vapid ...` header for a push endpoint.
pub fn vapid_authorization(keys: &VapidKeys, endpoint: &str, now: i64) -> Result<String, String> {
    let audience = endpoint_origin(endpoint)?;
    let header = serde_json::json!({ "typ": "JWT", "alg": "ES256" });
    let claims = serde_json::json!({
        "aud": audience,
        "exp": now + 12 * 3600,
        "sub": keys.subject,
    });
    let encode = |value: &serde_json::Value| -> Result<String, String> {
        Ok(URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).map_err(|e| e.to_string())?))
    };
    let signing_input = format!("{}.{}", encode(&header)?, encode(&claims)?);
    let signing_key = SigningKey::from_slice(&keys.private.to_bytes())
        .map_err(|e| format!("invalid VAPID signing key: {e}"))?;
    let signature: Signature = signing_key.sign(signing_input.as_bytes());
    let token = format!(
        "{signing_input}.{}",
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    );
    Ok(format!("vapid t={token}, k={}", keys.public_base64()))
}

/// Encrypts one push payload record (RFC 8291, `aes128gcm`).
///
/// The salt and application-server key are parameters so the RFC test vector
/// can be reproduced exactly.
pub fn encrypt_payload(
    ua_public: &[u8],
    auth_secret: &[u8],
    plaintext: &[u8],
    as_secret: &SecretKey,
    salt: &[u8; 16],
) -> Result<Vec<u8>, String> {
    let ua = PublicKey::from_sec1_bytes(ua_public)
        .map_err(|_| "subscription p256dh is not a P-256 point".to_string())?;
    let shared = as_secret.diffie_hellman(&ua);
    let as_public = as_secret.public_key().as_affine().to_sec1_point(false);

    // ikm = HKDF(auth_secret, ecdh_secret, "WebPush: info" || ua || as)
    let mut key_info = Vec::with_capacity(14 + ua_public.len() + 65);
    key_info.extend_from_slice(b"WebPush: info\x00");
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(as_public.as_bytes());
    let ikm_hkdf = Hkdf::<Sha256>::new(Some(auth_secret), shared.raw_secret_bytes());
    let mut ikm = [0u8; 32];
    ikm_hkdf
        .expand(&key_info, &mut ikm)
        .map_err(|_| "HKDF expand failed".to_string())?;

    // cek/nonce = HKDF(salt, ikm, "Content-Encoding: ...")
    let hkdf = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut cek = [0u8; 16];
    hkdf.expand(b"Content-Encoding: aes128gcm\x00", &mut cek)
        .map_err(|_| "HKDF expand failed".to_string())?;
    let mut nonce = [0u8; 12];
    hkdf.expand(b"Content-Encoding: nonce\x00", &mut nonce)
        .map_err(|_| "HKDF expand failed".to_string())?;

    // Single record with the last-record padding delimiter 0x02.
    let mut record = plaintext.to_vec();
    record.push(0x02);
    let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|_| "invalid CEK".to_string())?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), record.as_ref())
        .map_err(|_| "payload encryption failed".to_string())?;

    let mut body = Vec::with_capacity(16 + 4 + 1 + 65 + ciphertext.len());
    body.extend_from_slice(salt);
    body.extend_from_slice(&4096u32.to_be_bytes());
    body.push(65);
    body.extend_from_slice(as_public.as_bytes());
    body.extend_from_slice(&ciphertext);
    Ok(body)
}

/// Encrypts a payload for a subscription with a fresh salt and key pair.
pub fn push_body(subscription: &WebPushSubscription, payload: &[u8]) -> Result<Vec<u8>, String> {
    use rand::RngCore;
    let ua_public = URL_SAFE_NO_PAD
        .decode(&subscription.keys.p256dh)
        .map_err(|_| "subscription p256dh is not base64url".to_string())?;
    let auth_secret = URL_SAFE_NO_PAD
        .decode(&subscription.keys.auth)
        .map_err(|_| "subscription auth is not base64url".to_string())?;
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let as_secret = random_secret()?;
    encrypt_payload(&ua_public, &auth_secret, payload, &as_secret, &salt)
}

/// Browser push provider backed by the subscription's push service.
pub struct WebPushProvider {
    keys: VapidKeys,
    client: reqwest::Client,
    ttl: u32,
}

impl WebPushProvider {
    pub fn new(keys: VapidKeys) -> Self {
        Self {
            keys,
            client: reqwest::Client::new(),
            ttl: 86_400,
        }
    }
}

#[async_trait::async_trait]
impl PushProvider for WebPushProvider {
    fn name(&self) -> &'static str {
        "web-push"
    }

    async fn send(&self, token: &str, message: &PushMessage) -> Result<String, String> {
        let subscription: WebPushSubscription = serde_json::from_str(token)
            .map_err(|_| "token is not a web push subscription".to_string())?;
        let payload = serde_json::to_vec(&serde_json::json!({
            "title": message.title,
            "body": message.body,
            "url": message.url,
        }))
        .map_err(|e| e.to_string())?;
        let body = push_body(&subscription, &payload)?;
        let authorization = vapid_authorization(
            &self.keys,
            &subscription.endpoint,
            chrono::Utc::now().timestamp(),
        )?;
        let response = self
            .client
            .post(&subscription.endpoint)
            .header("Authorization", authorization)
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("TTL", self.ttl.to_string())
            .body(body)
            .send()
            .await
            .map_err(|e| format!("push request failed: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(format!("push service returned {status}: {detail}"));
        }
        Ok(format!("webpush-{}", uuid::Uuid::new_v4().simple()))
    }
}

/// Delivers a push token: web push subscriptions go to the browser push
/// service when VAPID keys are configured; anything else is logged.
pub async fn deliver(token: &str, message: &PushMessage) -> Result<String, String> {
    if let Some(keys) = vapid_keys()
        && serde_json::from_str::<WebPushSubscription>(token).is_ok()
    {
        return WebPushProvider::new(keys).send(token, message).await;
    }
    LogOnlyPushProvider.send(token, message).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier;

    #[test]
    fn origin_is_extracted_from_endpoint() {
        assert_eq!(
            endpoint_origin("https://fcm.googleapis.com/wp/abc?x=1").unwrap(),
            "https://fcm.googleapis.com"
        );
        assert_eq!(
            endpoint_origin("https://updates.push.services.mozilla.com:8443/wpush").unwrap(),
            "https://updates.push.services.mozilla.com:8443"
        );
        assert!(endpoint_origin("not-a-url").is_err());
    }

    #[test]
    fn vapid_jwt_is_signed_and_verifiable() {
        let keys = VapidKeys::generate("mailto:test@campusrs.local".to_string()).unwrap();
        let header =
            vapid_authorization(&keys, "https://push.example.test/send/1", 1_700_000_000).unwrap();
        assert!(header.starts_with("vapid t="));
        assert!(header.contains(", k="));
        let token = header
            .trim_start_matches("vapid t=")
            .split(", k=")
            .next()
            .unwrap();
        let (signing_input, signature_b64) = token.rsplit_once('.').unwrap();
        let signature_bytes = URL_SAFE_NO_PAD.decode(signature_b64).unwrap();
        let signature = Signature::from_slice(&signature_bytes).unwrap();
        let verifying = VerifyingKey::from(&keys.private.public_key());
        verifying
            .verify(signing_input.as_bytes(), &signature)
            .unwrap();

        let claims_b64 = signing_input.split('.').nth(1).unwrap();
        let claims: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims_b64).unwrap()).unwrap();
        assert_eq!(claims["aud"], "https://push.example.test");
        assert_eq!(claims["exp"], 1_700_000_000 + 12 * 3600);
    }

    /// RFC 8291 Appendix A test vector.
    #[test]
    fn rfc8291_test_vector() {
        let decode = |value: &str| URL_SAFE_NO_PAD.decode(value).unwrap();
        let ua_public = decode(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        );
        let auth = decode("BTBZMqHH6r4Tts7J_aSIgg");
        // The application-server key from the RFC vector (public point BP4z...).
        let as_secret =
            SecretKey::from_slice(&decode("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let salt: Vec<u8> = decode("DGv6ra1nlYgDCS1FRnbzlw");
        let salt: [u8; 16] = salt.try_into().unwrap();
        let body = encrypt_payload(
            &ua_public,
            &auth,
            b"When I grow up, I want to be a watermelon",
            &as_secret,
            &salt,
        )
        .unwrap();
        assert_eq!(
            URL_SAFE_NO_PAD.encode(&body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn body_layout_has_salt_record_size_and_key() {
        let ua_secret = random_secret().unwrap();
        let ua_public = ua_secret.public_key().as_affine().to_sec1_point(false);
        let subscription = WebPushSubscription {
            endpoint: "https://push.example.test/send/1".into(),
            keys: WebPushSubscriptionKeys {
                p256dh: URL_SAFE_NO_PAD.encode(ua_public.as_bytes()),
                auth: URL_SAFE_NO_PAD.encode([7u8; 16]),
            },
        };
        let body = push_body(&subscription, b"hello").unwrap();
        assert_eq!(body.len(), 16 + 4 + 1 + 65 + 5 + 1 + 16);
        assert_eq!(&body[16..20], &4096u32.to_be_bytes());
        assert_eq!(body[20], 65);
        assert_eq!(body[21], 0x04);
    }
}
