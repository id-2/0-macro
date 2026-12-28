use super::{AGENTS, FAILED, FILES, Pin, Report, Signal, WAITING, destination, show_progress};

#[test]
fn actions_only_open_current_queues_in_the_connected_window() {
    let mut report = Report {
        connected: true,
        running: 7,
        waiting: 2,
        failed: 1,
        uploads: 3,
        downloads: 4,
        ..Report::default()
    };
    assert_eq!(destination(WAITING, report), Some("waiting"));
    assert_eq!(destination(FAILED, report), Some("failed"));
    assert_eq!(destination(AGENTS, report), Some("agents"));
    assert_eq!(destination(FILES, report), Some("transfers"));
    assert_eq!(destination("unknown", report), None);
    report.waiting = 0;
    report.failed = 0;
    assert_eq!(destination(WAITING, report), None);
    assert_eq!(destination(FAILED, report), None);
    report.waiting = 2;
    report.failed = 1;
    report.connected = false;
    for id in [WAITING, FAILED, AGENTS, FILES] {
        assert_eq!(destination(id, report), None);
    }
}

#[test]
fn progress_is_bounded_and_stays_with_its_own_section() {
    let labels = |signal, values: &[u8]| {
        let mut agents = "Agents".to_owned();
        let mut files = "Transfers".to_owned();
        show_progress(signal, values, &mut agents, &mut files);
        (agents, files)
    };
    let plain = ("Agents".to_owned(), "Transfers".to_owned());
    assert_eq!(labels(Signal::Running, &[]), plain);
    assert_eq!(labels(Signal::Waiting, &[37]), plain);
    assert_eq!(labels(Signal::Download, &[37]), plain);
    assert_eq!(
        labels(Signal::Running, &[0, 53, 100, 99]),
        (
            "Agents  ·  0%  53%  100%".to_owned(),
            "Transfers".to_owned()
        )
    );
    assert_eq!(
        labels(Signal::Upload, &[17]),
        ("Agents".to_owned(), "Transfers  ·  17%".to_owned())
    );
}

#[test]
fn pinning_is_exclusive_and_never_survives_a_disconnected_report() {
    let active = Report {
        connected: true,
        waiting: 2,
        running: 105,
        uploads: 3,
        downloads: 4,
        ..Report::default()
    };
    let running = Pin::Running.toggle(None, active);
    assert_eq!(running, Some(Pin::Running));
    assert_eq!(
        running.and_then(|pin| pin.title(active)).as_deref(),
        Some("▶ 99+")
    );

    let decisions = Pin::Decisions.toggle(running, active);
    assert_eq!(
        decisions.and_then(|pin| pin.title(active)).as_deref(),
        Some("? 2")
    );
    assert_eq!(Pin::Decisions.toggle(decisions, active), None);
    assert_eq!(Pin::Transfers.title(active).as_deref(), Some("↑3 ↓4"));
    assert_eq!(Pin::Transfers.toggle(running, active.disconnected()), None);
    assert_eq!(Pin::Decisions.title(active.next_document()), None);
}

#[test]
fn menus_report_each_measured_queue_while_the_dock_gives_alerts_priority() {
    let report = Report {
        connected: true,
        waiting: 1,
        running: 3,
        uploads: 2,
        progress: vec![25, 75].try_into().expect("plan percentages"),
        upload_progress: vec![34].try_into().expect("upload percentage"),
        ..Report::default()
    };
    assert!(report.visible_progress().is_empty());
    assert_eq!(report.progress_for(Signal::Running), &[25, 75]);
    assert_eq!(report.progress_for(Signal::Upload), &[34]);
    assert!(report.progress_for(Signal::Download).is_empty());
    assert!(
        report
            .disconnected()
            .progress_for(Signal::Upload)
            .is_empty()
    );
    let stale = Report {
        running: 1,
        ..report
    };
    assert!(stale.progress_for(Signal::Running).is_empty());
    assert_eq!(stale.progress_for(Signal::Upload), &[34]);
}
