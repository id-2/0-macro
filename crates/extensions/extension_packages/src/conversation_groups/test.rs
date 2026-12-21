use super::*;

#[test]
fn acceptance_manual_order_persists_per_profile() {
    let mut store = MemoryGroupStore::default();
    let ids = vec!["A".to_owned(), "B".to_owned(), "C".to_owned()];
    let p1 = ConversationGroups::reorder(&mut store, "profile-1", &ids, "C", Some("A"));
    assert_eq!(p1.manual_order, vec!["C", "A", "B"]);

    // Reload after simulated restart
    let reloaded = ConversationGroups::load_state(&store, "profile-1");
    assert_eq!(reloaded.manual_order, vec!["C", "A", "B"]);

    // Second profile has independent order
    let p2 = ConversationGroups::load_state(&store, "profile-2");
    assert!(p2.manual_order.is_empty());
}

#[test]
fn negative_heterogeneous_bulk_archive_reports_partial_result() {
    let selection = vec![
        ConversationAccessItem {
            id: "A".to_owned(),
            editable: true,
            archived: false,
        },
        ConversationAccessItem {
            id: "B".to_owned(),
            editable: false,
            archived: false,
        },
        ConversationAccessItem {
            id: "C".to_owned(),
            editable: true,
            archived: true,
        },
    ];
    let report = ConversationGroups::bulk_archive(&selection, true);
    assert_eq!(report.done, vec!["A"]);
    assert_eq!(report.refused, vec!["B"]);
    assert_eq!(report.unchanged, vec!["C"]);

    // Without sessions.write all refused
    let denied = ConversationGroups::bulk_archive(&selection, false);
    assert_eq!(denied.refused, vec!["A", "B", "C"]);
    assert!(denied.done.is_empty());
}

#[test]
fn cleanup_prunes_closed_session_and_migrates() {
    let mut store = MemoryGroupStore::default();
    let ids = vec!["A".to_owned(), "B".to_owned()];
    ConversationGroups::reorder(&mut store, "profile-1", &ids, "B", Some("A"));
    let after = ConversationGroups::on_session_closed(&mut store, "profile-1", "A");
    assert_eq!(after.manual_order, vec!["B"]);
    assert_eq!(ConversationGroups::migrate_to_v1(&mut store), 1);
}
