//! Protected internal inbound adapter for first-party `@rox.one` mailboxes
//! (`POST /email/inbound`).
//!
//! Security & domain invariants:
//! - Authenticates trusted callers via HMAC-SHA256 (`x-rox-inbound-signature` +
//!   `x-rox-inbound-timestamp` with a 5-minute anti-replay window) or the
//!   internal service API key (`InternalOnly` header). A supplied HMAC header
//!   that fails verification is never bypassed by an internal key.
//! - Strictly prohibits catch-all delivery: `envelope_to` must resolve to an
//!   exact active `handle@rox.one` row in `rox_mailboxes` (`inbound_ready = true`
//!   and not `blocked`). Unknown recipients return `404`; blocked/unready or
//!   catch-all addresses return `403`.
//! - Deduplicates idempotently per `(recipient_account_id, message_id)` so
//!   redelivery returns `200 OK` with `deduplicated: true` and never creates
//!   duplicate messages.
//! - Threads strictly within a single recipient's mailbox by `Message-ID`,
//!   `In-Reply-To`, and `References`.
//! - Verifies outbound sender ownership (`verify_outbound_sender`) so account A
//!   can never send mail from account B's `@rox.one` address.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use rox_authorization_inbound::INTERNAL_API_KEY_HEADER;
use rox_user_id::handle::{MailboxHandle, ROX_MAIL_DOMAIN};
use shared_types::response::ErrorResponse;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::api::context::ApiContext;
#[cfg(test)]
use crate::composition::api::PgInboundStore;

#[cfg(test)]
mod test;

/// Boxed future alias for object-safe inbound directory and storage ports.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Request header carrying the hex-encoded HMAC-SHA256 signature.
pub const ROX_INBOUND_SIGNATURE_HEADER: &str = "x-rox-inbound-signature";

/// Request header carrying the Unix timestamp (seconds) signed alongside the body.
pub const ROX_INBOUND_TIMESTAMP_HEADER: &str = "x-rox-inbound-timestamp";

/// Anti-replay window in seconds (5 minutes).
pub const DEFAULT_REPLAY_WINDOW_SECS: i64 = 300;

const MAX_RAW_MIME_BYTES: usize = 2 * 1024 * 1024;
const MAX_MIME_DEPTH: usize = 4;
const MAX_MIME_PARTS: usize = 64;
const MAX_MESSAGE_ID_LEN: usize = 998;
const MAX_FILENAME_LEN: usize = 200;

/// Authentication method accepted for an inbound request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InboundAuthMethod {
    HmacSha256 { timestamp_unix: i64 },
    InternalApiKey,
}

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

/// JSON payload accepted by `POST /email/inbound`.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct InboundEmailPayload {
    pub envelope_from: String,
    pub envelope_to: String,
    pub message_id: String,
    #[serde(default)]
    pub in_reply_to: Option<String>,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub from_header: Option<String>,
    #[serde(default)]
    pub to_headers: Vec<String>,
    #[serde(default)]
    pub text_body: Option<String>,
    #[serde(default)]
    pub html_body: Option<String>,
    #[serde(default)]
    pub raw_mime: Option<String>,
    #[serde(default)]
    pub attachments: Vec<InboundAttachmentMetadata>,
    #[serde(default)]
    pub received_at_unix: Option<i64>,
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

/// JSON response returned by `POST /email/inbound`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InboundEmailResponse {
    pub accepted: bool,
    pub deduplicated: bool,
    pub recipient_account_id: Uuid,
    pub recipient_address: String,
    pub message_id: String,
    pub thread_id: Uuid,
    pub stored_message_id: Uuid,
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

impl IntoResponse for InboundEmailError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        (
            status,
            Json(ErrorResponse {
                message: self.to_string().into(),
            }),
        )
            .into_response()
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

/// Deterministic in-memory directory & message store for inbound email delivery.
#[derive(Default)]
pub struct InMemoryInboundStore {
    state: Mutex<InMemoryInboundState>,
}

#[derive(Default)]
struct InMemoryInboundState {
    mailboxes_by_handle: HashMap<String, InboundMailboxRecord>,
    mailboxes_by_account: HashMap<Uuid, InboundMailboxRecord>,
    account_by_profile: HashMap<String, Uuid>,
    account_by_rox_user: HashMap<Uuid, Uuid>,
    messages_by_account: HashMap<Uuid, Vec<StoredInboundMessage>>,
    dedup_index: HashMap<(Uuid, String), StoredInboundMessage>,
    thread_index: HashMap<(Uuid, String), Uuid>,
}

impl InMemoryInboundStore {
    /// Creates an empty in-memory directory and message store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or updates a mailbox record in the directory.
    pub fn register_mailbox(&self, record: InboundMailboxRecord) {
        let mut guard = self.state.lock().expect("in-memory inbound store poisoned");
        let state = &mut *guard;
        if let Some(previous) = state.mailboxes_by_account.get(&record.account_id)
            && previous.handle != record.handle
        {
            let old_handle = previous.handle.clone();
            state.mailboxes_by_handle.remove(&old_handle);
        }
        state
            .mailboxes_by_handle
            .insert(record.handle.clone(), record.clone());
        state.mailboxes_by_account.insert(record.account_id, record);
    }

