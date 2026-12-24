use super::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct FakeQuotaHost {
    now: String,
    permissions: BTreeSet<String>,
    warn_at: u8,
    secret_ref: Option<String>,
    budget_usd: f64,
    storage: BTreeMap<String, Value>,
    runtime_samples: Vec<RuntimeQuotaSample>,
    deepseek_response: (u16, String),
    http_calls: Vec<(String, String, String)>,
}

impl FakeQuotaHost {
    fn new() -> Self {
        Self {
            now: "2027-01-01T10:00:00Z".to_owned(),
            permissions: BTreeSet::from([
                "connections.use".to_owned(),
                "network.connect".to_owned(),
                "secrets.use".to_owned(),
            ]),
            warn_at: 80,
            secret_ref: Some("secret_ref:deepseek-main".to_owned()),
            budget_usd: 20.0,
            storage: BTreeMap::new(),
            runtime_samples: Vec::new(),
            deepseek_response: (
                200,
                r#"{"is_available":true,"balance_infos":[{"currency":"USD","total_balance":"1.00"}]}"#
                    .to_owned(),
            ),
            http_calls: Vec::new(),
        }
    }
}

impl QuotaHost for FakeQuotaHost {
    fn now_iso(&self) -> String {
        self.now.clone()
    }
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn warn_at_percent(&self) -> u8 {
        self.warn_at
    }
    fn deepseek_secret_ref(&self) -> Option<String> {
        self.secret_ref.clone()
    }
    fn deepseek_budget_usd(&self) -> f64 {
        self.budget_usd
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
    fn fetch_runtime_quotas(&mut self) -> Result<Vec<RuntimeQuotaSample>, PackageError> {
        Ok(self.runtime_samples.clone())
    }
    fn fetch_with_secret_ref(
        &mut self,
        host: &str,
        path: &str,
        secret_ref: &SecretRef,
    ) -> Result<(u16, String), PackageError> {
        self.http_calls.push((
            host.to_owned(),
            path.to_owned(),
            secret_ref.as_str().to_owned(),
        ));
        Ok(self.deepseek_response.clone())
    }
}

#[test]
fn acceptance_compare_two_distinct_quotas_with_opaque_secret_ref() {
    let mut host = FakeQuotaHost::new();
    host.runtime_samples = vec![RuntimeQuotaSample {
        provider: "claude-code".to_owned(),
        window_kind: WindowKind::Weekly,
        used_percent: Some(40),
        resets_at: Some("2027-01-04T00:00:00Z".to_owned()),
        source: "runtime".to_owned(),
        observed_at: Some("2027-01-01T10:00:00Z".to_owned()),
    }];
    // DeepSeek: $1.00 left of $20.00 -> 5% left (95% used -> critical)
    let readings = ProviderLimits::poll(&mut host).expect("poll");
    assert_eq!(readings.len(), 2);

    let p1 = readings
        .iter()
        .find(|r| r.provider == "claude-code")
        .expect("p1");
    assert_eq!(p1.windows[0].remaining_percent, Some(60));
    assert_eq!(p1.level, QuotaLevel::Normal);
    assert_eq!(p1.source, "runtime");
    assert_eq!(
        p1.windows[0].resets_at.as_deref(),
        Some("2027-01-04T00:00:00Z")
    );

    let p2 = readings
        .iter()
        .find(|r| r.provider == "deepseek")
        .expect("p2");
    assert_eq!(p2.windows[0].remaining_percent, Some(5));
    assert_eq!(p2.level, QuotaLevel::Critical);
    assert_eq!(p2.source, "api");

    // Verify opaque secret_ref was passed to trusted host adapter
    assert_eq!(host.http_calls.len(), 1);
    assert_eq!(host.http_calls[0].2, "secret_ref:deepseek-main");
}

#[test]
fn negative_missing_reading_shows_unknown_and_401_keeps_last_update_without_leaking_secret() {
    let mut host = FakeQuotaHost::new();
    // Seed a previous DeepSeek reading timestamp
    host.runtime_samples = vec![];
    let _ = ProviderLimits::poll(&mut host).expect("initial poll");

    // Now P3 has never reported a reading, and DeepSeek returns 401
    host.now = "2027-01-01T10:05:00Z".to_owned();
    host.runtime_samples = vec![RuntimeQuotaSample {
        provider: "codex".to_owned(),
        window_kind: WindowKind::Weekly,
        used_percent: None,
        resets_at: None,
        source: "runtime".to_owned(),
        observed_at: None,
    }];
    host.deepseek_response = (401, r#"{"error":"invalid_key"}"#.to_owned());

    let readings = ProviderLimits::poll(&mut host).expect("second poll");
    let p3 = readings.iter().find(|r| r.provider == "codex").expect("p3");
    assert_eq!(p3.status, ReadingStatus::Unknown);
    assert_eq!(p3.level, QuotaLevel::Unknown);
    assert_eq!(p3.windows[0].remaining_percent, None);
    assert_eq!(p3.last_updated_at, None);

    let ds = readings
        .iter()
        .find(|r| r.provider == "deepseek")
        .expect("ds");
    assert_eq!(ds.status, ReadingStatus::KeyRejected);
    assert_eq!(ds.error_code.as_deref(), Some("error_key_rejected"));
    assert_eq!(ds.last_updated_at.as_deref(), Some("2027-01-01T10:00:00Z"));

    // Raw secret key is strictly rejected by SecretRef::parse
    assert!(SecretRef::parse("sk-live-secret-12345").is_err());
    // Serialized storage never contains any raw key
    let serialized = serde_json::to_string(&host.storage).expect("json");
    assert!(!serialized.contains("sk-"));
}

#[test]
fn cleanup_revoke_stops_requests_and_delete_data_clears_readings() {
    let mut host = FakeQuotaHost::new();
    host.runtime_samples = vec![RuntimeQuotaSample {
        provider: "claude-code".to_owned(),
        window_kind: WindowKind::Weekly,
        used_percent: Some(30),
        resets_at: None,
        source: "runtime".to_owned(),
        observed_at: Some("2027-01-01T10:00:00Z".to_owned()),
    }];
    let _ = previous::poll(&mut host).expect("0.1.0 compat poll");
    assert_eq!(host.http_calls.len(), 1);

    // Revoke network.connect -> zero outgoing DeepSeek calls
    host.permissions.remove("network.connect");
    let readings = ProviderLimits::poll(&mut host).expect("poll after revoke");
    assert_eq!(
        host.http_calls.len(),
        1,
        "no new network request after revoke"
    );
    let ds = readings
        .iter()
        .find(|r| r.provider == "deepseek")
        .expect("ds");
    assert_eq!(ds.status, ReadingStatus::NoPermission);

    // delete-data removes stored readings
    let removed = ProviderLimits::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 2);
    assert!(ProviderLimits::list_readings(&host).is_empty());
}

#[test]
fn parses_rate_limit_headers_and_summarizes_without_averaging() {
    let openai = parse_rate_limit_headers(
        &RateLimitHeaderSample {
            provider: "openai".to_owned(),
            headers: vec![
                ("x-ratelimit-limit-requests".to_owned(), "100".to_owned()),
                ("x-ratelimit-remaining-requests".to_owned(), "15".to_owned()),
                (
                    "x-ratelimit-reset-requests".to_owned(),
                    "2027-01-01T12:00:00Z".to_owned(),
                ),
            ],
            observed_at: "2027-01-01T10:00:00Z".to_owned(),
        },
        80,
    );
    assert_eq!(openai.status, ReadingStatus::Ok);
    assert_eq!(openai.level, QuotaLevel::Warn);
    assert_eq!(openai.windows[0].remaining_percent, Some(15));
    assert_eq!(openai.windows[0].used_percent, Some(85));

    let anthropic_missing = parse_rate_limit_headers(
        &RateLimitHeaderSample {
            provider: "anthropic".to_owned(),
            headers: vec![(
                "anthropic-ratelimit-requests-limit".to_owned(),
                "0".to_owned(),
            )],
            observed_at: "2027-01-01T10:00:00Z".to_owned(),
        },
        80,
    );
    assert_eq!(anthropic_missing.status, ReadingStatus::Unknown);
    assert_eq!(anthropic_missing.level, QuotaLevel::Unknown);
    assert_eq!(anthropic_missing.windows[0].remaining_percent, None);

    let specs = default_collector_specs();
    assert!(
        specs
            .iter()
            .any(|s| s.provider == "deepseek" && s.requires_secret_ref)
    );
    let summary = summarize_readings(&[openai, anthropic_missing]);
    assert_eq!(summary.total, 2);
    assert_eq!(summary.warn, 1);
    assert_eq!(summary.unknown, 1);
    assert_eq!(summary.normal, 0);
}
