use super::*;

#[test]
fn a_reachable_https_base_is_accepted_without_its_trailing_slash() {
    assert_eq!(
        checked("X", "https://dev-gateway.rox.one/dss/", false).unwrap(),
        "https://dev-gateway.rox.one/dss"
    );
    assert_eq!(
        checked("X", "wss://dev-gateway.rox.one/ws", true).unwrap(),
        "wss://dev-gateway.rox.one/ws"
    );
}

#[test]
fn loopback_credentialed_or_wrong_scheme_addresses_are_refused() {
    for (raw, websocket) in [
        ("http://localhost:8080", false),
        ("http://127.0.0.1:8080", false),
        ("https://user:pass@rox.one", false),
        ("https://rox.one/?a=1", false),
        ("wss://rox.one/ws", false),
        ("https://rox.one", true),
    ] {
        assert!(checked("X", raw, websocket).is_err(), "{raw}");
    }
}

#[test]
fn a_browser_url_may_be_local_but_must_be_plain_http() {
    assert_eq!(
        browser_url("X", "http://localhost:3000/").unwrap(),
        "http://localhost:3000"
    );
    assert_eq!(
        browser_url("X", "https://rox.one").unwrap(),
        "https://rox.one"
    );
    for raw in [
        "javascript:alert(1)",
        "https://user:pass@rox.one",
        "https://rox.one/?a=1",
        "https://rox.one/#x",
    ] {
        assert!(browser_url("X", raw).is_err(), "{raw}");
    }
}

#[test]
fn the_agent_exports_to_a_reachable_intake_tagged_with_the_deployment_and_to_none_on_loopback() {
    use rox_env::Environment;
    assert_eq!(
        telemetry(
            "https://macro-prox-dev.macroverse.workers.dev/i/otlp",
            Environment::Develop
        )
        .unwrap(),
        vec![
            (
                TELEMETRY_KEY,
                "https://macro-prox-dev.macroverse.workers.dev/i/otlp".to_owned()
            ),
            (TELEMETRY_ENVIRONMENT_KEY, "dev".to_owned()),
        ]
    );
    assert_eq!(
        telemetry("http://otel-collector:4318", Environment::Local).unwrap(),
        vec![
            (TELEMETRY_KEY, "http://otel-collector:4318".to_owned()),
            (TELEMETRY_ENVIRONMENT_KEY, "local".to_owned()),
        ]
    );
    assert_eq!(
        telemetry("http://localhost:4318", Environment::Local).unwrap(),
        Vec::new()
    );
    assert!(telemetry("https://user:pass@intake.example.com", Environment::Develop).is_err());
}
