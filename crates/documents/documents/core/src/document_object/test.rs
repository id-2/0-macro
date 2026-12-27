use super::*;
use strum::IntoEnumIterator;

/// The names the database's `document_object_kind` check allows.
const STORED_NAMES: [&str; 8] = [
    "paragraph",
    "heading",
    "list_item",
    "task",
    "quote",
    "file",
    "table",
    "database_row",
];

#[test]
fn kinds_are_exactly_the_names_the_database_allows() {
    let names: Vec<_> = DocumentObjectKind::iter()
        .map(DocumentObjectKind::as_str)
        .collect();
    assert_eq!(names, STORED_NAMES);
}

#[test]
fn every_kind_round_trips_through_its_stored_name_and_json() {
    for kind in DocumentObjectKind::iter() {
        assert_eq!(DocumentObjectKind::from_stored(kind.as_str()), Some(kind));
        let json = serde_json::to_value(kind).unwrap();
        assert_eq!(json, serde_json::Value::from(kind.as_str()));
    }
}

#[test]
fn unknown_kinds_are_rejected() {
    assert_eq!(DocumentObjectKind::from_stored("contact"), None);
    assert!(serde_json::from_value::<DocumentObjectKind>("contact".into()).is_err());
}

#[test]
fn editor_node_ids_parse() {
    for id in ["a", "V1StGXR8_Z5jdHi6B-myT", &"x".repeat(MAX_NODE_ID_CHARS)] {
        assert_eq!(NodeId::parse(id).unwrap().as_str(), id);
    }
}

#[test]
fn node_ids_outside_the_editor_alphabet_are_rejected() {
    for id in [
        "",
        "has space",
        "slash/id",
        "ünïcode",
        &"x".repeat(MAX_NODE_ID_CHARS + 1),
    ] {
        assert_eq!(NodeId::parse(id), Err(NodeIdError), "{id:?}");
    }
}
