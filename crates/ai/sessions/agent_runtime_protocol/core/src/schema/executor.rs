//! Session-independent executor protocol schema for `agent-runtime.v0`.
//!
//! Every executor operation travels over the existing `roxd` WebSocket stream
//! (`GET /runtime/ws`) using [`crate::domain::schema::v0::ToRuntimeMessage::ExecutorRequest`],
//! [`crate::domain::schema::v0::ToServerMessage::ExecutorResponse`], and
//! [`crate::domain::schema::v0::ToServerMessage::ExecutorEvent`].
//!
//! Routing is explicitly decoupled from ACP sessions: every frame is addressed
//! by [`LeaseChannelAddress`] carrying `(lease_id, generation)` together with
//! `harness_id` and `runtime_connection_id`. A runtime only receives requests
//! for capabilities it advertised in `x-macro-runtime-accepts` alongside
//! [`ACCEPTS_LEASES`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use specta::Type;

/// Maximum serialized wire size for a single executor envelope (1 MiB, Contract §17.1).
pub const MAX_EXECUTOR_MESSAGE_BYTES: usize = 1_048_576;

/// Maximum raw payload chunk size for file and stream transfers (256 KiB, Contract §17.1).
pub const MAX_EXECUTOR_CHUNK_BYTES: usize = 262_144;

/// Maximum allowed `timeout_ms` for provider CLI invocations (1 hour, Contract §17.4).
pub const MAX_CLI_TIMEOUT_MS: u64 = 3_600_000;

/// Maximum allowed lease TTL in seconds (1 hour, Contract §8.6 / P4).
pub const MAX_LEASE_TTL_SECONDS: u64 = 3_600;

/// Maximum longest side in pixels for browser frame previews.
pub const MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX: u32 = 1_568;

/// Negotiation token enabling the lease control plane (`LeaseOpen`, `LeaseStop`,
/// `LeaseInventoryRequest`, `LeaseInventory`). Required for every executor capability.
pub const ACCEPTS_LEASES: &str = "leases";

/// Negotiation token enabling scoped filesystem operations (`files`).
pub const ACCEPTS_FILES: &str = "files";

/// Legacy/Contract-§17.1 alias accepted alongside [`ACCEPTS_FILES`].
pub const ACCEPTS_FS_ALIAS: &str = "fs";

/// Negotiation token enabling profile-isolated terminal operations (`terminal`).
pub const ACCEPTS_TERMINAL: &str = "terminal";

/// Negotiation token enabling the shared Git worktree provider (`worktree`).
pub const ACCEPTS_WORKTREE: &str = "worktree";

/// Negotiation token enabling allowlisted provider CLI execution (`provider-cli`).
pub const ACCEPTS_PROVIDER_CLI: &str = "provider-cli";

/// Negotiation token enabling controlled browser tab/headless sessions (`browser`).
pub const ACCEPTS_BROWSER: &str = "browser";

/// Negotiation token enabling SSH remote environment execution (`ssh-env`).
pub const ACCEPTS_SSH_ENV: &str = "ssh-env";

/// Negotiation token enabling scoped desktop window control (`desktop-cua`).
pub const ACCEPTS_DESKTOP_CUA: &str = "desktop-cua";

/// Closed vocabulary of executor capability tags advertised in
/// `x-macro-runtime-accepts`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutorCapability {
    /// Scoped filesystem reads, writes, renames, directory creation, and search (B11, B12).
    Files,
    /// Profile-isolated PTY/terminal lifecycle and streaming (D05).
    Terminal,
    /// Single shared Git worktree provider (D06, D07).
    Worktree,
    /// Closed allowlist of local provider CLIs without auto-install (D08, D09, D26-D28, D30).
    ProviderCli,
    /// Controlled browser session with bounded frame preview and instant revoke (B01).
    Browser,
    /// SSH host/cwd execution with no local fallback on disconnect (D04).
    SshEnv,
    /// Scoped desktop window control with hard deny-list (D24).
    DesktopCua,
}

impl ExecutorCapability {
    /// All capability variants in canonical advertisement order.
    pub const ALL: [Self; 7] = [
        Self::Files,
        Self::Terminal,
        Self::Worktree,
        Self::ProviderCli,
        Self::Browser,
        Self::SshEnv,
        Self::DesktopCua,
    ];

    /// Wire header tag used in `x-macro-runtime-accepts`.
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
    ///
    /// Accepts both `"files"` and the Contract §17.1 alias `"fs"`.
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

/// Parsed executor capability set negotiated over `x-macro-runtime-accepts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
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
    /// Controlled browser session (`browser`).
    pub browser: bool,
    /// SSH environment execution (`ssh-env`).
    pub ssh_env: bool,
    /// Scoped desktop CUA window control (`desktop-cua`).
    pub desktop_cua: bool,
}

impl ExecutorCapabilities {
    /// Capabilities a standard `roxd` build serves: the leases, files and Git
    /// worktrees it has a working adapter for. The daemon advertises exactly
    /// this set and refuses the rest, so add a capability here only together
    /// with an adapter that does the work on the machine.
    #[must_use]
    pub const fn default_roxd() -> Self {
        Self {
            leases: true,
            files: true,
            terminal: false,
            worktree: true,
            provider_cli: false,
            browser: false,
            ssh_env: false,
            desktop_cua: false,
        }
    }

    /// Every executor capability enabled (for full opt-in hosts and test harnesses).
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

    /// Parse comma-separated header values from `x-macro-runtime-accepts`.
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

    /// Set a single capability flag.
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

