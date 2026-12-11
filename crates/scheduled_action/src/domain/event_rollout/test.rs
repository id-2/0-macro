use super::*;
use feature_flags::{FlagSnapshot, FlagValue, outbound::fake::FakeFeatureFlags};

fn user(email: &str) -> MacroUserIdStr<'static> {
    MacroUserIdStr::try_from(format!("macro|{email}")).unwrap()
}

fn answered(enabled: bool) -> Result<FlagSnapshot, String> {
    Ok(FlagSnapshot::new([(
        EVENT_ROUTINES_FLAG.into(),
        FlagValue::Boolean(enabled),
    )]))
}

#[tokio::test]
async fn event_routines_are_on_unless_the_owners_flag_answers_false() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(user("on@example.com"), answered(true));
    flags.set(user("off@example.com"), answered(false));
    // The provider does not know the key.
    flags.set(user("missing@example.com"), Ok(FlagSnapshot::default()));
    // The load fails.
    flags.set(user("down@example.com"), Err("unavailable".to_owned()));
    let rollout = FlaggedEventRoutines::new(flags);

    assert!(rollout.enabled_for(&user("on@example.com")).await.unwrap());
    assert!(!rollout.enabled_for(&user("off@example.com")).await.unwrap());
    assert!(
        rollout
            .enabled_for(&user("missing@example.com"))
            .await
            .unwrap()
    );
    assert!(
        rollout
            .enabled_for(&user("down@example.com"))
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn without_a_flag_source_event_routines_are_on() {
    let owner = user("on@example.com");
    assert!(EventRoutinesOn.enabled_for(&owner).await.unwrap());
    let none: Option<FlaggedEventRoutines<FakeFeatureFlags>> = None;
    assert!(none.enabled_for(&owner).await.unwrap());
}
