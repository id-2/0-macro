//! SSH remote environment executor adapter (`ssh-env`; D04).
//!
//! Enforces:
//! - Host alias validation (blocks `-o ProxyCommand`, `-F`, and shell metacharacters).
//! - Remote host/instance key SHA-256 verification against the lease scope.
//! - Remote `cwd` containment within `remote_cwd_prefix` (no `..` escape).
//! - **CRITICAL INVARIANT: NO silent fallback to local execution on disconnect.**
//!   When the SSH link disconnects or is unreachable, `Exec` emits
//!   `ExecutorEventPayload::SshDisconnected` and fails loudly with
//!   `ExecutorErrorCode::HostUnavailable`; it NEVER runs commands locally.

use std::collections::HashMap;

use agent_runtime_protocol::domain::schema::executor::{
    ExecutorErrorCode, ExecutorEvent, ExecutorEventPayload, LeaseChannelAddress, LeaseKey,
    MAX_CLI_TIMEOUT_MS, MAX_EXECUTOR_CHUNK_BYTES, SshEnvRequest, SshEnvResponse,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Remote execution result from an [`SshBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteExecResult {
    /// Exit code returned by the remote host.
    pub exit_code: i32,
    /// Captured remote stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured remote stderr bytes.
    pub stderr: Vec<u8>,
}

/// Abstract SSH transport backend (remote only — never falls back to local execution).
pub trait SshBackend: Send + Sync {
    /// Connect to `host_alias`, returning the remote host's verified instance key SHA-256.
    fn connect(&mut self, session_id: &str, host_alias: &str) -> AdapterResult<String>;

    /// Whether the SSH transport for `session_id` is currently connected.
    fn is_connected(&self, session_id: &str) -> bool;

    /// Execute `argv` remotely inside `remote_cwd`.
    fn exec_remote(
        &mut self,
        session_id: &str,
        remote_cwd: &str,
        argv: &[String],
        timeout_ms: u64,
    ) -> AdapterResult<RemoteExecResult>;

    /// Disconnect and tear down the SSH transport.
    fn disconnect(&mut self, session_id: &str);
}

/// Deterministic in-memory SSH backend for offline testing, supporting fault injection
/// of mid-session disconnects to prove zero local fallback.
#[derive(Debug, Default)]
pub struct InMemorySshBackend {
    /// Configured remote hosts: `host_alias -> instance_key_sha256`.
    pub host_keys: HashMap<String, String>,
    connected: HashMap<String, String>,
    /// Count of remote executions actually performed.
    pub remote_exec_count: usize,
    /// Explicitly stays 0 forever — proves no local fallback exists.
    pub local_fallback_count: usize,
}

impl InMemorySshBackend {
    /// Simulate an abrupt SSH link drop for all sessions connected to `host_alias`.
    pub fn drop_host_connections(&mut self, host_alias: &str) {
        self.connected.retain(|_, host| host != host_alias);
    }

    /// Simulate an abrupt SSH link drop for one specific session id.
    pub fn drop_session(&mut self, session_id: &str) {
        self.connected.remove(session_id);
    }
}

impl SshBackend for InMemorySshBackend {
    fn connect(&mut self, session_id: &str, host_alias: &str) -> AdapterResult<String> {
        let key = self.host_keys.get(host_alias).cloned().ok_or_else(|| {
            (
                ExecutorErrorCode::HostUnavailable,
                format!("ssh host '{host_alias}' is unreachable"),
            )
        })?;
        self.connected
            .insert(session_id.to_owned(), host_alias.to_owned());
        Ok(key)
    }

    fn is_connected(&self, session_id: &str) -> bool {
        self.connected.contains_key(session_id)
    }

    fn exec_remote(
        &mut self,
        session_id: &str,
        remote_cwd: &str,
        argv: &[String],
        _timeout_ms: u64,
    ) -> AdapterResult<RemoteExecResult> {
        let Some(host) = self.connected.get(session_id).cloned() else {
            return Err((
                ExecutorErrorCode::HostUnavailable,
                "ssh transport disconnected; refusing local fallback".to_owned(),
            ));
        };
        self.remote_exec_count += 1;
        Ok(RemoteExecResult {
            exit_code: 0,
            stdout: format!("remote:{host}:{remote_cwd}:{}", argv.join(" ")).into_bytes(),
            stderr: Vec::new(),
        })
    }

    fn disconnect(&mut self, session_id: &str) {
        self.connected.remove(session_id);
    }
}

#[derive(Debug)]
struct SshSession {
    session_id: String,
    host_alias: String,
    next_event_seq: u64,
}

/// SSH environment adapter.
pub struct SshEnvAdapter<B: SshBackend = InMemorySshBackend> {
    backend: B,
    sessions: HashMap<LeaseKey, SshSession>,
}

impl<B: SshBackend> SshEnvAdapter<B> {
    /// Create a new SSH environment adapter.
    #[must_use]
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            sessions: HashMap::new(),
        }
    }

    /// Borrow the backend for diagnostics/tests.
    #[must_use]
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably borrow the backend (e.g. to inject a disconnect in tests).
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Disconnect and clean up any SSH session belonging to `lease_key`.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        if let Some(session) = self.sessions.remove(lease_key) {
            self.backend.disconnect(&session.session_id);
        }
    }

    /// Execute one SSH environment request within the lease's bound target.
    pub fn execute(
        &mut self,
        channel: &LeaseChannelAddress,
        granted_host_alias: &str,
        remote_cwd_prefix: &str,
        expected_instance_key_sha256: &str,
        request: SshEnvRequest,
    ) -> AdapterResult<(SshEnvResponse, Vec<ExecutorEvent>)> {
        let lease_key = channel.lease_key();
        let mut events = Vec::new();

        match request {
            SshEnvRequest::Connect {
                host_alias,
                remote_cwd,
            } => {
                validate_host_alias(&host_alias)?;
                if host_alias != granted_host_alias {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "ssh host alias does not match lease target".to_owned(),
                    ));
                }
                validate_remote_cwd(&remote_cwd, remote_cwd_prefix)?;

                let session_id = format!("ssh-{}-g{}", lease_key.lease_id, lease_key.generation);
                let observed_key = self.backend.connect(&session_id, &host_alias)?;
                if observed_key != expected_instance_key_sha256 {
                    self.backend.disconnect(&session_id);
                    return Err((
                        ExecutorErrorCode::InstanceUnverifiable,
                        "remote ssh host instance key mismatch".to_owned(),
                    ));
                }

                self.sessions.insert(
                    lease_key,
                    SshSession {
                        session_id,
                        host_alias: host_alias.clone(),
                        next_event_seq: 0,
                    },
                );
                Ok((
                    SshEnvResponse::Connected {
                        host_alias,
                        verified_instance_key_sha256: observed_key,
                        remote_cwd,
                    },
                    events,
                ))
            }
            SshEnvRequest::Exec {
                host_alias,
                remote_cwd,
                argv,
                timeout_ms,
            } => {
                validate_host_alias(&host_alias)?;
                if host_alias != granted_host_alias {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "ssh host alias does not match lease target".to_owned(),
                    ));
                }
                validate_remote_cwd(&remote_cwd, remote_cwd_prefix)?;
                if argv.is_empty() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "ssh exec argv must not be empty".to_owned(),
                    ));
                }
                if timeout_ms == 0 || timeout_ms > MAX_CLI_TIMEOUT_MS {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        format!("timeout_ms must be between 1 and {MAX_CLI_TIMEOUT_MS}"),
                    ));
                }

                let session = self.sessions.get_mut(&lease_key).ok_or_else(|| {
                    (
                        ExecutorErrorCode::HostUnavailable,
                        "no active ssh connection for this lease; local fallback is forbidden"
                            .to_owned(),
                    )
                })?;

                if session.host_alias != host_alias
                    || !self.backend.is_connected(&session.session_id)
                {
                    let seq = session.next_event_seq;
                    session.next_event_seq += 1;
                    let lost_host = session.host_alias.clone();
                    let _ = self.sessions.remove(&lease_key);
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq,
                        payload: ExecutorEventPayload::SshDisconnected {
                            host_alias: lost_host,
                            reason: "ssh connection lost; refusing silent local fallback"
                                .to_owned(),
                        },
                    });
                    // Return explicit HostUnavailable — NEVER execute locally!
                    return Err((
                        ExecutorErrorCode::HostUnavailable,
                        "ssh transport disconnected; local execution fallback is forbidden"
                            .to_owned(),
                    ));
                }

                let result = self.backend.exec_remote(
                    &session.session_id,
                    &remote_cwd,
                    &argv,
                    timeout_ms,
                )?;

                let stdout = if result.stdout.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    &result.stdout[..MAX_EXECUTOR_CHUNK_BYTES]
                } else {
                    &result.stdout
                };
                let stderr = if result.stderr.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    &result.stderr[..MAX_EXECUTOR_CHUNK_BYTES]
                } else {
                    &result.stderr
                };

                Ok((
                    SshEnvResponse::Executed {
                        execution_location: "remote_ssh".to_owned(),
                        exit_code: result.exit_code,
                        stdout_base64: BASE64.encode(stdout),
                        stderr_base64: BASE64.encode(stderr),
                    },
                    events,
                ))
            }
            SshEnvRequest::Disconnect => {
                self.cleanup_lease(&lease_key);
                Ok((SshEnvResponse::Disconnected, events))
            }
        }
    }
}

/// Validate an SSH host alias to prevent OpenSSH option injection (`-o`, `-F`, spaces).
pub fn validate_host_alias(alias: &str) -> AdapterResult<()> {
    let bytes = alias.as_bytes();
    if bytes.is_empty() || bytes.len() > 128 {
        return Err((
            ExecutorErrorCode::InvalidInput,
            "ssh host alias length out of range".to_owned(),
        ));
    }
    if bytes[0] == b'-' {
        return Err((
            ExecutorErrorCode::InvalidInput,
            "ssh host alias must not start with '-'".to_owned(),
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err((
            ExecutorErrorCode::InvalidInput,
            "ssh host alias contains disallowed characters".to_owned(),
        ));
    }
    Ok(())
}

/// Verify `remote_cwd` stays strictly within `remote_cwd_prefix` with no `..` traversal.
pub fn validate_remote_cwd(remote_cwd: &str, prefix: &str) -> AdapterResult<()> {
    if remote_cwd.contains('\0') || remote_cwd.split('/').any(|seg| seg == "..") {
        return Err((
            ExecutorErrorCode::PermissionDenied,
            "remote cwd contains path traversal".to_owned(),
        ));
    }
    let norm_prefix = prefix.trim_end_matches('/');
    let norm_cwd = remote_cwd.trim_end_matches('/');
    if norm_cwd == norm_prefix || norm_cwd.starts_with(&format!("{norm_prefix}/")) {
        Ok(())
    } else {
        Err((
            ExecutorErrorCode::PermissionDenied,
            "remote cwd is outside lease remote_cwd_prefix".to_owned(),
        ))
    }
}
