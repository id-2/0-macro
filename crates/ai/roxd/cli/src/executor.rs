//! `roxd` local lease manager and executor adapter dispatch engine.
//!
//! Enforces every runtime-side lease invariant:
//! - Local TTL expiry evaluated via an injected [`Clock`] (zero sleeps/polling):
//!   active leases self-close at `local_expires_at_ms` even while disconnected
//!   from the host (Scenario 04).
//! - Never re-opens a closed/expired/stopped lease on reconnect: every closed
//!   `(lease_id, generation)` is recorded in an immutable tombstone set, and
//!   reconnect pushes an unsolicited `LeaseInventoryPush` with only still-live leases.
//! - Stale stop cannot cancel a new lease generation: `LeaseStop` matches strictly
//!   by `(lease_id, generation)`, never by owner, profile, session, or port (R5).
//! - Late apply after stop has zero effect and returns `lease_stale` (R3).
//! - Exclusive resource conflict refuses a second lease with `resource_busy` (Scenario 01).
//! - Per-install live lease quota isolates noisy neighbours with `quota_exceeded` (Scenario 11).

pub mod browser;
pub mod desktop_cua;
pub mod files;
pub mod provider_cli;
pub mod ssh_env;
pub mod terminal;
pub mod worktree;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use agent_runtime_protocol_core::schema::executor::{
    ExecutorCapabilities, ExecutorErrorCode, ExecutorEvent, ExecutorEventPayload,
    ExecutorLeaseScope, ExecutorRequest, ExecutorRequestPayload, ExecutorResponse,
    ExecutorResponsePayload, InstanceProof, LeaseChannelAddress, LeaseInventoryEntry, LeaseKey,
    MAX_LEASE_TTL_SECONDS,
};

use self::browser::{BrowserAdapter, BrowserBackend, InMemoryBrowserBackend};
use self::desktop_cua::{DesktopCuaAdapter, DesktopWindowBackend, InMemoryDesktopWindowBackend};
use self::files::FilesAdapter;
use self::provider_cli::{
    CliProcessRunner, LocalCliProcessRunner, ProviderCliAdapter, ProviderCliConfig,
};
use self::ssh_env::{InMemorySshBackend, SshBackend, SshEnvAdapter};
use self::terminal::{InMemoryTerminalBackend, TerminalAdapter, TerminalBackend, TerminalConfig};
use self::worktree::{GitWorktreeRunner, RealGitWorktreeRunner, SharedWorktreeProvider};

/// Default per-install maximum concurrent live leases (matches P4 `LeaseLimits::DEFAULT`).
pub const DEFAULT_MAX_LIVE_LEASES_PER_INSTALL: usize = 5;

/// Deterministic clock port so tests drive time without sleeps or polling.
pub trait Clock: Send + Sync {
    /// Current timestamp in milliseconds since UNIX epoch.
    fn now_ms(&self) -> u64;
}

/// Production wall clock backed by [`SystemTime::now`].
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }
}

/// Current state of a lease tracked locally by `roxd`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalLeaseState {
    /// Lease is active and within its local TTL.
    Active,
    /// Lease has been closed (stopped, revoked, or expired locally) and can never reopen.
    Closed {
        /// Reason code (`"stopped"`, `"revoked"`, `"ttl_expired"`, `"disconnect_ttl_expired"`).
        reason: String,
        /// Local timestamp when the lease closed.
        closed_at_ms: u64,
    },
}

/// One local lease record inside `roxd`.
#[derive(Debug, Clone)]
pub struct LocalLease {
    /// Fence key `(lease_id, generation)`.
    pub key: LeaseKey,
    /// Last channel address used when opening this lease.
    pub channel: LeaseChannelAddress,
    /// Owner profile identifier.
    pub profile_id: String,
    /// Owner install identifier (new install id on reinstall; R4).
    pub install_id: String,
    /// Authority epoch at open time.
    pub authority_epoch: u64,
    /// Resource kind (`"fs-root"`, `"terminal"`, `"worktree"`, etc.).
    pub resource_kind: String,
    /// Canonical resource key.
    pub resource_key: String,
    /// Whether `(resource_kind, resource_key)` is exclusive on this runtime.
    pub exclusive: bool,
    /// Local defense-in-depth scope checked by every adapter.
    pub scope: ExecutorLeaseScope,
    /// Non-secret instance proof reported in `LeaseInventory`.
    pub instance: InstanceProof,
    /// Local open timestamp (ms).
    pub opened_at_ms: u64,
    /// Hard local expiry timestamp (ms).
    pub local_expires_at_ms: u64,
    /// Current state.
    pub state: LocalLeaseState,
}

