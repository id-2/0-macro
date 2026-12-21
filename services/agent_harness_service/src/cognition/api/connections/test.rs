use super::*;

#[test]
fn only_allowlisted_provider_ids_can_request_browser_setup() {
    let ids = [
        "gmail".to_owned(),
        "gmail".to_owned(),
        "google_calendar".to_owned(),
    ];
    assert_eq!(
        validated_providers(&ids).unwrap(),
        ["gmail", "google_calendar"]
    );
    for id in ["GMAIL", "https://oauth.example/consent", "custom", ""] {
        assert!(validated_providers(&[id.to_owned()]).is_err());
    }
    assert!(validated_providers(&[]).is_err());
    assert!(validated_providers(&vec!["gmail".to_owned(); PROVIDERS.len() + 1]).is_err());
}

#[test]
fn setup_url_carries_no_provider_oauth_or_account_claims() {
    let configured = url::Url::parse("https://rox.test/start?opaque=ignore#fragment").unwrap();
    assert_eq!(
        wizard_url(&configured).as_deref(),
        Some("https://rox.test/app/home?agentSetup=1")
    );
    let userinfo = url::Url::parse("https://account:secret@rox.test/").unwrap();
    assert!(wizard_url(&userinfo).is_none());
}

#[test]
fn disconnected_and_pending_are_independent_and_connected_clears_the_visible_request() {
    let provider = provider_status("gmail", "Gmail", true, true);
    assert!(provider.connected);
    assert!(!provider.requested);
    let provider = provider_status("gmail", "Gmail", false, true);
    assert!(!provider.connected);
    assert!(provider.requested);
}
