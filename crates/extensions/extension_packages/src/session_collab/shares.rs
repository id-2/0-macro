//! Share lifecycle: grant, update tier/fork switch, open viewer stream, limited write, and immediate revoke.

use crate::session_collab::audit::{AuditAction, record_audit};
use crate::session_collab::host::Host;
use crate::session_collab::policy::{
    AccessTier, ShareGrant, check_read_access, check_write_access,
};
use crate::session_collab::{PackageError, SHARES_PREFIX};
use serde::{Deserialize, Serialize};

/// Parameters to grant a share to another user.
#[derive(Clone, Debug)]
pub struct GrantRequest {
    pub owner_user_id: String,
    pub session_id: String,
    pub grantee_user_id: String,
    pub tier: AccessTier,
    pub allow_fork: bool,
    pub ttl_hours: Option<u32>,
}

/// Snapshot returned when a viewer opens a shared session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSharedResult {
    pub session_id: String,
    pub title: String,
    pub tier: AccessTier,
    pub allow_fork: bool,
    pub stream_id: String,
    pub finished_messages: Vec<String>,
}

pub fn share_key(session_id: &str, grantee_user_id: &str) -> String {
    format!("{SHARES_PREFIX}{session_id}/{grantee_user_id}")
}

pub async fn load_share<H: Host>(
    host: &H,
    session_id: &str,
    grantee_user_id: &str,
) -> Result<Option<ShareGrant>, PackageError> {
    let Some(stored) = host
        .storage_get(&share_key(session_id, grantee_user_id))
        .await?
    else {
        return Ok(None);
    };
    let grant = serde_json::from_value::<ShareGrant>(stored.value)
        .map_err(|e| PackageError::new("host_unavailable", "corrupt_share", format!("{e}")))?;
    Ok(Some(grant))
}

/// Lists all shares (active and revoked) stored for `session_id`.
pub async fn list_shares<H: Host>(
    host: &H,
    session_id: &str,
) -> Result<Vec<ShareGrant>, PackageError> {
    let prefix = format!("{SHARES_PREFIX}{session_id}/");
    let keys = host.storage_list(&prefix, 200).await?;
    let mut out = Vec::new();
    for key in keys {
        if let Some(stored) = host.storage_get(&key).await?
            && let Ok(grant) = serde_json::from_value::<ShareGrant>(stored.value)
        {
            out.push(grant);
        }
    }
    out.sort_by(|a, b| a.grantee_user_id.cmp(&b.grantee_user_id));
    Ok(out)
}

/// Grants a new share on a session the caller owns.
pub async fn grant_share<H: Host>(
    host: &H,
    request: GrantRequest,
) -> Result<ShareGrant, PackageError> {
    if !host.has_capability("sessions.write") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.write capability is required",
        ));
    }
    if request.grantee_user_id.trim().is_empty() || request.grantee_user_id == request.owner_user_id
    {
        return Err(PackageError::invalid("grantee must be another user"));
    }
    let session = host.get_session(&request.session_id).await?;
    if session.owner_user_id != request.owner_user_id {
        return Err(PackageError::new(
            "forbidden",
            "not_owner",
            "only the session owner can share this session",
        ));
    }

    let existing = list_shares(host, &request.session_id).await?;
    let active_count = existing.iter().filter(|g| g.revoked_at.is_none()).count();
    let replacing_active = existing
        .iter()
        .any(|g| g.grantee_user_id == request.grantee_user_id && g.revoked_at.is_none());
    if !replacing_active && active_count >= host.config().max_active_shares {
        return Err(PackageError::new(
            "quota_exceeded",
            "max_active_shares",
            "maximum active shares reached for this session",
        ));
    }

    let now = host.now_epoch_secs();
    let ttl_hours = request
        .ttl_hours
        .unwrap_or_else(|| host.config().share_ttl_hours);
    let expires_at = if ttl_hours == 0 {
        None
    } else {
        Some(now.saturating_add(u64::from(ttl_hours) * 3600))
    };

    let grant = ShareGrant {
        session_id: request.session_id.clone(),
        owner_user_id: request.owner_user_id.clone(),
        grantee_user_id: request.grantee_user_id.clone(),
        tier: request.tier,
        allow_fork: request.allow_fork,
        granted_at: now,
        expires_at,
        revoked_at: None,
    };
    let val = serde_json::to_value(&grant)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&share_key(&grant.session_id, &grant.grantee_user_id), val)
        .await?;
    record_audit(
        host,
        &grant.session_id,
        &grant.owner_user_id,
        &grant.grantee_user_id,
        AuditAction::Grant,
        Some(grant.tier),
    )
    .await?;
    Ok(grant)
}

