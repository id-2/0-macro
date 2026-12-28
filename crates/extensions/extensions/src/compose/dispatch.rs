//! The one dispatcher of package `agentTool` contributions.
//!
//! The composing service declares every `agentTool` of the catalog ([`tool_entries`]) and attaches a handler to
//! the ones this build can run. A tool is offered to the agent only when it has a handler and its key
//! (`<package>/<tool>`) is on the service's allow list, so tools go live in waves. A declared tool without a
//! handler is never listed; health reports it as `handler_missing`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use extension_manifest::ExtensionManifest;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::domain::models::{self, ErrorCode, PartId};
use crate::inbound::agent_tools::package_tools::package_tool_name;
use crate::inbound::agent_tools::ports::{
    DeclaredAgentTool, ManagementError, PackageToolRegistration, PackageToolResult, ToolHint,
};

/// Host default upper bound of a tool result in bytes.
pub const DEFAULT_MAX_RESULT_BYTES: usize = 16 * 1024;

/// Longest a handler may run before the call fails with `host_unavailable`.
pub const HANDLER_TIMEOUT: Duration = Duration::from_secs(30);

/// One handler call. Identity comes from the host, never from `input`.
#[derive(Clone, Copy, Debug)]
pub struct HandlerCall<'a> {
    /// The acting user.
    pub user_id: &'a RoxUserIdStr<'static>,
    /// Profile of the install.
    pub profile_id: Uuid,
    /// Install the tool belongs to.
    pub install_id: Uuid,
    /// Agent session, when known.
    pub session_id: Option<Uuid>,
    /// Call id; a handler must be safe to repeat for it.
    pub call_id: Uuid,
    /// Arguments, already checked against the input schema.
    pub input: &'a serde_json::Value,
}

/// The server code of one `agentTool`.
#[async_trait::async_trait]
pub trait PackageToolHandler: Send + Sync + 'static {
    /// Run the tool. An error is a closed code the model reads.
    async fn call(&self, call: HandlerCall<'_>) -> Result<PackageToolResult, ErrorCode>;
}

/// One declared `agentTool`, with its handler when this build has one.
#[derive(Clone)]
pub struct ToolEntry {
    /// Package id.
    pub package_id: String,
    /// Contribution id, the tool's local name.
    pub contribution_id: String,
    /// Part that enables the tool; `None` means on while the package is on.
    pub part: Option<String>,
    /// English text for the model.
    pub description: String,
    /// JSON Schema of the arguments.
    pub input_schema: serde_json::Value,
    /// Effect class from the manifest.
    pub hint: ToolHint,
    /// Sent with every request instead of through tool search.
    pub always_listed: bool,
    /// Capabilities checked before every call.
    pub requires: Vec<String>,
    /// Upper bound of `data` in bytes.
    pub max_result_bytes: usize,
    /// How long the handler may run: the manifest's `limits.timeoutMs`, at
    /// most [`HANDLER_TIMEOUT`].
    pub timeout: Duration,
    /// Server code, when this build has it.
    pub handler: Option<Arc<dyn PackageToolHandler>>,
}

impl ToolEntry {
    /// The manifest documentation, without implying a handler or grant exists.
    #[must_use]
    pub fn declaration(&self) -> DeclaredAgentTool {
        DeclaredAgentTool {
            contribution_id: self.contribution_id.clone(),
            model_name: package_tool_name(&self.package_id, &self.contribution_id),
            part: self.part.clone(),
            description: self.description.clone(),
            input_schema: self.input_schema.clone(),
            hint: self.hint,
            requires: self.requires.clone(),
            always_listed: self.always_listed,
        }
    }

    /// `<package>/<tool>`, the key of the allow list.
    #[must_use]
    pub fn key(&self) -> String {
        format!("{}/{}", self.package_id, self.contribution_id)
    }
}