    /// Whether the runtime supports `capability` **and** the base `leases` protocol.
    ///
    /// Contract §17.1: every domain capability requires `leases`; without it,
    /// the host must fail with `executor_unavailable` before sending any message.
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

    /// Whether the runtime supports a given [`ExecutorRequestPayload`].
    #[must_use]
    pub const fn supports_payload(&self, payload: &ExecutorRequestPayload) -> bool {
        match payload {
            ExecutorRequestPayload::LeaseOpen { .. }
            | ExecutorRequestPayload::LeaseStop { .. }
            | ExecutorRequestPayload::LeaseInventoryRequest => self.leases,
            ExecutorRequestPayload::Files(_) => self.supports(ExecutorCapability::Files),
            ExecutorRequestPayload::Terminal(_) => self.supports(ExecutorCapability::Terminal),
            ExecutorRequestPayload::Worktree(_) => self.supports(ExecutorCapability::Worktree),
            ExecutorRequestPayload::ProviderCli(_) => {
                self.supports(ExecutorCapability::ProviderCli)
            }
            ExecutorRequestPayload::Browser(_) => self.supports(ExecutorCapability::Browser),
            ExecutorRequestPayload::SshEnv(_) => self.supports(ExecutorCapability::SshEnv),
            ExecutorRequestPayload::DesktopCua(_) => self.supports(ExecutorCapability::DesktopCua),
        }
    }

    /// Format the advertised tokens as a comma-separated list for `x-macro-runtime-accepts`.
    ///
    /// Includes `extra_tokens` (such as `agents-changed`) first so existing
    /// gateway negotiation stays backward compatible.
    #[must_use]
    pub fn to_header_value(&self, extra_tokens: &[&str]) -> String {
        let mut parts: Vec<&str> = extra_tokens.to_vec();
        if self.leases {
            parts.push(ACCEPTS_LEASES);
            for cap in ExecutorCapability::ALL {
                if self.supports(cap) {
                    parts.push(cap.as_tag());
                }
            }
        }
        parts.join(",")
    }
}

/// Unique fence key for a lease inside one runtime (`(lease_id, generation)`).
///
/// Stop and apply requests are matched strictly by this tuple, never by
/// session, owner, or port, preventing a delayed stop of an older lease
/// generation from cancelling a newer lease (regression R5).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeaseKey {
    /// Durable lease identifier (UUIDv7).
    pub lease_id: String,
    /// Monotonic lease/install generation counter.
    #[specta(type = f64)]
    pub generation: u64,
}

impl LeaseKey {
    /// Construct a lease key.
    #[must_use]
    pub fn new(lease_id: impl Into<String>, generation: u64) -> Self {
        Self {
            lease_id: lease_id.into(),
            generation,
        }
    }
}

/// Session-independent routing address for an executor lease channel.
///
/// Keyed by `(lease_id, generation)` + `harness_id` + `runtime_connection_id`
/// so executor operations do not depend on an active ACP session.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeaseChannelAddress {
    /// Durable lease identifier (UUIDv7).
    pub lease_id: String,
    /// Monotonic lease/install generation counter.
    #[specta(type = f64)]
    pub generation: u64,
    /// Registered harness identifier (`harness_id::HarnessId` UUID string).
    pub harness_id: String,
    /// Live WebSocket connection identifier (`RuntimeConnectionId` UUID string).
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

    /// Extract the `(lease_id, generation)` lease fence key.
    #[must_use]
    pub fn lease_key(&self) -> LeaseKey {
        LeaseKey {
            lease_id: self.lease_id.clone(),
            generation: self.generation,
        }
    }
}

/// Closed set of executor error codes matching Contract §6.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ExecutorErrorCode {
    /// Path traversal, deny-list hit, or operation outside granted scope.
    PermissionDenied,
    /// Grant was revoked before or during execution.
    PermissionRevoked,
    /// Install/profile quota exceeded.
    QuotaExceeded,
    /// Install or adapter is deactivated.
    Deactivated,
    /// Remote host, SSH target, or underlying service is unreachable.
    HostUnavailable,
    /// Exclusive resource already held, dirty worktree, or stale file revision.
    ResourceBusy,
    /// Endpoint/process instance key or TLS identity did not match expected ownership.
    InstanceUnverifiable,
    /// Lease id or generation is unknown, closed, expired, or superseded.
    LeaseStale,
    /// Runtime lacks required capability tag or allowlisted binary is not installed.
    ExecutorUnavailable,
    /// Malformed request parameters, oversized payload, or disallowed argument.
    InvalidInput,
}

impl ExecutorErrorCode {
    /// Wire snake_case representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PermissionDenied => "permission_denied",
            Self::PermissionRevoked => "permission_revoked",
            Self::QuotaExceeded => "quota_exceeded",
            Self::Deactivated => "deactivated",
            Self::HostUnavailable => "host_unavailable",
            Self::ResourceBusy => "resource_busy",
            Self::InstanceUnverifiable => "instance_unverifiable",
            Self::LeaseStale => "lease_stale",
            Self::ExecutorUnavailable => "executor_unavailable",
            Self::InvalidInput => "invalid_input",
        }
    }
}

