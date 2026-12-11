//! Append-only sanitized audit trail for `rox.agent.session-collab`.

use crate::session_collab::host::Host;
use crate::session_collab::policy::AccessTier;
use crate::session_collab::{AUDIT_PREFIX, PackageError};
use serde::{Deserialize, Serialize};

/// Auditable collaboration actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuditAction {
    Grant,
    TierChange,
    Revoke,
    PromptAccepted,
    PromptRefused,
    Fork,
    ForkRefused,
    ReentryRefused,
}

/// One sanitized audit record stored under `audit/<session_id>/<seq>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRow {
    pub seq: u64,
    pub session_id: String,
    pub actor_user_id: String,
    pub target_user_id: String,
    pub action: AuditAction,
    pub tier: Option<AccessTier>,
    pub timestamp: u64,
}

fn audit_prefix(session_id: &str) -> String {
    format!("{AUDIT_PREFIX}{session_id}/")
}

/// Appends one audit row for `session_id`. Never stores prompt contents or secrets.
pub async fn record_audit<H: Host>(
    host: &H,
    session_id: &str,
    actor_user_id: &str,
    target_user_id: &str,
    action: AuditAction,
    tier: Option<AccessTier>,
) -> Result<AuditRow, PackageError> {
    let existing = host.storage_list(&audit_prefix(session_id), 1000).await?;
    let next_seq = (existing.len() as u64) + 1;
    let row = AuditRow {
        seq: next_seq,
        session_id: session_id.to_owned(),
        actor_user_id: actor_user_id.to_owned(),
        target_user_id: target_user_id.to_owned(),
        action,
        tier,
        timestamp: host.now_epoch_secs(),
    };
    let key = format!("{}{:06}", audit_prefix(session_id), next_seq);
    let val = serde_json::to_value(&row)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&key, val).await?;
    Ok(row)
}

/// Lists all audit rows for `session_id` in ascending sequence order.
pub async fn list_audit<H: Host>(
    host: &H,
    session_id: &str,
) -> Result<Vec<AuditRow>, PackageError> {
    let keys = host.storage_list(&audit_prefix(session_id), 1000).await?;
    let mut rows = Vec::new();
    for key in keys {
        if let Some(stored) = host.storage_get(&key).await?
            && let Ok(row) = serde_json::from_value::<AuditRow>(stored.value)
        {
            rows.push(row);
        }
    }
    rows.sort_by_key(|r| r.seq);
    Ok(rows)
}