/// Read-only snapshot exposed over the debug socket for independent test observation
/// (Scenario 04: read executor access table while disconnected from host).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugLeaseSnapshot {
    /// Runtime boot id.
    pub boot_id: String,
    /// Whether the link to the host is currently marked connected.
    pub link_connected: bool,
    /// Currently active leases.
    pub active_leases: Vec<LeaseKey>,
    /// Closed/expired/stopped leases that can never reopen.
    pub closed_leases: Vec<(LeaseKey, String)>,
}

/// Local lease table enforcing TTL expiry, exclusivity, tombstones, and per-install quotas.
pub struct LocalLeaseManager {
    boot_id: String,
    clock: Arc<dyn Clock>,
    max_live_leases_per_install: usize,
    link_connected: bool,
    leases: HashMap<LeaseKey, LocalLease>,
    /// Closed/stopped/expired keys that may NEVER reopen (R3, R5, Scenario 04).
    tombstones: HashMap<LeaseKey, String>,
    /// Revoked `(install_id, min_valid_authority_epoch)` watermarks (Scenario 07, R4).
    revoked_epochs: HashMap<String, u64>,
    /// Removed installs whose leases/tokens stay permanently dead (R4).
    removed_installs: HashSet<String>,
    /// Request-id idempotency cache (`request_id -> ExecutorResponse`).
    idempotency: HashMap<String, ExecutorResponse>,
}

impl LocalLeaseManager {
    /// Create a new local lease manager.
    #[must_use]
    pub fn new(boot_id: impl Into<String>, clock: Arc<dyn Clock>) -> Self {
        Self {
            boot_id: boot_id.into(),
            clock,
            max_live_leases_per_install: DEFAULT_MAX_LIVE_LEASES_PER_INSTALL,
            link_connected: true,
            leases: HashMap::new(),
            tombstones: HashMap::new(),
            revoked_epochs: HashMap::new(),
            removed_installs: HashSet::new(),
            idempotency: HashMap::new(),
        }
    }

    /// Override per-install concurrent live lease limit (for Scenario 11 tests).
    #[must_use]
    pub fn with_max_live_leases_per_install(mut self, limit: usize) -> Self {
        self.max_live_leases_per_install = limit;
        self
    }

    /// Runtime process boot identifier.
    #[must_use]
    pub fn boot_id(&self) -> &str {
        &self.boot_id
    }

    /// Whether the link is currently connected.
    #[must_use]
    pub fn is_link_connected(&self) -> bool {
        self.link_connected
    }

    /// Mark an install removed so none of its old leases or tokens may ever revive (R4).
    pub fn mark_install_removed(&mut self, install_id: &str) -> Vec<LeaseKey> {
        self.removed_installs.insert(install_id.to_owned());
        let now = self.clock.now_ms();
        let mut closed = Vec::new();
        for (key, lease) in &mut self.leases {
            if lease.install_id == install_id && matches!(lease.state, LocalLeaseState::Active) {
                lease.state = LocalLeaseState::Closed {
                    reason: "install_removed".to_owned(),
                    closed_at_ms: now,
                };
                self.tombstones
                    .insert(key.clone(), "install_removed".to_owned());
                closed.push(key.clone());
            }
        }
        closed
    }

    /// Record an authority epoch revocation for `install_id`, closing all active
    /// leases whose `authority_epoch < new_epoch` immediately (Scenario 07).
    pub fn revoke_below_epoch(&mut self, install_id: &str, new_epoch: u64) -> Vec<LeaseKey> {
        let entry = self
            .revoked_epochs
            .entry(install_id.to_owned())
            .or_insert(0);
        if new_epoch > *entry {
            *entry = new_epoch;
        }
        let now = self.clock.now_ms();
        let mut closed = Vec::new();
        for (key, lease) in &mut self.leases {
            if lease.install_id == install_id
                && lease.authority_epoch < new_epoch
                && matches!(lease.state, LocalLeaseState::Active)
            {
                lease.state = LocalLeaseState::Closed {
                    reason: "permission_revoked".to_owned(),
                    closed_at_ms: now,
                };
                self.tombstones
                    .insert(key.clone(), "permission_revoked".to_owned());
                closed.push(key.clone());
            }
        }
        closed
    }

