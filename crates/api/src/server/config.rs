/// Runtime configuration from environment variables. Defaults are safe for
/// local development; production requires explicit values.
#[derive(Debug, Clone)]
pub struct Config {
    /// `Secure` on session cookies. Must be true behind HTTPS.
    pub cookie_secure: bool,
    pub session_hours: i64,
    pub remember_days: i64,
    pub max_login_attempts: i64,
    pub login_window_minutes: i64,
    /// Optional origin allowed for cookie-authenticated requests.
    pub allowed_origin: Option<String>,
    pub environment: String,
    /// Seeds the demo institution on first run (development default).
    pub seed_demo: bool,
    /// 32-byte key (base64) for AES-GCM encryption of sensitive fields.
    pub encryption_key: Vec<u8>,
}

impl Config {
    pub fn from_env() -> Self {
        let production = std::env::var("CAMPUS_ENV")
            .map(|v| v == "production")
            .unwrap_or(false);
        let encryption_key = std::env::var("CAMPUS_ENCRYPTION_KEY")
            .ok()
            .and_then(|k| {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD.decode(k).ok()
            })
            .filter(|k| k.len() == 32)
            .unwrap_or_else(|| {
                if production {
                    panic!(
                        "CAMPUS_ENCRYPTION_KEY must be a base64-encoded 32-byte key in production"
                    );
                }
                // Development-only deterministic key. Never used in production.
                b"campusrs-dev-key-32-bytes-long!!".to_vec()
            });
        Self {
            cookie_secure: production
                || std::env::var("CAMPUS_COOKIE_SECURE")
                    .map(|v| v == "true")
                    .unwrap_or(false),
            session_hours: std::env::var("CAMPUS_SESSION_HOURS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(12),
            remember_days: std::env::var("CAMPUS_REMEMBER_DAYS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
            max_login_attempts: std::env::var("CAMPUS_MAX_LOGIN_ATTEMPTS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8),
            login_window_minutes: 15,
            allowed_origin: std::env::var("CAMPUS_ALLOWED_ORIGIN").ok(),
            environment: if production {
                "production".into()
            } else {
                "development".into()
            },
            seed_demo: std::env::var("CAMPUS_SEED_DEMO")
                .map(|v| v != "0")
                .unwrap_or(!production),
            encryption_key,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cookie_secure: false,
            session_hours: 12,
            remember_days: 30,
            max_login_attempts: 8,
            login_window_minutes: 15,
            allowed_origin: None,
            environment: "development".into(),
            seed_demo: true,
            encryption_key: b"campusrs-dev-key-32-bytes-long!!".to_vec(),
        }
    }
}
