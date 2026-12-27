use super::*;

fn record(position: i64, value: Value) -> String {
    serde_json::json!([position, value]).to_string()
}

fn block(node_id: &str, records: &[(&str, String)]) -> PropertyBlock {
    PropertyBlock {
        node_id: node_id.to_owned(),
        kind: "listitem".to_owned(),
        text: " Write the report ".to_owned(),
        records: records
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    }
}

#[test]
fn a_tagged_task_keeps_its_tags_fields_and_text() {
    let task = block(
        "t1",
        &[
            ("blockTag-%22Task%22", record(0, "Задача".into())),
            (
                "blockField-%22State%22",
                record(
                    0,
                    serde_json::json!({ "name": "Состояние", "type": "text", "value": "open" }),
                ),
            ),
        ],
    );
    assert_eq!(
        index_block(&task),
        Some(IndexedBlock {
            node_id: "t1".into(),
            kind: "listitem".into(),
            text: "Write the report".into(),
            tags: vec!["Задача".into()],
            fields: vec![IndexedBlockField {
                name: "Состояние".into(),
                kind: "text".into(),
                value: "open".into(),
            }],
        })
    );
}

#[test]
fn every_field_type_the_editor_saves_is_indexed() {
    for kind in FIELD_TYPES {
        let typed = block(
            "p1",
            &[(
                "blockField-%22x%22",
                record(
                    0,
                    serde_json::json!({ "name": "x", "type": kind, "value": "" }),
                ),
            )],
        );
        let indexed = index_block(&typed).expect(kind);
        assert_eq!(indexed.fields[0].kind, kind);
    }
}

#[test]
fn a_relation_is_indexed_once_per_block_it_names() {
    let related = block(
        "p1",
        &[(
            "blockField-%22Project%22",
            record(
                0,
                serde_json::json!({ "name": "Project", "type": "relation", "value": "one two one" }),
            ),
        )],
    );
    let values: Vec<String> = index_block(&related)
        .expect("indexed")
        .fields
        .into_iter()
        .map(|field| field.value)
        .collect();
    assert_eq!(values, ["one", "two"]);
}

#[test]
fn records_keep_their_stored_order() {
    let tagged = block(
        "p1",
        &[
            ("blockTag-%22b%22", record(1, "second".into())),
            ("blockTag-%22a%22", record(0, "first".into())),
        ],
    );
    assert_eq!(index_block(&tagged).unwrap().tags, vec!["first", "second"]);
}

#[test]
fn a_malformed_record_drops_the_block_like_the_editor_does() {
    for bad in [
        record(
            0,
            serde_json::json!({ "name": "Due", "type": "colour", "value": "red" }),
        ),
        record(0, serde_json::json!({ "name": "Due", "type": "date" })),
        record(
            1 << 60,
            serde_json::json!({ "name": "Due", "type": "date", "value": "" }),
        ),
        record(
            i64::MIN,
            serde_json::json!({ "name": "Due", "type": "date", "value": "" }),
        ),
        "not json".to_owned(),
    ] {
        let tagged = block(
            "p1",
            &[
                ("blockTag-%22a%22", record(0, "fine".into())),
                ("blockField-%22x%22", bad),
            ],
        );
        assert_eq!(index_block(&tagged), None);
    }
}

#[test]
fn names_are_limited_in_utf16_units_like_the_editor() {
    // 40 astral characters are 80 UTF-16 units; 41 are 82.
    let fits = "😀".repeat(40);
    let too_long = "😀".repeat(41);
    let tagged = |tag: &str| block("p1", &[("blockTag-%22a%22", record(0, tag.into()))]);
    assert!(index_block(&tagged(&fits)).is_some());
    assert_eq!(index_block(&tagged(&too_long)), None);
}

#[test]
fn blocks_without_properties_or_a_usable_id_are_skipped() {
    assert_eq!(index_block(&block("p1", &[])), None);
    let tag = [("blockTag-%22a%22", record(0, "Задача".into()))];
    assert_eq!(index_block(&block("bad id!", &tag)), None);
}
