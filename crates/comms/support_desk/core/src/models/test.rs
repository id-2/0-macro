use super::*;

fn team(name: &str, slug: &str) -> SupportClient {
    SupportClient {
        owner: SupportOwner::Team(Uuid::nil()),
        name: name.into(),
        slug: slug.into(),
    }
}

#[test]
fn a_channel_is_named_after_the_teams_handle() {
    assert_eq!(
        team("Acme Inc", "ACME").channel_name(),
        "Служба поддержки x ACME"
    );
}

#[test]
fn a_team_without_its_own_handle_is_named_by_its_name() {
    assert_eq!(
        team("Acme Inc", "MACRO").channel_name(),
        "Служба поддержки x Acme Inc"
    );
}

#[test]
fn a_long_name_fits_the_column() {
    assert_eq!(
        team(&"я".repeat(400), "MACRO")
            .channel_name()
            .chars()
            .count(),
        MAX_CHANNEL_NAME_CHARS
    );
}

#[test]
fn settings_accept_several_operators() {
    let settings =
        SupportSettings::parse("support@example.com", "one@example.com, two@example.com,").unwrap();
    assert_eq!(settings.operators.len(), 2);
    assert!(SupportSettings::parse("not an address", "").is_err());
}
