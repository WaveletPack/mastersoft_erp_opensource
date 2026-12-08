//! Notification transport providers.
//!
//! The development provider only logs; production providers plug into the
//! same trait (email, SMS, WhatsApp, push) without changing callers.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboundMessage {
    pub channel: String,
    pub recipient: String,
    pub subject: Option<String>,
    pub body: String,
}

impl OutboundMessage {
    pub fn in_app(
        recipient: impl Into<String>,
        subject: impl Into<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            channel: "in_app".into(),
            recipient: recipient.into(),
            subject: Some(subject.into()),
            body: body.into(),
        }
    }
}

#[async_trait]
pub trait NotificationProvider: Send + Sync {
    fn channel(&self) -> &'static str;
    /// Returns a provider reference recorded on the delivery row.
    async fn send(&self, message: &OutboundMessage) -> Result<String, String>;
}

/// Development provider: writes a structured log line and returns a fake
/// provider reference. No external calls.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogOnlyProvider;

#[async_trait]
impl NotificationProvider for LogOnlyProvider {
    fn channel(&self) -> &'static str {
        "*"
    }

    async fn send(&self, message: &OutboundMessage) -> Result<String, String> {
        if message.recipient.trim().is_empty() {
            return Err("recipient is required".into());
        }
        let reference = format!("log-{}", Uuid::new_v4().simple());
        tracing::info!(
            channel = %message.channel,
            recipient = %message.recipient,
            subject = ?message.subject,
            provider_ref = %reference,
            "notification delivered by log-only provider"
        );
        Ok(reference)
    }
}

/// Registry that routes a message to the provider for its channel, falling
/// back to the development provider.
pub struct ProviderRegistry {
    providers: Vec<Box<dyn NotificationProvider>>,
    fallback: LogOnlyProvider,
}

impl ProviderRegistry {
    /// All-log-only registry for development and tests.
    pub fn development() -> Self {
        Self {
            providers: Vec::new(),
            fallback: LogOnlyProvider,
        }
    }

    pub fn with_provider(mut self, provider: Box<dyn NotificationProvider>) -> Self {
        self.providers.push(provider);
        self
    }

    pub async fn send(&self, message: &OutboundMessage) -> Result<String, String> {
        for provider in &self.providers {
            if provider.channel() == message.channel || provider.channel() == "*" {
                return provider.send(message).await;
            }
        }
        self.fallback.send(message).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn log_provider_returns_reference_and_validates() {
        let provider = LogOnlyProvider;
        let message = OutboundMessage::in_app("user@example.test", "Hello", "Body");
        let reference = provider.send(&message).await.unwrap();
        assert!(reference.starts_with("log-"));
        let empty = OutboundMessage::in_app("", "Hello", "Body");
        assert!(provider.send(&empty).await.is_err());
    }

    #[tokio::test]
    async fn registry_falls_back_to_dev_provider() {
        let registry = ProviderRegistry::development();
        let message = OutboundMessage::in_app("user@example.test", "Hello", "Body");
        assert!(registry.send(&message).await.is_ok());
    }
}

/// A push payload delivered to a device token.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PushMessage {
    pub title: String,
    pub body: String,
    pub url: Option<String>,
}

/// Transport for push notifications. Web push needs VAPID keys; the
/// development provider logs instead.
#[async_trait]
pub trait PushProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn send(&self, token: &str, message: &PushMessage) -> Result<String, String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LogOnlyPushProvider;

#[async_trait]
impl PushProvider for LogOnlyPushProvider {
    fn name(&self) -> &'static str {
        "log"
    }

    async fn send(&self, token: &str, message: &PushMessage) -> Result<String, String> {
        if token.trim().is_empty() {
            return Err("push token is required".into());
        }
        let reference = format!("push-log-{}", Uuid::new_v4().simple());
        tracing::info!(
            provider_ref = %reference,
            token_suffix = %&token[token.len().saturating_sub(6)..],
            title = %message.title,
            "push notification delivered by log-only provider"
        );
        Ok(reference)
    }
}

#[cfg(test)]
mod push_tests {
    use super::*;

    #[tokio::test]
    async fn log_provider_requires_a_token() {
        let provider = LogOnlyPushProvider;
        let message = PushMessage {
            title: "Hello".into(),
            body: "Body".into(),
            url: None,
        };
        assert!(provider.send("device-token-123", &message).await.is_ok());
        assert!(provider.send("", &message).await.is_err());
    }
}
