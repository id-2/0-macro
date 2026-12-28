//! Closed capability vocabulary (v0.2), scopes, call targets and grant validity.

use super::ids::{OperationId, TeamId};
use chrono::{DateTime, Utc};
use harness_id::HarnessId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

/// One name from the closed vocabulary. A write capability never implies its read capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Capability {
    /// `tasks.read`
    TasksRead,
    /// `tasks.write`
    TasksWrite,
    /// `projects.read`
    ProjectsRead,
    /// `sessions.read`: a host projection of session state, never the raw log.
    SessionsRead,
    /// `sessions.write`
    SessionsWrite,
    /// `sessions.start`
    SessionsStart,
    /// `sessions.link`
    SessionsLink,
    /// `sessions.share`: manage session access via `entity_access` (read-only/write/fork + revoke).
    SessionsShare,
    /// `messages.write`
    MessagesWrite,
    /// `model.call`
    ModelCall,
    /// `usage.read`: per-session usage/cost totals.
    UsageRead,
    /// `documents.read`
    DocumentsRead,
    /// `documents.write`
    DocumentsWrite,
    /// `memory.read`: project-scoped memory read.
    MemoryRead,
    /// `memory.write`: project-scoped memory write.
    MemoryWrite,
    /// `attachments.read`: authorized attachment metadata and bounded content.
    AttachmentsRead,
    /// `runtimes.read`: runtime status projection (no credentials).
    RuntimesRead,
    /// `messages.read`
    MessagesRead,
    /// `files.read`
    FilesRead,
    /// `files.write`
    FilesWrite,
    /// `network.connect`: HTTPS egress to allowlisted hosts only.
    NetworkConnect,
    /// `network.publish`
    NetworkPublish,
    /// `process.launch`
    ProcessLaunch,
    /// `computer.control`
    ComputerControl,
    /// `connections.use`
    ConnectionsUse,
    /// `connections.manage`
    ConnectionsManage,
    /// `secrets.use`: opaque reference applied by trusted host adapter only; secret bytes never disclosed.
    SecretsUse,
    /// `catalog.propose`: propose draft entries from verified external index into curator queue only.
    CatalogPropose,
    /// `dictation.transcribe`: submit audio to `/dictation/transcribe`.
    DictationTranscribe,
    /// `ui.split`: open an object in a split pane in the web host.
    UiSplit,
    /// `profile.read`
    ProfileRead,
    /// `profile.write`
    ProfileWrite,
    /// `agents.delegate`
    AgentsDelegate,
    /// `journal.read`: reserved raw unredacted journal read.
    JournalRead,
}

/// Whether the broker and an adapter exist for a capability in v0.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityStatus {
    /// Broker and adapter exist in v0.2.
    Enforced,
    /// Broker and lease engine exist; requires a runtime advertising the matching accept token.
    Executor,
    /// The name is fixed. A package that requires it cannot be enabled.
    Reserved,
}

impl Capability {
    /// Every name in the closed v0.2 vocabulary.
    pub const ALL: [Self; 34] = [
        Self::TasksRead,
        Self::TasksWrite,
        Self::ProjectsRead,
        Self::SessionsRead,
        Self::SessionsWrite,
        Self::SessionsStart,
        Self::SessionsLink,
        Self::SessionsShare,
        Self::MessagesWrite,
        Self::ModelCall,
        Self::UsageRead,
        Self::DocumentsRead,
        Self::DocumentsWrite,
        Self::MemoryRead,
        Self::MemoryWrite,
        Self::AttachmentsRead,
        Self::RuntimesRead,
        Self::MessagesRead,
        Self::FilesRead,
        Self::FilesWrite,
        Self::NetworkConnect,
        Self::NetworkPublish,
        Self::ProcessLaunch,
        Self::ComputerControl,
        Self::ConnectionsUse,
        Self::ConnectionsManage,
        Self::SecretsUse,
        Self::CatalogPropose,
        Self::DictationTranscribe,
        Self::UiSplit,
        Self::ProfileRead,
        Self::ProfileWrite,
        Self::AgentsDelegate,
        Self::JournalRead,
    ];

