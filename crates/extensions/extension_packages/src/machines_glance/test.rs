use super::*;
use serde_json::{Value, json};

struct MockFleetHost {
    allow_launch: bool,
    hosts: Vec<FleetHostSnapshot>,
    saved: Vec<(String, Value)>,
    executed: Vec<(String, AllowedFixId)>,
}

impl FleetHostPort for MockFleetHost {
    fn has_permission(&self, capability: &str) -> bool {
        capability == "process.launch" && self.allow_launch
    }

    fn collect_snapshots(&mut self) -> Result<Vec<FleetHostSnapshot>, FleetError> {
        Ok(self.hosts.clone())
    }

    fn save_snapshots(&mut self, key: &str, value: Value) -> Result<(), FleetError> {
        self.saved.push((key.to_owned(), value));
        Ok(())
    }

    fn run_allowlisted_fix(
        &mut self,
        host_id: &str,
        fix_id: AllowedFixId,
    ) -> Result<String, FleetError> {
        self.executed.push((host_id.to_owned(), fix_id));
        Ok(format!("ok:{host_id}:{}", fix_id.as_str()))
    }
}

fn sample_hosts() -> Vec<FleetHostSnapshot> {
    vec![
        FleetHostSnapshot {
            host_id: "node-1".to_owned(),
            hostname: "build-01".to_owned(),
            online: true,
            cpu_percent: 88.0,
            ram_percent: 55.0,
            disk_percent: 62.0,
            updated_at: "2026-12-21T10:00:00Z".to_owned(),
            ports: vec![ListeningPort {
                port: 8080,
                protocol: "tcp".to_owned(),
                process: "roxd".to_owned(),
            }],
            containers: vec![HostContainer {
                id: "c1".to_owned(),
                name: "runner".to_owned(),
                image: "rox/runner:1".to_owned(),
                state: "running".to_owned(),
            }],
        },
        FleetHostSnapshot {
            host_id: "node-2".to_owned(),
            hostname: "edge-02".to_owned(),
            online: false,
            cpu_percent: 0.0,
            ram_percent: 0.0,
            disk_percent: 40.0,
            updated_at: "2026-12-21T09:50:00Z".to_owned(),
            ports: Vec::new(),
            containers: Vec::new(),
        },
    ]
}

#[test]
fn rejects_arbitrary_shell_strings_and_unknown_fix_ids() {
    let rejected = [
        "",
        "rm -rf /",
        "prune-stopped-containers; whoami",
        "clear-build-cache && cat /etc/passwd",
        "$(id)",
        "PRUNE-STOPPED-CONTAINERS",
        " prune-stopped-containers ",
        "restart-docker",
        "../bin/sh",
    ];
    for candidate in rejected {
        let err = AllowedFixId::parse(candidate).expect_err("must reject");
        assert_eq!(err.code, "fix_not_allowlisted", "candidate={candidate}");
    }
    for fix in AllowedFixId::ALL {
        assert_eq!(AllowedFixId::parse(fix.as_str()).expect("valid"), *fix);
    }
}

#[test]
fn enforces_allowlist_and_permission_in_tool_run_fix() {
    let mut host = MockFleetHost {
        allow_launch: true,
        hosts: sample_hosts(),
        saved: Vec::new(),
        executed: Vec::new(),
    };
    let err = MachinesGlanceService::handle(
        &mut host,
        "toolRunFix",
        json!({ "hostId": "node-1", "fixId": "echo pwned" }),
    )
    .expect_err("shell string rejected");
    assert_eq!(err.code, "fix_not_allowlisted");
    assert!(host.executed.is_empty());

    let ok = MachinesGlanceService::handle(
        &mut host,
        "toolRunFix",
        json!({ "hostId": "node-1", "fixId": "vacuum-journal-logs" }),
    )
    .expect("allowlisted fix runs");
    assert_eq!(ok["executed"], true);
    assert_eq!(host.executed.len(), 1);

    host.allow_launch = false;
    let denied = MachinesGlanceService::handle(
        &mut host,
        "toolRunFix",
        json!({ "hostId": "node-1", "fixId": "clear-build-cache" }),
    )
    .expect_err("missing permission");
    assert_eq!(denied.code, "permission_denied");
}

#[test]
fn refreshes_snapshots_and_filters_health_alerts() {
    let mut host = MockFleetHost {
        allow_launch: false,
        hosts: sample_hosts(),
        saved: Vec::new(),
        executed: Vec::new(),
    };
    let refreshed =
        MachinesGlanceService::handle(&mut host, "refreshFleet", json!({})).expect("refresh ok");
    assert_eq!(refreshed["refreshed"], true);
    assert_eq!(host.saved.len(), 1);
    assert_eq!(host.saved[0].0, SNAPSHOT_STORAGE_KEY);

    let alerts = MachinesGlanceService::handle(
        &mut host,
        "toolFleetHealth",
        json!({ "onlyAlerts": true }),
    )
    .expect("health ok");
    assert_eq!(alerts["summary"]["total"], 2);
    assert_eq!(alerts["summary"]["online"], 1);
    assert_eq!(alerts["summary"]["alerts"], 2);
}

#[test]
fn rejects_invalid_host_ids() {
    assert!(validate_host_id("../node").is_err());
    assert!(validate_host_id("-bad").is_err());
    assert!(validate_host_id("node 1; ls").is_err());
    assert!(validate_host_id("build-01.internal").is_ok());
}
