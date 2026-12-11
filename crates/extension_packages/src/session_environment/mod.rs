//! Server module of `rox.session-environment` (D04, current release 0.1.1).
//!
//! Implements the `ssh-env` executor adapter: picks an explicitly allowlisted
//! SSH host alias and remote working directory, verifies pinned SHA256 host
//! keys, binds a revocable SSH lease to an agent session, and routes remote
//! reads and shell commands exclusively to the chosen SSH host.
//!
//! CRITICAL INVARIANT: On disconnect or lease revocation, every remote call
//! MUST fail cleanly with `environment_unavailable` / `permission_revoked` and
//! MUST NEVER silently fall back to local execution.
//!
//! Adapted from `@deepseek-ai/dsh-client-ui-environment` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.session-environment/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const PACKAGE_ID: &str = "rox.session-environment";
pub const VERSION: &str = "0.1.1";
pub const ADAPTER_SCHEME: &str = "ssh-env";
pub const HANDLERS: &[&str] = &["sshEnvAdapter", "onSessionClosed"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeaseStatus {
    Connected,
    Disconnected,
    Revoked,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSelection {
    pub session_id: String,
    pub host_alias: String,
    pub remote_cwd: String,
    pub host_key_fingerprint: String,
    pub lease_id: String,
    pub status: LeaseStatus,
    pub selected_at_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Host + SSH executor transport port. Notice there is NO local fallback method
/// on this trait: `SessionEnvironment` can never invoke a local executor.
pub trait SshEnvHost {
    fn now_secs(&self) -> u64;
    fn has_permission(&self, capability: &str) -> bool;
    fn allowed_hosts(&self) -> Vec<String>;
    fn pinned_host_keys(&self) -> BTreeMap<String, String>;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Probe remote host key fingerprint and open an SSH lease.
    fn probe_and_open_lease(
        &mut self,
        host_alias: &str,
        remote_cwd: &str,
    ) -> Result<(String, String), PackageError>;

    /// Verify that `remote_cwd` exists and is a directory on `host_alias`.
    fn list_remote_directories(
        &mut self,
        host_alias: &str,
        remote_cwd: &str,
    ) -> Result<Vec<String>, PackageError>;

    /// Read a file relative to `remote_cwd` over the active SSH lease.
    fn ssh_read_file(
        &mut self,
        lease_id: &str,
        host_alias: &str,
        remote_cwd: &str,
        rel_path: &str,
    ) -> Result<String, PackageError>;

    /// Run a shell command in `remote_cwd` over the active SSH lease.
    fn ssh_exec_shell(
        &mut self,
        lease_id: &str,
        host_alias: &str,
        remote_cwd: &str,
        command: &str,
    ) -> Result<RemoteExecResult, PackageError>;

    /// Terminate the SSH child process and close the lease.
    fn close_ssh_lease(&mut self, lease_id: &str) -> Result<(), PackageError>;
}

fn selection_key(session_id: &str) -> String {
    format!("env/{session_id}")
}

fn load_selection<H: SshEnvHost>(
    host: &H,
    session_id: &str,
) -> Result<EnvironmentSelection, PackageError> {
    let val = host
        .storage_get(&selection_key(session_id))
        .ok_or_else(|| PackageError::new("not_found", "no SSH environment selected"))?;
    serde_json::from_value(val)
        .map_err(|_| PackageError::new("invalid_input", "corrupt environment selection"))
}

fn save_selection<H: SshEnvHost>(
    host: &mut H,
    sel: &EnvironmentSelection,
) -> Result<(), PackageError> {
    let val = serde_json::to_value(sel)
        .map_err(|_| PackageError::new("invalid_input", "failed to serialize selection"))?;
    host.storage_set(&selection_key(&sel.session_id), val)
}

fn validate_remote_path(path: &str) -> Result<(), PackageError> {
    let trimmed = path.trim();
    if trimmed.is_empty() || !trimmed.starts_with('/') {
        return Err(PackageError::new(
            "not_a_directory",
            "remote_cwd must be an absolute POSIX path",
        ));
    }
    if trimmed.split('/').any(|seg| seg == "..") {
        return Err(PackageError::new(
            "invalid_input",
            "path traversal segments are not allowed",
        ));
    }
    Ok(())
}

pub struct SessionEnvironment;

impl SessionEnvironment {
    /// Human-initiated selection of SSH host alias & remote working directory.
    /// Model cannot call this tool (`allowModelHostSwitch` is permanently false).
    pub fn set_selection<H: SshEnvHost>(
        host: &mut H,
        session_id: &str,
        host_alias: &str,
        remote_cwd: &str,
    ) -> Result<EnvironmentSelection, PackageError> {
        if !host.has_permission("sessions.write") {
            return Err(PackageError::new(
                "permission_denied",
                "sessions.write required",
            ));
        }
        if !host.has_permission("network.connect") || !host.has_permission("process.launch") {
            return Err(PackageError::new(
                "permission_denied",
                "network.connect and process.launch required for SSH",
            ));
        }
        let allowlist = host.allowed_hosts();
        if !allowlist.iter().any(|h| h == host_alias) {
            return Err(PackageError::new(
                "unknown_host",
                format!("host '{host_alias}' is not in the allowlist"),
            ));
        }
        validate_remote_path(remote_cwd)?;

        let pinned = host.pinned_host_keys();
        let expected_fp = pinned.get(host_alias).ok_or_else(|| {
            PackageError::new(
                "host_key_untrusted",
                format!("no pinned SHA256 fingerprint for '{host_alias}'"),
            )
        })?;

        let (lease_id, actual_fp) = host.probe_and_open_lease(host_alias, remote_cwd)?;
        if &actual_fp != expected_fp {
            let _ = host.close_ssh_lease(&lease_id);
            return Err(PackageError::new(
                "host_key_untrusted",
                format!("host key mismatch for '{host_alias}'"),
            ));
        }

        // Verify directory exists on the remote host
        let _ = host.list_remote_directories(host_alias, remote_cwd)?;

        let selection = EnvironmentSelection {
            session_id: session_id.to_owned(),
            host_alias: host_alias.to_owned(),
            remote_cwd: remote_cwd.to_owned(),
            host_key_fingerprint: actual_fp,
            lease_id,
            status: LeaseStatus::Connected,
            selected_at_secs: host.now_secs(),
        };
        save_selection(host, &selection)?;
        Ok(selection)
    }

    pub fn clear_selection<H: SshEnvHost>(
        host: &mut H,
        session_id: &str,
    ) -> Result<(), PackageError> {
        if let Ok(sel) = load_selection(host, session_id) {
            if sel.status == LeaseStatus::Connected {
                let _ = host.close_ssh_lease(&sel.lease_id);
            }
            host.storage_delete(&selection_key(session_id))?;
        }
        Ok(())
    }

    /// Read a file strictly on the selected remote SSH host.
    /// NEVER falls back to local execution on disconnect or revocation.
    pub fn read_remote_file<H: SshEnvHost>(
        host: &mut H,
        session_id: &str,
        rel_path: &str,
    ) -> Result<String, PackageError> {
        let mut sel = load_selection(host, session_id)?;
        if sel.status == LeaseStatus::Revoked || !host.has_permission("network.connect") {
            return Err(PackageError::new(
                "permission_revoked",
                "SSH lease or network permission was revoked; no local fallback",
            ));
        }
        if sel.status != LeaseStatus::Connected {
            return Err(PackageError::new(
                "environment_unavailable",
                format!("cannot reach {}; nothing ran locally", sel.host_alias),
            ));
        }
        match host.ssh_read_file(&sel.lease_id, &sel.host_alias, &sel.remote_cwd, rel_path) {
            Ok(content) => Ok(content),
            Err(err) if err.code == "environment_unavailable" => {
                // Keep the selection naming `host_alias`, mark disconnected, NEVER fall back locally!
                sel.status = LeaseStatus::Disconnected;
                save_selection(host, &sel)?;
                Err(PackageError::new(
                    "environment_unavailable",
                    format!("cannot reach {}; nothing ran locally", sel.host_alias),
                ))
            }
            Err(err) => Err(err),
        }
    }

    /// Execute a shell command strictly on the selected remote SSH host.
    /// NEVER falls back to local execution on disconnect or revocation.
    pub fn exec_remote_shell<H: SshEnvHost>(
        host: &mut H,
        session_id: &str,
        command: &str,
    ) -> Result<RemoteExecResult, PackageError> {
        let mut sel = load_selection(host, session_id)?;
        if sel.status == LeaseStatus::Revoked || !host.has_permission("network.connect") {
            return Err(PackageError::new(
                "permission_revoked",
                "SSH lease or network permission was revoked; no local fallback",
            ));
        }
        if sel.status != LeaseStatus::Connected {
            return Err(PackageError::new(
                "environment_unavailable",
                format!("cannot reach {}; nothing ran locally", sel.host_alias),
            ));
        }
        match host.ssh_exec_shell(&sel.lease_id, &sel.host_alias, &sel.remote_cwd, command) {
            Ok(res) => Ok(res),
            Err(err) if err.code == "environment_unavailable" => {
                sel.status = LeaseStatus::Disconnected;
                save_selection(host, &sel)?;
                Err(PackageError::new(
                    "environment_unavailable",
                    format!("cannot reach {}; nothing ran locally", sel.host_alias),
                ))
            }
            Err(err) => Err(err),
        }
    }

    pub fn on_session_closed<H: SshEnvHost>(
        host: &mut H,
        session_id: &str,
    ) -> Result<bool, PackageError> {
        if let Ok(mut sel) = load_selection(host, session_id)
            && sel.status != LeaseStatus::Closed
        {
            let _ = host.close_ssh_lease(&sel.lease_id);
            sel.status = LeaseStatus::Closed;
            save_selection(host, &sel)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Close and mark all active SSH leases revoked on extension disable / permission revoke.
    pub fn revoke_all_leases<H: SshEnvHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("env/");
        let mut revoked = 0;
        for key in keys {
            if let Some(val) = host.storage_get(&key)
                && let Ok(mut sel) = serde_json::from_value::<EnvironmentSelection>(val)
                && sel.status != LeaseStatus::Revoked
                && sel.status != LeaseStatus::Closed
            {
                host.close_ssh_lease(&sel.lease_id)?;
                sel.status = LeaseStatus::Revoked;
                save_selection(host, &sel)?;
                revoked += 1;
            }
        }
        Ok(revoked)
    }

    pub fn delete_data<H: SshEnvHost>(host: &mut H) -> Result<usize, PackageError> {
        let _ = Self::revoke_all_leases(host)?;
        let keys = host.storage_list("env/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: SshEnvHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if host.allowed_hosts().is_empty() {
            issues.push(DiagnosticIssue {
                code: "no_allowed_hosts".to_owned(),
                message_key: "diag_no_hosts".to_owned(),
            });
        }
        if !host.has_permission("process.launch") || !host.has_permission("network.connect") {
            issues.push(DiagnosticIssue {
                code: "missing_ssh_permissions".to_owned(),
                message_key: "diag_missing_ssh_perms".to_owned(),
            });
        }
        issues
    }
}
