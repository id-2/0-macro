use std::sync::Mutex;

use chrono::Utc;

use super::*;
use crate::models::{InboxState, kb_record_uri};

#[derive(Default)]
struct RecordingWriter {
    commands: Mutex<Vec<CreateKbRecordCommand>>,
}

impl KbRecordWriter for RecordingWriter {
    async fn create_record(
        &self,
        _user_id: &str,
        cmd: CreateKbRecordCommand,
    ) -> Result<KbRecordSummary, KbError> {
        let mut commands = self.commands.lock().expect("lock");
        let id = format!("doc-{}", commands.len());
        let summary = KbRecordSummary {
            uri: kb_record_uri(&id),
            id,
            kb_database_id: cmd.database_id.unwrap_or_default(),
            group_id: cmd.group_id.clone(),
            group_name: None,
            replicant_group_ids: vec![],
            is_replicant: false,
            name: cmd.title.clone().unwrap_or_default(),
            file_type: cmd.file_type.clone().unwrap_or_default(),
            mime_type: None,
            uploaded: false,
            content_location: None,
            inbox_state: InboxState::Inbox,
            capture_source: cmd.capture_source.unwrap_or(CaptureSource::Upload),
            source_url: cmd.source_url.clone(),
            byte_size: 0,
            snippet: String::new(),
            rank: 0.0,
            tags: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        commands.push(cmd);
        Ok(summary)
    }
}

struct StaticFetcher(Vec<KbExternalItem>);

impl KbSourceFetcher for StaticFetcher {
    async fn fetch(
        &self,
        _request: &KbSourceRequest,
    ) -> Result<Vec<KbExternalItem>, KbCaptureFailure> {
        Ok(self.0.clone())
    }
}

fn item(title: &str, body: &str) -> KbExternalItem {
    KbExternalItem {
        canonical_url: format!("https://example.com/{title}"),
        title: title.to_string(),
        author: Some("Ada".to_string()),
        published_at: Some("2026-01-02T03:04:05Z".to_string()),
        tags: vec!["rust".to_string(), "feed".to_string()],
        markdown_body: body.to_string(),
        content_sha256: format!("sha-{body}"),
    }
}

fn command(kind: KbExternalSourceKind) -> CaptureKbSourceCommand {
    CaptureKbSourceCommand {
        kind,
        url: Some("  https://example.com/feed.xml  ".to_string()),
        payload: None,
        transcript_url: None,
        database_id: None,
        group_id: Some("group-1".to_string()),
        tags: vec!["reading".to_string(), " ".to_string()],
    }
}

#[test]
fn request_requires_url_or_payload_per_kind() {
    let mut cmd = command(KbExternalSourceKind::Feed);
    assert_eq!(
        KbSourceRequest::from_command(&cmd).expect("feed request"),
        KbSourceRequest::Url {
            kind: KbExternalSourceKind::Feed,
            url: "https://example.com/feed.xml".to_string(),
        }
    );

    cmd.url = Some("   ".to_string());
    assert!(matches!(
        KbSourceRequest::from_command(&cmd),
        Err(KbCaptureFailure::InvalidRequest(_))
    ));

    let mut telegram = command(KbExternalSourceKind::TelegramExport);
    assert!(matches!(
        KbSourceRequest::from_command(&telegram),
        Err(KbCaptureFailure::InvalidRequest(_))
    ));
    telegram.payload = Some("{\"messages\":[]}".to_string());
    assert_eq!(
        KbSourceRequest::from_command(&telegram).expect("telegram request"),
        KbSourceRequest::TelegramExport {
            json: "{\"messages\":[]}".to_string(),
        }
    );

    let mut youtube = command(KbExternalSourceKind::YouTube);
    youtube.transcript_url = Some(" ".to_string());
    assert_eq!(
        KbSourceRequest::from_command(&youtube).expect("youtube request"),
        KbSourceRequest::YouTube {
            url: "https://example.com/feed.xml".to_string(),
            transcript_url: None,
        }
    );
}

#[test]
fn source_kind_uses_stable_wire_names() {
    let kind: KbExternalSourceKind = serde_json::from_str("\"youtube\"").expect("youtube");
    assert_eq!(kind, KbExternalSourceKind::YouTube);
    let kind: KbExternalSourceKind = serde_json::from_str("\"telegram_export\"").expect("tg");
    assert_eq!(kind, KbExternalSourceKind::TelegramExport);
}

#[test]
fn record_command_writes_provenance_header_and_merged_tags() {
    let cmd = command(KbExternalSourceKind::Feed);
    let record = record_command(KbExternalSourceKind::Feed, item("post", "Body text"), &cmd);

    assert_eq!(record.title.as_deref(), Some("post"));
    assert_eq!(record.file_type.as_deref(), Some("md"));
    assert_eq!(
        record.source_url.as_deref(),
        Some("https://example.com/post")
    );
    assert_eq!(record.capture_source, Some(CaptureSource::WebClipper));
    assert_eq!(record.group_id.as_deref(), Some("group-1"));
    assert_eq!(record.tags, vec!["feed", "reading", "rust"]);
    assert_eq!(
        record.content.as_deref(),
        Some(
            "# post\n\n- Source: <https://example.com/post>\n- Author: Ada\n- Published: 2026-01-02T03:04:05Z\n\nBody text"
        )
    );
}

#[test]
fn telegram_exports_are_stored_as_uploads() {
    let cmd = command(KbExternalSourceKind::TelegramExport);
    let record = record_command(KbExternalSourceKind::TelegramExport, item("t", "b"), &cmd);
    assert_eq!(record.capture_source, Some(CaptureSource::Upload));
}

#[tokio::test]
async fn capture_drops_duplicates_and_caps_items() {
    let mut items = vec![item("a", "same"), item("b", "same")];
    items.extend((0..MAX_CAPTURE_ITEMS + 3).map(|i| item(&format!("n{i}"), &format!("body {i}"))));
    let writer = Arc::new(RecordingWriter::default());
    let service = KbCaptureService::new(writer.clone(), StaticFetcher(items));

    let result = service
        .capture("user", command(KbExternalSourceKind::Feed))
        .await
        .expect("capture succeeds");

    assert_eq!(result.fetched_count, (MAX_CAPTURE_ITEMS + 5) as u32);
    assert_eq!(result.duplicate_count, 1);
    // 1 + (MAX + 3) unique bodies, capped at MAX.
    assert_eq!(result.truncated_count, 4);
    assert_eq!(result.records.len(), MAX_CAPTURE_ITEMS);
    let commands = writer.commands.lock().expect("lock");
    assert_eq!(commands.len(), MAX_CAPTURE_ITEMS);
    assert_eq!(commands[0].title.as_deref(), Some("a"));
    assert_eq!(commands[1].title.as_deref(), Some("n0"));
}

#[tokio::test]
async fn capture_rejects_empty_sources_without_writing() {
    let writer = Arc::new(RecordingWriter::default());
    let service = KbCaptureService::new(writer.clone(), StaticFetcher(vec![]));

    let err = service
        .capture("user", command(KbExternalSourceKind::WebPage))
        .await
        .expect_err("empty source fails");

    assert!(matches!(err, KbCaptureFailure::Upstream(_)));
    assert!(writer.commands.lock().expect("lock").is_empty());
}