    /// Mark the host WebSocket link disconnected and sweep any locally expired leases.
    pub fn on_disconnect(&mut self) -> Vec<(LeaseChannelAddress, LeaseKey, String)> {
        self.link_connected = false;
        self.sweep_expired()
    }

    /// Mark the host WebSocket link reconnected, sweep expired leases first (NEVER
    /// reopening any closed or expired lease), and return an unsolicited
    /// [`ExecutorEventPayload::LeaseInventoryPush`] for the new connection.
    pub fn on_reconnect(
        &mut self,
        harness_id: &str,
        new_runtime_connection_id: &str,
    ) -> (Vec<(LeaseChannelAddress, LeaseKey, String)>, ExecutorEvent) {
        self.link_connected = true;
        let expired = self.sweep_expired();
        let inventory = self.live_inventory();
        let event = ExecutorEvent {
            channel: LeaseChannelAddress::new(
                "00000000-0000-0000-0000-000000000000",
                0,
                harness_id,
                new_runtime_connection_id,
            ),
            seq: 0,
            payload: ExecutorEventPayload::LeaseInventoryPush {
                boot_id: self.boot_id.clone(),
                leases: inventory,
            },
        };
        (expired, event)
    }

    /// Close every active lease whose local TTL has elapsed (works with zero host contact).
    pub fn sweep_expired(&mut self) -> Vec<(LeaseChannelAddress, LeaseKey, String)> {
        let now = self.clock.now_ms();
        let reason = if self.link_connected {
            "ttl_expired"
        } else {
            "disconnect_ttl_expired"
        };
        let mut expired = Vec::new();
        for (key, lease) in &mut self.leases {
            if matches!(lease.state, LocalLeaseState::Active) && now >= lease.local_expires_at_ms {
                lease.state = LocalLeaseState::Closed {
                    reason: reason.to_owned(),
                    closed_at_ms: now,
                };
                self.tombstones.insert(key.clone(), reason.to_owned());
                expired.push((lease.channel.clone(), key.clone(), reason.to_owned()));
            }
        }
        expired
    }

