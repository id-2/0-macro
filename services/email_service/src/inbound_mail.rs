//! Types and ports of inbound `@rox.one` mail, shared by the HTTP adapter in
//! `api::email::inbound` and the outbound adapters that deliver messages.

use std::future::Future;
use std::pin::Pin;

use axum::http::StatusCode;
use rox_user_id::handle::{MailboxHandle, ROX_MAIL_DOMAIN};
use uuid::Uuid;

/// Boxed future alias for object-safe inbound directory and storage ports.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Active mailbox metadata required by the inbound/outbound policy gates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InboundMailboxRecord {
    pub account_id: Uuid,
    pub handle: String,
    pub address: String,
    pub inbound_ready: bool,
    pub outbound_ready: bool,
    pub blocked: bool,
}

impl InboundMailboxRecord {
    /// Builds a record for a valid handle and readiness flags.
    pub fn new(
        account_id: Uuid,
        handle: &MailboxHandle,
        inbound_ready: bool,
        outbound_ready: bool,
        blocked: bool,
    ) -> Self {
        Self {
            account_id,
            handle: handle.as_str().to_owned(),
            address: handle.email_address(),
            inbound_ready: if blocked { false } else { inbound_ready },
            outbound_ready: if blocked { false } else { outbound_ready },
            blocked,
        }
    }
}

/// Attachment metadata extracted safely from the payload or MIME parts.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InboundAttachmentMetadata {
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub content_id: Option<String>,
    #[serde(default)]
    pub is_inline: bool,
}

/// Persisted representation of a delivered inbound email message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredInboundMessage {
    pub id: Uuid,
    pub recipient_account_id: Uuid,
    pub recipient_address: String,
    pub envelope_from: String,
    pub message_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub thread_id: Uuid,
    pub subject: String,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
    pub attachments: Vec<InboundAttachmentMetadata>,
    pub received_at_unix: i64,
}

/// Result of an idempotent delivery operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryRecord {
    pub message: StoredInboundMessage,
    pub deduplicated: bool,
}

/// Errors produced by inbound authentication, recipient lookup, anti-spoofing,
/// and message storage.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InboundEmailError {
    #[error("unauthorized inbound email request")]
    Unauthorized,
    #[error("invalid inbound HMAC signature")]
    InvalidSignature,
    #[error("inbound request timestamp is outside the anti-replay window")]
    ReplayDetected,
    #[error("invalid inbound email payload: {0}")]
    InvalidPayload(String),
    #[error("recipient mailbox does not exist")]
    UnknownRecipient,
    #[error("recipient mailbox is blocked")]
    RecipientBlocked,
    #[error("recipient mailbox is not ready for inbound delivery")]
    RecipientNotReady,
    #[error("catch-all and non-Rox routing are forbidden")]
    CatchAllForbidden,
    #[error("sender address is not authorized")]
    UnauthorizedSender,
    #[error("account cannot send from another user's Rox address")]
    SenderSpoofingDenied,
    #[error("mailbox is not ready for outbound sending")]
    SenderNotReady,
    #[error("inbound storage unavailable")]
    StorageUnavailable,
}

