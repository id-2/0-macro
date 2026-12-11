use super::*;

#[test]
fn every_wire_name_parses_back_and_an_unknown_name_is_refused() {
    for capability in Capability::ALL {
        assert_eq!(Capability::parse(capability.as_str()), Some(capability));
    }
    assert_eq!(Capability::parse("tasks.*"), None);
    assert_eq!(Capability::parse("TASKS.READ"), None);
}

#[test]
fn twenty_four_capabilities_are_enforced_in_v0_2() {
    let enforced = Capability::ALL
        .into_iter()
        .filter(|capability| capability.status() == CapabilityStatus::Enforced)
        .count();
    let executor = Capability::ALL
        .into_iter()
        .filter(|capability| capability.status() == CapabilityStatus::Executor)
        .count();
    let reserved = Capability::ALL
        .into_iter()
        .filter(|capability| capability.status() == CapabilityStatus::Reserved)
        .count();
    assert_eq!(
        (Capability::ALL.len(), enforced, executor, reserved),
        (34, 24, 3, 7)
    );
}

#[test]
fn secret_operation_scope_matches_only_allowlisted_ref_host_and_op() {
    let scope = Scope::SecretOperation {
        secret_ref: "sec:gitlab:prod".to_owned(),
        allowed_hosts: BTreeSet::from(["gitlab.example.com".to_owned()]),
        ports: BTreeSet::from([443]),
        operations: BTreeSet::from(["mr-list".to_owned()]),
    };
    let ok = Target::SecretOp {
        secret_ref: "sec:gitlab:prod".to_owned(),
        host: "gitlab.example.com".to_owned(),
        port: 443,
        operation: "mr-list".to_owned(),
    };
    let bad_host = Target::SecretOp {
        secret_ref: "sec:gitlab:prod".to_owned(),
        host: "evil.example.com".to_owned(),
        port: 443,
        operation: "mr-list".to_owned(),
    };
    let bad_ref = Target::SecretOp {
        secret_ref: "sec:other".to_owned(),
        host: "gitlab.example.com".to_owned(),
        port: 443,
        operation: "mr-list".to_owned(),
    };
    let bad_op = Target::SecretOp {
        secret_ref: "sec:gitlab:prod".to_owned(),
        host: "gitlab.example.com".to_owned(),
        port: 443,
        operation: "mr-delete".to_owned(),
    };
    assert!(scope.covers(&ok));
    assert!(!scope.covers(&bad_host));
    assert!(!scope.covers(&bad_ref));
    assert!(!scope.covers(&bad_op));
}

#[test]
fn a_wildcard_host_pattern_needs_a_dot_boundary() {
    let scope = Scope::Hosts {
        patterns: BTreeSet::from(["*.example.com".to_owned()]),
        ports: BTreeSet::from([443]),
    };
    let host = |host: &str, port: u16| Target::Host {
        host: host.to_owned(),
        port,
    };
    assert!(scope.covers(&host("api.example.com", 443)));
    assert!(!scope.covers(&host("example.com", 443)));
    assert!(!scope.covers(&host("badexample.com", 443)));
    assert!(!scope.covers(&host("api.example.com", 80)));
}

#[test]
fn an_entity_scope_covers_only_its_ids_of_its_kind() {
    let scope = Scope::Entities {
        object: ObjectKind::Task,
        ids: BTreeSet::from(["t1".to_owned()]),
    };
    let target = |object: ObjectKind, id: &str| Target::Entity {
        object,
        id: id.to_owned(),
        project: None,
        team: None,
    };
    assert!(scope.covers(&target(ObjectKind::Task, "t1")));
    assert!(!scope.covers(&target(ObjectKind::Task, "t2")));
    assert!(!scope.covers(&target(ObjectKind::Document, "t1")));
}

#[test]
fn a_project_scope_does_not_cover_an_object_without_a_project() {
    let project = Uuid::from_u128(7);
    let scope = Scope::Project { id: project };
    let inside = Target::Entity {
        object: ObjectKind::Task,
        id: "t1".to_owned(),
        project: Some(project),
        team: None,
    };
    let outside = Target::Entity {
        object: ObjectKind::Task,
        id: "t2".to_owned(),
        project: None,
        team: None,
    };
    assert!(scope.covers(&inside));
    assert!(!scope.covers(&outside));
}
