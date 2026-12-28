use super::*;

fn layout(ids: &[&str]) -> HomeLayout {
    HomeLayout {
        widgets: ids
            .iter()
            .map(|id| HomeWidgetPlacement {
                id: id.to_string(),
                enabled: true,
                span: HomeWidgetSpan::Half,
            })
            .collect(),
    }
}

#[test]
fn accepts_the_layouts_the_app_saves() {
    assert!(layout(&["ask-rox", "my-tasks"]).validate().is_ok());
}

#[test]
fn refuses_an_empty_a_repeated_and_an_unbounded_list() {
    let long = "a".repeat(MAX_WIDGET_ID_BYTES + 1);
    let ids: Vec<String> = (0..=MAX_WIDGETS).map(|n| format!("w{n}")).collect();
    let many: Vec<&str> = ids.iter().map(String::as_str).collect();

    for ids in [
        &[][..],
        &["my-tasks", "my-tasks"],
        &[""],
        &["My Tasks"],
        &[long.as_str()],
        &many,
    ] {
        assert!(layout(ids).validate().is_err(), "{ids:?}");
    }
}

#[test]
fn spans_travel_as_the_web_app_writes_them() {
    let spans = [
        (HomeWidgetSpan::Third, "1/3"),
        (HomeWidgetSpan::Half, "1/2"),
        (HomeWidgetSpan::TwoThirds, "2/3"),
        (HomeWidgetSpan::Full, "full"),
    ];

    for (span, text) in spans {
        assert_eq!(serde_json::to_value(span).unwrap(), text);
    }
}

fn applicable(personal: Option<HomeLayout>, team: Option<HomeLayout>) -> ApplicableHomeLayouts {
    ApplicableHomeLayouts {
        personal,
        team,
        global: None,
        team_id: None,
        can_edit_team: false,
    }
}

#[test]
fn showing_a_widget_keeps_the_layout_in_effect_and_puts_it_last() {
    let layouts = applicable(None, Some(layout(&["ask-rox", "my-tasks"])));

    let changed = layouts
        .with_widget("mail-assistant", true, Some(HomeWidgetSpan::Full))
        .expect("a change");

    let ids: Vec<&str> = changed.widgets.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["ask-rox", "my-tasks", "mail-assistant"]);
    assert_eq!(changed.widgets[2].span, HomeWidgetSpan::Full);
    assert!(!layouts.shows("mail-assistant"));
    assert!(applicable(Some(changed), None).shows("mail-assistant"));
}

#[test]
fn hiding_a_widget_keeps_its_place_and_width() {
    let layouts = applicable(Some(layout(&["mail-assistant", "my-tasks"])), None);

    let changed = layouts
        .with_widget("mail-assistant", false, None)
        .expect("a change");

    assert_eq!(changed.widgets[0].id, "mail-assistant");
    assert_eq!(changed.widgets[0].span, HomeWidgetSpan::Half);
    assert!(!applicable(Some(changed), None).shows("mail-assistant"));
}

#[test]
fn a_widget_already_as_asked_changes_nothing() {
    let shown = applicable(Some(layout(&["mail-assistant"])), None);
    assert_eq!(shown.with_widget("mail-assistant", true, None), None);
    assert_eq!(shown.with_widget("session-review", false, None), None);
    assert_eq!(
        applicable(None, None).with_widget("mail-assistant", false, None),
        None
    );
}
