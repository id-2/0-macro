use super::{
    Inputs,
    art::INTRO_MS,
    model::{Locale, Playback, Report, Signal, Transfer},
};

fn user() -> Report {
    Report {
        connected: true,
        ..Report::default()
    }
}

#[test]
fn ten_agents_and_both_transfer_directions_have_one_deterministic_priority() {
    let mut r = Report {
        running: 7,
        waiting: 2,
        failed: 1,
        downloads: 3,
        uploads: 4,
        ..user()
    };
    assert_eq!(r.signal(), Signal::Waiting);
    r.waiting = 0;
    assert_eq!(r.signal(), Signal::Error);
    r.failed = 0;
    assert_eq!(r.signal(), Signal::Download);
    r.downloads = 0;
    assert_eq!(r.signal(), Signal::Upload);
    r.uploads = 0;
    r.transfer = Transfer::Error;
    assert_eq!(r.signal(), Signal::Error);
    r.transfer = Transfer::Success;
    assert_eq!(r.signal(), Signal::Success);
    r.transfer = Transfer::Idle;
    assert_eq!(r.signal(), Signal::Running);
    r.running = 0;
    assert_eq!(r.signal(), Signal::Idle);
}

#[test]
fn launch_is_one_shot_and_interruptible() {
    let mut clock = Playback::launch();
    assert_eq!(clock.tick(user(), false, 0).signal, Signal::Intro);
    assert_eq!(clock.tick(user(), false, INTRO_MS - 1).wake_ms, Some(1));
    let rest = clock.tick(user(), false, INTRO_MS);
    assert_eq!(rest.signal, Signal::Idle);
    assert_eq!(rest.wake_ms, None);
    let mut clock = Playback::launch();
    let wait = clock.tick(
        Report {
            waiting: 1,
            ..user()
        },
        false,
        10,
    );
    assert_eq!(wait.signal, Signal::Waiting);
    assert!(wait.wake_ms.is_some());
    assert_eq!(clock.tick(user(), false, 100).signal, Signal::Idle);
}

#[test]
fn short_signals_arrive_once_then_stop_even_when_counts_change() {
    for (mut report, signal, end) in [
        (
            Report {
                waiting: 1,
                ..user()
            },
            Signal::Waiting,
            560,
        ),
        (
            Report {
                failed: 1,
                ..user()
            },
            Signal::Error,
            360,
        ),
        (
            Report {
                transfer: Transfer::Success,
                ..user()
            },
            Signal::Success,
            450,
        ),
    ] {
        let mut clock = Playback::launch();
        let first = clock.tick(report, false, 100);
        assert_eq!(first.signal, signal);
        assert_eq!(first.frame_ms, 0);
        assert!(first.wake_ms.is_some());
        report.running = 9;
        assert_eq!(clock.tick(report, false, 99 + end).wake_ms, Some(1));
        let rest = clock.tick(report, false, 100 + end);
        assert_eq!(
            (rest.signal, rest.frame_ms, rest.wake_ms),
            (signal, 0, None)
        );
        assert_eq!(clock.tick(report, true, 150 + end), rest);
        assert_eq!(clock.tick(report, false, 200 + end), rest);
        assert_eq!(clock.tick(report, false, u64::MAX), rest);
        assert_eq!(Playback::launch().tick(report, true, 0), rest);
        report.reduced_motion = true;
        assert_eq!(Playback::launch().tick(report, false, 0), rest);
    }
}

#[test]
fn long_jobs_settle_without_polling_even_when_counts_keep_changing() {
    let mut clock = Playback::launch();
    let mut r = Report {
        running: 1,
        ..user()
    };
    let first = clock.tick(r, false, 500);
    assert!(first.wake_ms.is_some());
    r.running = 100;
    assert_eq!(clock.tick(r, false, 1550).frame_ms, 1181);
    let rest = clock.tick(r, false, 500 + 7460);
    assert_eq!(rest.signal, Signal::Running);
    assert_eq!(rest.wake_ms, None);
    assert_eq!(rest.frame_ms, 0);
    r.downloads = 1;
    assert!(clock.tick(r, false, 9000).wake_ms.is_some());
    assert_eq!(clock.tick(r, false, 12300).wake_ms, None);
    assert_eq!(clock.tick(r, false, u64::MAX).frame_ms, 0);
}

