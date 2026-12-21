//! Shared domain models, errors, text normalization, and SHA-256 content hashing
//! for multi-source Knowledge Base capture.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// External or local provenance kind for a captured knowledge item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureSourceKind {
    /// Readable web page extracted via Web Clipper.
    WebClipper,
    /// RSS 2.0 or Atom 1.0 feed entry.
    RssAtom,
    /// X / Twitter post normalized from FxEmbed JSON.
    XTwitter,
    /// YouTube video metadata and timed-text transcript.
    YouTube,
    /// arXiv paper metadata and abstract from the Atom API.
    Arxiv,
    /// Reddit submission and top comments.
    Reddit,
    /// Telegram channel or export message/thread.
    Telegram,
    /// External local filesystem file indexed in place.
    LocalIndex,
}

impl CaptureSourceKind {
    /// Canonical lowercase snake_case label for storage and tagging.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WebClipper => "web_clipper",
            Self::RssAtom => "rss_atom",
            Self::XTwitter => "x_twitter",
            Self::YouTube => "youtube",
            Self::Arxiv => "arxiv",
            Self::Reddit => "reddit",
            Self::Telegram => "telegram",
            Self::LocalIndex => "local_index",
        }
    }
}

/// Normalized, content-hash-deduplicated Knowledge Base capture item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedKnowledgeItem {
    /// Capture connector kind.
    pub source_kind: CaptureSourceKind,
    /// Stable upstream identifier (GUID, post ID, video ID, arXiv ID, or relative path).
    pub external_id: String,
    /// Canonical URL or URI for the captured resource.
    pub canonical_url: String,
    /// Human-readable title.
    pub title: String,
    /// Optional author or channel name.
    pub author: Option<String>,
    /// Optional publication timestamp string (ISO-8601 or RFC 2822).
    pub published_at: Option<String>,
    /// Normalized lowercase tags.
    pub tags: Vec<String>,
    /// Clean Markdown body ready for Knowledge Base indexing.
    pub markdown_body: String,
    /// Lowercase hex SHA-256 digest of the normalized Markdown body.
    pub content_sha256: String,
}

impl CapturedKnowledgeItem {
    /// Construct a normalized [`CapturedKnowledgeItem`] and compute `content_sha256`.
    pub fn new(
        source_kind: CaptureSourceKind,
        external_id: impl Into<String>,
        canonical_url: impl Into<String>,
        title: impl Into<String>,
        author: Option<String>,
        published_at: Option<String>,
        tags: impl IntoIterator<Item = impl AsRef<str>>,
        markdown_body: impl Into<String>,
    ) -> Self {
        let normalized_body = normalize_markdown(&markdown_body.into());
        let content_sha256 = sha256_hex(normalized_body.as_bytes());
        let normalized_title = collapse_whitespace(&title.into());
        let clean_author = author
            .map(|value| collapse_whitespace(&value))
            .filter(|value| !value.is_empty());
        let clean_published = published_at
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());

        Self {
            source_kind,
            external_id: external_id.into().trim().to_string(),
            canonical_url: canonical_url.into().trim().to_string(),
            title: if normalized_title.is_empty() {
                "Untitled capture".to_string()
            } else {
                normalized_title
            },
            author: clean_author,
            published_at: clean_published,
            tags: normalize_tags(tags),
            markdown_body: normalized_body,
            content_sha256,
        }
    }
}

/// Readable article output produced by the Web Clipper HTML extractor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClippedArticle {
    /// Clean article title.
    pub title: String,
    /// Canonical public URL of the clipped page.
    pub canonical_url: String,
    /// Optional article author.
    pub author: Option<String>,
    /// Optional article published timestamp.
    pub published_at: Option<String>,
    /// Deduplicated public `http(s)` outbound links discovered in the article body.
    pub outbound_links: Vec<String>,
    /// Clean Markdown representation of the readable article content.
    pub markdown_body: String,
    /// Plain-text representation stripped of markup and page chrome.
    pub plain_text: String,
    /// Lowercase hex SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
}

impl ClippedArticle {
    /// Convert this clipped article into a [`CapturedKnowledgeItem`].
    pub fn into_captured_item(self) -> CapturedKnowledgeItem {
        CapturedKnowledgeItem {
            source_kind: CaptureSourceKind::WebClipper,
            external_id: self.canonical_url.clone(),
            canonical_url: self.canonical_url,
            title: self.title,
            author: self.author,
            published_at: self.published_at,
            tags: vec!["web-clip".to_string()],
            markdown_body: self.markdown_body,
            content_sha256: self.content_sha256,
        }
    }
}