    /// Registers an identity link from `user_profile_id` / optional `rox_user_id`
    /// to an immutable `account_id` for caller sender verification tests.
    pub fn register_account_link(
        &self,
        account_id: Uuid,
        user_profile_id: impl Into<String>,
        rox_user_id: Option<Uuid>,
    ) {
        let mut guard = self.state.lock().expect("in-memory inbound store poisoned");
        guard
            .account_by_profile
            .insert(user_profile_id.into(), account_id);
        if let Some(rox_user_id) = rox_user_id {
            guard
                .account_by_rox_user
                .insert(rox_user_id, account_id);
        }
    }

    /// Returns all messages stored for `account_id` in delivery order.
    pub fn messages_for_account(&self, account_id: Uuid) -> Vec<StoredInboundMessage> {
        let guard = self.state.lock().expect("in-memory inbound store poisoned");
        guard
            .messages_by_account
            .get(&account_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Returns total stored messages across all accounts.
    pub fn total_message_count(&self) -> usize {
        let guard = self.state.lock().expect("in-memory inbound store poisoned");
        guard.dedup_index.len()
    }
}

impl InboundMailboxLookup for InMemoryInboundStore {
    fn lookup_by_handle<'a>(
        &'a self,
        handle: &'a str,
    ) -> BoxFuture<'a, Result<Option<InboundMailboxRecord>, InboundEmailError>> {
        let result = (|| {
            let Ok(parsed) = MailboxHandle::parse_normalized(handle) else {
                return Ok(None);
            };
            let guard = self
                .state
                .lock()
                .map_err(|_| InboundEmailError::StorageUnavailable)?;
            Ok(guard.mailboxes_by_handle.get(parsed.as_str()).cloned())
        })();
        Box::pin(async move { result })
    }

    fn lookup_by_account(
        &self,
        account_id: Uuid,
    ) -> BoxFuture<'_, Result<Option<InboundMailboxRecord>, InboundEmailError>> {
        let result = self
            .state
            .lock()
            .map(|guard| guard.mailboxes_by_account.get(&account_id).cloned())
            .map_err(|_| InboundEmailError::StorageUnavailable);
        Box::pin(async move { result })
    }

    fn resolve_account_id<'a>(
        &'a self,
        user_profile_id: &'a str,
        rox_user_id: Option<Uuid>,
    ) -> BoxFuture<'a, Result<Option<Uuid>, InboundEmailError>> {
        let result = self
            .state
            .lock()
            .map(|guard| {
                guard
                    .account_by_profile
                    .get(user_profile_id)
                    .copied()
                    .or_else(|| {
                        rox_user_id.and_then(|id| guard.account_by_rox_user.get(&id).copied())
                    })
            })
            .map_err(|_| InboundEmailError::StorageUnavailable);
        Box::pin(async move { result })
    }
}

impl InboundMessageStore for InMemoryInboundStore {
    fn deliver_idempotent<'a>(
        &'a self,
        draft: InboundMessageDraft,
    ) -> BoxFuture<'a, Result<DeliveryRecord, InboundEmailError>> {
        let result = (|| {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| InboundEmailError::StorageUnavailable)?;
            let state = &mut *guard;
            let dedup_key = (draft.recipient_account_id, draft.message_id.clone());
            if let Some(existing) = state.dedup_index.get(&dedup_key) {
                return Ok(DeliveryRecord {
                    message: existing.clone(),
                    deduplicated: true,
                });
            }

            // Thread strictly within `recipient_account_id`'s mailbox only.
            let mut thread_id = draft.in_reply_to.as_ref().and_then(|parent_id| {
                state
                    .thread_index
                    .get(&(draft.recipient_account_id, parent_id.clone()))
                    .copied()
            });
            if thread_id.is_none() {
                for reference_id in draft.references.iter().rev() {
                    if let Some(&found) = state
                        .thread_index
                        .get(&(draft.recipient_account_id, reference_id.clone()))
                    {
                        thread_id = Some(found);
                        break;
                    }
                }
            }
            let thread_id = thread_id.unwrap_or_else(Uuid::now_v7);

            let stored = StoredInboundMessage {
                id: Uuid::now_v7(),
                recipient_account_id: draft.recipient_account_id,
                recipient_address: draft.recipient_address,
                envelope_from: draft.envelope_from,
                message_id: draft.message_id.clone(),
                in_reply_to: draft.in_reply_to,
                references: draft.references,
                thread_id,
                subject: draft.subject,
                text_body: draft.text_body,
                html_body: draft.html_body,
                attachments: draft.attachments,
                received_at_unix: draft.received_at_unix,
            };

            state
                .thread_index
                .insert((draft.recipient_account_id, draft.message_id), thread_id);
            state.dedup_index.insert(dedup_key, stored.clone());
            state
                .messages_by_account
                .entry(draft.recipient_account_id)
                .or_default()
                .push(stored.clone());

            Ok(DeliveryRecord {
                message: stored,
                deduplicated: false,
            })
        })();
        Box::pin(async move { result })
    }
}

