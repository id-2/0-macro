//! Phrase search, ACL-filtered autocomplete suggestions, and bounded message reading.

use crate::session_search::acl::{AccessScope, resolve_accessible_scope};
use crate::session_search::host::{Host, IndexedMessage};
use crate::session_search::{MAX_READ_WINDOW, MAX_RESULTS_HARD_CAP, PackageError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Jump locator pointing directly to a matched message in a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GotoTarget {
    pub session_id: String,
    pub message_id: String,
    pub seq: u64,
}

/// One matched message hit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub session_id: String,
    pub session_title: String,
    pub message_id: String,
    pub role: String,
    pub snippet: String,
    pub created_at: String,
    pub goto: GotoTarget,
}

/// Response of `session-search` and `session-event-search`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub hits: Vec<SearchHit>,
    pub capped: bool,
}

/// One autocomplete suggestion derived strictly from accessible sessions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub text: String,
    pub session_id: String,
    pub message_id: String,
}

/// Result of `session-event-read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventReadResult {
    pub session_id: String,
    pub session_title: String,
    pub focus_message_id: String,
    pub messages: Vec<IndexedMessage>,
}

fn normalize_query(raw: &str) -> Result<String, PackageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PackageError::invalid("query must not be empty"));
    }
    if trimmed.len() > 256 {
        return Err(PackageError::invalid("query exceeds 256 bytes"));
    }
    Ok(trimmed.to_owned())
}

fn make_snippet(text: &str, needle_lower: &str, context_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let hit_idx = lines
        .iter()
        .position(|line| line.to_lowercase().contains(needle_lower))
        .unwrap_or(0);
    let start = hit_idx.saturating_sub(context_lines);
    let end = (hit_idx + context_lines + 1).min(lines.len());
    let joined = lines[start..end].join("\n");
    if joined.chars().count() > 280 {
        let truncated: String = joined.chars().take(277).collect();
        format!("{truncated}...")
    } else {
        joined
    }
}

/// Searches accessible sessions by phrase (at most one best hit per session, excluding `exclude_session_id`).
pub async fn search_sessions<H: Host>(
    host: &H,
    caller_user_id: &str,
    caller_project_id: Option<&str>,
    exclude_session_id: Option<&str>,
    query_raw: &str,
    scope_override: Option<AccessScope>,
) -> Result<SearchResponse, PackageError> {
    let query = normalize_query(query_raw)?;
    let needle_lower = query.to_lowercase();
    let cfg = host.config();
    let cap = cfg.max_search_results.clamp(1, MAX_RESULTS_HARD_CAP);
    let resolved =
        resolve_accessible_scope(host, caller_user_id, caller_project_id, scope_override).await?;

    let mut hits = Vec::new();
    let mut capped = false;

    for session in resolved.sessions {
        if exclude_session_id == Some(session.session_id.as_str()) {
            continue;
        }
        if let Some(msg) = session
            .messages
            .iter()
            .rev()
            .find(|m| m.text.to_lowercase().contains(&needle_lower))
        {
            if hits.len() >= cap {
                capped = true;
                break;
            }
            hits.push(SearchHit {
                session_id: session.session_id.clone(),
                session_title: session.title.clone(),
                message_id: msg.message_id.clone(),
                role: msg.role.clone(),
                snippet: make_snippet(&msg.text, &needle_lower, cfg.highlight_context_lines),
                created_at: msg.created_at.clone(),
                goto: GotoTarget {
                    session_id: session.session_id.clone(),
                    message_id: msg.message_id.clone(),
                    seq: msg.seq,
                },
            });
        }
    }

    Ok(SearchResponse {
        query,
        hits,
        capped,
    })
}

