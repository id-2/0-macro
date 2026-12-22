//! Executor gateway bridge connecting the extension lease engine to paired
//! harness runtimes over a transport-neutral [`ExecutorRpcClient`].
//!
//! Wire types here mirror `agent_runtime_protocol_core::schema::executor`
//! identically (`camelCase`, tagged `domain`/`data` envelopes) so `extensions`
//! remains decoupled from the runtime protocol crate while Phase 3 server glue
//! forwards requests directly through `RuntimeRegistry::request_executor`.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use harness_id::HarnessId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::authority::capability::{Capability, CapabilityStatus};
use crate::domain::authority::ids::LeaseId;
use crate::domain::authority::lease::LeaseState;
use crate::domain::authority::model::AuthorityError;
use crate::domain::authority::ports::{
    ExecutorAnswer, ExecutorChannel, Observation, ResourceObserver,
};
use crate::domain::models::ErrorCode;

/// Default RPC timeout for lease control commands sent to a paired runtime.
pub const DEFAULT_EXECUTOR_RPC_TIMEOUT: Duration = Duration::from_secs(15);

/// Negotiation token enabling the base lease control plane.
pub const ACCEPTS_LEASES: &str = "leases";

/// Negotiation token enabling scoped filesystem operations.
pub const ACCEPTS_FILES: &str = "files";

/// Legacy alias accepted alongside [`ACCEPTS_FILES`].
pub const ACCEPTS_FS_ALIAS: &str = "fs";

/// Negotiation token enabling profile-isolated terminal operations.
pub const ACCEPTS_TERMINAL: &str = "terminal";

/// Negotiation token enabling shared Git worktree operations.
pub const ACCEPTS_WORKTREE: &str = "worktree";

/// Negotiation token enabling allowlisted provider CLI operations.
pub const ACCEPTS_PROVIDER_CLI: &str = "provider-cli";

/// Negotiation token enabling controlled browser operations.
pub const ACCEPTS_BROWSER: &str = "browser";

/// Negotiation token enabling SSH remote environment operations.
pub const ACCEPTS_SSH_ENV: &str = "ssh-env";

/// Negotiation token enabling scoped desktop CUA operations.
pub const ACCEPTS_DESKTOP_CUA: &str = "desktop-cua";

/// Closed vocabulary of executor capability tokens advertised in `x-macro-runtime-accepts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutorCapability {
    /// Scoped filesystem reads and writes.
    Files,
    /// Profile-isolated terminal sessions.
    Terminal,
    /// Shared Git worktree management.
    Worktree,
    /// Allowlisted local provider CLIs.
    ProviderCli,
    /// Controlled browser sessions.
    Browser,
    /// SSH remote environment execution.
    SshEnv,
    /// Scoped desktop window control.
    DesktopCua,
}

impl ExecutorCapability {
    /// Wire token advertised in `x-macro-runtime-accepts`.
    #[must_use]
    pub const fn as_tag(self) -> &'static str {
        match self {
            Self::Files => ACCEPTS_FILES,
            Self::Terminal => ACCEPTS_TERMINAL,
            Self::Worktree => ACCEPTS_WORKTREE,
            Self::ProviderCli => ACCEPTS_PROVIDER_CLI,
            Self::Browser => ACCEPTS_BROWSER,
            Self::SshEnv => ACCEPTS_SSH_ENV,
            Self::DesktopCua => ACCEPTS_DESKTOP_CUA,
        }
    }

    /// Parse a trimmed `x-macro-runtime-accepts` token.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            ACCEPTS_FILES | ACCEPTS_FS_ALIAS => Some(Self::Files),
            ACCEPTS_TERMINAL => Some(Self::Terminal),
            ACCEPTS_WORKTREE => Some(Self::Worktree),
            ACCEPTS_PROVIDER_CLI => Some(Self::ProviderCli),
            ACCEPTS_BROWSER => Some(Self::Browser),
            ACCEPTS_SSH_ENV => Some(Self::SshEnv),
            ACCEPTS_DESKTOP_CUA => Some(Self::DesktopCua),
            _ => None,
        }
    }
}

