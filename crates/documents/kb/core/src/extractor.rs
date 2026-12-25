//! Synchronous clean-room text, metadata, MIME, `.eml`, and `@link` extraction.

#[cfg(test)]
mod test;

use std::io::Read as _;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use flate2::read::ZlibDecoder;
use sha2::{Digest, Sha256};

use super::models::{
    CaptureSource, CreateKbRecordCommand, EmlParsedHeaders, ExtractedPayload, KB_URI_PREFIX,
    KbError, MAX_KB_BASE64_LEN, MAX_KB_PAYLOAD_BYTES,
};

const MAX_SNIPPET_CHARS: usize = 240;
const MAX_EML_MULTIPART_DEPTH: usize = 8;
const MAX_PDF_STREAM_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_PDF_DECOMPRESSED_BYTES: usize = MAX_KB_PAYLOAD_BYTES;

/// Resolve canonical MIME content type from normalized file extension and magic bytes.
pub fn infer_mime_type(file_type: &str, bytes: &[u8]) -> String {
    if bytes.starts_with(b"%PDF-") {
        return "application/pdf".to_string();
    }
    if bytes.len() >= 8 && bytes[..8] == [137, 80, 78, 71, 13, 10, 26, 10] {
        return "image/png".to_string();
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return "image/jpeg".to_string();
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return "image/gif".to_string();
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp".to_string();
    }

    match file_type
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf".to_string(),
        "png" => "image/png".to_string(),
        "jpg" | "jpeg" => "image/jpeg".to_string(),
        "webp" => "image/webp".to_string(),
        "gif" => "image/gif".to_string(),
        "svg" => "image/svg+xml".to_string(),
        "md" | "markdown" => "text/markdown; charset=utf-8".to_string(),
        "html" | "htm" => "text/html; charset=utf-8".to_string(),
        "eml" => "message/rfc822".to_string(),
        "txt" => "text/plain; charset=utf-8".to_string(),
        "json" => "application/json".to_string(),
        "csv" => "text/csv; charset=utf-8".to_string(),
        _ => "application/octet-stream".to_string(),
    }
}