/// Updates an active share's tier and/or fork switch (owner only).
pub async fn update_share<H: Host>(
    host: &H,
    owner_user_id: &str,
    session_id: &str,
    grantee_user_id: &str,
    tier: AccessTier,
    allow_fork: bool,
) -> Result<ShareGrant, PackageError> {
    if !host.has_capability("sessions.write") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.write capability is required",
        ));
    }
    let session = host.get_session(session_id).await?;
    if session.owner_user_id != owner_user_id {
        return Err(PackageError::new(
            "forbidden",
            "not_owner",
            "only the session owner can modify shares",
        ));
    }
    let mut grant = load_share(host, session_id, grantee_user_id)
        .await?
        .ok_or_else(|| PackageError::new("not_found", "share_not_found", "share not found"))?;
    if grant.is_revoked() {
        return Err(PackageError::new(
            "forbidden",
            "revoked",
            "cannot update a revoked share; issue a new grant",
        ));
    }
    grant.tier = tier;
    grant.allow_fork = allow_fork;
    let val = serde_json::to_value(&grant)
        .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
    host.storage_set(&share_key(session_id, grantee_user_id), val)
        .await?;
    record_audit(
        host,
        session_id,
        owner_user_id,
        grantee_user_id,
        AuditAction::TierChange,
        Some(tier),
    )
    .await?;
    Ok(grant)
}

/// Revokes a grantee's access, immediately closes all active viewer streams, and audits the revoke.
pub async fn revoke_share<H: Host>(
    host: &H,
    owner_user_id: &str,
    session_id: &str,
    grantee_user_id: &str,
) -> Result<usize, PackageError> {
    if !host.has_capability("sessions.write") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.write capability is required",
        ));
    }
    let session = host.get_session(session_id).await?;
    if session.owner_user_id != owner_user_id {
        return Err(PackageError::new(
            "forbidden",
            "not_owner",
            "only the session owner can revoke access",
        ));
    }
    let mut grant = load_share(host, session_id, grantee_user_id)
        .await?
        .ok_or_else(|| PackageError::new("not_found", "share_not_found", "share not found"))?;
    if grant.revoked_at.is_none() {
        grant.revoked_at = Some(host.now_epoch_secs());
        let val = serde_json::to_value(&grant)
            .map_err(|e| PackageError::new("host_unavailable", "serialize", format!("{e}")))?;
        host.storage_set(&share_key(session_id, grantee_user_id), val)
            .await?;
    }
    let closed_streams = host
        .close_viewer_streams(session_id, grantee_user_id)
        .await?;
    record_audit(
        host,
        session_id,
        owner_user_id,
        grantee_user_id,
        AuditAction::Revoke,
        Some(grant.tier),
    )
    .await?;
    Ok(closed_streams)
}

/// Opens a shared session for a viewer, returning finished history + live stream handle.
/// Blocks immediately if the share was revoked or expired, auditing refused re-entry.
pub async fn open_shared_session<H: Host>(
    host: &H,
    viewer_user_id: &str,
    session_id: &str,
) -> Result<OpenSharedResult, PackageError> {
    if !host.has_capability("sessions.read") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.read capability is required",
        ));
    }
    let grant = load_share(host, session_id, viewer_user_id).await?;
    let valid = match check_read_access(grant.as_ref(), host.now_epoch_secs()) {
        Ok(g) => g,
        Err(err) => {
            if err.reason == "revoked" || err.reason == "share_expired" {
                let _ = record_audit(
                    host,
                    session_id,
                    viewer_user_id,
                    viewer_user_id,
                    AuditAction::ReentryRefused,
                    grant.as_ref().map(|g| g.tier),
                )
                .await;
            }
            return Err(err);
        }
    };
    let session = host.get_session(session_id).await?;
    let stream_id = host.open_viewer_stream(session_id, viewer_user_id).await?;
    Ok(OpenSharedResult {
        session_id: session.session_id,
        title: session.title,
        tier: valid.tier,
        allow_fork: valid.allow_fork,
        stream_id,
        finished_messages: session.finished_messages,
    })
}

/// Submits a prompt on a shared session. Refuses view-only shares with `write_refused` and audits.
pub async fn submit_shared_prompt<H: Host>(
    host: &H,
    actor_user_id: &str,
    session_id: &str,
    prompt: &str,
) -> Result<String, PackageError> {
    if !host.has_capability("sessions.write") {
        return Err(PackageError::new(
            "permission_denied",
            "permission_denied",
            "sessions.write capability is required",
        ));
    }
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return Err(PackageError::invalid("prompt must not be empty"));
    }
    let grant = load_share(host, session_id, actor_user_id).await?;
    match check_write_access(grant.as_ref(), host.now_epoch_secs()) {
        Ok(valid) => {
            let msg_id = host
                .submit_prompt(session_id, actor_user_id, trimmed)
                .await?;
            record_audit(
                host,
                session_id,
                actor_user_id,
                actor_user_id,
                AuditAction::PromptAccepted,
                Some(valid.tier),
            )
            .await?;
            Ok(msg_id)
        }
        Err(err) => {
            let _ = record_audit(
                host,
                session_id,
                actor_user_id,
                actor_user_id,
                AuditAction::PromptRefused,
                grant.as_ref().map(|g| g.tier),
            )
            .await;
            Err(err)
        }
    }
}
