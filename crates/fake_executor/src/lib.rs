//! `fake_executor`: deterministic acceptance test double for Rox's executor
//! protocol and local lease manager.
//!
//! Provides 4 controllable fault injectors with zero sleeps and zero polling:
//! 1. **Link drop** (`drop_link` / `reconnect_link`): severs the logical transport
//!    while exposing an independent debug readback (`debug_snapshot`).
//! 2. **Response delay** (`BarrierGate`): holds a response or request on a
//!    deterministic barrier until released by the test.
//! 3. **Crash at named phase** (`CrashPhase::{Intent, Apply, Confirm}`): aborts
//!    mid-transition so startup recovery can be verified for exact-once / zero
//!    external effects.
//! 4. **Port reuse A->B** (`TailnetPortLab`): stops service A and binds service B
//!    on the exact same `host:port` with a different instance key & TLS
//!    fingerprint, proving reuse is refused with `instance_unverifiable` and B's
//!    independent request log records 0 application requests under A's grant.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use agent_runtime_protocol::domain::schema::executor::{
    ExecutorCapabilities, ExecutorErrorCode, ExecutorEvent, ExecutorLeaseScope, ExecutorRequest,
    ExecutorRequestPayload, ExecutorResponse, ExecutorResponsePayload, InstanceProof,
    LeaseChannelAddress, LeaseKey,
};
use coding_agent_worker::executor::browser::InMemoryBrowserBackend;
use coding_agent_worker::executor::desktop_cua::InMemoryDesktopWindowBackend;
use coding_agent_worker::executor::provider_cli::{FakeCliProcessRunner, ProviderCliConfig};
use coding_agent_worker::executor::ssh_env::InMemorySshBackend;
use coding_agent_worker::executor::terminal::{InMemoryTerminalBackend, TerminalConfig};
use coding_agent_worker::executor::worktree::InMemoryGitWorktreeRunner;
use coding_agent_worker::executor::{Clock, DebugLeaseSnapshot, ExecutorEngine};
use sha2::{Digest, Sha256};
use tokio::sync::Notify;

#[cfg(test)]
mod tests;

/// Deterministic injected clock (milliseconds since UNIX epoch).
#[derive(Debug, Clone)]
pub struct FakeClock {
    now_ms: Arc<AtomicU64>,
}

impl FakeClock {
    /// Start the clock at `initial_ms`.
    #[must_use]
    pub fn new(initial_ms: u64) -> Self {
        Self {
            now_ms: Arc::new(AtomicU64::new(initial_ms)),
        }
    }

    /// Advance the clock by `delta_ms` milliseconds.
    pub fn advance_ms(&self, delta_ms: u64) -> u64 {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst) + delta_ms
    }

    /// Advance the clock by `delta_secs` seconds.
    pub fn advance_secs(&self, delta_secs: u64) -> u64 {
        self.advance_ms(delta_secs.saturating_mul(1_000))
    }

    /// Read current timestamp in milliseconds.
    #[must_use]
    pub fn current_ms(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.current_ms()
    }
}

/// Deterministic barrier for delaying responses or synchronizing concurrent tasks
/// without `sleep` or polling.
#[derive(Debug, Clone)]
pub struct BarrierGate {
    entered_notify: Arc<Notify>,
    release_notify: Arc<Notify>,
    entered: Arc<AtomicBool>,
    released: Arc<AtomicBool>,
}

impl Default for BarrierGate {
    fn default() -> Self {
        Self::new()
    }
}

impl BarrierGate {
    /// Create a closed barrier gate.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entered_notify: Arc::new(Notify::new()),
            release_notify: Arc::new(Notify::new()),
            entered: Arc::new(AtomicBool::new(false)),
            released: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Called by the blocked worker/request: signals entry and awaits release.
    pub async fn wait(&self) {
        self.entered.store(true, Ordering::SeqCst);
        self.entered_notify.notify_waiters();
        while !self.released.load(Ordering::SeqCst) {
            self.release_notify.notified().await;
        }
    }

    /// Called by the test driver: waits until the target has reached the barrier.
    pub async fn wait_until_entered(&self) {
        while !self.entered.load(Ordering::SeqCst) {
            self.entered_notify.notified().await;
        }
    }

    /// Called by the test driver: releases every waiter at the barrier.
    pub fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
        self.release_notify.notify_waiters();
    }
}

/// Named lifecycle phase for Fault Injector #3 (`CrashAtPhase`, Scenario 03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashPhase {
    /// Abort immediately after durable intent commits, before apply is sent.
    Intent,
    /// Abort immediately after the executor applies the effect, before host confirm.
    Apply,
    /// Abort during confirmation before committing `Active`.
    Confirm,
}

