//! Access tiers, share grant model, and pure policy enforcement for `rox.agent.session-collab`.

use crate::session_collab::PackageError;
use serde::{Deserialize, Serialize};

/// Collaboration access tier mapped onto Rox `AccessLevel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessTier {
    /// Read-only viewer; writes are always refused.
    View,
    /// Limited write; prompts accepted (tool calls remain gated by owner approval in Rox).
    Write,
}

/// Persisted share grant for `(session_id, grantee_user_id)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareGrant {
    pub session_id: String,
    pub owner_user_id: String,
    pub grantee_user_id: String,
    pub tier: AccessTier,
    /// Independent fork switch: `false` refuses fork even when `tier == View` or `Write`.
    pub allow_fork: bool,
    pub granted_at: u64,
    /// Optional expiry epoch seconds (`None` = no expiry).
    pub expires_at: Option<u64>,
    /// Set immediately upon revocation; blocks all re-entry, writes, and forks.
    pub revoked_at: Option<u64>,
}

impl ShareGrant {
    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_expired(&self, now_secs: u64) -> bool {
        self.expires_at.is_some_and(|exp| now_secs >= exp)
    }
}

/// Verifies read/view access for a share grant.
pub fn check_read_access(
    grant: Option<&ShareGrant>,
    now_secs: u64,
) -> Result<&ShareGrant, PackageError> {
    let grant = grant.ok_or_else(|| {
        PackageError::new("forbidden", "share_not_found", "no share exists for caller")
    })?;
    if grant.is_revoked() {
        return Err(PackageError::new(
            "forbidden",
            "revoked",
            "access to this session was revoked",
        ));
    }
    if grant.is_expired(now_secs) {
        return Err(PackageError::new(
            "forbidden",
            "share_expired",
            "this share has expired",
        ));
    }
    Ok(grant)
}

/// Verifies limited-write access. `AccessTier::View` is unconditionally refused.
pub fn check_write_access(
    grant: Option<&ShareGrant>,
    now_secs: u64,
) -> Result<&ShareGrant, PackageError> {
    let grant = check_read_access(grant, now_secs)?;
    if grant.tier != AccessTier::Write {
        return Err(PackageError::new(
            "forbidden",
            "write_refused",
            "this share is view only",
        ));
    }
    Ok(grant)
}

/// Verifies fork permission. Requires active share AND `allow_fork == true`.
pub fn check_fork_access(
    grant: Option<&ShareGrant>,
    now_secs: u64,
) -> Result<&ShareGrant, PackageError> {
    let grant = check_read_access(grant, now_secs)?;
    if !grant.allow_fork {
        return Err(PackageError::new(
            "forbidden",
            "fork_refused",
            "the owner did not allow copies",
        ));
    }
    Ok(grant)
}
