use super::*;

fn everything() -> Choice {
    Module::all().fold(Choice::default(), Choice::with)
}

#[test]
fn notes_alone_leave_the_other_modules_off() {
    let plan = Plan::new(&Choice::default());
    for service in [
        ServiceId::LiveText,
        ServiceId::Documents,
        ServiceId::Database,
        ServiceId::Gateway,
    ] {
        assert!(plan.contains(service), "{service} is missing");
    }
    for service in [
        ServiceId::Agent,
        ServiceId::Mail,
        ServiceId::ObjectStore,
        ServiceId::SearchIndexer,
    ] {
        assert!(!plan.contains(service), "{service} is not wanted");
    }
}

#[test]
fn tasks_and_projects_add_no_servers() {
    let notes = Plan::new(&Choice::default());
    let choice = [Module::Tasks, Module::Projects, Module::Extensions]
        .into_iter()
        .fold(Choice::default(), Choice::with);
    assert_eq!(Plan::new(&choice), notes);
}

#[test]
fn unloading_keeps_what_another_module_needs() {
    let both = Choice::default().with(Module::Agent).with(Module::Files);
    let files_only = Plan::new(&both.without(Module::Agent).unwrap());
    let stopped = files_only.to_stop();
    assert!(stopped.contains(&ServiceId::Agent));
    assert!(!stopped.contains(&ServiceId::ObjectStore));
    assert!(!stopped.contains(&ServiceId::Documents));
}

#[test]
fn every_service_is_either_started_or_stopped() {
    let plan = Plan::new(
        &Choice::default()
            .with(Module::Search)
            .holding(ServiceId::Links),
    );
    let (start, stop) = (plan.to_start(), plan.to_stop());
    assert_eq!(start.len() + stop.len(), ServiceId::all().count());
    assert!(stop.contains(&ServiceId::Links));
    // Dependants stop before what they use.
    let position = |service| stop.iter().position(|other| *other == service);
    assert!(position(ServiceId::FileIntake) < position(ServiceId::ObjectStore));
}

#[test]
fn stopping_the_agent_touches_no_other_module() {
    let choice = everything();
    let impact = Plan::new(&choice).impact(&choice, ServiceId::Agent);
    assert_eq!(impact.modules, [Module::Agent]);
    assert_eq!(impact.services, []);
    assert_eq!(impact.limited, []);
    assert!(impact.losses.is_empty());
}

#[test]
fn stopping_the_note_text_keeps_projects_and_files() {
    let choice = everything();
    let impact = Plan::new(&choice).impact(&choice, ServiceId::LiveText);
    assert!(impact.modules.contains(&Module::Notes));
    assert!(!impact.modules.contains(&Module::Projects));
    // What was found before is still found; only new text is not.
    assert!(!impact.modules.contains(&Module::Search));
    assert!(
        impact
            .limited
            .iter()
            .any(|loss| loss.module == Module::Search)
    );
    assert!(!impact.modules.contains(&Module::Files));
}

#[test]
fn stopping_what_sign_in_needs_says_so() {
    let choice = everything();
    for service in [ServiceId::Accounts, ServiceId::Cache, ServiceId::Identity] {
        let impact = Plan::new(&choice).impact(&choice, service);
        assert!(!impact.modules.contains(&Module::Notes));
        assert!(
            impact
                .limited
                .iter()
                .any(|loss| loss.module == Module::Notes && loss.lost.contains("signing in"))
        );
    }
}

#[test]
fn everything_stopped_starts_nothing() {
    let plan = Plan::new(&everything().switched(false));
    assert_eq!(plan.to_start(), []);
    assert_eq!(plan.to_stop().len(), ServiceId::all().count());
}

#[test]
fn stopping_a_service_a_module_only_uses_names_the_loss() {
    let choice = Choice::default();
    let impact = Plan::new(&choice).impact(&choice, ServiceId::Links);
    assert_eq!(impact.modules, []);
    let limited: Vec<Module> = impact.limited.iter().map(|loss| loss.module).collect();
    assert_eq!(limited, [Module::Notes]);
}
