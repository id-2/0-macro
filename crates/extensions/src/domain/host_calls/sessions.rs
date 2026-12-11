//! Session v0.2 host-call adapters: `sessions.fork` (D03), `sessions.import` (D19),
//! `sessions.rename` (D20), and `sessions.share` / revoke over `entity_access` (D14).

use crate::domain::authority::capability::{Capability, ObjectKind, Target};
use crate::domain::authority::decide::{Broker, Decision, DenyCode};
use crate::domain::authority::ids::{PackageId, TeamId};
use crate::domain::authority::model::Actor;
use crate::domain::models::ErrorCode;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

/// Maximum compressed archive bytes for `sessions.import` (10 MiB).
pub const MAX_IMPORT_COMPRESSED_BYTES: usize = 10 * 1024 * 1024;
/// Maximum total uncompressed bytes across all entries in `sessions.import` (32 MiB).
pub const MAX_IMPORT_UNCOMPRESSED_BYTES: usize = 32 * 1024 * 1024;
/// Maximum uncompressed bytes for a single archive entry (4 MiB).
pub const MAX_IMPORT_ENTRY_BYTES: usize = 4 * 1024 * 1024;
/// Maximum number of entries in an imported archive.
pub const MAX_IMPORT_ENTRIES: usize = 500;
/// Maximum allowed decompression ratio (`uncompressed / compressed`).
pub const MAX_IMPORT_COMPRESSION_RATIO: usize = 100;
/// Maximum number of turns imported into one session.
pub const MAX_IMPORT_TURNS: usize = 2_000;
/// Maximum length of a session title in `sessions.rename`.
pub const MAX_SESSION_TITLE_CHARS: usize = 200;

/// Access mode for `sessions.share` over `entity_access` (D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionShareMode {
    /// Read-only view of the session.
    ReadOnly,
    /// Read + fork into caller's own child session.
    Fork,
    /// Interactive write / prompt access.
    Write,
}

/// Request to fork an existing session up to a turn (D03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionForkRequest {
    /// Source session id.
    pub source_session_id: Uuid,
    /// Team that will own the forked session.
    pub team_id: TeamId,
    /// Optional turn cutoff (inclusive). `None` forks the full history.
    #[serde(default)]
    pub up_to_turn: Option<u32>,
    /// Optional title for the forked session.
    #[serde(default)]
    pub title: Option<String>,
}

/// Result of `sessions.fork`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionForkResponse {
    /// Newly created child session id.
    pub session_id: Uuid,
    /// Recorded parent lineage (`agent_session_source.acting_session_id`).
    pub acting_session_id: Uuid,
    /// Number of copied turns.
    pub copied_turns: u32,
}

/// Metadata of one archive entry checked before extraction in `sessions.import` (D19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportArchiveEntry {
    /// Relative path inside the archive.
    pub path: String,
    /// Uncompressed size in bytes.
    pub uncompressed_bytes: usize,
    /// Whether the entry is a symlink or hardlink (always rejected).
    #[serde(default)]
    pub is_link: bool,
}

/// One conversation turn to import into a new session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportedTurn {
    /// Role (`user` or `assistant`).
    pub role: String,
    /// Turn text.
    pub text: String,
}

/// Request for `sessions.import` (D19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionImportRequest {
    /// Target team.
    pub team_id: TeamId,
    /// Title of the imported session.
    pub title: String,
    /// Compressed archive byte size (checked against [`MAX_IMPORT_COMPRESSED_BYTES`]).
    pub compressed_bytes: usize,
    /// Archive entries validated against zip-slip and decompression bombs.
    pub archive_entries: Vec<ImportArchiveEntry>,
    /// Parsed conversation turns to persist.
    pub turns: Vec<ImportedTurn>,
}

/// Result of `sessions.import`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionImportResponse {
    /// Newly created session id.
    pub session_id: Uuid,
    /// Number of imported turns.
    pub imported_turns: usize,
}

/// Request for `sessions.rename` (D20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRenameRequest {
    /// Target session id.
    pub session_id: Uuid,
    /// New title (1..=200 chars, no control characters).
    pub title: String,
}

/// Request to grant or update a session share over `entity_access` (D14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionShareRequest {
    /// Session id.
    pub session_id: Uuid,
    /// Grantee user id.
    pub grantee_user_id: String,
    /// Granted mode (`read_only`, `fork`, `write`).
    pub mode: SessionShareMode,
}

/// Request to revoke a session share over `entity_access` (D14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRevokeShareRequest {
    /// Session id.
    pub session_id: Uuid,
    /// Grantee user id whose access is revoked.
    pub grantee_user_id: String,
}