    /// Wire form, also the value of `extension_grants.capability`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TasksRead => "tasks.read",
            Self::TasksWrite => "tasks.write",
            Self::ProjectsRead => "projects.read",
            Self::SessionsRead => "sessions.read",
            Self::SessionsWrite => "sessions.write",
            Self::SessionsStart => "sessions.start",
            Self::SessionsLink => "sessions.link",
            Self::SessionsShare => "sessions.share",
            Self::MessagesWrite => "messages.write",
            Self::ModelCall => "model.call",
            Self::UsageRead => "usage.read",
            Self::DocumentsRead => "documents.read",
            Self::DocumentsWrite => "documents.write",
            Self::MemoryRead => "memory.read",
            Self::MemoryWrite => "memory.write",
            Self::AttachmentsRead => "attachments.read",
            Self::RuntimesRead => "runtimes.read",
            Self::MessagesRead => "messages.read",
            Self::FilesRead => "files.read",
            Self::FilesWrite => "files.write",
            Self::NetworkConnect => "network.connect",
            Self::NetworkPublish => "network.publish",
            Self::ProcessLaunch => "process.launch",
            Self::ComputerControl => "computer.control",
            Self::ConnectionsUse => "connections.use",
            Self::ConnectionsManage => "connections.manage",
            Self::SecretsUse => "secrets.use",
            Self::CatalogPropose => "catalog.propose",
            Self::DictationTranscribe => "dictation.transcribe",
            Self::UiSplit => "ui.split",
            Self::ProfileRead => "profile.read",
            Self::ProfileWrite => "profile.write",
            Self::AgentsDelegate => "agents.delegate",
            Self::JournalRead => "journal.read",
        }
    }

    /// Parse the wire form. An unknown name is `None`, never a default.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.as_str() == value)
    }

    /// Contract status in v0.2.
    #[must_use]
    pub fn status(self) -> CapabilityStatus {
        match self {
            Self::TasksRead
            | Self::TasksWrite
            | Self::ProjectsRead
            | Self::SessionsRead
            | Self::SessionsWrite
            | Self::SessionsStart
            | Self::SessionsLink
            | Self::SessionsShare
            | Self::MessagesWrite
            | Self::ModelCall
            | Self::UsageRead
            | Self::DocumentsRead
            | Self::DocumentsWrite
            | Self::MemoryRead
            | Self::MemoryWrite
            | Self::AttachmentsRead
            | Self::RuntimesRead
            | Self::ConnectionsUse
            | Self::ConnectionsManage
            | Self::NetworkConnect
            | Self::SecretsUse
            | Self::CatalogPropose
            | Self::DictationTranscribe
            | Self::UiSplit
            | Self::MessagesRead => CapabilityStatus::Enforced,
            Self::FilesRead | Self::FilesWrite | Self::ProcessLaunch => CapabilityStatus::Executor,
            Self::NetworkPublish
            | Self::ComputerControl
            | Self::ProfileRead
            | Self::ProfileWrite
            | Self::AgentsDelegate
            | Self::JournalRead => CapabilityStatus::Reserved,
        }
    }

    /// Capabilities that never take a standing grant.
    #[must_use]
    pub fn allows_standing(self) -> bool {
        !matches!(
            self,
            Self::NetworkPublish | Self::ProcessLaunch | Self::ComputerControl
        )
    }

    /// Capabilities whose effect is a host-created resource that needs a lease row.
    #[must_use]
    pub fn needs_lease(self) -> bool {
        matches!(
            self,
            Self::NetworkPublish | Self::ProcessLaunch | Self::ComputerControl
        )
    }

    /// Whether a grant of this capability may carry `scope`.
    #[must_use]
    pub fn allows_scope(self, scope: &Scope) -> bool {
        match self {
            Self::TasksRead
            | Self::TasksWrite
            | Self::DocumentsRead
            | Self::DocumentsWrite
            | Self::AttachmentsRead => {
                matches!(
                    scope,
                    Scope::Entities { .. } | Scope::Project { .. } | Scope::Team { .. }
                )
            }
            Self::ProjectsRead
            | Self::SessionsRead
            | Self::SessionsLink
            | Self::UsageRead
            | Self::MessagesRead
            | Self::JournalRead => {
                matches!(scope, Scope::Entities { .. } | Scope::Team { .. })
            }
            Self::MemoryRead | Self::MemoryWrite => matches!(scope, Scope::Project { .. }),
            Self::RuntimesRead => matches!(scope, Scope::Team { .. } | Scope::Machine { .. }),
            Self::ModelCall => matches!(
                scope,
                Scope::Entities {
                    object: ObjectKind::AgentSession,
                    ..
                } | Scope::Team { .. }
            ),
            Self::SessionsWrite | Self::SessionsShare | Self::MessagesWrite => {
                matches!(scope, Scope::Entities { .. })
            }
            Self::SessionsStart
            | Self::AgentsDelegate
            | Self::DictationTranscribe
            | Self::ProfileRead
            | Self::ProfileWrite => matches!(scope, Scope::Team { .. }),
            Self::NetworkConnect => matches!(
                scope,
                Scope::Hosts { patterns, ports } if !patterns.is_empty() && !ports.is_empty()
            ),
            Self::FilesRead | Self::FilesWrite => matches!(scope, Scope::PathPrefix { .. }),
            Self::ProcessLaunch => {
                matches!(scope, Scope::Machine { .. } | Scope::MachineTool { .. })
            }
            Self::NetworkPublish | Self::ComputerControl => matches!(scope, Scope::Machine { .. }),
            Self::ConnectionsUse | Self::ConnectionsManage => {
                matches!(scope, Scope::Connection { .. })
            }
            Self::SecretsUse => matches!(
                scope,
                Scope::SecretOperation {
                    secret_ref,
                    allowed_hosts,
                    ..
                } if !secret_ref.is_empty() && !allowed_hosts.is_empty()
            ),
            Self::CatalogPropose => matches!(scope, Scope::CuratorQueue),
            Self::UiSplit => matches!(scope, Scope::Team { .. } | Scope::Entities { .. }),
        }
    }
}

