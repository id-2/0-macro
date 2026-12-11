use super::*;
use crate::outbound::fake::FakeFeatureFlags;

const KEY: ProductKey = crate::product_key!("enable-example");
const SWITCH: &str = "enable-example-switch";

fn user() -> MacroUserIdStr<'static> {
    MacroUserIdStr::try_from("macro|person@example.com".to_owned()).unwrap()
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
    let other = MacroUserIdStr::try_from("macro|other@example.com".to_owned()).unwrap();
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user(),
        Ok(answered(KEY.read_key(), FlagValue::Boolean(false))),
    );
    flags.set(other.clone(), Ok(FlagSnapshot::default()));

    assert!(!product_enabled_for(Some(&flags), &user(), KEY).await);
    assert!(product_enabled_for(Some(&flags), &other, KEY).await);
}
