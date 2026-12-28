use std::collections::BTreeSet;

use super::*;

#[test]
fn every_service_starts_after_what_it_waits_for() {
    let order = in_start_order(&ServiceId::all().collect());
    assert_eq!(order.len(), ServiceId::all().count());
    for (index, service) in order.iter().enumerate() {
        let Service {
            needs, starts_with, ..
        } = service.service();
        for need in needs.iter().chain(starts_with) {
            let position = order.iter().position(|other| other == need);
            // A cycle would leave one of its members before what it waits for.
            assert!(position < Some(index), "{service} starts before {need}");
        }
    }
}

#[test]
fn waves_never_hold_a_service_with_what_it_waits_for() {
    let order = in_start_order(&ServiceId::all().collect());
    let waves = start_waves(&order);
    assert_eq!(waves.iter().map(Vec::len).sum::<usize>(), order.len());
    let mut started = BTreeSet::new();
    for wave in waves {
        for service in &wave {
            let service = service.service();
            let mut waited = service.needs.iter().chain(service.starts_with);
            assert!(waited.all(|need| started.contains(need)));
        }
        started.extend(wave);
    }
}

#[test]
fn names_are_valid_in_addresses_and_unique() {
    let services: BTreeSet<String> = ServiceId::all()
        .map(|service| service.to_string())
        .collect();
    assert_eq!(services.len(), ServiceId::all().count());
    for name in &services {
        assert!(
            name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "{name}"
        );
        assert_eq!(
            name.parse::<ServiceId>().map(|id| id.to_string()),
            Ok(name.clone())
        );
        assert_eq!(
            serde_json::to_string(&name.parse::<ServiceId>().unwrap()).unwrap(),
            format!("\"{name}\"")
        );
    }
}

#[test]
fn no_container_or_path_belongs_to_two_services() {
    let containers: Vec<&str> = ServiceId::all()
        .flat_map(|s| s.service().containers)
        .copied()
        .collect();
    let paths: Vec<&str> = ServiceId::all()
        .flat_map(|s| s.service().routes)
        .map(|route| route.prefix)
        .collect();
    assert_eq!(
        containers.iter().collect::<BTreeSet<_>>().len(),
        containers.len()
    );
    assert_eq!(paths.iter().collect::<BTreeSet<_>>().len(), paths.len());
    assert!(ServiceId::all().all(|service| !service.service().containers.is_empty()));
}

#[test]
fn the_text_of_notes_does_not_depend_on_search_or_agents() {
    for service in Module::Notes.needs() {
        for other in [
            ServiceId::SearchIndex,
            ServiceId::SearchIndexer,
            ServiceId::Agent,
            ServiceId::Vault,
        ] {
            assert!(!service.depends_on(other), "{service} depends on {other}");
        }
    }
}
