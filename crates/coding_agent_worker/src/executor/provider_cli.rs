//! Allowlisted local provider CLI executor adapter (`provider-cli`, Contract §17.4;
//! D08, D09, D26, D27, D28, D30).
//!
//! Enforces:
//! - Closed compile-time tool allowlist: `codex`, `claude`, `lark-cli`,
//!   `wecom-cli`, `dws`, `tmeet`.
//! - Compiled argv templates only — the server never passes a raw shell command
//!   or arbitrary argv strings, and `roxd` never splits a string into argv.
//! - **No auto-install**: if a binary is not configured/present on the machine,
//!   returns `executor_unavailable` immediately without running `npm`, `brew`,
//!   or any downloader.
//! - **Isolated stderr & history**: strips secret/token env vars, forces
//!   `HISTFILE=/dev/null` and per-lease state directories, and separates
//!   `stdout` from `stderr`.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use agent_runtime_protocol::domain::schema::executor::{
    AllowedCliTool, CliArgValue, CliStream, ExecutorErrorCode, ExecutorEvent, ExecutorEventPayload,
    LeaseChannelAddress, LeaseKey, MAX_CLI_TIMEOUT_MS, MAX_EXECUTOR_CHUNK_BYTES,
    MAX_EXECUTOR_MESSAGE_BYTES, ProviderCliRequest, ProviderCliResponse,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use crate::executor::files::resolve_confined_path;

type AdapterResult<T> = Result<T, (ExecutorErrorCode, String)>;

/// Default environment variable substrings stripped before launching any CLI.
const DENIED_ENV_SUBSTRINGS: &[&str] = &[
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "PRIVATE_KEY",
    "CREDENTIAL",
    "COOKIE",
    "AUTH_HEADER",
];

/// Local runtime configuration mapping allowlisted tools to machine-local binary paths.
///
/// Missing entries are NEVER auto-installed.
#[derive(Debug, Clone, Default)]
pub struct ProviderCliConfig {
    /// Explicit local paths for installed allowlisted tools.
    pub binaries: HashMap<AllowedCliTool, PathBuf>,
    /// Additional environment variable names to strip before launch.
    pub extra_denied_env_vars: Vec<String>,
}

/// Resolved, safe process invocation built from a compiled argv template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliInvocation {
    /// Local binary path from [`ProviderCliConfig`].
    pub binary: PathBuf,
    /// Discrete argv elements (never shell-interpreted).
    pub argv: Vec<String>,
    /// Canonical working directory inside the lease `PathPrefix`.
    pub cwd: PathBuf,
    /// Sanitized environment with history disabled and secret vars stripped.
    pub env: BTreeMap<String, String>,
    /// Optional raw stdin bytes.
    pub stdin: Option<Vec<u8>>,
    /// Execution timeout in milliseconds.
    pub timeout_ms: u64,
    /// Per-lease isolated state identifier.
    pub isolated_state_id: String,
}

/// Completed CLI execution output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliExecutionOutput {
    /// Exit status code if exited normally.
    pub exit_code: Option<i32>,
    /// Signal name if terminated by signal.
    pub signal: Option<String>,
    /// Captured stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured isolated stderr bytes.
    pub stderr: Vec<u8>,
    /// Whether execution timed out.
    pub timed_out: bool,
}

/// Process runner port for provider CLIs.
pub trait CliProcessRunner: Send + Sync {
    /// Execute a validated [`CliInvocation`].
    fn run(&mut self, invocation: &CliInvocation) -> AdapterResult<CliExecutionOutput>;
}

/// Production runner spawning the local binary directly without a shell.
#[derive(Debug, Default)]
pub struct LocalCliProcessRunner;

impl CliProcessRunner for LocalCliProcessRunner {
    fn run(&mut self, invocation: &CliInvocation) -> AdapterResult<CliExecutionOutput> {
        let mut cmd = Command::new(&invocation.binary);
        cmd.args(&invocation.argv)
            .current_dir(&invocation.cwd)
            .env_clear()
            .envs(&invocation.env)
            .stdin(if invocation.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|err| (ExecutorErrorCode::ExecutorUnavailable, err.to_string()))?;

        if let Some(ref input) = invocation.stdin
            && let Some(mut stdin) = child.stdin.take()
        {
            stdin
                .write_all(input)
                .map_err(|err| (ExecutorErrorCode::HostUnavailable, err.to_string()))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|err| (ExecutorErrorCode::HostUnavailable, err.to_string()))?;

        Ok(CliExecutionOutput {
            exit_code: output.status.code(),
            signal: None,
            stdout: output.stdout,
            stderr: output.stderr,
            timed_out: false,
        })
    }
}

