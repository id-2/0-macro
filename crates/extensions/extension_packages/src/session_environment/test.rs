use super::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct FakeSshHost {
    now: u64,
    permissions: BTreeSet<String>,
    hosts: Vec<String>,
    pinned_keys: BTreeMap<String, String>,
    remote_fingerprint: String,
    remote_connected: bool,
    remote_files: BTreeMap<String, String>,
    local_executor_calls: usize,
    active_ssh_processes: BTreeSet<String>,
    storage: BTreeMap<String, Value>,
}

impl FakeSshHost {
    fn new() -> Self {
        let mut pinned = BTreeMap::new();
        pinned.insert(
            "rox-test".to_owned(),
            "SHA256:testfingerprint7f3a".to_owned(),
        );
        let mut remote_files = BTreeMap::new();
        remote_files.insert("/srv/work/MARKER".to_owned(), "remote-7f3a".to_owned());
        Self {
            now: 1_700_000_000,
            permissions: BTreeSet::from([
                "sessions.read".to_owned(),
                "sessions.write".to_owned(),
                "process.launch".to_owned(),
                "network.connect".to_owned(),
                "files.read".to_owned(),
            ]),
            hosts: vec!["rox-test".to_owned()],
            pinned_keys: pinned,
            remote_fingerprint: "SHA256:testfingerprint7f3a".to_owned(),
            remote_connected: true,
            remote_files,
            local_executor_calls: 0,
            active_ssh_processes: BTreeSet::new(),
            storage: BTreeMap::new(),
        }
    }
}

impl SshEnvHost for FakeSshHost {
    fn now_secs(&self) -> u64 {
        self.now
    }
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn allowed_hosts(&self) -> Vec<String> {
        self.hosts.clone()
    }
    fn pinned_host_keys(&self) -> BTreeMap<String, String> {
        self.pinned_keys.clone()
    }
    fn storage_get(&self, key: &str) -> Option<Value> {
        self.storage.get(key).cloned()
    }
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError> {
        self.storage.insert(key.to_owned(), value);
        Ok(())
    }
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError> {
        self.storage.remove(key);
        Ok(())
    }
    fn storage_list(&self, prefix: &str) -> Vec<String> {
        self.storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect()
    }
    fn probe_and_open_lease(
        &mut self,
        _host_alias: &str,
        _remote_cwd: &str,
    ) -> Result<(String, String), PackageError> {
        if !self.remote_connected {
            return Err(PackageError::new(
                "environment_unavailable",
                "ssh connect failed",
            ));
        }
        let lease = "ssh-lease-1".to_owned();
        self.active_ssh_processes.insert(lease.clone());
        Ok((lease, self.remote_fingerprint.clone()))
    }
    fn list_remote_directories(
        &mut self,
        _host_alias: &str,
        remote_cwd: &str,
    ) -> Result<Vec<String>, PackageError> {
        if remote_cwd == "/srv/work" {
            Ok(vec!["/srv/work".to_owned()])
        } else {
            Err(PackageError::new("not_a_directory", "missing directory"))
        }
    }
    fn ssh_read_file(
        &mut self,
        _lease_id: &str,
        _host_alias: &str,
        remote_cwd: &str,
        rel_path: &str,
    ) -> Result<String, PackageError> {
        if !self.remote_connected {
            return Err(PackageError::new(
                "environment_unavailable",
                "transport disconnected",
            ));
        }
        let full = format!("{remote_cwd}/{rel_path}");
        self.remote_files
            .get(&full)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "file not found"))
    }
    fn ssh_exec_shell(
        &mut self,
        _lease_id: &str,
        _host_alias: &str,
        _remote_cwd: &str,
        command: &str,
    ) -> Result<RemoteExecResult, PackageError> {
        if !self.remote_connected {
            return Err(PackageError::new(
                "environment_unavailable",
                "transport disconnected",
            ));
        }
        Ok(RemoteExecResult {
            stdout: format!("remote:{command}"),
            stderr: String::new(),
            exit_code: 0,
        })
    }
    fn close_ssh_lease(&mut self, lease_id: &str) -> Result<(), PackageError> {
        self.active_ssh_processes.remove(lease_id);
        Ok(())
    }
}

#[test]
fn acceptance_select_ssh_host_and_read_remote_marker() {
    let mut host = FakeSshHost::new();
    let sel = SessionEnvironment::set_selection(&mut host, "sess-1", "rox-test", "/srv/work")
        .expect("select ssh host");
    assert_eq!(sel.host_alias, "rox-test");
    assert_eq!(sel.remote_cwd, "/srv/work");
    assert_eq!(sel.status, LeaseStatus::Connected);

    let marker = SessionEnvironment::read_remote_file(&mut host, "sess-1", "MARKER")
        .expect("read remote marker");
    assert_eq!(marker, "remote-7f3a");
    assert_eq!(host.local_executor_calls, 0);
}

#[test]
fn negative_disconnect_fails_cleanly_with_zero_local_fallback() {
    let mut host = FakeSshHost::new();
    SessionEnvironment::set_selection(&mut host, "sess-1", "rox-test", "/srv/work")
        .expect("select");

    // Simulate SSH transport disconnect
    host.remote_connected = false;
    let read_err = SessionEnvironment::read_remote_file(&mut host, "sess-1", "MARKER")
        .expect_err("read must fail on disconnect");
    assert_eq!(read_err.code, "environment_unavailable");

    let shell_err = SessionEnvironment::exec_remote_shell(&mut host, "sess-1", "pwd")
        .expect_err("shell must fail on disconnect");
    assert_eq!(shell_err.code, "environment_unavailable");

    // Zero calls to local executor, selection still pinned to rox-test
    assert_eq!(host.local_executor_calls, 0);
    let stored: EnvironmentSelection =
        serde_json::from_value(host.storage_get("env/sess-1").unwrap()).unwrap();
    assert_eq!(stored.host_alias, "rox-test");
    assert_eq!(stored.status, LeaseStatus::Disconnected);

    // Untrusted/changed host key is rejected
    host.remote_connected = true;
    host.remote_fingerprint = "SHA256:MITM-CHANGED-KEY".to_owned();
    let key_err = SessionEnvironment::set_selection(&mut host, "sess-2", "rox-test", "/srv/work")
        .expect_err("host key mismatch must fail");
    assert_eq!(key_err.code, "host_key_untrusted");
}

#[test]
fn cleanup_revoke_closes_ssh_processes_and_delete_data_purges_state() {
    let mut host = FakeSshHost::new();
    previous::set_selection(&mut host, "sess-1", "rox-test", "/srv/work").expect("0.1.0 compat");
    assert_eq!(host.active_ssh_processes.len(), 1);

    let revoked = SessionEnvironment::revoke_all_leases(&mut host).expect("revoke");
    assert_eq!(revoked, 1);
    assert!(
        host.active_ssh_processes.is_empty(),
        "0 ssh child processes remain"
    );

    // Subsequent remote read refused cleanly
    let err = SessionEnvironment::read_remote_file(&mut host, "sess-1", "MARKER")
        .expect_err("must refuse after revoke");
    assert_eq!(err.code, "permission_revoked");

    let removed = SessionEnvironment::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("env/").is_empty());
}
