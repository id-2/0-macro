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

#[tokio::test]
async fn email_labels_follow_posthog_and_default_on_only_where_asked() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user("on@macro.com"),
        Ok(FlagSnapshot::new([(
            EMAIL_LABELED_FLAG.to_owned(),
            FlagValue::Boolean(true),
        )])),
    );
    flags.set(
        user("off@macro.com"),
        Ok(FlagSnapshot::new([(
            EMAIL_LABELED_FLAG.to_owned(),
            FlagValue::Boolean(false),
        )])),
    );
    flags.set(user("unset@macro.com"), Ok(FlagSnapshot::default()));
    let development = FlaggedEventRoutines::new(flags).with_email_labels_without_flag(true);

    assert!(
        development
            .email_labels_enabled_for(&user("on@macro.com"))
            .await
            .unwrap()
    );
    assert!(
        !development
            .email_labels_enabled_for(&user("off@macro.com"))
            .await
            .unwrap()
    );
    assert!(
        development
            .email_labels_enabled_for(&user("unset@macro.com"))
            .await
            .unwrap()
    );

    let mut flags = FakeFeatureFlags::default();
    flags.set(user("unset@macro.com"), Ok(FlagSnapshot::default()));
    let production = FlaggedEventRoutines::new(flags);
    assert!(
        !production
            .email_labels_enabled_for(&user("unset@macro.com"))
            .await
            .unwrap()
    );

    assert!(
        !EventRoutinesOff
            .email_labels_enabled_for(&user("on@macro.com"))
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn sub_routines_follow_their_flag_and_are_on_locally_without_one() {
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user("off@macro.com"),
        Ok(FlagSnapshot::new([(
            SUB_ROUTINES_FLAG.to_owned(),
            FlagValue::Boolean(false),
        )])),
    );
    flags.set(user("unset@macro.com"), Ok(FlagSnapshot::default()));
    flags.set(user("down@macro.com"), Err("unavailable".to_owned()));
    let local = FlaggedEventRoutines::new(flags).with_sub_routines_without_flag(true);
    assert!(
        !local
            .sub_routines_enabled_for(&user("off@macro.com"))
            .await
            .unwrap()
    );
    assert!(
        local
            .sub_routines_enabled_for(&user("unset@macro.com"))
            .await
            .unwrap()
    );
    assert!(
        local
            .sub_routines_enabled_for(&user("down@macro.com"))
            .await
            .unwrap()
    );
    let mut flags = FakeFeatureFlags::default();
    flags.set(user("unset@macro.com"), Ok(FlagSnapshot::default()));
    flags.set(user("down@macro.com"), Err("unavailable".to_owned()));
    let shared = FlaggedEventRoutines::new(flags);
    assert!(
        !shared
            .sub_routines_enabled_for(&user("unset@macro.com"))
            .await
            .unwrap()
    );
    assert!(
        shared
            .sub_routines_enabled_for(&user("down@macro.com"))
            .await
            .is_err()
    );
    assert!(
        !EventRoutinesOff
            .sub_routines_enabled_for(&user("unset@macro.com"))
            .await
            .unwrap()
    );
}