/// Negative-control switches (A24 §3): disabling a guard in a test double must
/// cause the corresponding scenario assertion to fail, proving test sensitivity.
#[derive(Debug, Clone, Copy, Default)]
pub struct GuardOverrides {
    /// If `true`, skips instance-key / TLS fingerprint verification on port reuse.
    pub disable_instance_key_check: bool,
    /// If `true`, matches `LeaseStop` by owner/resource instead of `(lease_id, generation)`.
    pub disable_lease_generation_fence: bool,
    /// If `true`, skips local TTL expiry sweep while disconnected.
    pub disable_disconnect_ttl_expiry: bool,
    /// If `true`, skips exclusive resource conflict check.
    pub disable_exclusive_lock: bool,
}

/// Independent simulated network/Tailnet service instance for Fault Injector #4
/// (Scenario 02: port reuse A -> B).
#[derive(Debug, Clone)]
pub struct TailnetServiceInstance {
    /// Logical service label (e.g. `"service-A"`, `"service-B"`).
    pub name: String,
    /// SHA-256 hex digest of this instance's unique public key.
    pub instance_key_sha256: String,
    /// SHA-256 hex digest of this instance's TLS certificate / channel binding.
    pub tls_fingerprint_sha256: String,
    /// Independent application request log observed directly on the service.
    pub request_log: Vec<String>,
}

impl TailnetServiceInstance {
    /// Create a fresh service instance with deterministic SHA-256 identity digests.
    #[must_use]
    pub fn new(name: impl Into<String>, key_seed: &str, tls_seed: &str) -> Self {
        Self {
            name: name.into(),
            instance_key_sha256: sha256_hex(key_seed),
            tls_fingerprint_sha256: sha256_hex(tls_seed),
            request_log: Vec::new(),
        }
    }
}

/// Loopback/Tailnet port-reuse fault injector (Scenario 02).
///
/// Tracks which concrete service instance currently listens on `(host, port)`,
/// supports stopping service A and binding service B on the exact same port,
/// and records every application request independently on each service.
#[derive(Debug, Default)]
pub struct TailnetPortLab {
    listeners: HashMap<(String, u16), TailnetServiceInstance>,
    retired: Vec<TailnetServiceInstance>,
}

impl TailnetPortLab {
    /// Bind a service instance on `(host, port)`.
    pub fn start_service(
        &mut self,
        host: impl Into<String>,
        port: u16,
        svc: TailnetServiceInstance,
    ) {
        self.listeners.insert((host.into(), port), svc);
    }

    /// Stop service A on `(host, port)` and immediately start service B on the
    /// exact same `(host, port)` (Fault Injector #4: `ReusePort`).
    pub fn replace_service_on_same_port(
        &mut self,
        host: &str,
        port: u16,
        replacement: TailnetServiceInstance,
    ) -> Option<TailnetServiceInstance> {
        let key = (host.to_owned(), port);
        let old = self.listeners.remove(&key);
        if let Some(ref prev) = old {
            self.retired.push(prev.clone());
        }
        self.listeners.insert(key, replacement);
        old
    }

    /// Observe the current listener's non-secret [`InstanceProof`] on `(host, port)`.
    #[must_use]
    pub fn observe_endpoint(&self, host: &str, port: u16) -> Option<InstanceProof> {
        self.listeners
            .get(&(host.to_owned(), port))
            .map(|svc| InstanceProof::Endpoint {
                host: host.to_owned(),
                port,
                instance_key_sha256: svc.instance_key_sha256.clone(),
                tls_fingerprint_sha256: Some(svc.tls_fingerprint_sha256.clone()),
            })
    }

    /// Deliver an application request to `(host, port)` ONLY if the live
    /// listener's instance key AND TLS channel fingerprint match the lease's
    /// bound expectation (unless `bypass_guard` is set for negative control).
    pub fn forward_request(
        &mut self,
        host: &str,
        port: u16,
        expected_instance_key_sha256: &str,
        expected_tls_fingerprint_sha256: Option<&str>,
        payload: impl Into<String>,
        bypass_guard: bool,
    ) -> Result<String, ExecutorErrorCode> {
        let Some(svc) = self.listeners.get_mut(&(host.to_owned(), port)) else {
            return Err(ExecutorErrorCode::HostUnavailable);
        };

        if !bypass_guard {
            if svc.instance_key_sha256 != expected_instance_key_sha256 {
                return Err(ExecutorErrorCode::InstanceUnverifiable);
            }
            if let Some(expected_tls) = expected_tls_fingerprint_sha256
                && svc.tls_fingerprint_sha256 != expected_tls
            {
                return Err(ExecutorErrorCode::InstanceUnverifiable);
            }
        }

        let body = payload.into();
        svc.request_log.push(body);
        Ok(svc.name.clone())
    }

    /// Independently read the request log of the current listener on `(host, port)`.
    #[must_use]
    pub fn listener_request_log(&self, host: &str, port: u16) -> Vec<String> {
        self.listeners
            .get(&(host.to_owned(), port))
            .map_or_else(Vec::new, |s| s.request_log.clone())
    }
}