/// Object kinds a scope or a target names. Closed list from contract section 4.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectKind {
    /// A task document.
    Task,
    /// A document.
    Document,
    /// A project.
    Project,
    /// A channel.
    Channel,
    /// A message.
    Message,
    /// An email thread.
    EmailThread,
    /// A file or attachment.
    File,
    /// An agent session.
    AgentSession,
}

/// The objects a grant covers. There is no "everything" variant; the widest scope is `Team`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Scope {
    /// Named objects of one kind.
    Entities {
        /// Kind of every id.
        object: ObjectKind,
        /// Object ids.
        ids: BTreeSet<String>,
    },
    /// Every object in one project that the caller can reach.
    Project {
        /// Project id.
        id: Uuid,
    },
    /// Every object of one team that the caller can reach.
    Team {
        /// Team id.
        id: TeamId,
    },
    /// Outbound hosts: an exact name or `*.suffix`, and ports.
    Hosts {
        /// Host patterns.
        patterns: BTreeSet<String>,
        /// Allowed ports.
        ports: BTreeSet<u16>,
    },
    /// One executor, as the runtime registered with the runtime gateway.
    Machine {
        /// The harness id the runtime dials in with (`x-macro-harness-token`).
        id: HarnessId,
    },
    /// One path prefix on one executor.
    #[serde(rename_all = "camelCase")]
    PathPrefix {
        /// The harness id of the runtime.
        harness_id: HarnessId,
        /// Canonical path prefix.
        prefix: String,
    },
    /// One closed-list CLI tool on one executor.
    #[serde(rename_all = "camelCase")]
    MachineTool {
        /// The harness id of the runtime.
        harness_id: HarnessId,
        /// Tool slug from the closed executor list.
        tool: String,
    },
    /// One named external connection (MCP/OAuth slug).
    Connection {
        /// Connection slug.
        slug: String,
    },
    /// One opaque secret reference restricted to allowlisted target hosts and optional operations.
    #[serde(rename_all = "camelCase")]
    SecretOperation {
        /// Opaque secret reference id (never raw secret bytes).
        secret_ref: String,
        /// Allowlisted target hosts (`exact` or `*.suffix`, never bare `*`).
        allowed_hosts: BTreeSet<String>,
        /// Allowed ports (default `{443}`).
        ports: BTreeSet<u16>,
        /// Optional operation allowlist (empty permits any named operation on that secretRef + host).
        #[serde(default)]
        operations: BTreeSet<String>,
    },
    /// Draft-only curator queue submission target.
    CuratorQueue,
}

