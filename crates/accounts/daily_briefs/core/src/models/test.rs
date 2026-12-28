use super::*;

fn settings(show_at: i16, hidden: &[&str]) -> DailyBriefSettings {
    DailyBriefSettings {
        enabled: true,
        show_at,
        hidden_sources: hidden.iter().map(|id| id.to_string()).collect(),
    }
}

#[test]
fn the_defaults_and_the_edges_of_a_day_are_valid() {
    assert!(DailyBriefSettings::default().validate().is_ok());
    assert!(settings(0, &[]).validate().is_ok());
    assert!(settings(1439, &["mail", "crm"]).validate().is_ok());
}

#[test]
fn settings_the_app_could_not_have_made_are_refused() {
    for refused in [
        settings(-1, &[]),
        settings(1440, &[]),
        settings(540, &[""]),
        settings(540, &["Mail"]),
        settings(540, &["mail", "mail"]),
        settings(540, &["a".repeat(65).as_str()]),
        settings(540, &["mail"; 65]),
    ] {
        assert!(
            matches!(refused.validate(), Err(DailyBriefError::Invalid(_))),
            "{refused:?}"
        );
    }
}
