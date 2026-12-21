use super::*;

#[test]
fn acceptance_two_specialists_two_projects_strictly_isolated() {
    let mut store = MemorySpecialistStore::default();
    Specialists::create(
        &mut store,
        "p1",
        "sp-a",
        "Backend Specialist",
        "Rust API",
        "Focus on Rust services",
    )
    .unwrap();
    Specialists::create(
        &mut store,
        "p1",
        "sp-b",
        "Design Specialist",
        "UI Systems",
        "Focus on typography",
    )
    .unwrap();
    Specialists::link_project(&mut store, "p1", "sp-a", "proj-x", ProjectRole::Owner).unwrap();
    Specialists::link_project(&mut store, "p1", "sp-b", "proj-y", ProjectRole::Owner).unwrap();
    Specialists::bind_session(&mut store, "p1", "sp-a", "sess-a1", Some("proj-x")).unwrap();
    Specialists::bind_session(&mut store, "p1", "sp-b", "sess-b1", Some("proj-y")).unwrap();

    // Append private fact F1 to specialist A
    Specialists::tool_update_state(
        &mut store,
        "p1",
        "sess-a1",
        Some("F1: Postgres pool=16"),
        None,
        None,
        None,
    )
    .unwrap();

    let state_a = Specialists::tool_read_state(&store, "p1", "sess-a1").unwrap();
    let state_b = Specialists::tool_read_state(&store, "p1", "sess-b1").unwrap();
    assert!(state_a.memory.contains("F1: Postgres pool=16"));
    assert!(!state_b.memory.contains("F1"));

    let prompt_b = Specialists::prompt_contribution(&store, "p1", "sess-b1").unwrap();
    assert!(prompt_b.contains("Design Specialist"));
    assert!(!prompt_b.contains("F1"));
    assert!(!prompt_b.contains("Backend Specialist"));
}

#[test]
fn negative_duplicate_owner_and_stale_hash_and_memory_limit() {
    let mut store = MemorySpecialistStore::default();
    Specialists::create(&mut store, "p1", "sp-a", "A", "Role A", "Inst A").unwrap();
    Specialists::create(&mut store, "p1", "sp-b", "B", "Role B", "Inst B").unwrap();
    Specialists::link_project(&mut store, "p1", "sp-a", "proj-x", ProjectRole::Owner).unwrap();

    // Second owner on same project rejected
    let err = Specialists::link_project(&mut store, "p1", "sp-b", "proj-x", ProjectRole::Owner)
        .unwrap_err();
    assert_eq!(err.code, "PROJECT_ALREADY_OWNED");

    // Stale hash rejected without writing
    Specialists::bind_session(&mut store, "p1", "sp-a", "sess-a1", Some("proj-x")).unwrap();
    let conflict = Specialists::tool_update_state(
        &mut store,
        "p1",
        "sess-a1",
        None,
        Some("overwritten"),
        Some("0000000000000000"),
        None,
    )
    .unwrap_err();
    assert_eq!(conflict.code, "STATE_CONFLICT");
    assert!(
        Specialists::tool_read_state(&store, "p1", "sess-a1")
            .unwrap()
            .memory
            .is_empty()
    );

    // Oversized memory rejected
    let too_big = "x".repeat(3001);
    let mem_err = Specialists::tool_update_state(
        &mut store,
        "p1",
        "sess-a1",
        None,
        Some(&too_big),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(mem_err.code, "MEMORY_FULL");
}