#[test]
fn system_preference_and_manual_pause_stop_motion_but_preserve_meaning() {
    let mut clock = Playback::launch();
    let mut r = Report {
        reduced_motion: true,
        ..user()
    };
    assert_eq!(clock.tick(r, false, 0).signal, Signal::Idle);
    r.uploads = 2;
    let paused = clock.tick(r, false, 30);
    assert_eq!(
        (paused.signal, paused.frame_ms, paused.wake_ms),
        (Signal::Upload, 0, None)
    );
    r.reduced_motion = false;
    assert_eq!(clock.tick(r, true, 40), paused);
    assert!(clock.tick(r, false, 80).wake_ms.is_some());
    assert_eq!(clock.tick(r, true, 140), paused);
}

#[test]
fn a_late_report_cannot_undo_sign_out_or_replace_newer_totals() {
    let mut current = Report::default();
    let working = Report {
        sequence: 1,
        running: 2,
        ..user()
    };
    assert!(current.accept(working));
    assert!(!current.accept(Report {
        sequence: 3,
        ..working
    }));
    assert!(!current.accept(Report {
        sequence: 2,
        ..user()
    }));
    assert_eq!(current.running, 2);
    let reset = Report::parse(r#"{"sequence":4,"connected":false,"running":2,"waiting":0,"failed":0,"downloads":0,"uploads":0,"transfer":"idle","reducedMotion":false,"locale":"en"}"#).unwrap();
    assert!(current.accept(reset));
    assert!(!current.accept(working));
    assert!(!current.accept(user()));
    assert!(!current.connected);
    assert_eq!(current.running, 0);
}

#[test]
fn a_delayed_report_from_a_replaced_document_cannot_jump_the_watermark() {
    let mut current = user().next_document();
    let fresh = Report {
        generation: 1,
        sequence: 1,
        ..user()
    };
    assert!(current.accept(fresh));
    assert!(!current.accept(Report {
        sequence: 99,
        waiting: 7,
        ..user()
    }));
    assert!(current.accept(Report {
        sequence: 2,
        running: 2,
        ..fresh
    }));
    assert_eq!(current.signal(), Signal::Running);
}

#[test]
fn losing_the_document_clears_all_counters_and_preserves_preferences() {
    let active = Report {
        running: 7,
        waiting: 2,
        failed: 1,
        uploads: 3,
        downloads: 4,
        transfer: Transfer::Error,
        locale: Locale::Ru,
        reduced_motion: true,
        ..user()
    };
    let cleared = active.disconnected();
    assert_eq!(
        cleared,
        Report {
            locale: Locale::Ru,
            reduced_motion: true,
            ..Report::default()
        }
    );
    assert_eq!(cleared.disconnected(), cleared);
    assert_eq!(cleared.signal(), Signal::Idle);
}

#[test]
fn wire_message_is_bounded_and_sign_out_discards_all_activity() {
    let json = r#"{"connected":true,"running":7,"waiting":2,"failed":1,"downloads":0,"uploads":3,"transfer":"idle","reducedMotion":false,"locale":"ru"}"#;
    let report = Report::parse(json).unwrap();
    assert_eq!(report.locale, Locale::Ru);
    assert_eq!(report.signal().label(report.locale), "Нужно решение");
    assert_eq!(report.signal().track(), "waiting");
    assert_eq!(
        Report::parse(&json.replace("true", "false")),
        Some(Report {
            locale: Locale::Ru,
            ..Report::default()
        })
    );
    for invalid in [
        json.replace(":7", ":-1"),
        json.replace("idle", "shutdown"),
        json.replace("{", r#"{"file":"private","#),
        json.repeat(5),
    ] {
        assert!(Report::parse(&invalid).is_none());
    }
}

#[test]
fn progress_is_validated_and_never_masks_an_alert_or_crosses_sign_out() {
    let json = r#"{"connected":true,"running":3,"waiting":0,"failed":0,"downloads":0,"uploads":0,"transfer":"idle","reducedMotion":true,"locale":"ru","progress":[0,37,100],"uploadProgress":[49]}"#;
    let Some(mut report) = Report::parse(json) else {
        panic!("valid snapshot rejected")
    };
    assert_eq!(report.visible_progress(), &[0, 37, 100]);
    report.running = 2;
    assert!(report.visible_progress().is_empty());
    report.uploads = 1;
    assert_eq!(report.visible_progress(), &[49]);
    report.downloads = 1;
    assert!(report.visible_progress().is_empty());
    report.downloads = 0;
    report.waiting = 1;
    assert!(report.visible_progress().is_empty());
    assert_eq!(report.disconnected().progress, Default::default());
    assert_eq!(report.next_document().upload_progress, Default::default());
    for invalid in ["[1,2,3,4]", "[101]", "[-1]", "[1.2]", "[null]"] {
        assert!(Report::parse(&json.replace("[0,37,100]", invalid)).is_none());
    }
}

#[test]
fn workload_changes_tempo_without_resetting_the_current_pose_or_reviving_a_loop() {
    let mut clock = Playback::launch();
    let mut report = Report {
        running: 1,
        ..user()
    };
    clock.tick(report, false, 0);
    let before = clock.tick(report, false, 500);
    report.running = 3;
    assert_eq!(clock.tick(report, false, 500).frame_ms, before.frame_ms);
    report.running = 100;
    assert_eq!(clock.tick(report, false, 1300).frame_ms, 1562);
    assert_eq!(clock.tick(report, false, 2100).frame_ms, 2662);
    assert_eq!(clock.tick(report, false, 5589).wake_ms, Some(1));
    assert_eq!(clock.tick(report, false, 5590).wake_ms, None);
    report.running = 1;
    assert_eq!(clock.tick(report, false, 5591).wake_ms, None);
    report.uploads = 8;
    assert_eq!(clock.tick(report, false, 7000).wake_ms, Some(51));
    assert_eq!(clock.tick(report, false, 9400).wake_ms, None);
}

#[test]
fn glass_is_default_and_does_not_revive_a_disconnected_queue() {
    use super::model::Material;
    let json = r#"{"connected":true,"running":2,"waiting":0,"failed":0,"downloads":0,"uploads":0,"transfer":"idle","reducedMotion":false,"locale":"en"}"#;
    let mut current = Report::parse(json).expect("valid existing client");
    assert_eq!(current.material, Material::Clear);
    let legacy = json.replace("{", r#"{"material":"titanium","#);
    assert_eq!(Report::parse(&legacy), Some(current));
    let selected = json.replace(
        "{",
        r#"{"material":"prism","reflections":false,"sequence":1,"#,
    );
    assert!(current.accept(Report::parse(&selected).expect("valid material")));
    assert_eq!(current.material, Material::Prism);
    assert_eq!(current.reflections, Some(false));
    assert_eq!(current.next_document().material, Material::Prism);
    assert_eq!(current.next_document().signal(), Signal::Idle);
    assert!(Report::parse(&selected.replace("prism", "sunset")).is_none());
    assert!(Report::parse(&selected.replace("false", "1")).is_none());
}

#[test]
fn queued_frames_cannot_repaint_a_disconnected_or_replaced_document() {
    let queued = Inputs {
        report: Report {
            sequence: 4,
            running: 2,
            ..user()
        },
        pending: Some("agents"),
        ..Inputs::default()
    };
    assert!(queued.can_present(queued));
    let mut current = queued;
    current.report.sequence += 1;
    assert!(current.can_present(queued));
    current.report.running += 1;
    assert!(!current.can_present(queued));
    current.disconnect(current.report.next_document());
    assert!(!current.can_present(queued));
    assert!(!current.delivered(queued));
    assert_eq!(current.pending, Some("agents"));

    current.shutdown = true;
    assert!(!current.can_present(current));
    assert!(!current.delivered(queued));
}

#[test]
fn a_fresh_sign_out_clears_navigation_even_when_counts_are_already_zero() {
    let reset = Report {
        sequence: 5,
        ..Report::default()
    };
    let mut current = Inputs {
        report: reset,
        pending: Some("transfers"),
        paused: true,
        ..Inputs::default()
    };
    assert!(!current.accept(Report {
        sequence: 4,
        ..reset
    }));
    assert_eq!(current.pending, Some("transfers"));
    assert!(current.accept(Report {
        sequence: 6,
        ..reset
    }));
    assert_eq!(current.pending, None);
    assert!(current.paused);
}

#[test]
fn successful_delivery_only_consumes_the_requested_route() {
    let queued = Inputs {
        report: user(),
        pending: Some("agents"),
        ..Inputs::default()
    };
    let mut current = queued;
    current.pending = Some("transfers");
    assert!(!current.delivered(queued));
    assert_eq!(current.pending, Some("transfers"));
    let newer = current;
    current.report.running = 3;
    assert!(current.delivered(newer));
    assert!(!current.delivered(newer));
    assert_eq!(current.report.running, 3);
    assert_eq!(current.pending, None);
}