/// Errors produced by Web Clipper, multi-source connectors, SSRF checks, or local folder indexing.
#[derive(Debug, Error)]
pub enum KbCaptureError {
    /// Input URL failed syntax or host validation.
    #[error("invalid capture URL: {0}")]
    InvalidUrl(String),
    /// Input URL used a non-HTTP(S) scheme.
    #[error("unsupported URL scheme `{0}`; only http and https are permitted")]
    InvalidScheme(String),
    /// Target host or resolved IP is private, loopback, link-local, or otherwise blocked.
    #[error("blocked non-public capture endpoint: {0}")]
    BlockedEndpoint(String),
    /// Upstream payload could not be parsed or missed required fields.
    #[error("capture payload parse error: {0}")]
    Parse(String),
    /// Payload exceeded the configured byte size cap.
    #[error("capture payload of {actual} bytes exceeds limit of {max} bytes")]
    PayloadTooLarge {
        /// Actual byte length observed.
        actual: u64,
        /// Configured maximum byte length.
        max: u64,
    },
    /// Upstream HTTP fetch failed.
    #[error("upstream capture HTTP error: {0}")]
    Http(String),
    /// Filesystem I/O failed during local folder indexing.
    #[error("local index I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Compute lowercase hexadecimal SHA-256 over `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Deduplicate captured knowledge items by `content_sha256`, preserving first-seen order.
pub fn deduplicate_captured_items(
    items: impl IntoIterator<Item = CapturedKnowledgeItem>,
) -> Vec<CapturedKnowledgeItem> {
    let mut seen_hashes = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen_hashes.insert(item.content_sha256.clone()) {
            out.push(item);
        }
    }
    out
}

/// Normalize, trim, lowercase, and deduplicate tag names while preserving order.
pub fn normalize_tags(tags: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let cleaned = raw
            .as_ref()
            .trim()
            .trim_start_matches('#')
            .trim()
            .to_ascii_lowercase();
        if !cleaned.is_empty() && seen.insert(cleaned.clone()) {
            out.push(cleaned);
        }
    }
    out
}

/// Collapse runs of ASCII/Unicode whitespace into single spaces and trim ends.
pub fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalize line endings and collapse runs of 3+ blank lines in Markdown output.
pub fn normalize_markdown(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines_out = Vec::new();
    let mut blank_run = 0usize;
    for line in normalized.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                lines_out.push("");
            }
        } else {
            blank_run = 0;
            lines_out.push(trimmed_end);
        }
    }
    lines_out.join("\n").trim().to_string()
}

/// Decode common named and numeric HTML/XML character entities without requiring a full DOM parser.
pub fn decode_basic_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';')
            && semi_idx <= 12
        {
            let entity = &after_amp[..semi_idx];
            if let Some(decoded) = resolve_entity(entity) {
                out.push(decoded);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn resolve_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" | "#39" => Some('\''),
        "nbsp" => Some(' '),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
    }
}

/// Lightweight HTML-to-readable-text stripper that drops `<script>` and `<style>` blocks.
///
/// Available even when `default-features = false` (such as inside the Tauri desktop local indexer).
pub fn strip_html_to_text(html: &str) -> String {
    let mut cleaned = strip_tag_block_case_insensitive(html, "script");
    cleaned = strip_tag_block_case_insensitive(&cleaned, "style");
    cleaned = strip_tag_block_case_insensitive(&cleaned, "noscript");

    let mut out = String::with_capacity(cleaned.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in cleaned.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag_name = tag_buf
                    .trim()
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    tag_name.as_str(),
                    "p" | "div"
                        | "br"
                        | "li"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "blockquote"
                        | "section"
                        | "article"
                ) {
                    out.push('\n');
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else {
            out.push(ch);
        }
    }

    let decoded = decode_basic_html_entities(&out);
    let mut lines = Vec::new();
    for line in decoded.lines() {
        let collapsed = collapse_whitespace(line);
        if !collapsed.is_empty() {
            lines.push(collapsed);
        }
    }
    lines.join("\n")
}

fn strip_tag_block_case_insensitive(input: &str, tag: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while let Some(rel_start) = lower[cursor..].find(&open_pat) {
        let start = cursor + rel_start;
        let next_char = lower.as_bytes().get(start + open_pat.len()).copied();
        let is_boundary = matches!(next_char, Some(b'>' | b' ' | b'\t' | b'\n' | b'\r' | b'/'));
        if !is_boundary {
            out.push_str(&input[cursor..start + open_pat.len()]);
            cursor = start + open_pat.len();
            continue;
        }
        out.push_str(&input[cursor..start]);
        if let Some(rel_end) = lower[start..].find(&close_pat) {
            cursor = start + rel_end + close_pat.len();
        } else {
            cursor = input.len();
            break;
        }
    }
    out.push_str(&input[cursor..]);
    out
}
