use super::*;
use serde_json::json;

struct FakeChecklistHost(ChecklistStore);

impl AgentChecklistsHost for FakeChecklistHost {
    fn store(&self) -> &ChecklistStore {
        &self.0
    }
}

#[test]
fn agent_checklists_add_toggle_remove_and_cleanup() {
    let host = FakeChecklistHost(ChecklistStore::default());
    let added: ChecklistSnapshot = serde_json::from_value(
        AgentChecklists::call_tool(
            &host,
            "update",
            &json!({
                "action": "add",
                "scopeId": "s1",
                "itemId": "c1",
                "label": "Run checks"
            }),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(added.total_count, 1);
    assert_eq!(added.done_count, 0);

    let toggled: ChecklistSnapshot = serde_json::from_value(
        AgentChecklists::call_tool(
            &host,
            "update",
            &json!({
                "action": "toggle",
                "scopeId": "s1",
                "itemId": "c1"
            }),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(toggled.done_count, 1);

    let removed: ChecklistSnapshot = serde_json::from_value(
        AgentChecklists::call_tool(
            &host,
            "update",
            &json!({
                "action": "remove",
                "scopeId": "s1",
                "itemId": "c1"
            }),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(removed.total_count, 0);

    AgentChecklists::call_tool(
        &host,
        "update",
        &json!({ "action": "add", "scopeId": "s1", "label": "Leftover" }),
    )
    .unwrap();
    assert_eq!(AgentChecklists::delete_data(&host), 1);
}

#[test]
fn agent_checklists_rejects_empty_label_and_unknown_item() {
    let host = FakeChecklistHost(ChecklistStore::default());
    let err = AgentChecklists::call_tool(
        &host,
        "update",
        &json!({ "action": "add", "scopeId": "s1", "label": "  " }),
    )
    .unwrap_err();
    assert_eq!(err.code, "invalid_input");

    let missing = AgentChecklists::call_tool(
        &host,
        "update",
        &json!({ "action": "toggle", "scopeId": "missing", "itemId": "x" }),
    )
    .unwrap_err();
    assert_eq!(missing.code, "not_found");
}