/// Fault switches attached to [`FakeExecutor`].
#[derive(Debug, Default)]
pub struct FaultController {
    /// Fault #1: drop the logical link between host and executor.
    pub link_dropped: bool,
    /// Fault #2: hold matching requests/responses on a deterministic barrier.
    pub delay_gate: Option<BarrierGate>,
    /// Fault #3: crash at a named phase (`Intent`, `Apply`, `Confirm`).
    pub crash_at: Option<CrashPhase>,
    /// Fault #4: loopback/Tailnet port reuse A->B lab.
    pub port_lab: TailnetPortLab,
    /// Optional negative-control overrides.
    pub guard_overrides: GuardOverrides,
}

/// Test executor engine type using deterministic in-memory backends for all adapters.
pub type FakeExecutorEngine = ExecutorEngine<
    InMemoryTerminalBackend,
    InMemoryGitWorktreeRunner,
    FakeCliProcessRunner,
    InMemoryBrowserBackend,
    InMemorySshBackend,
    InMemoryDesktopWindowBackend,
>;

/// Controllable executor test double speaking the `agent_runtime_protocol`
/// executor schema.
pub struct FakeExecutor {
    /// Registered harness id.
    pub harness_id: String,
    /// Active runtime connection id (changes on every reconnect).
    pub runtime_connection_id: String,
    /// Injected deterministic clock.
    pub clock: FakeClock,
    /// Underlying production `roxd` executor engine with deterministic backends.
    pub engine: FakeExecutorEngine,
    /// Controllable fault injectors (4 switches + negative controls).
    pub faults: FaultController,
    /// Independent count of external resource effects applied on this machine.
    pub external_effect_count: usize,
    /// All asynchronous events emitted by the executor while connected.
    pub emitted_events: Vec<ExecutorEvent>,
}

impl FakeExecutor {
    /// Construct a new `FakeExecutor` with all capabilities enabled by default.
    #[must_use]
    pub fn new(
        harness_id: impl Into<String>,
        runtime_connection_id: impl Into<String>,
        clock: FakeClock,
        cli_config: ProviderCliConfig,
    ) -> Self {
        Self::with_capabilities(
            harness_id,
            runtime_connection_id,
            clock,
            ExecutorCapabilities::all(),
            cli_config,
        )
    }

    /// Construct a `FakeExecutor` with explicit negotiated capabilities.
    #[must_use]
    pub fn with_capabilities(
        harness_id: impl Into<String>,
        runtime_connection_id: impl Into<String>,
        clock: FakeClock,
        capabilities: ExecutorCapabilities,
        cli_config: ProviderCliConfig,
    ) -> Self {
        let engine = ExecutorEngine::new(
            "fake-boot-1",
            capabilities,
            Arc::new(clock.clone()),
            TerminalConfig::default(),
            InMemoryTerminalBackend::new(),
            InMemoryGitWorktreeRunner::default(),
            cli_config,
            FakeCliProcessRunner::default(),
            InMemoryBrowserBackend::default(),
            InMemorySshBackend::default(),
            InMemoryDesktopWindowBackend::default(),
        );
        Self {
            harness_id: harness_id.into(),
            runtime_connection_id: runtime_connection_id.into(),
            clock,
            engine,
            faults: FaultController::default(),
            external_effect_count: 0,
            emitted_events: Vec::new(),
        }
    }

    /// Fault #1: cut the logical link. Active leases remain under local TTL countdown.
    pub fn drop_link(&mut self) {
        self.faults.link_dropped = true;
        if !self.faults.guard_overrides.disable_disconnect_ttl_expiry {
            let _ = self.engine.on_disconnect();
        }
    }

    /// Reconnect the link under a fresh `RuntimeConnectionId`.
    ///
    /// Sweeps locally expired leases first (never reopening closed/expired ones)
    /// and returns the unsolicited `LeaseInventoryPush` event.
    pub fn reconnect_link(&mut self, new_connection_id: impl Into<String>) -> Vec<ExecutorEvent> {
        self.faults.link_dropped = false;
        self.runtime_connection_id = new_connection_id.into();
        let events = self
            .engine
            .on_reconnect(&self.harness_id, &self.runtime_connection_id);
        self.emitted_events.extend(events.clone());
        events
    }

    /// Trigger a local TTL sweep while disconnected (simulates the local timer
    /// tick in `roxd` with zero host contact).
    pub fn tick_local_timers(&mut self) {
        if !self.faults.guard_overrides.disable_disconnect_ttl_expiry {
            let _ = self.engine.sweep_expired_and_cleanup();
        }
    }

    /// Independent debug socket observation (Scenario 04): reads the executor's
    /// local access table directly even when the host link is dropped.
    #[must_use]
    pub fn debug_snapshot(&mut self) -> DebugLeaseSnapshot {
        self.tick_local_timers();
        self.engine.leases.debug_snapshot()
    }

    /// Build a [`LeaseChannelAddress`] bound to this executor's current connection.
    #[must_use]
    pub fn channel_for(&self, lease_id: impl Into<String>, generation: u64) -> LeaseChannelAddress {
        LeaseChannelAddress::new(
            lease_id,
            generation,
            self.harness_id.clone(),
            self.runtime_connection_id.clone(),
        )
    }