/// Non-secret proof material identifying a concrete runtime resource instance
/// (Contract §8.6, §17.1, Scenario 02).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InstanceProof {
    /// A spawned local process.
    #[serde(rename_all = "camelCase")]
    Process {
        /// Operating system process id.
        pid: u32,
        /// Process start timestamp in milliseconds since UNIX epoch.
        #[specta(type = f64)]
        start_time_ms: u64,
    },
    /// A canonical directory or worktree root.
    #[serde(rename_all = "camelCase")]
    Directory {
        /// Filesystem device id.
        #[specta(type = f64)]
        device: u64,
        /// Filesystem inode number.
        #[specta(type = f64)]
        inode: u64,
    },
    /// A network/Tailnet/SSH service endpoint verified by instance key and TLS channel binding.
    #[serde(rename_all = "camelCase")]
    Endpoint {
        /// Target host or loopback address.
        host: String,
        /// Target TCP port.
        port: u16,
        /// SHA-256 hex digest of the service's public instance key (no secrets).
        instance_key_sha256: String,
        /// Optional SHA-256 hex digest of the peer TLS certificate / channel binding.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tls_fingerprint_sha256: Option<String>,
    },
    /// A controlled browser session/tab instance.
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

/// One live lease entry reported in [`ExecutorResponsePayload::LeaseInventory`]
/// and [`ExecutorEventPayload::LeaseInventoryPush`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeaseInventoryEntry {
    /// Lease identifier.
    pub lease_id: String,
    /// Lease generation.
    #[specta(type = f64)]
    pub generation: u64,
    /// Owner install identifier.
    pub install_id: String,
    /// Owner profile identifier.
    pub profile_id: String,
    /// Resource kind (e.g. `"fs-root"`, `"terminal"`, `"worktree"`, `"cli-process"`,
    /// `"browser"`, `"ssh-env"`, `"desktop-cua"`).
    pub resource_kind: String,
    /// Canonical resource key.
    pub resource_key: String,
    /// Non-secret instance proof observed locally by the runtime.
    pub instance: InstanceProof,
    /// Local expiry timestamp in milliseconds since UNIX epoch.
    #[specta(type = f64)]
    pub local_expires_at_ms: u64,
}

/// Scope grant forwarded with [`ExecutorRequestPayload::LeaseOpen`] so the
/// runtime enforces local defense-in-depth bounds independently of the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExecutorLeaseScope {
    /// Strict path containment for `files`, `terminal` cwd, `worktree`, or `provider-cli` cwd.
    #[serde(rename_all = "camelCase")]
    PathPrefix {
        /// Canonical absolute directory root on this machine.
        prefix: String,
    },
    /// Allowlisted CLI tool + canonical cwd root.
    #[serde(rename_all = "camelCase")]
    MachineTool {
        /// Allowlisted tool slug (`codex`, `claude`, `lark-cli`, `wecom-cli`, `dws`, `tmeet`, `git`, `ssh`, `shell`).
        tool: String,
        /// Canonical absolute working directory root.
        cwd_prefix: String,
    },
    /// Controlled browser session restricted to explicit host/origin allowlist.
    #[serde(rename_all = "camelCase")]
    BrowserOrigins {
        /// Allowed HTTPS/localhost origins (e.g. `"https://example.com"`).
        allowed_origins: Vec<String>,
    },
    /// SSH environment bound to one host alias, remote cwd, and expected instance proof.
    #[serde(rename_all = "camelCase")]
    SshTarget {
        /// Configured SSH host alias (validated, no option injection).
        host_alias: String,
        /// Allowed remote working directory prefix.
        remote_cwd_prefix: String,
        /// Expected SHA-256 fingerprint of the remote host/instance key.
        expected_instance_key_sha256: String,
    },
    /// Scoped desktop CUA control bound to a single explicitly selected window.
    #[serde(rename_all = "camelCase")]
    SelectedWindow {
        /// Explicit window identifier chosen by the user.
        window_id: String,
        /// Application bundle id owning that window.
        app_bundle_id: String,
    },
    /// Endpoint lease verified by instance key and optional TLS fingerprint (Tailnet A/B).
    #[serde(rename_all = "camelCase")]
    EndpointTarget {
        /// Host or loopback address.
        host: String,
        /// Target TCP port.
        port: u16,
        /// Expected SHA-256 hex digest of the service's instance key.
        expected_instance_key_sha256: String,
        /// Optional expected SHA-256 hex digest of the peer TLS certificate.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_tls_fingerprint_sha256: Option<String>,
    },
}

/// Server-to-runtime executor request envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorRequest {
    /// Idempotency key for this request (UUIDv7). Echoed in [`ExecutorResponse`].
    pub request_id: String,
    /// Session-independent lease channel address.
    pub channel: LeaseChannelAddress,
    /// Typed operation payload.
    pub payload: ExecutorRequestPayload,
}

/// Runtime-to-server executor response envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorResponse {
    /// Echoed [`ExecutorRequest::request_id`].
    pub request_id: String,
    /// Echoed session-independent lease channel address.
    pub channel: LeaseChannelAddress,
    /// Typed response payload or [`ExecutorResponsePayload::Rejected`].
    pub payload: ExecutorResponsePayload,
}

/// Runtime-to-server asynchronous executor event envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecutorEvent {
    /// Session-independent lease channel address.
    pub channel: LeaseChannelAddress,
    /// Per-lease monotonic event sequence number.
    #[specta(type = f64)]
    pub seq: u64,
    /// Typed event payload.
    pub payload: ExecutorEventPayload,
}

