//! Idempotent fork of a shared session's finished history when `allow_fork` is enabled.

use crate::session_collab::audit::{AuditAction, record_audit};
use crate::session_collab::host::Host;
use crate::session_collab::policy::check_fork_access;
use crate::session_collab::shares::load_share;
use crate::session_collab::{FORKS_PREFIX, PackageError};
use serde::{Deserialize, Serialize};

/// Parameters for forking a shared session.
#[derive(Clone, Debug)]
pub struct ForkRequest {
    pub actor_user_id: String,
    pub source_session_id: String,
    pub operation_id: String,
}

/// Result of creating (or replaying) a fork copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkResult {
    pub child_session_id: String,
    pub source_session_id: String,
    pub owner_user_id: String,
    pub copied_messages: usize,
    pub replayed: bool,
}

fn fork_op_key(actor_user_id: &str, source_session_id: &str, operation_id: &str) -> String {
    format!("{FORKS_PREFIX}{actor_user_id}/{source_session_id}/{operation_id}")
}

/// Forks the finished history of a shared session into an owned copy for `actor_user_id`.
/// Refuses immediately with `fork_refused` (and audits) when `allow_fork` is `false` or share is revoked.
pub async fn fork_shared_session<H: Host>(
    host: &H,
    request: ForkRequest,
) -> Result<ForkResult, PackageError> {
    if !host.has_capability("sessions.start") || !host.has_capability("sessions.read") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.read and sessions.start capabilities are required",
        ));
    }

    let grant = load_share(host, &request.source_session_id, &request.actor_user_id).await?;
    let valid = match check_fork_access(grant.as_ref(), host.now_epoch_secs()) {
        Ok(g) => g,
        Err(err) => {
            let _ = record_audit(
                host,
                &request.source_session_id,
                &request.actor_user_id,
                &request.actor_user_id,
                AuditAction::ForkRefused,
                grant.as_ref().map(|g| g.tier),
            )
            .await;
            return Err(err);
        }
    };

    let key = fork_op_key(
        &request.actor_user_id,
        &request.source_session_id,
        &request.operation_id,
    );
    if let Some(stored) = host.storage_get(&key).await?
        && let Ok(mut prev) = serde_json::from_value::<ForkResult>(stored.value)
    {
        prev.replayed = true;
        return Ok(prev);
    }

    let source = host.get_session(&request.source_session_id).await?;
    let copy_title = format!("{} (Copy)", source.title);
    let copied_messages = source.finished_messages.len();
    let forked = host
        .create_forked_session(
            &request.actor_user_id,
            &source.session_id,
            &copy_title,
            source.finished_messages,
        )
        .await?;

    let result = ForkResult {
        child_session_id: forked.session_id,
        source_session_id: source.session_id,
        owner_user_id: forked.owner_user_id,
        copied_messages,
        replayed: false,
    };
    let val = serde_json::to_value(&result)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&key, val).await?;
    record_audit(
        host,
        &request.source_session_id,
        &request.actor_user_id,
        &request.actor_user_id,
        AuditAction::Fork,
        Some(valid.tier),
    )
    .await?;
    Ok(result)
}