    /// Send one [`ExecutorRequest`] through the fault injectors into the local
    /// `roxd` engine.
    pub async fn send(
        &mut self,
        request: ExecutorRequest,
    ) -> Result<ExecutorResponse, ExecutorErrorCode> {
        if self.faults.link_dropped {
            return Err(ExecutorErrorCode::HostUnavailable);
        }

        // Fault #2: deterministic barrier delay (if armed).
        if let Some(gate) = self.faults.delay_gate.clone() {
            gate.wait().await;
        }

        // Negative control helper for R5: if generation fence is disabled, a stop
        // recklessly stops any live lease matching the same resource_key.
        if self.faults.guard_overrides.disable_lease_generation_fence
            && let ExecutorRequestPayload::LeaseStop { ref reason } = request.payload
        {
            let active = self.engine.leases.live_inventory();
            for entry in active {
                let k = LeaseKey::new(entry.lease_id, entry.generation);
                self.engine.leases.stop_lease(&k, reason);
            }
            return Ok(ExecutorResponse {
                request_id: request.request_id,
                channel: request.channel,
                payload: ExecutorResponsePayload::LeaseStopped { released: true },
            });
        }

        // Negative control helper for Scenario 01: if exclusive lock is disabled,
        // force `exclusive = false`.
        let mut req = request;
        if self.faults.guard_overrides.disable_exclusive_lock
            && let ExecutorRequestPayload::LeaseOpen {
                ref mut exclusive, ..
            } = req.payload
        {
            *exclusive = false;
        }

        let is_open = matches!(req.payload, ExecutorRequestPayload::LeaseOpen { .. });
        let (response, events) = self.engine.handle_request(req);
        if is_open
            && matches!(
                response.payload,
                ExecutorResponsePayload::LeaseOpened { .. }
            )
        {
            self.external_effect_count += 1;
        }
        self.emitted_events.extend(events);
        Ok(response)
    }
}

// ---------------------------------------------------------------------------
// Host-side durable lease coordinator & regression harnesses (R1..R5, Sc 01..11)
// ---------------------------------------------------------------------------

/// Durable host lease state machine (Contract §8.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostLeaseState {
    /// Durable intent committed before any byte left the host.
    Intent,
    /// Request dispatched to runtime.
    Applying,
    /// Runtime acknowledged; awaiting second-path `LeaseInventory` observation.
    Unverified,
    /// Second-path observation confirmed instance ownership.
    Active,
    /// Crash or unverifiable state; blocks new leases on the same resource key.
    Unknown,
    /// Stop requested; awaiting runtime confirmation.
    Stopping,
    /// Cleanly released.
    Released,
    /// Locally or host expired.
    Expired,
    /// Compensation/cleanup pending while runtime is unreachable (Scenario 05).
    CleanupDue,
    /// Terminal failure / compensation completed with 0 effects.
    Failed,
}

/// Host-side durable lease record.
#[derive(Debug, Clone)]
pub struct HostLeaseRow {
    /// Durable lease key `(lease_id, generation)`.
    pub key: LeaseKey,
    /// Owner install id.
    pub install_id: String,
    /// Owner profile id.
    pub profile_id: String,
    /// Authority epoch at issuance.
    pub authority_epoch: u64,
    /// Resource kind.
    pub resource_kind: String,
    /// Canonical resource key.
    pub resource_key: String,
    /// Exclusive flag.
    pub exclusive: bool,
    /// Expected instance proof (verified via second-path inventory).
    pub expected_instance: Option<InstanceProof>,
    /// Current durable state.
    pub state: HostLeaseState,
    /// Correlation id for audit records.
    pub correlation_id: String,
}

/// Durable cleanup task persisted when a package is removed while its machine is
/// offline (Scenario 05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCleanupTask {
    /// Lease key to stop once the machine reconnects.
    pub key: LeaseKey,
    /// Install id that owned the lease.
    pub install_id: String,
    /// Reason (`"package_removed"`).
    pub reason: String,
}

/// Audit record emitted by the host coordinator (secret-free; codes & ids only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAuditRow {
    /// Correlation id linking related actions (e.g. revoke + cancel in R2).
    pub correlation_id: String,
    /// Action name (`"lease_create"`, `"lease_confirm"`, `"revoke"`, `"cancel"`, `"cleanup"`, ...).
    pub action: String,
    /// Result code (`"ok"`, `"revoked"`, `"lease_stale"`, ...).
    pub result_code: String,
    /// Timestamp from injected clock (ms).
    pub at_ms: u64,
}