/// Current share record over `entity_access`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionShareGrant {
    /// Session id.
    pub session_id: Uuid,
    /// Grantee user id.
    pub grantee_user_id: String,
    /// Effective share mode.
    pub mode: SessionShareMode,
}

/// Core session command port implemented by `crates/agent_session` + `crates/entity_access`.
#[async_trait]
pub trait SessionCommandsPort: Send + Sync {
    /// Resolve project/team ownership of a session if the caller can access it.
    async fn session_scope(
        &self,
        actor: &Actor,
        session_id: Uuid,
    ) -> Result<Option<(Option<Uuid>, Option<TeamId>)>, ErrorCode>;

    /// Fork `source_session_id` up to `up_to_turn`, writing `acting_session_id = source_session_id`.
    async fn fork_session(
        &self,
        actor: &Actor,
        request: &SessionForkRequest,
    ) -> Result<SessionForkResponse, ErrorCode>;

    /// Create a new session populated with validated imported turns.
    async fn import_session(
        &self,
        actor: &Actor,
        request: &SessionImportRequest,
    ) -> Result<SessionImportResponse, ErrorCode>;

    /// Rename an existing session.
    async fn rename_session(
        &self,
        actor: &Actor,
        session_id: Uuid,
        title: &str,
    ) -> Result<(), ErrorCode>;

    /// Caller's own access tier on `session_id` (used to enforce non-escalation).
    async fn caller_share_ceiling(
        &self,
        actor: &Actor,
        session_id: Uuid,
    ) -> Result<Option<SessionShareMode>, ErrorCode>;

    /// Grant or update an `entity_access` row for `(session_id, grantee)`.
    async fn upsert_share(
        &self,
        actor: &Actor,
        session_id: Uuid,
        grantee_user_id: &str,
        mode: SessionShareMode,
    ) -> Result<SessionShareGrant, ErrorCode>;

    /// Revoke an `entity_access` row for `(session_id, grantee)`.
    async fn revoke_share(
        &self,
        actor: &Actor,
        session_id: Uuid,
        grantee_user_id: &str,
    ) -> Result<bool, ErrorCode>;
}

/// Validate archive entries against zip-slip path traversal, symlinks, and decompression bombs.
///
/// # Errors
///
/// Returns [`ErrorCode::InvalidInput`] on zip-slip/link/malformed paths or [`ErrorCode::QuotaExceeded`]
/// when byte, entry count, or compression ratio bounds are exceeded.
pub fn validate_import_archive(
    compressed_bytes: usize,
    entries: &[ImportArchiveEntry],
) -> Result<usize, ErrorCode> {
    if compressed_bytes == 0 || compressed_bytes > MAX_IMPORT_COMPRESSED_BYTES {
        return Err(ErrorCode::QuotaExceeded);
    }
    if entries.is_empty() || entries.len() > MAX_IMPORT_ENTRIES {
        return Err(ErrorCode::QuotaExceeded);
    }

    let mut total_uncompressed = 0usize;
    for entry in entries {
        if entry.is_link {
            return Err(ErrorCode::InvalidInput);
        }
        if !is_safe_archive_path(&entry.path) {
            return Err(ErrorCode::InvalidInput);
        }
        if entry.uncompressed_bytes > MAX_IMPORT_ENTRY_BYTES {
            return Err(ErrorCode::QuotaExceeded);
        }
        total_uncompressed = total_uncompressed
            .checked_add(entry.uncompressed_bytes)
            .ok_or(ErrorCode::QuotaExceeded)?;
        if total_uncompressed > MAX_IMPORT_UNCOMPRESSED_BYTES {
            return Err(ErrorCode::QuotaExceeded);
        }
    }

    if total_uncompressed > compressed_bytes.saturating_mul(MAX_IMPORT_COMPRESSION_RATIO) {
        return Err(ErrorCode::QuotaExceeded);
    }

    Ok(total_uncompressed)
}

/// Strictly validates a relative archive entry path (forbids zip-slip `..`, leading `/`, `\`,
/// drive prefixes, NUL bytes, and control chars).
#[must_use]
pub fn is_safe_archive_path(path: &str) -> bool {
    if path.is_empty()
        || path.len() > 512
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.chars().any(char::is_control)
    {
        return false;
    }
    // Reject Windows drive prefix like `C:...`
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
    }
    true
}

fn validate_title(title: &str) -> Result<String, ErrorCode> {
    let trimmed = title.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > MAX_SESSION_TITLE_CHARS || trimmed.chars().any(char::is_control) {
        return Err(ErrorCode::InvalidInput);
    }
    Ok(trimmed.to_owned())
}

