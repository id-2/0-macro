use super::*;

fn task(node_id: &str) -> IndexedBlock {
    IndexedBlock {
        node_id: node_id.to_owned(),
        kind: "listitem".to_owned(),
        text: "Write the report".to_owned(),
        tags: vec!["Задача".to_owned()],
        fields: vec![IndexedBlockField {
            name: "Состояние".to_owned(),
            kind: "text".to_owned(),
            value: "open".to_owned(),
        }],
    }
}

#[test]
fn a_cursor_reads_in_an_order_that_indexing_does_not_change() {
    let body = search_body(&BlockSearchArgs {
        after: Some(BlockCursor {
            document_id: "doc-1".to_owned(),
            node_id: "n1".to_owned(),
        }),
        ..args()
    })
    .expect("body");
    assert_eq!(
        body["sort"],
        serde_json::json!([{ "entity_id": "asc" }, { "node_id": "asc" }])
    );
    assert_eq!(body["search_after"], serde_json::json!(["doc-1", "n1"]));
    assert!(
        search_body(&args())
            .expect("body")
            .get("search_after")
            .is_none()
    );
}

#[test]
fn a_field_condition_can_let_derived_fields_through() {
    let body = |matches: fn(Vec<String>) -> BlockFieldMatch, or_derived| {
        search_body(&BlockSearchArgs {
            fields: vec![BlockFieldFilter {
                name: "Total".to_owned(),
                matches: matches(vec!["140".to_owned()]),
                or_derived,
            }],
            ..args()
        })
        .expect("body")
        .to_string()
    };
    let derived = r#"{"terms":{"fields.type":["relation","rollup"]}}"#;
    assert!(body(BlockFieldMatch::AnyOf, true).contains(derived));
    assert!(!body(BlockFieldMatch::AnyOf, false).contains(derived));
    // Excluding a value must not exclude every derived field with it.
    assert!(!body(BlockFieldMatch::NoneOf, true).contains(derived));
}

fn args() -> BlockSearchArgs {
    BlockSearchArgs {
        user_id: "user-1".to_owned(),
        document_ids: vec!["doc-shared".to_owned()],
        size: 50,
        ..Default::default()
    }
}

#[test]
fn bulk_body_keys_each_block_by_document_and_node() {
    let document = BlockDocument {
        document_id: "doc-1",
        owner_id: "user-1",
        document_name: "Plan",
        updated_at_millis: 1_700_000_000_000,
    };
    let body = bulk_body(document, &[task("a1"), task("b2")]);
    assert_eq!(body.len(), 4);
    let action: serde_json::Value = serde_json::from_str(&body[2]).unwrap();
    assert_eq!(action["index"]["_id"], "doc-1:b2");
    assert_eq!(action["index"]["routing"], "doc-1");
    let source: serde_json::Value = serde_json::from_str(&body[3]).unwrap();
    assert_eq!(source["entity_id"], "doc-1");
    assert_eq!(source["owner_id"], "user-1");
    assert_eq!(source["tags"], serde_json::json!(["Задача"]));
    assert_eq!(
        source["fields"],
        serde_json::json!([{ "name": "Состояние", "type": "text", "value": "open" }])
    );
}

#[test]
fn a_reindex_drops_only_the_blocks_it_did_not_write() {
    let query = stale_blocks_query("doc-1", &[task("a1")]);
    assert_eq!(
        query,
        serde_json::json!({ "bool": {
            "filter": [{ "term": { "entity_id": "doc-1" } }],
            "must_not": [{ "ids": { "values": ["doc-1:a1"] } }]
        } })
    );
}

#[test]
fn readable_blocks_are_owned_or_in_shared_documents() {
    let body = search_body(&args()).unwrap();
    assert_eq!(
        body["query"]["bool"]["filter"][0],
        serde_json::json!({ "bool": {
            "should": [
                { "terms": { "entity_id": ["doc-shared"] } },
                { "term": { "owner_id": "user-1" } }
            ],
            "minimum_should_match": 1
        } })
    );
}

#[test]
fn an_ids_only_allowlist_ignores_ownership() {
    let body = search_body(&BlockSearchArgs {
        ids_only: true,
        ..args()
    })
    .unwrap();
    assert_eq!(
        body["query"]["bool"]["filter"][0],
        serde_json::json!({ "terms": { "entity_id": ["doc-shared"] } })
    );
}

#[test]
fn an_empty_ids_only_allowlist_matches_nothing() {
    assert!(
        search_body(&BlockSearchArgs {
            ids_only: true,
            document_ids: Vec::new(),
            ..args()
        })
        .is_none()
    );
}

#[test]
fn unfinished_tasks_need_the_tag_and_exclude_finished_states() {
    let body = search_body(&BlockSearchArgs {
        tags: vec!["Задача".to_owned()],
        fields: vec![
            BlockFieldFilter {
                name: "Состояние".to_owned(),
                matches: BlockFieldMatch::NoneOf(vec!["done".to_owned()]),
                or_derived: false,
            },
            BlockFieldFilter {
                name: "Проект".to_owned(),
                matches: BlockFieldMatch::AnyOf(vec!["Alpha".to_owned()]),
                or_derived: false,
            },
        ],
        ..args()
    })
    .unwrap();
    let query = &body["query"]["bool"];
    assert_eq!(
        query["filter"][1],
        serde_json::json!({ "term": { "tags": "Задача" } })
    );
    assert_eq!(
        query["filter"][2]["nested"]["query"]["bool"]["filter"],
        serde_json::json!([
            { "term": { "fields.name": "Проект" } },
            { "terms": { "fields.value": ["Alpha"] } }
        ])
    );
    assert_eq!(
        query["must_not"][0]["nested"]["query"]["bool"]["filter"],
        serde_json::json!([
            { "term": { "fields.name": "Состояние" } },
            { "terms": { "fields.value": ["done"] } }
        ])
    );
}

#[test]
fn a_query_returns_at_most_the_first_hundred_blocks_in_a_stable_order() {
    let body = search_body(&BlockSearchArgs {
        size: 10_000,
        ..args()
    })
    .unwrap();
    assert_eq!(body["size"], MAX_BLOCK_RESULTS);
    assert_eq!(body["sort"][1], serde_json::json!({ "entity_id": "asc" }));
    assert_eq!(body["sort"][2], serde_json::json!({ "node_id": "asc" }));
}

#[test]
fn hits_read_back_into_blocks() {
    let block = task("a1");
    let response = serde_json::json!({ "hits": {
        "total": { "value": 7 },
        "hits": [{ "_source": {
            "entity_id": "doc-1",
            "owner_id": "user-1",
            "document_name": "Plan",
            "node_id": "a1",
            "kind": "listitem",
            "text": "Write the report",
            "tags": ["Задача"],
            "fields": [{ "name": "Состояние", "type": "text", "value": "open" }],
            "updated_at": 5
        } }]
    } });
    let result = parse_search_response(&response).unwrap();
    assert_eq!(result.total, 7);
    assert_eq!(
        result.hits,
        vec![BlockHit {
            document_id: "doc-1".to_owned(),
            document_name: "Plan".to_owned(),
            block,
            updated_at_millis: 5,
        }]
    );
}