    /// Open a local lease after checking tombstones, exclusivity, install status, and quota.
    #[allow(clippy::too_many_arguments)]
    pub fn open_lease(
        &mut self,
        channel: &LeaseChannelAddress,
        profile_id: String,
        install_id: String,
        authority_epoch: u64,
        resource_kind: String,
        resource_key: String,
        exclusive: bool,
        ttl_seconds: u64,
        scope: ExecutorLeaseScope,
        instance: InstanceProof,
    ) -> Result<&LocalLease, (ExecutorErrorCode, String)> {
        self.sweep_expired();

        if ttl_seconds == 0 || ttl_seconds > MAX_LEASE_TTL_SECONDS {
            return Err((
                ExecutorErrorCode::InvalidInput,
                format!("ttl_seconds must be in 1..={MAX_LEASE_TTL_SECONDS}"),
            ));
        }
        if self.removed_installs.contains(&install_id) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "install was removed; old install id cannot open new leases".to_owned(),
            ));
        }
        if let Some(&min_epoch) = self.revoked_epochs.get(&install_id)
            && authority_epoch < min_epoch
        {
            return Err((
                ExecutorErrorCode::PermissionRevoked,
                "authority epoch has been revoked".to_owned(),
            ));
        }

        let key = channel.lease_key();
        // R3 & Scenario 04: a stopped/expired lease NEVER re-opens.
        if let Some(reason) = self.tombstones.get(&key) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                format!("lease key already closed ({reason})"),
            ));
        }
        if self.leases.contains_key(&key) {
            return Err((
                ExecutorErrorCode::ResourceBusy,
                "lease key already active".to_owned(),
            ));
        }

        // Scenario 01: exclusive resource lock on `(resource_kind, resource_key)`.
        if exclusive {
            let conflict = self.leases.values().any(|existing| {
                matches!(existing.state, LocalLeaseState::Active)
                    && existing.exclusive
                    && existing.resource_kind == resource_kind
                    && existing.resource_key == resource_key
            });
            if conflict {
                return Err((
                    ExecutorErrorCode::ResourceBusy,
                    format!(
                        "exclusive resource '{resource_kind}:{resource_key}' is already leased"
                    ),
                ));
            }
        }

        // Scenario 11: per-install live lease quota (isolated from neighbours).
        let live_for_install = self
            .leases
            .values()
            .filter(|l| l.install_id == install_id && matches!(l.state, LocalLeaseState::Active))
            .count();
        if live_for_install >= self.max_live_leases_per_install {
            return Err((
                ExecutorErrorCode::QuotaExceeded,
                format!(
                    "install '{install_id}' reached max concurrent leases ({})",
                    self.max_live_leases_per_install
                ),
            ));
        }

        let now = self.clock.now_ms();
        let local_expires_at_ms = now.saturating_add(ttl_seconds.saturating_mul(1_000));
        let lease = LocalLease {
            key: key.clone(),
            channel: channel.clone(),
            profile_id,
            install_id,
            authority_epoch,
            resource_kind,
            resource_key,
            exclusive,
            scope,
            instance,
            opened_at_ms: now,
            local_expires_at_ms,
            state: LocalLeaseState::Active,
        };
        self.leases.insert(key.clone(), lease);
        Ok(self.leases.get(&key).expect("just inserted"))
    }

    /// Stop a lease matched STRICTLY by `(lease_id, generation)` (R3, R5).
    ///
    /// Even if the lease was never opened yet (e.g., stop races ahead of apply),
    /// its key is added to `tombstones` so a delayed apply has zero effect (R3).
    /// Other leases of the same owner or resource are never touched (R5).
    pub fn stop_lease(&mut self, key: &LeaseKey, reason: &str) -> bool {
        self.sweep_expired();
        let now = self.clock.now_ms();
        self.tombstones
            .entry(key.clone())
            .or_insert_with(|| reason.to_owned());

        if let Some(lease) = self.leases.get_mut(key)
            && matches!(lease.state, LocalLeaseState::Active)
        {
            lease.state = LocalLeaseState::Closed {
                reason: reason.to_owned(),
                closed_at_ms: now,
            };
            return true;
        }
        false
    }

    /// Verify that `key` is currently `Active` and neither expired nor revoked.
    pub fn require_active(
        &mut self,
        key: &LeaseKey,
    ) -> Result<&LocalLease, (ExecutorErrorCode, String)> {
        self.sweep_expired();
        if let Some(reason) = self.tombstones.get(key) {
            let code = if reason == "permission_revoked" {
                ExecutorErrorCode::PermissionRevoked
            } else {
                ExecutorErrorCode::LeaseStale
            };
            return Err((code, format!("lease closed ({reason})")));
        }
        let lease = self.leases.get(key).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "unknown lease key".to_owned(),
            )
        })?;
        if self.removed_installs.contains(&lease.install_id) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "lease install has been removed".to_owned(),
            ));
        }
        if let Some(&min_epoch) = self.revoked_epochs.get(&lease.install_id)
            && lease.authority_epoch < min_epoch
        {
            return Err((
                ExecutorErrorCode::PermissionRevoked,
                "lease authority epoch has been revoked".to_owned(),
            ));
        }
        if !matches!(lease.state, LocalLeaseState::Active) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "lease is not active".to_owned(),
            ));
        }
        Ok(lease)
    }

    /// Snapshot of currently live leases for `LeaseInventory` / `LeaseInventoryPush`.
    #[must_use]
    pub fn live_inventory(&self) -> Vec<LeaseInventoryEntry> {
        let mut entries: Vec<LeaseInventoryEntry> = self
            .leases
            .values()
            .filter(|l| matches!(l.state, LocalLeaseState::Active))
            .map(|l| LeaseInventoryEntry {
                lease_id: l.key.lease_id.clone(),
                generation: l.key.generation,
                install_id: l.install_id.clone(),
                profile_id: l.profile_id.clone(),
                resource_kind: l.resource_kind.clone(),
                resource_key: l.resource_key.clone(),
                instance: l.instance.clone(),
                local_expires_at_ms: l.local_expires_at_ms,
            })
            .collect();
        entries.sort_by(|a, b| {
            a.lease_id
                .cmp(&b.lease_id)
                .then_with(|| a.generation.cmp(&b.generation))
        });
        entries
    }

    /// Independent debug snapshot of both active and closed leases (Scenario 04).
    #[must_use]
    pub fn debug_snapshot(&self) -> DebugLeaseSnapshot {
        let mut active_leases: Vec<LeaseKey> = self
            .leases
            .values()
            .filter(|l| matches!(l.state, LocalLeaseState::Active))
            .map(|l| l.key.clone())
            .collect();
        active_leases.sort();

        let mut closed_leases: Vec<(LeaseKey, String)> = self
            .tombstones
            .iter()
            .map(|(k, r)| (k.clone(), r.clone()))
            .collect();
        closed_leases.sort_by(|a, b| a.0.cmp(&b.0));

        DebugLeaseSnapshot {
            boot_id: self.boot_id.clone(),
            link_connected: self.link_connected,
            active_leases,
            closed_leases,
        }
    }

    fn cached_response(&self, request_id: &str) -> Option<&ExecutorResponse> {
        self.idempotency.get(request_id)
    }

    fn remember_response(&mut self, request_id: String, response: ExecutorResponse) {
        self.idempotency.insert(request_id, response);
    }
}

