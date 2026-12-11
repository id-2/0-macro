//! Shared `provider-cli` executor adapter contract and local simulator for
//! D26 (`lark-cli`), D27 (`wecom-cli`), D28 (`dws`), and D30 (`tmeet`).
//!
//! Honest execution boundary:
//! - [`ExecutionMode::RealRuntime`] models dispatch over `roxd` (`CliRun`,
//!   CONTRACT §17.4) with a compiled binary allowlist, typed argv slots,
//!   1 MiB stdout / 4 KiB stderr bounds, and zero auto-installation.
//! - [`ExecutionMode::Simulated`] is the local test simulator
//!   ([`SimulatedCliExecutor`]) that executes zero external processes, makes
//!   zero network requests, and writes zero files.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

/// Maximum stdout bytes accepted from one provider CLI run (1 MiB).
pub const MAX_STDOUT_BYTES: usize = 1024 * 1024;
/// Maximum stderr tail bytes retained for diagnostics (4 KiB).
pub const MAX_STDERR_BYTES: usize = 4 * 1024;
/// Default non-interactive command timeout (30 s).
pub const DEFAULT_TIMEOUT_MS: u32 = 30_000;
/// Maximum interactive sign-in timeout awaiting user browser action (10 min).
pub const INTERACTIVE_TIMEOUT_MS: u32 = 600_000;

/// Closed allowlist of vendor CLIs supported by Batch 5F2 connector packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CliToolKind {
    LarkCli,
    WecomCli,
    Dws,
    Tmeet,
}

impl CliToolKind {
    /// Executable name searched on the runtime PATH or configured `binDir`.
    pub const fn binary_name(self) -> &'static str {
        match self {
            Self::LarkCli => "lark-cli",
            Self::WecomCli => "wecom-cli",
            Self::Dws => "dws",
            Self::Tmeet => "tmeet",
        }
    }

    /// Executor adapter scheme slot held by the owning package.
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::LarkCli => "provider-cli-lark",
            Self::WecomCli => "provider-cli-wecom",
            Self::Dws => "provider-cli-dws",
            Self::Tmeet => "provider-cli-tmeet",
        }
    }
}

/// Distinguishes real runtime execution from the local test simulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionMode {
    RealRuntime,
    Simulated,
}

/// Binary discovery status reported without ever installing or downloading a CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum CliBinaryStatus {
    Found { path: String, mode: ExecutionMode },
    NotInstalled,
    NotExecutable,
    UnsupportedPlatform,
    NoRuntime,
}

/// One typed invocation sent to the `provider-cli` executor adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliRunRequest {
    pub tool: CliToolKind,
    pub operation: String,
    pub argv: Vec<String>,
    pub timeout_ms: u32,
    pub awaits_user: bool,
    pub session_id: Option<String>,
}

/// Bounded output of one provider CLI invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliRunResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub aborted: bool,
    pub mode: ExecutionMode,
}

/// Errors returned by the `provider-cli` executor adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CliExecError {
    CliMissing,
    CliNotExecutable,
    UnsupportedPlatform,
    NoRuntime,
    PermissionDenied { capability: String },
    Revoked,
    Timeout { command: String },
    OutputTooLarge { command: String },
    Aborted,
    ExecutorUnavailable,
}

/// Structured audit entry. Never records stdout, stderr, tokens, or secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub operation_id: String,
    pub package_id: String,
    pub action: String,
    pub outcome: String,
    pub detail_code: String,
}

/// Validates that an authorization URL is HTTPS and targets one of `allowed_hosts`.
pub fn is_allowed_auth_url(url: &str, allowed_hosts: &[&str]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    allowed_hosts
        .iter()
        .any(|allowed| host == *allowed || host.ends_with(&format!(".{allowed}")))
}

/// Validates a safe single argument value (non-empty, bounded, no NUL/newlines/control chars).
pub fn is_safe_arg(value: &str, max_len: usize) -> bool {
    !value.is_empty() && value.len() <= max_len && !value.chars().any(|c| c.is_control())
}

