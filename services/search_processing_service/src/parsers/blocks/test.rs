use super::*;

fn record(position: i64, value: Value) -> Value {
    Value::String(serde_json::json!([position, value]).to_string())
}

fn task_item(id: &str, state: &str) -> Value {
    serde_json::json!({
        "type": "listitem",
        "$": {
            "id": id,
            "blockTag-%22Task%22": record(0, "Задача".into()),
            "blockField-%22State%22": record(0, serde_json::json!({
                "name": "Состояние", "type": "text", "value": state
            })),
        },
        "children": [
            { "type": "text", "text": "Write " },
            { "type": "linebreak" },
            { "type": "text", "text": "the report" },
            { "type": "list", "children": [
                { "type": "listitem", "$": { "id": "plain" },
                  "children": [{ "type": "text", "text": "nested note" }] }
            ] }
        ]
    })
}

#[test]
fn tagged_blocks_are_found_at_any_depth_with_their_own_text() {
    let root = serde_json::json!({
        "type": "list",
        "$": { "id": "list1" },
        "children": [task_item("t1", "open"), task_item("t2", "done")]
    });
    let blocks = extract_blocks(&root.to_string());
    assert_eq!(
        blocks,
        vec![
            IndexedBlock {
                node_id: "t1".into(),
                kind: "listitem".into(),
                text: "Write  the report".into(),
                tags: vec!["Задача".into()],
                fields: vec![IndexedBlockField {
                    name: "Состояние".into(),
                    kind: "text".into(),
                    value: "open".into(),
                }],
            },
            IndexedBlock {
                node_id: "t2".into(),
                kind: "listitem".into(),
                text: "Write  the report".into(),
                tags: vec!["Задача".into()],
                fields: vec![IndexedBlockField {
                    name: "Состояние".into(),
                    kind: "text".into(),
                    value: "done".into(),
                }],
            },
        ]
    );
}

#[test]
fn records_keep_their_stored_order() {
    let node = serde_json::json!({
        "type": "paragraph",
        "$": {
            "id": "p1",
            "blockTag-%22b%22": record(1, "second".into()),
            "blockTag-%22a%22": record(0, "first".into()),
        }
    });
    let blocks = extract_blocks(&node.to_string());
    assert_eq!(blocks[0].tags, vec!["first", "second"]);
}

#[test]
fn a_malformed_record_drops_the_block_like_the_editor_does() {
    let node = serde_json::json!({
        "type": "paragraph",
        "$": {
            "id": "p1",
            "blockTag-%22a%22": record(0, "fine".into()),
            "blockField-%22x%22": record(0, serde_json::json!({
                "name": "Due", "type": "colour", "value": "red"
            })),
        }
    });
    assert!(extract_blocks(&node.to_string()).is_empty());
}

#[test]
fn blocks_without_properties_or_a_usable_id_are_skipped() {
    let node = serde_json::json!({
        "type": "root",
        "children": [
            { "type": "paragraph", "$": { "id": "p1" } },
            { "type": "paragraph", "$": {
                "id": "bad id!",
                "blockTag-%22a%22": record(0, "Задача".into())
            } }
        ]
    });
    assert!(extract_blocks(&node.to_string()).is_empty());
    assert!(extract_blocks("not json").is_empty());
}
