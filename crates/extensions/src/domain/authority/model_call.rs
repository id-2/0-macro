//! Broker-enforced mediation for `model.complete` (contract 16, 21.1 and additions C1..C4).
//!
//! - C1: a `backgroundTask` acts under the personal profile owner's rights (`Broker::decide_background_task`); a
//!   team profile refuses `model.call` with `permission_denied`.
//! - C2: `model.call` grants accept `entities` (`agent-session`) and `team` scopes; the target always carries a
//!   `session_id` and `CallerRights::holds` verifies the acting user can open that session.
//! - C3: `idempotencyKey` deduplicates repeated calls for 24 hours per install, returning the stored response
//!   without invoking the model backend or recording a second billing row.
//! - C4: `modelCallsPerRun` (default 1) and `modelResponseBytes` (default 65536) are enforced here; revocation or
//!   disable cancels in-flight calls via [`InFlightRegistry`] and only a completed call is billed.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use tokio::sync::watch;
use uuid::Uuid;

use super::capability::{Capability, ObjectKind, Target};
use super::decide::{Authorized, Broker, Decision};
use super::ids::{InstallId, PackageId, TeamId};
use super::model::{Actor, AuthorityError};
use super::ports::{Clock, InFlightCalls};
use crate::domain::models::ErrorCode;

/// Time window during which a repeated `idempotencyKey` returns the cached response (C3).
pub const MODEL_IDEMPOTENCY_TTL: TimeDelta = TimeDelta::hours(24);

/// Default and maximum `model.complete` calls per `backgroundTask` or `agentTool` run (C4).
pub const DEFAULT_MODEL_CALLS_PER_RUN: u32 = 1;

/// Default and maximum byte length of one `model.complete` response (C4).
pub const DEFAULT_MODEL_RESPONSE_BYTES: usize = 65_536;

/// Longest accepted `idempotencyKey`.
pub const MAX_IDEMPOTENCY_KEY_BYTES: usize = 256;

/// Effective per-run limits for `model.complete`. A manifest may lower them, never raise them above the host
/// defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelCallLimits {
    /// Maximum model calls in one run (1..=1 by default).
    pub max_calls_per_run: u32,
    /// Maximum response size in bytes (1..=65536 by default).
    pub max_response_bytes: usize,
}

impl Default for ModelCallLimits {
    fn default() -> Self {
        Self {
            max_calls_per_run: DEFAULT_MODEL_CALLS_PER_RUN,
            max_response_bytes: DEFAULT_MODEL_RESPONSE_BYTES,
        }
    }
}

impl ModelCallLimits {
    /// Clamp package-declared overrides against the host defaults.
    #[must_use]
    pub fn clamped(calls_per_run: Option<u32>, response_bytes: Option<u32>) -> Self {
        let max_calls_per_run = calls_per_run.map_or(DEFAULT_MODEL_CALLS_PER_RUN, |value| {
            value.clamp(1, DEFAULT_MODEL_CALLS_PER_RUN)
        });
        let max_response_bytes = response_bytes
            .and_then(|value| usize::try_from(value).ok())
            .map_or(DEFAULT_MODEL_RESPONSE_BYTES, |value| {
                value.clamp(1, DEFAULT_MODEL_RESPONSE_BYTES)
            });
        Self {
            max_calls_per_run,
            max_response_bytes,
        }
    }
}

/// Shared call counter for one `backgroundTask` or `agentTool` run, enforcing `modelCallsPerRun` (C4).
#[derive(Debug, Clone)]
pub struct ModelRunBudget {
    max_calls: u32,
    used: Arc<AtomicU32>,
}

impl ModelRunBudget {
    /// A fresh budget allowing at most `max_calls` non-deduplicated invocations.
    #[must_use]
    pub fn new(max_calls: u32) -> Self {
        Self {
            max_calls,
            used: Arc::new(AtomicU32::new(0)),
        }
    }

