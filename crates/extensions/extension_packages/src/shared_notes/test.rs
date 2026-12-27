use serde_json::json;

use super::*;

fn sample_note() -> SharedNote {
    SharedNote {
        document_id: "doc-1".to_owned(),
        title: "Architecture Notes".to_owned(),
        revision: 1,
        blocks: vec![
            NoteBlock {
                id: "p1".to_owned(),
                text: "Original paragraph one".to_owned(),
                revision: 1,
                last_proposal_id: None,
            },
            NoteBlock {
                id: "p2".to_owned(),
                text: "Original paragraph two".to_owned(),
                revision: 1,
                last_proposal_id: None,
            },
            NoteBlock {
                id: "p3".to_owned(),
                text: "Original paragraph three".to_owned(),
                revision: 1,
                last_proposal_id: None,
            },
        ],
    }
}

#[test]
fn acceptance_two_users_accept_and_selective_undo_preserves_other_edit() {
    let mut store = MemoryNoteStore::default();
    SharedNotes::save_note(&mut store, &sample_note()).unwrap();

    let prop_a = SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-a",
            block_id: "p1",
            author_id: "agent-1",
            base_revision: 1,
            proposed_text: "Updated paragraph one by agent",
            summary: "Clarify intro",
        },
    )
    .unwrap();
    let prop_b = SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-b",
            block_id: "p3",
            author_id: "agent-1",
            base_revision: 1,
            proposed_text: "Updated paragraph three by agent",
            summary: "Add conclusion",
        },
    )
    .unwrap();

    // U1 accepts A, U2 accepts B
    let (note_after_a, a_acc) = SharedNotes::resolve(
        &mut store,
        "doc-1",
        &prop_a.id,
        "accept",
        1,
        "user-1",
        AccessRole::Editor,
    )
    .unwrap();
    assert_eq!(a_acc.resolved_by.as_deref(), Some("user-1"));
    assert_eq!(
        note_after_a.blocks[0].text,
        "Updated paragraph one by agent"
    );

    let (note_after_b, b_acc) = SharedNotes::resolve(
        &mut store,
        "doc-1",
        &prop_b.id,
        "accept",
        1,
        "user-2",
        AccessRole::Editor,
    )
    .unwrap();
    assert_eq!(b_acc.resolved_by.as_deref(), Some("user-2"));
    assert_eq!(
        note_after_b.blocks[0].text,
        "Updated paragraph one by agent"
    );
    assert_eq!(
        note_after_b.blocks[2].text,
        "Updated paragraph three by agent"
    );

    // U2 undoes B: p3 reverts, p1 keeps U1's edit
    let (note_after_undo, b_undone) = SharedNotes::resolve(
        &mut store,
        "doc-1",
        &prop_b.id,
        "undo",
        b_acc.version,
        "user-2",
        AccessRole::Editor,
    )
    .unwrap();
    assert_eq!(b_undone.status, ProposalStatus::Undone);
    assert_eq!(note_after_undo.blocks[2].text, "Original paragraph three");
    assert_eq!(
        note_after_undo.blocks[0].text,
        "Updated paragraph one by agent"
    );

    // B can be redone cleanly
    let (note_after_redo, b_redone) = SharedNotes::resolve(
        &mut store,
        "doc-1",
        &prop_b.id,
        "redo",
        b_undone.version,
        "user-2",
        AccessRole::Editor,
    )
    .unwrap();
    assert_eq!(b_redone.status, ProposalStatus::Accepted);
    assert_eq!(
        note_after_redo.blocks[2].text,
        "Updated paragraph three by agent"
    );
}

#[test]
fn negative_version_conflict_and_readonly_forbidden() {
    let mut store = MemoryNoteStore::default();
    SharedNotes::save_note(&mut store, &sample_note()).unwrap();
    SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-a",
            block_id: "p1",
            author_id: "agent-1",
            base_revision: 1,
            proposed_text: "New p1",
            summary: "",
        },
    )
    .unwrap();

    // Viewer gets forbidden
    let err = SharedNotes::resolve(
        &mut store,
        "doc-1",
        "prop-a",
        "accept",
        1,
        "viewer-1",
        AccessRole::Viewer,
    )
    .unwrap_err();
    assert_eq!(err.code, "forbidden");

    // Stale expectedVersion gets version_conflict
    let err2 = SharedNotes::resolve(
        &mut store,
        "doc-1",
        "prop-a",
        "accept",
        99,
        "user-1",
        AccessRole::Editor,
    )
    .unwrap_err();
    assert_eq!(err2.code, "version_conflict");
}

#[test]
fn migration_and_delete_all_data() {
    let mut store = MemoryNoteStore::default();
    SharedNotes::save_note(&mut store, &sample_note()).unwrap();
    SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-a",
            block_id: "p1",
            author_id: "agent-1",
            base_revision: 1,
            proposed_text: "X",
            summary: "",
        },
    )
    .unwrap();
    let migrated = SharedNotes::migrate_to_v1(&mut store).unwrap();
    assert_eq!(migrated, 1);
    assert!(store.get_json("meta/data_version").is_some());
    let removed = SharedNotes::delete_all_data(&mut store);
    assert_eq!(removed, 3);
    assert!(store.entries.is_empty());
    assert!(store.revisions.is_empty());
}

#[test]
fn optimistic_storage_revision_and_future_base_revision_rejected() {
    let mut store = MemoryNoteStore::default();
    SharedNotes::save_note(&mut store, &sample_note()).unwrap();
    assert_eq!(store.get_revision(&SharedNotes::note_key("doc-1")), Some(1));

    let stale_future = SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-future",
            block_id: "p1",
            author_id: "agent-1",
            base_revision: 5,
            proposed_text: "Invalid future base",
            summary: "",
        },
    )
    .unwrap_err();
    assert_eq!(stale_future.code, "proposal_stale");

    SharedNotes::propose(
        &mut store,
        &ProposeInput {
            document_id: "doc-1",
            proposal_id: "prop-ok",
            block_id: "p1",
            author_id: "agent-1",
            base_revision: 1,
            proposed_text: "Valid edit",
            summary: "Fix intro",
        },
    )
    .unwrap();
    let prop_key = SharedNotes::proposal_key("doc-1", "prop-ok");
    let conflict = store
        .set_json_if_revision(&prop_key, json!({ "clobber": true }), Some(99))
        .unwrap_err();
    assert_eq!(conflict.code, "version_conflict");

    SharedNotes::resolve(
        &mut store,
        "doc-1",
        "prop-ok",
        "accept",
        1,
        "user-1",
        AccessRole::Editor,
    )
    .unwrap();
    assert_eq!(store.get_revision(&SharedNotes::note_key("doc-1")), Some(2));
    assert_eq!(store.get_revision(&prop_key), Some(2));
}