/// Executor capability set advertised by a connected runtime.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorCapabilities {
    /// Base lease control plane (`leases`). Every domain capability requires this flag.
    pub leases: bool,
    /// Scoped filesystem operations (`files` / `fs`).
    pub files: bool,
    /// Profile-isolated terminal sessions (`terminal`).
    pub terminal: bool,
    /// Shared Git worktree provider (`worktree`).
    pub worktree: bool,
    /// Allowlisted provider CLI runner (`provider-cli`).
    pub provider_cli: bool,
    /// Controlled browser sessions (`browser`).
    pub browser: bool,
    /// SSH environment execution (`ssh-env`).
    pub ssh_env: bool,
    /// Scoped desktop CUA window control (`desktop-cua`).
    pub desktop_cua: bool,
}

impl ExecutorCapabilities {
    /// Capability set with every executor token enabled.
    #[must_use]
    pub const fn all() -> Self {
        Self {
            leases: true,
            files: true,
            terminal: true,
            worktree: true,
            provider_cli: true,
            browser: true,
            ssh_env: true,
            desktop_cua: true,
        }
    }

    /// Parse comma-separated header tokens from `x-macro-runtime-accepts`.
    #[must_use]
    pub fn from_header_tokens<'a, I>(tokens: I) -> Self
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut caps = Self::default();
        for token in tokens {
            let trimmed = token.trim();
            if trimmed == ACCEPTS_LEASES {
                caps.leases = true;
                continue;
            }
            if let Some(cap) = ExecutorCapability::from_tag(trimmed) {
                caps.set(cap, true);
            }
        }
        caps
    }

    /// Enable or disable a single capability flag.
    pub fn set(&mut self, capability: ExecutorCapability, enabled: bool) {
        match capability {
            ExecutorCapability::Files => self.files = enabled,
            ExecutorCapability::Terminal => self.terminal = enabled,
            ExecutorCapability::Worktree => self.worktree = enabled,
            ExecutorCapability::ProviderCli => self.provider_cli = enabled,
            ExecutorCapability::Browser => self.browser = enabled,
            ExecutorCapability::SshEnv => self.ssh_env = enabled,
            ExecutorCapability::DesktopCua => self.desktop_cua = enabled,
        }
    }

    /// Whether the runtime advertises `leases` and `capability`.
    #[must_use]
    pub const fn supports(&self, capability: ExecutorCapability) -> bool {
        if !self.leases {
            return false;
        }
        match capability {
            ExecutorCapability::Files => self.files,
            ExecutorCapability::Terminal => self.terminal,
            ExecutorCapability::Worktree => self.worktree,
            ExecutorCapability::ProviderCli => self.provider_cli,
            ExecutorCapability::Browser => self.browser,
            ExecutorCapability::SshEnv => self.ssh_env,
            ExecutorCapability::DesktopCua => self.desktop_cua,
        }
    }
}

/// Closed set of executor error codes mirroring `agent_runtime_protocol_core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutorErrorCode {
    /// Operation denied by scope or deny-list.
    PermissionDenied,
    /// Grant was revoked before or during execution.
    PermissionRevoked,
    /// Quota exceeded.
    QuotaExceeded,
    /// Install or adapter deactivated.
    Deactivated,
    /// Remote host or service unavailable.
    HostUnavailable,
    /// Resource busy or stale revision.
    ResourceBusy,
    /// Instance identity could not be verified.
    InstanceUnverifiable,
    /// Lease id or generation is stale, closed, or unknown.
    LeaseStale,
    /// Runtime lacks required capability or binary.
    ExecutorUnavailable,
    /// Malformed request parameters.
    InvalidInput,
}

/// Session-independent routing address for an executor lease request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaseChannelAddress {
    /// Durable lease identifier (UUIDv7 string).
    pub lease_id: String,
    /// Monotonic lease generation counter.
    pub generation: u64,
    /// Target harness identifier.
    pub harness_id: String,
    /// Live runtime connection identifier, or empty when resolved by the RPC client.
    pub runtime_connection_id: String,
}