/// Pure domain processor for authenticated `@rox.one` inbound email delivery
/// and outbound sender authorization.
pub struct InboundEmailProcessor {
    directory: Arc<dyn InboundMailboxLookup>,
    store: Arc<dyn InboundMessageStore>,
    hmac_secret: Option<Zeroizing<String>>,
    internal_api_key: Option<Zeroizing<String>>,
    replay_window_secs: i64,
}

impl InboundEmailProcessor {
    /// Creates a new processor with explicit directory, message store, and
    /// optional HMAC secret / internal API key credentials.
    pub fn new(
        directory: Arc<dyn InboundMailboxLookup>,
        store: Arc<dyn InboundMessageStore>,
        hmac_secret: Option<String>,
        internal_api_key: Option<String>,
    ) -> Self {
        let hmac_secret = hmac_secret
            .filter(|secret| !secret.trim().is_empty())
            .map(Zeroizing::new);
        let internal_api_key = internal_api_key
            .filter(|key| !key.trim().is_empty())
            .map(Zeroizing::new);
        Self {
            directory,
            store,
            hmac_secret,
            internal_api_key,
            replay_window_secs: DEFAULT_REPLAY_WINDOW_SECS,
        }
    }

    /// Overrides the anti-replay window in seconds (clamped to >= 1).
    pub fn with_replay_window_secs(mut self, secs: i64) -> Self {
        self.replay_window_secs = secs.max(1);
        self
    }

    /// Verifies trusted sender authentication on HTTP headers + raw request body.
    ///
    /// If either HMAC header is present, HMAC-SHA256 verification is mandatory
    /// and never falls back to the internal API key.
    pub fn authenticate_request(
        &self,
        headers: &HeaderMap,
        raw_body: &[u8],
        now_unix_secs: i64,
    ) -> Result<InboundAuthMethod, InboundEmailError> {
        let signature_header = headers
            .get(ROX_INBOUND_SIGNATURE_HEADER)
            .and_then(|value| value.to_str().ok());
        let timestamp_header = headers
            .get(ROX_INBOUND_TIMESTAMP_HEADER)
            .and_then(|value| value.to_str().ok());

        if signature_header.is_some() || timestamp_header.is_some() {
            let secret = self
                .hmac_secret
                .as_deref()
                .ok_or(InboundEmailError::Unauthorized)?;
            let timestamp_raw = timestamp_header.ok_or(InboundEmailError::InvalidSignature)?;
            let signature_raw = signature_header.ok_or(InboundEmailError::InvalidSignature)?;
            let timestamp_unix = verify_inbound_hmac(
                secret,
                timestamp_raw,
                signature_raw,
                raw_body,
                now_unix_secs,
                self.replay_window_secs,
            )?;
            return Ok(InboundAuthMethod::HmacSha256 { timestamp_unix });
        }

        if let Some(expected_key) = self.internal_api_key.as_deref()
            && let Some(provided_key) = headers
                .get(INTERNAL_API_KEY_HEADER)
                .and_then(|value| value.to_str().ok())
            && constant_time_eq(provided_key.as_bytes(), expected_key.as_bytes())
        {
            return Ok(InboundAuthMethod::InternalApiKey);
        }

        Err(InboundEmailError::Unauthorized)
    }

    /// Authenticates, parses, validates, deduplicates, threads, and stores an
    /// inbound HTTP request.
    pub async fn handle_http_request(
        &self,
        headers: &HeaderMap,
        raw_body: &[u8],
    ) -> Result<InboundEmailResponse, InboundEmailError> {
        self.handle_http_request_at(headers, raw_body, Utc::now().timestamp())
            .await
    }

    /// Deterministic clock variant of [`Self::handle_http_request`] for tests.
    pub async fn handle_http_request_at(
        &self,
        headers: &HeaderMap,
        raw_body: &[u8],
        now_unix_secs: i64,
    ) -> Result<InboundEmailResponse, InboundEmailError> {
        self.authenticate_request(headers, raw_body, now_unix_secs)?;
        let payload: InboundEmailPayload = serde_json::from_slice(raw_body)
            .map_err(|_| InboundEmailError::InvalidPayload("malformed JSON body".to_owned()))?;
        self.process_inbound(payload, now_unix_secs).await
    }

