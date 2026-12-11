//! Profile-isolated terminal executor adapter (`terminal`, Contract §17.3; D05).
//!
//! Enforces:
//! - Every terminal session belongs to exactly one `(LeaseKey, profile_id)`.
//!   A caller presenting another profile id is refused with `permission_denied`.
//! - The shell binary is selected strictly from local `roxd` configuration,
//!   never supplied by the server.
//! - Initial `cwd` is checked against the lease's `PathPrefix`.
//! - `Stop` or local lease expiry kills the entire process group and removes
//!   the session from the live table.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use agent_runtime_protocol::domain::schema::executor::{
    ExecutorErrorCode, ExecutorEvent, ExecutorEventPayload, LeaseChannelAddress, LeaseKey,
    MAX_EXECUTOR_CHUNK_BYTES, TerminalRequest, TerminalResponse, TerminalSignalKind,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use crate::executor::files::resolve_confined_path;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Local runtime terminal configuration (owned exclusively by the machine).
#[derive(Debug, Clone)]
pub struct TerminalConfig {
    /// Local shell executable path configured on this machine (e.g. `/bin/zsh`).
    pub default_shell: PathBuf,
    /// Maximum backlog bytes retained per terminal for `Attach` replay.
    pub max_backlog_bytes: usize,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            default_shell: PathBuf::from("/bin/sh"),
            max_backlog_bytes: 65_536,
        }
    }
}

/// Handle returned by [`TerminalBackend::spawn`].
#[derive(Debug, Clone)]
pub struct SpawnedProcess {
    /// OS process id / process group leader id.
    pub pid: u32,
    /// Initial output bytes (if any).
    pub initial_output: Vec<u8>,
}

/// Abstract process backend allowing hermetic tests without spawning real OS shells.
pub trait TerminalBackend: Send + Sync {
    /// Spawn a new process group running `shell` in `cwd` with `(cols, rows)`.
    fn spawn(
        &mut self,
        terminal_id: &str,
        shell: &Path,
        cwd: &Path,
        cols: u16,
        rows: u16,
    ) -> AdapterResult<SpawnedProcess>;

    /// Write raw bytes to the terminal stdin, returning any synchronous output echo.
    fn write_input(&mut self, terminal_id: &str, data: &[u8]) -> AdapterResult<Vec<u8>>;

    /// Resize the terminal window.
    fn resize(&mut self, terminal_id: &str, cols: u16, rows: u16) -> AdapterResult<()>;

    /// Deliver a signal to the terminal process group.
    fn signal(&mut self, terminal_id: &str, signal: TerminalSignalKind) -> AdapterResult<()>;

    /// Kill the entire process group and reclaim OS handles.
    fn kill_process_group(&mut self, terminal_id: &str) -> AdapterResult<()>;
}

/// Deterministic in-memory terminal backend for offline tests and `fake_executor`.
#[derive(Debug, Default)]
pub struct InMemoryTerminalBackend {
    next_pid: u32,
    live: HashMap<String, InMemoryTerminalProc>,
    killed_groups: Vec<String>,
}

#[derive(Debug)]
struct InMemoryTerminalProc {
    #[allow(dead_code)]
    pid: u32,
    #[allow(dead_code)]
    shell: PathBuf,
    #[allow(dead_code)]
    cwd: PathBuf,
    cols: u16,
    rows: u16,
    signals: Vec<TerminalSignalKind>,
}

impl InMemoryTerminalBackend {
    /// Create a fresh in-memory backend.
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_pid: 40_000,
            live: HashMap::new(),
            killed_groups: Vec::new(),
        }
    }

    /// Inspect process groups that were terminated (independent test observation).
    #[must_use]
    pub fn killed_groups(&self) -> &[String] {
        &self.killed_groups
    }

    /// Number of currently running process groups.
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live.len()
    }
}

impl TerminalBackend for InMemoryTerminalBackend {
    fn spawn(
        &mut self,
        terminal_id: &str,
        shell: &Path,
        cwd: &Path,
        cols: u16,
        rows: u16,
    ) -> AdapterResult<SpawnedProcess> {
        self.next_pid += 1;
        let pid = self.next_pid;
        self.live.insert(
            terminal_id.to_owned(),
            InMemoryTerminalProc {
                pid,
                shell: shell.to_path_buf(),
                cwd: cwd.to_path_buf(),
                cols,
                rows,
                signals: Vec::new(),
            },
        );
        Ok(SpawnedProcess {
            pid,
            initial_output: Vec::new(),
        })
    }

