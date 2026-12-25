use super::clean_agent_session_name;

/// Sessions disclose the model their titles go to by this name.
#[test]
fn titles_run_on_the_model_sessions_disclose() {
    assert_eq!(
        agent_loop::PredefinedModel::Fast.to_string(),
        agent_session_core::processing::TITLE_MODEL
    );
}

#[test]
fn trims_quotes_and_collapses_whitespace() {
    assert_eq!(
        clean_agent_session_name("  \"Fix   Flaky\nTests\"  "),
        "Fix Flaky Tests"
    );
}

#[test]
fn limits_length() {
    let raw = "a".repeat(120);
    assert_eq!(clean_agent_session_name(&raw).len(), 100);
}
