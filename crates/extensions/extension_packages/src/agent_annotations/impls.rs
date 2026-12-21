use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

/// Canonical package id matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agent-annotations";
/// Declared server handler name for `create-annotation`.
pub const HANDLER_CREATE_ANNOTATION: &str = "toolCreateAnnotation";
/// Declared server handler name for `update-comment`.
pub const HANDLER_UPDATE_COMMENT: &str = "toolUpdateComment";

pub const MAX_URL_BYTES: usize = 2048;
pub const MAX_SELECTOR_BYTES: usize = 512;
pub const MAX_COMMENT_BYTES: usize = 2000;
pub const MAX_TAGS: usize = 12;
pub const MAX_TAG_BYTES: usize = 48;

/// Severity level for an element annotation pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationSeverity {
    Info,
    Warning,
    Critical,
}

/// Resolution status for an element annotation pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PinStatus {
    Open,
    Resolved,
}

/// One browser element annotation pin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementAnnotationPin {
    pub id: String,
    pub target_url: String,
    pub selector: String,
    pub comment: String,
    pub severity: AnnotationSeverity,
    pub tags: Vec<String>,
    pub status: PinStatus,
    pub created_at: String,
    pub updated_at: String,
}

/// Validation or lookup error returned by `rox.agent-annotations` handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentAnnotationsError {
    InvalidInput(String),
    NotFound(String),
}

impl fmt::Display for AgentAnnotationsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::NotFound(id) => write!(f, "annotation pin not found: {id}"),
        }
    }
}

impl std::error::Error for AgentAnnotationsError {}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(|ch| ch.is_control())
}

/// Accept `https://` URLs with a non-empty host or loopback `http://` URLs only.
pub fn validate_page_url(raw: &str) -> Result<String, AgentAnnotationsError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_URL_BYTES
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AgentAnnotationsError::InvalidInput(
            "targetUrl must be a valid non-empty URL".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let (is_https, rest) = if let Some(after) = lower.strip_prefix("https://") {
        (true, &trimmed[8..8 + after.len()])
    } else if let Some(after) = lower.strip_prefix("http://") {
        (false, &trimmed[7..7 + after.len()])
    } else {
        return Err(AgentAnnotationsError::InvalidInput(
            "only https:// or loopback http:// URLs are allowed".to_owned(),
        ));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(AgentAnnotationsError::InvalidInput(
            "targetUrl authority is invalid".to_owned(),
        ));
    }
    if !is_https {
        let host = if authority.starts_with('[') {
            authority
                .split(']')
                .next()
                .map(|s| format!("{s}]"))
                .unwrap_or_default()
        } else {
            authority.split(':').next().unwrap_or_default().to_owned()
        };
        let host_lower = host.to_ascii_lowercase();
        if host_lower != "localhost" && host_lower != "127.0.0.1" && host_lower != "[::1]" {
            return Err(AgentAnnotationsError::InvalidInput(
                "http:// is allowed only for loopback hosts".to_owned(),
            ));
        }
    }
    Ok(trimmed.to_owned())
}