impl LeaseChannelAddress {
    /// Construct a lease channel address.
    #[must_use]
    pub fn new(
        lease_id: impl Into<String>,
        generation: u64,
        harness_id: impl Into<String>,
        runtime_connection_id: impl Into<String>,
    ) -> Self {
        Self {
            lease_id: lease_id.into(),
            generation,
            harness_id: harness_id.into(),
            runtime_connection_id: runtime_connection_id.into(),
        }
    }
}

/// Non-secret proof material identifying a concrete runtime resource instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InstanceProof {
    /// A spawned local process.
    #[serde(rename_all = "camelCase")]
    Process {
        /// OS process id.
        pid: u32,
        /// Process start timestamp in milliseconds since UNIX epoch.
        start_time_ms: u64,
    },
    /// A canonical directory or worktree root.
    #[serde(rename_all = "camelCase")]
    Directory {
        /// Filesystem device id.
        device: u64,
        /// Filesystem inode number.
        inode: u64,
    },
    /// A network or SSH endpoint verified by instance key SHA-256.
    #[serde(rename_all = "camelCase")]
    Endpoint {
        /// Target host or loopback address.
        host: String,
        /// Target TCP port.
        port: u16,
        /// SHA-256 hex digest of the public instance key.
        instance_key_sha256: String,
        /// Optional SHA-256 hex digest of the peer TLS certificate.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tls_fingerprint_sha256: Option<String>,
    },
    /// A controlled browser tab instance.
    #[serde(rename_all = "camelCase")]
    BrowserTab {
        /// Runtime-local opaque tab identifier.
        tab_id: String,
        /// SHA-256 hex digest of the browser session instance key.
        instance_key_sha256: String,
    },
    /// A selected desktop window instance.
    #[serde(rename_all = "camelCase")]
    Window {
        /// Runtime-local window identifier.
        window_id: String,
        /// Application bundle or executable identifier.
        app_bundle_id: String,
    },
}

impl InstanceProof {
    /// Decode the 32-byte SHA-256 instance hash when the proof carries one.
    #[must_use]
    pub fn instance_hash(&self) -> Option<[u8; 32]> {
        let hex_digest = match self {
            Self::Endpoint {
                instance_key_sha256,
                ..
            }
            | Self::BrowserTab {
                instance_key_sha256,
                ..
            } => instance_key_sha256.as_str(),
            Self::Process { .. } | Self::Directory { .. } | Self::Window { .. } => return None,
        };
        let bytes = hex::decode(hex_digest).ok()?;
        bytes.try_into().ok()
    }
}

/// One live lease entry returned in `LeaseInventory`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaseInventoryEntry {
    /// Lease identifier.
    pub lease_id: String,
    /// Lease generation.
    pub generation: u64,
    /// Owner install identifier.
    pub install_id: String,
    /// Owner profile identifier.
    pub profile_id: String,
    /// Resource kind.
    pub resource_kind: String,
    /// Canonical resource key.
    pub resource_key: String,
    /// Non-secret instance proof observed locally by the runtime.
    pub instance: InstanceProof,
    /// Local expiry timestamp in milliseconds since UNIX epoch.
    pub local_expires_at_ms: u64,
}

/// Server-to-runtime executor request envelope mirroring the wire schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorRequest {
    /// Idempotency key echoed in [`ExecutorResponse::request_id`].
    pub request_id: String,
    /// Session-independent lease channel address.
    pub channel: LeaseChannelAddress,
    /// Typed request payload.
    pub payload: ExecutorRequestPayload,
}

/// Runtime-to-server executor response envelope mirroring the wire schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorResponse {
    /// Echoed request id.
    pub request_id: String,
    /// Echoed lease channel address.
    pub channel: LeaseChannelAddress,
    /// Typed response payload.
    pub payload: ExecutorResponsePayload,
}

