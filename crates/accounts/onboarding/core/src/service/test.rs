use super::*;

/// A consumer mail provider, kept apart from the address so it reads as a
/// domain rather than a person.
const CONSUMER_DOMAIN: &str = "gmail.com";

fn user(domain: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(format!("macro|tester@{domain}")).expect("valid test user id")
}

#[test]
fn suggested_team_domain_offers_custom_domains_only() {
    // Custom domain: worth suggesting a domain team — the same judgment
    // the teams service applies when claiming a domain on create.
    assert_eq!(
        suggested_team_domain(&user("example.com")).as_deref(),
        Some("example.com")
    );

    // Generic consumer provider, or the address every personal Rox account
    // gets: no domain team to suggest.
    assert_eq!(suggested_team_domain(&user(CONSUMER_DOMAIN)), None);
    assert_eq!(suggested_team_domain(&user("rox.one")), None);
}

#[test]
fn prompt_ids_accept_card_slugs_and_reject_everything_else() {
    for valid in [
        "import:files",
        "home-setup",
        "pull-request-repositories",
        "a1_b",
    ] {
        assert!(PromptId::parse(valid).is_some(), "{valid}");
    }
    for invalid in [
        "",
        "Import:files",
        ":files",
        "has space",
        "slash/id",
        &"a".repeat(65),
    ] {
        assert!(PromptId::parse(invalid).is_none(), "{invalid}");
    }
}
