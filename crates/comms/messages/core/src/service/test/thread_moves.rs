//! A document discussion follows its marked text to another document.

use super::*;

const EDITOR: &str = "macro|editor@example.com";

fn to_other(mark: u128) -> ThreadMove {
    ThreadMove {
        document_id: "other".into(),
        mark_id: Some(Uuid::from_u128(mark)),
        block_id: None,
        marked_text: Some("  moved text ".into()),
        nonce: Some("moved".into()),
    }
}

#[tokio::test]
async fn an_editor_of_both_documents_moves_a_discussion_already_detached_from_its_text() {
    let mut repo = fixture();
    repo.state.anchor = None;
    let events = Events::default();
    let service = MessageService::new(repo.clone(), events.clone());
    let state = service
        .move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "other", AccessLevel::Edit),
            repo.state.root_id,
            to_other(9),
        )
        .await
        .unwrap();
    assert_eq!(
        state.anchor,
        Some(ThreadAnchor::Markdown {
            mark_id: Uuid::from_u128(9),
            marked_text: Some("moved text".into()),
        })
    );
    assert!(state.deleted_at.is_none());
    let events = events.0.lock().unwrap();
    let seen: Vec<_> = events
        .iter()
        .map(|event| match &event.change {
            MessageChange::ThreadUpdated { state } => (
                event.parent.entity_id().to_owned(),
                state.deleted_at.is_some(),
                event.nonce.clone(),
            ),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    // The old document drops it, the new one shows it.
    assert_eq!(
        seen,
        [
            ("doc".to_owned(), true, Some("moved".to_owned())),
            ("other".to_owned(), false, Some("moved".to_owned())),
        ]
    );
}

#[tokio::test]
async fn moving_needs_edit_access_to_both_documents() {
    for (from, to) in [
        (AccessLevel::Comment, AccessLevel::Edit),
        (AccessLevel::Edit, AccessLevel::Comment),
    ] {
        let repo = fixture();
        let events = Events::default();
        let service = MessageService::new(repo.clone(), events.clone());
        let result = service
            .move_thread(
                access(EDITOR, "doc", from),
                access(EDITOR, "other", to),
                repo.state.root_id,
                to_other(2),
            )
            .await;
        assert!(matches!(result, Err(MessageError::Forbidden)));
        assert!(events.0.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn a_repeated_move_succeeds_without_moving_or_announcing_again() {
    let mut repo = fixture();
    repo.message.parent = MessageParent::parse("document", "other").unwrap();
    let events = Events::default();
    let service = MessageService::new(repo.clone(), events.clone());
    let again = |mark| {
        service.move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "other", AccessLevel::Edit),
            repo.state.root_id,
            to_other(mark),
        )
    };
    assert_eq!(again(2).await.unwrap().root_id, repo.state.root_id);
    // Another discussion of that document is not this caller's lost answer.
    assert!(matches!(again(3).await, Err(MessageError::NotFound)));
    assert!(events.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_detached_discussion_goes_back_on_its_text_in_the_same_document() {
    let mut repo = fixture();
    repo.state.anchor = None;
    let events = Events::default();
    let service = MessageService::new(repo.clone(), events.clone());
    let state = service
        .move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "doc", AccessLevel::Edit),
            repo.state.root_id,
            ThreadMove {
                document_id: "doc".into(),
                ..to_other(2)
            },
        )
        .await
        .unwrap();
    assert!(state.anchor.is_some());
    let events = events.0.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert!(
        matches!(&events[0].change, MessageChange::ThreadUpdated { state } if state.deleted_at.is_none())
    );
}

#[tokio::test]
async fn discussions_on_pdf_annotations_do_not_move_with_text() {
    let mut repo = fixture();
    repo.state.anchor = Some(ThreadAnchor::PdfPlaceable {
        anchor_id: Uuid::from_u128(5),
    });
    let service = MessageService::new(repo.clone(), Events::default());
    let result = service
        .move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "other", AccessLevel::Edit),
            repo.state.root_id,
            to_other(2),
        )
        .await;
    assert!(matches!(result, Err(MessageError::Invalid(_))));
}

#[tokio::test]
async fn moving_never_hands_out_the_right_to_delete_other_peoples_discussions() {
    use AccessLevel::{Edit, Owner};
    const AUTHOR: &str = "macro|author@example.com";
    for (user, from, to, allowed) in [
        // An editor would own the discussion in their own document.
        (EDITOR, Edit, Owner, false),
        // These could already delete it, or still cannot.
        (AUTHOR, Edit, Owner, true),
        (EDITOR, Owner, Owner, true),
        (EDITOR, Edit, Edit, true),
    ] {
        let repo = fixture();
        let events = Events::default();
        let service = MessageService::new(repo.clone(), events.clone());
        let result = service
            .move_thread(
                access(user, "doc", from),
                access(user, "other", to),
                repo.state.root_id,
                to_other(2),
            )
            .await;
        if allowed {
            assert!(result.is_ok(), "{user} {from:?} {to:?}");
        } else {
            assert!(matches!(result, Err(MessageError::Forbidden)));
            assert!(events.0.lock().unwrap().is_empty());
        }
    }
}

fn on_block(block_id: &str) -> ThreadMove {
    ThreadMove {
        mark_id: None,
        block_id: Some(block_id.into()),
        marked_text: None,
        ..to_other(0)
    }
}

#[tokio::test]
async fn a_whole_block_discussion_moves_to_the_blocks_id_there_and_keeps_its_type() {
    let mut repo = fixture();
    repo.state.resolved = true;
    repo.state.anchor = Some(ThreadAnchor::MarkdownBlock {
        block_id: "old-id".into(),
        block_type: Some("image".into()),
    });
    let service = MessageService::new(repo.clone(), Events::default());
    let place = |input| {
        service.move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "other", AccessLevel::Edit),
            repo.state.root_id,
            input,
        )
    };
    let state = place(on_block("new-id")).await.unwrap();
    assert_eq!(
        state.anchor,
        Some(ThreadAnchor::MarkdownBlock {
            block_id: "new-id".into(),
            block_type: Some("image".into()),
        })
    );
    // A discussion never changes from a block to text on its way.
    for wrong in [
        to_other(2),
        on_block("not an id"),
        ThreadMove {
            mark_id: Some(Uuid::from_u128(2)),
            ..on_block("new-id")
        },
        ThreadMove {
            block_id: None,
            ..on_block("new-id")
        },
    ] {
        assert!(matches!(place(wrong).await, Err(MessageError::Invalid(_))));
    }
}

#[tokio::test]
async fn a_repeated_block_move_succeeds_only_for_the_same_block() {
    let mut repo = fixture();
    repo.message.parent = MessageParent::parse("document", "other").unwrap();
    repo.state.anchor = Some(ThreadAnchor::MarkdownBlock {
        block_id: "new-id".into(),
        block_type: None,
    });
    let service = MessageService::new(repo.clone(), Events::default());
    let again = |input| {
        service.move_thread(
            access(EDITOR, "doc", AccessLevel::Edit),
            access(EDITOR, "other", AccessLevel::Edit),
            repo.state.root_id,
            input,
        )
    };
    assert!(again(on_block("new-id")).await.is_ok());
    assert!(matches!(
        again(on_block("another")).await,
        Err(MessageError::NotFound)
    ));
    assert!(matches!(
        again(to_other(2)).await,
        Err(MessageError::NotFound)
    ));
}
