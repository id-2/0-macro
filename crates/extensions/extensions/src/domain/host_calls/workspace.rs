//! Workspace v0.2 host-call adapters:
//! - `documents.read` / `documents.write` (B03, D23)
//! - `memory.read` / `memory.write` (strictly project-scoped, B05)
//! - `attachments.read` (bounded, ACL-checked, B15)
//! - `runtimes.status` (credential-free projection, B14)
//! - `connections.manage` (credential-free MCP/OAuth management, D15)

use crate::domain::authority::capability::{Capability, ObjectKind, Target};
use crate::domain::authority::decide::{Broker, Decision, DenyCode};
use crate::domain::authority::ids::{PackageId, TeamId};
use crate::domain::authority::model::Actor;
use crate::domain::models::ErrorCode;
use async_trait::async_trait;
use harness_id::HarnessId;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

/// Maximum bytes read from one attachment in `attachments.read` (10 MiB).
pub const MAX_ATTACHMENT_READ_BYTES: usize = 10 * 1024 * 1024;
/// Maximum memory value size in bytes (64 KiB).
pub const MAX_MEMORY_CONTENT_BYTES: usize = 64 * 1024;

/// Sanitized document snapshot returned by `documents.read`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSnapshot {
    /// Document id.
    pub document_id: String,
    /// Owning project if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Uuid>,
    /// Owning team if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<TeamId>,
    /// Title.
    pub title: String,
    /// Markdown or read-only text body.
    pub markdown: String,
    /// Optimistic concurrency revision.
    pub revision: u64,
}

/// Write patch for `documents.write`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentWriteRequest {
    /// Target document id.
    pub document_id: String,
    /// New markdown content.
    pub markdown: String,
    /// Expected revision for optimistic concurrency.
    #[serde(default)]
    pub expected_revision: Option<u64>,
}

/// Project-scoped memory entry (B05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntry {
    /// Memory entry id.
    pub entry_id: Uuid,
    /// Owning project id (mandatory; never cross-project).
    pub project_id: Uuid,
    /// Key / topic slug.
    pub key: String,
    /// Stored content.
    pub content: String,
    /// Revision.
    pub revision: u64,
}

/// Request to upsert a project-scoped memory entry (B05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryWriteRequest {
    /// Target project id (must be covered by `Scope::Project { id }`).
    pub project_id: Uuid,
    /// Key / topic slug (1..=128 chars).
    pub key: String,
    /// Content (up to 64 KiB).
    pub content: String,
}

/// Attachment payload returned by `attachments.read` (B15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentReadResponse {
    /// Attachment file id.
    pub attachment_id: String,
    /// File name.
    pub name: String,
    /// MIME type.
    pub mime: String,
    /// Total byte length.
    pub total_bytes: usize,
    /// Base64-encoded content (bounded to [`MAX_ATTACHMENT_READ_BYTES`]).
    pub content_base64: String,
}

/// Credential-free runtime status projection returned by `runtimes.status` (B14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatusView {
    /// Harness id.
    pub harness_id: HarnessId,
    /// Display label.
    pub label: String,
    /// Whether the runtime link is currently online.
    pub online: bool,
    /// Advertised `x-macro-runtime-accepts` tokens.
    pub accepts: Vec<String>,
    /// Number of active sessions running on this runtime.
    pub active_sessions: u32,
}

/// Credential-free external connection summary returned by `connections.manage` (D15).
/// Never carries OAuth access/refresh tokens or client secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    /// Connection slug.
    pub slug: String,
    /// Provider kind (`mcp`, `oauth`, `webhook`).
    pub provider: String,
    /// Whether enabled.
    pub enabled: bool,
    /// Health status (`connected`, `disconnected`, `error`).
    pub status: String,
}

