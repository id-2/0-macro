//! Background work of connected bots: reading events, sending, downloading.
//! Each method is one round; the service that runs them owns the loops.

use crate::{
    bot::{
        BotConnection, BotError, BotMessenger, BotResult, Messengers, OutgoingFile, PollRequest,
        UNKNOWN_MIME,
    },
    ports::{
        BotWork, ClaimedDownload, ClaimedPoll, ClaimedSend, OutgoingContent, PollEnd, SendOutcome,
        TokenCipher, WorkAccount,
    },
};
use external_chat_core::{
    models::{ExternalChatError, MEDIA_LIMIT_BYTES, MediaKind},
    ports::ExternalChatResult,
    shape::measure,
};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::Instant,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// How long one replica may read an account without giving the lease back;
/// after a crash another one takes over then.
const LEASE: Duration = Duration::from_secs(120);
/// A round reads for this long on one decryption of the token.
const ROUND: Duration = Duration::from_secs(50);
/// Longest wait for an event in one request.
const LONG_POLL: Duration = Duration::from_secs(25);
/// Rest between empty reads of a messenger that answers at once.
const IDLE: Duration = Duration::from_secs(3);
/// How often a quiet account is recorded as read.
const RECORD_QUIET: Duration = Duration::from_secs(20);
/// Files being sent at once per replica: each is held in memory, encoded
/// again by some adapters.
const FILES: usize = 4;
/// When a file that found no turn is tried again. It gives its send back at
/// once: waiting here would hold up the texts of others.
const FILE_AGAIN: Duration = Duration::from_secs(3);

/// The workers' use cases.
#[derive(Clone)]
pub struct BotWorker {
    messengers: Messengers,
    names: Vec<String>,
    work: Arc<dyn BotWork>,
    cipher: Arc<dyn TokenCipher>,
    files: Arc<Semaphore>,
    /// Accounts sending a file: one each, so that a slow server leaves turns.
    uploading: Arc<Mutex<HashSet<Uuid>>>,
}

/// An account's turn to send a file; dropping it ends the turn.
struct FileTurn {
    account: Uuid,
    uploading: Arc<Mutex<HashSet<Uuid>>>,
    _permit: OwnedSemaphorePermit,
}

impl Drop for FileTurn {
    fn drop(&mut self) {
        if let Ok(mut uploading) = self.uploading.lock() {
            uploading.remove(&self.account);
        }
    }
}

impl BotWorker {
    /// Wire adapters at the composition root.
    pub fn new(
        messengers: Messengers,
        work: Arc<dyn BotWork>,
        cipher: Arc<dyn TokenCipher>,
    ) -> Self {
        Self {
            names: messengers.names(),
            messengers,
            work,
            cipher,
            files: Arc::new(Semaphore::new(FILES)),
            uploading: Arc::default(),
        }
    }

    fn file_turn(&self, account: Uuid) -> Option<FileTurn> {
        let permit = Arc::clone(&self.files).try_acquire_owned().ok()?;
        let free = self.uploading.lock().ok()?.insert(account);
        free.then(|| FileTurn {
            account,
            uploading: Arc::clone(&self.uploading),
            _permit: permit,
        })
    }

    async fn open(
        &self,
        account: &WorkAccount,
    ) -> ExternalChatResult<(&dyn BotMessenger, BotConnection)> {
        let messenger = self
            .messengers
            .get(account.provider)
            .ok_or(ExternalChatError::Unavailable)?;
        let secret = self
            .cipher
            .open(account.id, account.provider, &account.token)
            .await?;
        Ok((
            messenger,
            BotConnection {
                account_id: account.id,
                provider: account.provider,
                base_url: account.base_url.clone(),
                bot_id: account.bot_id.clone(),
                secret,
            },
        ))
    }

    /// Lease up to `limit` accounts whose events are due.
    pub async fn claim_polls(&self, limit: i64) -> ExternalChatResult<Vec<ClaimedPoll>> {
        self.work.claim_polls(&self.names, limit, LEASE).await
    }

