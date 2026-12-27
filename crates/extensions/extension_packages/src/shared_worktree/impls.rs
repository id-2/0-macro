use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.shared-worktree";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolShare", "toolSync", "toolRewind"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedWorktreeError {
    pub code: &'static str,
    pub detail: String,
}

impl SharedWorktreeError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for SharedWorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for SharedWorktreeError {}

/// Non-reversible FNV-1a hex fingerprint so raw join tokens are never logged.
pub fn redact_join_code(raw: &str) -> String {
    let input = raw.trim();
    let mut hash: u32 = 0x811c_9dc5;
    for byte in input.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("code-{hash:08x}")
}

pub fn normalize_path(path: &str) -> Result<String, SharedWorktreeError> {
    let trimmed = path.trim().replace('\\', "/");
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.contains('\0')
        || trimmed.contains("..")
    {
        return Err(SharedWorktreeError::new(
            "invalid_path",
            "file path must be relative without traversal",
        ));
    }
    Ok(trimmed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShareStatus {
    Active,
    Revoked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerFileChange {
    pub path: String,
    pub peer_id: String,
    pub peer_name: String,
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileConflict {
    pub path: String,
    pub peers: Vec<String>,
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub id: String,
    pub label: String,
    pub file_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRecord {
    pub action: String,
    pub fingerprint: Option<String>,
    pub detail: String,
}

/// Detects overlapping edits made by distinct peers on the same normalized path.
pub fn detect_conflicts(
    changes: &[PeerFileChange],
) -> Result<Vec<FileConflict>, SharedWorktreeError> {
    let mut by_path: BTreeMap<String, Vec<&PeerFileChange>> = BTreeMap::new();
    for change in changes {
        let normalized = normalize_path(&change.path)?;
        by_path.entry(normalized).or_default().push(change);
    }

    let mut conflicts = Vec::new();
    for (path, group) in by_path {
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                let a = group[i];
                let b = group[j];
                if a.peer_id == b.peer_id {
                    continue;
                }
                let start = a.start_line.max(b.start_line);
                let end = a.end_line.min(b.end_line);
                if start <= end {
                    conflicts.push(FileConflict {
                        path: path.clone(),
                        peers: vec![a.peer_name.clone(), b.peer_name.clone()],
                        start_line: start,
                        end_line: end,
                    });
                }
            }
        }
    }
    Ok(conflicts)
}

#[derive(Default)]
pub struct SharedWorktreeState {
    pub status: Option<ShareStatus>,
    pub join_fingerprint: String,
    pub changes: Vec<PeerFileChange>,
    pub checkpoints: Vec<Checkpoint>,
    pub audit: Vec<AuditRecord>,
}

impl fmt::Debug for SharedWorktreeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedWorktreeState")
            .field("status", &self.status)
            .field("join_fingerprint", &self.join_fingerprint)
            .field("changes_len", &self.changes.len())
            .field("checkpoints_len", &self.checkpoints.len())
            .field("audit_len", &self.audit.len())
            .finish()
    }
}

pub trait SharedWorktreeHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn state_mut(&mut self) -> &mut SharedWorktreeState;
}

pub struct SharedWorktreeService;

impl SharedWorktreeService {
    pub fn handle<H: SharedWorktreeHost>(
        host: &mut H,
        handler: &str,
        input: Value,
    ) -> Result<Value, SharedWorktreeError> {
        match handler {
            "toolShare" => Self::tool_share(host, input),
            "toolSync" => Self::tool_sync(host, input),
            "toolRewind" => Self::tool_rewind(host, input),
            other => Err(SharedWorktreeError::new(
                "unknown_handler",
                format!("unsupported handler {other}"),
            )),
        }
    }

    pub fn tool_share<H: SharedWorktreeHost>(
        host: &mut H,
        input: Value,
    ) -> Result<Value, SharedWorktreeError> {
        if !host.has_permission("sessions.read") || !host.has_permission("sessions.share") {
            return Err(SharedWorktreeError::new(
                "permission_denied",
                "sessions.read and sessions.share are required",
            ));
        }
        let action = input
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| SharedWorktreeError::new("invalid_input", "action is required"))?;
        let raw_code = input.get("joinCode").and_then(Value::as_str);

        let state = host.state_mut();
        let (next_status, fingerprint) = match action {
            "enable" | "rotate" => {
                let code = raw_code.unwrap_or("generated-default");
                let fp = redact_join_code(code);
                state.status = Some(ShareStatus::Active);
                state.join_fingerprint = fp.clone();
                (ShareStatus::Active, Some(fp))
            }
            "revoke" => {
                state.status = Some(ShareStatus::Revoked);
                (ShareStatus::Revoked, None)
            }
            _ => {
                return Err(SharedWorktreeError::new(
                    "invalid_input",
                    "action must be enable, rotate, or revoke",
                ));
            }
        };
        state.audit.push(AuditRecord {
            action: action.to_owned(),
            fingerprint: fingerprint.clone(),
            detail: format!("share_{action}"),
        });
        Ok(json!({
            "status": next_status,
            "fingerprint": fingerprint
        }))
    }

    pub fn tool_sync<H: SharedWorktreeHost>(
        host: &mut H,
        input: Value,
    ) -> Result<Value, SharedWorktreeError> {
        if !host.has_permission("sessions.read") {
            return Err(SharedWorktreeError::new(
                "permission_denied",
                "sessions.read is required",
            ));
        }
        let label = input
            .get("checkpointLabel")
            .and_then(Value::as_str)
            .unwrap_or("sync-checkpoint");
        let state = host.state_mut();
        let conflicts = detect_conflicts(&state.changes)?;
        let cp_id = format!("cp-{}", state.checkpoints.len() + 1);
        let cp = Checkpoint {
            id: cp_id.clone(),
            label: label.to_owned(),
            file_count: state.changes.len(),
        };
        state.checkpoints.push(cp.clone());
        state.audit.push(AuditRecord {
            action: "sync".to_owned(),
            fingerprint: None,
            detail: format!("conflicts={}", conflicts.len()),
        });
        Ok(json!({
            "checkpoint": cp,
            "conflicts": conflicts
        }))
    }

    pub fn tool_rewind<H: SharedWorktreeHost>(
        host: &mut H,
        input: Value,
    ) -> Result<Value, SharedWorktreeError> {
        if !host.has_permission("sessions.read") || !host.has_permission("files.write") {
            return Err(SharedWorktreeError::new(
                "permission_denied",
                "sessions.read and files.write are required",
            ));
        }
        let cp_id = input
            .get("checkpointId")
            .and_then(Value::as_str)
            .ok_or_else(|| SharedWorktreeError::new("invalid_input", "checkpointId is required"))?;
        let state = host.state_mut();
        let Some(cp) = state
            .checkpoints
            .iter()
            .find(|item| item.id == cp_id)
            .cloned()
        else {
            return Err(SharedWorktreeError::new(
                "checkpoint_not_found",
                "unknown checkpointId",
            ));
        };
        state.audit.push(AuditRecord {
            action: "rewind".to_owned(),
            fingerprint: None,
            detail: format!("checkpoint={}", cp.id),
        });
        Ok(json!({
            "rewound": true,
            "checkpoint": cp
        }))
    }
}