/// All server-to-runtime executor request variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "domain", content = "data", rename_all = "camelCase")]
pub enum ExecutorRequestPayload {
    /// Activate/register a local lease on the runtime with a bounded local TTL.
    #[serde(rename_all = "camelCase")]
    LeaseOpen {
        /// Owner profile id.
        profile_id: String,
        /// Owner install id (reinstall yields a new install id; R4).
        install_id: String,
        /// Authority epoch at the time the lease was authorized.
        #[specta(type = f64)]
        authority_epoch: u64,
        /// Resource kind (e.g. `"fs-root"`, `"terminal"`, `"worktree"`).
        resource_kind: String,
        /// Canonical resource key.
        resource_key: String,
        /// Whether this resource key is exclusive on this machine.
        exclusive: bool,
        /// Local TTL in seconds (`1..=MAX_LEASE_TTL_SECONDS`).
        #[specta(type = f64)]
        ttl_seconds: u64,
        /// Local defense-in-depth scope checked by the runtime adapter.
        scope: ExecutorLeaseScope,
    },
    /// Stop and release a lease matched strictly by `(lease_id, generation)`.
    #[serde(rename_all = "camelCase")]
    LeaseStop {
        /// Human-readable audit reason code (e.g. `"revoked"`, `"removed"`, `"expired"`).
        reason: String,
    },
    /// Request the runtime's current live lease inventory for second-path verification.
    LeaseInventoryRequest,
    /// Scoped filesystem operation (`files`, B11/B12).
    Files(FilesRequest),
    /// Profile-isolated terminal operation (`terminal`, D05).
    Terminal(TerminalRequest),
    /// Shared Git worktree operation (`worktree`, D06/D07).
    Worktree(WorktreeRequest),
    /// Allowlisted provider CLI operation (`provider-cli`, D08/D09/D26-D28/D30).
    ProviderCli(ProviderCliRequest),
    /// Controlled browser operation (`browser`, B01).
    Browser(BrowserRequest),
    /// SSH environment operation (`ssh-env`, D04).
    SshEnv(SshEnvRequest),
    /// Scoped desktop window control (`desktop-cua`, D24).
    DesktopCua(DesktopCuaRequest),
}

/// All runtime-to-server executor response variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "domain", content = "data", rename_all = "camelCase")]
pub enum ExecutorResponsePayload {
    /// Confirmation that the local lease was opened (moves host lease to `unverified`
    /// until second-path `LeaseInventory` observation sets `active`).
    #[serde(rename_all = "camelCase")]
    LeaseOpened {
        /// Runtime process boot identifier.
        boot_id: String,
        /// Non-secret instance proof of the leased resource.
        instance: InstanceProof,
        /// Local expiry timestamp in milliseconds since UNIX epoch.
        #[specta(type = f64)]
        local_expires_at_ms: u64,
    },
    /// Confirmation that `LeaseStop` was processed.
    #[serde(rename_all = "camelCase")]
    LeaseStopped {
        /// `true` if a live lease matching `(lease_id, generation)` was released.
        released: bool,
    },
    /// Snapshot of all currently live leases on this runtime.
    #[serde(rename_all = "camelCase")]
    LeaseInventory {
        /// Runtime process boot identifier.
        boot_id: String,
        /// Currently live leases (never includes locally expired or stopped leases).
        leases: Vec<LeaseInventoryEntry>,
    },
    /// Typed refusal using a Contract §6.6 error code.
    #[serde(rename_all = "camelCase")]
    Rejected {
        /// Closed error code.
        code: ExecutorErrorCode,
        /// Safe, secret-free diagnostic detail.
        detail: String,
    },
    /// Filesystem response.
    Files(FilesResponse),
    /// Terminal response.
    Terminal(TerminalResponse),
    /// Worktree response.
    Worktree(WorktreeResponse),
    /// Provider CLI response.
    ProviderCli(ProviderCliResponse),
    /// Browser response.
    Browser(BrowserResponse),
    /// SSH environment response.
    SshEnv(SshEnvResponse),
    /// Desktop CUA response.
    DesktopCua(DesktopCuaResponse),
}

/// All runtime-to-server asynchronous executor event variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum ExecutorEventPayload {
    /// The runtime closed a lease locally after TTL expiry (including while disconnected).
    #[serde(rename_all = "camelCase")]
    LeaseExpiredLocally {
        /// Reason code (`"ttl_expired"`, `"disconnect_ttl_expired"`).
        reason: String,
    },
    /// Unsolicited lease inventory pushed immediately after every dial (Contract §17.1).
    #[serde(rename_all = "camelCase")]
    LeaseInventoryPush {
        /// Runtime process boot identifier.
        boot_id: String,
        /// Currently live leases.
        leases: Vec<LeaseInventoryEntry>,
    },
    /// Chunked terminal output stream (not written to the session journal; Contract §17.3).
    #[serde(rename_all = "camelCase")]
    TerminalOutput {
        /// Base64-encoded output chunk (raw bytes <= [`MAX_EXECUTOR_CHUNK_BYTES`]).
        data_base64: String,
    },
    /// Terminal process terminated.
    #[serde(rename_all = "camelCase")]
    TerminalExited {
        /// Exit status code when exited normally.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        /// Signal name when terminated by signal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signal: Option<String>,
    },
    /// Chunked stdout or stderr output from an allowlisted provider CLI.
    #[serde(rename_all = "camelCase")]
    CliOutput {
        /// Isolated stream tag (`stdout` or `stderr`).
        stream: CliStream,
        /// Base64-encoded chunk (raw bytes <= [`MAX_EXECUTOR_CHUNK_BYTES`]).
        data_base64: String,
    },
    /// Allowlisted provider CLI process exited.
    #[serde(rename_all = "camelCase")]
    CliExited {
        /// Exit status code when exited normally.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        /// Signal name when terminated by signal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signal: Option<String>,
        /// Whether the process was killed due to timeout.
        timed_out: bool,
    },
    /// Bounded preview frame from a controlled browser session.
    #[serde(rename_all = "camelCase")]
    BrowserFrame {
        /// Frame width in pixels (<= [`MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX`]).
        width: u32,
        /// Frame height in pixels (<= [`MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX`]).
        height: u32,
        /// Image MIME type (e.g. `"image/png"`, `"image/jpeg"`).
        mime: String,
        /// Base64-encoded frame bytes (raw bytes <= [`MAX_EXECUTOR_CHUNK_BYTES`]).
        data_base64: String,
    },
    /// Browser session was revoked and closed immediately.
    #[serde(rename_all = "camelCase")]
    BrowserRevoked {
        /// Audit reason for revocation.
        reason: String,
    },
    /// SSH transport disconnected (no local fallback occurs).
    #[serde(rename_all = "camelCase")]
    SshDisconnected {
        /// Host alias that disconnected.
        host_alias: String,
        /// Failure diagnostic.
        reason: String,
    },
    /// Bound desktop window lost focus or was closed; input is suspended.
    #[serde(rename_all = "camelCase")]
    DesktopWindowFocusLost {
        /// Window identifier that lost focus.
        window_id: String,
    },
}

