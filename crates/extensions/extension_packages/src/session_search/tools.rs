//! Agent tool handlers for `rox.session-search`.

use crate::session_search::host::Host;
use crate::session_search::query::{read_event_window, search_events, search_sessions};
use crate::session_search::{PackageError, RECENT_PREFIX, ToolCall};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SessionSearchInput {
    query: String,
    project_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EventSearchInput {
    query: String,
    session_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EventReadInput {
    session_id: String,
    message_id: String,
    #[serde(default = "default_window")]
    window: usize,
}

fn default_window() -> usize {
    2
}

fn recent_key(query: &str) -> String {
    let slug: String = query
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(40)
        .collect::<String>()
        .to_lowercase();
    format!(
        "{RECENT_PREFIX}{}",
        if slug.is_empty() { "q" } else { &slug }
    )
}

pub async fn session_search<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let input: SessionSearchInput = serde_json::from_value(call.input.clone())
        .map_err(|e| PackageError::invalid(format!("invalid session-search input: {e}")))?;
    let project = input.project_id.as_deref().or(call.project_id.as_deref());
    let response = search_sessions(
        host,
        &call.caller_user_id,
        project,
        call.session_id.as_deref(),
        &input.query,
        None,
    )
    .await?;
    let _ = host
        .storage_set(
            &recent_key(&response.query),
            json!({ "query": response.query, "hitCount": response.hits.len() }),
        )
        .await;
    serde_json::to_value(response)
        .map_err(|e| PackageError::new("host_unavailable", format!("serialize failed: {e}")))
}

pub async fn session_event_search<H: Host>(
    host: &H,
    call: &ToolCall,
) -> Result<Value, PackageError> {
    let input: EventSearchInput = serde_json::from_value(call.input.clone())
        .map_err(|e| PackageError::invalid(format!("invalid session-event-search input: {e}")))?;
    let response = search_events(
        host,
        &call.caller_user_id,
        call.project_id.as_deref(),
        input.session_id.as_deref(),
        &input.query,
        None,
    )
    .await?;
    serde_json::to_value(response)
        .map_err(|e| PackageError::new("host_unavailable", format!("serialize failed: {e}")))
}

pub async fn session_event_read<H: Host>(host: &H, call: &ToolCall) -> Result<Value, PackageError> {
    let input: EventReadInput = serde_json::from_value(call.input.clone())
        .map_err(|e| PackageError::invalid(format!("invalid session-event-read input: {e}")))?;
    let result = read_event_window(
        host,
        &call.caller_user_id,
        call.project_id.as_deref(),
        &input.session_id,
        &input.message_id,
        input.window,
    )
    .await?;
    serde_json::to_value(result)
        .map_err(|e| PackageError::new("host_unavailable", format!("serialize failed: {e}")))
}