/// Complete `roxd` executor engine composing the lease manager and all 7 adapters.
pub struct ExecutorEngine<
    TB: TerminalBackend = InMemoryTerminalBackend,
    WR: GitWorktreeRunner = RealGitWorktreeRunner,
    CR: CliProcessRunner = LocalCliProcessRunner,
    BB: BrowserBackend = InMemoryBrowserBackend,
    SB: SshBackend = InMemorySshBackend,
    DB: DesktopWindowBackend = InMemoryDesktopWindowBackend,
> {
    /// Negotiated capabilities advertised by this runtime.
    pub capabilities: ExecutorCapabilities,
    /// Local lease table & TTL manager.
    pub leases: LocalLeaseManager,
    /// Base machine environment (sanitized before launching provider CLIs).
    pub host_env: BTreeMap<String, String>,
    /// Filesystem adapter (`files`).
    pub files: FilesAdapter,
    /// Terminal adapter (`terminal`).
    pub terminal: TerminalAdapter<TB>,
    /// Shared Git worktree provider (`worktree`).
    pub worktree: SharedWorktreeProvider<WR>,
    /// Allowlisted provider CLI adapter (`provider-cli`).
    pub provider_cli: ProviderCliAdapter<CR>,
    /// Controlled browser adapter (`browser`).
    pub browser: BrowserAdapter<BB>,
    /// SSH environment adapter (`ssh-env`).
    pub ssh_env: SshEnvAdapter<SB>,
    /// Scoped desktop CUA adapter (`desktop-cua`).
    pub desktop_cua: DesktopCuaAdapter<DB>,
}

impl<TB, WR, CR, BB, SB, DB> ExecutorEngine<TB, WR, CR, BB, SB, DB>
where
    TB: TerminalBackend,
    WR: GitWorktreeRunner,
    CR: CliProcessRunner,
    BB: BrowserBackend,
    SB: SshBackend,
    DB: DesktopWindowBackend,
{
    /// Construct an executor engine with explicit capabilities, clock, and backends.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        boot_id: impl Into<String>,
        capabilities: ExecutorCapabilities,
        clock: Arc<dyn Clock>,
        terminal_config: TerminalConfig,
        terminal_backend: TB,
        worktree_runner: WR,
        cli_config: ProviderCliConfig,
        cli_runner: CR,
        browser_backend: BB,
        ssh_backend: SB,
        desktop_backend: DB,
    ) -> Self {
        Self {
            capabilities,
            leases: LocalLeaseManager::new(boot_id, clock),
            host_env: BTreeMap::new(),
            files: FilesAdapter::new(),
            terminal: TerminalAdapter::new(terminal_config, terminal_backend),
            worktree: SharedWorktreeProvider::new(worktree_runner),
            provider_cli: ProviderCliAdapter::new(cli_config, cli_runner),
            browser: BrowserAdapter::new(browser_backend),
            ssh_env: SshEnvAdapter::new(ssh_backend),
            desktop_cua: DesktopCuaAdapter::new(desktop_backend),
        }
    }
}