impl PartialEq for ToolEntry {
    fn eq(&self, other: &Self) -> bool {
        self.package_id == other.package_id
            && self.contribution_id == other.contribution_id
            && self.part == other.part
            && self.description == other.description
            && self.input_schema == other.input_schema
            && self.hint == other.hint
            && self.always_listed == other.always_listed
            && self.requires == other.requires
            && self.max_result_bytes == other.max_result_bytes
            && match (&self.handler, &other.handler) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl Eq for ToolEntry {}

impl std::fmt::Debug for ToolEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolEntry")
            .field("key", &self.key())
            .field("has_handler", &self.handler.is_some())
            .finish_non_exhaustive()
    }
}

/// Every `agentTool` of `manifest`, without handlers.
#[must_use]
pub fn tool_entries(manifest: &ExtensionManifest) -> Vec<ToolEntry> {
    manifest
        .contributions
        .iter()
        .filter_map(|contribution| {
            let tool = contribution.as_agent_tool()?;
            Some(ToolEntry {
                package_id: manifest.id.as_str().to_owned(),
                contribution_id: tool.id.as_str().to_owned(),
                part: contribution.part().map(|part| part.as_str().to_owned()),
                description: tool.description.to_owned(),
                input_schema: serde_json::Value::Object(tool.input_schema.clone()),
                hint: match tool.hint {
                    extension_manifest::ToolHint::Readonly => ToolHint::Readonly,
                    extension_manifest::ToolHint::Write => ToolHint::Write,
                    extension_manifest::ToolHint::Destructive => ToolHint::Destructive,
                },
                always_listed: tool.always_listed,
                requires: tool
                    .requires
                    .iter()
                    .map(|capability| capability.as_str().to_owned())
                    .collect(),
                max_result_bytes: tool
                    .limits
                    .and_then(|limits| limits.max_result_bytes)
                    .map_or(DEFAULT_MAX_RESULT_BYTES, |bytes| {
                        usize::try_from(bytes)
                            .unwrap_or(DEFAULT_MAX_RESULT_BYTES)
                            .min(DEFAULT_MAX_RESULT_BYTES)
                    }),
                timeout: tool
                    .limits
                    .and_then(|limits| limits.timeout_ms)
                    .map_or(HANDLER_TIMEOUT, |ms| {
                        Duration::from_millis(u64::from(ms)).min(HANDLER_TIMEOUT)
                    }),
                handler: None,
            })
        })
        .collect()
}

/// Per-package tool counts for health.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolCounts {
    /// Tools offered to the agent.
    pub live: u32,
    /// Declared tools without a handler, or not yet on the allow list.
    pub missing: u32,
}

/// Declared tools, their handlers and the allow list.
#[derive(Debug, Default)]
pub struct ToolDispatcher {
    entries: BTreeMap<(String, String), ToolEntry>,
    allowed: BTreeSet<String>,
    timeout: Option<Duration>,
}