    fn write_input(&mut self, terminal_id: &str, data: &[u8]) -> AdapterResult<Vec<u8>> {
        if !self.live.contains_key(terminal_id) {
            return Err((
                ExecutorErrorCode::LeaseStale,
                "terminal process is no longer running".to_owned(),
            ));
        }
        Ok(data.to_vec())
    }

    fn resize(&mut self, terminal_id: &str, cols: u16, rows: u16) -> AdapterResult<()> {
        let proc = self.live.get_mut(terminal_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "terminal process is no longer running".to_owned(),
            )
        })?;
        proc.cols = cols;
        proc.rows = rows;
        Ok(())
    }

    fn signal(&mut self, terminal_id: &str, signal: TerminalSignalKind) -> AdapterResult<()> {
        let proc = self.live.get_mut(terminal_id).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "terminal process is no longer running".to_owned(),
            )
        })?;
        proc.signals.push(signal);
        if signal == TerminalSignalKind::Kill {
            self.live.remove(terminal_id);
            self.killed_groups.push(terminal_id.to_owned());
        }
        Ok(())
    }

    fn kill_process_group(&mut self, terminal_id: &str) -> AdapterResult<()> {
        if self.live.remove(terminal_id).is_some() {
            self.killed_groups.push(terminal_id.to_owned());
        }
        Ok(())
    }
}

#[derive(Debug)]
struct TerminalSession {
    terminal_id: String,
    owner_profile_id: String,
    pid: u32,
    backlog: Vec<u8>,
    next_event_seq: u64,
    alive: bool,
}

/// Profile-isolated terminal adapter.
pub struct TerminalAdapter<B: TerminalBackend = InMemoryTerminalBackend> {
    config: TerminalConfig,
    backend: B,
    sessions: HashMap<LeaseKey, TerminalSession>,
}

impl<B: TerminalBackend> TerminalAdapter<B> {
    /// Build a terminal adapter with local config and process backend.
    #[must_use]
    pub fn new(config: TerminalConfig, backend: B) -> Self {
        Self {
            config,
            backend,
            sessions: HashMap::new(),
        }
    }

