use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

/// Canonical package id matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.agentation";
/// Declared server handler name for `list-pending`.
pub const HANDLER_LIST_PENDING: &str = "toolListPending";
/// Declared server handler name for `acknowledge`.
pub const HANDLER_ACKNOWLEDGE: &str = "toolAcknowledge";
/// Declared server handler name for `resolve`.
pub const HANDLER_RESOLVE: &str = "toolResolve";
/// Declared server handler name for `reply`.
pub const HANDLER_REPLY: &str = "toolReply";

pub const MAX_NOTE_BYTES: usize = 1000;
pub const MAX_REPLY_BYTES: usize = 2000;
pub const MAX_ID_BYTES: usize = 64;
pub const MAX_ROUTE_BYTES: usize = 256;
pub const MAX_SELECTOR_BYTES: usize = 512;
pub const MAX_COMPONENT_BYTES: usize = 256;
pub const MAX_LIST_LIMIT: usize = 100;

/// Lifecycle state of a UI feedback annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationStatus {
    Pending,
    Acknowledged,
    Resolved,
    Dismissed,
}

/// Author role for a threaded reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReplyAuthor {
    Agent,
    User,
}

/// One threaded reply attached to an annotation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationReply {
    pub id: String,
    pub author: ReplyAuthor,
    pub body: String,
    pub created_at: String,
}

/// One visual UI annotation record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiAnnotation {
    pub id: String,
    pub route: String,
    pub selector: String,
    pub component_path: String,
    pub comment: String,
    pub status: AnnotationStatus,
    pub created_at: String,
    pub updated_at: String,
    pub replies: Vec<AnnotationReply>,
}

/// Validation or lookup error returned by `rox.agentation` handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentationError {
    InvalidInput(String),
    NotFound(String),
}

impl fmt::Display for AgentationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::NotFound(id) => write!(f, "annotation not found: {id}"),
        }
    }
}

impl std::error::Error for AgentationError {}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(|ch| ch.is_control())
}

pub fn validate_id(raw: &str) -> Result<&str, AgentationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_ID_BYTES
        || has_control_chars(trimmed)
        || !trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(AgentationError::InvalidInput(
            "annotationId must be 1 to 64 safe identifier characters".to_owned(),
        ));
    }
    Ok(trimmed)
}

