use super::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

struct FakeBrowserHost {
    now: u64,
    permissions: BTreeSet<String>,
    hosts: Vec<String>,
    storage: BTreeMap<String, Value>,
    cdp_calls: Vec<BrowserActionRequest>,
    form_submissions: BTreeMap<String, String>,
    stopped_groups: Vec<(String, String)>,
    frame_seq: u64,
}

impl FakeBrowserHost {
    fn new() -> Self {
        Self {
            now: 1_700_000_000,
            permissions: BTreeSet::from([
                "sessions.read".to_owned(),
                "computer.control".to_owned(),
                "process.launch".to_owned(),
                "network.connect".to_owned(),
                "files.write".to_owned(),
            ]),
            hosts: vec!["127.0.0.1".to_owned(), "localhost".to_owned()],
            storage: BTreeMap::new(),
            cdp_calls: Vec::new(),
            form_submissions: BTreeMap::new(),
            stopped_groups: Vec::new(),
            frame_seq: 0,
        }
    }
}

impl BrowserHost for FakeBrowserHost {
    fn now_secs(&self) -> u64 {
        self.now
    }
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn allowed_hosts(&self) -> Vec<String> {
        self.hosts.clone()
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
    fn spawn_browser(
        &mut self,
        _runtime_id: &str,
        initial_url: &str,
    ) -> Result<(String, String, PreviewFrame), PackageError> {
        self.frame_seq += 1;
        Ok((
            "bsess-1".to_owned(),
            "/tmp/rox-browser-captures/bsess-1".to_owned(),
            PreviewFrame {
                sequence: self.frame_seq,
                url: initial_url.to_owned(),
                mime_type: "image/jpeg".to_owned(),
                jpeg_base64: "/9j/4AAQSkZJRgABAQ==".to_owned(),
                captured_at_secs: self.now,
                width: Some(1280),
                height: Some(720),
                mime: Some("image/jpeg".to_owned()),
                data_base64: Some("/9j/4AAQSkZJRgABAQ==".to_owned()),
            },
        ))
    }
    fn run_cdp_action(
        &mut self,
        _browser_session_id: &str,
        request: &BrowserActionRequest,
    ) -> Result<BrowserActionOutcome, PackageError> {
        self.cdp_calls.push(request.clone());
        if request.action == "fill"
            && let (Some(sel), Some(val)) = (&request.selector, &request.value)
        {
            self.form_submissions.insert(sel.clone(), val.clone());
        }
        self.frame_seq += 1;
        let url = request
            .url
            .clone()
            .unwrap_or_else(|| "http://127.0.0.1:8080/test-form".to_owned());
        Ok(BrowserActionOutcome {
            url: url.clone(),
            title: Some("Test Form".to_owned()),
            output_text: format!("ok:{}", request.action),
            frame: PreviewFrame {
                sequence: self.frame_seq,
                url,
                mime_type: "image/jpeg".to_owned(),
                jpeg_base64: "/9j/4AAQSkZJRgABAQ==".to_owned(),
                captured_at_secs: self.now,
                width: Some(1280),
                height: Some(720),
                mime: Some("image/jpeg".to_owned()),
                data_base64: Some("/9j/4AAQSkZJRgABAQ==".to_owned()),
            },
            refs: vec![AccessibilityRef {
                ref_id: "@e1".to_owned(),
                role: "textbox".to_owned(),
                name: "Email".to_owned(),
                value: self.form_submissions.get("#email").cloned(),
                focusable: true,
                disabled: false,
            }],
        })
    }
    fn capture_preview(&mut self, _browser_session_id: &str) -> Result<PreviewFrame, PackageError> {
        self.frame_seq += 1;
        Ok(PreviewFrame {
            sequence: self.frame_seq,
            url: "http://127.0.0.1:8080/test-form".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            jpeg_base64: "/9j/4AAQSkZJRgABAQ==".to_owned(),
            captured_at_secs: self.now,
            width: Some(1280),
            height: Some(720),
            mime: Some("image/jpeg".to_owned()),
            data_base64: Some("/9j/4AAQSkZJRgABAQ==".to_owned()),
        })
    }
    fn stop_browser_and_clean(
        &mut self,
        browser_session_id: &str,
        capture_dir: &str,
    ) -> Result<(), PackageError> {
        self.stopped_groups
            .push((browser_session_id.to_owned(), capture_dir.to_owned()));
        Ok(())
    }
}

#[test]
fn acceptance_open_fill_form_and_preview_frame() {
    let mut host = FakeBrowserHost::new();
    let opened = AgentBrowser::open(
        &mut host,
        "agent-sess-1",
        "rt-local",
        "http://127.0.0.1:8080/test-form",
    )
    .expect("open session");
    assert_eq!(opened.state, SessionState::Ready);
    assert_eq!(opened.control, ControlState::Agent);

    let outcome = AgentBrowser::run(
        &mut host,
        "agent-sess-1",
        &opened.id,
        &BrowserActionRequest {
            action: "fill".to_owned(),
            selector: Some("#email".to_owned()),
            ref_id: Some("@e1".to_owned()),
            value: Some("qa@rox.test".to_owned()),
            url: None,
            x: None,
            y: None,
            delta_x: None,
            delta_y: None,
            key: None,
        },
    )
    .expect("fill form");
    assert_eq!(
        host.form_submissions.get("#email").map(String::as_str),
        Some("qa@rox.test")
    );
    assert!(outcome.frame.sequence >= 2);
    assert_eq!(outcome.frame.url, "http://127.0.0.1:8080/test-form");

    let frame = AgentBrowser::preview(&mut host, "agent-sess-1", &opened.id).expect("preview");
    assert!(frame.sequence >= 3);
}

#[test]
fn negative_revoked_control_refuses_next_action_with_zero_cdp_commands() {
    let mut host = FakeBrowserHost::new();
    let opened = AgentBrowser::open(
        &mut host,
        "agent-sess-1",
        "rt-local",
        "http://127.0.0.1:8080/test-form",
    )
    .expect("open");

    AgentBrowser::revoke_control(&mut host, &opened.id).expect("revoke");
    let err = AgentBrowser::run(
        &mut host,
        "agent-sess-1",
        &opened.id,
        &BrowserActionRequest {
            action: "click".to_owned(),
            selector: Some("#submit".to_owned()),
            ref_id: None,
            value: None,
            url: None,
            x: None,
            y: None,
            delta_x: None,
            delta_y: None,
            key: None,
        },
    )
    .expect_err("must reject after revoke");

    assert_eq!(err.code, "control_revoked");
    assert!(host.cdp_calls.is_empty(), "0 CDP commands after revoke");

    // Disallowed host rejected before spawn
    let bad_host = AgentBrowser::open(
        &mut host,
        "agent-sess-1",
        "rt-local",
        "https://evil.example.net/steal",
    )
    .expect_err("disallowed host");
    assert_eq!(bad_host.code, "host_not_allowed");
}

#[test]
fn cleanup_disable_and_delete_data_and_previous_compat() {
    let mut host = FakeBrowserHost::new();
    let opened = AgentBrowser::open(
        &mut host,
        "agent-sess-1",
        "rt-local",
        "http://127.0.0.1:8080/test-form",
    )
    .expect("open");

    // Previous version 0.1.0 can read preview from the same storage schema
    let prev_out = previous::dispatch_tool(
        &mut host,
        "browser-preview",
        "agent-sess-1",
        &json!({ "browserSessionId": opened.id }),
    )
    .expect("0.1.0 rollback compat");
    assert!(prev_out["sequence"].as_u64().unwrap_or(0) >= 1);

    // Disable stops process group and cleans captures, keeps closed metadata
    let stopped = AgentBrowser::on_disable(&mut host).expect("disable");
    assert_eq!(stopped, 1);
    assert_eq!(host.stopped_groups.len(), 1);
    // Repeated close is idempotent and does not call stop twice
    let second = AgentBrowser::close(&mut host, None, &opened.id).expect("idempotent close");
    assert_eq!(second.state, SessionState::Closed);
    assert_eq!(host.stopped_groups.len(), 1);

    // delete-data purges all stored records
    let removed = AgentBrowser::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("sessions/").is_empty());