    /// Borrow the underlying backend (for diagnostics/tests).
    #[must_use]
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Active terminal session count.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.sessions.values().filter(|s| s.alive).count()
    }

    /// Kill the terminal process group bound to `lease_key`, if any.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        if let Some(mut session) = self.sessions.remove(lease_key) {
            session.alive = false;
            let _ = self.backend.kill_process_group(&session.terminal_id);
        }
    }

    /// Execute one terminal request, returning the response and any emitted events.
    pub fn execute(
        &mut self,
        channel: &LeaseChannelAddress,
        lease_owner_profile_id: &str,
        cwd_prefix: &Path,
        request: TerminalRequest,
    ) -> AdapterResult<(TerminalResponse, Vec<ExecutorEvent>)> {
        let lease_key = channel.lease_key();
        let mut events = Vec::new();

        match request {
            TerminalRequest::Spawn {
                profile_id,
                cwd,
                cols,
                rows,
            } => {
                if profile_id != lease_owner_profile_id {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        "terminal spawn profile does not match lease owner profile".to_owned(),
                    ));
                }
                if cols == 0 || rows == 0 {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "terminal dimensions must be non-zero".to_owned(),
                    ));
                }
                if self.sessions.contains_key(&lease_key) {
                    return Err((
                        ExecutorErrorCode::ResourceBusy,
                        "terminal already spawned for this lease".to_owned(),
                    ));
                }

                let canonical_root = std::fs::canonicalize(cwd_prefix).map_err(|_| {
                    (
                        ExecutorErrorCode::PermissionDenied,
                        "terminal cwd prefix is not readable".to_owned(),
                    )
                })?;
                let resolved_cwd = resolve_confined_path(&canonical_root, &cwd, true)?;
                if !resolved_cwd.is_dir() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "terminal cwd is not a directory".to_owned(),
                    ));
                }

                let terminal_id = format!("term-{}-g{}", lease_key.lease_id, lease_key.generation);
                let spawned = self.backend.spawn(
                    &terminal_id,
                    &self.config.default_shell,
                    &resolved_cwd,
                    cols,
                    rows,
                )?;

                let shell_name = self
                    .config
                    .default_shell
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("sh")
                    .to_owned();

                let mut session = TerminalSession {
                    terminal_id: terminal_id.clone(),
                    owner_profile_id: profile_id,
                    pid: spawned.pid,
                    backlog: Vec::new(),
                    next_event_seq: 0,
                    alive: true,
                };
                if !spawned.initial_output.is_empty() {
                    append_backlog(
                        &mut session.backlog,
                        &spawned.initial_output,
                        self.config.max_backlog_bytes,
                    );
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq: session.next_event_seq,
                        payload: ExecutorEventPayload::TerminalOutput {
                            data_base64: BASE64.encode(&spawned.initial_output),
                        },
                    });
                    session.next_event_seq += 1;
                }

                let pid = session.pid;
                self.sessions.insert(lease_key, session);
                Ok((
                    TerminalResponse::Spawned {
                        terminal_id,
                        pid,
                        shell: shell_name,
                    },
                    events,
                ))
            }
            TerminalRequest::Attach { profile_id } => {
                let session = self.require_owned_session(&lease_key, &profile_id)?;
                Ok((
                    TerminalResponse::Attached {
                        terminal_id: session.terminal_id.clone(),
                        backlog_base64: BASE64.encode(&session.backlog),
                        alive: session.alive,
                    },
                    events,
                ))
            }
            TerminalRequest::Input {
                profile_id,
                seq: _,
                data_base64,
            } => {
                let raw = BASE64.decode(data_base64.as_bytes()).map_err(|_| {
                    (
                        ExecutorErrorCode::InvalidInput,
                        "invalid base64 terminal input".to_owned(),
                    )
                })?;
                if raw.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "terminal input exceeds chunk size bound".to_owned(),
                    ));
                }
                let terminal_id = self
                    .require_owned_session(&lease_key, &profile_id)?
                    .terminal_id
                    .clone();
                let echoed = self.backend.write_input(&terminal_id, &raw)?;
                if !echoed.is_empty() {
                    let session = self.sessions.get_mut(&lease_key).expect("verified");
                    append_backlog(&mut session.backlog, &echoed, self.config.max_backlog_bytes);
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq: session.next_event_seq,
                        payload: ExecutorEventPayload::TerminalOutput {
                            data_base64: BASE64.encode(&echoed),
                        },
                    });
                    session.next_event_seq += 1;
                }
                Ok((TerminalResponse::Ack, events))
            }
            TerminalRequest::Resize {
                profile_id,
                cols,
                rows,
            } => {
                if cols == 0 || rows == 0 {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "terminal dimensions must be non-zero".to_owned(),
                    ));
                }
                let terminal_id = self
                    .require_owned_session(&lease_key, &profile_id)?
                    .terminal_id
                    .clone();
                self.backend.resize(&terminal_id, cols, rows)?;
                Ok((TerminalResponse::Ack, events))
            }
            TerminalRequest::Signal { profile_id, signal } => {
                let terminal_id = self
                    .require_owned_session(&lease_key, &profile_id)?
                    .terminal_id
                    .clone();
                self.backend.signal(&terminal_id, signal)?;
                if signal == TerminalSignalKind::Kill {
                    let session = self.sessions.get_mut(&lease_key).expect("verified");
                    session.alive = false;
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq: session.next_event_seq,
                        payload: ExecutorEventPayload::TerminalExited {
                            exit_code: None,
                            signal: Some("SIGKILL".to_owned()),
                        },
                    });
                    session.next_event_seq += 1;
                }
                Ok((TerminalResponse::Ack, events))
            }
            TerminalRequest::Stop { profile_id } => {
                let terminal_id = self
                    .require_owned_session(&lease_key, &profile_id)?
                    .terminal_id
                    .clone();
                self.backend.kill_process_group(&terminal_id)?;
                if let Some(mut session) = self.sessions.remove(&lease_key) {
                    session.alive = false;
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq: session.next_event_seq,
                        payload: ExecutorEventPayload::TerminalExited {
                            exit_code: Some(0),
                            signal: Some("SIGTERM".to_owned()),
                        },
                    });
                }
                Ok((TerminalResponse::Ack, events))
            }
        }
    }

    fn require_owned_session(
        &self,
        lease_key: &LeaseKey,
        caller_profile_id: &str,
    ) -> AdapterResult<&TerminalSession> {
        let session = self.sessions.get(lease_key).ok_or_else(|| {
            (
                ExecutorErrorCode::LeaseStale,
                "no active terminal session for this lease".to_owned(),
            )
        })?;
        if session.owner_profile_id != caller_profile_id {
            return Err((
                ExecutorErrorCode::PermissionDenied,
                "terminal session is isolated to another profile".to_owned(),
            ));
        }
        Ok(session)
    }
}

fn append_backlog(backlog: &mut Vec<u8>, chunk: &[u8], max_bytes: usize) {
    backlog.extend_from_slice(chunk);
    if backlog.len() > max_bytes {
        let drop_len = backlog.len() - max_bytes;
        backlog.drain(..drop_len);
    }
}