    /// Processes an already-authenticated inbound email payload:
    /// - Strictly resolves `envelope_to` (forbidding catch-all/unknown/blocked).
    /// - Validates `envelope_from` and `Message-ID` against header injection.
    /// - Safely parses MIME / HTML / text / attachments.
    /// - Deduplicates by `(recipient_account_id, message_id)` and threads by
    ///   `In-Reply-To` / `References` strictly within the recipient's mailbox.
    pub async fn process_inbound(
        &self,
        payload: InboundEmailPayload,
        now_unix_secs: i64,
    ) -> Result<InboundEmailResponse, InboundEmailError> {
        let recipient_handle = parse_rox_recipient_handle(&payload.envelope_to)?;
        let expected_address = recipient_handle.email_address();

        let mailbox = self
            .directory
            .lookup_by_handle(recipient_handle.as_str())
            .await?
            .ok_or(InboundEmailError::UnknownRecipient)?;

        if mailbox.blocked {
            return Err(InboundEmailError::RecipientBlocked);
        }
        if !mailbox.inbound_ready {
            return Err(InboundEmailError::RecipientNotReady);
        }
        if !mailbox.address.eq_ignore_ascii_case(&expected_address)
            || mailbox.handle != recipient_handle.as_str()
        {
            return Err(InboundEmailError::CatchAllForbidden);
        }

        let envelope_from = validate_envelope_from(&payload.envelope_from)?;
        let parsed_mime = match payload.raw_mime.as_deref() {
            Some(raw) => Some(parse_safe_mime(raw)?),
            None => None,
        };

        let raw_message_id = if !payload.message_id.trim().is_empty() {
            payload.message_id.as_str()
        } else if let Some(mime_id) = parsed_mime
            .as_ref()
            .and_then(|mime| mime.message_id.as_deref())
        {
            mime_id
        } else {
            return Err(InboundEmailError::InvalidPayload(
                "message_id is required".to_owned(),
            ));
        };
        let message_id = normalize_message_id(raw_message_id).ok_or_else(|| {
            InboundEmailError::InvalidPayload("invalid Message-ID header".to_owned())
        })?;

        let raw_in_reply_to = payload.in_reply_to.as_deref().or_else(|| {
            parsed_mime
                .as_ref()
                .and_then(|mime| mime.in_reply_to.as_deref())
        });
        let mut raw_references = payload.references;
        if let Some(mime) = &parsed_mime {
            raw_references.extend(mime.references.iter().cloned());
        }
        let (in_reply_to, references) = extract_thread_links(raw_in_reply_to, &raw_references);

        let subject = payload
            .subject
            .or_else(|| parsed_mime.as_ref().and_then(|mime| mime.subject.clone()))
            .unwrap_or_default();
        let subject = sanitize_header_text(&subject);

        let text_body = payload
            .text_body
            .or_else(|| parsed_mime.as_ref().and_then(|mime| mime.text_body.clone()));
        let html_body = payload
            .html_body
            .or_else(|| parsed_mime.as_ref().and_then(|mime| mime.html_body.clone()))
            .map(|html| sanitize_html(&html));

        let mut attachments: Vec<InboundAttachmentMetadata> = payload
            .attachments
            .into_iter()
            .map(sanitize_attachment_metadata)
            .collect();
        if let Some(mime) = parsed_mime {
            attachments.extend(
                mime.attachments
                    .into_iter()
                    .map(sanitize_attachment_metadata),
            );
        }

        let received_at_unix = payload.received_at_unix.unwrap_or(now_unix_secs);
        let delivery = self
            .store
            .deliver_idempotent(InboundMessageDraft {
                recipient_account_id: mailbox.account_id,
                recipient_address: mailbox.address.clone(),
                envelope_from,
                message_id: message_id.clone(),
                in_reply_to,
                references,
                subject,
                text_body,
                html_body,
                raw_mime: payload.raw_mime,
                from_header: payload.from_header,
                to_headers: payload.to_headers,
                attachments,
                received_at_unix,
            })
            .await?;

        Ok(InboundEmailResponse {
            accepted: true,
            deduplicated: delivery.deduplicated,
            recipient_account_id: mailbox.account_id,
            recipient_address: mailbox.address,
            message_id,
            thread_id: delivery.message.thread_id,
            stored_message_id: delivery.message.id,
        })
    }

    /// Verifies that `sender_account_id` owns and is allowed to send outbound
    /// mail from `from_address`. Prevents spoofing another user's `@rox.one` address.
    pub async fn verify_outbound_sender(
        &self,
        sender_account_id: Uuid,
        from_address: &str,
    ) -> Result<InboundMailboxRecord, InboundEmailError> {
        verify_outbound_sender(self.directory.as_ref(), sender_account_id, from_address).await
    }

    /// Fail-closed outbound check for authenticated HTTP/worker callers.
    ///
    /// Non-`@rox.one` addresses return `Ok(None)`. Any `@rox.one` address must
    /// resolve to an active, unblocked, outbound-ready mailbox owned by the caller.
    pub async fn verify_outbound_sender_if_rox(
        &self,
        user_profile_id: &str,
        rox_user_id: Option<Uuid>,
        from_address: &str,
    ) -> Result<Option<InboundMailboxRecord>, InboundEmailError> {
        verify_outbound_sender_if_rox(
            self.directory.as_ref(),
            user_profile_id,
            rox_user_id,
            from_address,
        )
        .await
    }
}

/// Returns true when `address` (or any comma/semicolon-separated address part)
/// targets the first-party `@rox.one` domain (case-insensitive).
pub fn is_rox_email_address(address: &str) -> bool {
    address.split([',', ';']).any(|part| {
        let trimmed = part.trim();
        let candidate = trimmed
            .rsplit_once('<')
            .and_then(|(_, rest)| rest.strip_suffix('>'))
            .unwrap_or(trimmed)
            .trim();
        candidate
            .rsplit_once('@')
            .is_some_and(|(_, domain)| domain.trim().eq_ignore_ascii_case(ROX_MAIL_DOMAIN))
    })
}

