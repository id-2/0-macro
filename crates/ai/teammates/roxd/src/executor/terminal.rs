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

use agent_runtime_protocol_core::schema::executor::{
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

/// Default output buffer capacity for [`LocalPtyTerminalBackend`].
const DEFAULT_PTY_BUFFER_BYTES: usize = 65_536;

/// Constant Python 3 PTY relay taking `(shell, cols, rows)` strictly via `sys.argv`.
#[cfg(unix)]
const PYTHON_PTY_RELAY: &str = r#"import fcntl, os, pty, select, signal, struct, sys, termios
shell = sys.argv[1]
cols = int(sys.argv[2])
rows = int(sys.argv[3])
master_fd, slave_fd = pty.openpty()
fcntl.ioctl(slave_fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
pid = os.fork()
if pid == 0:
    os.setsid()
    fcntl.ioctl(slave_fd, termios.TIOCSCTTY, 0)
    os.dup2(slave_fd, 0)
    os.dup2(slave_fd, 1)
    os.dup2(slave_fd, 2)
    os.close(master_fd)
    os.close(slave_fd)
    os.execv(shell, [shell])
os.close(slave_fd)
def _fwd(signum, _frame):
    try:
        os.killpg(pid, signum)
    except OSError:
        pass
for _sig in (signal.SIGINT, signal.SIGTERM):
    signal.signal(_sig, _fwd)
in_fd = sys.stdin.fileno()
out_fd = sys.stdout.fileno()
stdin_open = True
try:
    while True:
        rfds = [master_fd] + ([in_fd] if stdin_open else [])
        readable, _, _ = select.select(rfds, [], [], 0.2)
        if in_fd in readable:
            chunk = os.read(in_fd, 4096)
            if not chunk:
                stdin_open = False
            else:
                os.write(master_fd, chunk)
        if master_fd in readable:
            try:
                data = os.read(master_fd, 4096)
            except OSError:
                break
            if not data:
                break
            os.write(out_fd, data)
        wpid, _ = os.waitpid(pid, os.WNOHANG)
        if wpid == pid:
            while True:
                r2, _, _ = select.select([master_fd], [], [], 0.05)
                if not r2:
                    break
                try:
                    tail = os.read(master_fd, 4096)
                except OSError:
                    break
                if not tail:
                    break
                os.write(out_fd, tail)
            break
finally:
    try:
        os.killpg(pid, signal.SIGKILL)
    except OSError:
        pass
    try:
        os.waitpid(pid, 0)
    except OSError:
        pass
    os.close(master_fd)
"#;

#[cfg(unix)]
struct LocalPtyProcess {
    pid: u32,
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    output_buf: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    cols: u16,
    rows: u16,
    _reader: Option<std::thread::JoinHandle<()>>,
}

/// Real OS-backed PTY terminal backend spawning isolated process groups.
///
/// Uses a constant Python 3 `pty.openpty()` relay receiving `(shell, cols, rows)`
/// via discrete `argv` (zero shell string interpolation), keeps a bounded
/// non-blocking output buffer, tracks resize metadata, and terminates the entire
/// process group on stop or drop.
pub struct LocalPtyTerminalBackend {
    max_buffer_bytes: usize,
    #[cfg(unix)]
    live: HashMap<String, LocalPtyProcess>,
}

impl Default for LocalPtyTerminalBackend {
    fn default() -> Self {
        Self::new(DEFAULT_PTY_BUFFER_BYTES)
    }
}

impl LocalPtyTerminalBackend {
    /// Create a local PTY backend retaining up to `max_buffer_bytes` per session.
    #[must_use]
    pub fn new(max_buffer_bytes: usize) -> Self {
        Self {
            max_buffer_bytes: max_buffer_bytes.max(1024),
            #[cfg(unix)]
            live: HashMap::new(),
        }
    }

    /// Drain bytes collected asynchronously from the PTY output reader thread.
    pub fn drain_output(&mut self, terminal_id: &str) -> AdapterResult<Vec<u8>> {
        #[cfg(unix)]
        {
            let proc = self.live.get(terminal_id).ok_or_else(|| {
                (
                    ExecutorErrorCode::LeaseStale,
                    "terminal process is no longer running".to_owned(),
                )
            })?;
            let mut buf = proc
                .output_buf
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            Ok(std::mem::take(&mut *buf))
        }
        #[cfg(not(unix))]
        {
            let _ = terminal_id;
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "local PTY backend is only supported on Unix platforms".to_owned(),
            ))
        }
    }

    /// Last recorded `(cols, rows)` resize metadata for `terminal_id`.
    #[must_use]
    pub fn dimensions(&self, terminal_id: &str) -> Option<(u16, u16)> {
        #[cfg(unix)]
        {
            self.live.get(terminal_id).map(|p| (p.cols, p.rows))
        }
        #[cfg(not(unix))]
        {
            let _ = terminal_id;
            None
        }
    }

    /// Find `python3` on `PATH` without invoking a shell.
    #[cfg(unix)]
    fn find_python3() -> Option<PathBuf> {
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("python3");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    #[cfg(unix)]
    fn send_group_signal(pid: u32, signal: rustix::process::Signal) {
        if let Some(pgid) = rustix::process::Pid::from_raw(pid.cast_signed()) {
            let _ = rustix::process::kill_process_group(pgid, signal);
        }
    }
}

impl Drop for LocalPtyTerminalBackend {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let ids: Vec<String> = self.live.keys().cloned().collect();
            for id in ids {
                let _ = self.kill_process_group(&id);
            }
        }
    }
}