// ---------------------------------------------------------------------------
// 1. Files (`files`, Contract §17.2)
// ---------------------------------------------------------------------------

/// Filesystem operations strictly confined to the lease's `PathPrefix`.
///
/// No delete operation exists in v0.1 (Contract §17.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum FilesRequest {
    /// List directory entries up to `depth` (`1..=3`).
    #[serde(rename_all = "camelCase")]
    List {
        /// Relative or canonical path inside the lease prefix.
        path: String,
        /// Maximum traversal depth (`1..=3`).
        depth: u8,
    },
    /// Read metadata and revision token for a file or directory.
    #[serde(rename_all = "camelCase")]
    Stat {
        /// Target path inside the lease prefix.
        path: String,
    },
    /// Read a byte slice of a file (bounded by [`MAX_EXECUTOR_CHUNK_BYTES`]).
    #[serde(rename_all = "camelCase")]
    Read {
        /// Target path inside the lease prefix.
        path: String,
        /// Byte offset from start of file.
        #[specta(type = f64)]
        offset: u64,
        /// Maximum bytes to read.
        length: u32,
    },
    /// Write a file chunk with optimistic revision check (`if_revision`).
    #[serde(rename_all = "camelCase")]
    Write {
        /// Target path inside the lease prefix.
        path: String,
        /// Base64-encoded chunk bytes (raw <= [`MAX_EXECUTOR_CHUNK_BYTES`]).
        chunk_base64: String,
        /// Zero-based chunk sequence number.
        #[specta(type = f64)]
        seq: u64,
        /// Whether this is the final chunk for the write transaction.
        last: bool,
        /// Expected `<mtime_ns>-<size>` revision; mismatch returns `resource_busy`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        if_revision: Option<String>,
    },
    /// Atomically rename a file or directory within the same `PathPrefix`.
    #[serde(rename_all = "camelCase")]
    Rename {
        /// Source path inside the lease prefix.
        from: String,
        /// Destination path inside the lease prefix.
        to: String,
    },
    /// Create a directory (and missing parents inside the lease prefix).
    #[serde(rename_all = "camelCase")]
    MakeDir {
        /// Directory path inside the lease prefix.
        path: String,
    },
    /// Search UTF-8 text files under `path` for `query`.
    #[serde(rename_all = "camelCase")]
    Search {
        /// Search root inside the lease prefix.
        path: String,
        /// Literal substring query.
        query: String,
        /// Maximum number of matches returned.
        max_results: u32,
    },
}

/// Kind of filesystem entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FileEntryKind {
    /// Regular file.
    File,
    /// Directory.
    Directory,
    /// Symbolic link (never followed outside `PathPrefix`).
    Symlink,
}

/// Metadata entry returned by `FilesRequest::List` and `FilesRequest::Stat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileEntryInfo {
    /// Entry path relative to the lease prefix root.
    pub name: String,
    /// Entry kind.
    pub kind: FileEntryKind,
    /// File size in bytes (0 for directories).
    #[specta(type = f64)]
    pub size: u64,
    /// Modification time in milliseconds since UNIX epoch.
    #[specta(type = f64)]
    pub modified_at_ms: u64,
    /// Optimistic concurrency token formatted as `<mtime_ns>-<size>`.
    pub revision: String,
}

/// One text search hit returned by `FilesRequest::Search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileSearchMatch {
    /// Relative path inside the lease prefix.
    pub path: String,
    /// 1-based line number.
    pub line: u32,
    /// Matching line excerpt.
    pub text: String,
}

/// Filesystem response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum FilesResponse {
    /// Directory listing.
    #[serde(rename_all = "camelCase")]
    Entries {
        /// Entries discovered within depth.
        entries: Vec<FileEntryInfo>,
    },
    /// Metadata for a single path.
    #[serde(rename_all = "camelCase")]
    Stat {
        /// Entry metadata.
        entry: FileEntryInfo,
    },
    /// File content chunk.
    #[serde(rename_all = "camelCase")]
    Chunk {
        /// Base64-encoded bytes.
        data_base64: String,
        /// Sequence number.
        #[specta(type = f64)]
        seq: u64,
        /// `true` when EOF has been reached.
        last: bool,
        /// Revision of the file when read.
        revision: String,
    },
    /// Completed write with the new file revision.
    #[serde(rename_all = "camelCase")]
    Written {
        /// New `<mtime_ns>-<size>` revision.
        revision: String,
    },
    /// Completed `Rename` or `MakeDir`.
    Done,
    /// Text search matches.
    #[serde(rename_all = "camelCase")]
    Matches {
        /// Matching lines up to `max_results`.
        matches: Vec<FileSearchMatch>,
    },
}

