use agent_client_protocol::schema::v1::{SessionConfigKind, SessionConfigSelectOptions};

use super::*;

const MODEL: &str = "fireworks/kimi-k3";

#[test]
fn a_pinned_session_names_only_its_model_and_its_provider() {
    let placement = Placement::of(Processing::Pinned, MODEL, false);

    assert!(placement.auxiliary.is_empty());
    assert_eq!(placement.external_recipients, ["fireworks"]);
    assert_eq!(placement.executor, EXECUTOR);
    assert_eq!(placement.history_store, HISTORY_STORE);
}

#[test]
fn helpers_name_every_model_and_recipient_that_reads_the_conversation() {
    let placement = Placement::of(Processing::Helpers, MODEL, false);

    let models: Vec<_> = placement.auxiliary.iter().map(|aux| aux.model).collect();
    assert_eq!(
        models,
        [
            OPENER_MODEL,
            SUMMARY_MODEL,
            ROUTING_CLASSIFIER,
            TITLE_MODEL,
            ACTIVITY_MODEL
        ]
    );
    assert_eq!(
        placement.external_recipients,
        [
            "fireworks",
            "rox",
            "google",
            ROUTING_CLASSIFIER,
            "anthropic"
        ]
    );
}

#[test]
fn an_agent_key_has_no_opener_and_summarizes_on_its_own_model() {
    let placement = Placement::of(Processing::Helpers, MODEL, true);

    let models: Vec<_> = placement.auxiliary.iter().map(|aux| aux.model).collect();
    assert_eq!(models, [ROUTING_CLASSIFIER, TITLE_MODEL, ACTIVITY_MODEL]);
}

#[test]
fn auto_names_every_model_it_may_choose() {
    let placement = Placement::of(Processing::Helpers, AUTO_MODEL, false);

    let auto: Vec<_> = placement
        .auxiliary
        .iter()
        .filter(|aux| aux.role == "auto")
        .map(|aux| aux.model)
        .collect();
    assert_eq!(auto, [resolve(AUTO_MODEL), MID_MODEL, HIGH_MODEL]);
    assert!(
        !placement
            .external_recipients
            .iter()
            .any(|r| r == AUTO_MODEL)
    );
}

#[test]
fn auto_cannot_be_pinned() {
    let option = processing_config_option(Processing::Helpers, AUTO_MODEL, false);
    let SessionConfigKind::Select(select) = option.kind else {
        panic!("processing is a select");
    };
    let SessionConfigSelectOptions::Ungrouped(choices) = select.options else {
        panic!("processing choices are ungrouped");
    };
    let values: Vec<_> = choices
        .iter()
        .map(|choice| choice.value.to_string())
        .collect();
    assert_eq!(values, [Processing::Helpers.as_str()]);
    assert!(!Processing::can_pin(AUTO_MODEL));
}

#[test]
fn the_option_reports_the_current_placement() {
    let option = processing_config_option(Processing::Pinned, MODEL, false);

    assert_eq!(option.id.to_string(), PROCESSING_CONFIG_ID);
    let placement = option
        .meta
        .as_ref()
        .and_then(|meta| meta.get("macro.placement"))
        .expect("the placement rides on the option");
    assert_eq!(
        placement,
        &serde_json::to_value(Placement::of(Processing::Pinned, MODEL, false)).unwrap()
    );
    assert!(
        option
            .description
            .as_deref()
            .is_some_and(|text| text.contains("only"))
    );
}

#[test]
fn processing_round_trips_through_its_value() {
    for processing in [Processing::Helpers, Processing::Pinned] {
        assert_eq!(Processing::parse(processing.as_str()), Some(processing));
    }
    assert_eq!(Processing::parse("cloud"), None);
}