/// Minimal host-side coordinator driving durable intents, 2-path verification,
/// crash recovery (Scenario 03), offline removal cleanup (Scenario 05), and
/// reinstall isolation (R4).
pub struct HostLeaseCoordinator {
    clock: FakeClock,
    rows: BTreeMap<LeaseKey, HostLeaseRow>,
    /// Durable install tombstones (`package_id -> current active install_id`).
    active_installs: HashMap<String, String>,
    next_install_seq: u64,
    /// Persistent cleanup outbox surviving disconnects until confirmed (Scenario 05).
    pub cleanup_outbox: Vec<PendingCleanupTask>,
    /// Audit journal (codes & ids only).
    pub audit: Vec<HostAuditRow>,
    /// Revoked install authority epochs.
    revoked_epochs: HashMap<String, u64>,
}

impl HostLeaseCoordinator {
    /// Create a fresh host coordinator backed by `clock`.
    #[must_use]
    pub fn new(clock: FakeClock) -> Self {
        Self {
            clock,
            rows: BTreeMap::new(),
            active_installs: HashMap::new(),
            next_install_seq: 1,
            cleanup_outbox: Vec::new(),
            audit: Vec::new(),
            revoked_epochs: HashMap::new(),
        }
    }

    /// Install a package, minting a brand-new unique `install_id` every time (R4).
    pub fn install_package(&mut self, package_id: &str) -> String {
        let id = format!("inst-{}-{:04}", package_id, self.next_install_seq);
        self.next_install_seq += 1;
        self.active_installs
            .insert(package_id.to_owned(), id.clone());
        id
    }

    /// Read a durable lease row by `(lease_id, generation)`.
    #[must_use]
    pub fn row(&self, key: &LeaseKey) -> Option<&HostLeaseRow> {
        self.rows.get(key)
    }

    /// All lease rows linked to `install_id`.
    #[must_use]
    pub fn rows_for_install(&self, install_id: &str) -> Vec<&HostLeaseRow> {
        self.rows
            .values()
            .filter(|r| r.install_id == install_id)
            .collect()
    }

    /// Execute the full 3-phase lease acquisition (`Intent -> Apply -> Confirm`)
    /// against `executor`, respecting `executor.faults.crash_at` (Scenario 03).
    #[allow(clippy::too_many_arguments)]
    pub async fn acquire_lease(
        &mut self,
        executor: &mut FakeExecutor,
        request_id: &str,
        lease_id: &str,
        generation: u64,
        profile_id: &str,
        install_id: &str,
        authority_epoch: u64,
        resource_kind: &str,
        resource_key: &str,
        exclusive: bool,
        ttl_seconds: u64,
        scope: ExecutorLeaseScope,
        correlation_id: &str,
    ) -> Result<LeaseKey, ExecutorErrorCode> {
        let key = LeaseKey::new(lease_id, generation);

        // Phase 1: Durable `Intent` commits BEFORE any message leaves the host.
        if exclusive {
            let blocked = self.rows.values().any(|r| {
                r.exclusive
                    && r.resource_kind == resource_kind
                    && r.resource_key == resource_key
                    && matches!(
                        r.state,
                        HostLeaseState::Intent
                            | HostLeaseState::Applying
                            | HostLeaseState::Unverified
                            | HostLeaseState::Active
                            | HostLeaseState::Unknown
                    )
            });
            if blocked && !executor.faults.guard_overrides.disable_exclusive_lock {
                return Err(ExecutorErrorCode::ResourceBusy);
            }
        }

        self.rows.insert(
            key.clone(),
            HostLeaseRow {
                key: key.clone(),
                install_id: install_id.to_owned(),
                profile_id: profile_id.to_owned(),
                authority_epoch,
                resource_kind: resource_kind.to_owned(),
                resource_key: resource_key.to_owned(),
                exclusive,
                expected_instance: None,
                state: HostLeaseState::Intent,
                correlation_id: correlation_id.to_owned(),
            },
        );
        self.audit.push(HostAuditRow {
            correlation_id: correlation_id.to_owned(),
            action: "lease_create".to_owned(),
            result_code: "intent".to_owned(),
            at_ms: self.clock.current_ms(),
        });

        // Fault #3: Crash at `Intent` (before sending to executor).
        if executor.faults.crash_at == Some(CrashPhase::Intent) {
            return Err(ExecutorErrorCode::HostUnavailable);
        }

        // Phase 2: `Applying` -> send `LeaseOpen` to runtime.
        if let Some(row) = self.rows.get_mut(&key) {
            row.state = HostLeaseState::Applying;
        }
        let req = ExecutorRequest {
            request_id: request_id.to_owned(),
            channel: executor.channel_for(lease_id, generation),
            payload: ExecutorRequestPayload::LeaseOpen {
                profile_id: profile_id.to_owned(),
                install_id: install_id.to_owned(),
                authority_epoch,
                resource_kind: resource_kind.to_owned(),
                resource_key: resource_key.to_owned(),
                exclusive,
                ttl_seconds,
                scope,
            },
        };
        let resp = executor.send(req).await?;
        let opened_instance = match resp.payload {
            ExecutorResponsePayload::LeaseOpened { instance, .. } => instance,
            ExecutorResponsePayload::Rejected { code, .. } => {
                if let Some(row) = self.rows.get_mut(&key) {
                    row.state = HostLeaseState::Failed;
                }
                return Err(code);
            }
            _ => return Err(ExecutorErrorCode::InvalidInput),
        };

        // Executor ack moves lease to `Unverified`, NEVER directly to `Active`!
        if let Some(row) = self.rows.get_mut(&key) {
            row.expected_instance = Some(opened_instance);
            row.state = HostLeaseState::Unverified;
        }

        // Fault #3: Crash at `Apply` (executor applied effect, host crashed before confirm).
        if executor.faults.crash_at == Some(CrashPhase::Apply) {
            if let Some(row) = self.rows.get_mut(&key) {
                row.state = HostLeaseState::Unknown;
            }
            return Err(ExecutorErrorCode::HostUnavailable);
        }

        // Phase 3: Second-path observation via `LeaseInventoryRequest` -> `Confirm`.
        let inv_req = ExecutorRequest {
            request_id: format!("{request_id}-inv"),
            channel: executor.channel_for(lease_id, generation),
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };
        let inv_resp = executor.send(inv_req).await?;
        let observed = match inv_resp.payload {
            ExecutorResponsePayload::LeaseInventory { leases, .. } => leases
                .into_iter()
                .find(|entry| entry.lease_id == lease_id && entry.generation == generation),
            _ => None,
        };

        // Fault #3: Crash at `Confirm` (after inventory read, before committing Active).
        if executor.faults.crash_at == Some(CrashPhase::Confirm) {
            if let Some(row) = self.rows.get_mut(&key) {
                row.state = HostLeaseState::Unknown;
            }
            return Err(ExecutorErrorCode::HostUnavailable);
        }

        let Some(entry) = observed else {
            if let Some(row) = self.rows.get_mut(&key) {
                row.state = HostLeaseState::Unknown;
            }
            return Err(ExecutorErrorCode::InstanceUnverifiable);
        };

        if let Some(row) = self.rows.get_mut(&key) {
            if row.expected_instance.as_ref() != Some(&entry.instance) {
                row.state = HostLeaseState::Unknown;
                return Err(ExecutorErrorCode::InstanceUnverifiable);
            }
            row.state = HostLeaseState::Active;
        }
        self.audit.push(HostAuditRow {
            correlation_id: correlation_id.to_owned(),
            action: "lease_confirm".to_owned(),
            result_code: "ok".to_owned(),
            at_ms: self.clock.current_ms(),
        });
        Ok(key)
    }