/// Extract plain text, raw bytes, MIME type, SHA-256, byte size, structured metadata,
/// and `@links` from a KB record capture command.
pub fn extract_payload(cmd: &CreateKbRecordCommand) -> Result<ExtractedPayload, KbError> {
    let raw_bytes = decode_raw_bytes(cmd)?;
    let (file_type, inferred_title) = resolve_file_type_and_title(cmd);

    let mut source_meta = serde_json::Map::new();
    let mut extracted_text = String::new();
    let mut resolved_title = inferred_title;

    match file_type.as_str() {
        "eml" => {
            let eml_raw = cmd
                .raw_eml
                .clone()
                .or_else(|| cmd.content.clone())
                .unwrap_or_else(|| String::from_utf8_lossy(&raw_bytes).into_owned());
            let parsed = parse_eml(&eml_raw, cmd);
            if resolved_title.is_empty() {
                resolved_title = parsed
                    .subject
                    .clone()
                    .unwrap_or_else(|| "forwarded-message.eml".to_string());
            }
            let mut combined = Vec::new();
            if let Some(subj) = &parsed.subject {
                combined.push(format!("Subject: {subj}"));
            }
            if let Some(from) = &parsed.from {
                combined.push(format!("From: {from}"));
            }
            if let Some(to) = &parsed.to {
                combined.push(format!("To: {to}"));
            }
            if !parsed.body_text.is_empty() {
                combined.push(parsed.body_text.clone());
            }
            extracted_text = combined.join("\n");
            if let Ok(val) = serde_json::to_value(&parsed) {
                source_meta.insert("eml".to_string(), val);
            }
        }
        "pdf" => {
            let pdf_text = extract_pdf_text(&raw_bytes, cmd.content.as_deref());
            extracted_text = pdf_text;
        }
        "png" => {
            if let Some((width, height)) = parse_png_dimensions(&raw_bytes) {
                source_meta.insert("width".to_string(), serde_json::json!(width));
                source_meta.insert("height".to_string(), serde_json::json!(height));
                extracted_text = format!(
                    "{resolved_title} png image {width}x{height} {}",
                    cmd.content.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();
            } else {
                extracted_text = cmd
                    .content
                    .as_deref()
                    .unwrap_or(&resolved_title)
                    .to_string();
            }
        }
        "jpg" | "jpeg" | "webp" | "gif" => {
            extracted_text = format!(
                "{resolved_title} {file_type} image {}",
                cmd.content.as_deref().unwrap_or("")
            )
            .trim()
            .to_string();
        }
        _ => {
            if let Some(html) = &cmd.html {
                let plain = strip_html_tags(html);
                if let Some(content) = &cmd.content {
                    extracted_text = if content.trim().is_empty() {
                        plain
                    } else {
                        format!("{content}\n{plain}")
                    };
                } else {
                    extracted_text = plain;
                }
            } else if let Some(content) = &cmd.content {
                extracted_text = content.clone();
            } else if !raw_bytes.is_empty() {
                extracted_text = String::from_utf8_lossy(&raw_bytes).into_owned();
            }
        }
    }

    if resolved_title.trim().is_empty() && cmd.document_id.is_none() {
        resolved_title = match cmd.capture_source {
            Some(CaptureSource::QuickCapture) => "quick-note.md".to_string(),
            Some(CaptureSource::WebClipper) => "clipped-page.md".to_string(),
            Some(CaptureSource::MailForward) => "forwarded-email.eml".to_string(),
            _ if file_type.is_empty() => "untitled".to_string(),
            _ => format!("untitled.{file_type}"),
        };
    }

    if let Some(url) = &cmd.source_url {
        source_meta.insert("sourceUrl".to_string(), serde_json::json!(url));
    }

    let persisted_bytes: Vec<u8> = if !raw_bytes.is_empty() {
        raw_bytes
    } else if cmd.document_id.is_none() && !extracted_text.is_empty() {
        extracted_text.as_bytes().to_vec()
    } else {
        Vec::new()
    };

    let digest_input: &[u8] = if !persisted_bytes.is_empty() {
        &persisted_bytes
    } else {
        extracted_text.as_bytes()
    };
    let byte_size = digest_input.len() as i64;
    let content_sha256 = sha256_hex(digest_input);
    let mime_type = infer_mime_type(&file_type, &persisted_bytes);
    source_meta.insert("mimeType".to_string(), serde_json::json!(&mime_type));
    let snippet = build_snippet(&extracted_text);

    // Extract mentions from raw inputs before HTML stripping removes `<m-document-mention>` tags.
    let mut mentioned_document_ids = Vec::new();
    for src in [
        cmd.html.as_deref(),
        cmd.content.as_deref(),
        cmd.raw_eml.as_deref(),
        Some(extracted_text.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        for id in extract_document_mentions(src) {
            if !mentioned_document_ids.contains(&id) {
                mentioned_document_ids.push(id);
            }
        }
    }

    Ok(ExtractedPayload {
        name: resolved_title,
        file_type,
        mime_type,
        raw_bytes: persisted_bytes,
        content_location: None,
        uploaded: false,
        extracted_text,
        snippet,
        content_sha256,
        byte_size,
        source_meta: serde_json::Value::Object(source_meta),
        mentioned_document_ids,
    })
}

fn validate_text_payload_limits(cmd: &CreateKbRecordCommand) -> Result<(), KbError> {
    for (field, value) in [
        ("rawEml", cmd.raw_eml.as_deref()),
        ("content", cmd.content.as_deref()),
        ("html", cmd.html.as_deref()),
    ] {
        if let Some(s) = value
            && s.len() > MAX_KB_PAYLOAD_BYTES
        {
            return Err(KbError::BadRequest(format!(
                "{field} exceeds {MAX_KB_PAYLOAD_BYTES} bytes limit"
            )));
        }
    }
    Ok(())
}

fn decode_raw_bytes(cmd: &CreateKbRecordCommand) -> Result<Vec<u8>, KbError> {
    validate_text_payload_limits(cmd)?;

    if let Some(b64) = &cmd.content_base64 {
        if b64.len() > MAX_KB_BASE64_LEN {
            return Err(KbError::BadRequest(format!(
                "contentBase64 exceeds {MAX_KB_BASE64_LEN} chars limit"
            )));
        }
        let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
        let decoded = BASE64_STANDARD
            .decode(cleaned.as_bytes())
            .map_err(|err| KbError::BadRequest(format!("invalid contentBase64: {err}")))?;
        if decoded.len() > MAX_KB_PAYLOAD_BYTES {
            return Err(KbError::BadRequest(format!(
                "decoded payload exceeds {MAX_KB_PAYLOAD_BYTES} bytes limit"
            )));
        }
        return Ok(decoded);
    }
    if let Some(raw_eml) = &cmd.raw_eml {
        return Ok(raw_eml.as_bytes().to_vec());
    }
    // A wrapped document keeps its own content: text sent with it only feeds search.
    if cmd.document_id.is_some() {
        return Ok(Vec::new());
    }
    if let Some(content) = &cmd.content {
        return Ok(content.as_bytes().to_vec());
    }
    if let Some(html) = &cmd.html {
        return Ok(html.as_bytes().to_vec());
    }
    Ok(Vec::new())
}

fn resolve_file_type_and_title(cmd: &CreateKbRecordCommand) -> (String, String) {
    let raw_title = cmd
        .file_name
        .as_deref()
        .or(cmd.title.as_deref())
        .or(cmd.subject.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();

    let inferred_ext = raw_title
        .rsplit_once('.')
        .map(|(_, ext)| ext.trim().to_ascii_lowercase())
        .filter(|ext| !ext.is_empty() && ext.len() <= 16)
        .map(|ext| match ext.as_str() {
            "markdown" => "md".to_string(),
            "htm" => "html".to_string(),
            _ => ext,
        });

    let explicit_ft = cmd
        .file_type
        .as_deref()
        .map(|ft| ft.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|ft| !ft.is_empty())
        .map(|ft| match ft.as_str() {
            "markdown" => "md".to_string(),
            "htm" => "html".to_string(),
            _ => ft,
        });

    let file_type = if let Some(ft) = explicit_ft {
        ft
    } else if cmd.raw_eml.is_some()
        || matches!(cmd.capture_source, Some(CaptureSource::MailForward))
    {
        "eml".to_string()
    } else if let Some(ext) = inferred_ext {
        ext
    } else {
        "md".to_string()
    };

    (file_type, raw_title)
}

/// Parse an RFC 5322 `.eml` message into structured headers and plain/HTML body.
pub fn parse_eml(raw: &str, cmd: &CreateKbRecordCommand) -> EmlParsedHeaders {
    let normalized = raw.replace("\r\n", "\n");
    let (header_block, body_block) = match normalized.split_once("\n\n") {
        Some((h, b)) => (h, b),
        None => ("", normalized.as_str()),
    };

    // Unfold RFC 5322 folded headers (continuation lines starting with space/tab).
    let mut unfolded_lines: Vec<String> = Vec::new();
    for line in header_block.lines() {
        if (line.starts_with(' ') || line.starts_with('\t')) && !unfolded_lines.is_empty() {
            if let Some(last) = unfolded_lines.last_mut() {
                last.push(' ');
                last.push_str(line.trim());
            }
        } else {
            unfolded_lines.push(line.to_string());
        }
    }

    let mut subject = cmd.subject.clone();
    let mut from = cmd.from.clone();
    let mut to = cmd.to.clone();
    let mut date = None;
    let mut message_id = None;
    let mut content_type = String::new();
    let mut transfer_encoding = String::new();

    for line in unfolded_lines {
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let key_lower = key.trim().to_ascii_lowercase();
        let val_trimmed = val.trim().to_string();
        if val_trimmed.is_empty() {
            continue;
        }
        match key_lower.as_str() {
            "subject" => subject = Some(val_trimmed),
            "from" => from = Some(val_trimmed),
            "to" => to = Some(val_trimmed),
            "date" => date = Some(val_trimmed),
            "message-id" => message_id = Some(val_trimmed),
            "content-type" => content_type = val_trimmed,
            "content-transfer-encoding" => transfer_encoding = val_trimmed.to_ascii_lowercase(),
            _ => {}
        }
    }

    let (body_text, body_html) = extract_eml_body(body_block, &content_type, &transfer_encoding, 0);
    let final_body = if body_text.trim().is_empty() {
        cmd.content.clone().unwrap_or_default()
    } else {
        body_text
    };

    EmlParsedHeaders {
        subject,
        from,
        to,
        date,
        message_id,
        body_text: final_body,
        body_html,
    }
}

fn extract_eml_body(
    body_block: &str,
    content_type: &str,
    transfer_encoding: &str,
    depth: usize,
) -> (String, Option<String>) {
    if depth < MAX_EML_MULTIPART_DEPTH
        && let Some(boundary) = extract_boundary(content_type)
    {
        let marker = format!("--{boundary}");
        let mut plain_part: Option<String> = None;
        let mut html_part: Option<String> = None;

        for part in body_block.split(&marker) {
            let trimmed = part.trim_start_matches(['\r', '\n']);
            if trimmed.is_empty() || trimmed.starts_with("--") {
                continue;
            }
            let Some((p_headers, p_body)) = trimmed.split_once("\n\n") else {
                continue;
            };
            let mut unfolded = Vec::<String>::new();
            for line in p_headers.lines() {
                if (line.starts_with(' ') || line.starts_with('\t')) && !unfolded.is_empty() {
                    if let Some(last) = unfolded.last_mut() {
                        last.push(' ');
                        last.push_str(line.trim());
                    }
                } else {
                    unfolded.push(line.to_string());
                }
            }
            let mut p_ct = String::new();
            let mut p_enc = String::new();
            for line in unfolded {
                if let Some((k, v)) = line.split_once(':') {
                    match k.trim().to_ascii_lowercase().as_str() {
                        "content-type" => p_ct = v.trim().to_string(),
                        "content-transfer-encoding" => p_enc = v.trim().to_ascii_lowercase(),
                        _ => {}
                    }
                }
            }
            let p_ct_lower = p_ct.to_ascii_lowercase();
            if p_ct_lower.contains("multipart/") {
                let (nested_plain, nested_html) =
                    extract_eml_body(p_body.trim_end(), &p_ct, &p_enc, depth + 1);
                if plain_part.is_none() && !nested_plain.trim().is_empty() {
                    plain_part = Some(nested_plain);
                }
                if html_part.is_none() && nested_html.is_some() {
                    html_part = nested_html;
                }
            } else {
                let decoded = decode_part_body(p_body.trim_end(), &p_enc);
                if p_ct_lower.contains("text/plain") && plain_part.is_none() {
                    plain_part = Some(decoded);
                } else if p_ct_lower.contains("text/html") && html_part.is_none() {
                    html_part = Some(decoded);
                }
            }
        }

        let plain = match (plain_part, &html_part) {
            (Some(p), _) => p,
            (None, Some(h)) => strip_html_tags(h),
            (None, None) => body_block.trim().to_string(),
        };
        return (plain, html_part);
    }

    let decoded = decode_part_body(body_block.trim(), transfer_encoding);
    if content_type.to_ascii_lowercase().contains("text/html") {
        (strip_html_tags(&decoded), Some(decoded))
    } else {
        (decoded, None)
    }
}

fn extract_boundary(content_type: &str) -> Option<String> {
    for part in content_type.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("boundary")
        {
            let boundary = v.trim().trim_matches('"').trim();
            if !boundary.is_empty() {
                return Some(boundary.to_string());
            }
        }
    }
    None
}

fn decode_part_body(body: &str, transfer_encoding: &str) -> String {
    match transfer_encoding {
        "base64" => {
            let cleaned: String = body.chars().filter(|c| !c.is_whitespace()).collect();
            BASE64_STANDARD
                .decode(cleaned.as_bytes())
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_else(|_| body.to_string())
        }
        "quoted-printable" => decode_quoted_printable(body),
        _ => body.to_string(),
    }
}

fn decode_quoted_printable(input: &str) -> String {
    let cleaned = input.replace("=\n", "");
    let bytes = cleaned.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'='
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn extract_pdf_paren_literals(text: &str, literals: &mut Vec<String>) {
    let mut in_paren = false;
    let mut escaped = false;
    let mut current = String::new();

    for ch in text.chars() {
        if !in_paren {
            if ch == '(' {
                in_paren = true;
                current.clear();
            }
            continue;
        }
        if escaped {
            match ch {
                'n' => current.push('\n'),
                'r' => current.push('\r'),
                't' => current.push('\t'),
                other => current.push(other),
            }
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            ')' => {
                in_paren = false;
                let trimmed = current.trim();
                if trimmed.len() >= 2 && trimmed.chars().any(char::is_alphanumeric) {
                    literals.push(trimmed.to_string());
                }
            }
            other if !other.is_control() || other == ' ' => current.push(other),
            _ => {}
        }
    }
}

fn decompress_flate_pdf_streams(bytes: &[u8]) -> Vec<String> {
    let mut outputs = Vec::new();
    let mut total_decompressed = 0usize;
    let mut pos = 0usize;
    while total_decompressed < MAX_TOTAL_PDF_DECOMPRESSED_BYTES
        && let Some(rel) = bytes[pos..].windows(6).position(|w| w == b"stream")
    {
        let mut s = pos + rel + 6;
        if bytes.get(s) == Some(&b'\r') {
            s += 1;
        }
        if bytes.get(s) == Some(&b'\n') {
            s += 1;
        }
        let Some(end_rel) = bytes[s..].windows(9).position(|w| w == b"endstream") else {
            break;
        };
        let raw_stream = &bytes[s..s + end_rel];
        let trimmed_stream = raw_stream.strip_suffix(b"\n").unwrap_or(raw_stream);
        let trimmed_stream = trimmed_stream.strip_suffix(b"\r").unwrap_or(trimmed_stream);
        let remaining = (MAX_TOTAL_PDF_DECOMPRESSED_BYTES - total_decompressed) as u64;
        let cap = remaining.min(MAX_PDF_STREAM_BYTES);
        let mut decoder = ZlibDecoder::new(trimmed_stream).take(cap);
        let mut decoded = Vec::new();
        if decoder.read_to_end(&mut decoded).is_ok() && !decoded.is_empty() {
            total_decompressed = total_decompressed.saturating_add(decoded.len());
            outputs.push(String::from_utf8_lossy(&decoded).into_owned());
        }
        pos = s + end_rel + 9;
    }
    outputs
}

/// Extract readable literal strings from uncompressed or `FlateDecode`-compressed PDF
/// content streams, falling back to printable ASCII/UTF-8 runs plus explicit override content.
pub fn extract_pdf_text(bytes: &[u8], explicit_content: Option<&str>) -> String {
    if let Some(explicit) = explicit_content
        && !explicit.trim().is_empty()
    {
        return explicit.trim().to_string();
    }

    let mut literals = Vec::new();
    for decompressed in decompress_flate_pdf_streams(bytes) {
        extract_pdf_paren_literals(&decompressed, &mut literals);
    }

    let lossy = String::from_utf8_lossy(bytes);
    if literals.is_empty() {
        extract_pdf_paren_literals(&lossy, &mut literals);
    }

    if !literals.is_empty() {
        return literals.join(" ");
    }

    // Fallback for plain UTF-8 stub PDFs in tests or uncompressed streams.
    lossy
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with('%')
                && !line.starts_with("<<")
                && !line.ends_with("obj")
                && !matches!(
                    *line,
                    "endobj" | "stream" | "endstream" | "xref" | "trailer"
                )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parse PNG width and height from the IHDR chunk (`bytes[16..24]`).
pub fn parse_png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.len() < 24 || bytes[..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((width, height))
}

/// Strip HTML tags and collapse whitespace cleanly for Web Clipper & `.eml` HTML bodies.
pub fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut last_space = true;

    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            '>' => in_tag = false,
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            c => {
                out.push(c);
                last_space = false;
            }
        }
    }

    out.trim()
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// Extract referenced document IDs from `<m-document-mention id="...">` tags
/// and canonical `rox://kb/<id>` tokens in text.
pub fn extract_document_mentions(text: &str) -> Vec<String> {
    let mut ids = Vec::new();

    // Scan `<m-document-mention ... id="...">`
    let mut search_from = 0;
    while let Some(rel) = text[search_from..].find("<m-document-mention") {
        let start = search_from + rel;
        let Some(end_rel) = text[start..].find('>') else {
            break;
        };
        let tag = &text[start..start + end_rel];
        if let Some(id_attr) = tag.find("id=\"") {
            let val_start = id_attr + 4;
            if let Some(val_end) = tag[val_start..].find('"') {
                let id = tag[val_start..val_start + val_end].trim();
                if !id.is_empty() && !ids.iter().any(|existing| existing == id) {
                    ids.push(id.to_string());
                }
            }
        }
        search_from = start + end_rel + 1;
    }

    // Scan `rox://kb/<id>` tokens
    let mut uri_from = 0;
    while let Some(rel) = text[uri_from..].find(KB_URI_PREFIX) {
        let start = uri_from + rel + KB_URI_PREFIX.len();
        let end = text[start..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .map_or(text.len(), |offset| start + offset);
        let id = text[start..end].trim();
        if !id.is_empty() && !ids.iter().any(|existing| existing == id) {
            ids.push(id.to_string());
        }
        uri_from = end;
    }

    ids
}

/// Build a single-line snippet for list rows and search results.
pub fn build_snippet(text: &str) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let prefix: String = chars.by_ref().take(MAX_SNIPPET_CHARS).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

/// Compute lowercase SHA-256 hex digest.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}
