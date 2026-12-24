use crate::executor_adapters::{ExecutorError, ExecutorErrorCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Maximum raw payload chunk size matching `roxd` Contract 17.1.
pub const MAX_EXECUTOR_CHUNK_BYTES: usize = 262_144;

/// Handler names exported by this server module.
pub const HANDLERS: &[&str] = &[
    "terminalAdapter",
    "toolTerminalOpen",
    "toolTerminalSend",
    "toolTerminalRead",
    "toolTerminalSignal",
    "toolTerminalClose",
    "toolTerminalList",
];

/// Who currently owns write input to a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalController {
    Agent,
    User,
}

/// Lifecycle state of a terminal instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalStatus {
    Running,
    Exited,
    Closed,
}

/// Signals supported by `terminal_signal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TerminalSignal {
    Sigint,
    Sigterm,
    Sigkill,
}

/// Signal kind matching `roxd` Contract 17.3 `TerminalSignalKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalSignalKind {
    Interrupt,
    Terminate,
    Kill,
}

impl TerminalSignalKind {
    pub fn to_signal(self) -> TerminalSignal {
        match self {
            Self::Interrupt => TerminalSignal::Sigint,
            Self::Terminate => TerminalSignal::Sigterm,
            Self::Kill => TerminalSignal::Sigkill,
        }
    }

    pub fn signal_name(self) -> &'static str {
        match self {
            Self::Interrupt => "SIGINT",
            Self::Terminate => "SIGTERM",
            Self::Kill => "SIGKILL",
        }
    }
}

/// PTY terminal request matching `roxd` Contract 17.3 `TerminalRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum TerminalPtyRequest {
    #[serde(rename_all = "camelCase")]
    Spawn {
        profile_id: String,
        cwd: String,
        cols: u16,
        rows: u16,
    },
    #[serde(rename_all = "camelCase")]
    Attach { profile_id: String },
    #[serde(rename_all = "camelCase")]
    Input {
        profile_id: String,
        seq: u64,
        data_base64: String,
    },
    #[serde(rename_all = "camelCase")]
    Resize {
        profile_id: String,
        cols: u16,
        rows: u16,
    },
    #[serde(rename_all = "camelCase")]
    Signal {
        profile_id: String,
        signal: TerminalSignalKind,
    },
    #[serde(rename_all = "camelCase")]
    Stop { profile_id: String },
}

/// PTY terminal response matching `roxd` Contract 17.3 `TerminalResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "camelCase")]
pub enum TerminalPtyResponse {
    #[serde(rename_all = "camelCase")]
    Spawned {
        terminal_id: String,
        pid: u32,
        shell: String,
    },
    #[serde(rename_all = "camelCase")]
    Attached {
        terminal_id: String,
        backlog_base64: String,
        alive: bool,
    },
    Ack,
}

/// Asynchronous PTY terminal events matching `roxd` Contract 17.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum TerminalPtyEvent {
    #[serde(rename_all = "camelCase")]
    TerminalOutput { data_base64: String },
    #[serde(rename_all = "camelCase")]
    TerminalExited {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        signal: Option<String>,
    },
}

/// Caller identity established by the Rox host (never taken from tool arguments).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalCaller {
    pub profile_id: String,
    pub user_id: String,
    pub session_id: String,
    pub agent_id: String,
    pub is_subagent: bool,
    pub has_process_launch: bool,
}

/// Configuration for the terminal service.
#[derive(Debug, Clone)]
pub struct TerminalConfig {
    pub max_agent_terminals: usize,
    pub max_read_bytes: usize,
    pub lease_ttl_ms: u64,
    pub cols: u16,
    pub rows: u16,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            max_agent_terminals: 4,
            max_read_bytes: 262_144,
            lease_ttl_ms: 60_000,
            cols: 160,
            rows: 40,
        }
    }
}

/// Public snapshot of a terminal returned to its authorized owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSnapshot {
    pub terminal_id: String,
    pub name: String,
    pub session_id: String,
    pub pid: u32,
    pub controller: TerminalController,
    pub status: TerminalStatus,
}

/// One line chunk emitted by a terminal stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamChunk {
    pub seq: u64,
    pub text: String,
}