    /// Number of calls consumed in this run so far.
    #[must_use]
    pub fn used(&self) -> u32 {
        self.used.load(Ordering::SeqCst)
    }

    /// Reserve one call slot, or refuse with `quota_exceeded`.
    fn try_acquire(&self) -> Result<(), ErrorCode> {
        let mut current = self.used.load(Ordering::SeqCst);
        loop {
            if current >= self.max_calls {
                return Err(ErrorCode::QuotaExceeded);
            }
            match self.used.compare_exchange(
                current,
                current + 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return Ok(()),
                Err(actual) => current = actual,
            }
        }
    }
}

/// Input to a broker-mediated `model.complete` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCompleteRequest {
    /// Target agent session (required: contract 21.1 forbids calling a model without a session).
    pub session_id: Uuid,
    /// Team that owns the session, when it belongs to one (used by `team` scope in C2).
    pub team_id: Option<TeamId>,
    /// Prompt text passed to the host model backend.
    pub prompt: String,
    /// Caller-requested response byte cap; clamped to the manifest and host limit.
    pub max_response_bytes: Option<usize>,
    /// Optional 24-hour deduplication key (C3), for example `report/<sid>/<level>/<start>`.
    pub idempotency_key: Option<String>,
}

/// Result of a completed or deduplicated `model.complete` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCompleteResponse {
    /// Model text, bounded by `modelResponseBytes`.
    pub text: String,
    /// UTF-8 byte length of `text`.
    pub bytes: usize,
    /// `true` when returned from the 24-hour idempotency cache without invoking the backend.
    pub deduplicated: bool,
    /// `true` when this invocation completed and should be recorded in `ai_usage`; `false` on dedup hits.
    pub billed: bool,
}

/// A stored response for one `(install_id, idempotency_key)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedModelResponse {
    /// Stored model text.
    pub text: String,
    /// UTF-8 byte length.
    pub bytes: usize,
}

/// Persistence for 24-hour `model.complete` deduplication (C3).
#[async_trait]
pub trait ModelCallDedupStore: Send + Sync {
    /// Return a stored response for `(install, key)` if its `expires_at` is strictly after `now`.
    async fn get_unexpired(
        &self,
        install: InstallId,
        key: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<CachedModelResponse>, AuthorityError>;

    /// Persist a completed response until `expires_at`. Replaces an expired entry if one exists.
    async fn record(
        &self,
        install: InstallId,
        key: &str,
        response: &CachedModelResponse,
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), AuthorityError>;

    /// Delete entries whose `expires_at <= now`.
    async fn purge_expired(&self, now: DateTime<Utc>) -> Result<u64, AuthorityError>;
}

/// Host model backend invoked only after the broker authorizes the call.
#[async_trait]
pub trait ModelBackend: Send + Sync {
    /// Run one completion capped to `max_response_bytes`. Should abort promptly when `cancel` turns `true`.
    async fn complete(
        &self,
        prompt: &str,
        max_response_bytes: usize,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<String, AuthorityError>;
}

struct InFlightEntry {
    id: u64,
    install: InstallId,
    epoch: i64,
    tx: watch::Sender<bool>,
    cancelled: bool,
}

/// Live in-flight host calls tracked per `(install_id, authority_epoch)`.
///
/// Implements [`InFlightCalls`]: when revocation moves `authority_epoch` (or disable stops an install), every
/// matching in-flight call receives a cancellation signal immediately (C4).
#[derive(Default)]
pub struct InFlightRegistry {
    next_id: AtomicU64,
    entries: Mutex<Vec<InFlightEntry>>,
}

impl InFlightRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register an in-flight call at `(install, epoch)`. Dropping the returned guard removes the entry.
    pub fn register(
        self: &Arc<Self>,
        install: InstallId,
        epoch: i64,
    ) -> (InFlightGuard, watch::Receiver<bool>) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = watch::channel(false);
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(InFlightEntry {
                id,
                install,
                epoch,
                tx,
                cancelled: false,
            });
        (
            InFlightGuard {
                registry: Arc::clone(self),
                id,
            },
            rx,
        )
    }

