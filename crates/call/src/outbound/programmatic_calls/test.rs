use super::*;
use feature_flags::{FlagSnapshot, FlagValue, outbound::fake::FakeFeatureFlags};

#[tokio::test]
async fn programmatic_calls_stay_off_until_the_provider_answers_true() {
    let caller = MacroUserIdStr::try_from("macro|person@example.com".to_owned()).unwrap();
    for (result, expected) in [
        // The provider does not know the key.
        (Ok(FlagSnapshot::default()), false),
        // The load failed.
        (Err("flag evaluation unavailable".to_owned()), false),
        (
            Ok(FlagSnapshot::new([(
                ENABLE_PROGRAMMATIC_CALLS.to_owned(),
                FlagValue::Boolean(false),
            )])),
            false,
        ),
        (
            Ok(FlagSnapshot::new([(
                ENABLE_PROGRAMMATIC_CALLS.to_owned(),
                FlagValue::Boolean(true),
            )])),
            true,
        ),
    ] {
        let mut flags = FakeFeatureFlags::default();
        flags.set(caller.clone(), result);
        assert_eq!(
            FlaggedProgrammaticCalls(flags)
                .enabled_for(caller.clone())
                .await,
            expected
        );
    }
}
