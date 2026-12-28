use super::*;

fn healthy() -> BTreeMap<String, Probe> {
    ServiceId::all()
        .flat_map(|service| service.service().containers)
        .map(|name| ((*name).to_owned(), Probe::Healthy))
        .collect()
}

fn with(changes: &[(&str, Probe)]) -> Probes {
    let mut probes = healthy();
    for (name, probe) in changes {
        assert!(probes.contains_key(*name), "{name} is not a container");
        probes.insert((*name).to_owned(), *probe);
    }
    Some(probes)
}

fn report(choice: &Choice, probes: &Probes) -> Report {
    Report::new(choice, None, &DataFormats::default(), probes, 0)
}

fn service(report: &Report, name: ServiceId) -> Found {
    let service = report.service(name).unwrap();
    (service.state, service.reason.clone())
}

fn module(report: &Report, name: Module) -> Found {
    let module = report
        .modules
        .iter()
        .find(|module| module.name == name)
        .unwrap();
    (module.state, module.reason.clone())
}

#[test]
fn all_healthy_is_available_without_a_reason() {
    let choice = Module::all().fold(Choice::default(), Choice::with);
    let report = report(&choice, &with(&[]));
    assert!(
        report
            .modules
            .iter()
            .all(|m| m.state == State::Available && m.reason.is_none())
    );
    assert!(
        report
            .services
            .iter()
            .all(|s| s.state == State::Available && s.reason.is_none())
    );
}

#[test]
fn a_crash_names_the_service_to_repair_and_not_the_last_in_the_chain() {
    let choice = Choice::default().with(Module::Agent);
    let report = report(&choice, &with(&[("postgres", Probe::Exited(1))]));
    let database = Some(Reason::Needs {
        service: ServiceId::Database,
    });
    assert_eq!(
        service(&report, ServiceId::Database),
        (State::Unavailable, Some(Reason::Ended { code: 1 }))
    );
    assert_eq!(
        service(&report, ServiceId::Agent),
        (State::Unavailable, database.clone())
    );
    assert_eq!(
        module(&report, Module::Notes),
        (State::Unavailable, database)
    );
}

#[test]
fn a_service_that_is_only_used_limits_its_module() {
    let report = report(
        &Choice::default(),
        &with(&[("unfurl_service", Probe::Unhealthy)]),
    );
    let (state, reason) = module(&report, Module::Notes);
    assert_eq!(state, State::Limited);
    let Some(Reason::Without { losses }) = reason else {
        panic!("no loss is named");
    };
    assert_eq!(
        losses.iter().map(|loss| loss.service).collect::<Vec<_>>(),
        [ServiceId::Links]
    );
}

#[test]
fn a_module_says_that_nobody_can_sign_in() {
    let report = report(&Choice::default(), &with(&[("redis", Probe::Exited(1))]));
    let (state, reason) = module(&report, Module::Notes);
    assert_eq!(state, State::Limited);
    let Some(Reason::Without { losses }) = reason else {
        panic!("no loss is named");
    };
    assert!(losses.iter().any(|loss| loss.lost.contains("signing in")));
}

#[test]
fn a_service_nobody_chose_is_not_reported_as_a_loss() {
    let report = report(
        &Choice::default(),
        &with(&[("ai_editing_worker", Probe::Missing)]),
    );
    assert_eq!(
        service(&report, ServiceId::AgentEditing),
        (State::NotChosen, None)
    );
    assert_eq!(
        service(&report, ServiceId::Documents),
        (State::Available, None)
    );
}

#[test]
fn stopped_by_hand_differs_from_a_crash() {
    let choice = Choice::default()
        .with(Module::Agent)
        .holding(ServiceId::Agent);
    let stopped = report(
        &choice,
        &with(&[("agent_harness_service", Probe::Exited(143))]),
    );
    assert_eq!(
        service(&stopped, ServiceId::Agent),
        (State::Stopped, Some(Reason::StoppedByHand))
    );
    assert_eq!(module(&stopped, Module::Notes), (State::Available, None));
    // Still "unavailable" for the module, never served from somewhere else.
    let agent = Some(Reason::Needs {
        service: ServiceId::Agent,
    });
    assert_eq!(module(&stopped, Module::Agent), (State::Unavailable, agent));
}

#[test]
fn a_killed_service_is_unavailable_unless_everything_was_stopped() {
    let killed = with(&[("agent_harness_service", Probe::Exited(137))]);
    let choice = Choice::default().with(Module::Agent);
    let ended = Some(Reason::Ended { code: 137 });
    let on = report(&choice, &killed);
    assert_eq!(service(&on, ServiceId::Agent), (State::Unavailable, ended));
    let off = report(&choice.switched(false), &killed);
    assert_eq!(service(&off, ServiceId::Agent), (State::Stopped, None));
    assert_eq!(module(&off, Module::Agent), (State::Stopped, None));
}

#[test]
fn a_service_that_waits_for_its_start_says_for_what() {
    let probes = with(&[
        ("document_storage_service", Probe::Restarting),
        ("kafka", Probe::Exited(137)),
    ]);
    let report = report(&Choice::default(), &probes);
    let events = Some(Reason::Needs {
        service: ServiceId::Events,
    });
    assert_eq!(
        service(&report, ServiceId::Documents),
        (State::Unavailable, events)
    );
}

#[test]
fn a_running_service_outlives_what_only_its_start_needs() {
    let report = report(&Choice::default(), &with(&[("kafka", Probe::Exited(137))]));
    assert_eq!(service(&report, ServiceId::Documents).0, State::Available);
}

#[test]
fn the_worst_container_decides() {
    let report = report(
        &Choice::default(),
        &with(&[("db", Probe::Exited(2)), ("fusionauth", Probe::Starting)]),
    );
    let ended = Some(Reason::Ended { code: 2 });
    assert_eq!(
        service(&report, ServiceId::Identity),
        (State::Unavailable, ended)
    );
}

#[test]
fn a_silent_runtime_means_unknown_and_never_available() {
    let report = report(&Choice::default(), &None);
    assert!(!report.runtime_answers);
    assert_eq!(module(&report, Module::Notes).0, State::Unknown);
    assert_eq!(module(&report, Module::Mail).0, State::NotChosen);
    assert_eq!(service(&report, ServiceId::Database).0, State::Unknown);
}

#[test]
fn a_running_container_without_a_check_says_so() {
    let report = report(&Choice::default(), &with(&[("redis", Probe::Running)]));
    assert_eq!(
        service(&report, ServiceId::Cache),
        (State::Available, Some(Reason::NotChecked))
    );
}

/// The app and other programs read this shape.
#[test]
fn the_json_keeps_its_shape() {
    let report = report(
        &Choice::default(),
        &with(&[("sync_service", Probe::Exited(1))]),
    );
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["schema"], 1);
    let text = json["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "live-text");
    let expected = serde_json::json!({
        "name": "live-text", "state": "unavailable", "reason": { "kind": "ended", "code": 1 },
        "version": null, "dataFormat": null, "worksOffline": { "level": "yes" },
        "host": "live-text.rox.local",
    });
    assert_eq!(text, Some(&expected));
}