/// Adapter servicing `sessions.fork`, `sessions.import`, `sessions.rename`, and `sessions.share`.
pub struct SessionHostCalls {
    broker: Arc<Broker>,
    port: Arc<dyn SessionCommandsPort>,
}

impl SessionHostCalls {
    /// Compose the session host-call adapter.
    #[must_use]
    pub fn new(broker: Arc<Broker>, port: Arc<dyn SessionCommandsPort>) -> Self {
        Self { broker, port }
    }

    /// `sessions.fork`: requires `sessions.read` on source session AND `sessions.start` on target team.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn fork(
        &self,
        actor: &Actor,
        package: &PackageId,
        mut request: SessionForkRequest,
    ) -> Result<SessionForkResponse, ErrorCode> {
        if let Some(title) = &request.title {
            request.title = Some(validate_title(title)?);
        }
        let Some((project, team)) = self
            .port
            .session_scope(actor, request.source_session_id)
            .await?
        else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::SessionsRead,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: request.source_session_id.to_string(),
                project,
                team,
            },
        )
        .await?;
        self.authorize(
            actor,
            package,
            Capability::SessionsStart,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: "new-fork".to_owned(),
                project,
                team: Some(request.team_id),
            },
        )
        .await?;
        self.port.fork_session(actor, &request).await
    }

    /// `sessions.import`: validates zip-slip, links, byte/ratio/turn limits, authorizes `sessions.start`,
    /// then creates the imported session.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`], [`ErrorCode::QuotaExceeded`], or broker denial codes.
    pub async fn import(
        &self,
        actor: &Actor,
        package: &PackageId,
        mut request: SessionImportRequest,
    ) -> Result<SessionImportResponse, ErrorCode> {
        request.title = validate_title(&request.title)?;
        validate_import_archive(request.compressed_bytes, &request.archive_entries)?;
        if request.turns.is_empty() || request.turns.len() > MAX_IMPORT_TURNS {
            return Err(ErrorCode::QuotaExceeded);
        }
        for turn in &request.turns {
            if !matches!(turn.role.as_str(), "user" | "assistant") {
                return Err(ErrorCode::InvalidInput);
            }
        }
        self.authorize(
            actor,
            package,
            Capability::SessionsStart,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: "new-import".to_owned(),
                project: None,
                team: Some(request.team_id),
            },
        )
        .await?;
        self.port.import_session(actor, &request).await
    }

    /// `sessions.rename`: validates title and authorizes `sessions.write` on the target session.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn rename(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SessionRenameRequest,
    ) -> Result<(), ErrorCode> {
        let title = validate_title(&request.title)?;
        let Some((project, team)) = self.port.session_scope(actor, request.session_id).await?
        else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::SessionsWrite,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: request.session_id.to_string(),
                project,
                team,
            },
        )
        .await?;
        self.port
            .rename_session(actor, request.session_id, &title)
            .await
    }

    /// `sessions.share`: grants or updates `entity_access` (read-only/fork/write) under `sessions.share`,
    /// enforcing non-escalation so the caller can never grant more access than they hold.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn share(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SessionShareRequest,
    ) -> Result<SessionShareGrant, ErrorCode> {
        if request.grantee_user_id.trim().is_empty()
            || request.grantee_user_id.len() > 128
            || request.grantee_user_id.chars().any(char::is_control)
        {
            return Err(ErrorCode::InvalidInput);
        }
        let Some((project, team)) = self.port.session_scope(actor, request.session_id).await?
        else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::SessionsShare,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: request.session_id.to_string(),
                project,
                team,
            },
        )
        .await?;
        let Some(ceiling) = self
            .port
            .caller_share_ceiling(actor, request.session_id)
            .await?
        else {
            return Err(ErrorCode::Forbidden);
        };
        if request.mode > ceiling {
            return Err(ErrorCode::Forbidden);
        }
        self.port
            .upsert_share(
                actor,
                request.session_id,
                &request.grantee_user_id,
                request.mode,
            )
            .await
    }

    /// Revoke an existing session share over `entity_access` under `sessions.share`.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn revoke_share(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SessionRevokeShareRequest,
    ) -> Result<bool, ErrorCode> {
        if request.grantee_user_id.trim().is_empty() || request.grantee_user_id.len() > 128 {
            return Err(ErrorCode::InvalidInput);
        }
        let Some((project, team)) = self.port.session_scope(actor, request.session_id).await?
        else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::SessionsShare,
            &Target::Entity {
                object: ObjectKind::AgentSession,
                id: request.session_id.to_string(),
                project,
                team,
            },
        )
        .await?;
        self.port
            .revoke_share(actor, request.session_id, &request.grantee_user_id)
            .await
    }

    async fn authorize(
        &self,
        actor: &Actor,
        package: &PackageId,
        capability: Capability,
        target: &Target,
    ) -> Result<(), ErrorCode> {
        let decision = self
            .broker
            .decide(actor, package, capability, target)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        match decision {
            Decision::Allow(_) => Ok(()),
            Decision::Deny(denial) => Err(map_deny(denial.code)),
        }
    }
}

