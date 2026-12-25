use super::*;
use serde_json::{Value, json};

struct FakeAndroidExecutor {
    actions: Vec<EmulatorActionRequest>,
}

impl AndroidEmulatorExecutor for FakeAndroidExecutor {
    fn is_available(&self) -> bool {
        true
    }

    fn list_avds(&mut self) -> Result<Vec<AvdProfile>, AndroidEmuError> {
        Ok(vec![AvdProfile {
            name: "Pixel_8_API_35".to_owned(),
            serial: Some("emulator-5554".to_owned()),
            state: "online".to_owned(),
        }])
    }

    fn boot_avd(
        &mut self,
        avd_name: &str,
        _cold_boot: bool,
    ) -> Result<AvdProfile, AndroidEmuError> {
        Ok(AvdProfile {
            name: avd_name.to_owned(),
            serial: Some("emulator-5554".to_owned()),
            state: "booting".to_owned(),
        })
    }

    fn screenshot(&mut self, serial: &str) -> Result<EmulatorScreenshot, AndroidEmuError> {
        Ok(EmulatorScreenshot {
            serial: serial.to_owned(),
            mime_type: "image/png".to_owned(),
            data_base64: "iVBORw0KGgo=".to_owned(),
            width: 1080,
            height: 2400,
        })
    }

    fn run_action(&mut self, request: &EmulatorActionRequest) -> Result<Value, AndroidEmuError> {
        self.actions.push(request.clone());
        Ok(json!({ "ok": true, "serial": request.serial }))
    }
}

#[test]
fn strictly_refuses_physical_usb_and_tcp_serials_even_with_live_executor() {
    let mut service = AndroidEmulatorService::new(FakeAndroidExecutor {
        actions: Vec::new(),
    });
    for physical in [
        "R58M123456A",
        "ZY2245ABCD",
        "192.168.1.42:5555",
        "localhost:5555",
        "emulator-abc",
        "emulator-80",
        "emulator-5554;id",
        "",
    ] {
        let err = service
            .tool_android_emu_action(
                "sess-1",
                true,
                true,
                &json!({ "serial": physical, "kind": "home" }),
            )
            .unwrap_err();
        assert_eq!(
            err.code, "physical_device_refused",
            "expected refusal for {physical}"
        );
        let shot_err = service
            .tool_android_emu_screenshot("sess-1", true, true, &json!({ "serial": physical }))
            .unwrap_err();
        assert_eq!(shot_err.code, "physical_device_refused");
    }
    assert!(
        service
            .adb_log()
            .iter()
            .all(|e| e.outcome == AdbLogOutcome::Refused)
    );
}

#[test]
fn accepts_emulator_serial_and_validates_avd_names() {
    assert_eq!(
        validate_emulator_serial("emulator-5554").unwrap(),
        "emulator-5554"
    );
    assert_eq!(
        validate_avd_name("Pixel_8_API_35").unwrap(),
        "Pixel_8_API_35"
    );
    for bad_avd in ["", "../escape", "-no-window", "Pixel 8", "Pixel;id"] {
        assert_eq!(
            validate_avd_name(bad_avd).unwrap_err().code,
            "invalid_avd_name",
            "expected invalid_avd_name for {bad_avd}"
        );
    }
}

#[test]
fn unavailable_executor_fails_closed_and_redacts_text_logs() {
    let mut unavailable = AndroidEmulatorService::default();
    assert_eq!(
        unavailable
            .tool_android_emu_boot("sess-1", true, true, &json!({ "avdName": "Pixel_8" }))
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(
        unavailable
            .tool_android_emu_list_avds(true)
            .unwrap_err()
            .code,
        "executor_unavailable"
    );
    assert_eq!(
        unavailable
            .tool_android_emu_action(
                "sess-1",
                true,
                true,
                &json!({ "serial": "emulator-5554", "kind": "back" })
            )
            .unwrap_err()
            .code,
        "executor_unavailable"
    );

    let mut live = AndroidEmulatorService::new(FakeAndroidExecutor {
        actions: Vec::new(),
    });
    live.tool_android_emu_action(
        "sess-1",
        true,
        true,
        &json!({ "serial": "emulator-5554", "kind": "text", "text": "private-pin-1234" }),
    )
    .expect("emulator text action should succeed on fake executor");
    assert!(
        !live.adb_log()[0]
            .command_preview
            .contains("private-pin-1234")
    );
}