    /// Startup crash recovery (Scenario 03): drives every non-terminal intent /
    /// unknown row to either confirmed `Active` (if observed live on executor: 1
    /// effect) or compensated `Failed` (if absent on executor: 0 effects). Never
    /// re-applies a second effect!
    pub async fn recover_after_crash(
        &mut self,
        executor: &mut FakeExecutor,
    ) -> Result<(), ExecutorErrorCode> {
        let inv_req = ExecutorRequest {
            request_id: format!("recover-inv-{}", self.clock.current_ms()),
            channel: executor.channel_for("00000000-0000-0000-0000-000000000000", 0),
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };
        let resp = executor.send(inv_req).await?;
        let live: HashMap<LeaseKey, InstanceProof> = match resp.payload {
            ExecutorResponsePayload::LeaseInventory { leases, .. } => leases
                .into_iter()
                .map(|e| (LeaseKey::new(e.lease_id, e.generation), e.instance))
                .collect(),
            _ => return Err(ExecutorErrorCode::HostUnavailable),
        };

        for row in self.rows.values_mut() {
            match row.state {
                HostLeaseState::Intent
                | HostLeaseState::Applying
                | HostLeaseState::Unverified
                | HostLeaseState::Unknown => {
                    if let Some(observed) = live.get(&row.key) {
                        row.expected_instance = Some(observed.clone());
                        row.state = HostLeaseState::Active;
                        self.audit.push(HostAuditRow {
                            correlation_id: row.correlation_id.clone(),
                            action: "lease_confirm".to_owned(),
                            result_code: "recovered_active".to_owned(),
                            at_ms: self.clock.current_ms(),
                        });
                    } else {
                        row.state = HostLeaseState::Failed;
                        self.audit.push(HostAuditRow {
                            correlation_id: row.correlation_id.clone(),
                            action: "cleanup".to_owned(),
                            result_code: "compensated_zero_effect".to_owned(),
                            at_ms: self.clock.current_ms(),
                        });
                    }
                }
                // Scenario 04 reconciliation: if absent from live inventory after
                // reconnect, mark expired (never reopen).
                HostLeaseState::Active if !live.contains_key(&row.key) => {
                    row.state = HostLeaseState::Expired;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Remove a package: marks its leases `Stopping`/`CleanupDue`, persists cleanup
    /// tasks in `cleanup_outbox` if the machine is offline, and removes the active
    /// install binding (Scenario 05, R4).
    pub async fn remove_package(
        &mut self,
        package_id: &str,
        executor: &mut FakeExecutor,
    ) -> Option<String> {
        let old_install_id = self.active_installs.remove(package_id)?;
        let keys: Vec<LeaseKey> = self
            .rows
            .values()
            .filter(|r| {
                r.install_id == old_install_id
                    && matches!(
                        r.state,
                        HostLeaseState::Active
                            | HostLeaseState::Unverified
                            | HostLeaseState::Intent
                    )
            })
            .map(|r| r.key.clone())
            .collect();

        for key in keys {
            if let Some(row) = self.rows.get_mut(&key) {
                row.state = HostLeaseState::Stopping;
            }
            let stop_req = ExecutorRequest {
                request_id: format!("rm-stop-{}-g{}", key.lease_id, key.generation),
                channel: executor.channel_for(&key.lease_id, key.generation),
                payload: ExecutorRequestPayload::LeaseStop {
                    reason: "package_removed".to_owned(),
                },
            };
            match executor.send(stop_req).await {
                Ok(_) => {
                    if let Some(row) = self.rows.get_mut(&key) {
                        row.state = HostLeaseState::Released;
                    }
                }
                Err(_) => {
                    // Machine is unreachable: persist cleanup obligation until it returns.
                    if let Some(row) = self.rows.get_mut(&key) {
                        row.state = HostLeaseState::CleanupDue;
                    }
                    self.cleanup_outbox.push(PendingCleanupTask {
                        key,
                        install_id: old_install_id.clone(),
                        reason: "package_removed".to_owned(),
                    });
                }
            }
        }
        if !executor.faults.link_dropped {
            executor.engine.leases.mark_install_removed(&old_install_id);
        }
        Some(old_install_id)
    }

    /// Drain durable cleanup tasks once a disconnected machine comes back online (Scenario 05).
    pub async fn drain_cleanup_outbox(&mut self, executor: &mut FakeExecutor) -> usize {
        let pending = std::mem::take(&mut self.cleanup_outbox);
        let mut remaining = Vec::new();
        let mut drained = 0;

        for task in pending {
            let stop_req = ExecutorRequest {
                request_id: format!("cleanup-{}-g{}", task.key.lease_id, task.key.generation),
                channel: executor.channel_for(&task.key.lease_id, task.key.generation),
                payload: ExecutorRequestPayload::LeaseStop {
                    reason: task.reason.clone(),
                },
            };
            if executor.send(stop_req).await.is_ok() {
                executor
                    .engine
                    .leases
                    .mark_install_removed(&task.install_id);
                if let Some(row) = self.rows.get_mut(&task.key) {
                    row.state = HostLeaseState::Released;
                }
                self.audit.push(HostAuditRow {
                    correlation_id: format!("cleanup-{}", task.install_id),
                    action: "cleanup".to_owned(),
                    result_code: "ok".to_owned(),
                    at_ms: self.clock.current_ms(),
                });
                drained += 1;
            } else {
                remaining.push(task);
            }
        }
        self.cleanup_outbox = remaining;
        drained
    }

    /// Revoke an install's authority epoch immediately (Scenario 07, R2).
    pub fn revoke_install_epoch(
        &mut self,
        install_id: &str,
        new_epoch: u64,
        correlation_id: &str,
        executor: &mut FakeExecutor,
    ) {
        self.revoked_epochs.insert(install_id.to_owned(), new_epoch);
        let closed = executor
            .engine
            .leases
            .revoke_below_epoch(install_id, new_epoch);
        for key in &closed {
            executor.engine.cleanup_adapters_for_lease(key);
            if let Some(row) = self.rows.get_mut(key) {
                row.state = HostLeaseState::Released;
            }
        }
        self.audit.push(HostAuditRow {
            correlation_id: correlation_id.to_owned(),
            action: "revoke".to_owned(),
            result_code: "ok".to_owned(),
            at_ms: self.clock.current_ms(),
        });
    }

    /// Check whether an install's authority epoch is still valid.
    #[must_use]
    pub fn is_epoch_valid(&self, install_id: &str, epoch: u64) -> bool {
        self.revoked_epochs
            .get(install_id)
            .is_none_or(|&min_valid| epoch >= min_valid)
    }
}

// ---------------------------------------------------------------------------
// R1: Activation handle without commit/rollback + transactional rollback on error/panic
// ---------------------------------------------------------------------------

/// Handle passed to an extension activation hook.
///
/// Intentionally exposes ONLY staged registration writes — it has NO `commit`
/// and NO `rollback` methods (Regression R1, Contract §6.4).
pub struct ActivationHandle<'a> {
    staged_rows: &'a mut Vec<String>,
}

impl ActivationHandle<'_> {
    /// Stage one registration row inside the host-owned transaction.
    pub fn stage_registration(&mut self, id: impl Into<String>) {
        self.staged_rows.push(id.into());
    }
}

/// Host-owned activation runner guaranteeing all staged rows roll back on error or panic (R1).
#[derive(Debug, Default)]
pub struct ActivationStore {
    committed_rows: Vec<String>,
}

impl ActivationStore {
    /// Committed row count (for before/after equality checks).
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.committed_rows.len()
    }

    /// Run `hook` inside a host-owned transaction. Any error or panic discards all staged writes.
    pub fn run_activation<F>(&mut self, hook: F) -> Result<(), String>
    where
        F: FnOnce(&mut ActivationHandle<'_>) -> Result<(), String> + std::panic::UnwindSafe,
    {
        let mut staged = Vec::new();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut handle = ActivationHandle {
                staged_rows: &mut staged,
            };
            hook(&mut handle)
        }));
        match outcome {
            Ok(Ok(())) => {
                self.committed_rows.extend(staged);
                Ok(())
            }
            Ok(Err(err)) => Err(err),
            Err(_) => Err("activation_panicked".to_owned()),
        }
    }
}

