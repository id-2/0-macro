use super::*;
use {
    feature_flags_core::FlagSnapshot, feature_flags_core::FlagValue,
    feature_flags_core::fake::FakeFeatureFlags,
};

fn user(email: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(format!("macro|{email}")).unwrap()
}

#[tokio::test]
async fn event_routines_are_on_unless_the_owners_flag_answers_false() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user("on@rox.one"),
        Ok(FlagSnapshot::new([(
            EVENT_ROUTINES_FLAG.into(),
            FlagValue::Boolean(true),
        )])),
    );
    flags.set(
        user("off@rox.one"),
        Ok(FlagSnapshot::new([(
            EVENT_ROUTINES_FLAG.into(),
            FlagValue::Boolean(false),
        )])),
    );
    flags.set(user("unset@rox.one"), Ok(FlagSnapshot::default()));
    flags.set(user("down@rox.one"), Err("unavailable".to_owned()));
    let rollout = FlaggedEventRoutines::new(flags);

    assert!(rollout.enabled_for(&user("on@rox.one")).await.unwrap());
    assert!(!rollout.enabled_for(&user("off@rox.one")).await.unwrap());
    assert!(rollout.enabled_for(&user("unset@rox.one")).await.unwrap());
    assert!(rollout.enabled_for(&user("down@rox.one")).await.unwrap());
}

#[tokio::test]
async fn without_a_flag_source_event_routines_stay_on() {
    let on = user("on@rox.one");
    assert!(EventRoutinesOn.enabled_for(&on).await.unwrap());
    assert!(!EventRoutinesOff.enabled_for(&on).await.unwrap());
    let none: Option<FlaggedEventRoutines<FakeFeatureFlags>> = None;
    assert!(none.enabled_for(&on).await.unwrap());
}
