use super::*;

#[test]
fn mime_does_not_import_attached_message_text_or_unsanitized_html_and_part_paths_match_downloads() {
    let raw=b"From: Sender <sender@example.com>\r\nTo: receiver@example.com\r\nSubject: Outer\r\nMessage-ID: <outer@example.com>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=outer\r\nContent-ID: <root@example.com>\r\n\r\n--outer\r\nContent-Type: text/html\r\nContent-ID: <body@example.com>\r\n\r\n<p>Hello</p><script>bad()</script>\r\n--outer\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=data.bin\r\nContent-Transfer-Encoding: base64\r\n\r\nAQID\r\n--outer\r\nContent-Type: message/rfc822\r\nContent-Disposition: attachment; filename=original.eml\r\n\r\nFrom: inner@example.com\r\nContent-Type: text/plain\r\n\r\nAttached message must not become outer text\r\n--outer--\r\n";
    let source = models::Message {
        id: imap_engine_core::models::MessageId::new("m:1").unwrap(),
        thread_id: imap_engine_core::models::ThreadId::new("t:1").unwrap(),
        folder_id: imap_engine_core::models::FolderId::new("inbox").unwrap(),
        flags: vec!["\\Seen".into()],
        tags: Vec::new(),
        version: "v1".into(),
        mime_base64: String::new(),
        size: u32::try_from(raw.len()).unwrap(),
        source_complete: true,
        received_at: Utc::now(),
        is_sent: false,
        draft_correlation: None,
        classification: None,
    };
    let message = parse(Uuid::from_u128(1), &source, raw).unwrap();
    assert_eq!(message.message.subject.as_deref(), Some("Outer"));
    assert!(message.message.body_text.is_none());
    assert!(
        !message
            .message
            .body_html_sanitized
            .unwrap()
            .contains("<script")
    );
    assert_eq!(message.message.attachments.len(), 2);
    assert_eq!(
        message.message.attachments[0].provider_id.as_deref(),
        Some("2")
    );
    assert_eq!(message.message.attachments[0].size_bytes, Some(3));
    assert_eq!(
        message.message.attachments[1].provider_id.as_deref(),
        Some("3")
    );
}

#[test]
fn deeply_nested_mime_is_rejected_before_recursive_descent_can_overflow() {
    let mut raw = String::from("From: sender@example.com\r\nMIME-Version: 1.0\r\n");
    for index in 0..120 {
        raw.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=level{index}\r\n\r\n--level{index}\r\n"
        ));
    }
    raw.push_str("Content-Type: text/plain\r\n\r\nbody\r\n");
    for index in (0..120).rev() {
        raw.push_str(&format!("--level{index}--\r\n"));
    }
    let source = models::Message {
        id: imap_engine_core::models::MessageId::new("m:nested").unwrap(),
        thread_id: imap_engine_core::models::ThreadId::new("t:nested").unwrap(),
        folder_id: imap_engine_core::models::FolderId::new("inbox").unwrap(),
        flags: Vec::new(),
        tags: Vec::new(),
        version: "v1".into(),
        mime_base64: String::new(),
        source_complete: true,
        size: u32::try_from(raw.len()).unwrap(),
        received_at: Utc::now(),
        is_sent: false,
        draft_correlation: None,
        classification: None,
    };
    assert!(matches!(
        parse(Uuid::from_u128(1), &source, raw.as_bytes()),
        Err(EmailApiError::Permanent { .. })
    ));
}

#[test]
fn bounce_displays_delivery_failure_and_keeps_returned_mail_only_as_attachment() {
    let raw=b"From: Mailer-Daemon <postmaster@example.net>\r\nTo: owner@example.com\r\nSubject: Delivery failed\r\nMIME-Version: 1.0\r\nContent-Type: multipart/report; report-type=delivery-status; boundary=report\r\n\r\n--report\r\nContent-Type: text/plain\r\n\r\nAddress not found: the message was not delivered.\r\n--report\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns; example.net\r\n\r\nFinal-Recipient: rfc822; gone@example.net\r\nAction: failed\r\nStatus: 5.1.1\r\n--report\r\nContent-Type: message/rfc822\r\n\r\nFrom: owner@example.com\r\nTo: gone@example.net\r\nSubject: Original\r\nContent-Type: text/plain\r\n\r\nreturned secret content\r\n--report--\r\n";
    let source = models::Message {
        id: imap_engine_core::models::MessageId::new("m:bounce").unwrap(),
        thread_id: imap_engine_core::models::ThreadId::new("t:bounce").unwrap(),
        folder_id: imap_engine_core::models::FolderId::new("inbox").unwrap(),
        flags: Vec::new(),
        tags: Vec::new(),
        version: "v1".into(),
        mime_base64: String::new(),
        source_complete: true,
        size: u32::try_from(raw.len()).unwrap(),
        received_at: Utc::now(),
        is_sent: false,
        draft_correlation: None,
        classification: None,
    };
    let message = parse(Uuid::from_u128(1), &source, raw).unwrap().message;
    assert!(
        message
            .body_text
            .as_ref()
            .unwrap()
            .contains("was not delivered")
    );
    assert!(
        !serde_json::to_string(&message)
            .unwrap()
            .contains("returned secret content")
    );
    assert_eq!(message.attachments.len(), 1);
    assert_eq!(message.attachments[0].provider_id.as_deref(), Some("3"));
}