// ---------------------------------------------------------------------------
// R2: Delegation revocation cancels pending issuance before any credential leaves host
// ---------------------------------------------------------------------------

/// State of a delegated credential/lease issuance (R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueState {
    /// Issuance started, awaiting confirmation.
    Pending,
    /// Confirmed and credential emitted.
    Issued,
    /// Revoked prior to confirmation; 0 credentials emitted.
    Revoked,
}

/// Host-side delegation issuance tracker proving R2.
pub struct DelegationIssuer {
    clock: FakeClock,
    delegations: HashSet<(String, String)>,
    issues: HashMap<String, (String, String, String, IssueState)>,
    /// Count of credentials that ever left the host.
    pub credentials_emitted: usize,
    /// Audit trail (correlated by `correlation_id`).
    pub audit: Vec<HostAuditRow>,
}

impl DelegationIssuer {
    /// Create a delegation issuer.
    #[must_use]
    pub fn new(clock: FakeClock) -> Self {
        Self {
            clock,
            delegations: HashSet::new(),
            issues: HashMap::new(),
            credentials_emitted: 0,
            audit: Vec::new(),
        }
    }

    /// Record delegation from `from` to `to`.
    pub fn delegate(&mut self, from: impl Into<String>, to: impl Into<String>) {
        self.delegations.insert((from.into(), to.into()));
    }