pub fn validate_route(raw: &str) -> Result<&str, AgentationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_ROUTE_BYTES || has_control_chars(trimmed) {
        return Err(AgentationError::InvalidInput(
            "route must be 1 to 256 printable characters".to_owned(),
        ));
    }
    if !trimmed.starts_with('/') || trimmed.starts_with("//") {
        return Err(AgentationError::InvalidInput(
            "route must start with a single /".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("javascript:") || lower.contains("data:") {
        return Err(AgentationError::InvalidInput(
            "route contains a disallowed scheme".to_owned(),
        ));
    }
    Ok(trimmed)
}

pub fn validate_selector(raw: &str) -> Result<&str, AgentationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SELECTOR_BYTES || has_control_chars(trimmed) {
        return Err(AgentationError::InvalidInput(
            "selector must be 1 to 512 printable characters".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<script") || lower.contains("javascript:") {
        return Err(AgentationError::InvalidInput(
            "selector contains disallowed content".to_owned(),
        ));
    }
    Ok(trimmed)
}

pub fn validate_component_path(raw: &str) -> Result<&str, AgentationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_COMPONENT_BYTES
        || has_control_chars(trimmed)
        || trimmed.contains("..")
    {
        return Err(AgentationError::InvalidInput(
            "componentPath must be a valid relative path".to_owned(),
        ));
    }
    Ok(trimmed)
}

/// Filter annotations by optional status, route prefix, and limit (`toolListPending`).
pub fn tool_list_pending(
    items: &[UiAnnotation],
    input: &Value,
) -> Result<Value, AgentationError> {
    let status = match input.get("status").and_then(Value::as_str) {
        Some("pending") => Some(AnnotationStatus::Pending),
        Some("acknowledged") => Some(AnnotationStatus::Acknowledged),
        Some("resolved") => Some(AnnotationStatus::Resolved),
        Some("dismissed") => Some(AnnotationStatus::Dismissed),
        Some(_) => {
            return Err(AgentationError::InvalidInput(
                "unknown status filter".to_owned(),
            ));
        }
        None => None,
    };
    let route_prefix = match input.get("routePrefix").and_then(Value::as_str) {
        Some(prefix) => Some(validate_route(prefix)?),
        None => None,
    };
    let limit = match input.get("limit").and_then(Value::as_u64) {
        Some(n) if (1..=MAX_LIST_LIMIT as u64).contains(&n) => n as usize,
        Some(_) => {
            return Err(AgentationError::InvalidInput(
                "limit must be between 1 and 100".to_owned(),
            ));
        }
        None => 50,
    };

    let filtered: Vec<&UiAnnotation> = items
        .iter()
        .filter(|item| status.is_none_or(|expected| item.status == expected))
        .filter(|item| route_prefix.is_none_or(|prefix| item.route.starts_with(prefix)))
        .take(limit)
        .collect();
    let pending_count = items
        .iter()
        .filter(|item| item.status == AnnotationStatus::Pending)
        .count();

    Ok(json!({
        "items": filtered,
        "count": filtered.len(),
        "pendingCount": pending_count
    }))
}

/// Transition an annotation to `acknowledged` (`toolAcknowledge`).
pub fn tool_acknowledge(
    items: &mut [UiAnnotation],
    input: &Value,
    now: &str,
) -> Result<Value, AgentationError> {
    let id = input
        .get("annotationId")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentationError::InvalidInput("missing annotationId".to_owned()))?;
    let id = validate_id(id)?;
    let note = match input.get("note").and_then(Value::as_str) {
        Some(text) => {
            let trimmed = text.trim();
            if trimmed.len() > 500 || has_control_chars(trimmed) {
                return Err(AgentationError::InvalidInput(
                    "note must be at most 500 printable bytes".to_owned(),
                ));
            }
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
        None => None,
    };

    let item = items
        .iter_mut()
        .find(|entry| entry.id == id)
        .ok_or_else(|| AgentationError::NotFound(id.to_owned()))?;
    item.status = AnnotationStatus::Acknowledged;
    item.updated_at = now.to_owned();
    if let Some(body) = note {
        item.replies.push(AnnotationReply {
            id: format!("rep-{}", item.replies.len() + 1),
            author: ReplyAuthor::Agent,
            body,
            created_at: now.to_owned(),
        });
    }
    Ok(json!({ "annotation": item }))
}

/// Resolve or dismiss an annotation (`toolResolve`).
pub fn tool_resolve(
    items: &mut [UiAnnotation],
    input: &Value,
    now: &str,
) -> Result<Value, AgentationError> {
    let id = input
        .get("annotationId")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentationError::InvalidInput("missing annotationId".to_owned()))?;
    let id = validate_id(id)?;
    let target_status = match input.get("status").and_then(Value::as_str) {
        None | Some("resolved") => AnnotationStatus::Resolved,
        Some("dismissed") => AnnotationStatus::Dismissed,
        Some(_) => {
            return Err(AgentationError::InvalidInput(
                "status must be resolved or dismissed".to_owned(),
            ));
        }
    };
    let summary = match input.get("summary").and_then(Value::as_str) {
        Some(text) => {
            let trimmed = text.trim();
            if trimmed.len() > MAX_NOTE_BYTES || has_control_chars(trimmed) {
                return Err(AgentationError::InvalidInput(
                    "summary must be at most 1000 printable bytes".to_owned(),
                ));
            }
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
        None => None,
    };

    let item = items
        .iter_mut()
        .find(|entry| entry.id == id)
        .ok_or_else(|| AgentationError::NotFound(id.to_owned()))?;
    item.status = target_status;
    item.updated_at = now.to_owned();
    if let Some(body) = summary {
        item.replies.push(AnnotationReply {
            id: format!("rep-{}", item.replies.len() + 1),
            author: ReplyAuthor::Agent,
            body,
            created_at: now.to_owned(),
        });
    }
    Ok(json!({ "annotation": item }))
}

/// Append a reply to an annotation thread (`toolReply`).
pub fn tool_reply(
    items: &mut [UiAnnotation],
    input: &Value,
    now: &str,
) -> Result<Value, AgentationError> {
    let id = input
        .get("annotationId")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentationError::InvalidInput("missing annotationId".to_owned()))?;
    let id = validate_id(id)?;
    let body = input
        .get("body")
        .and_then(Value::as_str)
        .ok_or_else(|| AgentationError::InvalidInput("missing body".to_owned()))?
        .trim();
    if body.is_empty() || body.len() > MAX_REPLY_BYTES || has_control_chars(body) {
        return Err(AgentationError::InvalidInput(
            "body must be 1 to 2000 printable bytes".to_owned(),
        ));
    }
    let author = match input.get("author").and_then(Value::as_str) {
        None | Some("agent") => ReplyAuthor::Agent,
        Some("user") => ReplyAuthor::User,
        Some(_) => {
            return Err(AgentationError::InvalidInput(
                "author must be agent or user".to_owned(),
            ));
        }
    };

    let item = items
        .iter_mut()
        .find(|entry| entry.id == id)
        .ok_or_else(|| AgentationError::NotFound(id.to_owned()))?;
    let reply = AnnotationReply {
        id: format!("rep-{}", item.replies.len() + 1),
        author,
        body: body.to_owned(),
        created_at: now.to_owned(),
    };
    item.replies.push(reply.clone());
    item.updated_at = now.to_owned();
    Ok(json!({ "annotationId": id, "reply": reply }))
}
