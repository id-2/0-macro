use super::*;
<<<<<<< HEAD
use crate::fake::FakeFeatureFlags;

const KEY: ProductKey = crate::product_key!("enable-example");
const SWITCH: &str = "enable-example-switch";

fn user() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from("macro|person@example.com".to_owned()).unwrap()
}

fn answered(key: &str, value: FlagValue) -> FlagSnapshot {
    FlagSnapshot::new([(key.to_owned(), value)])
}

#[test]
fn a_product_key_reads_its_legacy_key_plus_v2() {
    assert_eq!(KEY.legacy_key(), "enable-example");
    assert_eq!(KEY.read_key(), "enable-example-v2");
    assert_eq!(String::from(KEY), "enable-example-v2");
    assert!(is_read_key_of("enable-example", "enable-example-v2"));
    assert!(!is_read_key_of("enable-example", "enable-example"));
    assert!(!is_read_key_of("enable-example", "enable-other-v2"));
    assert!(!is_read_key_of("enable-example", "enable-example-v3"));
}

#[test]
#[should_panic(expected = "legacy key plus PRODUCT_KEY_SUFFIX")]
fn a_hand_written_read_key_is_refused() {
    let _ = ProductKey::from_parts("enable-example", "enable-example");
}

#[test]
fn a_product_capability_is_on_unless_the_provider_answered_false() {
    assert!(FlagSnapshot::default().product_enabled(KEY));
    assert!(answered(KEY.read_key(), FlagValue::Boolean(true)).product_enabled(KEY));
    assert!(
        answered(KEY.read_key(), FlagValue::Variant("compact".to_owned())).product_enabled(KEY)
    );
    assert!(!answered(KEY.read_key(), FlagValue::Boolean(false)).product_enabled(KEY));
}

#[test]
fn an_explicit_false_on_the_legacy_key_no_longer_disables_the_capability() {
    // The legacy key's cohort answer is ignored.
    assert!(answered(KEY.legacy_key(), FlagValue::Boolean(false)).product_enabled(KEY));
    // The new key's `false` is the operator's prohibition.
    let both = FlagSnapshot::new([
        (KEY.legacy_key().to_owned(), FlagValue::Boolean(true)),
        (KEY.read_key().to_owned(), FlagValue::Boolean(false)),
    ]);
    assert!(!both.product_enabled(KEY));
}

#[test]
fn a_switch_is_off_unless_the_provider_enabled_it() {
    assert!(!FlagSnapshot::default().is_enabled(SWITCH));
    assert!(!answered(SWITCH, FlagValue::Boolean(false)).is_enabled(SWITCH));
    assert!(answered(SWITCH, FlagValue::Boolean(true)).is_enabled(SWITCH));
    assert!(answered(SWITCH, FlagValue::Variant("compact".to_owned())).is_enabled(SWITCH));
}

#[test]
fn a_failed_load_reads_a_product_capability_as_on() {
    assert!(product_enabled_or_fallback(
        Err(rootcause::report!("provider unavailable")),
        KEY
    ));
    assert!(product_enabled_or_fallback(
        Ok(FlagSnapshot::default()),
        KEY
    ));
    assert!(product_enabled_or_fallback(
        Ok(answered(KEY.legacy_key(), FlagValue::Boolean(false))),
        KEY
    ));
    assert!(!product_enabled_or_fallback(
        Ok(answered(KEY.read_key(), FlagValue::Boolean(false))),
        KEY
    ));
}

#[tokio::test]
async fn a_product_capability_resolves_the_same_for_every_kind_of_no_answer() {
    // No provider composed.
    assert!(product_enabled_for(None::<&FakeFeatureFlags>, &user(), KEY).await);

    for (result, expected) in [
        // The load failed.
        (Err("provider unavailable".to_owned()), true),
        // The provider does not know the key.
        (Ok(FlagSnapshot::default()), true),
        // The provider answered `false` only for the legacy key.
        (
            Ok(answered(KEY.legacy_key(), FlagValue::Boolean(false))),
            true,
        ),
        // The provider answered the read key.
        (
            Ok(answered(KEY.read_key(), FlagValue::Boolean(false))),
            false,
        ),
        (Ok(answered(KEY.read_key(), FlagValue::Boolean(true))), true),
    ] {
        let mut flags = FakeFeatureFlags::default();
        flags.set(user(), result);
        assert_eq!(
            product_enabled_for(Some(&flags), &user(), KEY).await,
            expected
        );
    }
}

