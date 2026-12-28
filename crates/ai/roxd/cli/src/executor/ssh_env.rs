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

use agent_runtime_protocol_core::schema::executor::{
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

/// Configuration for [`OpenSshBackend`], failing closed on missing pins or allowlists.
#[derive(Debug, Clone)]
pub struct OpenSshConfig {
    /// Local `ssh` executable path (defaults to `ssh`).
    pub ssh_binary: std::path::PathBuf,
    /// Local `ssh-keygen` executable path used to verify pinned host keys.
    pub ssh_keygen_binary: std::path::PathBuf,
    /// Explicit host alias allowlist; empty refuses every connection.
    pub allowed_hosts: Vec<String>,
    /// Path to a pinned `known_hosts` file containing verified host keys.
    pub pinned_known_hosts_file: std::path::PathBuf,
    /// Expected lowercase hex SHA-256 host key fingerprint per allowed host alias.
    pub pinned_host_fingerprints: HashMap<String, String>,
    /// Connection timeout in seconds (clamped `1..=60`).
    pub connect_timeout_secs: u64,
}

impl OpenSshConfig {
    /// Create a fail-closed config backed by `pinned_known_hosts_file`.
    #[must_use]
    pub fn new(pinned_known_hosts_file: std::path::PathBuf) -> Self {
        Self {
            ssh_binary: std::path::PathBuf::from("ssh"),
            ssh_keygen_binary: std::path::PathBuf::from("ssh-keygen"),
            allowed_hosts: Vec::new(),
            pinned_known_hosts_file,
            pinned_host_fingerprints: HashMap::new(),
            connect_timeout_secs: 10,
        }
    }
}

/// Real OS-backed OpenSSH backend enforcing strict host-key pinning, host
/// allowlists, batch mode, and zero silent local fallback on failure.
pub struct OpenSshBackend {
    config: OpenSshConfig,
    connected: HashMap<String, String>,
}

impl OpenSshBackend {
    /// Create a new hardened OpenSSH backend.
    #[must_use]
    pub fn new(config: OpenSshConfig) -> Self {
        Self {
            config,
            connected: HashMap::new(),
        }
    }

    /// Borrow the active configuration.
    #[must_use]
    pub fn config(&self) -> &OpenSshConfig {
        &self.config
    }

    /// Quote a single token safely for POSIX remote shell command transport.
    fn posix_single_quote(arg: &str) -> AdapterResult<String> {
        if arg.contains('\0') {
            return Err((
                ExecutorErrorCode::InvalidInput,
                "ssh argument contains NUL byte".to_owned(),
            ));
        }
        let mut out = String::with_capacity(arg.len() + 2);
        out.push('\'');
        for ch in arg.chars() {
            if ch == '\'' {
                out.push_str("'\\''");
            } else {
                out.push(ch);
            }
        }
        out.push('\'');
        Ok(out)
    }

    /// Verify `host_alias` appears in `pinned_known_hosts_file` and return its
    /// lowercase hex SHA-256 fingerprint.
    fn verify_pinned_host_key(&self, host_alias: &str) -> AdapterResult<String> {
        if !self.config.pinned_known_hosts_file.is_file() {
            return Err((
                ExecutorErrorCode::ExecutorUnavailable,
                format!(
                    "pinned known_hosts file '{}' does not exist",
                    self.config.pinned_known_hosts_file.display()
                ),
            ));
        }
        let expected_hex = self
            .config
            .pinned_host_fingerprints
            .get(host_alias)
            .map(|s| s.to_ascii_lowercase())
            .ok_or_else(|| {
                (
                    ExecutorErrorCode::InstanceUnverifiable,
                    format!("no pinned host key fingerprint configured for '{host_alias}'"),
                )
            })?;

        let output = std::process::Command::new(&self.config.ssh_keygen_binary)
            .arg("-l")
            .arg("-E")
            .arg("sha256")
            .arg("-f")
            .arg(&self.config.pinned_known_hosts_file)
            .arg("-F")
            .arg(host_alias)
            .output()
            .map_err(|err| {
                (
                    ExecutorErrorCode::ExecutorUnavailable,
                    format!("failed running ssh-keygen for host-key pin check: {err}"),
                )
            })?;

        if !output.status.success() {
            return Err((
                ExecutorErrorCode::InstanceUnverifiable,
                format!("host '{host_alias}' is not present in pinned known_hosts"),
            ));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if let Some(token) = line.split_whitespace().find(|t| t.starts_with("SHA256:")) {
                let encoded = token.trim_start_matches("SHA256:");
                if let Ok(bytes) = base64::engine::general_purpose::STANDARD_NO_PAD.decode(encoded)
                {
                    let observed_hex = hex::encode(bytes);
                    if observed_hex == expected_hex {
                        return Ok(observed_hex);
                    }
                }
            }
        }
        Err((
            ExecutorErrorCode::InstanceUnverifiable,
            format!("pinned known_hosts fingerprint for '{host_alias}' did not match expected pin"),
        ))
    }

    fn read_capped<R: std::io::Read + Send + 'static>(
        stream: R,
    ) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let _ = std::io::Read::read_to_end(
                &mut stream.take(MAX_EXECUTOR_CHUNK_BYTES as u64),
                &mut out,
            );
            out
        })
    }
}

