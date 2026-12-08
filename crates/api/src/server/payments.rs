//! Payment gateway abstraction.
//!
//! Three implementations share one trait:
//! - [`ManualGateway`] records offline collections (cash, cheque, DD, UPI
//!   reference) with no network calls;
//! - [`MockGateway`] is an in-memory sandbox used by tests and demos;
//! - [`RazorpayStyleGateway`] verifies Razorpay-style HMAC-SHA256 signatures and
//!   models order/refund lifecycle. HTTP transport is intentionally injected
//!   at the edge; the security-critical signature check lives here.

use async_trait::async_trait;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OrderRequest {
    /// Amount in minor units (paise).
    pub amount_minor: i64,
    pub currency: String,
    pub receipt: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Created,
    Paid,
    Failed,
    Refunded,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Order {
    pub id: String,
    pub amount_minor: i64,
    pub currency: String,
    pub status: OrderStatus,
    /// Public key id for the checkout widget, when online.
    pub key_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VerifiedPayment {
    pub order_id: String,
    pub payment_id: String,
    pub captured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RefundRequest {
    pub payment_id: String,
    /// Amount to refund, in minor units.
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefundStatus {
    Processed,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Refund {
    pub id: String,
    pub payment_id: String,
    pub amount_minor: i64,
    pub status: RefundStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PaymentError {
    #[error("amount must be positive")]
    InvalidAmount,
    #[error("order not found")]
    OrderNotFound,
    #[error("invalid payment signature")]
    InvalidSignature,
    #[error("refund exceeds the captured amount")]
    RefundExceedsPayment,
    #[error("gateway error: {0}")]
    Gateway(String),
}

/// Common interface for every payment method.
#[async_trait]
pub trait PaymentGateway: Send + Sync {
    fn name(&self) -> &'static str;

    /// Offline gateways never leave the server.
    fn is_online(&self) -> bool;

    async fn create_order(&self, request: &OrderRequest) -> Result<Order, PaymentError>;

    /// Verifies a payment. `signature` is the gateway-provided proof (or the
    /// UPI/cheque reference for manual collections).
    async fn verify(
        &self,
        order_id: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<VerifiedPayment, PaymentError>;

    async fn refund(&self, request: &RefundRequest) -> Result<Refund, PaymentError>;

    /// Sandbox-only: the signature a fake checkout would return. Production
    /// gateways return `None` and the real checkout supplies the signature.
    fn sandbox_signature(&self, _order_id: &str, _payment_id: &str) -> Option<String> {
        None
    }
}

fn validate(request: &OrderRequest) -> Result<(), PaymentError> {
    if request.amount_minor <= 0 {
        return Err(PaymentError::InvalidAmount);
    }
    if request.currency.len() != 3 {
        return Err(PaymentError::Gateway("currency must be ISO-4217".into()));
    }
    Ok(())
}

fn hmac_hex(secret: &[u8], message: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(message);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn signatures_match(expected: &str, provided: &str) -> bool {
    // Constant-time comparison of equal-length hex strings.
    if expected.len() != provided.len() {
        return false;
    }
    expected
        .bytes()
        .zip(provided.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

// ---------------------------------------------------------------- manual

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualMode {
    Cash,
    Cheque,
    DemandDraft,
    Upi,
}

impl ManualMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Cheque => "cheque",
            Self::DemandDraft => "dd",
            Self::Upi => "upi",
        }
    }
}

/// Offline collections recorded by the accounts desk.
#[derive(Debug, Default)]
pub struct ManualGateway {
    orders: Mutex<HashMap<String, Order>>,
    refunded: Mutex<HashMap<String, i64>>,
}

impl ManualGateway {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl PaymentGateway for ManualGateway {
    fn name(&self) -> &'static str {
        "manual"
    }

    fn is_online(&self) -> bool {
        false
    }

    async fn create_order(&self, request: &OrderRequest) -> Result<Order, PaymentError> {
        validate(request)?;
        let order = Order {
            id: format!("manual_{}", Uuid::new_v4().simple()),
            amount_minor: request.amount_minor,
            currency: request.currency.clone(),
            status: OrderStatus::Created,
            key_id: None,
        };
        self.orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .insert(order.id.clone(), order.clone());
        Ok(order)
    }

    async fn verify(
        &self,
        order_id: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<VerifiedPayment, PaymentError> {
        if signature.trim().is_empty() || payment_id.trim().is_empty() {
            return Err(PaymentError::InvalidSignature);
        }
        let mut orders = self
            .orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let order = orders
            .get_mut(order_id)
            .ok_or(PaymentError::OrderNotFound)?;
        order.status = OrderStatus::Paid;
        Ok(VerifiedPayment {
            order_id: order_id.to_string(),
            payment_id: payment_id.to_string(),
            captured: true,
        })
    }

    async fn refund(&self, request: &RefundRequest) -> Result<Refund, PaymentError> {
        if request.amount_minor <= 0 {
            return Err(PaymentError::InvalidAmount);
        }
        let mut refunded = self
            .refunded
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let total = refunded.entry(request.payment_id.clone()).or_insert(0);
        *total = total
            .checked_add(request.amount_minor)
            .ok_or(PaymentError::RefundExceedsPayment)?;
        Ok(Refund {
            id: format!("refund_{}", Uuid::new_v4().simple()),
            payment_id: request.payment_id.clone(),
            amount_minor: request.amount_minor,
            status: RefundStatus::Processed,
        })
    }
}

// ------------------------------------------------------------------ mock

/// In-memory sandbox. Signatures are `hex(hmac_sha256(secret, order|payment))`.
#[derive(Debug)]
pub struct MockGateway {
    secret: Vec<u8>,
    orders: Mutex<HashMap<String, Order>>,
    captured: Mutex<HashMap<String, i64>>,
    refunded: Mutex<HashMap<String, i64>>,
}

impl MockGateway {
    pub fn new(secret: impl Into<Vec<u8>>) -> Self {
        Self {
            secret: secret.into(),
            orders: Mutex::new(HashMap::new()),
            captured: Mutex::new(HashMap::new()),
            refunded: Mutex::new(HashMap::new()),
        }
    }

    /// Signature a sandbox checkout would produce.
    pub fn signature(&self, order_id: &str, payment_id: &str) -> String {
        hmac_hex(&self.secret, format!("{order_id}|{payment_id}").as_bytes())
    }
}

#[async_trait]
impl PaymentGateway for MockGateway {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn is_online(&self) -> bool {
        true
    }

    async fn create_order(&self, request: &OrderRequest) -> Result<Order, PaymentError> {
        validate(request)?;
        let order = Order {
            id: format!("order_{}", Uuid::new_v4().simple()),
            amount_minor: request.amount_minor,
            currency: request.currency.clone(),
            status: OrderStatus::Created,
            key_id: Some("mock_key".into()),
        };
        self.orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .insert(order.id.clone(), order.clone());
        Ok(order)
    }

    async fn verify(
        &self,
        order_id: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<VerifiedPayment, PaymentError> {
        let orders = self
            .orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let order = orders.get(order_id).ok_or(PaymentError::OrderNotFound)?;
        let expected = self.signature(order_id, payment_id);
        if !signatures_match(&expected, signature) {
            return Err(PaymentError::InvalidSignature);
        }
        self.captured
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .insert(payment_id.to_string(), order.amount_minor);
        Ok(VerifiedPayment {
            order_id: order_id.to_string(),
            payment_id: payment_id.to_string(),
            captured: true,
        })
    }

    async fn refund(&self, request: &RefundRequest) -> Result<Refund, PaymentError> {
        if request.amount_minor <= 0 {
            return Err(PaymentError::InvalidAmount);
        }
        let captured = self
            .captured
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .get(&request.payment_id)
            .copied()
            .unwrap_or(0);
        let mut refunded = self
            .refunded
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let total = refunded.entry(request.payment_id.clone()).or_insert(0);
        if *total + request.amount_minor > captured {
            return Err(PaymentError::RefundExceedsPayment);
        }
        *total += request.amount_minor;
        Ok(Refund {
            id: format!("rfnd_{}", Uuid::new_v4().simple()),
            payment_id: request.payment_id.clone(),
            amount_minor: request.amount_minor,
            status: RefundStatus::Processed,
        })
    }

    fn sandbox_signature(&self, order_id: &str, payment_id: &str) -> Option<String> {
        Some(self.signature(order_id, payment_id))
    }
}

// -------------------------------------------------------------- razorpay

/// Razorpay-style gateway: `razorpay_signature = HMAC_SHA256(order_id |
/// payment_id, key_secret)`.
#[derive(Debug)]
pub struct RazorpayStyleGateway {
    key_id: String,
    key_secret: Vec<u8>,
    orders: Mutex<HashMap<String, Order>>,
    captured: Mutex<HashMap<String, i64>>,
    refunded: Mutex<HashMap<String, i64>>,
}

impl RazorpayStyleGateway {
    pub fn new(key_id: impl Into<String>, key_secret: impl Into<Vec<u8>>) -> Self {
        Self {
            key_id: key_id.into(),
            key_secret: key_secret.into(),
            orders: Mutex::new(HashMap::new()),
            captured: Mutex::new(HashMap::new()),
            refunded: Mutex::new(HashMap::new()),
        }
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The signature Razorpay sends after a successful checkout.
    pub fn signature(&self, order_id: &str, payment_id: &str) -> String {
        hmac_hex(
            &self.key_secret,
            format!("{order_id}|{payment_id}").as_bytes(),
        )
    }
}

#[async_trait]
impl PaymentGateway for RazorpayStyleGateway {
    fn name(&self) -> &'static str {
        "razorpay"
    }

    fn is_online(&self) -> bool {
        true
    }

    async fn create_order(&self, request: &OrderRequest) -> Result<Order, PaymentError> {
        validate(request)?;
        let order = Order {
            id: format!("order_{}", Uuid::new_v4().simple()),
            amount_minor: request.amount_minor,
            currency: request.currency.clone(),
            status: OrderStatus::Created,
            key_id: Some(self.key_id.clone()),
        };
        self.orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .insert(order.id.clone(), order.clone());
        Ok(order)
    }

    async fn verify(
        &self,
        order_id: &str,
        payment_id: &str,
        signature: &str,
    ) -> Result<VerifiedPayment, PaymentError> {
        let orders = self
            .orders
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let order = orders.get(order_id).ok_or(PaymentError::OrderNotFound)?;
        let expected = self.signature(order_id, payment_id);
        if !signatures_match(&expected, signature) {
            return Err(PaymentError::InvalidSignature);
        }
        self.captured
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .insert(payment_id.to_string(), order.amount_minor);
        Ok(VerifiedPayment {
            order_id: order_id.to_string(),
            payment_id: payment_id.to_string(),
            captured: true,
        })
    }

    async fn refund(&self, request: &RefundRequest) -> Result<Refund, PaymentError> {
        if request.amount_minor <= 0 {
            return Err(PaymentError::InvalidAmount);
        }
        let captured = self
            .captured
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?
            .get(&request.payment_id)
            .copied()
            .unwrap_or(0);
        let mut refunded = self
            .refunded
            .lock()
            .map_err(|_| PaymentError::Gateway("lock poisoned".into()))?;
        let total = refunded.entry(request.payment_id.clone()).or_insert(0);
        if *total + request.amount_minor > captured {
            return Err(PaymentError::RefundExceedsPayment);
        }
        *total += request.amount_minor;
        Ok(Refund {
            id: format!("rfnd_{}", Uuid::new_v4().simple()),
            payment_id: request.payment_id.clone(),
            amount_minor: request.amount_minor,
            status: RefundStatus::Processed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(amount: i64) -> OrderRequest {
        OrderRequest {
            amount_minor: amount,
            currency: "INR".into(),
            receipt: "RCPT-1".into(),
            notes: None,
        }
    }

    #[tokio::test]
    async fn rejects_non_positive_amounts() {
        let gateway = ManualGateway::new();
        assert_eq!(
            gateway.create_order(&request(0)).await,
            Err(PaymentError::InvalidAmount)
        );
        assert!(gateway.create_order(&request(-5)).await.is_err());
        assert!(gateway.create_order(&request(100)).await.is_ok());
    }

    #[tokio::test]
    async fn manual_collection_requires_reference() {
        let gateway = ManualGateway::new();
        let order = gateway.create_order(&request(250_000)).await.unwrap();
        assert!(!gateway.is_online());
        assert_eq!(
            gateway.verify(&order.id, "UPI-123", "").await,
            Err(PaymentError::InvalidSignature)
        );
        let verified = gateway
            .verify(&order.id, "UPI-123", "UPI-123")
            .await
            .unwrap();
        assert!(verified.captured);
        assert_eq!(
            gateway.verify("missing", "x", "x").await,
            Err(PaymentError::OrderNotFound)
        );
    }

    #[tokio::test]
    async fn mock_signature_roundtrip() {
        let gateway = MockGateway::new("sandbox-secret");
        let order = gateway.create_order(&request(150_000)).await.unwrap();
        let signature = gateway.signature(&order.id, "pay_1");
        let verified = gateway
            .verify(&order.id, "pay_1", &signature)
            .await
            .unwrap();
        assert_eq!(verified.order_id, order.id);
        assert_eq!(
            gateway.verify(&order.id, "pay_2", &signature).await,
            Err(PaymentError::InvalidSignature)
        );
    }

    #[tokio::test]
    async fn razorpay_style_signature_is_verified() {
        let gateway = RazorpayStyleGateway::new("rzp_test_key", "rzp_secret");
        let order = gateway.create_order(&request(99_900)).await.unwrap();
        assert_eq!(order.key_id.as_deref(), Some("rzp_test_key"));
        let signature = gateway.signature(&order.id, "pay_abc");
        assert!(
            gateway
                .verify(&order.id, "pay_abc", &signature)
                .await
                .is_ok()
        );
        assert_eq!(
            gateway.verify(&order.id, "pay_abc", "deadbeef").await,
            Err(PaymentError::InvalidSignature)
        );
    }

    #[tokio::test]
    async fn refunds_cannot_exceed_captured() {
        let gateway = MockGateway::new("secret");
        let order = gateway.create_order(&request(10_000)).await.unwrap();
        let signature = gateway.signature(&order.id, "pay_r");
        gateway
            .verify(&order.id, "pay_r", &signature)
            .await
            .unwrap();
        assert!(
            gateway
                .refund(&RefundRequest {
                    payment_id: "pay_r".into(),
                    amount_minor: 4_000
                })
                .await
                .is_ok()
        );
        assert_eq!(
            gateway
                .refund(&RefundRequest {
                    payment_id: "pay_r".into(),
                    amount_minor: 7_000
                })
                .await,
            Err(PaymentError::RefundExceedsPayment)
        );
    }

    #[test]
    fn signature_format_is_stable() {
        let hex = hmac_hex(b"secret", b"order_1|pay_1");
        assert_eq!(hex.len(), 64);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(signatures_match(&hex, &hex));
        assert!(!signatures_match(&hex, &hex[1..]));
    }
}

// ---------------------------------------------------------------------------
// Process-wide gateway
// ---------------------------------------------------------------------------

use std::sync::OnceLock;

static GATEWAY: OnceLock<Box<dyn PaymentGateway>> = OnceLock::new();

/// The configured gateway: `mock` (sandbox default), `manual` or
/// `razorpay_style`. Razorpay-style still talks to no external service; a
/// checkout transport is injected at the edge.
pub fn gateway() -> &'static dyn PaymentGateway {
    GATEWAY
        .get_or_init(|| {
            match std::env::var("CAMPUS_PAYMENT_GATEWAY")
                .unwrap_or_else(|_| "mock".into())
                .as_str()
            {
                "razorpay_style" => Box::new(RazorpayStyleGateway::new(
                    std::env::var("RAZORPAY_KEY_ID").unwrap_or_default(),
                    std::env::var("RAZORPAY_KEY_SECRET").unwrap_or_default(),
                )),
                "manual" => Box::new(ManualGateway::new()),
                _ => Box::new(MockGateway::new(
                    std::env::var("CAMPUS_PAYMENT_SECRET")
                        .unwrap_or_else(|_| "campusrs-sandbox-secret".into()),
                )),
            }
        })
        .as_ref()
}