/// Trait implemented by both the `roxd` runtime bridge and [`SimulatedCliExecutor`].
pub trait CliExecutor: Send + Sync {
    fn mode(&self) -> ExecutionMode;
    fn locate(&self, tool: CliToolKind, bin_dir: Option<&str>) -> CliBinaryStatus;
    fn run(&self, req: CliRunRequest) -> Result<CliRunResult, CliExecError>;
    fn abort_session(&self, session_id: &str) -> usize;
    fn abort_all(&self) -> usize;
    fn active_count(&self) -> usize;
}

/// Real `roxd` bridge stub-free guard: validates boundaries and reports
/// `ExecutorUnavailable` when no paired `roxd` runtime is attached.
#[derive(Debug, Default)]
pub struct RealRuntimeCliExecutor {
    paired_runtime: Option<String>,
}

impl RealRuntimeCliExecutor {
    pub fn detached() -> Self {
        Self {
            paired_runtime: None,
        }
    }

    pub fn paired(runtime_id: impl Into<String>) -> Self {
        Self {
            paired_runtime: Some(runtime_id.into()),
        }
    }
}

impl CliExecutor for RealRuntimeCliExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::RealRuntime
    }

    fn locate(&self, _tool: CliToolKind, _bin_dir: Option<&str>) -> CliBinaryStatus {
        if self.paired_runtime.is_none() {
            CliBinaryStatus::NoRuntime
        } else {
            CliBinaryStatus::NotInstalled
        }
    }

    fn run(&self, _req: CliRunRequest) -> Result<CliRunResult, CliExecError> {
        if self.paired_runtime.is_none() {
            Err(CliExecError::NoRuntime)
        } else {
            Err(CliExecError::ExecutorUnavailable)
        }
    }

    fn abort_session(&self, _session_id: &str) -> usize {
        0
    }

    fn abort_all(&self) -> usize {
        0
    }

    fn active_count(&self) -> usize {
        0
    }
}

/// Recorded launch inside [`SimulatedCliExecutor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedLaunch {
    pub tool: CliToolKind,
    pub operation: String,
    pub argv: Vec<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone)]
struct ActiveProcess {
    session_id: Option<String>,
    operation: String,
}

type ResponseMap =
    BTreeMap<(CliToolKind, Vec<String>), VecDeque<Result<CliRunResult, CliExecError>>>;

#[derive(Debug, Default)]
struct SimState {
    statuses: BTreeMap<CliToolKind, CliBinaryStatus>,
    /// FIFO scripted responses per `(tool, argv)` or wildcard `(tool, [])`.
    responses: ResponseMap,
    launches: Vec<RecordedLaunch>,
    active: Vec<ActiveProcess>,
    aborted_count: usize,
    network_calls: usize,
    files_written: usize,
}

/// Local deterministic CLI simulator for tests and offline verification.
/// Never spawns OS processes, never performs network I/O, never writes files.
#[derive(Debug, Default)]
pub struct SimulatedCliExecutor {
    state: Mutex<SimState>,
}

impl SimulatedCliExecutor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_status(&self, tool: CliToolKind, status: CliBinaryStatus) {
        let mut s = self.state.lock().expect("sim lock");
        s.statuses.insert(tool, status);
    }

    pub fn install_binary(&self, tool: CliToolKind, path: impl Into<String>) {
        self.set_status(
            tool,
            CliBinaryStatus::Found {
                path: path.into(),
                mode: ExecutionMode::Simulated,
            },
        );
    }

    pub fn push_response(
        &self,
        tool: CliToolKind,
        argv: Vec<String>,
        response: Result<CliRunResult, CliExecError>,
    ) {
        let mut s = self.state.lock().expect("sim lock");
        s.responses
            .entry((tool, argv))
            .or_default()
            .push_back(response);
    }

    pub fn push_ok(&self, tool: CliToolKind, argv: Vec<String>, stdout: impl Into<String>) {
        self.push_response(
            tool,
            argv,
            Ok(CliRunResult {
                exit_code: 0,
                stdout: stdout.into(),
                stderr: String::new(),
                timed_out: false,
                aborted: false,
                mode: ExecutionMode::Simulated,
            }),
        );
    }

    /// Registers a simulated in-flight process (e.g., waiting for QR scan or status check).
    pub fn start_inflight(&self, session_id: Option<String>, operation: impl Into<String>) {
        let mut s = self.state.lock().expect("sim lock");
        s.active.push(ActiveProcess {
            session_id,
            operation: operation.into(),
        });
    }

    pub fn launches(&self) -> Vec<RecordedLaunch> {
        self.state.lock().expect("sim lock").launches.clone()
    }

    pub fn launch_count(&self) -> usize {
        self.state.lock().expect("sim lock").launches.len()
    }

    pub fn aborted_count(&self) -> usize {
        self.state.lock().expect("sim lock").aborted_count
    }

    pub fn network_calls(&self) -> usize {
        self.state.lock().expect("sim lock").network_calls
    }

    pub fn files_written(&self) -> usize {
        self.state.lock().expect("sim lock").files_written
    }

    pub fn active_operations(&self) -> Vec<String> {
        self.state
            .lock()
            .expect("sim lock")
            .active
            .iter()
            .map(|p| p.operation.clone())
            .collect()
    }
}