impl ExecutorEngine {
    /// Construct the engine the daemon runs. Its capabilities are what the
    /// daemon advertises when it dials. Terminal, SSH, browser and desktop have
    /// in-memory backends here and the provider CLI has no binaries configured,
    /// so [`ExecutorCapabilities::default_roxd`] leaves them out.
    #[must_use]
    pub fn with_defaults(boot_id: impl Into<String>) -> Self {
        Self::new(
            boot_id,
            ExecutorCapabilities::default_roxd(),
            Arc::new(SystemClock),
            TerminalConfig::default(),
            InMemoryTerminalBackend::default(),
            RealGitWorktreeRunner,
            ProviderCliConfig::default(),
            LocalCliProcessRunner,
            InMemoryBrowserBackend::default(),
            InMemorySshBackend::default(),
            InMemoryDesktopWindowBackend::default(),
        )
    }
}

impl<TB, WR, CR, BB, SB, DB> ExecutorEngine<TB, WR, CR, BB, SB, DB>
where
    TB: TerminalBackend,
    WR: GitWorktreeRunner,
    CR: CliProcessRunner,
    BB: BrowserBackend,
    SB: SshBackend,
    DB: DesktopWindowBackend,
{
    /// Clean up all adapter resources held by `key`.
    pub fn cleanup_adapters_for_lease(&mut self, key: &LeaseKey) {
        self.files.cleanup_lease(key);
        self.terminal.cleanup_lease(key);
        let _ = self.worktree.cleanup_lease(key);
        self.provider_cli.cleanup_lease(key);
        self.browser.cleanup_lease(key);
        self.ssh_env.cleanup_lease(key);
        self.desktop_cua.cleanup_lease(key);
    }

    /// Sweep locally expired leases and clean up every adapter holding them.
    pub fn sweep_expired_and_cleanup(&mut self) -> Vec<ExecutorEvent> {
        let expired = self.leases.sweep_expired();
        let mut events = Vec::new();
        for (channel, key, reason) in expired {
            self.cleanup_adapters_for_lease(&key);
            events.push(ExecutorEvent {
                channel,
                seq: 0,
                payload: ExecutorEventPayload::LeaseExpiredLocally { reason },
            });
        }
        events
    }

    /// Handle transport disconnect: mark link disconnected and sweep expired leases.
    pub fn on_disconnect(&mut self) -> Vec<ExecutorEvent> {
        let expired = self.leases.on_disconnect();
        let mut events = Vec::new();
        for (channel, key, reason) in expired {
            self.cleanup_adapters_for_lease(&key);
            events.push(ExecutorEvent {
                channel,
                seq: 0,
                payload: ExecutorEventPayload::LeaseExpiredLocally { reason },
            });
        }
        events
    }

    /// Handle transport reconnect: sweep expired leases (never reopen closed ones)
    /// and return unsolicited `LeaseInventoryPush` plus any expiry events.
    pub fn on_reconnect(
        &mut self,
        harness_id: &str,
        new_runtime_connection_id: &str,
    ) -> Vec<ExecutorEvent> {
        let (expired, push_event) = self
            .leases
            .on_reconnect(harness_id, new_runtime_connection_id);
        let mut events = Vec::new();
        for (channel, key, reason) in expired {
            self.cleanup_adapters_for_lease(&key);
            events.push(ExecutorEvent {
                channel,
                seq: 0,
                payload: ExecutorEventPayload::LeaseExpiredLocally { reason },
            });
        }
        events.push(push_event);
        events
    }

    /// Handle one [`ExecutorRequest`], returning the correlated [`ExecutorResponse`]
    /// and any asynchronous [`ExecutorEvent`]s generated.
    pub fn handle_request(
        &mut self,
        request: ExecutorRequest,
    ) -> (ExecutorResponse, Vec<ExecutorEvent>) {
        // Idempotency replay for retried requests (except inventory queries).
        if !matches!(
            request.payload,
            ExecutorRequestPayload::LeaseInventoryRequest
        ) && let Some(cached) = self.leases.cached_response(&request.request_id)
        {
            return (cached.clone(), Vec::new());
        }

        // Sweep any elapsed TTLs before servicing the call.
        let mut events = self.sweep_expired_and_cleanup();

        // Capability gate: refuse payloads this runtime did not advertise.
        if !self.capabilities.supports_payload(&request.payload) {
            let response = reject(
                request.request_id.clone(),
                request.channel,
                ExecutorErrorCode::ExecutorUnavailable,
                "runtime does not advertise this executor capability",
            );
            return (response, events);
        }

        let channel = request.channel.clone();
        let lease_key = channel.lease_key();
        let request_id = request.request_id.clone();

        let payload = match request.payload {
            ExecutorRequestPayload::LeaseOpen {
                profile_id,
                install_id,
                authority_epoch,
                resource_kind,
                resource_key,
                exclusive,
                ttl_seconds,
                scope,
            } => {
                let instance = derive_initial_instance(&scope, &resource_key);
                match self.leases.open_lease(
                    &channel,
                    profile_id,
                    install_id,
                    authority_epoch,
                    resource_kind,
                    resource_key,
                    exclusive,
                    ttl_seconds,
                    scope,
                    instance.clone(),
                ) {
                    Ok(opened) => {
                        let local_expires_at_ms = opened.local_expires_at_ms;
                        ExecutorResponsePayload::LeaseOpened {
                            boot_id: self.leases.boot_id().to_owned(),
                            instance,
                            local_expires_at_ms,
                        }
                    }
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::LeaseStop { reason } => {
                let released = self.leases.stop_lease(&lease_key, &reason);
                if released {
                    self.cleanup_adapters_for_lease(&lease_key);
                }
                ExecutorResponsePayload::LeaseStopped { released }
            }
            ExecutorRequestPayload::LeaseInventoryRequest => {
                ExecutorResponsePayload::LeaseInventory {
                    boot_id: self.leases.boot_id().to_owned(),
                    leases: self.leases.live_inventory(),
                }
            }
            ExecutorRequestPayload::Files(fs_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::PathPrefix { prefix } => {
                            match self.files.execute(&lease_key, Path::new(&prefix), fs_req) {
                                Ok(resp) => ExecutorResponsePayload::Files(resp),
                                Err((code, detail)) => {
                                    ExecutorResponsePayload::Rejected { code, detail }
                                }
                            }
                        }
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not PathPrefix".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::Terminal(term_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::MachineTool { tool, cwd_prefix } if tool == "shell" => {
                            match self.terminal.execute(
                                &channel,
                                &lease.profile_id,
                                Path::new(&cwd_prefix),
                                term_req,
                            ) {
                                Ok((resp, mut evts)) => {
                                    events.append(&mut evts);
                                    ExecutorResponsePayload::Terminal(resp)
                                }
                                Err((code, detail)) => {
                                    ExecutorResponsePayload::Rejected { code, detail }
                                }
                            }
                        }
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not MachineTool(shell)".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::Worktree(wt_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::PathPrefix { prefix } => {
                            match self
                                .worktree
                                .execute(&lease_key, Path::new(&prefix), wt_req)
                            {
                                Ok(resp) => ExecutorResponsePayload::Worktree(resp),
                                Err((code, detail)) => {
                                    ExecutorResponsePayload::Rejected { code, detail }
                                }
                            }
                        }
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not PathPrefix for worktree".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::ProviderCli(cli_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::MachineTool { tool, cwd_prefix } => {
                            match self.provider_cli.execute(
                                &channel,
                                &tool,
                                Path::new(&cwd_prefix),
                                &self.host_env,
                                cli_req,
                            ) {
                                Ok((resp, mut evts)) => {
                                    events.append(&mut evts);
                                    ExecutorResponsePayload::ProviderCli(resp)
                                }
                                Err((code, detail)) => {
                                    ExecutorResponsePayload::Rejected { code, detail }
                                }
                            }
                        }
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not MachineTool".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::Browser(browser_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::BrowserOrigins { allowed_origins } => {
                            match self
                                .browser
                                .execute(&channel, &allowed_origins, browser_req)
                            {
                                Ok((resp, mut evts)) => {
                                    events.append(&mut evts);
                                    ExecutorResponsePayload::Browser(resp)
                                }
                                Err((code, detail)) => {
                                    ExecutorResponsePayload::Rejected { code, detail }
                                }
                            }
                        }
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not BrowserOrigins".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::SshEnv(ssh_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::SshTarget {
                            host_alias,
                            remote_cwd_prefix,
                            expected_instance_key_sha256,
                        } => match self.ssh_env.execute(
                            &channel,
                            &host_alias,
                            &remote_cwd_prefix,
                            &expected_instance_key_sha256,
                            ssh_req,
                        ) {
                            Ok((resp, mut evts)) => {
                                events.append(&mut evts);
                                ExecutorResponsePayload::SshEnv(resp)
                            }
                            Err((code, detail)) => {
                                ExecutorResponsePayload::Rejected { code, detail }
                            }
                        },
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not SshTarget".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
            ExecutorRequestPayload::DesktopCua(cua_req) => {
                match self.leases.require_active(&lease_key).cloned() {
                    Ok(lease) => match lease.scope {
                        ExecutorLeaseScope::SelectedWindow {
                            window_id,
                            app_bundle_id,
                        } => match self.desktop_cua.execute(
                            &channel,
                            &window_id,
                            &app_bundle_id,
                            cua_req,
                        ) {
                            Ok((resp, mut evts)) => {
                                events.append(&mut evts);
                                ExecutorResponsePayload::DesktopCua(resp)
                            }
                            Err((code, detail)) => {
                                ExecutorResponsePayload::Rejected { code, detail }
                            }
                        },
                        _ => ExecutorResponsePayload::Rejected {
                            code: ExecutorErrorCode::PermissionDenied,
                            detail: "lease scope is not SelectedWindow".to_owned(),
                        },
                    },
                    Err((code, detail)) => ExecutorResponsePayload::Rejected { code, detail },
                }
            }
        };

        let response = ExecutorResponse {
            request_id: request_id.clone(),
            channel,
            payload,
        };
        if !matches!(
            response.payload,
            ExecutorResponsePayload::LeaseInventory { .. }
        ) {
            self.leases.remember_response(request_id, response.clone());
        }
        (response, events)
    }
}