// ---------------------------------------------------------------------------
// 2. Terminal (`terminal`, Contract §17.3)
// ---------------------------------------------------------------------------

/// Signals that may be sent to a managed terminal process group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TerminalSignalKind {
    /// SIGINT.
    Interrupt,
    /// SIGTERM.
    Terminate,
    /// SIGKILL.
    Kill,
}

/// Profile-isolated terminal requests.
///
/// The shell executable is chosen strictly from local `roxd` config, never from
/// server messages (Contract §17.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum TerminalRequest {
    /// Spawn a new terminal isolated to `profile_id` inside `cwd`.
    #[serde(rename_all = "camelCase")]
    Spawn {
        /// Profile identifier that owns this terminal session.
        profile_id: String,
        /// Initial working directory (must be within the lease's `PathPrefix`).
        cwd: String,
        /// Terminal columns.
        cols: u16,
        /// Terminal rows.
        rows: u16,
    },
    /// Attach to an existing terminal owned by the same `profile_id` and lease.
    #[serde(rename_all = "camelCase")]
    Attach {
        /// Caller's profile identifier (must match the terminal's owner profile).
        profile_id: String,
    },
    /// Send base64-encoded bytes to terminal stdin.
    #[serde(rename_all = "camelCase")]
    Input {
        /// Caller's profile identifier.
        profile_id: String,
        /// Input sequence number.
        #[specta(type = f64)]
        seq: u64,
        /// Base64-encoded input bytes.
        data_base64: String,
    },
    /// Resize the PTY.
    #[serde(rename_all = "camelCase")]
    Resize {
        /// Caller's profile identifier.
        profile_id: String,
        /// New columns.
        cols: u16,
        /// New rows.
        rows: u16,
    },
    /// Deliver a signal to the terminal process group.
    #[serde(rename_all = "camelCase")]
    Signal {
        /// Caller's profile identifier.
        profile_id: String,
        /// Signal to send.
        signal: TerminalSignalKind,
    },
    /// Terminate the terminal process group and release its resources.
    #[serde(rename_all = "camelCase")]
    Stop {
        /// Caller's profile identifier.
        profile_id: String,
    },
}

/// Terminal response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum TerminalResponse {
    /// Terminal spawned.
    #[serde(rename_all = "camelCase")]
    Spawned {
        /// Opaque runtime terminal id.
        terminal_id: String,
        /// OS process id of the shell leader.
        pid: u32,
        /// Shell basename chosen from local runtime config.
        shell: String,
    },
    /// Attached to an existing terminal with buffered output replay.
    #[serde(rename_all = "camelCase")]
    Attached {
        /// Opaque runtime terminal id.
        terminal_id: String,
        /// Recent output backlog, base64-encoded.
        backlog_base64: String,
        /// Whether the underlying process is still running.
        alive: bool,
    },
    /// Input, resize, signal, or stop acknowledged.
    Ack,
}

// ---------------------------------------------------------------------------
// 3. Worktree (`worktree`, Contract §17.5)
// ---------------------------------------------------------------------------

/// Shared Git worktree operations (single provider serving both D06 and D07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum WorktreeRequest {
    /// Create `<repoRoot>/.agents/worktrees/<name>` from `base_ref` with hooks disabled.
    #[serde(rename_all = "camelCase")]
    Create {
        /// Canonical repository root inside the granted `PathPrefix`.
        repo_root: String,
        /// Worktree slug matching `^[a-z0-9][a-z0-9-]{0,62}$`.
        name: String,
        /// Base git ref (branch, tag, or commit hash; cannot start with `-`).
        base_ref: String,
    },
    /// List worktrees registered under `repo_root`.
    #[serde(rename_all = "camelCase")]
    List {
        /// Canonical repository root.
        repo_root: String,
    },
    /// Remove the worktree owned by this lease (`force` is always rejected if `true`).
    #[serde(rename_all = "camelCase")]
    Remove {
        /// Must be `false`; dirty trees are refused with `resource_busy`.
        force: bool,
    },
}

/// Summary of one Git worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeEntry {
    /// Canonical filesystem path of the worktree.
    pub path: String,
    /// Checked-out commit SHA.
    pub head: String,
    /// Optional branch name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// Worktree response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum WorktreeResponse {
    /// Worktree created.
    #[serde(rename_all = "camelCase")]
    Created {
        /// Canonical path `<repoRoot>/.agents/worktrees/<name>`.
        path: String,
        /// Commit SHA at `HEAD`.
        head: String,
    },
    /// Worktrees discovered.
    #[serde(rename_all = "camelCase")]
    Listed {
        /// Worktrees reported by Git.
        worktrees: Vec<WorktreeEntry>,
    },
    /// Worktree cleanly removed.
    Removed,
}

// ---------------------------------------------------------------------------
// 4. Provider CLI (`provider-cli`, Contract §17.4)
// ---------------------------------------------------------------------------

/// Closed compile-time allowlist of local provider CLIs (no auto-install).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum AllowedCliTool {
    /// OpenAI Codex CLI (D08).
    Codex,
    /// Anthropic Claude Code CLI (D09).
    Claude,
    /// Lark / Feishu CLI (D26).
    LarkCli,
    /// WeCom CLI (D27).
    WecomCli,
    /// DingTalk Workspace CLI (D28).
    Dws,
    /// Tencent Meeting CLI (D30).
    Tmeet,
}

