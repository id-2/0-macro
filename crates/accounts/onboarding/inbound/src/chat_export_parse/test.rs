use super::*;
use std::io::{Cursor, Write};
use zip_inflate::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const CHATGPT: &[u8] = br#"[{
  "id":"gpt-1", "title":"A ChatGPT chat", "create_time":1700000000.25, "update_time":1700000040,
  "current_node":"asst", "mapping":{
    "root":{"parent":null,"message":null},
    "user":{"parent":"root","message":{"author":{"role":"user"},"create_time":1700000001,
      "content":{"content_type":"text","parts":["first",{"content_type":"image_asset_pointer","asset_pointer":"file://image"},"line"]}}},
    "branch":{"parent":"user","message":{"author":{"role":"assistant"},"content":{"parts":["old draft"]}}},
    "asst":{"parent":"user","message":{"author":{"role":"assistant"},"create_time":1700000030,
      "content":{"content_type":"text","parts":["latest answer"]}}}
  }
}]"#;

const CLAUDE: &[u8] = br#"[{
  "uuid":"cl-1", "name":"A Claude chat", "created_at":"2024-01-01T00:00:00.000001Z", "updated_at":"2024-01-01T00:01:00Z",
  "chat_messages":[
    {"sender":"human","created_at":"2024-01-01T00:00:01Z","text":"legacy question"},
    {"sender":"assistant","created_at":"2024-01-01T00:00:02Z","text":"answer in legacy field",
      "content":[{"type":"tool_use","name":"tool"},{"type":"text","text":"answer"},{"type":"text","text":"more"}]}
  ]
}]"#;

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn decode(bytes: &[u8]) -> Result<Vec<ArchiveSessionInput>, ExportError> {
    parse_export(bytes, check_format(bytes)?, Limits::default())
}

#[test]
fn chatgpt_imports_visible_branch_and_timestamps() {
    let sessions = decode(CHATGPT).unwrap();
    let [session] = sessions.as_slice() else {
        panic!("expected one conversation");
    };
    assert_eq!(session.source, "chatgpt");
    assert_eq!(session.external_id, "gpt-1");
    assert_eq!(session.title, "A ChatGPT chat");
    assert_eq!(session.created_at.timestamp_millis(), 1700000000250);
    assert_eq!(session.updated_at.timestamp(), 1700000040);
    let [user, assistant] = session.messages.as_slice() else {
        panic!("expected the two visible messages");
    };
    assert!(matches!(user.role, ArchiveRole::User));
    assert_eq!(user.content, "first\nline");
    assert_eq!(user.created_at.unwrap().timestamp(), 1700000001);
    assert!(matches!(assistant.role, ArchiveRole::Assistant));
    assert_eq!(assistant.content, "latest answer");
}

#[test]
fn claude_imports_legacy_text_and_structured_blocks_without_copying_twice() {
    let archive = zip(&[
        ("data/conversations.json", CLAUDE),
        ("data/users.json", b"[]"),
    ]);
    let sessions = decode(&archive).unwrap();
    let [session] = sessions.as_slice() else {
        panic!("expected one conversation");
    };
    assert_eq!(session.source, "claude");
    assert_eq!(session.external_id, "cl-1");
    assert_eq!(session.title, "A Claude chat");
    assert_eq!(session.created_at.timestamp_subsec_micros(), 1);
    assert_eq!(session.messages[0].content, "legacy question");
    assert_eq!(session.messages[1].content, "answer\nmore");
}

#[test]
fn loads_numeric_shards_but_not_other_files_with_the_same_prefix() {
    let second = String::from_utf8(CHATGPT.to_vec())
        .unwrap()
        .replace("gpt-1", "gpt-2");
    let archive = zip(&[
        ("export/conversations-002.json", second.as_bytes()),
        ("export/conversations-001.json", CHATGPT),
        ("export/conversations-summary.json", b"unexpected format"),
        ("export/conversations.json.bak", b"unexpected format"),
    ]);
    let ids: Vec<_> = decode(&archive)
        .unwrap()
        .into_iter()
        .map(|session| session.external_id)
        .collect();
    assert_eq!(ids, ["gpt-1", "gpt-2"]);
}

#[test]
fn rejects_csv_malformed_json_and_unrecognized_json() {
    assert!(matches!(
        check_format(b"id,text\n1,abc"),
        Err(ExportError::UnsupportedFormat)
    ));
    assert!(matches!(decode(b"[{"), Err(ExportError::InvalidExport)));
    assert!(matches!(
        decode(br#"[{"title":"unrelated"}]"#),
        Err(ExportError::InvalidExport)
    ));
}

#[test]
fn rejects_corrupt_empty_and_unsafe_archives() {
    assert!(matches!(
        decode(b"PK\x03\x04broken"),
        Err(ExportError::InvalidArchive)
    ));
    assert!(matches!(
        decode(&zip(&[("users.json", b"[]")])),
        Err(ExportError::InvalidArchive)
    ));
    for path in [
        "../conversations.json",
        "/conversations.json",
        "C:\\conversations.json",
        "export/../conversations.json",
    ] {
        let archive = zip(&[(path, CHATGPT)]);
        assert!(
            matches!(decode(&archive), Err(ExportError::InvalidArchive)),
            "{path}"
        );
    }
}

#[test]
fn rejects_oversized_raw_and_expanded_input() {
    assert!(matches!(
        check_format(&vec![b' '; MAX_RAW_BYTES + 1]),
        Err(ExportError::TooLarge)
    ));
    let large = vec![b' '; 16_384];
    let archive = zip(&[("conversations.json", CHATGPT), ("attachment.txt", &large)]);
    let limits = Limits {
        expanded_bytes: 4_096,
        ..Limits::default()
    };
    assert!(archive.len() < limits.expanded_bytes);
    assert!(matches!(
        parse_export(&archive, Format::Zip, limits),
        Err(ExportError::TooLarge)
    ));
}

#[test]
fn rejects_cycles_and_enforces_conversation_caps_before_returning_a_batch() {
    let cyclic = String::from_utf8(CHATGPT.to_vec())
        .unwrap()
        .replace("\"parent\":\"root\"", "\"parent\":\"asst\"");
    assert!(matches!(
        decode(cyclic.as_bytes()),
        Err(ExportError::InvalidExport)
    ));
    let limits = Limits {
        messages: 1,
        ..Limits::default()
    };
    assert!(matches!(
        parse_export(CHATGPT, Format::Json, limits),
        Err(ExportError::TooLarge)
    ));
}