fn reject(
    request_id: String,
    channel: LeaseChannelAddress,
    code: ExecutorErrorCode,
    detail: &str,
) -> ExecutorResponse {
    ExecutorResponse {
        request_id,
        channel,
        payload: ExecutorResponsePayload::Rejected {
            code,
            detail: detail.to_owned(),
        },
    }
}

fn derive_initial_instance(scope: &ExecutorLeaseScope, resource_key: &str) -> InstanceProof {
    match scope {
        ExecutorLeaseScope::PathPrefix { prefix } => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt as _;
                if let Ok(meta) = std::fs::metadata(prefix) {
                    return InstanceProof::Directory {
                        device: meta.dev(),
                        inode: meta.ino(),
                    };
                }
            }
            InstanceProof::Directory {
                device: 0,
                inode: resource_key.len() as u64,
            }
        }
        ExecutorLeaseScope::MachineTool { .. } => InstanceProof::Process {
            pid: std::process::id(),
            start_time_ms: 0,
        },
        ExecutorLeaseScope::BrowserOrigins { .. } => InstanceProof::BrowserTab {
            tab_id: format!("pending-{resource_key}"),
            instance_key_sha256: "0".repeat(64),
        },
        ExecutorLeaseScope::SshTarget {
            host_alias,
            expected_instance_key_sha256,
            ..
        } => InstanceProof::Endpoint {
            host: host_alias.clone(),
            port: 22,
            instance_key_sha256: expected_instance_key_sha256.clone(),
            tls_fingerprint_sha256: None,
        },
        ExecutorLeaseScope::SelectedWindow {
            window_id,
            app_bundle_id,
        } => InstanceProof::Window {
            window_id: window_id.clone(),
            app_bundle_id: app_bundle_id.clone(),
        },
        ExecutorLeaseScope::EndpointTarget {
            host,
            port,
            expected_instance_key_sha256,
            expected_tls_fingerprint_sha256,
        } => InstanceProof::Endpoint {
            host: host.clone(),
            port: *port,
            instance_key_sha256: expected_instance_key_sha256.clone(),
            tls_fingerprint_sha256: expected_tls_fingerprint_sha256.clone(),
        },
    }
}