    /// Read a leased account's events for up to a minute, storing each batch
    /// before the next read confirms it, then give the lease back. `stop` ends
    /// the round early, between batches.
    #[tracing::instrument(
        name = "messenger_bot.poll",
        skip_all,
        err,
        fields(
            account_id = %poll.account.id,
            provider = poll.account.provider.as_ref(),
            reads,
            events,
            outcome
        )
    )]
    pub async fn poll(
        &self,
        mut poll: ClaimedPoll,
        stop: &CancellationToken,
    ) -> ExternalChatResult<()> {
        let end = match self.read(&mut poll, stop).await {
            Ok(end) => end,
            // Another replica or a disconnect took the account.
            Err(error) if matches!(error.current_context(), ExternalChatError::Fenced) => {
                tracing::Span::current().record("outcome", "fenced");
                return Ok(());
            }
            Err(error) => {
                // Give the account back before reporting, so it is read again.
                let retry = PollEnd::Retry {
                    code: "internal_error",
                    at_least: Duration::ZERO,
                };
                self.work.end_poll(&poll, retry).await?;
                return Err(error);
            }
        };
        tracing::Span::current().record(
            "outcome",
            match end {
                PollEnd::Continue => "ok",
                PollEnd::Retry { code, .. } => code,
                PollEnd::SignedOut => "signed_out",
            },
        );
        self.work.end_poll(&poll, end).await
    }

    async fn read(
        &self,
        poll: &mut ClaimedPoll,
        stop: &CancellationToken,
    ) -> ExternalChatResult<PollEnd> {
        let (messenger, bot) = self.open(&poll.account).await?;
        let deadline = Instant::now() + ROUND;
        let (mut reads, mut events) = (0u32, 0usize);
        let mut recorded: Option<Instant> = None;
        let end = loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left < Duration::from_secs(1) {
                break PollEnd::Continue;
            }
            let started = Instant::now();
            let request = PollRequest {
                cursor: poll.cursor.as_deref(),
                added: &poll.added,
                wait: left.min(LONG_POLL),
            };
            let read = tokio::select! {
                () = stop.cancelled() => break PollEnd::Continue,
                read = messenger.poll(&bot, request) => read,
            };
            let batch = match read {
                Ok(batch) => batch,
                Err(error) => {
                    break match error.current_context() {
                        BotError::Unauthorized => PollEnd::SignedOut,
                        failure => PollEnd::Retry {
                            code: failure.code(),
                            at_least: match failure {
                                BotError::RateLimited { retry_after } => *retry_after,
                                _ => Duration::ZERO,
                            },
                        },
                    };
                }
            };
            reads += 1;
            events += batch.events.len();
            let moved = batch.next_cursor.is_some() && batch.next_cursor != poll.cursor;
            let news = moved || !batch.events.is_empty();
            if news || recorded.is_none_or(|at| at.elapsed() >= RECORD_QUIET) {
                self.work.store_batch(poll, &batch).await?;
                recorded = Some(Instant::now());
            }
            if moved {
                poll.cursor = batch.next_cursor;
            }
            // Without a new cursor the events may be ones read before.
            if !moved && started.elapsed() < IDLE {
                tokio::select! {
                    () = stop.cancelled() => {}
                    () = tokio::time::sleep(IDLE.saturating_sub(started.elapsed())) => {}
                }
            }
        };
        let span = tracing::Span::current();
        span.record("reads", reads);
        span.record("events", events);
        Ok(end)
    }

    /// Claim up to `limit` sends that wait, at most one of each chat.
    pub async fn claim_sends(&self, limit: i64) -> ExternalChatResult<Vec<ClaimedSend>> {
        self.work.claim_sends(&self.names, limit).await
    }

    /// Dispatch a claimed send and record what became of it. When recording
    /// fails the send becomes unknown once its claim ends.
    #[tracing::instrument(
        name = "messenger_bot.send",
        skip_all,
        err,
        fields(
            send_id = %send.id,
            chat_id = %send.chat_id,
            account_id = %send.account.id,
            provider = send.account.provider.as_ref(),
            outcome
        )
    )]
    pub async fn send(&self, send: &ClaimedSend) -> ExternalChatResult<()> {
        let outcome = self.request(send).await;
        tracing::Span::current().record("outcome", outcome_name(&outcome));
        self.work.settle_send(send, &outcome).await
    }

    async fn request(&self, send: &ClaimedSend) -> SendOutcome {
        // Until the messenger is called nothing was sent.
        let (messenger, bot) = match self.open(&send.account).await {
            Ok(open) => open,
            Err(error) => return not_sent(&error),
        };
        let chat = send.remote_chat.as_str();
        let result = match &send.content {
            OutgoingContent::Text { text, reply_to } => messenger
                .send_text(&bot, chat, text, reply_to.as_deref())
                .await
                .map(Some),
            OutgoingContent::File {
                blob,
                kind,
                mime,
                filename,
                caption,
                reply_to,
            } => {
                let Some(_turn) = self.file_turn(send.account.id) else {
                    return SendOutcome::NotSent { after: FILE_AGAIN };
                };
                let bytes = match self.work.staged_bytes(*blob).await {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => {
                        return SendOutcome::Rejected {
                            code: "target_unavailable",
                        };
                    }
                    Err(error) => return not_sent(&error),
                };
                let file = OutgoingFile {
                    kind: *kind,
                    mime: mime.clone(),
                    filename: filename.clone(),
                    bytes,
                    caption: caption.clone(),
                };
                messenger
                    .send_file(&bot, chat, file, reply_to.as_deref())
                    .await
                    .map(Some)
            }
            OutgoingContent::Edit { source_id, text } => messenger
                .edit_text(&bot, chat, source_id, text)
                .await
                .map(|()| None),
            OutgoingContent::Delete { source_id } => messenger
                .delete_message(&bot, chat, source_id)
                .await
                .map(|()| None),
        };
        outcome(result)
    }

    /// Claim up to `limit` attachments that wait for their download.
    pub async fn claim_downloads(&self, limit: i64) -> ExternalChatResult<Vec<ClaimedDownload>> {
        self.work.claim_downloads(&self.names, limit).await
    }

    /// Download a claimed attachment. A claim that is not settled is retried.
    #[tracing::instrument(
        name = "messenger_bot.download",
        skip_all,
        err,
        fields(
            chat_id = %download.attachment.chat_id,
            account_id = %download.account.id,
            provider = download.account.provider.as_ref(),
            size,
            outcome
        )
    )]
    pub async fn download(&self, download: &ClaimedDownload) -> ExternalChatResult<()> {
        let span = tracing::Span::current();
        let (messenger, bot) = self.open(&download.account).await?;
        match messenger
            .download(&bot, &download.locator, MEDIA_LIMIT_BYTES)
            .await
        {
            Ok(bytes) if bytes.is_empty() || bytes.len() > MEDIA_LIMIT_BYTES => {
                span.record("outcome", "size");
                self.work.fail_download(download, true).await
            }
            Ok(bytes) => {
                span.record("size", bytes.len());
                let Some((mime, kind)) = actual_type(&download.mime, &bytes) else {
                    span.record("outcome", "unsupported");
                    return self.work.fail_download(download, true).await;
                };
                span.record("outcome", "ok");
                let shape = measure(kind, mime, &bytes);
                self.work
                    .store_download(download, mime, shape, &bytes)
                    .await
            }
            Err(error) => {
                let failure = error.current_context();
                span.record("outcome", failure.code());
                let permanent = matches!(failure, BotError::Rejected { .. } | BotError::Invalid(_));
                self.work.fail_download(download, permanent).await
            }
        }
    }
}