#[test]
fn historical_import_reuses_mime_parser_and_preserves_decoded_attachments_without_active_drafts() {
    use crate::outbound::mail_import::ImportMimeParser;
    use email_core::mail_import::{ImportParser, models::ImportEntry};
    let raw = b"From: sender@example.invalid\r\nTo: owner@example.invalid\r\nSubject: Archived\r\nDate: Wed, 01 Jan 2020 10:00:00 +0000\r\nX-Mozilla-Status: 0008\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/html\r\n\r\n<p>Old mail</p><script>bad()</script>\r\n--x\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=bytes.bin\r\nContent-Transfer-Encoding: base64\r\n\r\nAAH/\r\n--x--\r\n";
    let received = chrono::DateTime::parse_from_rfc3339("2020-01-02T11:12:13.123Z")
        .unwrap()
        .to_utc();
    let entry = ImportEntry {
        key: "source-uid-1".into(),
        filename: "archive.eml".into(),
        sha256: String::new(),
        size: raw.len() as u64,
        received_at: Some(received),
        is_read: false,
        is_starred: true,
        folders: vec!["Old/Drafts".into()],
    };
    let parsed = ImportMimeParser
        .parse(Uuid::now_v7(), Uuid::now_v7(), &entry, Utc::now(), raw)
        .unwrap();
    assert_eq!(parsed.message.internal_date_ts, Some(received));
    assert!(!parsed.message.is_draft && !parsed.message.is_sent && !parsed.message.is_read);
    assert!(parsed.message.is_starred);
    assert!(parsed.message.labels.is_empty());
    assert!(
        parsed
            .message
            .body_html_sanitized
            .as_ref()
            .is_some_and(|html| !html.contains("<script"))
    );
    assert_eq!(parsed.attachments, vec![("2".into(), vec![0, 1, 255])]);
    assert!(
        parsed
            .message
            .headers_json
            .unwrap()
            .to_string()
            .contains("X-Mozilla-Status")
    );
    assert!(
        ImportMimeParser
            .parse(
                Uuid::now_v7(),
                Uuid::now_v7(),
                &entry,
                Utc::now(),
                b"arbitrary file"
            )
            .is_err()
    );
}

#[test]
fn historical_import_bounds_delimiters_before_multipart_tree_allocation() {
    use crate::outbound::mail_import::ImportMimeParser;
    use email_core::mail_import::{ImportError, ImportParser, models::ImportEntry};
    // The final closing delimiter counts too: 1023 children have exactly
    // 1024 boundary lines and 1024 MIME nodes including the root.
    for children in [1023, 1024] {
        let raw = format!(
            "Subject: bounded\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n{}--x--\r\n",
            "--x\r\nContent-Type: text/plain\r\n\r\nbody\r\n".repeat(children)
        );
        let entry = ImportEntry {
            key: "many".into(),
            filename: "many.eml".into(),
            sha256: String::new(),
            size: u64::try_from(raw.len()).unwrap(),
            received_at: None,
            is_read: false,
            is_starred: false,
            folders: Vec::new(),
        };
        let parsed = ImportMimeParser.parse(
            Uuid::now_v7(),
            Uuid::now_v7(),
            &entry,
            Utc::now(),
            raw.as_bytes(),
        );
        if children == 1023 {
            assert_eq!(
                parsed.unwrap().message.body_text.as_deref().map(str::trim),
                Some("body")
            );
        } else {
            assert!(matches!(
                parsed,
                Err(ImportError::Invalid("too many MIME boundary lines"))
            ));
        }
    }
}

