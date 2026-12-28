use serde_json::json;

use super::*;

fn patch(value: serde_json::Value) -> HomeWidgetSettingsPatch {
    serde_json::from_value(value).expect("a patch")
}

fn report(value: serde_json::Value) -> HomeSurfaceReport {
    serde_json::from_value(value).expect("a report")
}

#[test]
fn settings_stored_in_part_read_as_the_defaults_with_the_choices() {
    let settings: HomeWidgetSettings =
        serde_json::from_value(json!({"mail": {"incoming": false}, "sessions": {}})).unwrap();

    assert!(!settings.mail.incoming);
    assert!(settings.mail.needs_reply && settings.mail.brief && settings.mail.drafts);
    assert_eq!(settings.mail.rows, 5);
    assert_eq!(settings.sessions, SessionsWidgetSettings::default());
    // Nothing is remembered until the person says so.
    assert_eq!(settings.tracking, HomeWidgetTracking::default());
    assert!(!settings.tracking.actions && !settings.tracking.workspace);
}

#[test]
fn a_patch_carries_only_what_it_changes() {
    let change = patch(json!({"mail": {"needsReply": false}, "sessions": null}));

    assert_eq!(
        serde_json::to_value(&change).unwrap(),
        json!({"mail": {"needsReply": false}})
    );
}

#[test]
fn a_patch_refuses_unknown_settings_and_rows_out_of_range() {
    let unknown = json!({"mail": {"autoSend": true}});
    assert!(serde_json::from_value::<HomeWidgetSettingsPatch>(unknown).is_err());

    for rows in [1, MAX_ROWS] {
        assert!(patch(json!({"mail": {"rows": rows}})).validate().is_ok());
    }
    for rows in [0, MAX_ROWS + 1] {
        assert!(patch(json!({"mail": {"rows": rows}})).validate().is_err());
        assert!(
            patch(json!({"sessions": {"rows": rows}}))
                .validate()
                .is_err()
        );
    }
}

#[test]
fn accepts_the_report_the_app_sends() {
    let sent = report(json!({
        "surface": "phone",
        "widgets": [
            {"id": "mail-assistant", "state": "not_connected"},
            {"id": "my-tasks"},
        ],
        "actions": [{"widget": "mail-assistant", "action": "prepare_draft", "count": 2}],
        "workspace": {"views": ["email", "task"], "connectedApps": ["google_calendar"]},
    }));

    assert!(sent.validate().is_ok());
    assert_eq!(sent.surface, HomeSurface::Phone);
    assert_eq!(sent.widgets[0].state, Some(HomeWidgetState::NotConnected));
}

#[test]
fn refuses_reports_that_are_unbounded_or_carry_more_than_names() {
    let many: Vec<_> = (0..=MAX_NAMES).map(|n| format!("view-{n}")).collect();
    let widgets: Vec<_> = (0..=MAX_WIDGETS)
        .map(|n| json!({"id": format!("w{n}")}))
        .collect();
    let used = json!({"widget": "my-tasks", "action": "approve", "count": 1});

    for refused in [
        json!({"surface": "browser", "widgets": widgets}),
        json!({"surface": "browser", "widgets": [{"id": "Quarterly report"}]}),
        json!({"surface": "browser", "widgets": [], "actions": [used, used]}),
        json!({"surface": "browser", "widgets": [], "actions": [
            {"widget": "my-tasks", "action": "approve", "count": 0},
        ]}),
        json!({"surface": "browser", "widgets": [], "workspace":
            {"views": many, "connectedApps": []}}),
        json!({"surface": "browser", "widgets": [], "workspace":
            {"views": [], "connectedApps": ["someone@example.com"]}}),
    ] {
        assert!(report(refused.clone()).validate().is_err(), "{refused}");
    }
}

#[test]
fn keeps_only_actions_of_the_configurable_widgets() {
    let used = |widget: &str| json!({"widget": widget, "action": "open_item", "count": 1});
    let mut sent = report(json!({
        "surface": "browser",
        "widgets": [],
        "actions": [used("mail-assistant"), used("made-up"), used("session-review")],
    }));

    sent.keep_known_actions();

    let widgets: Vec<_> = sent.actions.iter().map(|used| &used.widget).collect();
    assert_eq!(widgets, [MAIL_WIDGET, SESSIONS_WIDGET]);
}

#[test]
fn stored_names_are_the_names_on_the_wire() {
    for surface in [
        HomeSurface::Desktop,
        HomeSurface::Browser,
        HomeSurface::Phone,
    ] {
        assert_eq!(serde_json::to_value(surface).unwrap(), surface.as_ref());
        assert_eq!(surface.as_ref().parse(), Ok(surface));
    }
    for action in [
        HomeWidgetAction::OpenItem,
        HomeWidgetAction::PrepareDraft,
        HomeWidgetAction::Approve,
        HomeWidgetAction::RequestChange,
        HomeWidgetAction::Configure,
    ] {
        assert_eq!(serde_json::to_value(action).unwrap(), action.as_ref());
        assert_eq!(action.as_ref().parse(), Ok(action));
    }
}
