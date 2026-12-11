//! Scope and ACL resolution for `rox.session-search`.
//!
//! Enforces two invariants:
//! 1. Only session ids returned by `Host::allowed_sessions(caller_user_id)` can
//!    ever enter search results, autocomplete suggestions, or message reads.
//! 2. Foreign sessions are indistinguishable from nonexistent sessions.

use crate::session_search::PackageError;
use crate::session_search::host::{Host, IndexedSession};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Configured search scope relative to the caller's current project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessScope {
    SameProject,
    AllAccessible,
}

/// Sessions already filtered by host ACL and optional project scope.
#[derive(Clone, Debug)]
pub struct ResolvedScope {
    pub allowlist: BTreeSet<String>,
    pub sessions: Vec<IndexedSession>,
}

/// Resolves the caller's accessible sessions after checking `sessions.read`.
pub async fn resolve_accessible_scope<H: Host>(
    host: &H,
    caller_user_id: &str,
    caller_project_id: Option<&str>,
    scope_override: Option<AccessScope>,
) -> Result<ResolvedScope, PackageError> {
    if !host.has_capability("sessions.read") {
        return Err(PackageError::new(
            "permission_denied",
            "sessions.read capability is required",
        ));
    }
    let host_allowlist = host.allowed_sessions(caller_user_id).await?;
    if host_allowlist.is_empty() {
        return Ok(ResolvedScope {
            allowlist: BTreeSet::new(),
            sessions: Vec::new(),
        });
    }
    let scope = scope_override.unwrap_or_else(|| host.config().scope);
    let loaded = host.load_indexed_sessions(&host_allowlist).await?;

    // Defense in depth: re-check allowlist membership even if a host adapter returned extra rows.
    let sessions: Vec<IndexedSession> = loaded
        .into_iter()
        .filter(|session| host_allowlist.contains(&session.session_id))
        .filter(|session| match (scope, caller_project_id) {
            (AccessScope::SameProject, Some(project_id)) => {
                session.project_id.as_deref() == Some(project_id)
            }
            _ => true,
        })
        .collect();

    let allowlist = sessions
        .iter()
        .map(|session| session.session_id.clone())
        .collect();
    Ok(ResolvedScope {
        allowlist,
        sessions,
    })
}