/// Command for `connections.manage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum ConnectionManageAction {
    /// Inspect connection metadata (no secrets).
    Inspect {
        /// Connection slug.
        slug: String,
    },
    /// Enable or disable an existing connection.
    SetEnabled {
        /// Connection slug.
        slug: String,
        /// Desired state.
        enabled: bool,
    },
    /// Run a connectivity health check.
    Test {
        /// Connection slug.
        slug: String,
    },
    /// Disconnect and revoke stored credentials for this connection.
    Disconnect {
        /// Connection slug.
        slug: String,
    },
}

impl ConnectionManageAction {
    /// Target connection slug.
    #[must_use]
    pub fn slug(&self) -> &str {
        match self {
            Self::Inspect { slug }
            | Self::SetEnabled { slug, .. }
            | Self::Test { slug }
            | Self::Disconnect { slug } => slug,
        }
    }
}

/// Core workspace port implemented by document storage, memory, attachments, runtime registry,
/// and connection manager crates.
#[async_trait]
pub trait WorkspaceAdaptersPort: Send + Sync {
    /// Read one document if caller has view rights.
    async fn read_document(
        &self,
        actor: &Actor,
        document_id: &str,
    ) -> Result<Option<DocumentSnapshot>, ErrorCode>;

    /// Write one document.
    async fn write_document(
        &self,
        actor: &Actor,
        request: &DocumentWriteRequest,
    ) -> Result<DocumentSnapshot, ErrorCode>;

    /// Read project-scoped memory entries matching optional prefix/query.
    async fn read_memory(
        &self,
        actor: &Actor,
        project_id: Uuid,
        query: Option<&str>,
    ) -> Result<Vec<MemoryEntry>, ErrorCode>;

    /// Write a project-scoped memory entry.
    async fn write_memory(
        &self,
        actor: &Actor,
        request: &MemoryWriteRequest,
    ) -> Result<MemoryEntry, ErrorCode>;

    /// Read attachment metadata + scope + bounded base64 bytes if caller can view it.
    async fn read_attachment(
        &self,
        actor: &Actor,
        attachment_id: &str,
        max_bytes: usize,
    ) -> Result<Option<(Option<Uuid>, Option<TeamId>, AttachmentReadResponse)>, ErrorCode>;

    /// List credential-free runtime status rows for `team_id`.
    async fn runtime_statuses(
        &self,
        actor: &Actor,
        team_id: TeamId,
    ) -> Result<Vec<RuntimeStatusView>, ErrorCode>;

    /// Execute one connection management action (never returns raw OAuth tokens/secrets).
    async fn manage_connection(
        &self,
        actor: &Actor,
        action: &ConnectionManageAction,
    ) -> Result<ConnectionSummary, ErrorCode>;
}

/// Unified workspace v0.2 host-call adapter.
pub struct WorkspaceHostCalls {
    broker: Arc<Broker>,
    port: Arc<dyn WorkspaceAdaptersPort>,
}

impl WorkspaceHostCalls {
    /// Compose workspace host calls.
    #[must_use]
    pub fn new(broker: Arc<Broker>, port: Arc<dyn WorkspaceAdaptersPort>) -> Self {
        Self { broker, port }
    }

