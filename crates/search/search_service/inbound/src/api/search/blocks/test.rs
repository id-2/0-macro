use super::*;
use chrono::Utc;
use opensearch_client::block::{IndexedBlock, IndexedBlockField};

fn hit(document_id: &str, node_id: &str) -> BlockHit {
    BlockHit {
        document_id: document_id.to_owned(),
        document_name: "indexed name".to_owned(),
        block: IndexedBlock {
            node_id: node_id.to_owned(),
            kind: "listitem".to_owned(),
            text: "Write the report".to_owned(),
            tags: vec!["Задача".to_owned()],
            fields: vec![IndexedBlockField {
                name: "Состояние".to_owned(),
                kind: "text".to_owned(),
                value: "open".to_owned(),
            }],
        },
        updated_at_millis: 1,
    }
}

fn document(id: &str, owner: &str, trashed: bool) -> (String, DocumentHistoryInfo) {
    (
        id.to_owned(),
        DocumentHistoryInfo {
            item_id: id.to_owned(),
            owner: owner.to_owned(),
            file_type: Some("md".to_owned()),
            file_name: format!("{id} name"),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            viewed_at: None,
            project_id: Some("folder".to_owned()),
            deleted_at: trashed.then(Utc::now),
            sub_type: None,
        },
    )
}

const ALICE: &str = "macro|alice@example.com";
const BOB: &str = "macro|bob@example.com";

#[test]
fn only_live_documents_the_caller_owns_or_shares_are_returned() {
    let documents: HashMap<_, _> = [
        document("own", ALICE, false),
        document("shared", BOB, false),
        document("private", BOB, false),
        document("trashed", ALICE, true),
    ]
    .into_iter()
    .collect();
    let shared: HashSet<String> = ["shared".to_owned()].into();
    let hits = ["own", "shared", "private", "trashed", "gone"]
        .map(|id| hit(id, "n1"))
        .to_vec();
    let items = admit(hits, ALICE, &documents, &shared);
    let ids: Vec<&str> = items.iter().map(|item| item.document_id.as_str()).collect();
    assert_eq!(ids, ["own", "shared"]);
}

#[test]
fn a_second_user_sees_none_of_the_first_users_private_blocks() {
    let documents: HashMap<_, _> = [document("own", ALICE, false)].into_iter().collect();
    let items = admit(vec![hit("own", "n1")], BOB, &documents, &HashSet::new());
    assert!(items.is_empty());
}

#[test]
fn items_carry_the_current_document_name_and_folder() {
    let documents: HashMap<_, _> = [document("own", ALICE, false)].into_iter().collect();
    let items = admit(vec![hit("own", "n1")], ALICE, &documents, &HashSet::new());
    assert_eq!(items[0].document_name, "own name");
    assert_eq!(items[0].project_id.as_deref(), Some("folder"));
    assert_eq!(items[0].node_id, "n1");
    assert_eq!(items[0].fields[0].value, "open");
}

#[test]
fn unfinished_tasks_become_a_tag_and_a_none_of_condition() {
    let request: BlockQueryRequest = serde_json::from_value(serde_json::json!({
        "tags": [" Задача ", ""],
        "fields": [
            { "name": "Состояние", "op": "none_of", "values": ["done", " "] },
            { "name": " ", "op": "any_of", "values": ["x"] }
        ],
        "limit": 50
    }))
    .unwrap();
    let args = search_args(&request).unwrap();
    assert_eq!(args.tags, ["Задача"]);
    assert_eq!(
        args.fields,
        [BlockFieldFilter {
            name: "Состояние".to_owned(),
            matches: BlockFieldMatch::NoneOf(vec!["done".to_owned()]),
            or_derived: false,
        }]
    );
    assert_eq!(args.size, 50);
}

#[test]
fn oversized_queries_are_refused_before_any_read() {
    let request = BlockQueryRequest {
        project_ids: vec!["p".to_owned(); MAX_PROJECTS + 1],
        ..Default::default()
    };
    assert!(matches!(
        search_args(&request),
        Err(SearchError::TooManyTerms)
    ));
    let request = BlockQueryRequest {
        text: Some("x".repeat(MAX_TEXT_CHARS + 1)),
        ..Default::default()
    };
    assert!(matches!(
        search_args(&request),
        Err(SearchError::TooManyTerms)
    ));
}

#[test]
fn limits_outside_one_to_a_hundred_are_refused() {
    for limit in [0, MAX_BLOCK_RESULTS + 1] {
        let request = BlockQueryRequest {
            limit: Some(limit),
            ..Default::default()
        };
        assert!(matches!(
            search_args(&request),
            Err(SearchError::InvalidPageSize)
        ));
    }
    assert_eq!(
        search_args(&BlockQueryRequest::default()).unwrap().size,
        MAX_BLOCK_RESULTS
    );
}

#[test]
fn a_full_page_continues_after_its_last_hit_and_a_short_one_ends_the_query() {
    let request = BlockQueryRequest {
        limit: Some(2),
        after: Some(BlockQueryCursor::default()),
        ..Default::default()
    };
    let Ok(args) = search_args(&request) else {
        panic!("empty ids start at the first block");
    };
    let page = [hit("doc-1", "n1"), hit("doc-2", "n2")];
    assert_eq!(
        next_after(&args, &page),
        Some(BlockQueryCursor {
            document_id: "doc-2".to_owned(),
            node_id: "n2".to_owned(),
        })
    );
    assert_eq!(next_after(&args, &page[..1]), None);
    // Without a cursor the order changes as documents are indexed.
    let latest = BlockSearchArgs {
        after: None,
        ..args
    };
    assert_eq!(next_after(&latest, &page), None);
}

#[test]
fn oversized_cursors_are_refused() {
    let request = BlockQueryRequest {
        after: Some(BlockQueryCursor {
            document_id: "x".repeat(MAX_CURSOR_ID_BYTES + 1),
            node_id: String::new(),
        }),
        ..Default::default()
    };
    assert!(search_args(&request).is_err());
}
