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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CollectorKind {
    Runtime,
    ApiBalance,
    HeaderRateLimit,
    ManualSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCollectorSpec {
    pub provider: String,
    pub kind: CollectorKind,
    pub default_window: WindowKind,
    pub requires_secret_ref: bool,
    pub allowed_host: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitHeaderSample {
    pub provider: String,
    pub headers: Vec<(String, String)>,
    pub observed_at: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaAggregateSummary {
    pub total: usize,
    pub normal: usize,
    pub warn: usize,
    pub critical: usize,
    pub unknown: usize,
    pub errors: usize,
}

/// Default supported collector descriptors across runtimes, API balances, and header feeds.
pub fn default_collector_specs() -> Vec<ProviderCollectorSpec> {
    vec![
        ProviderCollectorSpec {
            provider: "claude-code".to_owned(),
            kind: CollectorKind::Runtime,
            default_window: WindowKind::Weekly,
            requires_secret_ref: false,
            allowed_host: None,
        },
        ProviderCollectorSpec {
            provider: "codex".to_owned(),
            kind: CollectorKind::Runtime,
            default_window: WindowKind::Weekly,
            requires_secret_ref: false,
            allowed_host: None,
        },
        ProviderCollectorSpec {
            provider: "deepseek".to_owned(),
            kind: CollectorKind::ApiBalance,
            default_window: WindowKind::Custom,
            requires_secret_ref: true,
            allowed_host: Some(DEEPSEEK_BALANCE_HOST.to_owned()),
        },
        ProviderCollectorSpec {
            provider: "openai".to_owned(),
            kind: CollectorKind::HeaderRateLimit,
            default_window: WindowKind::Daily,
            requires_secret_ref: false,
            allowed_host: Some("api.openai.com".to_owned()),
        },
        ProviderCollectorSpec {
            provider: "anthropic".to_owned(),
            kind: CollectorKind::HeaderRateLimit,
            default_window: WindowKind::FiveHour,
            requires_secret_ref: false,
            allowed_host: Some("api.anthropic.com".to_owned()),
        },
    ]
}

fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

fn parse_pos_f64(raw: Option<&str>) -> Option<f64> {
    let val = raw?.parse::<f64>().ok()?;
    (val.is_finite() && val > 0.0).then_some(val)
}

fn parse_non_neg_f64(raw: Option<&str>) -> Option<f64> {
    let val = raw?.parse::<f64>().ok()?;
    (val.is_finite() && val >= 0.0).then_some(val)
}

/// Parses OpenAI (`x-ratelimit-*`) and Anthropic (`anthropic-ratelimit-*`) response headers.
/// Missing or zero limits yield `ReadingStatus::Unknown` rather than fabricating zeroes.
pub fn parse_rate_limit_headers(sample: &RateLimitHeaderSample, warn_at: u8) -> ProviderReading {
    let req_limit = parse_pos_f64(find_header(&sample.headers, "x-ratelimit-limit-requests"))
        .or_else(|| {
            parse_pos_f64(find_header(
                &sample.headers,
                "anthropic-ratelimit-requests-limit",
            ))
        });
    let req_rem = parse_non_neg_f64(find_header(
        &sample.headers,
        "x-ratelimit-remaining-requests",
    ))
    .or_else(|| {
        parse_non_neg_f64(find_header(
            &sample.headers,
            "anthropic-ratelimit-requests-remaining",
        ))
    });
    let req_reset = find_header(&sample.headers, "x-ratelimit-reset-requests")
        .or_else(|| find_header(&sample.headers, "anthropic-ratelimit-requests-reset"))
        .map(str::to_owned);

    let tok_limit = parse_pos_f64(find_header(&sample.headers, "x-ratelimit-limit-tokens"))
        .or_else(|| {
            parse_pos_f64(find_header(
                &sample.headers,
                "anthropic-ratelimit-tokens-limit",
            ))
        });
    let tok_rem = parse_non_neg_f64(find_header(&sample.headers, "x-ratelimit-remaining-tokens"))
        .or_else(|| {
            parse_non_neg_f64(find_header(
                &sample.headers,
                "anthropic-ratelimit-tokens-remaining",
            ))
        });
    let tok_reset = find_header(&sample.headers, "x-ratelimit-reset-tokens")
        .or_else(|| find_header(&sample.headers, "anthropic-ratelimit-tokens-reset"))
        .map(str::to_owned);

    let mut windows = Vec::new();
    if let (Some(limit), Some(rem)) = (req_limit, req_rem) {
        let rem_pct = ((rem / limit).clamp(0.0, 1.0) * 100.0).round() as u8;
        windows.push(QuotaWindow {
            kind: WindowKind::FiveHour,
            remaining_percent: Some(rem_pct),
            used_percent: Some(100u8.saturating_sub(rem_pct)),
            resets_at: req_reset.clone(),
        });
    }
    if let (Some(limit), Some(rem)) = (tok_limit, tok_rem) {
        let rem_pct = ((rem / limit).clamp(0.0, 1.0) * 100.0).round() as u8;
        windows.push(QuotaWindow {
            kind: WindowKind::Daily,
            remaining_percent: Some(rem_pct),
            used_percent: Some(100u8.saturating_sub(rem_pct)),
            resets_at: tok_reset.clone(),
        });
    }

    if windows.is_empty() {
        return ProviderReading {
            provider: sample.provider.clone(),
            status: ReadingStatus::Unknown,
            level: QuotaLevel::Unknown,
            source: "headers".to_owned(),
            windows: vec![QuotaWindow {
                kind: WindowKind::Custom,
                remaining_percent: None,
                used_percent: None,
                resets_at: req_reset.or(tok_reset),
            }],
            last_updated_at: Some(sample.observed_at.clone()),
            error_code: None,
        };
    }

    let worst_used = windows
        .iter()
        .filter_map(|w| w.used_percent)
        .max()
        .unwrap_or(0);
    ProviderReading {
        provider: sample.provider.clone(),
        status: ReadingStatus::Ok,
        level: classify_level(Some(worst_used), warn_at),
        source: "headers".to_owned(),
        windows,
        last_updated_at: Some(sample.observed_at.clone()),
        error_code: None,
    }
}

/// Counts providers per quota level without averaging percentages across providers.
pub fn summarize_readings(readings: &[ProviderReading]) -> QuotaAggregateSummary {
    let mut summary = QuotaAggregateSummary {
        total: readings.len(),
        ..QuotaAggregateSummary::default()
    };
    for reading in readings {
        if reading.error_code.is_some() {
            summary.errors += 1;
        }
        match reading.level {
            QuotaLevel::Normal => summary.normal += 1,
            QuotaLevel::Warn => summary.warn += 1,
            QuotaLevel::Critical => summary.critical += 1,
            QuotaLevel::Unknown => summary.unknown += 1,
        }
    }
    summary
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