    /// Cancel every in-flight call of `install` regardless of epoch (used on disable/remove).
    pub fn cancel_install(&self, install: InstallId) -> usize {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut count = 0;
        for entry in entries.iter_mut() {
            if entry.install == install && !entry.cancelled {
                entry.cancelled = true;
                let _ = entry.tx.send(true);
                count += 1;
            }
        }
        count
    }

    fn remove(&self, id: u64) {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        entries.retain(|entry| entry.id != id);
    }
}

#[async_trait]
impl InFlightCalls for InFlightRegistry {
    async fn cancel_below(&self, install: InstallId, epoch: i64) -> usize {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut count = 0;
        for entry in entries.iter_mut() {
            if entry.install == install && entry.epoch < epoch && !entry.cancelled {
                entry.cancelled = true;
                let _ = entry.tx.send(true);
                count += 1;
            }
        }
        count
    }
}

/// RAII registration guard returned by [`InFlightRegistry::register`].
pub struct InFlightGuard {
    registry: Arc<InFlightRegistry>,
    id: u64,
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.registry.remove(self.id);
    }
}

/// Broker-enforced mediator for `model.complete`.
pub struct ModelMediator {
    broker: Arc<Broker>,
    dedup: Arc<dyn ModelCallDedupStore>,
    in_flight: Arc<InFlightRegistry>,
    backend: Arc<dyn ModelBackend>,
    clock: Arc<dyn Clock>,
}