#[tokio::test]
async fn one_users_explicit_false_does_not_turn_another_user_off() {
    let other = RoxUserIdStr::try_from("macro|other@example.com".to_owned()).unwrap();
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user(),
        Ok(answered(KEY.read_key(), FlagValue::Boolean(false))),
    );
    flags.set(other.clone(), Ok(FlagSnapshot::default()));

    assert!(!product_enabled_for(Some(&flags), &user(), KEY).await);
    assert!(product_enabled_for(Some(&flags), &other, KEY).await);
||||||| 969dd62ca1
=======

/// Declared flags without a `dev` value, so every environment reads the
/// source for them.
const ON: Flag = flags::ENABLE_GANTT;
const UNLISTED: Flag = flags::COMPOSIO;
const LAYOUT: Flag = flags::ENABLE_EMAIL_RENDER_CACHE;

#[test]
fn a_snapshot_reads_an_unlisted_key_as_missing() {
    let snapshot = FlagSnapshot::new([(ON.key().to_owned(), FlagValue::Boolean(true))]);

    assert!(snapshot.is_enabled(ON));
    assert_eq!(snapshot.get(UNLISTED), None);
    assert!(!snapshot.is_enabled(UNLISTED));
}

#[test]
fn a_variant_is_enabled_and_readable() {
    let snapshot =
        FlagSnapshot::new([(LAYOUT.key().to_owned(), FlagValue::Variant("test".into()))]);

    assert!(snapshot.is_enabled(LAYOUT));
    assert_eq!(snapshot.variant(LAYOUT), Some("test"));
    assert_eq!(snapshot.variant(UNLISTED), None);
}

/// A source's answer: `enable-activity-feed` (declared `dev: true`) off,
/// `composio` (no `dev` value) on.
fn answer() -> FlagSnapshot {
    FlagSnapshot::new([
        (
            flags::ENABLE_ACTIVITY_FEED.key().to_owned(),
            FlagValue::Boolean(false),
        ),
        (flags::COMPOSIO.key().to_owned(), FlagValue::Boolean(true)),
    ])
}

#[test]
fn the_generated_consts_carry_the_files_key_and_dev_value() {
    assert_eq!(flags::ENABLE_ACTIVITY_FEED.key(), "enable-activity-feed");
    assert_eq!(flags::ENABLE_ACTIVITY_FEED.dev(), Some(true));
    assert_eq!(flags::COMPOSIO.dev(), None);
    assert_eq!(
        flags::ENABLE_ACTIVITY_FEED.to_string(),
        "enable-activity-feed"
    );
}

#[test]
fn hosted_dev_reads_dev_values_over_the_source_and_the_source_for_the_rest() {
    let snapshot = answer().in_hosted_dev();

    assert!(snapshot.is_enabled(flags::ENABLE_ACTIVITY_FEED));
    assert!(snapshot.is_enabled(flags::COMPOSIO));
    assert!(
        FlagSnapshot::default()
            .in_hosted_dev()
            .is_enabled(flags::ENABLE_AGENT_UPDATES)
    );
    assert!(
        !FlagSnapshot::default()
            .in_hosted_dev()
            .is_enabled(flags::COMPOSIO)
    );
}

#[test]
fn elsewhere_a_snapshot_reads_the_source_without_dev_values() {
    let snapshot = answer();

    assert!(!snapshot.is_enabled(flags::ENABLE_ACTIVITY_FEED));
    assert!(snapshot.is_enabled(flags::COMPOSIO));
    assert!(!FlagSnapshot::default().is_enabled(flags::ENABLE_AGENT_UPDATES));
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
}