/// Lease control request payloads issued by the extension gateway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "domain", content = "data", rename_all = "camelCase")]
pub enum ExecutorRequestPayload {
    /// Stop and release a lease matched strictly by `(lease_id, generation)`.
    #[serde(rename_all = "camelCase")]
    LeaseStop {
        /// Audit reason code.
        reason: String,
    },
    /// Request the runtime's current live lease inventory.
    LeaseInventoryRequest,
}

/// Lease control response payloads consumed by the extension gateway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "domain", content = "data", rename_all = "camelCase")]
pub enum ExecutorResponsePayload {
    /// Confirmation that `LeaseStop` was processed.
    #[serde(rename_all = "camelCase")]
    LeaseStopped {
        /// Whether a live matching lease was released.
        released: bool,
    },
    /// Snapshot of currently live leases on the runtime.
    #[serde(rename_all = "camelCase")]
    LeaseInventory {
        /// Runtime process boot id.
        boot_id: String,
        /// Live leases.
        leases: Vec<LeaseInventoryEntry>,
    },
    /// Typed refusal from the runtime.
    #[serde(rename_all = "camelCase")]
    Rejected {
        /// Closed error code.
        code: ExecutorErrorCode,
        /// Safe diagnostic detail.
        detail: String,
    },
}

/// Failure returned by [`ExecutorRpcClient::send`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExecutorRpcError {
    /// Target runtime is not connected.
    #[error("executor runtime is unreachable")]
    Unreachable,
    /// Request exceeded the supplied timeout.
    #[error("executor RPC timed out")]
    Timeout,
    /// Target runtime does not advertise the required capability.
    #[error("executor capability is unavailable")]
    CapabilityUnavailable,
    /// Target runtime connection changed before dispatch or response.
    #[error("executor channel is stale")]
    ChannelStale,
    /// Underlying transport error.
    #[error("executor transport error: {0}")]
    Transport(String),
}

/// Transport-neutral RPC client sending executor requests to a paired runtime.
#[async_trait]
pub trait ExecutorRpcClient: Send + Sync {
    /// Send `request` to `machine` and await a correlated response within `timeout`.
    ///
    /// Implementations that hold the live `RuntimeRegistry` fill in
    /// `request.channel.runtime_connection_id` when it is empty.
    async fn send(
        &self,
        machine: HarnessId,
        request: ExecutorRequest,
        timeout: Duration,
    ) -> Result<ExecutorResponse, ExecutorRpcError>;
}

/// [`ExecutorChannel`] adapter that sends `LeaseStop` over [`ExecutorRpcClient`].
pub struct ExecutorGatewayChannel {
    client: Arc<dyn ExecutorRpcClient>,
    timeout: Duration,
}

impl ExecutorGatewayChannel {
    /// Create a channel backed by `client` with [`DEFAULT_EXECUTOR_RPC_TIMEOUT`].
    #[must_use]
    pub fn new(client: Arc<dyn ExecutorRpcClient>) -> Self {
        Self {
            client,
            timeout: DEFAULT_EXECUTOR_RPC_TIMEOUT,
        }
    }