impl ModelMediator {
    /// Compose the mediator.
    #[must_use]
    pub fn new(
        broker: Arc<Broker>,
        dedup: Arc<dyn ModelCallDedupStore>,
        in_flight: Arc<InFlightRegistry>,
        backend: Arc<dyn ModelBackend>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            broker,
            dedup,
            in_flight,
            backend,
            clock,
        }
    }

    /// Run `model.complete` for an interactive or agent-tool caller.
    ///
    /// # Errors
    ///
    /// A closed [`ErrorCode`] from broker evaluation, limit checks, cancellation, or storage failure.
    pub async fn complete_for_actor(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: &ModelCompleteRequest,
        limits: ModelCallLimits,
        budget: &ModelRunBudget,
    ) -> Result<ModelCompleteResponse, ErrorCode> {
        let target = session_target(request);
        let decision = self
            .broker
            .decide(actor, package, Capability::ModelCall, &target)
            .await
            .map_err(authority_code)?;
        let proof = match decision {
            Decision::Allow(proof) => *proof,
            Decision::Deny(denial) => {
                return Err(
                    ErrorCode::parse(denial.code.as_str()).unwrap_or(ErrorCode::HostUnavailable)
                );
            }
        };
        self.run_authorized(proof, request, limits, budget).await
    }

    /// Run `model.complete` for a scheduled `backgroundTask` of `install_id` (C1).
    ///
    /// # Errors
    ///
    /// `permission_denied` on a team profile (C1), or any closed [`ErrorCode`] from broker evaluation, limit
    /// checks, cancellation, or storage failure.
    pub async fn complete_for_background_task(
        &self,
        install_id: InstallId,
        request: &ModelCompleteRequest,
        limits: ModelCallLimits,
        budget: &ModelRunBudget,
    ) -> Result<ModelCompleteResponse, ErrorCode> {
        let target = session_target(request);
        let decision = self
            .broker
            .decide_background_task(install_id, Capability::ModelCall, &target)
            .await
            .map_err(authority_code)?;
        let proof = match decision {
            Decision::Allow(proof) => *proof,
            Decision::Deny(denial) => {
                return Err(
                    ErrorCode::parse(denial.code.as_str()).unwrap_or(ErrorCode::HostUnavailable)
                );
            }
        };
        self.run_authorized(proof, request, limits, budget).await
    }

    async fn run_authorized(
        &self,
        proof: Authorized,
        request: &ModelCompleteRequest,
        limits: ModelCallLimits,
        budget: &ModelRunBudget,
    ) -> Result<ModelCompleteResponse, ErrorCode> {
        if let Some(key) = request.idempotency_key.as_deref()
            && (key.is_empty()
                || key.len() > MAX_IDEMPOTENCY_KEY_BYTES
                || key.chars().any(char::is_control))
        {
            return Err(ErrorCode::InvalidInput);
        }
        let max_bytes = request
            .max_response_bytes
            .map_or(limits.max_response_bytes, |requested| {
                requested.min(limits.max_response_bytes)
            })
            .min(DEFAULT_MODEL_RESPONSE_BYTES);
        if max_bytes == 0 {
            return Err(ErrorCode::InvalidInput);
        }

        let now = self.clock.now();
        // C3: 24-hour idempotency dedup returns the stored response without invoking the model or billing twice.
        if let Some(key) = request.idempotency_key.as_deref()
            && let Some(cached) = self
                .dedup
                .get_unexpired(proof.install(), key, now)
                .await
                .map_err(authority_code)?
        {
            return Ok(ModelCompleteResponse {
                text: cached.text,
                bytes: cached.bytes,
                deduplicated: true,
                billed: false,
            });
        }

        // C4: enforce `modelCallsPerRun` before invoking the backend.
        budget.try_acquire()?;

        // Register in-flight call so revocation or disable cancels it immediately.
        let (_guard, mut cancel_rx) = self
            .in_flight
            .register(proof.install(), proof.authority_epoch());

        if !self
            .broker
            .is_current(&proof)
            .await
            .map_err(authority_code)?
        {
            return Err(ErrorCode::Cancelled);
        }

        let mut backend_rx = cancel_rx.clone();
        let text = tokio::select! {
            biased;
            () = wait_cancelled(&mut cancel_rx) => {
                return Err(ErrorCode::Cancelled);
            }
            result = self.backend.complete(&request.prompt, max_bytes, &mut backend_rx) => {
                result.map_err(authority_code)?
            }
        };

        // Re-check after completion: a revocation/disable in flight cancels the call and skips billing/caching.
        if *cancel_rx.borrow()
            || !self
                .broker
                .is_current(&proof)
                .await
                .map_err(authority_code)?
        {
            return Err(ErrorCode::Cancelled);
        }

        // C4: enforce `modelResponseBytes`.
        let bytes = text.len();
        if bytes > max_bytes {
            return Err(ErrorCode::QuotaExceeded);
        }

        let completed_at = self.clock.now();
        if let Some(key) = request.idempotency_key.as_deref() {
            let cached = CachedModelResponse {
                text: text.clone(),
                bytes,
            };
            self.dedup
                .record(
                    proof.install(),
                    key,
                    &cached,
                    completed_at,
                    completed_at + MODEL_IDEMPOTENCY_TTL,
                )
                .await
                .map_err(authority_code)?;
        }

        Ok(ModelCompleteResponse {
            text,
            bytes,
            deduplicated: false,
            billed: true,
        })
    }
}

fn session_target(request: &ModelCompleteRequest) -> Target {
    Target::Entity {
        object: ObjectKind::AgentSession,
        id: request.session_id.to_string(),
        project: None,
        team: request.team_id,
    }
}

fn authority_code(error: AuthorityError) -> ErrorCode {
    ErrorCode::parse(error.code()).unwrap_or(ErrorCode::HostUnavailable)
}

async fn wait_cancelled(rx: &mut watch::Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    while rx.changed().await.is_ok() {
        if *rx.borrow() {
            return;
        }
    }
    std::future::pending::<()>().await;
}