/// Verifies an outbound `from_address` when it targets `@rox.one`, failing closed
/// unless the authenticated caller resolves to an active, unblocked, outbound-ready
/// mailbox owning that exact handle. Non-`@rox.one` addresses return `Ok(None)`.
pub async fn verify_outbound_sender_if_rox(
    directory: &dyn InboundMailboxLookup,
    user_profile_id: &str,
    rox_user_id: Option<Uuid>,
    from_address: &str,
) -> Result<Option<InboundMailboxRecord>, InboundEmailError> {
    if !is_rox_email_address(from_address) {
        return Ok(None);
    }
    let sender_account_id = directory
        .resolve_account_id(user_profile_id, rox_user_id)
        .await?
        .ok_or(InboundEmailError::UnauthorizedSender)?;
    verify_outbound_sender(directory, sender_account_id, from_address)
        .await
        .map(Some)
}

/// Standalone sender-ownership check verifying that `sender_account_id` owns
/// `from_address` and has an unblocked, outbound-ready `@rox.one` mailbox.
pub async fn verify_outbound_sender(
    directory: &dyn InboundMailboxLookup,
    sender_account_id: Uuid,
    from_address: &str,
) -> Result<InboundMailboxRecord, InboundEmailError> {
    let handle = parse_rox_mailbox_handle_strict(from_address)
        .map_err(|_| InboundEmailError::UnauthorizedSender)?;

    let handle_owner = directory
        .lookup_by_handle(handle.as_str())
        .await?
        .ok_or(InboundEmailError::UnauthorizedSender)?;

    if handle_owner.account_id != sender_account_id {
        return Err(InboundEmailError::SenderSpoofingDenied);
    }
    if handle_owner.blocked || !handle_owner.outbound_ready {
        return Err(InboundEmailError::SenderNotReady);
    }

    let account_mailbox = directory
        .lookup_by_account(sender_account_id)
        .await?
        .ok_or(InboundEmailError::UnauthorizedSender)?;

    if account_mailbox.blocked
        || !account_mailbox.outbound_ready
        || account_mailbox.handle != handle.as_str()
        || !account_mailbox
            .address
            .eq_ignore_ascii_case(&handle.email_address())
    {
        return Err(InboundEmailError::SenderSpoofingDenied);
    }

    Ok(account_mailbox)
}

