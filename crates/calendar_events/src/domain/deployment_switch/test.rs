use super::*;

#[test]
fn each_switch_is_on_unless_set_to_false() {
    for switch in [TEAM_CALENDAR_SHARING, ADD_SHARED_EVENT] {
        // Unset: on.
        assert!(switch.resolve(None), "{} unset", switch.env());
        assert!(switch.resolve(Some("true")), "{} true", switch.env());
        assert!(!switch.resolve(Some("false")), "{} false", switch.env());
        // Garbage: off, never on.
        assert!(
            !switch.resolve(Some("yes-please")),
            "{} garbage",
            switch.env()
        );
        assert!(!switch.resolve(Some("")), "{} empty", switch.env());
    }
}

#[test]
fn the_switches_keep_their_deployed_names() {
    assert_eq!(TEAM_CALENDAR_SHARING.env(), "CALENDAR_TEAM_SHARING_ENABLED");
    assert_eq!(ADD_SHARED_EVENT.env(), "ENABLE_CALENDAR_ADD_SHARED_EVENT");
}
