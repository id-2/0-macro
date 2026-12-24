use super::*;
use serde_json::{Value, json};

const VALID_UDID: &str = "12345678-1234-4abc-8def-1234567890ab";

struct FakeIosSimExecutor {
    available: bool,
    actions: Vec<SimulatorActionRequest>,
}

impl IosSimulatorExecutor for FakeIosSimExecutor {
    fn is_available(&self) -> bool {
        self.available
    }

    fn list_devices(&mut self, _booted_only: bool) -> Result<Vec<SimulatorDevice>, IosSimError> {
        Ok(vec![SimulatorDevice {
            udid: VALID_UDID.to_ascii_uppercase(),
            name: "iPhone 16".to_owned(),
            runtime: "iOS 18.0".to_owned(),
            state: "Booted".to_owned(),
        }])
    }

    fn attach(&mut self, udid: &str) -> Result<SimulatorDevice, IosSimError> {
        Ok(SimulatorDevice {
            udid: udid.to_owned(),
            name: "iPhone 16".to_owned(),
            runtime: "iOS 18.0".to_owned(),
            state: "Booted".to_owned(),
        })
    }

    fn screenshot(&mut self, udid: &str) -> Result<SimulatorScreenshot, IosSimError> {
        Ok(SimulatorScreenshot {
            udid: udid.to_owned(),
            mime_type: "image/png".to_owned(),
            data_base64: "iVBORw0KGgo=".to_owned(),
            width: 1179,
            height: 2556,
        })
    }

    fn run_action(&mut self, request: &SimulatorActionRequest) -> Result<Value, IosSimError> {
        self.actions.push(request.clone());
        Ok(json!({ "ok": true, "kind": request.kind }))
    }
}

#[test]
fn validates_canonical_uuid_udids_and_rejects_bad_inputs() {
    let ok = validate_simulator_udid(VALID_UDID).expect("valid UUID should pass");
    assert_eq!(ok, VALID_UDID.to_ascii_uppercase());

    for bad in [
        "",
        "../12345678-1234-4abc-8def-1234567890ab",
        "12345678-1234-4abc-8def-1234567890az",
        "1234567812344abc8def1234567890ab",
        "booted",
        "emulator-5554",
    ] {
        assert_eq!(
            validate_simulator_udid(bad).unwrap_err().code,
            "invalid_udid",
            "expected invalid_udid for {bad}"
        );
    }
}

#[test]
fn unavailable_executor_fails_closed() {
    let mut service = IosSimulatorService::default();
    assert_eq!(
        service
            .tool_ios_sim_list_devices(true, &json!({}))
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(
        service
            .tool_ios_sim_attach("sess-1", true, true, &json!({ "udid": VALID_UDID }))
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(
        service
            .tool_ios_sim_screenshot(true, true, &json!({ "udid": VALID_UDID }))
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(
        service
            .tool_ios_sim_action(
                "sess-1",
                AuditActor::Agent,
                true,
                true,
                &json!({ "udid": VALID_UDID, "kind": "home" })
            )
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(service.audit_log().len(), 1);
    assert_eq!(service.audit_log()[0].outcome, AuditOutcome::Unavailable);
}

#[test]
fn human_takeover_blocks_agent_actions_and_logs_redacted_type() {
    let executor = FakeIosSimExecutor {
        available: true,
        actions: Vec::new(),
    };
    let mut service = IosSimulatorService::new(executor);
    service.set_human_takeover("sess-1", true);

    let refused = service
        .tool_ios_sim_action(
            "sess-1",
            AuditActor::Agent,
            true,
            true,
            &json!({ "udid": VALID_UDID, "kind": "tap", "x": 100, "y": 200 }),
        )
        .unwrap_err();
    assert_eq!(refused.code, "human_takeover_active");
    assert_eq!(service.audit_log()[0].outcome, AuditOutcome::Refused);

    service
        .tool_ios_sim_action(
            "sess-1",
            AuditActor::Human,
            true,
            true,
            &json!({ "udid": VALID_UDID, "kind": "type", "text": "super-secret" }),
        )
        .expect("human actions stay allowed while takeover lock is active");
    assert_eq!(service.audit_log()[1].outcome, AuditOutcome::Recorded);
    assert!(!service.audit_log()[1].detail.contains("super-secret"));
}
