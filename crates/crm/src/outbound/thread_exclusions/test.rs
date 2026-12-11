use super::*;
use feature_flags::{FlagSnapshot, FlagValue, outbound::fake::FakeFeatureFlags};
use macro_user_id::cowlike::CowLike;

#[tokio::test]
async fn thread_exclusions_are_on_unless_the_provider_answers_false() {
    let user = MacroUserIdStr::parse_from_str("macro|user@example.com")
        .unwrap()
        .into_owned();
    for (result, expected) in [
        // The provider does not know the key.
        (Ok(FlagSnapshot::default()), true),
        // The load failed.
        (Err("flag evaluation unavailable".into()), true),
        (
            Ok(FlagSnapshot::new([(
                ENABLE_CRM_THREAD_EXCLUSIONS.into(),
                FlagValue::Boolean(false),
            )])),
            false,
        ),
        (
            Ok(FlagSnapshot::new([(
                ENABLE_CRM_THREAD_EXCLUSIONS.into(),
                FlagValue::Boolean(true),
            )])),
            true,
        ),
    ] {
        let mut flags = FakeFeatureFlags::default();
        flags.set(user.clone(), result);
        assert_eq!(
            FlaggedThreadExclusions(flags)
                .enabled_for(user.clone())
                .await,
            expected
        );
    }
}
