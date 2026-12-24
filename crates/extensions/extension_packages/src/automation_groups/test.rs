use super::*;
use serde_json::json;

struct FakeGroupsHost(GroupStore);

impl AutomationGroupsHost for FakeGroupsHost {
    fn store(&self) -> &GroupStore {
        &self.0
    }
}

#[test]
fn automation_groups_lifecycle_move_pause_resume_and_run_all() {
    let host = FakeGroupsHost(GroupStore::default());
    host.store()
        .seed_group(AutomationGroup {
            id: "g1".to_owned(),
            name: "Ops".to_owned(),
            items: vec![
                AutomationItem {
                    id: "a1".to_owned(),
                    name: "Digest".to_owned(),
                    state: AutomationState::Active,
                    run_count: 0,
                },
                AutomationItem {
                    id: "a2".to_owned(),
                    name: "Cleanup".to_owned(),
                    state: AutomationState::Paused,
                    run_count: 0,
                },
            ],
        })
        .unwrap();

    AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "create_group", "groupId": "g2", "name": "Release" }),
    )
    .unwrap();
    AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "rename_group", "groupId": "g2", "name": "Releases" }),
    )
    .unwrap();
    AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "move_item", "automationId": "a2", "targetGroupId": "g2" }),
    )
    .unwrap();

    let ran = AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "run_all", "groupId": "g1" }),
    )
    .unwrap();
    assert_eq!(ran["triggered"], json!(["a1"]));

    let paused = AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "pause_all", "groupId": "g1" }),
    )
    .unwrap();
    assert_eq!(paused["affected"], 1);
    let skipped = AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "run_all", "groupId": "g1" }),
    )
    .unwrap();
    assert_eq!(skipped["triggered"], json!([]));

    let resumed = AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({ "action": "resume_all", "groupId": "g2" }),
    )
    .unwrap();
    assert_eq!(resumed["affected"], 1);
    assert_eq!(AutomationGroups::delete_data(&host), 2);
}

#[test]
fn automation_groups_rejects_missing_target_group() {
    let host = FakeGroupsHost(GroupStore::default());
    let err = AutomationGroups::call_tool(
        &host,
        "manage",
        &json!({
            "action": "move_item",
            "automationId": "a1",
            "targetGroupId": "missing"
        }),
    )
    .unwrap_err();
    assert_eq!(err.code, "not_found");
}
