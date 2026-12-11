//! The closed capability vocabulary (v0.2) and the permission requests of a
//! manifest. A write capability never implies its read capability.

use crate::contribution::ObjectType;
use crate::ids::{HostPattern, LocalId, MessageKey};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use specta::Type;

/// One name of the capability vocabulary, `<noun>.<verb>`.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    Type,
)]
pub enum Capability {
    #[serde(rename = "tasks.read")]
    TasksRead,
    #[serde(rename = "tasks.write")]
    TasksWrite,
    #[serde(rename = "projects.read")]
    ProjectsRead,
    #[serde(rename = "sessions.read")]
    SessionsRead,
    #[serde(rename = "sessions.write")]
    SessionsWrite,
    #[serde(rename = "sessions.start")]
    SessionsStart,
    /// Link a session to a task, or move the link (`PUT /agent-sessions/{id}/task`).
    #[serde(rename = "sessions.link")]
    SessionsLink,
    /// Share a session via `entity_access` (read-only/write/fork) and revoke shares (v0.2, D14).
    #[serde(rename = "sessions.share")]
    SessionsShare,
    #[serde(rename = "messages.write")]
    MessagesWrite,
    #[serde(rename = "model.call")]
    ModelCall,
    /// Read per-session usage/cost aggregates (v0.2, B18).
    #[serde(rename = "usage.read")]
    UsageRead,
    #[serde(rename = "documents.read")]
    DocumentsRead,
    #[serde(rename = "documents.write")]
    DocumentsWrite,
    /// Read project-scoped memory entries (v0.2, B05).
    #[serde(rename = "memory.read")]
    MemoryRead,
    /// Write project-scoped memory entries (v0.2, B05).
    #[serde(rename = "memory.write")]
    MemoryWrite,
    /// Read authorized attachments metadata and bounded content (v0.2, B15).
    #[serde(rename = "attachments.read")]
    AttachmentsRead,
    /// Read runtime/harness availability and status projection without credentials (v0.2, B14).
    #[serde(rename = "runtimes.read")]
    RuntimesRead,
    #[serde(rename = "messages.read")]
    MessagesRead,
    #[serde(rename = "files.read")]
    FilesRead,
    #[serde(rename = "files.write")]
    FilesWrite,
    #[serde(rename = "network.connect")]
    NetworkConnect,
    #[serde(rename = "network.publish")]
    NetworkPublish,
    #[serde(rename = "process.launch")]
    ProcessLaunch,
    #[serde(rename = "computer.control")]
    ComputerControl,
    #[serde(rename = "connections.use")]
    ConnectionsUse,
    #[serde(rename = "connections.manage")]
    ConnectionsManage,
    /// Opaque-reference credential injection on allowlisted hosts; raw secret bytes never leave host (v0.2).
    #[serde(rename = "secrets.use")]
    SecretsUse,
    /// Propose draft entries from an external verified index into the curator queue only (v0.2, D16).
    #[serde(rename = "catalog.propose")]
    CatalogPropose,
    /// Submit audio to the trusted `/dictation/transcribe` route (v0.2, D21).
    #[serde(rename = "dictation.transcribe")]
    DictationTranscribe,
    /// Open an object in a split beside the current pane. Checked by the web host only.
    #[serde(rename = "ui.split")]
    UiSplit,
    #[serde(rename = "profile.read")]
    ProfileRead,
    #[serde(rename = "profile.write")]
    ProfileWrite,
    #[serde(rename = "agents.delegate")]
    AgentsDelegate,
    /// Reserved raw unredacted journal read; extensions must use `sessions.journal` under `sessions.read`.
    #[serde(rename = "journal.read")]
    JournalRead,
}

/// Whether the host can grant a capability in v0.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    /// The broker and an adapter exist in v0.2.
    Enforced,
    /// Broker and lease engine exist; requires a runtime advertising the matching accept token.
    Executor,
    /// The name is fixed. A manifest may declare it only as optional.
    Reserved,
}

/// A form of scope a grant of a capability may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScopeForm {
    Entities,
    Project,
    Team,
    Hosts,
    PathPrefix,
    Machine,
    MachineTool,
    Connection,
    SecretOperation,
    CuratorQueue,
}