/// Internal lease & bounded in-memory scrollback (never written to DB).
#[derive(Debug)]
struct TerminalInstance {
    terminal_id: String,
    name: String,
    profile_id: String,
    user_id: String,
    session_id: String,
    owner_agent_id: String,
    pid: u32,
    controller: TerminalController,
    status: TerminalStatus,
    expires_at_ms: u64,
    scrollback: VecDeque<StreamChunk>,
    scrollback_bytes: usize,
    raw_backlog: Vec<u8>,
    cols: u16,
    rows: u16,
    shell: String,
    next_seq: u64,
    signals_received: Vec<TerminalSignal>,
    subscribers: Vec<String>,
}

impl TerminalInstance {
    fn snapshot(&self) -> TerminalSnapshot {
        TerminalSnapshot {
            terminal_id: self.terminal_id.clone(),
            name: self.name.clone(),
            session_id: self.session_id.clone(),
            pid: self.pid,
            controller: self.controller,
            status: self.status,
        }
    }

    fn push_output(&mut self, text: impl Into<String>, max_bytes: usize) {
        let text = text.into();
        let len = text.len();
        self.next_seq += 1;
        self.scrollback.push_back(StreamChunk {
            seq: self.next_seq,
            text,
        });
        self.scrollback_bytes += len;
        while self.scrollback_bytes > max_bytes {
            if let Some(evicted) = self.scrollback.pop_front() {
                self.scrollback_bytes = self.scrollback_bytes.saturating_sub(evicted.text.len());
            } else {
                break;
            }
        }
    }
}

/// Server & executor terminal lease registry for `rox.agent-terminals`.
#[derive(Debug)]
pub struct AgentTerminalsService {
    config: TerminalConfig,
    default_shell: String,
    instances: BTreeMap<String, TerminalInstance>,
    preferences_kv: BTreeMap<String, String>,
    next_id: u64,
    next_pid: u32,
    enabled: bool,
}

impl AgentTerminalsService {
    pub fn new(config: TerminalConfig) -> Self {
        Self {
            config,
            default_shell: "/bin/sh".to_owned(),
            instances: BTreeMap::new(),
            preferences_kv: BTreeMap::new(),
            next_id: 0,
            next_pid: 40_000,
            enabled: true,
        }
    }

    pub fn with_default_shell(mut self, shell: impl Into<String>) -> Self {
        self.default_shell = shell.into();
        self
    }

    pub fn active_subscriber_count(&self) -> usize {
        self.instances.values().map(|i| i.subscribers.len()).sum()
    }

    pub fn open_lease_count(&self) -> usize {
        self.instances
            .values()
            .filter(|i| i.status == TerminalStatus::Running)
            .count()
    }

    pub fn save_preference(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.preferences_kv.insert(key.into(), val.into());
    }

    pub fn preference(&self, key: &str) -> Option<&str> {
        self.preferences_kv.get(key).map(String::as_str)
    }

