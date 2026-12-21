use super::parse_event;

/// What `infra/self-hosted/storage_events.py` sends for an upload.
const NOTIFICATION: &str = r#"{"Records": [{"eventVersion": "2.1", "eventSource": "aws:s3",
    "awsRegion": "us-east-1", "eventTime": "2026-12-21T09:40:52.000Z",
    "eventName": "ObjectCreated:Put", "userIdentity": {"principalId": "storage"},
    "requestParameters": {"sourceIPAddress": "127.0.0.1"},
    "responseElements": {"x-amz-request-id": "", "x-amz-id-2": ""},
    "s3": {"s3SchemaVersion": "1.0", "configurationId": "storage-events",
        "bucket": {"name": "docx-upload", "ownerIdentity": {"principalId": "storage"},
            "arn": "arn:aws:s3:::docx-upload"},
        "object": {"key": "macro%7Cuser%40example.com/doc/7.docx", "size": 3, "eTag": "",
            "sequencer": ""}}}]}"#;

#[test]
fn reads_the_self_hosted_storage_notification() {
    let event = parse_event(Some(NOTIFICATION)).expect("a notification");
    let object = &event.records[0].s3;

    assert_eq!(object.bucket.name.as_deref(), Some("docx-upload"));
    assert_eq!(
        object.object.key.as_deref(),
        Some("macro%7Cuser%40example.com/doc/7.docx")
    );
}

#[test]
fn anything_else_is_discarded() {
    assert!(parse_event(Some("{}")).is_none());
    assert!(parse_event(Some("not json")).is_none());
    assert!(parse_event(None).is_none());
}