/// Axum HTTP handler mounted at `POST /email/inbound`.
#[tracing::instrument(skip_all)]
pub(crate) async fn handler(
    State(ctx): State<ApiContext>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<InboundEmailResponse>, InboundEmailError> {
    let response = ctx.rox_inbound.handle_http_request(&headers, &body).await?;
    Ok(Json(response))
}

/// Computes the lowercase hex RFC 2104 HMAC-SHA256 signature over
/// `"{timestamp_unix_secs}.{raw_body}"`.
pub fn compute_inbound_signature(
    secret: &str,
    timestamp_unix_secs: i64,
    raw_body: &[u8],
) -> String {
    let prefix = format!("{timestamp_unix_secs}.");
    let mut message = Vec::with_capacity(prefix.len() + raw_body.len());
    message.extend_from_slice(prefix.as_bytes());
    message.extend_from_slice(raw_body);
    hex_encode(&hmac_sha256(secret.as_bytes(), &message))
}

/// Verifies `x-rox-inbound-signature` and `x-rox-inbound-timestamp` with an
/// anti-replay window (default 5 minutes).
pub fn verify_inbound_hmac(
    secret: &str,
    timestamp_header: &str,
    signature_header: &str,
    raw_body: &[u8],
    now_unix_secs: i64,
    replay_window_secs: i64,
) -> Result<i64, InboundEmailError> {
    if secret.trim().is_empty() {
        return Err(InboundEmailError::Unauthorized);
    }
    let timestamp = timestamp_header
        .trim()
        .parse::<i64>()
        .map_err(|_| InboundEmailError::InvalidSignature)?;

    let skew = now_unix_secs
        .checked_sub(timestamp)
        .and_then(|delta| delta.checked_abs())
        .ok_or(InboundEmailError::ReplayDetected)?;
    if skew > replay_window_secs {
        return Err(InboundEmailError::ReplayDetected);
    }

    let sig_trimmed = signature_header.trim();
    let hex_part = sig_trimmed
        .strip_prefix("sha256=")
        .or_else(|| sig_trimmed.strip_prefix("SHA256="))
        .unwrap_or(sig_trimmed);
    let provided_mac = decode_hex_32(hex_part).ok_or(InboundEmailError::InvalidSignature)?;

    let prefix = format!("{timestamp}.");
    let mut message = Vec::with_capacity(prefix.len() + raw_body.len());
    message.extend_from_slice(prefix.as_bytes());
    message.extend_from_slice(raw_body);
    let expected_mac = hmac_sha256(secret.as_bytes(), &message);

    if !constant_time_eq(&provided_mac, &expected_mac) {
        return Err(InboundEmailError::InvalidSignature);
    }

    Ok(timestamp)
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;

    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    let outer_digest = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer_digest);
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for i in 0..32 {
        let hi = decode_hex_nibble(bytes[i * 2])?;
        let lo = decode_hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn strip_single_angle_brackets(raw: &str) -> Option<&str> {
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

fn parse_rox_mailbox_handle_strict(address: &str) -> Result<MailboxHandle, InboundEmailError> {
    parse_rox_recipient_handle(address)
}

fn validate_envelope_from(envelope_from: &str) -> Result<String, InboundEmailError> {
    let inner = strip_single_angle_brackets(envelope_from).ok_or_else(|| {
        InboundEmailError::InvalidPayload("invalid envelope_from address".to_owned())
    })?;
    let (local, domain) = inner.split_once('@').ok_or_else(|| {
        InboundEmailError::InvalidPayload("envelope_from must contain @".to_owned())
    })?;
    if local.is_empty() || domain.is_empty() || domain.contains('@') || !domain.contains('.') {
        return Err(InboundEmailError::InvalidPayload(
            "invalid envelope_from address".to_owned(),
        ));
    }
    Ok(inner.to_ascii_lowercase())
}

fn normalize_message_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_MESSAGE_ID_LEN
        || trimmed.bytes().any(|b| b.is_ascii_control())
    {
        return None;
    }
    let inner = trimmed
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(trimmed)
        .trim();
    if inner.is_empty() || inner.contains('<') || inner.contains('>') || inner.contains(' ') {
        return None;
    }
    Some(format!("<{inner}>"))
}

fn extract_thread_links(
    in_reply_to: Option<&str>,
    references: &[String],
) -> (Option<String>, Vec<String>) {
    let normalized_reply =
        in_reply_to.and_then(|raw| raw.split_whitespace().find_map(normalize_message_id));

    let mut normalized_refs = Vec::new();
    for entry in references {
        for token in entry.split_whitespace() {
            if let Some(id) = normalize_message_id(token)
                && !normalized_refs.contains(&id)
            {
                normalized_refs.push(id);
            }
        }
    }
    if let Some(reply) = &normalized_reply
        && !normalized_refs.contains(reply)
    {
        normalized_refs.push(reply.clone());
    }

    (normalized_reply, normalized_refs)
}

fn sanitize_header_text(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .replace("..", "");
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(MAX_FILENAME_LEN)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "attachment".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn sanitize_attachment_metadata(
    attachment: InboundAttachmentMetadata,
) -> InboundAttachmentMetadata {
    InboundAttachmentMetadata {
        filename: sanitize_filename(&attachment.filename),
        content_type: sanitize_header_text(&attachment.content_type),
        size_bytes: attachment.size_bytes,
        content_id: attachment.content_id.map(|cid| sanitize_header_text(&cid)),
        is_inline: attachment.is_inline,
    }
}

#[derive(Default)]
struct ParsedMime {
    message_id: Option<String>,
    in_reply_to: Option<String>,
    references: Vec<String>,
    subject: Option<String>,
    text_body: Option<String>,
    html_body: Option<String>,
    attachments: Vec<InboundAttachmentMetadata>,
}

fn parse_safe_mime(raw_mime: &str) -> Result<ParsedMime, InboundEmailError> {
    if raw_mime.len() > MAX_RAW_MIME_BYTES {
        return Err(InboundEmailError::InvalidPayload(
            "MIME payload exceeds maximum size".to_owned(),
        ));
    }
    let normalized = raw_mime.replace("\r\n", "\n");
    let mut parsed = ParsedMime::default();
    let mut part_count = 0usize;
    parse_mime_entity(&normalized, 0, &mut part_count, &mut parsed, true)?;
    Ok(parsed)
}

fn parse_mime_entity(
    entity: &str,
    depth: usize,
    part_count: &mut usize,
    out: &mut ParsedMime,
    is_root: bool,
) -> Result<(), InboundEmailError> {
    if depth > MAX_MIME_DEPTH {
        return Err(InboundEmailError::InvalidPayload(
            "MIME nesting exceeds safe depth".to_owned(),
        ));
    }
    *part_count += 1;
    if *part_count > MAX_MIME_PARTS {
        return Err(InboundEmailError::InvalidPayload(
            "MIME part count exceeds safe limit".to_owned(),
        ));
    }

    let (header_block, body) = match entity.split_once("\n\n") {
        Some((h, b)) => (h, b),
        None => ("", entity),
    };
    let headers = parse_headers(header_block);

    if is_root {
        if let Some(mid) = headers.get("message-id") {
            out.message_id = Some(mid.clone());
        }
        if let Some(reply_to) = headers.get("in-reply-to") {
            out.in_reply_to = Some(reply_to.clone());
        }
        if let Some(refs) = headers.get("references") {
            out.references.push(refs.clone());
        }
        if let Some(subject) = headers.get("subject") {
            out.subject = Some(subject.clone());
        }
    }

    let content_type_header = headers
        .get("content-type")
        .map(String::as_str)
        .unwrap_or("text/plain");
    let media_type = content_type_header
        .split(';')
        .next()
        .unwrap_or("text/plain")
        .trim()
        .to_ascii_lowercase();

    if media_type.starts_with("multipart/") {
        if let Some(boundary) = extract_header_param(content_type_header, "boundary") {
            let delimiter = format!("--{boundary}");
            for raw_part in body.split(&delimiter).skip(1) {
                if raw_part.starts_with("--") {
                    break;
                }
                let trimmed_part = raw_part.strip_prefix('\n').unwrap_or(raw_part);
                let trimmed_part = trimmed_part.trim_end_matches('\n');
                if !trimmed_part.is_empty() {
                    parse_mime_entity(trimmed_part, depth + 1, part_count, out, false)?;
                }
            }
        }
        return Ok(());
    }

    let disposition_header = headers
        .get("content-disposition")
        .map(String::as_str)
        .unwrap_or("");
    let disposition_kind = disposition_header
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let filename = extract_header_param(disposition_header, "filename")
        .or_else(|| extract_header_param(content_type_header, "name"));

    let is_attachment = disposition_kind == "attachment"
        || (disposition_kind == "inline" && filename.is_some())
        || (!matches!(media_type.as_str(), "text/plain" | "text/html") && filename.is_some());

    if is_attachment {
        out.attachments.push(InboundAttachmentMetadata {
            filename: sanitize_filename(filename.as_deref().unwrap_or("attachment")),
            content_type: media_type,
            size_bytes: body.len() as u64,
            content_id: headers
                .get("content-id")
                .map(|cid| cid.trim().trim_matches(['<', '>']).to_owned()),
            is_inline: disposition_kind == "inline",
        });
        return Ok(());
    }

    match media_type.as_str() {
        "text/plain" => {
            if out.text_body.is_none() {
                out.text_body = Some(body.to_owned());
            }
        }
        "text/html" => {
            if out.html_body.is_none() {
                out.html_body = Some(body.to_owned());
            }
        }
        _ => {}
    }

    Ok(())
}

fn parse_headers(header_block: &str) -> HashMap<String, String> {
    let mut headers: HashMap<String, String> = HashMap::new();
    let mut current_key: Option<String> = None;

    for line in header_block.lines() {
        if (line.starts_with(' ') || line.starts_with('\t'))
            && let Some(key) = &current_key
        {
            if let Some(existing) = headers.get_mut(key) {
                existing.push(' ');
                existing.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            let key = name.trim().to_ascii_lowercase();
            let val = value.trim().to_owned();
            headers.insert(key.clone(), val);
            current_key = Some(key);
        } else {
            current_key = None;
        }
    }
    headers
}

fn extract_header_param(header_value: &str, param_name: &str) -> Option<String> {
    for segment in header_value.split(';').skip(1) {
        if let Some((k, v)) = segment.split_once('=')
            && k.trim().eq_ignore_ascii_case(param_name)
        {
            let value = v.trim().trim_matches('"').trim();
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

/// Strips active/dangerous HTML elements (`script`, `iframe`, `object`, `applet`,
/// `style`, `form`, `embed`, `meta`, `base`, `link`), inline `on*=` event handlers,
/// and `javascript:` / `vbscript:` / `data:` URIs (including entity-encoded variants).
pub fn sanitize_html(raw_html: &str) -> String {
    let lower = raw_html.to_ascii_lowercase();
    let mut out = String::with_capacity(raw_html.len());
    let mut cursor = 0usize;

    while cursor < raw_html.len() {
        let Some(rel_lt) = lower[cursor..].find('<') else {
            out.push_str(&raw_html[cursor..]);
            break;
        };
        let tag_start = cursor + rel_lt;
        out.push_str(&raw_html[cursor..tag_start]);

        // Check paired dangerous elements first (`<script>...</script>`, etc.).
        if let Some(next_cursor) = skip_paired_dangerous_tag(&lower, tag_start) {
            cursor = next_cursor;
            continue;
        }

        let Some(rel_gt) = lower[tag_start..].find('>') else {
            // Unclosed tag: drop the trailing fragment safely.
            break;
        };
        let tag_end = tag_start + rel_gt + 1;
        let tag_lower = &lower[tag_start..tag_end];

        if is_void_dangerous_tag(tag_lower) {
            cursor = tag_end;
            continue;
        }

        out.push_str(&sanitize_tag_attributes(&raw_html[tag_start..tag_end]));
        cursor = tag_end;
    }

    out
}

fn skip_paired_dangerous_tag(lower: &str, tag_start: usize) -> Option<usize> {
    const PAIRED_TAGS: &[&str] = &["script", "iframe", "object", "applet", "style", "form"];
    let rest = &lower[tag_start..];
    for &tag in PAIRED_TAGS {
        let open_prefix = format!("<{tag}");
        if let Some(after) = rest.strip_prefix(&open_prefix) {
            let boundary_ok = after
                .as_bytes()
                .first()
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/');
            if boundary_ok {
                let close_tag = format!("</{tag}");
                if let Some(close_rel) = rest.find(&close_tag) {
                    let after_close = tag_start + close_rel + close_tag.len();
                    if let Some(gt_rel) = lower[after_close..].find('>') {
                        return Some(after_close + gt_rel + 1);
                    }
                }
                // Unclosed dangerous element: strip through end of document.
                return Some(lower.len());
            }
        }
    }
    None
}

fn is_void_dangerous_tag(tag_lower: &str) -> bool {
    const VOID_TAGS: &[&str] = &["embed", "meta", "base", "link"];
    for &tag in VOID_TAGS {
        let prefix = format!("<{tag}");
        if let Some(after) = tag_lower.strip_prefix(&prefix)
            && after
                .as_bytes()
                .first()
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
        {
            return true;
        }
    }
    false
}

fn sanitize_tag_attributes(tag: &str) -> String {
    // Closing tags (`</p>`) and comments (`<!-- ... -->`) need no attribute rewriting.
    if tag.starts_with("</") || tag.starts_with("<!") {
        return tag.to_owned();
    }
    let Some(inner) = tag.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return tag.to_owned();
    };
    let self_closing = inner.trim_end().ends_with('/');
    let inner_body = if self_closing {
        inner.trim_end().trim_end_matches('/').trim_end()
    } else {
        inner.trim()
    };

    let bytes = inner_body.as_bytes();
    let mut name_end = 0;
    while name_end < bytes.len() && !bytes[name_end].is_ascii_whitespace() {
        name_end += 1;
    }
    let tag_name = &inner_body[..name_end];
    let mut idx = name_end;
    let mut safe_attrs = Vec::new();

    while idx < bytes.len() {
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() {
            break;
        }
        let attr_start = idx;
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() && bytes[idx] != b'=' {
            idx += 1;
        }
        let attr_name = &inner_body[attr_start..idx];
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }

        let (has_value, attr_value_raw, attr_value_unquoted) =
            if idx < bytes.len() && bytes[idx] == b'=' {
                idx += 1;
                while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                if idx < bytes.len() && (bytes[idx] == b'"' || bytes[idx] == b'\'') {
                    let quote = bytes[idx];
                    let val_start = idx;
                    idx += 1;
                    let content_start = idx;
                    while idx < bytes.len() && bytes[idx] != quote {
                        idx += 1;
                    }
                    let content_end = idx;
                    if idx < bytes.len() {
                        idx += 1;
                    }
                    (
                        true,
                        &inner_body[val_start..idx],
                        &inner_body[content_start..content_end],
                    )
                } else {
                    let val_start = idx;
                    while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
                        idx += 1;
                    }
                    let val = &inner_body[val_start..idx];
                    (true, val, val)
                }
            } else {
                (false, "", "")
            };

        let attr_lower = attr_name.to_ascii_lowercase();
        if attr_lower.starts_with("on") && attr_lower.len() > 2 {
            continue;
        }
        if has_value {
            let decoded_val = decode_html_entities_for_uri_check(attr_value_unquoted);
            let normalized_val: String = decoded_val
                .chars()
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .collect::<String>()
                .to_ascii_lowercase();
            if normalized_val.starts_with("javascript:")
                || normalized_val.starts_with("vbscript:")
                || normalized_val.starts_with("data:")
            {
                continue;
            }
            safe_attrs.push(format!("{attr_name}={attr_value_raw}"));
        } else if !attr_name.is_empty() {
            safe_attrs.push(attr_name.to_owned());
        }
    }

    let mut rebuilt = String::with_capacity(tag.len());
    rebuilt.push('<');
    rebuilt.push_str(tag_name);
    for attr in safe_attrs {
        rebuilt.push(' ');
        rebuilt.push_str(&attr);
    }
    if self_closing {
        rebuilt.push_str(" /");
    }
    rebuilt.push('>');
    rebuilt
}

fn decode_numeric_html_entities(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' && i + 2 < bytes.len() && bytes[i + 1] == b'#' {
            let (is_hex, digits_start) = if matches!(bytes[i + 2], b'x' | b'X') {
                (true, i + 3)
            } else {
                (false, i + 2)
            };
            let mut j = digits_start;
            while j < bytes.len()
                && if is_hex {
                    bytes[j].is_ascii_hexdigit()
                } else {
                    bytes[j].is_ascii_digit()
                }
            {
                j += 1;
            }
            if j > digits_start {
                let digits = &input[digits_start..j];
                let trimmed_digits = digits.trim_start_matches('0');
                let parsed = if trimmed_digits.is_empty() {
                    Some(0u32)
                } else if trimmed_digits.len() <= 8 {
                    u32::from_str_radix(trimmed_digits, if is_hex { 16 } else { 10 }).ok()
                } else {
                    None
                };
                if let Some(code_point) = parsed
                    && let Some(ch) = char::from_u32(code_point)
                {
                    out.push(ch);
                    i = if j < bytes.len() && bytes[j] == b';' {
                        j + 1
                    } else {
                        j
                    };
                    continue;
                }
            }
        }

        let ch = input[i..].chars().next().expect("non-empty UTF-8 slice");
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn decode_html_entities_for_uri_check(raw: &str) -> String {
    let decoded_named = html_escape::decode_html_entities(raw);
    decode_numeric_html_entities(&decoded_named)
}