/// Validate CSS selector syntax safety: bounded length, no scripts, balanced delimiters.
pub fn validate_css_selector(raw: &str) -> Result<String, AgentAnnotationsError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SELECTOR_BYTES || has_control_chars(trimmed) {
        return Err(AgentAnnotationsError::InvalidInput(
            "selector must be 1 to 512 printable characters".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<script")
        || lower.contains("javascript:")
        || lower.contains("expression(")
    {
        return Err(AgentAnnotationsError::InvalidInput(
            "selector contains disallowed token".to_owned(),
        ));
    }
    let mut paren_depth: i32 = 0;
    let mut bracket_depth: i32 = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in trimmed.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => paren_depth += 1,
            ')' => {
                paren_depth -= 1;
                if paren_depth < 0 {
                    return Err(AgentAnnotationsError::InvalidInput(
                        "unmatched closing parenthesis in selector".to_owned(),
                    ));
                }
            }
            '[' => bracket_depth += 1,
            ']' => {
                bracket_depth -= 1;
                if bracket_depth < 0 {
                    return Err(AgentAnnotationsError::InvalidInput(
                        "unmatched closing bracket in selector".to_owned(),
                    ));
                }
            }
            _ => {}
        }
    }
    if escaped || quote.is_some() || paren_depth != 0 || bracket_depth != 0 {
        return Err(AgentAnnotationsError::InvalidInput(
            "unbalanced delimiters or quotes in selector".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

fn normalize_tags(value: Option<&Value>) -> Result<Vec<String>, AgentAnnotationsError> {
    let Some(val) = value else {
        return Ok(Vec::new());
    };
    let arr = val
        .as_array()
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("tags must be an array".to_owned()))?;
    let mut out = Vec::new();
    for entry in arr.iter().take(MAX_TAGS) {
        let tag = entry
            .as_str()
            .ok_or_else(|| AgentAnnotationsError::InvalidInput("tag must be a string".to_owned()))?
            .trim()
            .to_ascii_lowercase();
        if tag.is_empty() || tag.len() > MAX_TAG_BYTES || has_control_chars(&tag) {
            continue;
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    Ok(out)
}

/// Create a new element annotation pin (`toolCreateAnnotation`).
pub fn tool_create_annotation(
    items: &mut Vec<ElementAnnotationPin>,
    input: &Value,
    id: &str,
    now: &str,
) -> Result<Value, AgentAnnotationsError> {
    let url = input
        .get("targetUrl")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("missing targetUrl".to_owned()))?;
    let target_url = validate_page_url(url)?;

    let sel = input
        .get("selector")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("missing selector".to_owned()))?;
    let selector = validate_css_selector(sel)?;

    let comment = input
        .get("comment")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("missing comment".to_owned()))?
        .trim();
    if comment.is_empty() || comment.len() > MAX_COMMENT_BYTES || has_control_chars(comment) {
        return Err(AgentAnnotationsError::InvalidInput(
            "comment must be 1 to 2000 printable bytes".to_owned(),
        ));
    }

    let severity = match input.get("severity").and_then(Value::as_str) {
        None | Some("info") => AnnotationSeverity::Info,
        Some("warning") => AnnotationSeverity::Warning,
        Some("critical") => AnnotationSeverity::Critical,
        Some(_) => {
            return Err(AgentAnnotationsError::InvalidInput(
                "severity must be info, warning, or critical".to_owned(),
            ));
        }
    };
    let tags = normalize_tags(input.get("tags"))?;

    let pin = ElementAnnotationPin {
        id: id.to_owned(),
        target_url,
        selector,
        comment: comment.to_owned(),
        severity,
        tags,
        status: PinStatus::Open,
        created_at: now.to_owned(),
        updated_at: now.to_owned(),
    };
    items.push(pin.clone());
    Ok(json!({ "pin": pin }))
}

/// Update an existing pin's comment and optional status (`toolUpdateComment`).
pub fn tool_update_comment(
    items: &mut [ElementAnnotationPin],
    input: &Value,
    now: &str,
) -> Result<Value, AgentAnnotationsError> {
    let id = input
        .get("annotationId")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("missing annotationId".to_owned()))?
        .trim();
    let comment = input
        .get("comment")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentAnnotationsError::InvalidInput("missing comment".to_owned()))?
        .trim();
    if comment.is_empty() || comment.len() > MAX_COMMENT_BYTES || has_control_chars(comment) {
        return Err(AgentAnnotationsError::InvalidInput(
            "comment must be 1 to 2000 printable bytes".to_owned(),
        ));
    }
    let next_status = match input.get("status").and_then(Value::as_str) {
        Some("open") => Some(PinStatus::Open),
        Some("resolved") => Some(PinStatus::Resolved),
        Some(_) => {
            return Err(AgentAnnotationsError::InvalidInput(
                "status must be open or resolved".to_owned(),
            ));
        }
        None => None,
    };

    let pin = items
        .iter_mut()
        .find(|entry| entry.id == id)
        .ok_or_else(|| AgentAnnotationsError::NotFound(id.to_owned()))?;
    pin.comment = comment.to_owned();
    if let Some(status) = next_status {
        pin.status = status;
    }
    pin.updated_at = now.to_owned();
    Ok(json!({ "pin": pin }))
}
