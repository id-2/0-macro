use super::*;
use serde_json::json;

struct FakeXcodeExecutor {
    available: bool,
    outcome: Result<XcresultSummary, XcodeError>,
    captured: Vec<BuildRequest>,
}

impl XcodeExecutor for FakeXcodeExecutor {
    fn is_available(&self) -> bool {
        self.available
    }

    fn execute_build(&mut self, request: &BuildRequest) -> Result<XcresultSummary, XcodeError> {
        self.captured.push(request.clone());
        self.outcome.clone()
    }
}

#[test]
fn unavailable_executor_fails_closed_without_fabricating_pass() {
    let mut service = XcodeBuildsService::default();
    let err = service
        .tool_xcode_build(
            "sess-1",
            true,
            true,
            &json!({ "scheme": "DemoApp", "action": "build" }),
        )
        .expect_err("must fail closed when no macOS runner is attached");
    assert_eq!(err.code, "executor_unavailable");

    let status = service
        .tool_xcode_status("sess-1", true, &json!({}))
        .expect("status read should succeed");
    assert_eq!(status["runnerAvailable"], json!(false));
    assert_eq!(status["run"]["state"], json!("unavailable"));
    assert_eq!(status["run"]["errorCode"], json!("executor_unavailable"));
}

#[test]
fn parses_nested_xcresult_diagnostics_and_test_failures() {
    let payload = json!({
        "buildStatus": "failed",
        "actions": [
            {
                "buildResult": {
                    "issues": {
                        "errorSummaries": {
                            "_values": [
                                {
                                    "message": { "_value": "Cannot find 'missingVar' in scope" },
                                    "producingTarget": { "_value": "AppCore" },
                                    "documentLocationInCreatingWorkspace": { "_value": "Sources/App.swift" },
                                    "startingLineNumber": { "_value": "42" }
                                }
                            ]
                        },
                        "warningSummaries": {
                            "_values": [
                                {
                                    "message": { "_value": "Unused variable 'tmp'" },
                                    "line": 12
                                }
                            ]
                        }
                    }
                },
                "actionResult": {
                    "issues": {
                        "testFailureSummaries": {
                            "_values": [
                                {
                                    "testCaseName": { "_value": "LoginTests.testRejectsBadToken" },
                                    "message": { "_value": "XCTAssertTrue failed" },
                                    "startingLineNumber": { "_value": "88" }
                                }
                            ]
                        }
                    }
                }
            }
        ]
    })
    .to_string();

    let summary = parse_xcresult_json(&payload, 50).expect("valid xcresult JSON should parse");
    assert_eq!(summary.status, "failed");
    assert_eq!(summary.error_count, 1);
    assert_eq!(summary.warning_count, 1);
    assert_eq!(summary.test_failure_count, 1);
    assert_eq!(summary.diagnostics[0].target.as_deref(), Some("AppCore"));
    assert_eq!(summary.diagnostics[0].line, Some(42));
    assert_eq!(
        summary.test_failures[0].test_name,
        "LoginTests.testRejectsBadToken"
    );
    assert!(!summary.truncated);
}

#[test]
fn rejects_malformed_xcresult_and_unsafe_build_inputs() {
    assert_eq!(
        parse_xcresult_json("not-json", 10).unwrap_err().code,
        "invalid_xcresult"
    );
    assert_eq!(
        parse_xcresult_json("[]", 10).unwrap_err().code,
        "invalid_xcresult"
    );
    assert_eq!(validate_scheme("").unwrap_err().code, "invalid_input");
    assert_eq!(
        validate_scheme("-configuration").unwrap_err().code,
        "invalid_input"
    );
    assert_eq!(
        validate_scheme("App;rm -rf /").unwrap_err().code,
        "invalid_input"
    );
    assert_eq!(
        validate_project_path(Some("../secret.xcodeproj"))
            .unwrap_err()
            .code,
        "invalid_input"
    );
    assert_eq!(
        validate_project_path(Some("App.xcodeproj\0bad"))
            .unwrap_err()
            .code,
        "invalid_input"
    );
}

#[test]
fn records_fake_executor_failure_and_serves_last_failure() {
    let summary = XcresultSummary {
        status: "failed".to_owned(),
        error_count: 1,
        warning_count: 0,
        test_failure_count: 0,
        diagnostics: vec![XcodeDiagnostic {
            severity: DiagnosticSeverity::Error,
            message: "linker failed".to_owned(),
            file: None,
            line: None,
            column: None,
            target: Some("App".to_owned()),
        }],
        test_failures: Vec::new(),
        truncated: false,
    };
    let executor = FakeXcodeExecutor {
        available: true,
        outcome: Ok(summary),
        captured: Vec::new(),
    };
    let mut service = XcodeBuildsService::new(executor);
    let built = service
        .tool_xcode_build(
            "sess-1",
            true,
            true,
            &json!({
                "scheme": "DemoApp",
                "action": "test",
                "configuration": "release",
                "projectPath": "ios/DemoApp.xcodeproj"
            }),
        )
        .expect("fake executor build should return record");
    assert_eq!(built["state"], json!("failed"));

    let last = service
        .tool_xcode_last_failure("sess-1", true, &json!({}))
        .expect("last failure should be found");
    assert_eq!(last["source"], json!("build_run"));
    assert_eq!(last["summary"]["errorCount"], json!(1));
}