impl TerminalBackend for LocalPtyTerminalBackend {
    fn spawn(
        &mut self,
        terminal_id: &str,
        shell: &Path,
        cwd: &Path,
        cols: u16,
        rows: u16,
    ) -> AdapterResult<SpawnedProcess> {
        #[cfg(unix)]
        {
            use std::io::Read as _;
            use std::os::unix::process::CommandExt as _;
            use std::process::{Command, Stdio};

            if !shell.is_file() {
                return Err((
                    ExecutorErrorCode::ExecutorUnavailable,
                    format!("configured shell '{}' does not exist", shell.display()),
                ));
            }
            let python3 = Self::find_python3().ok_or_else(|| {
                (
                    ExecutorErrorCode::ExecutorUnavailable,
                    "python3 is required for LocalPtyTerminalBackend but was not found on PATH"
                        .to_owned(),
                )
            })?;

            let mut cmd = Command::new(python3);
            cmd.arg("-u")
                .arg("-c")
                .arg(PYTHON_PTY_RELAY)
                .arg(shell)
                .arg(cols.to_string())
                .arg(rows.to_string())
                .current_dir(cwd)
                .env("TERM", "xterm-256color")
                .env("COLUMNS", cols.to_string())
                .env("LINES", rows.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .process_group(0);

            let mut child = cmd.spawn().map_err(|err| {
                (
                    ExecutorErrorCode::ExecutorUnavailable,
                    format!("failed to spawn local PTY process: {err}"),
                )
            })?;
            let pid = child.id();
            let stdin = child.stdin.take();
            let stdout = child.stdout.take();
            let output_buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let max_bytes = self.max_buffer_bytes;

            let reader = stdout.map(|mut out| {
                let buf = std::sync::Arc::clone(&output_buf);
                std::thread::spawn(move || {
                    let mut chunk = [0_u8; 4096];
                    loop {
                        match out.read(&mut chunk) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                let mut guard =
                                    buf.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                                append_backlog(&mut guard, &chunk[..n], max_bytes);
                            }
                        }
                    }
                })
            });

            self.live.insert(
                terminal_id.to_owned(),
                LocalPtyProcess {
                    pid,
                    child,
                    stdin,
                    output_buf,
                    cols,
                    rows,
                    _reader: reader,
                },
            );
            Ok(SpawnedProcess {
                pid,
                initial_output: Vec::new(),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (terminal_id, shell, cwd, cols, rows);
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "local PTY backend is only supported on Unix platforms".to_owned(),
            ))
        }
    }

    fn write_input(&mut self, terminal_id: &str, data: &[u8]) -> AdapterResult<Vec<u8>> {
        #[cfg(unix)]
        {
            use std::io::Write as _;

            let proc = self.live.get_mut(terminal_id).ok_or_else(|| {
                (
                    ExecutorErrorCode::LeaseStale,
                    "terminal process is no longer running".to_owned(),
                )
            })?;
            if let Some(stdin) = proc.stdin.as_mut() {
                stdin.write_all(data).map_err(|err| {
                    (
                        ExecutorErrorCode::HostUnavailable,
                        format!("failed writing to terminal stdin: {err}"),
                    )
                })?;
                stdin.flush().map_err(|err| {
                    (
                        ExecutorErrorCode::HostUnavailable,
                        format!("failed flushing terminal stdin: {err}"),
                    )
                })?;
            } else {
                return Err((
                    ExecutorErrorCode::LeaseStale,
                    "terminal stdin is closed".to_owned(),
                ));
            }
            let mut buf = proc
                .output_buf
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            Ok(std::mem::take(&mut *buf))
        }
        #[cfg(not(unix))]
        {
            let _ = (terminal_id, data);
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "local PTY backend is only supported on Unix platforms".to_owned(),
            ))
        }
    }

    fn resize(&mut self, terminal_id: &str, cols: u16, rows: u16) -> AdapterResult<()> {
        #[cfg(unix)]
        {
            if cols == 0 || rows == 0 {
                return Err((
                    ExecutorErrorCode::InvalidInput,
                    "terminal dimensions must be non-zero".to_owned(),
                ));
            }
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
        #[cfg(not(unix))]
        {
            let _ = (terminal_id, cols, rows);
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "local PTY backend is only supported on Unix platforms".to_owned(),
            ))
        }
    }

    fn signal(&mut self, terminal_id: &str, signal: TerminalSignalKind) -> AdapterResult<()> {
        #[cfg(unix)]
        {
            let pid = self
                .live
                .get(terminal_id)
                .ok_or_else(|| {
                    (
                        ExecutorErrorCode::LeaseStale,
                        "terminal process is no longer running".to_owned(),
                    )
                })?
                .pid;
            let sig = match signal {
                TerminalSignalKind::Interrupt => rustix::process::Signal::INT,
                TerminalSignalKind::Terminate => rustix::process::Signal::TERM,
                TerminalSignalKind::Kill => rustix::process::Signal::KILL,
            };
            Self::send_group_signal(pid, sig);
            if signal == TerminalSignalKind::Kill {
                let _ = self.kill_process_group(terminal_id);
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = (terminal_id, signal);
            Err((
                ExecutorErrorCode::ExecutorUnavailable,
                "local PTY backend is only supported on Unix platforms".to_owned(),
            ))
        }
    }

    fn kill_process_group(&mut self, terminal_id: &str) -> AdapterResult<()> {
        #[cfg(unix)]
        {
            if let Some(mut proc) = self.live.remove(terminal_id) {
                drop(proc.stdin.take());
                Self::send_group_signal(proc.pid, rustix::process::Signal::KILL);
                let _ = proc.child.kill();
                let _ = proc.child.wait();
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = terminal_id;
            Ok(())
        }
    }
}

#[cfg(all(test, unix))]
mod local_pty_tests {
    use super::*;

    #[test]
    fn local_pty_rejects_missing_shell_honestly() {
        let mut backend = LocalPtyTerminalBackend::default();
        let err = backend
            .spawn(
                "term-missing",
                Path::new("/nonexistent/shell-binary-xyz"),
                Path::new("/tmp"),
                80,
                24,
            )
            .expect_err("missing shell must fail");
        assert_eq!(err.0, ExecutorErrorCode::ExecutorUnavailable);
    }

    #[test]
    fn local_pty_spawn_resize_write_and_cleanup() {
        if LocalPtyTerminalBackend::find_python3().is_none() {
            return;
        }
        let mut backend = LocalPtyTerminalBackend::default();
        let dir = tempfile::tempdir().expect("tempdir");
        let spawned = backend
            .spawn("term-1", Path::new("/bin/sh"), dir.path(), 80, 24)
            .expect("spawn succeeds");
        assert!(spawned.pid > 0);
        assert_eq!(backend.dimensions("term-1"), Some((80, 24)));

        backend.resize("term-1", 120, 40).expect("resize succeeds");
        assert_eq!(backend.dimensions("term-1"), Some((120, 40)));

        backend
            .write_input("term-1", b"echo roxd-pty-ok\n")
            .expect("input writes");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut captured = Vec::new();
        while std::time::Instant::now() < deadline {
            captured.extend(backend.drain_output("term-1").expect("drain succeeds"));
            if String::from_utf8_lossy(&captured).contains("roxd-pty-ok") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(
            String::from_utf8_lossy(&captured).contains("roxd-pty-ok"),
            "expected echoed marker, got {:?}",
            String::from_utf8_lossy(&captured)
        );

        backend
            .kill_process_group("term-1")
            .expect("cleanup succeeds");
        assert!(backend.dimensions("term-1").is_none());
    }
}