#[test]
fn historical_eml_uses_header_date_unless_manifest_provides_received_date() {
    use crate::outbound::mail_import::ImportMimeParser;
    use email_core::mail_import::{ImportParser, models::ImportEntry};
    let raw = b"Date: Wed, 01 Jan 2020 10:00:00 +0000\r\nSubject: Historical\r\n\r\nbody";
    let fallback = Utc::now();
    let mut entry = ImportEntry {
        key: "date".into(),
        filename: "date.eml".into(),
        sha256: String::new(),
        size: u64::try_from(raw.len()).unwrap(),
        received_at: None,
        is_read: false,
        is_starred: false,
        folders: Vec::new(),
    };
    let parsed = ImportMimeParser
        .parse(Uuid::now_v7(), Uuid::now_v7(), &entry, fallback, raw)
        .unwrap();
    assert_eq!(
        parsed.message.internal_date_ts.unwrap().to_rfc3339(),
        "2020-01-01T10:00:00+00:00"
    );
    entry.received_at = Some(fallback);
    let parsed = ImportMimeParser
        .parse(Uuid::now_v7(), Uuid::now_v7(), &entry, fallback, raw)
        .unwrap();
    assert_eq!(parsed.message.internal_date_ts, Some(fallback));
    entry.received_at = None;
    let undated = b"Subject: Undated\r\n\r\nbody";
    entry.size = undated.len() as u64;
    let parsed = ImportMimeParser
        .parse(Uuid::now_v7(), Uuid::now_v7(), &entry, fallback, undated)
        .unwrap();
    assert_eq!(parsed.message.internal_date_ts, Some(fallback));
}

#[test]
fn historical_import_uses_the_first_header_separator_when_body_line_endings_differ() {
    use crate::outbound::mail_import::ImportMimeParser;
    use email_core::mail_import::{ImportParser, models::ImportEntry};
    let raw = format!(
        "Subject: LF archive\nContent-Type: text/plain\n\n{}\r\n\r\nlast paragraph",
        "a".repeat(260 * 1024)
    );
    let entry = ImportEntry {
        key: "mixed-line-endings".into(),
        filename: "mixed-line-endings.eml".into(),
        sha256: String::new(),
        size: u64::try_from(raw.len()).unwrap(),
        received_at: None,
        is_read: false,
        is_starred: false,
        folders: Vec::new(),
    };
    let parsed = ImportMimeParser
        .parse(
            Uuid::now_v7(),
            Uuid::now_v7(),
            &entry,
            Utc::now(),
            raw.as_bytes(),
        )
        .unwrap();
    assert_eq!(parsed.message.subject.as_deref(), Some("LF archive"));
    assert!(
        parsed
            .message
            .body_text
            .unwrap()
            .ends_with("last paragraph")
    );
}

#[test]
fn archive_part_limit_does_not_change_existing_imap_parsing() {
    use crate::outbound::mail_import::ImportMimeParser;
    use email_core::mail_import::{ImportError, ImportParser, models::ImportEntry};
    let raw = format!(
        "Subject: many parts\r\nContent-Type: multipart/mixed; boundary=x\r\n\r\n{}--x--\r\n",
        "--x\r\nContent-Type: text/plain\r\n\r\nbody\r\n".repeat(1024)
    );
    let source = models::Message {
        id: imap_engine_core::models::MessageId::new("m:many-parts").unwrap(),
        thread_id: imap_engine_core::models::ThreadId::new("t:many-parts").unwrap(),
        folder_id: imap_engine_core::models::FolderId::new("inbox").unwrap(),
        flags: Vec::new(),
        tags: Vec::new(),
        version: "v1".into(),
        mime_base64: String::new(),
        size: u32::try_from(raw.len()).unwrap(),
        source_complete: true,
        received_at: Utc::now(),
        is_sent: false,
        draft_correlation: None,
        classification: None,
    };
    let message = parse(Uuid::now_v7(), &source, raw.as_bytes()).unwrap();
    assert_eq!(message.message.subject.as_deref(), Some("many parts"));
    let entry = ImportEntry {
        key: "many-parts".into(),
        filename: "many-parts.eml".into(),
        sha256: String::new(),
        size: u64::try_from(raw.len()).unwrap(),
        received_at: None,
        is_read: false,
        is_starred: false,
        folders: Vec::new(),
    };
    assert!(matches!(
        ImportMimeParser.parse(
            Uuid::now_v7(),
            Uuid::now_v7(),
            &entry,
            Utc::now(),
            raw.as_bytes()
        ),
        Err(ImportError::Invalid("too many MIME boundary lines"))
    ));
}