    /// `documents.read` (B03, D23).
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn documents_read(
        &self,
        actor: &Actor,
        package: &PackageId,
        document_id: &str,
    ) -> Result<DocumentSnapshot, ErrorCode> {
        let Some(doc) = self.port.read_document(actor, document_id).await? else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::DocumentsRead,
            &Target::Entity {
                object: ObjectKind::Document,
                id: doc.document_id.clone(),
                project: doc.project_id,
                team: doc.team_id,
            },
        )
        .await?;
        Ok(doc)
    }

    /// `documents.write` (B03).
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn documents_write(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: DocumentWriteRequest,
    ) -> Result<DocumentSnapshot, ErrorCode> {
        let Some(existing) = self.port.read_document(actor, &request.document_id).await? else {
            return Err(ErrorCode::NotFound);
        };
        self.authorize(
            actor,
            package,
            Capability::DocumentsWrite,
            &Target::Entity {
                object: ObjectKind::Document,
                id: existing.document_id,
                project: existing.project_id,
                team: existing.team_id,
            },
        )
        .await?;
        self.port.write_document(actor, &request).await
    }

    /// `memory.read` (strictly project-scoped, B05).
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`] if the grant does not cover `project_id`.
    pub async fn memory_read(
        &self,
        actor: &Actor,
        package: &PackageId,
        project_id: Uuid,
        query: Option<&str>,
    ) -> Result<Vec<MemoryEntry>, ErrorCode> {
        self.authorize(
            actor,
            package,
            Capability::MemoryRead,
            &Target::Entity {
                object: ObjectKind::Project,
                id: project_id.to_string(),
                project: Some(project_id),
                team: None,
            },
        )
        .await?;
        let entries = self.port.read_memory(actor, project_id, query).await?;
        // Defense-in-depth: never return any entry whose project_id differs from requested project.
        Ok(entries
            .into_iter()
            .filter(|e| e.project_id == project_id)
            .collect())
    }

    /// `memory.write` (strictly project-scoped, B05).
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`], [`ErrorCode::QuotaExceeded`], or broker denial codes.
    pub async fn memory_write(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: MemoryWriteRequest,
    ) -> Result<MemoryEntry, ErrorCode> {
        if request.key.trim().is_empty()
            || request.key.len() > 128
            || request.key.chars().any(char::is_control)
        {
            return Err(ErrorCode::InvalidInput);
        }
        if request.content.len() > MAX_MEMORY_CONTENT_BYTES {
            return Err(ErrorCode::QuotaExceeded);
        }
        self.authorize(
            actor,
            package,
            Capability::MemoryWrite,
            &Target::Entity {
                object: ObjectKind::Project,
                id: request.project_id.to_string(),
                project: Some(request.project_id),
                team: None,
            },
        )
        .await?;
        self.port.write_memory(actor, &request).await
    }

    /// `attachments.read` (B15).
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn attachments_read(
        &self,
        actor: &Actor,
        package: &PackageId,
        attachment_id: &str,
        max_bytes: Option<usize>,
    ) -> Result<AttachmentReadResponse, ErrorCode> {
        let cap = max_bytes
            .unwrap_or(MAX_ATTACHMENT_READ_BYTES)
            .min(MAX_ATTACHMENT_READ_BYTES);
        let Some((project, team, attachment)) =
            self.port.read_attachment(actor, attachment_id, cap).await?
        else {
            return Err(ErrorCode::NotFound);
        };
        if attachment.total_bytes > cap {
            return Err(ErrorCode::QuotaExceeded);
        }
        self.authorize(
            actor,
            package,
            Capability::AttachmentsRead,
            &Target::Entity {
                object: ObjectKind::File,
                id: attachment.attachment_id.clone(),
                project,
                team,
            },
        )
        .await?;
        Ok(attachment)
    }

    /// `runtimes.status` (B14): credential-free runtime status projection.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn runtimes_status(
        &self,
        actor: &Actor,
        package: &PackageId,
        team_id: TeamId,
    ) -> Result<Vec<RuntimeStatusView>, ErrorCode> {
        self.authorize(
            actor,
            package,
            Capability::RuntimesRead,
            &Target::Entity {
                object: ObjectKind::Project,
                id: team_id.0.to_string(),
                project: None,
                team: Some(team_id),
            },
        )
        .await?;
        self.port.runtime_statuses(actor, team_id).await
    }

    /// `connections.manage` (D15): credential-free connection management.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn connections_manage(
        &self,
        actor: &Actor,
        package: &PackageId,
        action: ConnectionManageAction,
    ) -> Result<ConnectionSummary, ErrorCode> {
        let slug = action.slug();
        if slug.is_empty() || slug.len() > 64 || slug.chars().any(char::is_control) {
            return Err(ErrorCode::InvalidInput);
        }
        self.authorize(
            actor,
            package,
            Capability::ConnectionsManage,
            &Target::Connection {
                slug: slug.to_owned(),
            },
        )
        .await?;
        self.port.manage_connection(actor, &action).await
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
    use std::sync::Mutex;

    struct FakeWorkspace {
        memories: Mutex<Vec<MemoryEntry>>,
    }

    #[async_trait]
    impl WorkspaceAdaptersPort for FakeWorkspace {
        async fn read_document(
            &self,
            _actor: &Actor,
            document_id: &str,
        ) -> Result<Option<DocumentSnapshot>, ErrorCode> {
            Ok(Some(DocumentSnapshot {
                document_id: document_id.to_owned(),
                project_id: None,
                team_id: Some(T1),
                title: "Spec".to_owned(),
                markdown: "# Spec".to_owned(),
                revision: 1,
            }))
        }

        async fn write_document(
            &self,
            _actor: &Actor,
            request: &DocumentWriteRequest,
        ) -> Result<DocumentSnapshot, ErrorCode> {
            Ok(DocumentSnapshot {
                document_id: request.document_id.clone(),
                project_id: None,
                team_id: Some(T1),
                title: "Spec".to_owned(),
                markdown: request.markdown.clone(),
                revision: 2,
            })
        }

        async fn read_memory(
            &self,
            _actor: &Actor,
            project_id: Uuid,
            _query: Option<&str>,
        ) -> Result<Vec<MemoryEntry>, ErrorCode> {
            Ok(self
                .memories
                .lock()
                .unwrap()
                .iter()
                .filter(|m| m.project_id == project_id)
                .cloned()
                .collect())
        }

        async fn write_memory(
            &self,
            _actor: &Actor,
            request: &MemoryWriteRequest,
        ) -> Result<MemoryEntry, ErrorCode> {
            let entry = MemoryEntry {
                entry_id: Uuid::now_v7(),
                project_id: request.project_id,
                key: request.key.clone(),
                content: request.content.clone(),
                revision: 1,
            };
            self.memories.lock().unwrap().push(entry.clone());
            Ok(entry)
        }

        async fn read_attachment(
            &self,
            _actor: &Actor,
            attachment_id: &str,
            _max_bytes: usize,
        ) -> Result<Option<(Option<Uuid>, Option<TeamId>, AttachmentReadResponse)>, ErrorCode>
        {
            Ok(Some((
                None,
                Some(T1),
                AttachmentReadResponse {
                    attachment_id: attachment_id.to_owned(),
                    name: "notes.txt".to_owned(),
                    mime: "text/plain".to_owned(),
                    total_bytes: 5,
                    content_base64: "aGVsbG8=".to_owned(),
                },
            )))
        }

        async fn runtime_statuses(
            &self,
            _actor: &Actor,
            _team_id: TeamId,
        ) -> Result<Vec<RuntimeStatusView>, ErrorCode> {
            Ok(vec![RuntimeStatusView {
                harness_id: HarnessId::new_from_uuid(Uuid::from_u128(0x99)),
                label: "mac-studio".to_owned(),
                online: true,
                accepts: vec!["leases".to_owned(), "fs".to_owned()],
                active_sessions: 2,
            }])
        }

        async fn manage_connection(
            &self,
            _actor: &Actor,
            action: &ConnectionManageAction,
        ) -> Result<ConnectionSummary, ErrorCode> {
            Ok(ConnectionSummary {
                slug: action.slug().to_owned(),
                provider: "mcp".to_owned(),
                enabled: true,
                status: "connected".to_owned(),
            })
        }
    }

    #[tokio::test]
    async fn b05_memory_is_strictly_project_scoped_and_blocks_cross_project_access() {
        let proj_a = Uuid::from_u128(0xAA);
        let proj_b = Uuid::from_u128(0xBB);
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::MemoryRead);
            state.available.insert(Capability::MemoryWrite);
            state.grants.push(standing_grant(
                Capability::MemoryRead,
                Scope::Project { id: proj_a },
            ));
            state.grants.push(standing_grant(
                Capability::MemoryWrite,
                Scope::Project { id: proj_a },
            ));
        });
        let port = Arc::new(FakeWorkspace {
            memories: Mutex::new(vec![]),
        });
        let svc = WorkspaceHostCalls::new(Arc::new(broker(&world, &clock)), port);

        // Project A write + read succeed.
        svc.memory_write(
            &ann_person(),
            &package(),
            MemoryWriteRequest {
                project_id: proj_a,
                key: "conventions".to_owned(),
                content: "Use snake_case".to_owned(),
            },
        )
        .await
        .expect("project A write allowed");
        let rows = svc
            .memory_read(&ann_person(), &package(), proj_a, None)
            .await
            .expect("project A read allowed");
        assert_eq!(rows.len(), 1);

        // Project B read/write is refused with PermissionDenied.
        let cross_read = svc
            .memory_read(&ann_person(), &package(), proj_b, None)
            .await;
        assert_eq!(cross_read, Err(ErrorCode::PermissionDenied));
        let cross_write = svc
            .memory_write(
                &ann_person(),
                &package(),
                MemoryWriteRequest {
                    project_id: proj_b,
                    key: "leak".to_owned(),
                    content: "nope".to_owned(),
                },
            )
            .await;
        assert_eq!(cross_write, Err(ErrorCode::PermissionDenied));
    }

    #[tokio::test]
    async fn documents_attachments_runtimes_and_connections_enforce_grants() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::DocumentsRead);
            state.available.insert(Capability::AttachmentsRead);
            state.available.insert(Capability::RuntimesRead);
            state.available.insert(Capability::ConnectionsManage);
            state.grants.push(standing_grant(
                Capability::DocumentsRead,
                Scope::Team { id: T1 },
            ));
            state.grants.push(standing_grant(
                Capability::AttachmentsRead,
                Scope::Team { id: T1 },
            ));
            state.grants.push(standing_grant(
                Capability::RuntimesRead,
                Scope::Team { id: T1 },
            ));
            state.grants.push(standing_grant(
                Capability::ConnectionsManage,
                Scope::Connection {
                    slug: "linear".to_owned(),
                },
            ));
        });
        let port = Arc::new(FakeWorkspace {
            memories: Mutex::new(vec![]),
        });
        let svc = WorkspaceHostCalls::new(Arc::new(broker(&world, &clock)), port);

        assert!(
            svc.documents_read(&ann_person(), &package(), "doc-1")
                .await
                .is_ok()
        );
        // documents.write was NOT granted (read never implies write).
        assert_eq!(
            svc.documents_write(
                &ann_person(),
                &package(),
                DocumentWriteRequest {
                    document_id: "doc-1".to_owned(),
                    markdown: "updated".to_owned(),
                    expected_revision: Some(1),
                },
            )
            .await,
            Err(ErrorCode::PermissionDenied)
        );
        assert!(
            svc.attachments_read(&ann_person(), &package(), "att-1", None)
                .await
                .is_ok()
        );
        let runtimes = svc
            .runtimes_status(&ann_person(), &package(), T1)
            .await
            .expect("runtimes.status allowed");
        assert_eq!(runtimes.len(), 1);
        assert!(
            svc.connections_manage(
                &ann_person(),
                &package(),
                ConnectionManageAction::Test {
                    slug: "linear".to_owned()
                }
            )
            .await
            .is_ok()
        );
        // Unscoped connection refused.
        assert_eq!(
            svc.connections_manage(
                &ann_person(),
                &package(),
                ConnectionManageAction::Test {
                    slug: "notion".to_owned()
                }
            )
            .await,
            Err(ErrorCode::PermissionDenied)
        );
    }
}