    /// Override the RPC timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[async_trait]
impl ExecutorChannel for ExecutorGatewayChannel {
    async fn stop(
        &self,
        machine: HarnessId,
        lease: LeaseId,
        cleanup: &serde_json::Value,
    ) -> ExecutorAnswer {
        let reason = cleanup
            .get("reason")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("stopped")
            .to_owned();
        let generation = cleanup
            .get("generation")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let runtime_connection_id = cleanup
            .get("runtime_connection_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();

        let request = ExecutorRequest {
            request_id: Uuid::now_v7().to_string(),
            channel: LeaseChannelAddress::new(
                lease.0.to_string(),
                generation,
                machine.to_string(),
                runtime_connection_id,
            ),
            payload: ExecutorRequestPayload::LeaseStop { reason },
        };

        match self.client.send(machine, request, self.timeout).await {
            Ok(response) => match response.payload {
                ExecutorResponsePayload::LeaseStopped { released: true } => ExecutorAnswer::Done,
                ExecutorResponsePayload::LeaseStopped { released: false }
                | ExecutorResponsePayload::Rejected {
                    code: ExecutorErrorCode::LeaseStale,
                    ..
                } => ExecutorAnswer::Stale,
                ExecutorResponsePayload::Rejected {
                    code:
                        ExecutorErrorCode::HostUnavailable | ExecutorErrorCode::ExecutorUnavailable,
                    ..
                }
                | ExecutorResponsePayload::Rejected { .. }
                | ExecutorResponsePayload::LeaseInventory { .. } => ExecutorAnswer::Unreachable,
            },
            Err(_) => ExecutorAnswer::Unreachable,
        }
    }
}

/// [`ResourceObserver`] adapter querying `LeaseInventory` over [`ExecutorRpcClient`].
pub struct ExecutorGatewayObserver {
    client: Arc<dyn ExecutorRpcClient>,
    timeout: Duration,
}

impl ExecutorGatewayObserver {
    /// Create an observer backed by `client` with [`DEFAULT_EXECUTOR_RPC_TIMEOUT`].
    #[must_use]
    pub fn new(client: Arc<dyn ExecutorRpcClient>) -> Self {
        Self {
            client,
            timeout: DEFAULT_EXECUTOR_RPC_TIMEOUT,
        }
    }

    /// Override the RPC timeout.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

#[async_trait]
impl ResourceObserver for ExecutorGatewayObserver {
    async fn observe(
        &self,
        machine: HarnessId,
        lease: LeaseId,
        resource_key: &str,
    ) -> Result<Observation, AuthorityError> {
        let lease_id_str = lease.0.to_string();
        let request = ExecutorRequest {
            request_id: Uuid::now_v7().to_string(),
            channel: LeaseChannelAddress::new(lease_id_str.clone(), 0, machine.to_string(), ""),
            payload: ExecutorRequestPayload::LeaseInventoryRequest,
        };

        let response = self
            .client
            .send(machine, request, self.timeout)
            .await
            .map_err(|_| AuthorityError::HostUnavailable)?;

        match response.payload {
            ExecutorResponsePayload::LeaseInventory { leases, .. } => {
                let matched = leases.into_iter().find(|entry| {
                    entry.lease_id == lease_id_str && entry.resource_key == resource_key
                });
                match matched {
                    Some(entry) => Ok(Observation {
                        present: true,
                        instance_hash: entry.instance.instance_hash(),
                    }),
                    None => Ok(Observation {
                        present: false,
                        instance_hash: None,
                    }),
                }
            }
            ExecutorResponsePayload::Rejected { .. }
            | ExecutorResponsePayload::LeaseStopped { .. } => Err(AuthorityError::HostUnavailable),
        }
    }
}

/// Active lease metadata evaluated by [`ExecutorCapabilityAdmission`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutorLeaseBinding {
    /// Lease identifier.
    pub lease_id: LeaseId,
    /// Harness runtime owning this lease.
    pub machine: HarnessId,
    /// Capability bound to this lease.
    pub capability: Capability,
    /// Current state in the host lease registry.
    pub state: LeaseState,
    /// Lease deadline.
    pub expires_at: DateTime<Utc>,
}

/// Outcome of [`ExecutorCapabilityAdmission::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorAdmissionDecision {
    /// Capability is admitted under the runtime's advertised tokens and lease state.
    Allowed,
    /// Capability is refused with the given closed [`ErrorCode`].
    Denied(ErrorCode),
}

/// Pure admission guard verifying executor capability accept tokens and lease state.
///
/// Designed to plug directly into `ToolGate::with_executor_guard` during Phase 3 wiring
/// without introducing database or transport coupling.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExecutorCapabilityAdmission;

impl ExecutorCapabilityAdmission {
    /// Acceptable `x-macro-runtime-accepts` capability tokens for `capability`.
    ///
    /// A runtime must advertise `leases` plus at least one of these tokens.
    #[must_use]
    pub const fn required_accept_tokens(capability: Capability) -> &'static [ExecutorCapability] {
        match capability {
            Capability::FilesRead | Capability::FilesWrite => &[ExecutorCapability::Files],
            Capability::ProcessLaunch => &[
                ExecutorCapability::Terminal,
                ExecutorCapability::ProviderCli,
            ],
            Capability::ComputerControl => {
                &[ExecutorCapability::Browser, ExecutorCapability::DesktopCua]
            }
            _ => &[],
        }
    }

