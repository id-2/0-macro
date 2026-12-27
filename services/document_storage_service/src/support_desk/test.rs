use super::settings;

#[test]
fn half_a_configuration_is_refused() {
    assert!(settings(None, None).unwrap().is_none());
    assert!(
        settings(Some("support@example.com"), Some("one@example.com"))
            .unwrap()
            .is_some()
    );
    assert!(settings(Some("support@example.com"), None).is_err());
    assert!(settings(None, Some("one@example.com")).is_err());
}