impl InboundEmailError {
    /// Maps each domain failure to its HTTP status code.
    pub const fn status_code(&self) -> StatusCode {
        match self {
            Self::Unauthorized | Self::InvalidSignature | Self::ReplayDetected => {
                StatusCode::UNAUTHORIZED
            }
            Self::InvalidPayload(_) => StatusCode::BAD_REQUEST,
            Self::UnknownRecipient => StatusCode::NOT_FOUND,
            Self::RecipientBlocked
            | Self::RecipientNotReady
            | Self::CatchAllForbidden
            | Self::UnauthorizedSender
            | Self::SenderSpoofingDenied
            | Self::SenderNotReady => StatusCode::FORBIDDEN,
            Self::StorageUnavailable => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// Read-only directory port resolving exact `@rox.one` handles without catch-all.
pub trait InboundMailboxLookup: Send + Sync {
    /// Strict exact lookup by normalized lowercase handle (no wildcards/catch-all).
    fn lookup_by_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> BoxFuture<'a, Result<Option<InboundMailboxRecord>, InboundEmailError>>;

    /// Looks up the mailbox bound to `account_id`.
    fn lookup_by_account(
        &self,
        account_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<InboundMailboxRecord>, InboundEmailError>>;

    /// Resolves an authenticated caller's immutable `account_id` from
    /// `account_user_links` via `user_profile_id` (`macro|<email>`) and/or
    /// `rox_user_id` (UUID). Fails closed (`Ok(None)`) when unlinked.
    fn resolve_account_id<'a>(
        &'a self,
        user_profile_id: &'a str,
        rox_user_id: Option<Uuid>,
    ) -> BoxFuture<'a, Result<Option<Uuid>, InboundEmailError>> {
        let _ = (user_profile_id, rox_user_id);
        Box::pin(async { Ok(None) })
    }
}

/// Persistence port for idempotent per-account inbound message storage & threading.
pub trait InboundMessageStore: Send + Sync {
    /// Atomically checks `(recipient_account_id, message_id)` for deduplication,
    /// resolves `thread_id` within `recipient_account_id`'s mailbox only, and
    /// persists the message if not already delivered.
    fn deliver_idempotent<'a>(
        &'a self,
        draft: InboundMessageDraft,
    ) -> BoxFuture<'a, Result<DeliveryRecord, InboundEmailError>>;
}

/// Validated, sanitized message ready to be threaded and persisted for one account.
#[derive(Clone, Debug)]
pub struct InboundMessageDraft {
    pub recipient_account_id: Uuid,
    pub recipient_address: String,
    pub envelope_from: String,
    pub message_id: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub subject: String,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
    pub raw_mime: Option<String>,
    pub from_header: Option<String>,
    pub to_headers: Vec<String>,
    pub attachments: Vec<InboundAttachmentMetadata>,
    pub received_at_unix: i64,
}

/// Whether mailparse can decode the encoded words of `text` without stalling
/// the worker: it reads a line from its start for every `=?` in it.
pub(crate) fn header_decoding_is_cheap(text: &str) -> bool {
    const MAX_STEPS: usize = 50_000_000;
    let steps = |line: &str| line.match_indices("=?").map(|(at, _)| at).sum::<usize>();
    text.lines().map(steps).sum::<usize>() <= MAX_STEPS
}

/// Whether mailparse can parse `raw_mime` within reasonable time and memory. It
/// builds the whole tree before a caller can count its parts.
pub(crate) fn mime_is_cheap_to_parse(raw_mime: &str) -> bool {
    const MAX_DELIMITER_LINES: usize = 10_000;
    let delimiter_lines = raw_mime
        .lines()
        .filter(|line| line.starts_with("--"))
        .count();
    delimiter_lines <= MAX_DELIMITER_LINES && header_decoding_is_cheap(raw_mime)
}

/// PostgreSQL text can't hold U+0000, however often the sender retries.
pub(crate) fn remove_nul(mut value: String) -> String {
    value.retain(|character| character != '\0');
    value
}

pub(crate) fn strip_single_angle_brackets(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed
            .bytes()
            .any(|b| b.is_ascii_control() || b == b',' || b == b';')
    {
        return None;
    }
    let inner = if let Some(rest) = trimmed.strip_prefix('<') {
        rest.strip_suffix('>')?
    } else {
        trimmed
    };
    if inner.is_empty() || inner.contains('<') || inner.contains('>') || inner.contains(' ') {
        return None;
    }
    Some(inner)
}

pub(crate) fn parse_rox_recipient_handle(
    envelope_to: &str,
) -> Result<MailboxHandle, InboundEmailError> {
    let inner =
        strip_single_angle_brackets(envelope_to).ok_or(InboundEmailError::CatchAllForbidden)?;

    let (local, domain) = inner
        .split_once('@')
        .ok_or(InboundEmailError::CatchAllForbidden)?;
    if domain.contains('@') || !domain.eq_ignore_ascii_case(ROX_MAIL_DOMAIN) {
        return Err(InboundEmailError::CatchAllForbidden);
    }

    let local_lower = local.to_ascii_lowercase();
    if local_lower.contains('*')
        || local_lower.contains('+')
        || local_lower == "catchall"
        || local_lower == "catch-all"
    {
        return Err(InboundEmailError::CatchAllForbidden);
    }

    MailboxHandle::parse(&local_lower).map_err(|_| InboundEmailError::CatchAllForbidden)
}