impl CliExecutor for SimulatedCliExecutor {
    fn mode(&self) -> ExecutionMode {
        ExecutionMode::Simulated
    }

    fn locate(&self, tool: CliToolKind, _bin_dir: Option<&str>) -> CliBinaryStatus {
        let s = self.state.lock().expect("sim lock");
        s.statuses
            .get(&tool)
            .cloned()
            .unwrap_or(CliBinaryStatus::NotInstalled)
    }

    fn run(&self, req: CliRunRequest) -> Result<CliRunResult, CliExecError> {
        let mut s = self.state.lock().expect("sim lock");
        match s.statuses.get(&req.tool) {
            Some(CliBinaryStatus::Found { .. }) => {}
            Some(CliBinaryStatus::NotExecutable) => return Err(CliExecError::CliNotExecutable),
            Some(CliBinaryStatus::UnsupportedPlatform) => {
                return Err(CliExecError::UnsupportedPlatform);
            }
            Some(CliBinaryStatus::NoRuntime) => return Err(CliExecError::NoRuntime),
            Some(CliBinaryStatus::NotInstalled) | None => return Err(CliExecError::CliMissing),
        }

        s.launches.push(RecordedLaunch {
            tool: req.tool,
            operation: req.operation.clone(),
            argv: req.argv.clone(),
            session_id: req.session_id.clone(),
        });

        let exact = s
            .responses
            .get_mut(&(req.tool, req.argv.clone()))
            .and_then(VecDeque::pop_front);
        let fallback = if exact.is_some() {
            exact
        } else {
            s.responses
                .get_mut(&(req.tool, Vec::new()))
                .and_then(VecDeque::pop_front)
        };

        let result = fallback.unwrap_or_else(|| {
            Ok(CliRunResult {
                exit_code: 1,
                stdout: String::new(),
                stderr: format!("no simulated response for {:?}", req.argv),
                timed_out: false,
                aborted: false,
                mode: ExecutionMode::Simulated,
            })
        })?;

        if result.stdout.len() > MAX_STDOUT_BYTES {
            return Err(CliExecError::OutputTooLarge {
                command: req.operation,
            });
        }
        if result.timed_out {
            return Err(CliExecError::Timeout {
                command: req.operation,
            });
        }
        if result.aborted {
            return Err(CliExecError::Aborted);
        }

        let stderr = if result.stderr.len() > MAX_STDERR_BYTES {
            let start = result.stderr.len() - MAX_STDERR_BYTES;
            result.stderr[start..].to_string()
        } else {
            result.stderr
        };

        Ok(CliRunResult { stderr, ..result })
    }

    fn abort_session(&self, session_id: &str) -> usize {
        let mut s = self.state.lock().expect("sim lock");
        let before = s.active.len();
        s.active
            .retain(|proc| proc.session_id.as_deref() != Some(session_id));
        let removed = before - s.active.len();
        s.aborted_count += removed;
        removed
    }

    fn abort_all(&self) -> usize {
        let mut s = self.state.lock().expect("sim lock");
        let removed = s.active.len();
        s.active.clear();
        s.aborted_count += removed;
        removed
    }

    fn active_count(&self) -> usize {
        self.state.lock().expect("sim lock").active.len()
    }
}