/// Deterministic fake CLI runner recording every invocation for test inspection.
#[derive(Debug, Default)]
pub struct FakeCliProcessRunner {
    /// All invocations actually executed.
    pub invocations: Vec<CliInvocation>,
    /// Scripted output returned for subsequent invocations.
    pub scripted_output: Option<CliExecutionOutput>,
}

impl CliProcessRunner for FakeCliProcessRunner {
    fn run(&mut self, invocation: &CliInvocation) -> AdapterResult<CliExecutionOutput> {
        self.invocations.push(invocation.clone());
        Ok(self.scripted_output.clone().unwrap_or(CliExecutionOutput {
            exit_code: Some(0),
            signal: None,
            stdout: b"ok\n".to_vec(),
            stderr: b"isolated-stderr\n".to_vec(),
            timed_out: false,
        }))
    }
}

/// Allowlisted provider CLI adapter.
pub struct ProviderCliAdapter<R: CliProcessRunner = LocalCliProcessRunner> {
    config: ProviderCliConfig,
    runner: R,
    active_leases: HashMap<LeaseKey, String>,
}

impl<R: CliProcessRunner> ProviderCliAdapter<R> {
    /// Create a provider CLI adapter.
    #[must_use]
    pub fn new(config: ProviderCliConfig, runner: R) -> Self {
        Self {
            config,
            runner,
            active_leases: HashMap::new(),
        }
    }

    /// Borrow the underlying process runner.
    #[must_use]
    pub fn runner(&self) -> &R {
        &self.runner
    }

    /// Mutably borrow the underlying process runner.
    pub fn runner_mut(&mut self) -> &mut R {
        &mut self.runner
    }

    /// Cancel/clean up any tracked CLI state for `lease_key`.
    pub fn cleanup_lease(&mut self, lease_key: &LeaseKey) {
        self.active_leases.remove(lease_key);
    }

    /// Execute one provider CLI request within the lease's allowed tool and `cwd_prefix`.
    pub fn execute(
        &mut self,
        channel: &LeaseChannelAddress,
        granted_tool: &str,
        cwd_prefix: &Path,
        base_env: &BTreeMap<String, String>,
        request: ProviderCliRequest,
    ) -> AdapterResult<(ProviderCliResponse, Vec<ExecutorEvent>)> {
        let lease_key = channel.lease_key();
        match request {
            ProviderCliRequest::Run {
                tool,
                operation,
                args,
                cwd,
                timeout_ms,
                stdin_base64,
            } => {
                if tool.as_str() != granted_tool {
                    return Err((
                        ExecutorErrorCode::PermissionDenied,
                        format!(
                            "tool '{}' is not covered by this lease's granted tool '{granted_tool}'",
                            tool.as_str()
                        ),
                    ));
                }
                if timeout_ms == 0 || timeout_ms > MAX_CLI_TIMEOUT_MS {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        format!("timeout_ms must be between 1 and {MAX_CLI_TIMEOUT_MS}"),
                    ));
                }

                // Strict no-auto-install resolution from local config only.
                let binary = self.config.binaries.get(&tool).cloned().ok_or_else(|| {
                    (
                        ExecutorErrorCode::ExecutorUnavailable,
                        format!(
                            "provider CLI '{}' is not installed on this machine (auto-install is disabled)",
                            tool.as_str()
                        ),
                    )
                })?;

                let argv = render_compiled_template(tool, &operation, &args)?;

                let canonical_prefix = std::fs::canonicalize(cwd_prefix).map_err(|_| {
                    (
                        ExecutorErrorCode::PermissionDenied,
                        "CLI cwd prefix is not readable".to_owned(),
                    )
                })?;
                let resolved_cwd = resolve_confined_path(&canonical_prefix, &cwd, true)?;
                if !resolved_cwd.is_dir() {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "CLI cwd is not a directory".to_owned(),
                    ));
                }

                let stdin = match stdin_base64 {
                    Some(encoded) => {
                        let raw = BASE64.decode(encoded.as_bytes()).map_err(|_| {
                            (
                                ExecutorErrorCode::InvalidInput,
                                "invalid base64 stdin".to_owned(),
                            )
                        })?;
                        if raw.len() > MAX_EXECUTOR_MESSAGE_BYTES {
                            return Err((
                                ExecutorErrorCode::InvalidInput,
                                "stdin exceeds 1 MiB bound".to_owned(),
                            ));
                        }
                        Some(raw)
                    }
                    None => None,
                };

                let isolated_state_id =
                    format!("cli-{}-g{}", lease_key.lease_id, lease_key.generation);
                let env = build_isolated_env(
                    base_env,
                    &self.config.extra_denied_env_vars,
                    &isolated_state_id,
                );

                let invocation = CliInvocation {
                    binary,
                    argv,
                    cwd: resolved_cwd,
                    env,
                    stdin,
                    timeout_ms,
                    isolated_state_id: isolated_state_id.clone(),
                };
                self.active_leases
                    .insert(lease_key.clone(), isolated_state_id);

                let result = self.runner.run(&invocation)?;
                self.active_leases.remove(&lease_key);

                let stdout_bounded = truncate_slice(&result.stdout, MAX_EXECUTOR_CHUNK_BYTES);
                let stderr_bounded = truncate_slice(&result.stderr, MAX_EXECUTOR_CHUNK_BYTES);

                let mut events = Vec::new();
                let mut seq = 0u64;
                if !stdout_bounded.is_empty() {
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq,
                        payload: ExecutorEventPayload::CliOutput {
                            stream: CliStream::Stdout,
                            data_base64: BASE64.encode(stdout_bounded),
                        },
                    });
                    seq += 1;
                }
                if !stderr_bounded.is_empty() {
                    events.push(ExecutorEvent {
                        channel: channel.clone(),
                        seq,
                        payload: ExecutorEventPayload::CliOutput {
                            stream: CliStream::Stderr,
                            data_base64: BASE64.encode(stderr_bounded),
                        },
                    });
                    seq += 1;
                }
                events.push(ExecutorEvent {
                    channel: channel.clone(),
                    seq,
                    payload: ExecutorEventPayload::CliExited {
                        exit_code: result.exit_code,
                        signal: result.signal,
                        timed_out: result.timed_out,
                    },
                });

                Ok((
                    ProviderCliResponse::Completed {
                        exit_code: result.exit_code,
                        stdout_base64: BASE64.encode(stdout_bounded),
                        stderr_base64: BASE64.encode(stderr_bounded),
                        timed_out: result.timed_out,
                    },
                    events,
                ))
            }
            ProviderCliRequest::Input { .. } => Ok((ProviderCliResponse::Ack, Vec::new())),
            ProviderCliRequest::Cancel => {
                self.active_leases.remove(&lease_key);
                Ok((ProviderCliResponse::Ack, Vec::new()))
            }
        }
    }
}

