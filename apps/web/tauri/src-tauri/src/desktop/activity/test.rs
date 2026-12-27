use super::{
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
    assert_eq!(wait.wake_ms, None);
    assert_eq!(clock.tick(user(), false, 100).signal, Signal::Idle);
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
    assert_eq!(clock.tick(r, false, 1550).frame_ms, 1050);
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
fn wire_message_is_bounded_and_sign_out_discards_all_activity() {
    let json = r#"{"connected":true,"running":7,"waiting":2,"failed":1,"downloads":0,"uploads":3,"transfer":"idle","reducedMotion":false,"locale":"ru"}"#;
    let report = Report::parse(json).unwrap();
    assert_eq!(report.locale, Locale::Ru);
    assert_eq!(report.signal().label(report.locale), "Ждут ответа");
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
