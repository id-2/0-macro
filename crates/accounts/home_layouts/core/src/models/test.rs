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
