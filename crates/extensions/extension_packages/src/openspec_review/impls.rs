use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt;

pub const PACKAGE_ID: &str = "rox.openspec-review";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolListComments", "toolApplyComment"];
pub const MAX_NOTE_BYTES: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommentSeverity {
    Blocker,
    Major,
    Minor,
    Nit,
}

impl CommentSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blocker => "blocker",
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Nit => "nit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenspecStatus {
    Open,
    Applied,
    Dismissed,
    Resolved,
}

impl OpenspecStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Applied => "applied",
            Self::Dismissed => "dismissed",
            Self::Resolved => "resolved",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenspecComment {
    pub id: String,
    pub spec_id: String,
    pub section: String,
    pub author_id: String,
    pub severity: CommentSeverity,
    pub status: OpenspecStatus,
    pub summary: String,
    pub body: String,
    pub before_snippet: String,
    pub after_snippet: String,
    pub revision: u64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenspecThread {
    pub spec_id: String,
    pub revision: u64,
    pub comments: Vec<OpenspecComment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenspecError {
    pub code: &'static str,
    pub detail: String,
}

impl OpenspecError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for OpenspecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for OpenspecError {}

pub trait OpenspecStore {
    fn get_thread(&self, spec_id: &str) -> Option<OpenspecThread>;
    fn save_thread(&mut self, thread: OpenspecThread) -> Result<(), OpenspecError>;
}

#[derive(Default)]
pub struct MemoryOpenspecStore {
    threads: BTreeMap<String, OpenspecThread>,
}

impl OpenspecStore for MemoryOpenspecStore {
    fn get_thread(&self, spec_id: &str) -> Option<OpenspecThread> {
        self.threads.get(spec_id).cloned()
    }

    fn save_thread(&mut self, thread: OpenspecThread) -> Result<(), OpenspecError> {
        self.threads.insert(thread.spec_id.clone(), thread);
        Ok(())
    }
}

pub fn is_safe_spec_id(spec_id: &str) -> bool {
    if spec_id.is_empty() || spec_id.len() > 128 {
        return false;
    }
    if spec_id.contains("..")
        || spec_id.contains('/')
        || spec_id.contains('\\')
        || spec_id.chars().any(char::is_control)
    {
        return false;
    }
    let mut chars = spec_id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

pub fn next_status_for_action(
    current: OpenspecStatus,
    action: &str,
) -> Result<OpenspecStatus, OpenspecError> {
    match (current, action) {
        (OpenspecStatus::Open, "apply") => Ok(OpenspecStatus::Applied),
        (OpenspecStatus::Open, "dismiss") => Ok(OpenspecStatus::Dismissed),
        (OpenspecStatus::Open, "resolve") => Ok(OpenspecStatus::Resolved),
        (OpenspecStatus::Applied, "resolve") => Ok(OpenspecStatus::Resolved),
        (OpenspecStatus::Applied, "reopen") => Ok(OpenspecStatus::Open),
        (OpenspecStatus::Dismissed, "resolve") => Ok(OpenspecStatus::Resolved),
        (OpenspecStatus::Dismissed, "reopen") => Ok(OpenspecStatus::Open),
        (OpenspecStatus::Resolved, "reopen") => Ok(OpenspecStatus::Open),
        _ => Err(OpenspecError::new(
            "invalid_transition",
            format!("cannot apply {action} from {}", current.as_str()),
        )),
    }
}

fn escape_markdown(value: &str) -> String {
    value.replace('<', "&lt;").replace('>', "&gt;")
}

pub fn build_unified_patch(comment: &OpenspecComment) -> String {
    let section_slug: String = comment
        .section
        .to_ascii_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let section_slug = section_slug.trim_matches('-');
    let slug = if section_slug.is_empty() {
        "section"
    } else {
        section_slug
    };
    let path = format!("{}/{slug}.md", comment.spec_id);
    let old_lines: Vec<&str> = if comment.before_snippet.is_empty() {
        Vec::new()
    } else {
        comment.before_snippet.split('\n').collect()
    };
    let new_lines: Vec<&str> = if comment.after_snippet.is_empty() {
        Vec::new()
    } else {
        comment.after_snippet.split('\n').collect()
    };
    let max_len = old_lines.len().max(new_lines.len());
    let mut body = Vec::new();
    for idx in 0..max_len {
        match (old_lines.get(idx).copied(), new_lines.get(idx).copied()) {
            (Some(a), Some(b)) if a == b => body.push(format!(" {a}")),
            (Some(a), Some(b)) => {
                body.push(format!("-{a}"));
                body.push(format!("+{b}"));
            }
            (Some(a), None) => body.push(format!("-{a}")),
            (None, Some(b)) => body.push(format!("+{b}")),
            (None, None) => {}
        }
    }
    let mut out = vec![
        format!("diff --git a/{path} b/{path}"),
        format!("--- a/{path}"),
        format!("+++ b/{path}"),
        format!("@@ -1,{} +1,{} @@", old_lines.len(), new_lines.len()),
    ];
    out.extend(body);
    out.join("\n")
}

pub fn export_safe_markdown(spec_id: &str, comments: &[OpenspecComment]) -> String {
    let mut blocker = 0usize;
    let mut major = 0usize;
    let mut minor = 0usize;
    let mut nit = 0usize;
    for comment in comments {
        match comment.severity {
            CommentSeverity::Blocker => blocker += 1,
            CommentSeverity::Major => major += 1,
            CommentSeverity::Minor => minor += 1,
            CommentSeverity::Nit => nit += 1,
        }
    }
    let mut lines = vec![
        format!("# OpenSpec review: {}", escape_markdown(spec_id)),
        String::new(),
        format!("- Total: {}", comments.len()),
        format!("- Severity counts: blocker={blocker}, major={major}, minor={minor}, nit={nit}"),
        String::new(),
    ];
    for comment in comments {
        lines.push(format!(
            "## [{}] [{}] {}: {} (r{})",
            comment.severity.as_str(),
            comment.status.as_str(),
            escape_markdown(&comment.section),
            escape_markdown(&comment.summary),
            comment.revision
        ));
        lines.push(format!("- Author: {}", escape_markdown(&comment.author_id)));
        lines.push(format!("- Details: {}", escape_markdown(&comment.body)));
        if let Some(actor) = &comment.resolved_by {
            lines.push(format!("- Updated by: {}", escape_markdown(actor)));
        }
        if let Some(note) = &comment.resolution_note {
            lines.push(format!("- Note: {}", escape_markdown(note)));
        }
        lines.push("```diff".to_owned());
        lines.push(escape_markdown(&build_unified_patch(comment)));
        lines.push("```".to_owned());
        lines.push(String::new());
    }
    lines.join("\n").trim_end().to_owned()
}

pub struct OpenspecReview;

impl OpenspecReview {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn dispatch<S: OpenspecStore>(
        store: &mut S,
        handler: &str,
        input: &Value,
        default_actor: &str,
    ) -> Result<Value, OpenspecError> {
        match handler {
            "toolListComments" => Self::list_comments(store, input),
            "toolApplyComment" => Self::apply_comment(store, input, default_actor),
            _ => Err(OpenspecError::new(
                "not_found",
                format!("unknown handler: {handler}"),
            )),
        }
    }

    pub fn list_comments<S: OpenspecStore>(
        store: &S,
        input: &Value,
    ) -> Result<Value, OpenspecError> {
        let spec_id = input
            .get("specId")
            .and_then(Value::as_str)
            .ok_or_else(|| OpenspecError::new("invalid_input", "specId is required"))?;
        if !is_safe_spec_id(spec_id) {
            return Err(OpenspecError::new(
                "invalid_spec_id",
                "specId contains unsafe characters",
            ));
        }
        let status_filter = input.get("status").and_then(Value::as_str);
        if let Some(status) = status_filter
            && !matches!(
                status,
                "open" | "applied" | "dismissed" | "resolved" | "all"
            )
        {
            return Err(OpenspecError::new("invalid_input", "invalid status filter"));
        }
        let severity_filter = input.get("severity").and_then(Value::as_str);
        if let Some(sev) = severity_filter
            && !matches!(sev, "blocker" | "major" | "minor" | "nit" | "all")
        {
            return Err(OpenspecError::new(
                "invalid_input",
                "invalid severity filter",
            ));
        }

        let thread = store.get_thread(spec_id).unwrap_or(OpenspecThread {
            spec_id: spec_id.to_owned(),
            revision: 0,
            comments: Vec::new(),
        });
        let comments: Vec<Value> = thread
            .comments
            .iter()
            .filter(|c| status_filter.is_none_or(|s| s == "all" || c.status.as_str() == s))
            .filter(|c| severity_filter.is_none_or(|s| s == "all" || c.severity.as_str() == s))
            .map(|c| {
                json!({
                    "comment": c,
                    "patch": build_unified_patch(c),
                })
            })
            .collect();

        Ok(json!({
            "specId": thread.spec_id,
            "revision": thread.revision,
            "items": comments,
        }))
    }

    pub fn apply_comment<S: OpenspecStore>(
        store: &mut S,
        input: &Value,
        default_actor: &str,
    ) -> Result<Value, OpenspecError> {
        let spec_id = input
            .get("specId")
            .and_then(Value::as_str)
            .ok_or_else(|| OpenspecError::new("invalid_input", "specId is required"))?;
        if !is_safe_spec_id(spec_id) {
            return Err(OpenspecError::new(
                "invalid_spec_id",
                "specId contains unsafe characters",
            ));
        }
        let comment_id = input
            .get("commentId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| OpenspecError::new("invalid_input", "commentId is required"))?;
        let action = input
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| OpenspecError::new("invalid_input", "action is required"))?;
        let if_revision = input
            .get("ifRevision")
            .and_then(Value::as_u64)
            .ok_or_else(|| OpenspecError::new("invalid_input", "ifRevision is required"))?;
        let actor_id = input
            .get("actorId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_actor);
        let note = input
            .get("note")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(text) = note
            && text.len() > MAX_NOTE_BYTES
        {
            return Err(OpenspecError::new(
                "invalid_note",
                "resolution note exceeds size limit",
            ));
        }

        let mut thread = store
            .get_thread(spec_id)
            .ok_or_else(|| OpenspecError::new("comment_not_found", "openspec thread not found"))?;
        let comment = thread
            .comments
            .iter_mut()
            .find(|c| c.id == comment_id)
            .ok_or_else(|| OpenspecError::new("comment_not_found", "openspec comment not found"))?;

        if comment.revision != if_revision {
            return Err(OpenspecError::new(
                "revision_conflict",
                format!(
                    "expected revision {if_revision}, actual {}",
                    comment.revision
                ),
            ));
        }

        let next_status = next_status_for_action(comment.status, action)?;
        comment.status = next_status;
        comment.revision += 1;
        comment.updated_at = input
            .get("updatedAt")
            .and_then(Value::as_str)
            .unwrap_or("1970-01-01T00:00:00Z")
            .to_owned();
        if next_status == OpenspecStatus::Open {
            comment.resolved_by = None;
            comment.resolution_note = None;
        } else {
            comment.resolved_by = Some(actor_id.to_owned());
            if let Some(text) = note {
                comment.resolution_note = Some(text.to_owned());
            }
        }

        let snapshot = comment.clone();
        thread.revision += 1;
        store.save_thread(thread)?;
        serde_json::to_value(snapshot)
            .map_err(|_| OpenspecError::new("invalid_input", "failed to serialize comment"))
    }
}