/// The concrete object of one call. The host builds it from the request it routes, never from package text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    /// One object.
    Entity {
        /// Object kind.
        object: ObjectKind,
        /// Object id.
        id: String,
        /// Project that contains it, when it has one.
        project: Option<Uuid>,
        /// Team that owns it, when it has one.
        team: Option<TeamId>,
    },
    /// One outbound host and port.
    Host {
        /// Lower-case host name.
        host: String,
        /// Port.
        port: u16,
    },
    /// One executor.
    Machine {
        /// The harness id of the runtime.
        id: HarnessId,
    },
    /// One connection slug.
    Connection {
        /// Connection slug.
        slug: String,
    },
    /// One opaque secret injection operation against one target host and port.
    #[serde(rename_all = "camelCase")]
    SecretOp {
        /// Opaque secret reference id.
        secret_ref: String,
        /// Lower-case target host.
        host: String,
        /// Target port (HTTPS 443 by default).
        port: u16,
        /// Logical operation name.
        operation: String,
    },
    /// Draft-only submission to the curator queue.
    CuratorQueue,
}

impl Scope {
    /// The team of the profile a package is installed in. A catalog release is written before
    /// anyone installs it, so it cannot name the team: the broker reads it from the install.
    pub const INSTALLED_TEAM: Self = Self::Team {
        id: TeamId(Uuid::nil()),
    };

    /// Whether a grant of an install in `team`'s profile contains the target. A personal profile
    /// has no team, so [`Self::INSTALLED_TEAM`] there is whatever the caller can already open,
    /// which the broker checks next.
    #[must_use]
    pub fn covers_from(&self, team: Option<TeamId>, target: &Target) -> bool {
        if *self != Self::INSTALLED_TEAM {
            return self.covers(target);
        }
        match (team, target) {
            (Some(installed), Target::Entity { team, .. }) => *team == Some(installed),
            (None, Target::Entity { .. }) => true,
            _ => false,
        }
    }

    /// Whether the scope contains the target. A missing fact is `false`.
    #[must_use]
    pub fn covers(&self, target: &Target) -> bool {
        match (self, target) {
            (
                Self::Entities { object, ids },
                Target::Entity {
                    object: kind, id, ..
                },
            ) => object == kind && ids.contains(id),
            (Self::Project { id }, Target::Entity { project, .. }) => project.as_ref() == Some(id),
            (Self::Team { id }, Target::Entity { team, .. }) => team.as_ref() == Some(id),
            (Self::Hosts { patterns, ports }, Target::Host { host, port }) => {
                let normalized = host.to_ascii_lowercase();
                ports.contains(port)
                    && patterns
                        .iter()
                        .any(|pattern| host_matches(pattern, &normalized))
            }
            (Self::Machine { id }, Target::Machine { id: machine }) => id == machine,
            (Self::Connection { slug }, Target::Connection { slug: target_slug }) => {
                slug == target_slug
            }
            (
                Self::SecretOperation {
                    secret_ref,
                    allowed_hosts,
                    ports,
                    operations,
                },
                Target::SecretOp {
                    secret_ref: target_ref,
                    host,
                    port,
                    operation,
                },
            ) => {
                let normalized = host.to_ascii_lowercase();
                let port_ok = if ports.is_empty() {
                    *port == 443
                } else {
                    ports.contains(port)
                };
                let op_ok = operations.is_empty() || operations.contains(operation);
                secret_ref == target_ref
                    && port_ok
                    && op_ok
                    && allowed_hosts
                        .iter()
                        .any(|pattern| host_matches(pattern, &normalized))
            }
            (Self::CuratorQueue, Target::CuratorQueue) => true,
            _ => false,
        }
    }
}

/// `*.example.com` matches `a.example.com` and not `example.com` or `badexample.com`.
/// Bare `*` never matches anything. Other patterns match exactly.
#[must_use]
pub fn host_matches(pattern: &str, host: &str) -> bool {
    let pattern = pattern.trim().to_ascii_lowercase();
    let host = host.trim().to_ascii_lowercase();
    if pattern.is_empty() || host.is_empty() || pattern == "*" || pattern == "*." {
        return false;
    }
    match pattern.strip_prefix("*.") {
        Some(suffix) if !suffix.is_empty() && suffix.contains('.') => host
            .strip_suffix(suffix)
            .is_some_and(|label| label.len() > 1 && label.ends_with('.')),
        Some(_) => false,
        None => pattern == host,
    }
}

/// How long a grant lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Validity {
    /// Consumed by exactly one operation.
    Once {
        /// The operation that may consume it.
        operation: OperationId,
    },
    /// Until a time.
    Until {
        /// End of validity.
        at: DateTime<Utc>,
    },
    /// Until the agent session ends.
    Session {
        /// Agent session id.
        session: Uuid,
    },
    /// Until revoked.
    Standing,
}

#[cfg(test)]
mod test;
