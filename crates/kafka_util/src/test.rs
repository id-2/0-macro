use super::*;

#[test]
fn unset_transport_keeps_local_plaintext_and_deployed_iam() {
    for (environment, expected) in [
        (Environment::Local, KafkaTransport::Plaintext),
        (Environment::Develop, KafkaTransport::MskIam),
        (Environment::Production, KafkaTransport::MskIam),
    ] {
        assert_eq!(
            KafkaTransport::select(None, || environment).unwrap(),
            expected
        );
    }
}

#[test]
fn private_plaintext_override_needs_no_environment() {
    let configured = Some(OsStr::new("private-plaintext"));
    assert_eq!(
        KafkaTransport::select(configured, || panic!("override consulted ENVIRONMENT")).unwrap(),
        KafkaTransport::Plaintext
    );
}

#[test]
fn invalid_explicit_transport_never_falls_back() {
    for value in ["", "plaintext", "PRIVATE-PLAINTEXT", "private-plaintext "] {
        let configured = Some(OsStr::new(value));
        assert!(
            KafkaTransport::select(configured, || panic!("invalid transport fell back"))
                .is_err()
        );
    }
}

#[cfg(unix)]
#[test]
fn non_unicode_explicit_transport_is_rejected() {
    use std::os::unix::ffi::OsStrExt as _;

    let configured = Some(OsStr::from_bytes(b"private-plaintext\xff"));
    assert!(KafkaTransport::select(configured, || Environment::Local).is_err());
}

struct TestConsumerGroup;

impl GroupName for TestConsumerGroup {
    const GROUP_NAME: &'static str = "consumer-group";
}

struct LatestConsumerGroup;

impl GroupName for LatestConsumerGroup {
    const GROUP_NAME: &'static str = "latest-group";
    const INITIAL_OFFSET: InitialOffset = InitialOffset::Latest;
}

#[test]
fn grouped_config_starts_new_partitions_where_the_group_asks() {
    let config = grouped_config::<LatestConsumerGroup>("broker:9092");

    assert_eq!(config.get("group.id"), Some("latest-group"));
    assert_eq!(config.get("auto.offset.reset"), Some("latest"));
}

#[test]
fn producer_config_uses_brokers_and_message_timeout() {
    let config = producer_config("broker-a:9092,broker-b:9092");

    assert_eq!(
        config.get("bootstrap.servers"),
        Some("broker-a:9092,broker-b:9092")
    );
    assert_eq!(config.get("message.timeout.ms"), Some(MESSAGE_TIMEOUT_MS));
    assert_eq!(config.get("enable.auto.commit"), None);
}

#[test]
fn grouped_config_uses_named_group_manual_commits_and_earliest_offsets() {
    let config = grouped_config::<TestConsumerGroup>("broker-a:9092,broker-b:9092");

    assert_eq!(
        config.get("bootstrap.servers"),
        Some("broker-a:9092,broker-b:9092")
    );
    assert_eq!(config.get("group.id"), Some("consumer-group"));
    assert_eq!(config.get("enable.auto.commit"), Some("false"));
    assert_eq!(config.get("auto.offset.reset"), Some("earliest"));
}

#[test]
fn ungrouped_config_uses_unique_internal_groups_without_offset_storage() {
    let first = ungrouped_config("broker:9092");
    let second = ungrouped_config("broker:9092");
    let first_group = first.get("group.id").unwrap();
    let second_group = second.get("group.id").unwrap();

    assert!(first_group.starts_with(UNGROUPED_GROUP_PREFIX));
    assert!(second_group.starts_with(UNGROUPED_GROUP_PREFIX));
    assert_ne!(first_group, second_group);
    assert_eq!(first.get("enable.auto.commit"), Some("false"));
    assert_eq!(first.get("enable.auto.offset.store"), Some("false"));
    assert_eq!(first.get("auto.offset.reset"), None);
}