    /// Evaluate whether `capability` may run against a runtime advertising `advertised`
    /// and holding optional `lease` at instant `now`.
    #[must_use]
    pub fn check(
        capability: Capability,
        advertised: &ExecutorCapabilities,
        lease: Option<&ExecutorLeaseBinding>,
        now: DateTime<Utc>,
    ) -> ExecutorAdmissionDecision {
        match capability.status() {
            CapabilityStatus::Enforced => ExecutorAdmissionDecision::Allowed,
            CapabilityStatus::Reserved => {
                ExecutorAdmissionDecision::Denied(ErrorCode::CapabilityUnavailable)
            }
            CapabilityStatus::Executor => {
                let required = Self::required_accept_tokens(capability);
                if required.is_empty() || !required.iter().any(|token| advertised.supports(*token))
                {
                    return ExecutorAdmissionDecision::Denied(ErrorCode::CapabilityUnavailable);
                }
                if capability.needs_lease() {
                    let Some(binding) = lease else {
                        return ExecutorAdmissionDecision::Denied(ErrorCode::PermissionDenied);
                    };
                    if binding.capability != capability {
                        return ExecutorAdmissionDecision::Denied(ErrorCode::PermissionDenied);
                    }
                    if binding.state != LeaseState::Active || binding.expires_at <= now {
                        return ExecutorAdmissionDecision::Denied(ErrorCode::LeaseStale);
                    }
                }
                ExecutorAdmissionDecision::Allowed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use chrono::TimeDelta;
    use uuid::Uuid;

    use super::*;

    struct MockRpcClient {
        recorded: Mutex<Vec<(HarnessId, ExecutorRequest)>>,
        next: Mutex<Option<Result<ExecutorResponse, ExecutorRpcError>>>,
    }

    impl MockRpcClient {
        fn returning(result: Result<ExecutorResponse, ExecutorRpcError>) -> Arc<Self> {
            Arc::new(Self {
                recorded: Mutex::new(Vec::new()),
                next: Mutex::new(Some(result)),
            })
        }

        fn recorded(&self) -> Vec<(HarnessId, ExecutorRequest)> {
            self.recorded.lock().expect("lock poisoned").clone()
        }
    }

    #[async_trait]
    impl ExecutorRpcClient for MockRpcClient {
        async fn send(
            &self,
            machine: HarnessId,
            request: ExecutorRequest,
            _timeout: Duration,
        ) -> Result<ExecutorResponse, ExecutorRpcError> {
            self.recorded
                .lock()
                .expect("lock poisoned")
                .push((machine, request));
            self.next
                .lock()
                .expect("lock poisoned")
                .take()
                .unwrap_or(Err(ExecutorRpcError::Unreachable))
        }
    }

    fn test_harness() -> HarnessId {
        HarnessId::new_from_uuid(Uuid::nil())
    }

    fn test_lease() -> LeaseId {
        LeaseId(Uuid::from_u128(42))
    }

    #[tokio::test]
    async fn gateway_channel_routes_lease_stop_and_maps_answers() {
        let machine = test_harness();
        let lease = test_lease();
        let channel_addr =
            LeaseChannelAddress::new(lease.0.to_string(), 3, machine.to_string(), "conn-1");
        let client = MockRpcClient::returning(Ok(ExecutorResponse {
            request_id: "req-1".to_owned(),
            channel: channel_addr,
            payload: ExecutorResponsePayload::LeaseStopped { released: true },
        }));
        let gateway = ExecutorGatewayChannel::new(client.clone());
        let cleanup = serde_json::json!({
            "reason": "revoked",
            "generation": 3,
            "runtime_connection_id": "conn-1",
        });

        let answer = gateway.stop(machine, lease, &cleanup).await;
        assert_eq!(answer, ExecutorAnswer::Done);

        let sent = client.recorded();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, machine);
        assert_eq!(sent[0].1.channel.lease_id, lease.0.to_string());
        assert_eq!(sent[0].1.channel.generation, 3);
        assert_eq!(sent[0].1.channel.runtime_connection_id, "conn-1");
        assert_eq!(
            sent[0].1.payload,
            ExecutorRequestPayload::LeaseStop {
                reason: "revoked".to_owned()
            }
        );
    }

    #[tokio::test]
    async fn gateway_channel_maps_stale_and_unreachable_honestly() {
        let machine = test_harness();
        let lease = test_lease();
        let addr = LeaseChannelAddress::new(lease.0.to_string(), 0, machine.to_string(), "");

        let stale_client = MockRpcClient::returning(Ok(ExecutorResponse {
            request_id: "req-stale".to_owned(),
            channel: addr.clone(),
            payload: ExecutorResponsePayload::LeaseStopped { released: false },
        }));
        assert_eq!(
            ExecutorGatewayChannel::new(stale_client)
                .stop(machine, lease, &serde_json::json!({}))
                .await,
            ExecutorAnswer::Stale
        );

        let rejected_stale = MockRpcClient::returning(Ok(ExecutorResponse {
            request_id: "req-rej-stale".to_owned(),
            channel: addr,
            payload: ExecutorResponsePayload::Rejected {
                code: ExecutorErrorCode::LeaseStale,
                detail: "closed".to_owned(),
            },
        }));
        assert_eq!(
            ExecutorGatewayChannel::new(rejected_stale)
                .stop(machine, lease, &serde_json::json!({}))
                .await,
            ExecutorAnswer::Stale
        );

        for err in [
            ExecutorRpcError::Unreachable,
            ExecutorRpcError::Timeout,
            ExecutorRpcError::ChannelStale,
        ] {
            let client = MockRpcClient::returning(Err(err));
            assert_eq!(
                ExecutorGatewayChannel::new(client)
                    .stop(machine, lease, &serde_json::json!({}))
                    .await,
                ExecutorAnswer::Unreachable
            );
        }
    }

    #[tokio::test]
    async fn gateway_observer_verifies_inventory_and_instance_hash() {
        let machine = test_harness();
        let lease = test_lease();
        let digest = [0xAB_u8; 32];
        let hex_digest = hex::encode(digest);
        let addr = LeaseChannelAddress::new(lease.0.to_string(), 1, machine.to_string(), "");
        let client = MockRpcClient::returning(Ok(ExecutorResponse {
            request_id: "req-inv".to_owned(),
            channel: addr.clone(),
            payload: ExecutorResponsePayload::LeaseInventory {
                boot_id: "boot-1".to_owned(),
                leases: vec![LeaseInventoryEntry {
                    lease_id: lease.0.to_string(),
                    generation: 1,
                    install_id: "inst-1".to_owned(),
                    profile_id: "prof-1".to_owned(),
                    resource_kind: "endpoint".to_owned(),
                    resource_key: "serve:https:8443".to_owned(),
                    instance: InstanceProof::Endpoint {
                        host: "127.0.0.1".to_owned(),
                        port: 8443,
                        instance_key_sha256: hex_digest,
                        tls_fingerprint_sha256: None,
                    },
                    local_expires_at_ms: 999_999,
                }],
            },
        }));

        let observer = ExecutorGatewayObserver::new(client);
        let obs = observer
            .observe(machine, lease, "serve:https:8443")
            .await
            .expect("inventory succeeds");
        assert_eq!(
            obs,
            Observation {
                present: true,
                instance_hash: Some(digest),
            }
        );

        let mismatch_client = MockRpcClient::returning(Ok(ExecutorResponse {
            request_id: "req-inv-2".to_owned(),
            channel: addr,
            payload: ExecutorResponsePayload::LeaseInventory {
                boot_id: "boot-1".to_owned(),
                leases: Vec::new(),
            },
        }));
        let absent = ExecutorGatewayObserver::new(mismatch_client)
            .observe(machine, lease, "serve:https:8443")
            .await
            .expect("empty inventory succeeds");
        assert_eq!(
            absent,
            Observation {
                present: false,
                instance_hash: None,
            }
        );

        let unreachable = MockRpcClient::returning(Err(ExecutorRpcError::Unreachable));
        assert_eq!(
            ExecutorGatewayObserver::new(unreachable)
                .observe(machine, lease, "serve:https:8443")
                .await,
            Err(AuthorityError::HostUnavailable)
        );
    }

    #[test]
    fn capability_admission_enforces_tokens_and_leases() {
        let now = Utc::now();
        let none = ExecutorCapabilities::default();
        let files_only_no_leases = ExecutorCapabilities {
            files: true,
            ..Default::default()
        };
        let files_ok = ExecutorCapabilities::from_header_tokens(["leases", "files"]);
        let terminal_ok = ExecutorCapabilities::from_header_tokens(["leases", "terminal"]);

        assert_eq!(
            ExecutorCapabilityAdmission::check(Capability::TasksRead, &none, None, now),
            ExecutorAdmissionDecision::Allowed
        );
        assert_eq!(
            ExecutorCapabilityAdmission::check(
                Capability::JournalRead,
                &ExecutorCapabilities::all(),
                None,
                now
            ),
            ExecutorAdmissionDecision::Denied(ErrorCode::CapabilityUnavailable)
        );
        assert_eq!(
            ExecutorCapabilityAdmission::check(
                Capability::FilesRead,
                &files_only_no_leases,
                None,
                now
            ),
            ExecutorAdmissionDecision::Denied(ErrorCode::CapabilityUnavailable)
        );
        assert_eq!(
            ExecutorCapabilityAdmission::check(Capability::FilesWrite, &files_ok, None, now),
            ExecutorAdmissionDecision::Allowed
        );

        assert_eq!(
            ExecutorCapabilityAdmission::check(Capability::ProcessLaunch, &files_ok, None, now),
            ExecutorAdmissionDecision::Denied(ErrorCode::CapabilityUnavailable)
        );
        assert_eq!(
            ExecutorCapabilityAdmission::check(Capability::ProcessLaunch, &terminal_ok, None, now),
            ExecutorAdmissionDecision::Denied(ErrorCode::PermissionDenied)
        );

        let active_lease = ExecutorLeaseBinding {
            lease_id: test_lease(),
            machine: test_harness(),
            capability: Capability::ProcessLaunch,
            state: LeaseState::Active,
            expires_at: now + TimeDelta::minutes(5),
        };
        assert_eq!(
            ExecutorCapabilityAdmission::check(
                Capability::ProcessLaunch,
                &terminal_ok,
                Some(&active_lease),
                now,
            ),
            ExecutorAdmissionDecision::Allowed
        );

        let expired_lease = ExecutorLeaseBinding {
            expires_at: now - TimeDelta::seconds(1),
            ..active_lease.clone()
        };
        assert_eq!(
            ExecutorCapabilityAdmission::check(
                Capability::ProcessLaunch,
                &terminal_ok,
                Some(&expired_lease),
                now,
            ),
            ExecutorAdmissionDecision::Denied(ErrorCode::LeaseStale)
        );

        let inactive_lease = ExecutorLeaseBinding {
            state: LeaseState::Unverified,
            ..active_lease
        };
        assert_eq!(
            ExecutorCapabilityAdmission::check(
                Capability::ProcessLaunch,
                &terminal_ok,
                Some(&inactive_lease),
                now,
            ),
            ExecutorAdmissionDecision::Denied(ErrorCode::LeaseStale)
        );
    }
}