/// Searches individual messages across accessible sessions (or one target session).
/// If `target_session_id` is provided and not in the caller's allowlist, returns `opaque_not_found`.
pub async fn search_events<H: Host>(
    host: &H,
    caller_user_id: &str,
    caller_project_id: Option<&str>,
    target_session_id: Option<&str>,
    query_raw: &str,
    scope_override: Option<AccessScope>,
) -> Result<SearchResponse, PackageError> {
    let query = normalize_query(query_raw)?;
    let needle_lower = query.to_lowercase();
    let cfg = host.config();
    let cap = cfg.max_search_results.clamp(1, MAX_RESULTS_HARD_CAP);
    let resolved =
        resolve_accessible_scope(host, caller_user_id, caller_project_id, scope_override).await?;

    if let Some(target) = target_session_id
        && !resolved.allowlist.contains(target)
    {
        return Err(PackageError::opaque_not_found());
    }

    let mut hits = Vec::new();
    let mut capped = false;

    for session in resolved.sessions {
        if target_session_id.is_some_and(|t| t != session.session_id) {
            continue;
        }
        for msg in &session.messages {
            if msg.text.to_lowercase().contains(&needle_lower) {
                if hits.len() >= cap {
                    capped = true;
                    break;
                }
                hits.push(SearchHit {
                    session_id: session.session_id.clone(),
                    session_title: session.title.clone(),
                    message_id: msg.message_id.clone(),
                    role: msg.role.clone(),
                    snippet: make_snippet(&msg.text, &needle_lower, cfg.highlight_context_lines),
                    created_at: msg.created_at.clone(),
                    goto: GotoTarget {
                        session_id: session.session_id.clone(),
                        message_id: msg.message_id.clone(),
                        seq: msg.seq,
                    },
                });
            }
        }
        if capped {
            break;
        }
    }

    Ok(SearchResponse {
        query,
        hits,
        capped,
    })
}

/// Returns autocomplete suggestions for `prefix` strictly from accessible sessions.
/// Foreign-scope messages never enter the suggestion pool.
pub async fn suggest_prefixes<H: Host>(
    host: &H,
    caller_user_id: &str,
    caller_project_id: Option<&str>,
    prefix_raw: &str,
    limit: usize,
) -> Result<Vec<Suggestion>, PackageError> {
    let prefix = prefix_raw.trim();
    if prefix.is_empty() {
        return Ok(Vec::new());
    }
    let prefix_lower = prefix.to_lowercase();
    let cap = limit.clamp(1, MAX_RESULTS_HARD_CAP);
    let resolved = resolve_accessible_scope(host, caller_user_id, caller_project_id, None).await?;

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();

    for session in resolved.sessions {
        for msg in &session.messages {
            for token in msg
                .text
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
            {
                if token.is_empty() {
                    continue;
                }
                let lower = token.to_lowercase();
                if lower.starts_with(&prefix_lower) && seen.insert(lower) {
                    out.push(Suggestion {
                        text: token.to_owned(),
                        session_id: session.session_id.clone(),
                        message_id: msg.message_id.clone(),
                    });
                    if out.len() >= cap {
                        return Ok(out);
                    }
                }
            }
        }
    }

    Ok(out)
}

/// Reads a single matched message and a bounded window of neighboring messages.
/// Both foreign and nonexistent sessions return `PackageError::opaque_not_found()`.
pub async fn read_event_window<H: Host>(
    host: &H,
    caller_user_id: &str,
    caller_project_id: Option<&str>,
    session_id: &str,
    message_id: &str,
    window: usize,
) -> Result<EventReadResult, PackageError> {
    let resolved = resolve_accessible_scope(
        host,
        caller_user_id,
        caller_project_id,
        Some(AccessScope::AllAccessible),
    )
    .await?;

    let session = resolved
        .sessions
        .into_iter()
        .find(|s| s.session_id == session_id)
        .ok_or_else(PackageError::opaque_not_found)?;

    let idx = session
        .messages
        .iter()
        .position(|m| m.message_id == message_id)
        .ok_or_else(PackageError::opaque_not_found)?;

    let clamped = window.min(MAX_READ_WINDOW);
    let start = idx.saturating_sub(clamped);
    let end = (idx + clamped + 1).min(session.messages.len());

    Ok(EventReadResult {
        session_id: session.session_id,
        session_title: session.title,
        focus_message_id: message_id.to_owned(),
        messages: session.messages[start..end].to_vec(),
    })
}