    fn check_owner<'a>(
        &'a mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
    ) -> Result<&'a mut TerminalInstance, ExecutorError> {
        let Some(inst) = self.instances.get_mut(terminal_id) else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "terminal not found",
            ));
        };
        // Cross-profile and foreign-user lookups MUST return the exact same NotFound as unknown IDs.
        if inst.profile_id != profile_id || inst.user_id != user_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "terminal not found",
            ));
        }
        Ok(inst)
    }

    /// `terminal_open`: opens a persistent terminal owned by the calling agent & profile.
    pub fn terminal_open(
        &mut self,
        caller: &TerminalCaller,
        name: Option<&str>,
        now_ms: u64,
    ) -> Result<TerminalSnapshot, ExecutorError> {
        if !self.enabled {
            return Err(ExecutorError::new(
                ExecutorErrorCode::GrantRevoked,
                "extension is disabled",
            ));
        }
        if caller.is_subagent {
            return Err(ExecutorError::new(
                ExecutorErrorCode::SubagentForbidden,
                "subagents cannot open persistent terminals",
            ));
        }
        if !caller.has_process_launch {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "process.launch permission is required",
            ));
        }
        let running_for_profile = self
            .instances
            .values()
            .filter(|i| i.profile_id == caller.profile_id && i.status == TerminalStatus::Running)
            .count();
        if running_for_profile >= self.config.max_agent_terminals {
            return Err(ExecutorError::new(
                ExecutorErrorCode::TerminalLimit,
                "maximum active agent terminals reached",
            ));
        }

        self.next_id += 1;
        self.next_pid += 1;
        let terminal_id = format!("term-{}", self.next_id);
        let label = name.unwrap_or(&terminal_id).to_owned();
        let instance = TerminalInstance {
            terminal_id: terminal_id.clone(),
            name: label,
            profile_id: caller.profile_id.clone(),
            user_id: caller.user_id.clone(),
            session_id: caller.session_id.clone(),
            owner_agent_id: caller.agent_id.clone(),
            pid: self.next_pid,
            controller: TerminalController::Agent,
            status: TerminalStatus::Running,
            expires_at_ms: now_ms + self.config.lease_ttl_ms,
            scrollback: VecDeque::new(),
            scrollback_bytes: 0,
            raw_backlog: Vec::new(),
            cols: self.config.cols,
            rows: self.config.rows,
            shell: self
                .default_shell
                .rsplit('/')
                .next()
                .unwrap_or("sh")
                .to_owned(),
            next_seq: 0,
            signals_received: Vec::new(),
            subscribers: Vec::new(),
        };
        let snap = instance.snapshot();
        self.instances.insert(terminal_id, instance);
        Ok(snap)
    }

    /// `terminal_send`: sends input from the agent. Refused with `taken_over` once the user
    /// takes control, and refused with `not_found` for another agent/profile.
    pub fn terminal_send(
        &mut self,
        caller: &TerminalCaller,
        terminal_id: &str,
        command_text: &str,
        simulated_output: &[&str],
    ) -> Result<TerminalSnapshot, ExecutorError> {
        let max_bytes = self.config.max_read_bytes;
        let inst = self.check_owner(&caller.profile_id, &caller.user_id, terminal_id)?;
        if inst.owner_agent_id != caller.agent_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "terminal not found",
            ));
        }
        if inst.status != TerminalStatus::Running {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "terminal is not running",
            ));
        }
        if inst.controller == TerminalController::User {
            return Err(ExecutorError::new(
                ExecutorErrorCode::TakenOver,
                "user controls this terminal; agent has read-only access",
            ));
        }
        inst.push_output(format!("$ {command_text}\n"), max_bytes);
        for line in simulated_output {
            inst.push_output(format!("{line}\n"), max_bytes);
        }
        Ok(inst.snapshot())
    }

    /// `terminal_read`: reads bounded scrollback lines. Allowed for owner even after takeover;
    /// another profile or foreign user gets identical `not_found` and 0 bytes.
    pub fn terminal_read(
        &mut self,
        caller: &TerminalCaller,
        terminal_id: &str,
        since_seq: u64,
    ) -> Result<Vec<StreamChunk>, ExecutorError> {
        let inst = self.check_owner(&caller.profile_id, &caller.user_id, terminal_id)?;
        Ok(inst
            .scrollback
            .iter()
            .filter(|chunk| chunk.seq > since_seq)
            .cloned()
            .collect())
    }

    /// Subscribes a human viewer in `(profile_id, user_id)` to a terminal stream.
    /// Cross-profile or foreign-user callers receive identical `not_found` and 0 bytes.
    pub fn subscribe_stream(
        &mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
        subscriber_id: &str,
    ) -> Result<Vec<StreamChunk>, ExecutorError> {
        let inst = self.check_owner(profile_id, user_id, terminal_id)?;
        if !inst.subscribers.iter().any(|s| s == subscriber_id) {
            inst.subscribers.push(subscriber_id.to_owned());
        }
        Ok(inst.scrollback.iter().cloned().collect())
    }

    /// Explicit human "Take control" action. After this, agent `terminal_send` returns `taken_over`
    /// while `terminal_read` continues to work.
    pub fn user_take_over(
        &mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
    ) -> Result<TerminalSnapshot, ExecutorError> {
        let inst = self.check_owner(profile_id, user_id, terminal_id)?;
        if inst.status != TerminalStatus::Running {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "terminal is already closed",
            ));
        }
        inst.controller = TerminalController::User;
        Ok(inst.snapshot())
    }

    /// Sends input as the controlling human user after takeover.
    pub fn user_send_input(
        &mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
        input: &str,
    ) -> Result<(), ExecutorError> {
        let max_bytes = self.config.max_read_bytes;
        let inst = self.check_owner(profile_id, user_id, terminal_id)?;
        if inst.status != TerminalStatus::Running {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "terminal is not running",
            ));
        }
        inst.controller = TerminalController::User;
        inst.push_output(format!("[user] {input}\n"), max_bytes);
        Ok(())
    }

    /// `terminal_signal`: sends a signal to the process group.
    pub fn terminal_signal(
        &mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
        signal: TerminalSignal,
    ) -> Result<TerminalSnapshot, ExecutorError> {
        let inst = self.check_owner(profile_id, user_id, terminal_id)?;
        inst.signals_received.push(signal);
        if matches!(signal, TerminalSignal::Sigterm | TerminalSignal::Sigkill) {
            inst.status = TerminalStatus::Closed;
            inst.subscribers.clear();
        }
        Ok(inst.snapshot())
    }

    /// Explicit human "Stop" action / `terminal_close`: signals process group and closes stream.
    pub fn stop_and_close(
        &mut self,
        profile_id: &str,
        user_id: &str,
        terminal_id: &str,
    ) -> Result<TerminalSnapshot, ExecutorError> {
        let inst = self.check_owner(profile_id, user_id, terminal_id)?;
        inst.signals_received.push(TerminalSignal::Sigterm);
        inst.status = TerminalStatus::Closed;
        inst.subscribers.clear();
        Ok(inst.snapshot())
    }

    /// `terminal_list`: lists only terminals owned by `(profile_id, user_id)`.
    pub fn terminal_list(&self, profile_id: &str, user_id: &str) -> Vec<TerminalSnapshot> {
        self.instances
            .values()
            .filter(|i| i.profile_id == profile_id && i.user_id == user_id)
            .map(TerminalInstance::snapshot)
            .collect()
    }

    /// Closes any terminal whose executor lease TTL expired (e.g. executor disconnect).
    pub fn sweep_expired_leases(&mut self, now_ms: u64) -> usize {
        let mut closed = 0;
        for inst in self.instances.values_mut() {
            if inst.status == TerminalStatus::Running && now_ms >= inst.expires_at_ms {
                inst.signals_received.push(TerminalSignal::Sigterm);
                inst.status = TerminalStatus::Closed;
                inst.subscribers.clear();
                closed += 1;
            }
        }
        closed
    }

    /// Disables the package: signals and closes all running process groups and drops all streams.
    pub fn disable(&mut self) {
        self.enabled = false;
        for inst in self.instances.values_mut() {
            if inst.status == TerminalStatus::Running {
                inst.signals_received.push(TerminalSignal::Sigterm);
                inst.status = TerminalStatus::Closed;
            }
            inst.subscribers.clear();
        }
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// `delete-data`: shuts down all leases and clears stored preferences.
    pub fn delete_data(&mut self) {
        self.disable();
        self.instances.clear();
        self.preferences_kv.clear();
    }

    /// Executes a `roxd` Contract 17.3 PTY request with strict profile/user isolation.
    pub fn execute_pty_request(
        &mut self,
        caller: &TerminalCaller,
        terminal_id: Option<&str>,
        request: TerminalPtyRequest,
        now_ms: u64,
    ) -> Result<(TerminalPtyResponse, Vec<TerminalPtyEvent>), ExecutorError> {
        let max_bytes = self.config.max_read_bytes;
        match request {
            TerminalPtyRequest::Spawn {
                profile_id,
                cwd,
                cols,
                rows,
            } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal spawn profile does not match caller profile",
                    ));
                }
                if cols == 0 || rows == 0 {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminal dimensions must be non-zero",
                    ));
                }
                if cwd.contains('\0') || cwd.split('/').any(|seg| seg == "..") {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal cwd escapes granted prefix",
                    ));
                }
                let snap = self.terminal_open(caller, None, now_ms)?;
                let shell = if let Some(inst) = self.instances.get_mut(&snap.terminal_id) {
                    inst.cols = cols;
                    inst.rows = rows;
                    inst.shell.clone()
                } else {
                    "sh".to_owned()
                };
                Ok((
                    TerminalPtyResponse::Spawned {
                        terminal_id: snap.terminal_id,
                        pid: snap.pid,
                        shell,
                    },
                    Vec::new(),
                ))
            }
            TerminalPtyRequest::Attach { profile_id } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal session is isolated to another profile",
                    ));
                }
                let Some(tid) = terminal_id else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminalId is required",
                    ));
                };
                let inst = self.check_owner(&profile_id, &caller.user_id, tid)?;
                Ok((
                    TerminalPtyResponse::Attached {
                        terminal_id: inst.terminal_id.clone(),
                        backlog_base64: BASE64.encode(&inst.raw_backlog),
                        alive: inst.status == TerminalStatus::Running,
                    },
                    Vec::new(),
                ))
            }
            TerminalPtyRequest::Input {
                profile_id,
                seq: _,
                data_base64,
            } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal session is isolated to another profile",
                    ));
                }
                let raw = BASE64.decode(data_base64.as_bytes()).map_err(|_| {
                    ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "invalid base64 terminal input",
                    )
                })?;
                if raw.len() > MAX_EXECUTOR_CHUNK_BYTES {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::TooLarge,
                        "terminal input exceeds chunk size bound",
                    ));
                }
                let Some(tid) = terminal_id else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminalId is required",
                    ));
                };
                let inst = self.check_owner(&profile_id, &caller.user_id, tid)?;
                if inst.owner_agent_id != caller.agent_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::NotFound,
                        "terminal not found",
                    ));
                }
                if inst.status != TerminalStatus::Running {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminal is not running",
                    ));
                }
                if inst.controller == TerminalController::User {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::TakenOver,
                        "user controls this terminal; agent has read-only access",
                    ));
                }
                inst.raw_backlog.extend_from_slice(&raw);
                if inst.raw_backlog.len() > max_bytes {
                    let drop_len = inst.raw_backlog.len() - max_bytes;
                    inst.raw_backlog.drain(..drop_len);
                }
                let text = String::from_utf8_lossy(&raw).into_owned();
                inst.push_output(text, max_bytes);
                Ok((
                    TerminalPtyResponse::Ack,
                    vec![TerminalPtyEvent::TerminalOutput {
                        data_base64: BASE64.encode(&raw),
                    }],
                ))
            }
            TerminalPtyRequest::Resize {
                profile_id,
                cols,
                rows,
            } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal session is isolated to another profile",
                    ));
                }
                if cols == 0 || rows == 0 {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminal dimensions must be non-zero",
                    ));
                }
                let Some(tid) = terminal_id else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminalId is required",
                    ));
                };
                let inst = self.check_owner(&profile_id, &caller.user_id, tid)?;
                inst.cols = cols;
                inst.rows = rows;
                Ok((TerminalPtyResponse::Ack, Vec::new()))
            }
            TerminalPtyRequest::Signal { profile_id, signal } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal session is isolated to another profile",
                    ));
                }
                let Some(tid) = terminal_id else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminalId is required",
                    ));
                };
                let _ =
                    self.terminal_signal(&profile_id, &caller.user_id, tid, signal.to_signal())?;
                let events = if signal == TerminalSignalKind::Kill {
                    vec![TerminalPtyEvent::TerminalExited {
                        exit_code: None,
                        signal: Some(signal.signal_name().to_owned()),
                    }]
                } else {
                    Vec::new()
                };
                Ok((TerminalPtyResponse::Ack, events))
            }
            TerminalPtyRequest::Stop { profile_id } => {
                if profile_id != caller.profile_id {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::PermissionDenied,
                        "terminal session is isolated to another profile",
                    ));
                }
                let Some(tid) = terminal_id else {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::InvalidInput,
                        "terminalId is required",
                    ));
                };
                let _ = self.stop_and_close(&profile_id, &caller.user_id, tid)?;
                Ok((
                    TerminalPtyResponse::Ack,
                    vec![TerminalPtyEvent::TerminalExited {
                        exit_code: Some(0),
                        signal: Some("SIGTERM".to_owned()),
                    }],
                ))
            }
        }
    }
}