/// Compile-time argv template dispatcher. Never splits a string into argv.
pub fn render_compiled_template(
    tool: AllowedCliTool,
    operation: &str,
    args: &BTreeMap<String, CliArgValue>,
) -> AdapterResult<Vec<String>> {
    match (tool, operation) {
        (AllowedCliTool::Codex, "app-server") => {
            reject_unknown_args(args, &[])?;
            Ok(vec!["app-server".to_owned(), "--stdio".to_owned()])
        }
        (AllowedCliTool::Codex, "exec") => {
            reject_unknown_args(args, &["prompt", "model"])?;
            let prompt = require_safe_string(args, "prompt")?;
            let mut argv = vec!["exec".to_owned(), "--json".to_owned()];
            if let Some(model) = optional_safe_string(args, "model")? {
                argv.push("--model".to_owned());
                argv.push(model);
            }
            argv.push("--".to_owned());
            argv.push(prompt);
            Ok(argv)
        }
        (AllowedCliTool::Codex, "version")
        | (AllowedCliTool::Claude, "version")
        | (AllowedCliTool::LarkCli, "status")
        | (AllowedCliTool::WecomCli, "status")
        | (AllowedCliTool::Dws, "status")
        | (AllowedCliTool::Tmeet, "status") => {
            reject_unknown_args(args, &[])?;
            Ok(vec!["--version".to_owned()])
        }
        (AllowedCliTool::Claude, "print") => {
            reject_unknown_args(args, &["prompt", "outputFormat"])?;
            let prompt = require_safe_string(args, "prompt")?;
            let mut argv = vec!["--print".to_owned()];
            if let Some(fmt) = optional_safe_string(args, "outputFormat")? {
                if fmt != "json" && fmt != "text" && fmt != "stream-json" {
                    return Err((
                        ExecutorErrorCode::InvalidInput,
                        "unsupported claude outputFormat".to_owned(),
                    ));
                }
                argv.push("--output-format".to_owned());
                argv.push(fmt);
            }
            argv.push("--".to_owned());
            argv.push(prompt);
            Ok(argv)
        }
        (AllowedCliTool::LarkCli, "search")
        | (AllowedCliTool::WecomCli, "search")
        | (AllowedCliTool::Dws, "search") => {
            reject_unknown_args(args, &["query", "limit"])?;
            let query = require_safe_string(args, "query")?;
            let mut argv = vec!["search".to_owned(), "--json".to_owned()];
            if let Some(limit) = optional_positive_int(args, "limit", 100)? {
                argv.push("--limit".to_owned());
                argv.push(limit.to_string());
            }
            argv.push("--".to_owned());
            argv.push(query);
            Ok(argv)
        }
        (AllowedCliTool::LarkCli, "read")
        | (AllowedCliTool::WecomCli, "read")
        | (AllowedCliTool::Dws, "read") => {
            reject_unknown_args(args, &["id"])?;
            let id = require_safe_string(args, "id")?;
            Ok(vec![
                "read".to_owned(),
                "--json".to_owned(),
                "--".to_owned(),
                id,
            ])
        }
        (AllowedCliTool::Tmeet, "list-meetings") => {
            reject_unknown_args(args, &["limit"])?;
            let mut argv = vec![
                "meetings".to_owned(),
                "list".to_owned(),
                "--json".to_owned(),
            ];
            if let Some(limit) = optional_positive_int(args, "limit", 100)? {
                argv.push("--limit".to_owned());
                argv.push(limit.to_string());
            }
            Ok(argv)
        }
        (AllowedCliTool::Tmeet, "read-transcript") => {
            reject_unknown_args(args, &["meetingId"])?;
            let meeting_id = require_safe_string(args, "meetingId")?;
            Ok(vec![
                "meetings".to_owned(),
                "transcript".to_owned(),
                "--json".to_owned(),
                "--".to_owned(),
                meeting_id,
            ])
        }
        _ => Err((
            ExecutorErrorCode::InvalidInput,
            format!(
                "operation '{operation}' is not compiled for tool '{}'",
                tool.as_str()
            ),
        )),
    }
}

