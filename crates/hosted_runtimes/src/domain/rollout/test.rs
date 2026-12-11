use super::*;
use feature_flags::{FlagSnapshot, FlagValue, outbound::fake::FakeFeatureFlags};

fn user(id: &str) -> MacroUserIdStr<'static> {
    MacroUserIdStr::try_from(id.to_owned()).unwrap()
}

fn answered(enabled: bool) -> Result<FlagSnapshot, String> {
    Ok(FlagSnapshot::new([(
        ENABLE_MACRO_COMPUTERS.into(),
        FlagValue::Boolean(enabled),
    )]))
}

#[tokio::test]
async fn computer_rollout_is_on_without_a_provider() {
    assert!(
        ComputerRollout::default()
            .enabled(&user("macro|admin@example.com"))
            .await
    );
}

#[tokio::test]
async fn computer_rollout_is_on_unless_the_provider_answers_false_for_the_caller() {
    let admin = user("macro|admin@example.com");
    for (result, expected) in [
        // The provider does not know the key.
        (Ok(FlagSnapshot::default()), true),
        // The load failed.
        (Err("flag service unavailable".to_owned()), true),
        (answered(false), false),
        (answered(true), true),
        // The legacy key's cohort `false` no longer applies.
        (
            Ok(FlagSnapshot::new([(
                ENABLE_MACRO_COMPUTERS.legacy_key().to_owned(),
                FlagValue::Boolean(false),
            )])),
            true,
        ),
    ] {
        let mut flags = FakeFeatureFlags::default();
        flags.set(admin.clone(), result);
        let rollout = ComputerRollout::new(flags);
        assert_eq!(rollout.enabled(&admin).await, expected);
    }
}

#[tokio::test]
async fn an_explicit_false_disables_only_the_user_it_was_answered_for() {
    let admin = user("macro|admin@example.com");
    let other = user("macro|other@example.com");
    let mut flags = FakeFeatureFlags::default();
    flags.set(admin.clone(), answered(false));
    flags.set(other.clone(), answered(true));
    let rollout = ComputerRollout::new(flags);

    assert!(!rollout.enabled(&admin).await);
    assert!(rollout.enabled(&other).await);
}
