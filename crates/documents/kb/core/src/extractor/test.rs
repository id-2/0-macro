use super::*;
use crate::models::{CaptureSource, CreateKbRecordCommand};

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
        source_object_id: None,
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
        source_object_id: None,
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
        source_object_id: None,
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
        source_object_id: None,
    };
    let extracted = extract_payload(&cmd).expect("html should extract");
    assert_eq!(extracted.extracted_text, "Clean Room HNSW & GIN");
    assert_eq!(
        crate::models::parse_kb_record_id("rox://kb/abc-123").unwrap(),
        "abc-123"
    );
    assert!(crate::models::parse_kb_record_id("x-devonthink-item://abc").is_err());
    assert!(crate::models::parse_kb_record_id("x-rox://kb/abc").is_err());
}

#[test]
fn handles_nested_multipart_eml_mentions_in_html_entities_and_compressed_pdf() {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write as _;

    // 1. Nested multipart/mixed wrapping multipart/alternative (#14)
    let nested_eml = "\
From: sender@example.com\r\n\
Subject: Nested MIME Test\r\n\
Content-Type: multipart/mixed; boundary=\"outer\"\r\n\
\r\n\
--outer\r\n\
Content-Type: multipart/alternative; boundary=\"inner\"\r\n\
\r\n\
--inner\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Nested plain text body.\r\n\
--inner\r\n\
Content-Type: text/html; charset=utf-8\r\n\
\r\n\
<p>Nested HTML body</p>\r\n\
--inner--\r\n\
--outer--\r\n";

    let eml_cmd = CreateKbRecordCommand {
        document_id: None,
        title: None,
        file_name: None,
        file_type: Some("eml".into()),
        content: None,
        html: None,
        content_base64: None,
        raw_eml: Some(nested_eml.into()),
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::MailForward),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
        source_object_id: None,
    };
    let eml_out = extract_payload(&eml_cmd).expect("nested multipart eml");
    assert!(eml_out.extracted_text.contains("Nested plain text body."));
    assert!(!eml_out.extracted_text.contains("--inner"));

    // 2. Mentions in HTML extracted before tag stripping (#58) + single-pass &amp;lt; (#57)
    let html_cmd = CreateKbRecordCommand {
        document_id: None,
        title: None,
        file_name: None,
        file_type: Some("".into()),
        content: None,
        html: Some(
            "<p>See <m-document-mention id=\"doc-mentioned\"></m-document-mention> and &amp;lt;tag&amp;gt;</p>"
                .into(),
        ),
        content_base64: None,
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::Upload),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
        source_object_id: None,
    };
    let html_out = extract_payload(&html_cmd).expect("html extraction");
    assert_eq!(html_out.mentioned_document_ids, vec!["doc-mentioned"]);
    assert!(html_out.extracted_text.contains("&lt;tag&gt;"));
    assert!(!html_out.name.ends_with('.'));

    // 3. Compressed PDF FlateDecode stream (#93)
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(b"BT (Compressed PDF Payload Text) Tj ET")
        .unwrap();
    let compressed = encoder.finish().unwrap();
    let mut pdf_bytes = b"%PDF-1.4\n1 0 obj\n<< /Filter /FlateDecode >>\nstream\n".to_vec();
    pdf_bytes.extend_from_slice(&compressed);
    pdf_bytes.extend_from_slice(b"\nendstream\nendobj\n%%EOF");
    let pdf_out = extract_pdf_text(&pdf_bytes, None);
    assert!(pdf_out.contains("Compressed PDF Payload Text"));

    // 4. Empty title preserved when wrapping existing document_id (#56)
    let wrap_cmd = CreateKbRecordCommand {
        document_id: Some("existing-doc-1".into()),
        title: None,
        file_name: None,
        file_type: None,
        content: Some("extra notes".into()),
        html: None,
        content_base64: None,
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::Upload),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
        source_object_id: None,
    };
    let wrap_out = extract_payload(&wrap_cmd).expect("wrap extract");
    assert_eq!(wrap_out.name, "");
    // The text is searchable but never stored over the document's own content.
    assert_eq!(wrap_out.extracted_text, "extra notes");
    assert!(wrap_out.raw_bytes.is_empty());
}

#[test]
fn enforces_payload_field_and_pdf_decompression_bounds() {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write as _;

    // Oversized base64 reports MAX_KB_BASE64_LEN in chars
    let too_long_b64 = "A".repeat(crate::models::MAX_KB_BASE64_LEN + 1);
    let b64_err = extract_payload(&CreateKbRecordCommand {
        document_id: None,
        title: None,
        file_name: None,
        file_type: Some("txt".into()),
        content: None,
        html: None,
        content_base64: Some(too_long_b64),
        raw_eml: None,
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::Upload),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
        source_object_id: None,
    })
    .expect_err("oversized contentBase64 must fail");
    assert!(
        b64_err
            .to_string()
            .contains(&crate::models::MAX_KB_BASE64_LEN.to_string())
    );
    assert!(b64_err.to_string().contains("chars limit"));

    // Conflicting oversized raw_eml cannot bypass validation when content_base64 is valid
    let oversized_eml = "x".repeat(crate::models::MAX_KB_PAYLOAD_BYTES + 1);
    let mixed_err = extract_payload(&CreateKbRecordCommand {
        document_id: None,
        title: None,
        file_name: Some("msg.eml".into()),
        file_type: Some("eml".into()),
        content: None,
        html: None,
        content_base64: Some("aGVsbG8=".into()),
        raw_eml: Some(oversized_eml),
        subject: None,
        from: None,
        to: None,
        source_url: None,
        capture_source: Some(CaptureSource::Upload),
        database_id: None,
        group_id: None,
        tags: vec![],
        embedding: None,
        source_object_id: None,
    })
    .expect_err("oversized rawEml alongside valid contentBase64 must fail");
    assert!(mixed_err.to_string().contains("rawEml exceeds"));

    // Multi-stream FlateDecode PDF is bounded by MAX_TOTAL_PDF_DECOMPRESSED_BYTES across all streams
    let chunk = format!("BT ({}) Tj ET", "a".repeat(3 * 1024 * 1024));
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(chunk.as_bytes()).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut multi_stream_pdf = b"%PDF-1.4\n".to_vec();
    for i in 0..6 {
        multi_stream_pdf.extend_from_slice(
            format!("{i} 0 obj\n<< /Filter /FlateDecode >>\nstream\n").as_bytes(),
        );
        multi_stream_pdf.extend_from_slice(&compressed);
        multi_stream_pdf.extend_from_slice(b"\nendstream\nendobj\n");
    }
    multi_stream_pdf.extend_from_slice(b"%%EOF");
    let pdf_text = extract_pdf_text(&multi_stream_pdf, None);
    assert!(pdf_text.len() >= 3 * 3 * 1024 * 1024);
    assert!(pdf_text.len() <= crate::models::MAX_KB_PAYLOAD_BYTES);
}