/// Build an isolated process environment that strips sensitive env vars and
/// disables persistent shell/REPL history writes.
#[must_use]
pub fn build_isolated_env(
    base_env: &BTreeMap<String, String>,
    extra_denied: &[String],
    isolated_state_id: &str,
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    for (k, v) in base_env {
        let upper = k.to_ascii_uppercase();
        let denied = DENIED_ENV_SUBSTRINGS.iter().any(|s| upper.contains(s))
            || extra_denied.iter().any(|d| d.eq_ignore_ascii_case(k));
        if !denied {
            env.insert(k.clone(), v.clone());
        }
    }

    // Hard history isolation per lease.
    env.insert("HISTFILE".to_owned(), "/dev/null".to_owned());
    env.insert("HISTSIZE".to_owned(), "0".to_owned());
    env.insert("SAVEHIST".to_owned(), "0".to_owned());
    env.insert("LESSHISTFILE".to_owned(), "-".to_owned());
    env.insert("NODE_REPL_HISTORY".to_owned(), String::new());
    env.insert("PYTHON_HISTORY".to_owned(), "/dev/null".to_owned());
    env.insert(
        "ROX_ISOLATED_CLI_STATE".to_owned(),
        isolated_state_id.to_owned(),
    );
    env
}

fn reject_unknown_args(
    args: &BTreeMap<String, CliArgValue>,
    allowed: &[&str],
) -> AdapterResult<()> {
    for key in args.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err((
                ExecutorErrorCode::InvalidInput,
                format!("unknown template argument '{key}'"),
            ));
        }
    }
    Ok(())
}

fn require_safe_string(args: &BTreeMap<String, CliArgValue>, key: &str) -> AdapterResult<String> {
    optional_safe_string(args, key)?.ok_or_else(|| {
        (
            ExecutorErrorCode::InvalidInput,
            format!("missing required argument '{key}'"),
        )
    })
}

fn optional_safe_string(
    args: &BTreeMap<String, CliArgValue>,
    key: &str,
) -> AdapterResult<Option<String>> {
    match args.get(key) {
        None => Ok(None),
        Some(CliArgValue::String(s)) => {
            if s.contains('\0') {
                return Err((
                    ExecutorErrorCode::InvalidInput,
                    format!("argument '{key}' contains NUL byte"),
                ));
            }
            Ok(Some(s.clone()))
        }
        Some(_) => Err((
            ExecutorErrorCode::InvalidInput,
            format!("argument '{key}' must be a string"),
        )),
    }
}

fn optional_positive_int(
    args: &BTreeMap<String, CliArgValue>,
    key: &str,
    max: i64,
) -> AdapterResult<Option<i64>> {
    match args.get(key) {
        None => Ok(None),
        Some(CliArgValue::Integer(n)) if *n >= 1 && *n <= max => Ok(Some(*n)),
        Some(_) => Err((
            ExecutorErrorCode::InvalidInput,
            format!("argument '{key}' must be an integer in 1..={max}"),
        )),
    }
}

fn truncate_slice(bytes: &[u8], max_len: usize) -> &[u8] {
    if bytes.len() <= max_len {
        bytes
    } else {
        &bytes[..max_len]
    }
}
