//! Server module of `rox.provider-limits` (B10, current release 0.1.1).
//!
//! Tracks per-provider quota remaining, reading source, and reset time. Uses
//! `secrets.use` exclusively as an opaque `SecretRef` injected by the trusted
//! host HTTP adapter — raw secret values never enter module memory, logs, or
//! storage. Preserves distinct provider readings side-by-side (never averaged)
//! and represents absent readings as `Unknown` + last update time.
//!
//! Adapted from `MateoCerquetella/bb-plugins` `plugins/usage-tracker` (MIT,
//! commit `8a64e1361f77eaf172f6f24376d714f428451d96`). Notice: `extensions/rox.provider-limits/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PACKAGE_ID: &str = "rox.provider-limits";
pub const VERSION: &str = "0.1.1";
pub const HANDLERS: &[&str] = &["pollLimits"];

pub const DEEPSEEK_BALANCE_HOST: &str = "api.deepseek.com";
pub const DEEPSEEK_BALANCE_PATH: &str = "/user/balance";
pub const CRITICAL_THRESHOLD_PCT: u8 = 95;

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

/// Opaque reference to a host-managed secret. Never holds raw secret material.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRef(String);

impl SecretRef {
    /// Rejects strings that look like raw API keys (`sk-`, `Bearer `, etc.).
    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        let trimmed = raw.trim();
        if !trimmed.starts_with("secret_ref:") || trimmed.len() <= "secret_ref:".len() {
            return Err(PackageError::new(
                "invalid_input",
                "secretRef must use opaque 'secret_ref:<id>' form",
            ));
        }
        if trimmed.contains("sk-") || trimmed.contains(' ') {
            return Err(PackageError::new(
                "invalid_input",
                "raw credential material is forbidden in secretRef",
            ));
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowKind {
    FiveHour,
    Daily,
    Weekly,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuotaLevel {
    Normal,
    Warn,
    Critical,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReadingStatus {
    Ok,
    Unknown,
    KeyRejected,
    NoPermission,
    Unreachable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    pub kind: WindowKind,
    /// Remaining percentage (0..=100), or `None` when unknown.
    pub remaining_percent: Option<u8>,
    /// Used percentage (0..=100), or `None` when unknown.
    pub used_percent: Option<u8>,
    pub resets_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderReading {
    pub provider: String,
    pub status: ReadingStatus,
    pub level: QuotaLevel,
    pub source: String,
    pub windows: Vec<QuotaWindow>,
    pub last_updated_at: Option<String>,
    pub error_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeQuotaSample {
    pub provider: String,
    pub window_kind: WindowKind,
    pub used_percent: Option<u8>,
    pub resets_at: Option<String>,
    pub source: String,
    pub observed_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Trusted host port: executes opaque-secret HTTP requests and reads runtime quota samples.
pub trait QuotaHost {
    fn now_iso(&self) -> String;
    fn has_permission(&self, capability: &str) -> bool;
    fn warn_at_percent(&self) -> u8;
    fn deepseek_secret_ref(&self) -> Option<String>;
    fn deepseek_budget_usd(&self) -> f64;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Connected provider quota readings from Rox runtimes / connections.
    fn fetch_runtime_quotas(&mut self) -> Result<Vec<RuntimeQuotaSample>, PackageError>;

    /// Trusted host HTTPS GET to `https://api.deepseek.com/user/balance` injecting `secret_ref`.
    /// Returns `(http_status, body)`. Extension never receives the raw secret.
    fn fetch_with_secret_ref(
        &mut self,
        host: &str,
        path: &str,
        secret_ref: &SecretRef,
    ) -> Result<(u16, String), PackageError>;
}

pub fn classify_level(used_percent: Option<u8>, warn_at: u8) -> QuotaLevel {
    match used_percent {
        None => QuotaLevel::Unknown,
        Some(used) if used >= CRITICAL_THRESHOLD_PCT => QuotaLevel::Critical,
        Some(used) if used >= warn_at => QuotaLevel::Warn,
        Some(_) => QuotaLevel::Normal,
    }
}

#[derive(Deserialize)]
struct DeepSeekBalanceResponse {
    is_available: bool,
    #[serde(default)]
    balance_infos: Vec<DeepSeekBalanceInfo>,
}

#[derive(Deserialize)]
struct DeepSeekBalanceInfo {
    currency: String,
    total_balance: String,
}

/// Parses DeepSeek `/user/balance` JSON into remaining/used percentage relative to `budget_usd`.
pub fn parse_deepseek_balance(
    body: &str,
    budget_usd: f64,
    observed_at: &str,
    warn_at: u8,
) -> Result<ProviderReading, PackageError> {
    let parsed: DeepSeekBalanceResponse = serde_json::from_str(body)
        .map_err(|_| PackageError::new("invalid_input", "malformed deepseek balance JSON"))?;
    let total = parsed
        .balance_infos
        .iter()
        .find(|info| info.currency.eq_ignore_ascii_case("USD"))
        .or_else(|| parsed.balance_infos.first())
        .and_then(|info| info.total_balance.parse::<f64>().ok());

    let (remaining, used, level) = match (parsed.is_available, total) {
        (false, _) => (Some(0), Some(100), QuotaLevel::Critical),
        (true, Some(bal)) if budget_usd > 0.0 => {
            let rem_pct = ((bal / budget_usd).clamp(0.0, 1.0) * 100.0).round() as u8;
            let used_pct = 100u8.saturating_sub(rem_pct);
            (
                Some(rem_pct),
                Some(used_pct),
                classify_level(Some(used_pct), warn_at),
            )
        }
        _ => (None, None, QuotaLevel::Unknown),
    };

    Ok(ProviderReading {
        provider: "deepseek".to_owned(),
        status: if remaining.is_some() {
            ReadingStatus::Ok
        } else {
            ReadingStatus::Unknown
        },
        level,
        source: "api".to_owned(),
        windows: vec![QuotaWindow {
            kind: WindowKind::Custom,
            remaining_percent: remaining,
            used_percent: used,
            resets_at: None,
        }],
        last_updated_at: Some(observed_at.to_owned()),
        error_code: None,
    })
}

fn reading_key(provider: &str) -> String {
    format!("readings/{provider}")
}

fn load_previous<H: QuotaHost>(host: &H, provider: &str) -> Option<ProviderReading> {
    host.storage_get(&reading_key(provider))
        .and_then(|v| serde_json::from_value(v).ok())
}

fn save_reading<H: QuotaHost>(host: &mut H, reading: &ProviderReading) -> Result<(), PackageError> {
    let val = serde_json::to_value(reading)
        .map_err(|_| PackageError::new("invalid_input", "failed to serialize reading"))?;
    host.storage_set(&reading_key(&reading.provider), val)
}

pub struct ProviderLimits;

impl ProviderLimits {
    /// Polls connected runtime providers and (when configured + permitted) DeepSeek via `secretRef`.
    /// Never averages across providers; retains previous timestamp on error; never fabricates 0%/100%
    /// when a connected provider has produced no reading.
    pub fn poll<H: QuotaHost>(host: &mut H) -> Result<Vec<ProviderReading>, PackageError> {
        let now = host.now_iso();
        let warn_at = host.warn_at_percent();
        let mut results = Vec::new();

        if host.has_permission("connections.use") {
            let samples = host.fetch_runtime_quotas()?;
            for sample in samples {
                let prev = load_previous(host, &sample.provider);
                let reading = match sample.used_percent {
                    Some(used) => {
                        let clamped = used.min(100);
                        let rem = 100u8.saturating_sub(clamped);
                        ProviderReading {
                            provider: sample.provider.clone(),
                            status: ReadingStatus::Ok,
                            level: classify_level(Some(clamped), warn_at),
                            source: sample.source,
                            windows: vec![QuotaWindow {
                                kind: sample.window_kind,
                                remaining_percent: Some(rem),
                                used_percent: Some(clamped),
                                resets_at: sample.resets_at,
                            }],
                            last_updated_at: Some(
                                sample.observed_at.unwrap_or_else(|| now.clone()),
                            ),
                            error_code: None,
                        }
                    }
                    None => ProviderReading {
                        provider: sample.provider.clone(),
                        status: ReadingStatus::Unknown,
                        level: QuotaLevel::Unknown,
                        source: sample.source,
                        windows: vec![QuotaWindow {
                            kind: sample.window_kind,
                            remaining_percent: None,
                            used_percent: None,
                            resets_at: sample.resets_at,
                        }],
                        last_updated_at: prev.and_then(|p| p.last_updated_at),
                        error_code: None,
                    },
                };
                save_reading(host, &reading)?;
                results.push(reading);
            }
        }

        if let Some(raw_ref) = host.deepseek_secret_ref()
            && !raw_ref.trim().is_empty()
        {
            let prev = load_previous(host, "deepseek");
            if !host.has_permission("network.connect") || !host.has_permission("secrets.use") {
                let reading = ProviderReading {
                    provider: "deepseek".to_owned(),
                    status: ReadingStatus::NoPermission,
                    level: QuotaLevel::Unknown,
                    source: "api".to_owned(),
                    windows: prev.as_ref().map(|p| p.windows.clone()).unwrap_or_default(),
                    last_updated_at: prev.and_then(|p| p.last_updated_at),
                    error_code: Some("error_no_permission".to_owned()),
                };
                save_reading(host, &reading)?;
                results.push(reading);
            } else {
                let secret_ref = SecretRef::parse(&raw_ref)?;
                match host.fetch_with_secret_ref(
                    DEEPSEEK_BALANCE_HOST,
                    DEEPSEEK_BALANCE_PATH,
                    &secret_ref,
                ) {
                    Ok((200, body)) => {
                        let reading = parse_deepseek_balance(
                            &body,
                            host.deepseek_budget_usd(),
                            &now,
                            warn_at,
                        )?;
                        save_reading(host, &reading)?;
                        results.push(reading);
                    }
                    Ok((401 | 403, _)) => {
                        let reading = ProviderReading {
                            provider: "deepseek".to_owned(),
                            status: ReadingStatus::KeyRejected,
                            level: QuotaLevel::Unknown,
                            source: "api".to_owned(),
                            windows: prev.as_ref().map(|p| p.windows.clone()).unwrap_or_default(),
                            last_updated_at: prev.and_then(|p| p.last_updated_at),
                            error_code: Some("error_key_rejected".to_owned()),
                        };
                        save_reading(host, &reading)?;
                        results.push(reading);
                    }
                    _ => {
                        let reading = ProviderReading {
                            provider: "deepseek".to_owned(),
                            status: ReadingStatus::Unreachable,
                            level: prev.as_ref().map_or(QuotaLevel::Unknown, |p| p.level),
                            source: "api".to_owned(),
                            windows: prev.as_ref().map(|p| p.windows.clone()).unwrap_or_default(),
                            last_updated_at: prev.and_then(|p| p.last_updated_at),
                            error_code: Some("error_unreachable".to_owned()),
                        };
                        save_reading(host, &reading)?;
                        results.push(reading);
                    }
                }
            }
        }

        Ok(results)
    }

    pub fn list_readings<H: QuotaHost>(host: &H) -> Vec<ProviderReading> {
        let mut out = Vec::new();
        for key in host.storage_list("readings/") {
            if let Some(v) = host.storage_get(&key)
                && let Ok(r) = serde_json::from_value::<ProviderReading>(v)
            {
                out.push(r);
            }
        }
        out
    }

    /// Delete-data cleanup: removes stored quota readings (host secret store untouched).
    pub fn delete_data<H: QuotaHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("readings/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: QuotaHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_permission("connections.use") && !host.has_permission("network.connect") {
            issues.push(DiagnosticIssue {
                code: "no_reading_permissions".to_owned(),
                message_key: "diag_no_permissions".to_owned(),
            });
        }
        if let Some(raw_ref) = host.deepseek_secret_ref()
            && !raw_ref.trim().is_empty()
            && SecretRef::parse(&raw_ref).is_err()
        {
            issues.push(DiagnosticIssue {
                code: "invalid_secret_ref".to_owned(),
                message_key: "diag_raw_secret_rejected".to_owned(),
            });
        }
        issues
    }
}