impl Capability {
    /// Every capability in the closed v0.2 vocabulary.
    pub const ALL: [Capability; 34] = [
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

    /// The wire name, such as `tasks.read`.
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

    /// Enforced, executor, or reserved in v0.2.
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
            | Self::UiSplit => CapabilityStatus::Enforced,
            Self::FilesRead | Self::FilesWrite | Self::ProcessLaunch => CapabilityStatus::Executor,
            Self::MessagesRead
            | Self::NetworkPublish
            | Self::ComputerControl
            | Self::ProfileRead
            | Self::ProfileWrite
            | Self::AgentsDelegate
            | Self::JournalRead => CapabilityStatus::Reserved,
        }
    }

    /// True for a capability an executor (`roxd`) serves on a machine.
    pub fn is_executor(self) -> bool {
        matches!(
            self,
            Self::FilesRead
                | Self::FilesWrite
                | Self::NetworkPublish
                | Self::ProcessLaunch
                | Self::ComputerControl
        )
    }

    /// False for a capability that is never a standing grant.
    pub fn allows_standing_grant(self) -> bool {
        !matches!(
            self,
            Self::NetworkPublish | Self::ProcessLaunch | Self::ComputerControl
        )
    }

    /// The scope forms a grant of this capability may take.
    pub fn scope_forms(self) -> &'static [ScopeForm] {
        use ScopeForm::*;
        match self {
            Self::TasksRead | Self::TasksWrite | Self::DocumentsRead | Self::DocumentsWrite => {
                &[Entities, Project, Team]
            }
            Self::ProjectsRead => &[Entities, Team],
            Self::MemoryRead | Self::MemoryWrite => &[Project],
            Self::AttachmentsRead => &[Entities, Project, Team],
            Self::RuntimesRead => &[Team, Machine],
            Self::SessionsRead
            | Self::MessagesRead
            | Self::SessionsLink
            | Self::UsageRead
            | Self::ModelCall
            | Self::JournalRead => &[Entities, Team],
            Self::SessionsWrite | Self::SessionsShare | Self::MessagesWrite => &[Entities],
            Self::SessionsStart | Self::AgentsDelegate | Self::DictationTranscribe => &[Team],
            Self::FilesRead | Self::FilesWrite => &[PathPrefix],
            Self::NetworkConnect => &[Hosts],
            Self::ProcessLaunch => &[MachineTool, Machine],
            Self::NetworkPublish | Self::ComputerControl => &[Machine],
            Self::ConnectionsUse | Self::ConnectionsManage => &[Connection],
            Self::SecretsUse => &[SecretOperation],
            Self::CatalogPropose => &[CuratorQueue],
            Self::ProfileRead | Self::ProfileWrite => &[Team],
            // A layout change in the caller's own tab: no object scope.
            Self::UiSplit => &[],
        }
    }
}

/// The widest scope a grant may take: the upper bound the manifest asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ScopeBound {
    /// Named objects of these types.
    #[serde(rename_all = "camelCase")]
    Entities { object_types: Vec<ObjectType> },
    /// One project.
    Project {},
    /// One team. The widest scope.
    Team {},
    /// These hosts, on these ports (443 when absent).
    Hosts {
        patterns: Vec<HostPattern>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        ports: Vec<u16>,
    },
    /// A path prefix on a machine.
    PathPrefix {},
    /// One machine.
    Machine {},
    /// One closed-list CLI tool on a machine.
    #[serde(rename_all = "camelCase")]
    MachineTool { tool: LocalId },
    /// One connection.
    Connection {},
    /// One opaque secret operation bound to allowlisted target hosts.
    /// Raw secret bytes never reach plugin code, agent context, logs, or events.
    #[serde(rename_all = "camelCase")]
    SecretOperation {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        allowed_hosts: Vec<HostPattern>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[specta(optional)]
        operations: Vec<LocalId>,
    },
    /// Draft-only submission to the curator queue; never publishes to Marketplace.
    CuratorQueue {},
}

impl ScopeBound {
    /// The form of this bound.
    pub fn form(&self) -> ScopeForm {
        match self {
            Self::Entities { .. } => ScopeForm::Entities,
            Self::Project {} => ScopeForm::Project,
            Self::Team {} => ScopeForm::Team,
            Self::Hosts { .. } => ScopeForm::Hosts,
            Self::PathPrefix {} => ScopeForm::PathPrefix,
            Self::Machine {} => ScopeForm::Machine,
            Self::MachineTool { .. } => ScopeForm::MachineTool,
            Self::Connection {} => ScopeForm::Connection,
            Self::SecretOperation { .. } => ScopeForm::SecretOperation,
            Self::CuratorQueue {} => ScopeForm::CuratorQueue,
        }
    }
}

/// One capability the package asks for, with the reason a person reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Type)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PermissionRequest {
    pub capability: Capability,
    pub reason_key: MessageKey,
    /// The package works without it. A reserved capability must be optional.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[specta(optional)]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional, type = ScopeBound)]
    pub scope: Option<ScopeBound>,
}