impl AllowedCliTool {
    /// Canonical binary/tool slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::LarkCli => "lark-cli",
            Self::WecomCli => "wecom-cli",
            Self::Dws => "dws",
            Self::Tmeet => "tmeet",
        }
    }
}

/// Output stream discriminator for [`ExecutorEventPayload::CliOutput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CliStream {
    /// Standard output stream.
    Stdout,
    /// Isolated standard error stream.
    Stderr,
}

/// Typed argument slot value for a compiled argv template.
///
/// The runtime never splits arbitrary shell strings into argv.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum CliArgValue {
    /// Single string value.
    String(String),
    /// Signed integer value.
    Integer(#[specta(type = f64)] i64),
    /// Boolean flag value.
    Bool(bool),
    /// List of discrete string values.
    StringList(Vec<String>),
}

/// Allowlisted provider CLI request payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum ProviderCliRequest {
    /// Run one compiled argv template for `tool` and `operation`.
    #[serde(rename_all = "camelCase")]
    Run {
        /// Allowlisted CLI tool.
        tool: AllowedCliTool,
        /// Named operation template compiled into `roxd`.
        operation: String,
        /// Typed arguments filling template slots.
        args: BTreeMap<String, CliArgValue>,
        /// Working directory inside the granted `PathPrefix`.
        cwd: String,
        /// Execution timeout in milliseconds (`1..=MAX_CLI_TIMEOUT_MS`).
        #[specta(type = f64)]
        timeout_ms: u64,
        /// Optional base64-encoded stdin (raw bytes <= [`MAX_EXECUTOR_MESSAGE_BYTES`]).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stdin_base64: Option<String>,
    },
    /// Stream additional stdin to a running CLI process.
    #[serde(rename_all = "camelCase")]
    Input {
        /// Sequence number.
        #[specta(type = f64)]
        seq: u64,
        /// Base64-encoded bytes.
        data_base64: String,
    },
    /// Cancel a running CLI process immediately.
    Cancel,
}

/// Provider CLI response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum ProviderCliResponse {
    /// Process launched or completed synchronously.
    #[serde(rename_all = "camelCase")]
    Started {
        /// Operating system process id.
        pid: u32,
        /// Isolated stderr/history directory created for this lease.
        isolated_state_id: String,
    },
    /// Completed execution summary with separated stdout and stderr.
    #[serde(rename_all = "camelCase")]
    Completed {
        /// Exit code when exited normally.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        /// Base64-encoded stdout (bounded).
        stdout_base64: String,
        /// Base64-encoded isolated stderr (bounded).
        stderr_base64: String,
        /// Whether the command timed out.
        timed_out: bool,
    },
    /// Input or cancel acknowledged.
    Ack,
}

// ---------------------------------------------------------------------------
// 5. Browser (`browser`, B01)
// ---------------------------------------------------------------------------

/// Controlled browser actions allowed inside a leased tab/headless session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum BrowserActionKind {
    /// Click at viewport coordinates.
    #[serde(rename_all = "camelCase")]
    Click {
        /// Horizontal viewport pixel coordinate.
        x: u32,
        /// Vertical viewport pixel coordinate.
        y: u32,
    },
    /// Type UTF-8 text into the currently focused page input.
    #[serde(rename_all = "camelCase")]
    TypeText {
        /// Text to enter.
        text: String,
    },
    /// Scroll the viewport by delta pixels.
    #[serde(rename_all = "camelCase")]
    Scroll {
        /// Horizontal scroll delta.
        delta_x: i32,
        /// Vertical scroll delta.
        delta_y: i32,
    },
    /// Press a single named key (e.g. `"Enter"`, `"Escape"`).
    #[serde(rename_all = "camelCase")]
    PressKey {
        /// Key identifier.
        key: String,
    },
}

/// Controlled browser session requests (B01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum BrowserRequest {
    /// Open an isolated headless or controlled tab session.
    #[serde(rename_all = "camelCase")]
    OpenSession {
        /// Whether to run headless (`true`) or in a controlled visible window (`false`).
        headless: bool,
        /// Initial URL (must match the lease's `BrowserOrigins` scope).
        initial_url: String,
        /// Viewport width (clamped to [`MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX`]).
        viewport_width: u32,
        /// Viewport height (clamped to [`MAX_BROWSER_PREVIEW_LONGEST_SIDE_PX`]).
        viewport_height: u32,
    },
    /// Navigate the leased tab to a new URL inside the granted origins.
    #[serde(rename_all = "camelCase")]
    Navigate {
        /// Target URL.
        url: String,
    },
    /// Execute one bounded input action in the leased tab.
    #[serde(rename_all = "camelCase")]
    Action {
        /// Action specification.
        action: BrowserActionKind,
    },
    /// Capture a bounded preview frame (<= 1568px longest side, <= 256 KiB).
    #[serde(rename_all = "camelCase")]
    PreviewFrame {
        /// Requested maximum longest side in pixels (clamped to 1568).
        max_dimension_px: u32,
    },
    /// Instantly revoke and destroy the browser session.
    #[serde(rename_all = "camelCase")]
    Revoke {
        /// Audit reason for revocation.
        reason: String,
    },
}