impl ToolDispatcher {
    /// Over `entries`; a later entry with the same key replaces an earlier one. `allowed` holds
    /// `<package>/<tool>` keys.
    #[must_use]
    pub fn new(
        entries: impl IntoIterator<Item = ToolEntry>,
        allowed: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            entries: entries
                .into_iter()
                .map(|entry| {
                    (
                        (entry.package_id.clone(), entry.contribution_id.clone()),
                        entry,
                    )
                })
                .collect(),
            allowed: allowed.into_iter().collect(),
            timeout: None,
        }
    }

    /// Attach `handler` to a declared tool. Returns `false` when no such tool is declared.
    pub fn attach(
        &mut self,
        package_id: &str,
        contribution_id: &str,
        handler: Arc<dyn PackageToolHandler>,
    ) -> bool {
        match self
            .entries
            .get_mut(&(package_id.to_owned(), contribution_id.to_owned()))
        {
            Some(entry) => {
                entry.handler = Some(handler);
                true
            }
            None => false,
        }
    }

    /// Override [`HANDLER_TIMEOUT`].
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    fn live(&self, entry: &ToolEntry) -> bool {
        entry.handler.is_some() && self.allowed.contains(&entry.key())
    }

    fn of_package<'a>(&'a self, package_id: &'a str) -> impl Iterator<Item = &'a ToolEntry> + 'a {
        self.entries
            .range((package_id.to_owned(), String::new())..)
            .take_while(move |((package, _), _)| package == package_id)
            .map(|(_, entry)| entry)
    }

    /// Live and missing tool counts of `package_id`.
    #[must_use]
    pub fn counts(&self, package_id: &str) -> ToolCounts {
        let mut counts = ToolCounts::default();
        for entry in self.of_package(package_id) {
            if self.live(entry) {
                counts.live += 1;
            } else {
                counts.missing += 1;
            }
        }
        counts
    }

    /// The live tools of one enabled install for `user_id`. A tool of a disabled part is absent.
    #[must_use]
    pub fn registrations(
        &self,
        user_id: &RoxUserIdStr<'static>,
        install: &models::Install,
    ) -> Vec<PackageToolRegistration> {
        if !install.enabled || install.removed_at.is_some() {
            return Vec::new();
        }
        self.of_package(install.package_id.as_str())
            .filter(|entry| self.live(entry))
            .filter(|entry| {
                entry.part.as_deref().is_none_or(|part| {
                    PartId::parse(part).is_ok_and(|part| install.part_enabled(&part))
                })
            })
            .map(|entry| PackageToolRegistration {
                user_id: user_id.clone(),
                profile_id: install.profile_id.0,
                install_id: install.id.0,
                package_id: entry.package_id.clone(),
                version: install.active_version.as_str().to_owned(),
                contribution_id: entry.contribution_id.clone(),
                generation: i64::try_from(install.generation).unwrap_or(i64::MAX),
                authority_epoch: i64::try_from(install.authority_epoch).unwrap_or(i64::MAX),
                description: entry.description.clone(),
                input_schema: entry.input_schema.clone(),
                hint: entry.hint,
                always_listed: entry.always_listed,
                requires: entry.requires.clone(),
                max_result_bytes: entry.max_result_bytes,
            })
            .collect()
    }

    /// Check `input` against the declared schema of `registration`. A failure names the JSON pointer of the
    /// first failing field and never the value.
    ///
    /// # Errors
    /// `invalid_input` when the input does not match; `handler_missing` when the tool is not live.
    pub fn validate(
        &self,
        registration: &PackageToolRegistration,
        input: &serde_json::Value,
    ) -> Result<(), ManagementError> {
        let entry = self.entry(registration)?;
        let validator = jsonschema::validator_for(&entry.input_schema).map_err(|_| {
            ManagementError::new(
                ErrorCode::HandlerMissing,
                "This extension tool declares an unusable input schema.",
            )
        })?;
        if let Some(error) = validator.iter_errors(input).next() {
            let mut refusal = ManagementError::new(
                ErrorCode::InvalidInput,
                "Fix the arguments to match the tool's input schema and call again.",
            );
            refusal.pointer = Some(error.instance_path().as_str().to_owned());
            return Err(refusal);
        }
        Ok(())
    }

    fn entry(&self, registration: &PackageToolRegistration) -> Result<&ToolEntry, ManagementError> {
        self.entries
            .get(&(
                registration.package_id.clone(),
                registration.contribution_id.clone(),
            ))
            .filter(|entry| self.live(entry))
            .ok_or_else(|| {
                ManagementError::new(
                    ErrorCode::HandlerMissing,
                    "This extension tool has no server handler in this build.",
                )
            })
    }

    /// Run the handler of `registration`, bounded by the handler timeout.
    ///
    /// # Errors
    /// `handler_missing` for a tool that is not live, `host_unavailable` on timeout, or the handler's code.
    pub async fn run(
        &self,
        registration: &PackageToolRegistration,
        call: HandlerCall<'_>,
    ) -> Result<PackageToolResult, ManagementError> {
        let entry = self.entry(registration)?;
        let handler = entry
            .handler
            .clone()
            .ok_or_else(|| ManagementError::new(ErrorCode::HandlerMissing, "No handler."))?;
        match tokio::time::timeout(self.timeout.unwrap_or(entry.timeout), handler.call(call)).await
        {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(code)) => Err(ManagementError::new(
                code,
                "The extension tool failed. Tell the user; do not retry it unchanged.",
            )),
            Err(_) => Err(ManagementError::new(
                ErrorCode::HostUnavailable,
                "The extension tool took too long and was stopped. Try again later.",
            )),
        }
    }
}