/// The type the bytes have, when Macro imports it. Some messengers only say
/// "an image", or nothing; a type of another category never replaces a
/// declared one.
fn actual_type<'a>(declared: &'a str, bytes: &[u8]) -> Option<(&'a str, MediaKind)> {
    let found = infer::get(bytes)
        .map(|found| match found.mime_type() {
            "audio/m4a" => "audio/mp4",
            found => found,
        })
        .and_then(|found| Some((found, MediaKind::of(found)?)));
    if declared == UNKNOWN_MIME {
        // Plain text has no signature.
        let text = || !bytes.contains(&0) && std::str::from_utf8(bytes).is_ok();
        return match infer::get(bytes) {
            None if text() => Some(("text/plain", MediaKind::of("text/plain")?)),
            _ => found,
        };
    }
    let kind = MediaKind::of(declared)?;
    Some(match found {
        Some((found, same)) if same == kind => (found, kind),
        _ => (declared, kind),
    })
}

/// Our own failure before the messenger was called.
fn not_sent(error: &rootcause::Report<ExternalChatError>) -> SendOutcome {
    tracing::warn!(
        code = error.current_context().code(),
        error = %error,
        "A messenger send waits for a retry"
    );
    SendOutcome::NotSent {
        after: Duration::from_secs(10),
    }
}

fn outcome(result: BotResult<Option<crate::bot::SentMessage>>) -> SendOutcome {
    match result {
        Ok(sent) => SendOutcome::Accepted(sent),
        Err(error) => match error.current_context() {
            BotError::RateLimited { retry_after } => SendOutcome::NotSent {
                after: *retry_after,
            },
            BotError::Unreachable => SendOutcome::NotSent {
                after: Duration::from_secs(5),
            },
            BotError::Unclear => SendOutcome::Unknown,
            refused @ (BotError::Unauthorized
            | BotError::InUse
            | BotError::Invalid(_)
            | BotError::Rejected { .. }) => SendOutcome::Rejected {
                code: refused.code(),
            },
        },
    }
}

fn outcome_name(outcome: &SendOutcome) -> &'static str {
    match outcome {
        SendOutcome::Accepted(_) => "accepted",
        SendOutcome::NotSent { .. } => "not_sent",
        SendOutcome::Unknown => "unknown",
        SendOutcome::Rejected { code } => code,
    }
}
