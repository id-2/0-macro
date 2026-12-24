use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.machines-glance";
pub const VERSION: &str = "0.1.0";
pub const SNAPSHOT_STORAGE_KEY: &str = "fleet/snapshots";
pub const HANDLERS: &[&str] = &["refreshFleet", "toolFleetHealth", "toolRunFix"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetError {
    pub code: &'static str,
    pub detail: String,
}

impl FleetError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for FleetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for FleetError {}

/// Closed allowlist of safe maintenance actions. No free-form shell input exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AllowedFixId {
    PruneStoppedContainers,
    ClearBuildCache,
    RestartStaleWorker,
    VacuumJournalLogs,
    RotateTempArtifacts,
}

impl AllowedFixId {
    pub const ALL: &'static [Self] = &[
        Self::PruneStoppedContainers,
        Self::ClearBuildCache,
        Self::RestartStaleWorker,
        Self::VacuumJournalLogs,
        Self::RotateTempArtifacts,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PruneStoppedContainers => "prune-stopped-containers",
            Self::ClearBuildCache => "clear-build-cache",
            Self::RestartStaleWorker => "restart-stale-worker",
            Self::VacuumJournalLogs => "vacuum-journal-logs",
            Self::RotateTempArtifacts => "rotate-temp-artifacts",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, FleetError> {
        match raw {
            "prune-stopped-containers" => Ok(Self::PruneStoppedContainers),
            "clear-build-cache" => Ok(Self::ClearBuildCache),
            "restart-stale-worker" => Ok(Self::RestartStaleWorker),
            "vacuum-journal-logs" => Ok(Self::VacuumJournalLogs),
            "rotate-temp-artifacts" => Ok(Self::RotateTempArtifacts),
            _ => Err(FleetError::new(
                "fix_not_allowlisted",
                "only allowlisted maintenance fix IDs are permitted",
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthLevel {
    Normal,
    Warn,
    Critical,
    Offline,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPort {
    pub port: u16,
    pub protocol: String,
    pub process: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetHostSnapshot {
    pub host_id: String,
    pub hostname: String,
    pub online: bool,
    pub cpu_percent: f64,
    pub ram_percent: f64,
    pub disk_percent: f64,
    pub updated_at: String,
    pub ports: Vec<ListeningPort>,
    pub containers: Vec<HostContainer>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetSummary {
    pub total: usize,
    pub online: usize,
    pub alerts: usize,
    pub critical: usize,
}

pub fn validate_host_id(host_id: &str) -> Result<String, FleetError> {
    let trimmed = host_id.trim();
    if trimmed.is_empty()
        || trimmed.len() > 80
        || trimmed.starts_with('-')
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(FleetError::new("invalid_input", "invalid hostId"));
    }
    Ok(trimmed.to_owned())
}

pub fn classify_host_health(
    host: &FleetHostSnapshot,
    warn_cpu: f64,
    warn_disk: f64,
) -> HealthLevel {
    if !host.online {
        return HealthLevel::Offline;
    }
    if host.cpu_percent >= 95.0 || host.ram_percent >= 95.0 || host.disk_percent >= 95.0 {
        return HealthLevel::Critical;
    }
    if host.cpu_percent >= warn_cpu
        || host.ram_percent >= warn_cpu
        || host.disk_percent >= warn_disk
    {
        return HealthLevel::Warn;
    }
    HealthLevel::Normal
}

pub fn summarize_fleet(hosts: &[FleetHostSnapshot], warn_cpu: f64, warn_disk: f64) -> FleetSummary {
    let mut summary = FleetSummary::default();
    summary.total = hosts.len();
    for host in hosts {
        if host.online {
            summary.online += 1;
        }
        match classify_host_health(host, warn_cpu, warn_disk) {
            HealthLevel::Critical => {
                summary.alerts += 1;
                summary.critical += 1;
            }
            HealthLevel::Warn | HealthLevel::Offline => {
                summary.alerts += 1;
            }
            HealthLevel::Normal => {}
        }
    }
    summary
}

pub trait FleetHostPort {
    fn has_permission(&self, capability: &str) -> bool;
    fn warn_cpu_percent(&self) -> f64 {
        80.0
    }
    fn warn_disk_percent(&self) -> f64 {
        85.0
    }
    fn collect_snapshots(&mut self) -> Result<Vec<FleetHostSnapshot>, FleetError>;
    fn save_snapshots(&mut self, key: &str, value: Value) -> Result<(), FleetError>;
    fn run_allowlisted_fix(
        &mut self,
        host_id: &str,
        fix_id: AllowedFixId,
    ) -> Result<String, FleetError>;
}

pub struct MachinesGlanceService;

impl MachinesGlanceService {
    pub fn handle<H: FleetHostPort>(
        host: &mut H,
        handler: &str,
        input: Value,
    ) -> Result<Value, FleetError> {
        match handler {
            "refreshFleet" => Self::refresh_fleet(host),
            "toolFleetHealth" => Self::tool_fleet_health(host, input),
            "toolRunFix" => Self::tool_run_fix(host, input),
            other => Err(FleetError::new(
                "unknown_handler",
                format!("unsupported handler {other}"),
            )),
        }
    }

    pub fn refresh_fleet<H: FleetHostPort>(host: &mut H) -> Result<Value, FleetError> {
        let snapshots = host.collect_snapshots()?;
        let warn_cpu = host.warn_cpu_percent();
        let warn_disk = host.warn_disk_percent();
        let summary = summarize_fleet(&snapshots, warn_cpu, warn_disk);
        let serialized = serde_json::to_value(&snapshots)
            .map_err(|e| FleetError::new("serialization_error", e.to_string()))?;
        host.save_snapshots(SNAPSHOT_STORAGE_KEY, serialized)?;
        Ok(json!({
            "refreshed": true,
            "summary": summary
        }))
    }

    pub fn tool_fleet_health<H: FleetHostPort>(
        host: &mut H,
        input: Value,
    ) -> Result<Value, FleetError> {
        let filter_host = match input.get("hostId").and_then(Value::as_str) {
            Some(raw) if !raw.trim().is_empty() => Some(validate_host_id(raw)?),
            _ => None,
        };
        let only_alerts = input
            .get("onlyAlerts")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let warn_cpu = host.warn_cpu_percent();
        let warn_disk = host.warn_disk_percent();
        let snapshots = host.collect_snapshots()?;
        let filtered: Vec<FleetHostSnapshot> = snapshots
            .into_iter()
            .filter(|item| {
                if let Some(ref target) = filter_host
                    && item.host_id != *target
                {
                    return false;
                }
                if only_alerts
                    && classify_host_health(item, warn_cpu, warn_disk) == HealthLevel::Normal
                {
                    return false;
                }
                true
            })
            .collect();
        let summary = summarize_fleet(&filtered, warn_cpu, warn_disk);
        Ok(json!({
            "hosts": filtered,
            "summary": summary
        }))
    }

    pub fn tool_run_fix<H: FleetHostPort>(host: &mut H, input: Value) -> Result<Value, FleetError> {
        if !host.has_permission("process.launch") {
            return Err(FleetError::new(
                "permission_denied",
                "process.launch permission is required to execute maintenance fixes",
            ));
        }
        let host_id = validate_host_id(
            input
                .get("hostId")
                .and_then(Value::as_str)
                .ok_or_else(|| FleetError::new("invalid_input", "hostId is required"))?,
        )?;
        let raw_fix = input
            .get("fixId")
            .and_then(Value::as_str)
            .ok_or_else(|| FleetError::new("invalid_input", "fixId is required"))?;
        let fix_id = AllowedFixId::parse(raw_fix)?;
        let receipt = host.run_allowlisted_fix(&host_id, fix_id)?;
        Ok(json!({
            "hostId": host_id,
            "fixId": fix_id.as_str(),
            "executed": true,
            "receipt": receipt
        }))
    }
}
