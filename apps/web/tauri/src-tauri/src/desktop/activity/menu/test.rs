use super::{AGENTS, FAILED, FILES, Report, Signal, WAITING, destination, show_progress};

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