    // Diagnose reports missing permission
    host.permissions.remove("computer.control");
    let issues = AgentBrowser::diagnose(&host);
    assert!(issues.iter().any(|i| i.code == "missing_computer_control"));
}

#[test]
fn unconfigured_backend_returns_executor_unavailable_and_blocks_schemes() {
    let mut unconfigured = UnconfiguredBrowserHost::new(vec!["127.0.0.1".to_owned()], 1_700_000_000);
    let err = unconfigured
        .spawn_browser("rt-local", "http://127.0.0.1:8080")
        .expect_err("missing backend must fail closed");
    assert_eq!(err.code, "executor_unavailable");

    for blocked in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:text/html,hi",
        "http://169.254.169.254/latest/meta-data",
        "https://metadata.google.internal/computeMetadata/v1",
        "http://localhost.evil.example/path",
        "http://example.com/plain-http",
    ] {
        let res = validate_allowed_url(
            blocked,
            &[
                "127.0.0.1".to_owned(),
                "localhost".to_owned(),
                "169.254.169.254".to_owned(),
                "metadata.google.internal".to_owned(),
                "example.com".to_owned(),
            ],
        );
        assert!(res.is_err(), "expected {blocked} to be blocked");
    }

    let oversized = PreviewFrame {
        sequence: 1,
        url: "http://127.0.0.1:8080".to_owned(),
        mime_type: "image/png".to_owned(),
        jpeg_base64: "AQID".to_owned(),
        captured_at_secs: 1,
        width: Some(MAX_PREVIEW_LONGEST_SIDE_PX + 1),
        height: Some(720),
        mime: Some("image/png".to_owned()),
        data_base64: Some("AQID".to_owned()),
    };
    assert_eq!(oversized.validate_bounds().unwrap_err().code, "output_too_large");
}
