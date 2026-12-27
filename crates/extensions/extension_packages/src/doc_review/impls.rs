use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.doc-review";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolListComments", "toolResolveComment", "toolExportReview"];

pub const MAX_COMMENT_BODY_BYTES: usize = 8_192;
pub const MAX_IMPORT_BYTES: usize = 131_072;
pub const MAX_IMPORT_COMMENTS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocFormat {
    Md,
    Pdf,
    Docx,
    Pptx,
    Xlsx,
    Html,
}

impl DocFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Md => "md",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Pptx => "pptx",
            Self::Xlsx => "xlsx",
            Self::Html => "html",
        }
    }

    pub fn detect(name_or_id: &str) -> Self {
        let lower = name_or_id.to_ascii_lowercase();
        if let Some((_, ext)) = lower.rsplit_once('.') {
            return match ext {
                "pdf" => Self::Pdf,
                "docx" => Self::Docx,
                "pptx" => Self::Pptx,
                "xlsx" => Self::Xlsx,
                "html" | "htm" => Self::Html,
                _ => Self::Md,
            };
        }
        Self::Md
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommentStatus {
    Open,
    Resolved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ReviewAnchor {
    #[serde(rename_all = "camelCase")]
    Line {
        line_start: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line_end: Option<u32>,
    },
    Page {
        page: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excerpt: Option<String>,
    },
    Slide {
        slide: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excerpt: Option<String>,
    },
    Sheet {
        sheet: String,
        cell: String,
    },
    Selector {
        selector: String,
    },
}

impl ReviewAnchor {
    pub fn label(&self) -> String {
        match self {
            Self::Line {
                line_start,
                line_end: Some(end),
            } if end > line_start => format!("Lines {line_start}-{end}"),
            Self::Line { line_start, .. } => format!("Line {line_start}"),
            Self::Page { page, .. } => format!("Page {page}"),
            Self::Slide { slide, .. } => format!("Slide {slide}"),
            Self::Sheet { sheet, cell } => format!("{sheet}!{cell}"),
            Self::Selector { selector } => format!("Selector {selector}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReply {
    pub id: String,
    pub author_id: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewComment {
    pub id: String,
    pub document_id: String,
    pub format: DocFormat,
    pub anchor: ReviewAnchor,
    pub author_id: String,
    pub body: String,
    pub status: CommentStatus,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<String>,
    #[serde(default)]
    pub replies: Vec<ReviewReply>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewThread {
    pub document_id: String,
    pub format: DocFormat,
    pub revision: u64,
    pub comments: Vec<ReviewComment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewError {
    pub code: &'static str,
    pub detail: String,
}

impl ReviewError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for ReviewError {}

pub trait ReviewStore {
    fn get_thread(&self, document_id: &str) -> Option<ReviewThread>;
    fn save_thread(&mut self, thread: ReviewThread) -> Result<(), ReviewError>;
}

#[derive(Default)]
pub struct MemoryReviewStore {
    threads: BTreeMap<String, ReviewThread>,
}

impl ReviewStore for MemoryReviewStore {
    fn get_thread(&self, document_id: &str) -> Option<ReviewThread> {
        self.threads.get(document_id).cloned()
    }

    fn save_thread(&mut self, thread: ReviewThread) -> Result<(), ReviewError> {
        self.threads.insert(thread.document_id.clone(), thread);
        Ok(())
    }
}

pub fn is_safe_document_id(document_id: &str) -> bool {
    if document_id.is_empty() || document_id.len() > 128 {
        return false;
    }
    if document_id.contains("..")
        || document_id.contains('/')
        || document_id.contains('\\')
        || document_id.chars().any(char::is_control)
    {
        return false;
    }
    let mut chars = document_id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

pub fn is_safe_import_path(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.len() > 240 || trimmed.chars().any(char::is_control) {
        return false;
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains('\\') {
        return false;
    }
    if trimmed.contains('%') || trimmed.contains(':') {
        return false;
    }
    trimmed
        .split('/')
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_valid_cell_ref(cell: &str) -> bool {
    let trimmed = cell.trim();
    if trimmed.len() < 2 || trimmed.len() > 10 {
        return false;
    }
    let letter_count = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    if !(1..=4).contains(&letter_count) {
        return false;
    }
    let digits = &trimmed[letter_count..];
    !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn validate_anchor(anchor: &ReviewAnchor) -> Result<(), ReviewError> {
    let valid = match anchor {
        ReviewAnchor::Line {
            line_start,
            line_end,
        } => *line_start >= 1 && line_end.is_none_or(|end| end >= *line_start),
        ReviewAnchor::Page { page, .. } => *page >= 1,
        ReviewAnchor::Slide { slide, .. } => *slide >= 1,
        ReviewAnchor::Sheet { sheet, cell } => {
            let trimmed_sheet = sheet.trim();
            !trimmed_sheet.is_empty()
                && trimmed_sheet.len() <= 64
                && !trimmed_sheet.chars().any(char::is_control)
                && is_valid_cell_ref(cell)
        }
        ReviewAnchor::Selector { selector } => {
            let trimmed = selector.trim();
            !trimmed.is_empty() && trimmed.len() <= 200 && !trimmed.chars().any(char::is_control)
        }
    };
    if valid {
        Ok(())
    } else {
        Err(ReviewError::new(
            "invalid_anchor",
            "anchor is invalid for document format",
        ))
    }
}

fn escape_markdown_text(text: &str) -> String {
    text.replace('<', "&lt;").replace('>', "&gt;")
}

fn matches_status(status: CommentStatus, filter: Option<&str>) -> bool {
    match filter {
        None | Some("all") => true,
        Some("open") => status == CommentStatus::Open,
        Some("resolved") => status == CommentStatus::Resolved,
        _ => false,
    }
}

fn parse_format_filter(raw: Option<&str>) -> Result<Option<DocFormat>, ReviewError> {
    match raw {
        None => Ok(None),
        Some("md") => Ok(Some(DocFormat::Md)),
        Some("pdf") => Ok(Some(DocFormat::Pdf)),
        Some("docx") => Ok(Some(DocFormat::Docx)),
        Some("pptx") => Ok(Some(DocFormat::Pptx)),
        Some("xlsx") => Ok(Some(DocFormat::Xlsx)),
        Some("html") => Ok(Some(DocFormat::Html)),
        Some(other) => Err(ReviewError::new(
            "invalid_input",
            format!("unsupported document format: {other}"),
        )),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportBundle {
    source_path: String,
    #[serde(default)]
    format: Option<DocFormat>,
    comments: Vec<ImportBundleComment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportBundleComment {
    id: String,
    anchor: ReviewAnchor,
    #[serde(default)]
    format: Option<DocFormat>,
    #[serde(default)]
    author_id: Option<String>,
    body: String,
    #[serde(default)]
    status: Option<CommentStatus>,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    resolved_by: Option<String>,
}

pub struct DocReview;

impl DocReview {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn dispatch<S: ReviewStore>(
        store: &mut S,
        handler: &str,
        input: &Value,
        default_actor: &str,
    ) -> Result<Value, ReviewError> {
        match handler {
            "toolListComments" => Self::list_comments(store, input),
            "toolResolveComment" => Self::resolve_comment(store, input, default_actor),
            "toolExportReview" => Self::export_review(store, input),
            _ => Err(ReviewError::new(
                "not_found",
                format!("unknown handler: {handler}"),
            )),
        }
    }

    pub fn list_comments<S: ReviewStore>(store: &S, input: &Value) -> Result<Value, ReviewError> {
        let document_id = input
            .get("documentId")
            .and_then(Value::as_str)
            .ok_or_else(|| ReviewError::new("invalid_input", "documentId is required"))?;
        if !is_safe_document_id(document_id) {
            return Err(ReviewError::new(
                "invalid_document_id",
                "documentId contains unsafe characters",
            ));
        }
        let status_filter = input.get("status").and_then(Value::as_str);
        if let Some(status) = status_filter
            && !matches!(status, "open" | "resolved" | "all")
        {
            return Err(ReviewError::new("invalid_input", "invalid status filter"));
        }
        let format_filter = parse_format_filter(input.get("format").and_then(Value::as_str))?;

        let thread = store.get_thread(document_id).unwrap_or(ReviewThread {
            document_id: document_id.to_owned(),
            format: DocFormat::detect(document_id),
            revision: 0,
            comments: Vec::new(),
        });

        let comments: Vec<&ReviewComment> = thread
            .comments
            .iter()
            .filter(|c| matches_status(c.status, status_filter))
            .filter(|c| format_filter.is_none_or(|fmt| c.format == fmt))
            .collect();

        Ok(json!({
            "documentId": thread.document_id,
            "format": thread.format.as_str(),
            "revision": thread.revision,
            "comments": comments,
        }))
    }

    pub fn resolve_comment<S: ReviewStore>(
        store: &mut S,
        input: &Value,
        default_actor: &str,
    ) -> Result<Value, ReviewError> {
        let document_id = input
            .get("documentId")
            .and_then(Value::as_str)
            .ok_or_else(|| ReviewError::new("invalid_input", "documentId is required"))?;
        if !is_safe_document_id(document_id) {
            return Err(ReviewError::new(
                "invalid_document_id",
                "documentId contains unsafe characters",
            ));
        }
        let comment_id = input
            .get("commentId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ReviewError::new("invalid_input", "commentId is required"))?;
        let action = input
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| ReviewError::new("invalid_input", "action is required"))?;
        let if_revision = input.get("ifRevision").and_then(Value::as_u64);
        let actor_id = input
            .get("authorId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_actor);

        let mut thread = store
            .get_thread(document_id)
            .ok_or_else(|| ReviewError::new("comment_not_found", "review thread not found"))?;
        let comment = thread
            .comments
            .iter_mut()
            .find(|c| c.id == comment_id)
            .ok_or_else(|| ReviewError::new("comment_not_found", "review comment not found"))?;

        if let Some(expected) = if_revision
            && comment.revision != expected
        {
            return Err(ReviewError::new(
                "revision_conflict",
                format!("expected revision {expected}, actual {}", comment.revision),
            ));
        }

        let updated_at = input
            .get("updatedAt")
            .and_then(Value::as_str)
            .unwrap_or("1970-01-01T00:00:00Z")
            .to_owned();

        match action {
            "reply" => {
                let body = input
                    .get("body")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| ReviewError::new("invalid_comment", "reply body is required"))?;
                if body.len() > MAX_COMMENT_BODY_BYTES {
                    return Err(ReviewError::new(
                        "invalid_comment",
                        "reply body exceeds size limit",
                    ));
                }
                let next_reply_id = format!("rpl-{}-{}", comment.id, comment.replies.len() + 1);
                comment.replies.push(ReviewReply {
                    id: next_reply_id,
                    author_id: actor_id.to_owned(),
                    body: body.to_owned(),
                    created_at: updated_at.clone(),
                });
            }
            "resolve" => {
                comment.status = CommentStatus::Resolved;
                comment.resolved_by = Some(actor_id.to_owned());
            }
            "reopen" => {
                comment.status = CommentStatus::Open;
                comment.resolved_by = None;
            }
            _ => {
                return Err(ReviewError::new(
                    "invalid_input",
                    format!("unsupported action: {action}"),
                ));
            }
        }

        comment.revision += 1;
        comment.updated_at = updated_at;
        let snapshot = comment.clone();
        thread.revision += 1;
        store.save_thread(thread)?;
        serde_json::to_value(snapshot)
            .map_err(|_| ReviewError::new("invalid_input", "failed to serialize comment"))
    }

    pub fn export_review<S: ReviewStore>(store: &S, input: &Value) -> Result<Value, ReviewError> {
        let document_id = input
            .get("documentId")
            .and_then(Value::as_str)
            .ok_or_else(|| ReviewError::new("invalid_input", "documentId is required"))?;
        if !is_safe_document_id(document_id) {
            return Err(ReviewError::new(
                "invalid_document_id",
                "documentId contains unsafe characters",
            ));
        }
        let format = input
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or("markdown");
        let status_filter = input.get("status").and_then(Value::as_str);
        if let Some(status) = status_filter
            && !matches!(status, "open" | "resolved" | "all")
        {
            return Err(ReviewError::new("invalid_input", "invalid status filter"));
        }

        let thread = store.get_thread(document_id).unwrap_or(ReviewThread {
            document_id: document_id.to_owned(),
            format: DocFormat::detect(document_id),
            revision: 0,
            comments: Vec::new(),
        });

        let filtered: Vec<&ReviewComment> = thread
            .comments
            .iter()
            .filter(|c| matches_status(c.status, status_filter))
            .collect();
        let open_count = filtered
            .iter()
            .filter(|c| c.status == CommentStatus::Open)
            .count();
        let resolved_count = filtered.len() - open_count;

        match format {
            "json" => Ok(json!({
                "documentId": thread.document_id,
                "format": "json",
                "documentFormat": thread.format.as_str(),
                "filter": status_filter.unwrap_or("all"),
                "counts": {
                    "total": filtered.len(),
                    "open": open_count,
                    "resolved": resolved_count,
                },
                "comments": filtered,
            })),
            "markdown" => {
                let mut lines = vec![
                    format!(
                        "# Review summary: {}",
                        escape_markdown_text(&thread.document_id)
                    ),
                    String::new(),
                    format!("- Format: {}", thread.format.as_str()),
                    format!("- Filter: {}", status_filter.unwrap_or("all")),
                    format!(
                        "- Total: {} (open: {open_count}, resolved: {resolved_count})",
                        filtered.len()
                    ),
                    String::new(),
                ];
                for comment in filtered {
                    let status_label = match comment.status {
                        CommentStatus::Open => "open",
                        CommentStatus::Resolved => "resolved",
                    };
                    lines.push(format!(
                        "## [{status_label}] {} (r{})",
                        escape_markdown_text(&comment.anchor.label()),
                        comment.revision
                    ));
                    lines.push(format!(
                        "- Author: {}",
                        escape_markdown_text(&comment.author_id)
                    ));
                    lines.push(format!(
                        "- Comment: {}",
                        escape_markdown_text(&comment.body)
                    ));
                    if let Some(resolver) = &comment.resolved_by {
                        lines.push(format!("- Resolved by: {}", escape_markdown_text(resolver)));
                    }
                    for reply in &comment.replies {
                        lines.push(format!(
                            "  - Reply ({}): {}",
                            escape_markdown_text(&reply.author_id),
                            escape_markdown_text(&reply.body)
                        ));
                    }
                    lines.push(String::new());
                }
                Ok(json!({
                    "documentId": thread.document_id,
                    "format": "markdown",
                    "content": lines.join("\n").trim_end(),
                    "counts": {
                        "total": open_count + resolved_count,
                        "open": open_count,
                        "resolved": resolved_count,
                    }
                }))
            }
            _ => Err(ReviewError::new(
                "invalid_input",
                format!("unsupported export format: {format}"),
            )),
        }
    }

    pub fn import_bundle<S: ReviewStore>(
        store: &mut S,
        document_id: &str,
        raw_bundle: &str,
        max_bytes: usize,
    ) -> Result<(usize, usize), ReviewError> {
        if !is_safe_document_id(document_id) {
            return Err(ReviewError::new(
                "invalid_document_id",
                "documentId contains unsafe characters",
            ));
        }
        if raw_bundle.len() > max_bytes {
            return Err(ReviewError::new(
                "bundle_too_large",
                format!("bundle exceeds {max_bytes} bytes"),
            ));
        }
        let bundle: ImportBundle = serde_json::from_str(raw_bundle)
            .map_err(|_| ReviewError::new("bundle_malformed", "bundle JSON is invalid"))?;
        if !is_safe_import_path(&bundle.source_path) {
            return Err(ReviewError::new(
                "bundle_unsafe_path",
                "sourcePath failed safety check",
            ));
        }
        if bundle.comments.len() > MAX_IMPORT_COMMENTS {
            return Err(ReviewError::new(
                "bundle_too_large",
                format!("bundle exceeds {MAX_IMPORT_COMMENTS} comments"),
            ));
        }

        let detected = bundle
            .format
            .unwrap_or_else(|| DocFormat::detect(&bundle.source_path));
        let mut thread = store.get_thread(document_id).unwrap_or(ReviewThread {
            document_id: document_id.to_owned(),
            format: detected,
            revision: 0,
            comments: Vec::new(),
        });
        let mut seen: BTreeSet<String> = thread.comments.iter().map(|c| c.id.clone()).collect();
        let mut imported = 0usize;

        for entry in bundle.comments {
            let id = entry.id.trim();
            if id.is_empty() || id.len() > 64 || id.chars().any(char::is_control) {
                return Err(ReviewError::new(
                    "bundle_malformed",
                    "comment id is invalid",
                ));
            }
            let body = entry.body.trim();
            if body.is_empty() || body.len() > MAX_COMMENT_BODY_BYTES {
                return Err(ReviewError::new(
                    "invalid_comment",
                    "comment body is invalid",
                ));
            }
            validate_anchor(&entry.anchor)?;
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let status = entry.status.unwrap_or(CommentStatus::Open);
            let created_at = entry
                .created_at
                .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_owned());
            thread.comments.push(ReviewComment {
                id: id.to_owned(),
                document_id: document_id.to_owned(),
                format: entry.format.unwrap_or(detected),
                anchor: entry.anchor,
                author_id: entry
                    .author_id
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "imported".to_owned()),
                body: body.to_owned(),
                status,
                revision: 1,
                created_at: created_at.clone(),
                updated_at: created_at,
                resolved_by: if status == CommentStatus::Resolved {
                    entry.resolved_by
                } else {
                    None
                },
                replies: Vec::new(),
            });
            imported += 1;
        }

        let total = thread.comments.len();
        if imported > 0 {
            thread.format = detected;
            thread.revision += 1;
            store.save_thread(thread)?;
        }
        Ok((imported, total))
    }
}
