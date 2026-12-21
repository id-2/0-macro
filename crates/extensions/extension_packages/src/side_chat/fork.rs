//! Core `/side` branching and side-reply operations.

use crate::side_chat::host::{ConversationMessage, ConversationOrigin, CreateChildRequest, Host};
use crate::side_chat::projection::{SideLink, child_backlink, list_side_links, record_side_link};
use crate::side_chat::title::increased_fork_title;
use crate::side_chat::{OP_PREFIX, PackageError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Parameters for branching a side conversation via `/side`.
#[derive(Clone, Debug)]
pub struct BranchRequest {
    pub caller_user_id: String,
    pub source_session_id: String,
    /// Optional explicit cut message id; defaults to the latest completed message.
    pub branch_message_id: Option<String>,
    /// Idempotency key preventing duplicate children on retry.
    pub operation_id: String,
}

/// Result returned after creating (or replaying) a side branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchResult {
    pub child_session_id: String,
    pub source_session_id: String,
    pub branch_message_id: String,
    pub title: String,
    pub copied_message_count: usize,
    pub replayed: bool,
}

fn op_key(caller_user_id: &str, operation_id: &str) -> String {
    format!("{OP_PREFIX}{caller_user_id}/{operation_id}")
}

/// Branches a conversation up to `branch_message_id` (or latest completed message)
/// into a new side conversation owned by `caller_user_id`.
///
/// Refusals (0 conversations created):
/// - missing capabilities -> `permission_denied`
/// - unauthorized caller -> `forbidden`
/// - side source -> `invalid_input` (`SIDE_SOURCE`)
/// - subagent source -> `invalid_input` (`SUBAGENT_SOURCE`)
/// - empty conversation or no completed message -> `invalid_input` (`NO_STARTED_TURN`)
pub async fn fork_side_conversation<H: Host>(
    host: &H,
    request: BranchRequest,
) -> Result<BranchResult, PackageError> {
    if !host.has_capability("sessions.read") || !host.has_capability("sessions.start") {
        return Err(PackageError::new(
            "permission_denied",
            "sessions.read and sessions.start are required",
        ));
    }

    // Check caller view access FIRST (even before idempotency replay).
    let source = host
        .get_conversation(&request.caller_user_id, &request.source_session_id)
        .await?;

    if source.origin == ConversationOrigin::Side {
        return Err(PackageError::invalid("SIDE_SOURCE"));
    }
    if source.origin == ConversationOrigin::Subagent {
        return Err(PackageError::invalid("SUBAGENT_SOURCE"));
    }

    // Idempotent replay by (caller, operation_id).
    let key = op_key(&request.caller_user_id, &request.operation_id);
    if let Some(existing) = host.storage_get(&key).await?
        && let Ok(mut prev) = serde_json::from_value::<BranchResult>(existing.value)
    {
        prev.replayed = true;
        return Ok(prev);
    }

    // Enforce max links cap per source conversation.
    let existing_links = list_side_links(host, &source.session_id).await?;
    if existing_links.len() >= host.config().max_links_per_source {
        return Err(PackageError::new(
            "quota_exceeded",
            "maximum side branches reached for this conversation",
        ));
    }

    // Resolve cut point among completed messages.
    let completed: Vec<ConversationMessage> = source
        .messages
        .iter()
        .filter(|m| m.completed)
        .cloned()
        .collect();
    if completed.is_empty() {
        return Err(PackageError::invalid("NO_STARTED_TURN"));
    }

    let cut_idx = match request.branch_message_id.as_deref() {
        Some(target_id) => completed
            .iter()
            .position(|m| m.message_id == target_id)
            .ok_or_else(|| PackageError::new("not_found", "branch message not found in source"))?,
        None => completed.len() - 1,
    };
    let inherited = completed[..=cut_idx].to_vec();
    let branch_message_id = inherited[cut_idx].message_id.clone();

    let taken: BTreeSet<String> = host
        .list_titles(&request.caller_user_id)
        .await?
        .into_iter()
        .collect();
    let child_title = increased_fork_title(&source.title, &taken);

    let child = host
        .create_side_conversation(CreateChildRequest {
            owner_user_id: request.caller_user_id.clone(),
            source_session_id: source.session_id.clone(),
            branch_message_id: branch_message_id.clone(),
            title: child_title,
            inherited_messages: inherited.clone(),
            operation_id: request.operation_id.clone(),
        })
        .await?;

    let link = SideLink {
        source_id: source.session_id.clone(),
        child_id: child.session_id.clone(),
        branch_message_id: branch_message_id.clone(),
        title: child.title.clone(),
        created_at: host.now_iso(),
        closed: false,
    };
    record_side_link(host, &link).await?;

    let result = BranchResult {
        child_session_id: child.session_id,
        source_session_id: source.session_id,
        branch_message_id,
        title: child.title,
        copied_message_count: inherited.len(),
        replayed: false,
    };
    let val = serde_json::to_value(&result)
        .map_err(|e| PackageError::new("host_unavailable", format!("serialize result: {e}")))?;
    host.storage_set(&key, val).await?;
    Ok(result)
}

/// Sends a reply strictly inside a side conversation, verifying it is a known side branch
/// so the main dialog is guaranteed untouched.
pub async fn reply_in_side_branch<H: Host>(
    host: &H,
    caller_user_id: &str,
    child_session_id: &str,
    text: &str,
) -> Result<ConversationMessage, PackageError> {
    if !host.has_capability("sessions.write") {
        return Err(PackageError::new(
            "permission_denied",
            "sessions.write is required",
        ));
    }
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(PackageError::invalid("reply text must not be empty"));
    }
    let Some(_link) = child_backlink(host, child_session_id).await? else {
        return Err(PackageError::new(
            "not_found",
            "target is not a side conversation",
        ));
    };
    host.append_message(caller_user_id, child_session_id, trimmed)
        .await
}
