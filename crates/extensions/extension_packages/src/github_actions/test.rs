use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct MockHost {
    perms: Vec<&'static str>,
    secret: Option<SecretRef>,
}

impl ActionsHost for MockHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.perms.contains(&capability)
    }

    fn secret_ref(&self) -> Option<SecretRef> {
        self.secret.clone()
    }
}

#[derive(Clone)]
struct RecordingTransport {
    requests: Arc<Mutex<Vec<HttpRequest>>>,
    status: u16,
    body: String,
}

impl HttpTransport for RecordingTransport {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, ActionsError> {
        self.requests.lock().expect("lock").push(req);
        Ok(HttpResponse {
            status: self.status,
            headers: BTreeMap::new(),
            body: self.body.clone(),
        })
    }
}

#[test]
fn rejects_http_ssrf_and_non_github_hosts() {
    let blocked = [
        "http://api.github.com/repos/rox/core/actions/runs",
        "https://localhost/repos/rox/core",
        "https://127.0.0.1/repos/rox/core",
        "https://169.254.169.254/latest/meta-data",
        "https://10.0.0.5/api",
        "https://192.168.1.10/api",
        "https://100.64.0.1/api",
        "https://[::1]/api",
        "https://[::ffff:127.0.0.1]/api",
        "https://metadata.google.internal/computeMetadata",
        "https://user:pass@api.example.com/repos/rox/core",
        "https://2130706433/api",
        "https://0x7f.0.0.1/api",
        "https://evil.example/repos/rox/core",
        "https://api.github.com:8080/repos/rox/core",
    ];
    for url in blocked {
        assert!(
            validate_github_https_url(url).is_err(),
            "expected URL to be rejected: {url}"
        );
    }
    assert_eq!(
        validate_github_https_url("https://api.github.com/repos/rox/core/actions/runs")
            .expect("allowed"),
        "api.github.com"
    );
    assert_eq!(
        validate_github_https_url("https://api.github.com:443/repos/rox/core").expect("443 ok"),
        "api.github.com"
    );
}

#[test]
fn rejects_raw_tokens_in_secret_ref() {
    assert!(SecretRef::parse("ghp_1234567890").is_err());
    assert!(SecretRef::parse("github_pat_secret").is_err());
    assert!(SecretRef::parse("secret_ref:ghp_embedded").is_err());
    assert!(SecretRef::parse("secret_ref:").is_err());
    assert!(SecretRef::parse("secret_ref:has space").is_err());
    let valid = SecretRef::parse("secret_ref:gh_ci_prod").expect("opaque ref ok");
    assert_eq!(valid.as_str(), "secret_ref:gh_ci_prod");
}

#[test]
fn default_transport_fails_closed_without_plaintext_tcp() {
    let transport = UnavailableTlsTransport;
    let err = transport
        .send(HttpRequest {
            method: "GET".to_owned(),
            url: "https://api.github.com/repos/rox/core/actions/runs".to_owned(),
            headers: BTreeMap::new(),
            body: None,
            secret_ref: None,
        })
        .expect_err("must fail closed");
    assert_eq!(err.code, "tls_transport_unavailable");
}

#[test]
fn lists_reruns_and_cancels_workflow_runs_over_https_transport() {
    let list_body = json!({
        "workflow_runs": [
            { "id": 10, "run_number": 5, "name": "CI", "head_branch": "main", "status": "completed", "conclusion": "success" },
            { "id": 11, "run_number": 6, "name": "CI", "head_branch": "main", "status": "completed", "conclusion": "failure" }
        ]
    })
    .to_string();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let svc = GithubActionsService::new(HttpsOnlyTransport(RecordingTransport {
        requests: requests.clone(),
        status: 200,
        body: list_body,
    }));
    let host = MockHost {
        perms: vec!["sessions.read", "network.connect"],
        secret: Some(SecretRef::parse("secret_ref:gh_ci").expect("ref")),
    };

    let listed = svc
        .handle_tool(
            &host,
            "toolListRuns",
            json!({ "repo": "rox/core", "status": "completed", "limit": 10 }),
        )
        .expect("list ok");
    assert_eq!(listed["passRatePercent"], 50);
    assert_eq!(listed["runs"].as_array().expect("arr").len(), 2);

    let rerun = svc
        .handle_tool(
            &host,
            "toolRerun",
            json!({ "repo": "rox/core", "runId": 11, "failedJobsOnly": true }),
        )
        .expect("rerun ok");
    assert_eq!(rerun["accepted"], true);

    let cancel = svc
        .handle_tool(
            &host,
            "toolCancel",
            json!({ "repo": "rox/core", "runId": 11 }),
        )
        .expect("cancel ok");
    assert_eq!(cancel["accepted"], true);

    let recorded = requests.lock().expect("lock");
    assert_eq!(recorded.len(), 3);
    assert!(recorded[1].url.ends_with("/rerun-failed-jobs"));
    assert!(recorded[2].url.ends_with("/cancel"));
    assert_eq!(
        recorded[0].secret_ref.as_ref().map(SecretRef::as_str),
        Some("secret_ref:gh_ci")
    );
}

#[test]
fn rejects_missing_permission_and_invalid_repo() {
    let svc = GithubActionsService::new(UnavailableTlsTransport);
    let no_perm = MockHost {
        perms: vec!["sessions.read"],
        secret: None,
    };
    let err = svc
        .tool_list_runs(&no_perm, json!({ "repo": "rox/core" }))
        .expect_err("permission denied");
    assert_eq!(err.code, "permission_denied");
    assert!(validate_repo("../etc/passwd").is_err());
    assert!(validate_repo("only-one-segment").is_err());
}
