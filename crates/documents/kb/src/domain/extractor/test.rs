use super::*;
use crate::domain::models::{CaptureSource, CreateKbRecordCommand};

#[test]
fn extracts_rfc5322_eml_headers_and_body_and_mentions() {
    let raw_eml = "\
From: sender@example.com\r\n\
To: team@example.com\r\n\
Subject: Quarterly Vector Index Notes\r\n\
Date: Fri, 12 Dec 2026 10:00:00 +0000\r\n\
Message-ID: <msg-123@example.com>\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Please review rox://kb/01950000-0000-7000-8000-000000000001 and <m-document-mention id=\"01950000-0000-7000-8000-000000000002\"></m-document-mention>.\r\n";

    let cmd = CreateKbRecordCommand {
        document_id: None,
        title: None,
        file_name: Some("notes.eml".to_string()),
        file_type: None,
        content: None,
        html: None,
        content_base64: None,
        raw_eml: Some(raw_eml.to_string()),
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::MailForward),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
    };

    let extracted = extract_payload(&cmd).expect("eml should extract");
    assert_eq!(extracted.file_type, "eml");
    assert_eq!(extracted.name, "notes.eml");
    assert!(
        extracted
            .extracted_text
            .contains("Quarterly Vector Index Notes")
    );
    assert!(extracted.extracted_text.contains("sender@example.com"));
    assert_eq!(
        extracted.mentioned_document_ids,
        vec![
            "01950000-0000-7000-8000-000000000002",
            "01950000-0000-7000-8000-000000000001"
        ]
    );
    let eml = extracted
        .source_meta
        .get("eml")
        .expect("eml metadata should exist");
    assert_eq!(eml["subject"], "Quarterly Vector Index Notes");
    assert_eq!(eml["from"], "sender@example.com");
}

#[test]
fn extracts_pdf_literal_text_and_png_dimensions() {
    let minimal_pdf = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\nBT (Vector Search Benchmark) Tj ET\n%%EOF";
    let pdf_cmd = CreateKbRecordCommand {
        document_id: None,
        title: Some("paper.pdf".to_string()),
        file_name: None,
        file_type: Some("pdf".to_string()),
        content: None,
        html: None,
        content_base64: Some(BASE64_STANDARD.encode(minimal_pdf)),
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::DragDrop),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
    };
    let extracted_pdf = extract_payload(&pdf_cmd).expect("pdf should extract");
    assert_eq!(extracted_pdf.file_type, "pdf");
    assert!(
        extracted_pdf
            .extracted_text
            .contains("Vector Search Benchmark")
    );

    let mut png_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    png_bytes.extend_from_slice(b"IHDR");
    png_bytes.extend_from_slice(&1280u32.to_be_bytes());
    png_bytes.extend_from_slice(&720u32.to_be_bytes());
    let png_cmd = CreateKbRecordCommand {
        document_id: None,
        title: Some("diagram.png".to_string()),
        file_name: None,
        file_type: Some("png".to_string()),
        content: None,
        html: None,
        content_base64: Some(BASE64_STANDARD.encode(&png_bytes)),
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::DragDrop),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
    };
    let extracted_png = extract_payload(&png_cmd).expect("png should extract");
    assert_eq!(extracted_png.source_meta["width"], 1280);
    assert_eq!(extracted_png.source_meta["height"], 720);
}

#[test]
fn strips_html_for_web_clipper_and_rejects_legacy_uris() {
    let cmd = CreateKbRecordCommand {
        document_id: None,
        title: Some("Clipped Article".to_string()),
        file_name: None,
        file_type: Some("md".to_string()),
        content: None,
        html: Some("<h1>Clean Room</h1><p>HNSW &amp; GIN</p>".to_string()),
        content_base64: None,
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: Some("https://example.com/article".to_string()),
        capture_source: Some(CaptureSource::WebClipper),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
    };
    let extracted = extract_payload(&cmd).expect("html should extract");
    assert_eq!(extracted.extracted_text, "Clean Room HNSW & GIN");
    assert_eq!(
        crate::domain::models::parse_kb_record_id("rox://kb/abc-123").unwrap(),
        "abc-123"
    );
    assert!(crate::domain::models::parse_kb_record_id("x-devonthink-item://abc").is_err());
    assert!(crate::domain::models::parse_kb_record_id("x-rox://kb/abc").is_err());
}