fn map_deny(code: DenyCode) -> ErrorCode {
    match code {
        DenyCode::NotInstalled => ErrorCode::NotInstalled,
        DenyCode::Deactivated => ErrorCode::Deactivated,
        DenyCode::CapabilityUnavailable => ErrorCode::CapabilityUnavailable,
        DenyCode::PolicyDenied => ErrorCode::PolicyDenied,
        DenyCode::PermissionDenied => ErrorCode::PermissionDenied,
        DenyCode::PermissionRevoked => ErrorCode::PermissionRevoked,
        DenyCode::Forbidden => ErrorCode::Forbidden,
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Scope;
    use crate::domain::authority::testing::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;

    struct FakeSessionCommands {
        shares: Mutex<BTreeMap<(Uuid, String), SessionShareMode>>,
        ceilings: BTreeMap<Uuid, SessionShareMode>,
        titles: Mutex<BTreeMap<Uuid, String>>,
    }

    #[async_trait]
    impl SessionCommandsPort for FakeSessionCommands {
        async fn session_scope(
            &self,
            _actor: &Actor,
            _session_id: Uuid,
        ) -> Result<Option<(Option<Uuid>, Option<TeamId>)>, ErrorCode> {
            Ok(Some((None, Some(T1))))
        }

        async fn fork_session(
            &self,
            _actor: &Actor,
            request: &SessionForkRequest,
        ) -> Result<SessionForkResponse, ErrorCode> {
            Ok(SessionForkResponse {
                session_id: Uuid::now_v7(),
                acting_session_id: request.source_session_id,
                copied_turns: request.up_to_turn.unwrap_or(5),
            })
        }

        async fn import_session(
            &self,
            _actor: &Actor,
            request: &SessionImportRequest,
        ) -> Result<SessionImportResponse, ErrorCode> {
            Ok(SessionImportResponse {
                session_id: Uuid::now_v7(),
                imported_turns: request.turns.len(),
            })
        }

        async fn rename_session(
            &self,
            _actor: &Actor,
            session_id: Uuid,
            title: &str,
        ) -> Result<(), ErrorCode> {
            self.titles
                .lock()
                .unwrap()
                .insert(session_id, title.to_owned());
            Ok(())
        }

        async fn caller_share_ceiling(
            &self,
            _actor: &Actor,
            session_id: Uuid,
        ) -> Result<Option<SessionShareMode>, ErrorCode> {
            Ok(self.ceilings.get(&session_id).copied())
        }

        async fn upsert_share(
            &self,
            _actor: &Actor,
            session_id: Uuid,
            grantee_user_id: &str,
            mode: SessionShareMode,
        ) -> Result<SessionShareGrant, ErrorCode> {
            self.shares
                .lock()
                .unwrap()
                .insert((session_id, grantee_user_id.to_owned()), mode);
            Ok(SessionShareGrant {
                session_id,
                grantee_user_id: grantee_user_id.to_owned(),
                mode,
            })
        }

        async fn revoke_share(
            &self,
            _actor: &Actor,
            session_id: Uuid,
            grantee_user_id: &str,
        ) -> Result<bool, ErrorCode> {
            Ok(self
                .shares
                .lock()
                .unwrap()
                .remove(&(session_id, grantee_user_id.to_owned()))
                .is_some())
        }
    }

    #[test]
    fn d19_import_archive_rejects_zip_slip_symlinks_and_decompression_bombs() {
        // Zip-slip relative traversal.
        let slip = validate_import_archive(
            1024,
            &[ImportArchiveEntry {
                path: "../../etc/passwd".to_owned(),
                uncompressed_bytes: 512,
                is_link: false,
            }],
        );
        assert_eq!(slip, Err(ErrorCode::InvalidInput));

        // Leading slash / Windows backslash / drive prefix.
        assert!(!is_safe_archive_path("/etc/passwd"));
        assert!(!is_safe_archive_path("chats\\..\\secret.json"));
        assert!(!is_safe_archive_path("C:secret.json"));

        // Symlink rejected.
        let link = validate_import_archive(
            1024,
            &[ImportArchiveEntry {
                path: "chats/export.json".to_owned(),
                uncompressed_bytes: 512,
                is_link: true,
            }],
        );
        assert_eq!(link, Err(ErrorCode::InvalidInput));

        // Decompression bomb (ratio > 100:1) rejected.
        let bomb = validate_import_archive(
            100,
            &[ImportArchiveEntry {
                path: "chats/export.json".to_owned(),
                uncompressed_bytes: 100 * 101,
                is_link: false,
            }],
        );
        assert_eq!(bomb, Err(ErrorCode::QuotaExceeded));

        // Valid archive passes.
        let ok = validate_import_archive(
            1024,
            &[ImportArchiveEntry {
                path: "conversations/2026.json".to_owned(),
                uncompressed_bytes: 4096,
                is_link: false,
            }],
        );
        assert_eq!(ok, Ok(4096));
    }

    #[tokio::test]
    async fn d14_sessions_share_enforces_non_escalation_and_revocation() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::SessionsShare);
            state.grants.push(standing_grant(
                Capability::SessionsShare,
                Scope::Entities {
                    object: ObjectKind::AgentSession,
                    ids: BTreeSet::from([S1.to_string(), S2.to_string()]),
                },
            ));
        });
        let port = Arc::new(FakeSessionCommands {
            shares: Mutex::new(BTreeMap::new()),
            ceilings: BTreeMap::from([
                (S1, SessionShareMode::Write),
                (S2, SessionShareMode::ReadOnly),
            ]),
            titles: Mutex::new(BTreeMap::new()),
        });
        let svc = SessionHostCalls::new(Arc::new(broker(&world, &clock)), port.clone());

        // Caller with Write ceiling on S1 can grant Fork and revoke it.
        let granted = svc
            .share(
                &ann_person(),
                &package(),
                SessionShareRequest {
                    session_id: S1,
                    grantee_user_id: "user_bob".to_owned(),
                    mode: SessionShareMode::Fork,
                },
            )
            .await
            .expect("share allowed");
        assert_eq!(granted.mode, SessionShareMode::Fork);

        let revoked = svc
            .revoke_share(
                &ann_person(),
                &package(),
                SessionRevokeShareRequest {
                    session_id: S1,
                    grantee_user_id: "user_bob".to_owned(),
                },
            )
            .await
            .expect("revoke allowed");
        assert!(revoked);
        assert!(port.shares.lock().unwrap().is_empty());

        // Caller with ReadOnly ceiling on S2 CANNOT escalate by granting Write.
        let escalated = svc
            .share(
                &ann_person(),
                &package(),
                SessionShareRequest {
                    session_id: S2,
                    grantee_user_id: "user_bob".to_owned(),
                    mode: SessionShareMode::Write,
                },
            )
            .await;
        assert_eq!(escalated, Err(ErrorCode::Forbidden));
    }

    #[tokio::test]
    async fn d03_fork_and_d20_rename_authorize_and_record_lineage() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::SessionsRead);
            state.available.insert(Capability::SessionsStart);
            state.available.insert(Capability::SessionsWrite);
            state.grants.push(standing_grant(
                Capability::SessionsRead,
                Scope::Entities {
                    object: ObjectKind::AgentSession,
                    ids: BTreeSet::from([S1.to_string()]),
                },
            ));
            state.grants.push(standing_grant(
                Capability::SessionsStart,
                Scope::Team { id: T1 },
            ));
            state.grants.push(standing_grant(
                Capability::SessionsWrite,
                Scope::Entities {
                    object: ObjectKind::AgentSession,
                    ids: BTreeSet::from([S1.to_string()]),
                },
            ));
        });
        let port = Arc::new(FakeSessionCommands {
            shares: Mutex::new(BTreeMap::new()),
            ceilings: BTreeMap::new(),
            titles: Mutex::new(BTreeMap::new()),
        });
        let svc = SessionHostCalls::new(Arc::new(broker(&world, &clock)), port.clone());

        let forked = svc
            .fork(
                &ann_person(),
                &package(),
                SessionForkRequest {
                    source_session_id: S1,
                    team_id: T1,
                    up_to_turn: Some(3),
                    title: Some("Side exploration".to_owned()),
                },
            )
            .await
            .expect("fork succeeds");
        assert_eq!(forked.acting_session_id, S1);
        assert_eq!(forked.copied_turns, 3);

        svc.rename(
            &ann_person(),
            &package(),
            SessionRenameRequest {
                session_id: S1,
                title: "Renamed Architecture Session".to_owned(),
            },
        )
        .await
        .expect("rename succeeds");
        assert_eq!(
            port.titles.lock().unwrap().get(&S1).map(String::as_str),
            Some("Renamed Architecture Session")
        );
    }
}