impl SshBackend for OpenSshBackend {
    fn connect(&mut self, session_id: &str, host_alias: &str) -> AdapterResult<String> {
        validate_host_alias(host_alias)?;
        if !self.config.allowed_hosts.iter().any(|h| h == host_alias) {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                format!("ssh host '{host_alias}' is not in the explicit allowlist"),
            ));
        }
        let verified_hex = self.verify_pinned_host_key(host_alias)?;
        self.connected
            .insert(session_id.to_owned(), host_alias.to_owned());
        Ok(verified_hex)
    }

    fn is_connected(&self, session_id: &str) -> bool {
        self.connected.contains_key(session_id)
    }

    fn exec_remote(
        &mut self,
        session_id: &str,
        remote_cwd: &str,
        argv: &[String],
        timeout_ms: u64,
    ) -> AdapterResult<RemoteExecResult> {
        let Some(host_alias) = self.connected.get(session_id).cloned() else {
            return Err((
                ExecutorErrorCode::HostUnavailable,
                "ssh transport disconnected; refusing local fallback".to_owned(),
            ));
        };
        if argv.is_empty() {
            return Err((
                ExecutorErrorCode::InvalidInput,
                "ssh exec argv must not be empty".to_owned(),
            ));
        }

        let quoted_cwd = Self::posix_single_quote(remote_cwd)?;
        let mut quoted_argv = Vec::with_capacity(argv.len());
        for arg in argv {
            quoted_argv.push(Self::posix_single_quote(arg)?);
        }
        let remote_cmd = format!("cd -- {quoted_cwd} && exec {}", quoted_argv.join(" "));
        let connect_timeout = self.config.connect_timeout_secs.clamp(1, 60);

        let mut child = std::process::Command::new(&self.config.ssh_binary)
            .arg("-o")
            .arg("BatchMode=yes")
            .arg("-o")
            .arg("StrictHostKeyChecking=yes")
            .arg("-o")
            .arg(format!(
                "UserKnownHostsFile={}",
                self.config.pinned_known_hosts_file.display()
            ))
            .arg("-o")
            .arg("GlobalKnownHostsFile=/dev/null")
            .arg("-o")
            .arg("ClearAllForwardings=yes")
            .arg("-o")
            .arg("ForwardAgent=no")
            .arg("-o")
            .arg(format!("ConnectTimeout={connect_timeout}"))
            .arg("-T")
            .arg("--")
            .arg(&host_alias)
            .arg(&remote_cmd)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|err| {
                self.connected.remove(session_id);
                (
                    ExecutorErrorCode::HostUnavailable,
                    format!("failed spawning ssh client (no local fallback): {err}"),
                )
            })?;

        let stdout_handle = child.stdout.take().map(Self::read_capped);
        let stderr_handle = child.stderr.take().map(Self::read_capped);
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);

        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if std::time::Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    self.connected.remove(session_id);
                    return Err((
                        ExecutorErrorCode::HostUnavailable,
                        "ssh remote command timed out; local fallback is forbidden".to_owned(),
                    ));
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    self.connected.remove(session_id);
                    return Err((
                        ExecutorErrorCode::HostUnavailable,
                        format!("failed waiting on ssh process: {err}"),
                    ));
                }
            }
        };

        let stdout = stdout_handle
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        let stderr = stderr_handle
            .and_then(|h| h.join().ok())
            .unwrap_or_default();
        let exit_code = status.code().unwrap_or(255);
        if exit_code == 255 {
            self.connected.remove(session_id);
            let msg = String::from_utf8_lossy(&stderr).trim().to_owned();
            return Err((
                ExecutorErrorCode::HostUnavailable,
                if msg.is_empty() {
                    "ssh transport error (exit 255); local fallback is forbidden".to_owned()
                } else {
                    msg
                },
            ));
        }

        Ok(RemoteExecResult {
            exit_code,
            stdout,
            stderr,
        })
    }

    fn disconnect(&mut self, session_id: &str) {
        self.connected.remove(session_id);
    }
}

#[cfg(test)]
mod openssh_tests {
    use super::*;

    #[test]
    fn openssh_refuses_unlisted_hosts_and_missing_known_hosts() {
        let missing_kh = std::path::PathBuf::from("/nonexistent/known_hosts_xyz");
        let mut backend = OpenSshBackend::new(OpenSshConfig::new(missing_kh.clone()));
        let err = backend
            .connect("s1", "build-box")
            .expect_err("empty allowlist must fail");
        assert_eq!(err.0, ExecutorErrorCode::PermissionDenied);

        let mut cfg = OpenSshConfig::new(missing_kh);
        cfg.allowed_hosts.push("build-box".to_owned());
        let mut backend = OpenSshBackend::new(cfg);
        let err = backend
            .connect("s1", "build-box")
            .expect_err("missing known_hosts must fail closed");
        assert_eq!(err.0, ExecutorErrorCode::ExecutorUnavailable);
    }

    #[test]
    fn openssh_exec_without_connection_never_falls_back_locally() {
        let mut backend =
            OpenSshBackend::new(OpenSshConfig::new(std::path::PathBuf::from("/dev/null")));
        let err = backend
            .exec_remote("missing", "/tmp", &["echo".to_owned(), "hi".to_owned()], 5000)
            .expect_err("unconnected exec must refuse");
        assert_eq!(err.0, ExecutorErrorCode::HostUnavailable);
    }

    #[test]
    fn openssh_quotes_single_quotes_safely() {
        let quoted = OpenSshBackend::posix_single_quote("a'b;rm -rf /").expect("quoted");
        assert_eq!(quoted, "'a'\\''b;rm -rf /'");
    }
}