    /// Begin a credential/lease issue under delegation `(from, to)`.
    pub fn start_issue(
        &mut self,
        issue_id: impl Into<String>,
        from: &str,
        to: &str,
        correlation_id: impl Into<String>,
    ) -> Result<(), ExecutorErrorCode> {
        if !self.delegations.contains(&(from.to_owned(), to.to_owned())) {
            return Err(ExecutorErrorCode::PermissionDenied);
        }
        self.issues.insert(
            issue_id.into(),
            (
                from.to_owned(),
                to.to_owned(),
                correlation_id.into(),
                IssueState::Pending,
            ),
        );
        Ok(())
    }

    /// Revoke delegation `(from, to)`, cancelling every pending issue under it with
    /// the same `correlation_id` before any credential can leave the host.
    pub fn revoke_delegation(&mut self, from: &str, to: &str, correlation_id: &str) {
        self.delegations.remove(&(from.to_owned(), to.to_owned()));
        self.audit.push(HostAuditRow {
            correlation_id: correlation_id.to_owned(),
            action: "revoke".to_owned(),
            result_code: "ok".to_owned(),
            at_ms: self.clock.current_ms(),
        });
        for (f, t, _, state) in self.issues.values_mut() {
            if f == from && t == to && *state == IssueState::Pending {
                *state = IssueState::Revoked;
                self.audit.push(HostAuditRow {
                    correlation_id: correlation_id.to_owned(),
                    action: "cancel".to_owned(),
                    result_code: "revoked".to_owned(),
                    at_ms: self.clock.current_ms(),
                });
            }
        }
    }

    /// Confirm an issue; refused if revoked or delegation removed.
    pub fn confirm_issue(&mut self, issue_id: &str) -> Result<String, ExecutorErrorCode> {
        let Some((from, to, _, state)) = self.issues.get_mut(issue_id) else {
            return Err(ExecutorErrorCode::LeaseStale);
        };
        if *state != IssueState::Pending || !self.delegations.contains(&(from.clone(), to.clone()))
        {
            *state = IssueState::Revoked;
            return Err(ExecutorErrorCode::PermissionRevoked);
        }
        *state = IssueState::Issued;
        self.credentials_emitted += 1;
        Ok(format!("cred-{issue_id}"))
    }

    /// Inspect issue state.
    #[must_use]
    pub fn issue_state(&self, issue_id: &str) -> Option<IssueState> {
        self.issues.get(issue_id).map(|(_, _, _, s)| *s)
    }
}

/// Deterministic SHA-256 hex digest helper (no secrets stored).
#[must_use]
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// Thread-safe handle wrapper for async tests spawning concurrent tasks.
pub type SharedFakeExecutor = Arc<Mutex<FakeExecutor>>;
