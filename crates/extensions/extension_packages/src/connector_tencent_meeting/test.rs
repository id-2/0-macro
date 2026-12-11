use crate::connector_tencent_meeting::{
    TencentMeetingAccountState, TencentMeetingAction, TencentMeetingConnectorService,
    TencentMeetingResult, TencentMeetingSettings, parse_tmeet_login_url,
};
use crate::provider_cli::{CliExecutor, CliToolKind, SimulatedCliExecutor};
use std::sync::Arc;

#[test]
fn acceptance_success_shows_days_meetings_in_user_timezone_europe_moscow() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Tmeet, "/usr/local/bin/tmeet");
    sim.push_ok(
        CliToolKind::Tmeet,
        vec!["auth".into(), "status".into()],
        "Logged in\nUserName: Olga\n",
    );
    sim.push_ok(
        CliToolKind::Tmeet,
        vec![
            "meeting".into(),
            "list".into(),
            "--from".into(),
            "2027-01-14T21:00:00Z".into(),
            "--to".into(),
            "2027-01-15T21:00:00Z".into(),
            "--json".into(),
        ],
        r#"[{"id":"M1","subject":"Midnight Sync","start_utc":"2027-01-14T21:30:00Z"},{"id":"M2","subject":"Next Day Sync","start_utc":"2027-01-15T21:30:00Z"}]"#,
    );

    let mut svc = TencentMeetingConnectorService::new(
        sim.clone(),
        TencentMeetingSettings {
            time_zone: "Europe/Moscow".into(),
            ..TencentMeetingSettings::default()
        },
    );

    let res = svc
        .run_action(
            "op-list",
            Some("sess-1".into()),
            TencentMeetingAction::MeetingList {
                date: "2027-01-15".into(),
                time_zone: None,
            },
        )
        .expect("meeting list succeeds");

    match res {
        TencentMeetingResult::List(list) => {
            assert_eq!(list.window_start_utc, "2027-01-14T21:00:00Z");
            assert_eq!(list.window_end_utc, "2027-01-15T21:00:00Z");
            assert_eq!(list.meetings.len(), 1);
            assert_eq!(list.meetings[0].id, "M1");
            assert_eq!(list.meetings[0].local_date, "2027-01-15");
            assert_eq!(list.meetings[0].local_time, "00:30");
            assert_eq!(list.meetings[0].time_zone, "Europe/Moscow");
        }
        _ => panic!("expected list result"),
    }
}

#[test]
fn negative_modifying_meeting_without_permission_is_refused_with_zero_launches() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Tmeet, "/usr/local/bin/tmeet");

    let mut svc = TencentMeetingConnectorService::new(
        sim.clone(),
        TencentMeetingSettings {
            allow_changes: false,
            time_zone: "Europe/Moscow".into(),
            ..TencentMeetingSettings::default()
        },
    );

    let err = svc
        .run_action(
            "op-upd",
            None,
            TencentMeetingAction::MeetingUpdate {
                id: "M1".into(),
                start: "2027-01-15T10:00:00Z".into(),
                subject: Some("Moved".into()),
            },
        )
        .unwrap_err();

    assert_eq!(err.message_key, "error_change_not_allowed");
    assert_eq!(sim.launch_count(), 0);
    assert!(
        svc.audit_log()
            .iter()
            .any(|a| a.action == "meeting.update" && a.outcome == "policy_denied")
    );

    assert_eq!(
        parse_tmeet_login_url("authorize url: https://meeting.tencent.com/auth/123"),
        Some("https://meeting.tencent.com/auth/123".to_owned())
    );
    assert_eq!(
        parse_tmeet_login_url("authorize url: https://evil.example/auth"),
        None
    );
}

#[test]
fn cleanup_sign_out_disable_and_delete_data() {
    let sim = Arc::new(SimulatedCliExecutor::new());
    sim.install_binary(CliToolKind::Tmeet, "/usr/local/bin/tmeet");
    sim.push_ok(CliToolKind::Tmeet, vec!["auth".into(), "logout".into()], "");
    sim.push_ok(
        CliToolKind::Tmeet,
        vec!["auth".into(), "status".into()],
        "Not logged in.\n",
    );

    let mut svc =
        TencentMeetingConnectorService::new(sim.clone(), TencentMeetingSettings::default());
    let state = svc.sign_out("op-out", None).expect("sign out succeeds");
    assert_eq!(state, TencentMeetingAccountState::SignedOut);
    assert_eq!(sim.launches()[0].argv, vec!["auth", "logout"]);

    sim.start_inflight(Some("sess-1".into()), "meeting.list");
    assert_eq!(svc.disable(), 1);
    assert_eq!(sim.active_count(), 0);

    svc.delete_data();
    assert_eq!(*svc.account(), TencentMeetingAccountState::Unchecked);
    assert!(svc.audit_log().is_empty());
}