/// Browser response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum BrowserResponse {
    /// Browser session opened.
    #[serde(rename_all = "camelCase")]
    SessionOpened {
        /// Runtime-local tab id.
        tab_id: String,
        /// Resolved current URL.
        current_url: String,
    },
    /// Navigation completed.
    #[serde(rename_all = "camelCase")]
    Navigated {
        /// Final resolved URL.
        current_url: String,
        /// Page title (truncated).
        title: String,
    },
    /// Bounded preview frame captured.
    #[serde(rename_all = "camelCase")]
    PreviewFrame {
        /// Frame width in pixels.
        width: u32,
        /// Frame height in pixels.
        height: u32,
        /// MIME type (`"image/png"` or `"image/jpeg"`).
        mime: String,
        /// Base64-encoded image bytes.
        data_base64: String,
    },
    /// Action or instant revoke acknowledged.
    Ack,
}

// ---------------------------------------------------------------------------
// 6. SSH Environment (`ssh-env`, D04)
// ---------------------------------------------------------------------------

/// SSH remote environment requests (D04).
///
/// Invariant: on disconnect or unreachable host, execution MUST fail loudly
/// with [`ExecutorErrorCode::HostUnavailable`] and NEVER silently fall back
/// to executing locally on the user's machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum SshEnvRequest {
    /// Establish and verify an SSH session to `host_alias` matching the lease's
    /// expected host/instance key digest.
    #[serde(rename_all = "camelCase")]
    Connect {
        /// Configured SSH host alias (`^[A-Za-z0-9._-]+$`).
        host_alias: String,
        /// Initial remote working directory.
        remote_cwd: String,
    },
    /// Execute a discrete argv on the verified remote SSH host inside `remote_cwd`.
    #[serde(rename_all = "camelCase")]
    Exec {
        /// Configured SSH host alias (must match the connected session).
        host_alias: String,
        /// Remote working directory inside the lease's `remote_cwd_prefix`.
        remote_cwd: String,
        /// Discrete executable and arguments (never run locally on disconnect).
        argv: Vec<String>,
        /// Timeout in milliseconds.
        #[specta(type = f64)]
        timeout_ms: u64,
    },
    /// Disconnect the SSH session.
    Disconnect,
}

/// SSH environment response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum SshEnvResponse {
    /// Remote SSH environment connected and host key verified.
    #[serde(rename_all = "camelCase")]
    Connected {
        /// Connected host alias.
        host_alias: String,
        /// Verified SHA-256 fingerprint of the remote host/instance key.
        verified_instance_key_sha256: String,
        /// Confirmed remote working directory.
        remote_cwd: String,
    },
    /// Remote command completed on the SSH host.
    #[serde(rename_all = "camelCase")]
    Executed {
        /// Always `"remote_ssh"`; proves execution did not fall back locally.
        execution_location: String,
        /// Remote exit code.
        exit_code: i32,
        /// Base64-encoded stdout.
        stdout_base64: String,
        /// Base64-encoded stderr.
        stderr_base64: String,
    },
    /// Disconnected cleanly.
    Disconnected,
}

// ---------------------------------------------------------------------------
// 7. Desktop CUA (`desktop-cua`, D24)
// ---------------------------------------------------------------------------

/// Input actions allowed on an explicitly bound, non-denied desktop window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum DesktopInputAction {
    /// Click at coordinates relative to the bound window's client area.
    #[serde(rename_all = "camelCase")]
    Click {
        /// Horizontal offset inside the bound window.
        x: u32,
        /// Vertical offset inside the bound window.
        y: u32,
    },
    /// Type UTF-8 text into the bound window.
    #[serde(rename_all = "camelCase")]
    TypeText {
        /// Text payload.
        text: String,
    },
    /// Send a key chord (e.g. `"Enter"`, `"Cmd+S"`).
    #[serde(rename_all = "camelCase")]
    KeyChord {
        /// Key chord description.
        chord: String,
    },
}

/// Scoped desktop window control requests (D24).
///
/// The runtime enforces a hard compile-time deny-list excluding Passwords/vault
/// apps, OS login/lock/authentication screens, Rox consent dialogs, and any
/// unselected window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum DesktopCuaRequest {
    /// Bind to the lease's selected window after verifying it is not deny-listed.
    #[serde(rename_all = "camelCase")]
    AttachWindow {
        /// Window identifier.
        window_id: String,
        /// Application bundle identifier.
        app_bundle_id: String,
        /// Current window title (checked against deny-list).
        window_title: String,
    },
    /// Capture a bounded snapshot of the bound selected window.
    #[serde(rename_all = "camelCase")]
    Snapshot {
        /// Target window identifier (must match the bound selected window).
        window_id: String,
        /// Maximum longest side in pixels (clamped to 1568).
        max_dimension_px: u32,
    },
    /// Deliver one input action to the bound selected window.
    #[serde(rename_all = "camelCase")]
    InputAction {
        /// Target window identifier (must match the bound selected window).
        window_id: String,
        /// Action to perform.
        action: DesktopInputAction,
    },
    /// Release control of the bound window.
    ReleaseWindow,
}

/// Desktop CUA response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum DesktopCuaResponse {
    /// Bound to the selected window.
    #[serde(rename_all = "camelCase")]
    Attached {
        /// Bound window identifier.
        window_id: String,
        /// Bound application bundle id.
        app_bundle_id: String,
    },
    /// Bounded snapshot of the selected window.
    #[serde(rename_all = "camelCase")]
    Snapshot {
        /// Window width in pixels.
        width: u32,
        /// Window height in pixels.
        height: u32,
        /// Image MIME type.
        mime: String,
        /// Base64-encoded image bytes.
        data_base64: String,
    },
    /// Input action or release acknowledged.
    Ack,
}
