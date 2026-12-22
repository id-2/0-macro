//! `ExtensionToolSet`: the agent tools of enabled packages (contract section 9.2).
//!
//! One generic toolset; no per-package code. It lists the tools the service
//! derives for one caller at the start of a turn, under the names
//! `ext__<package>__<tool>`, and routes a call by the registration it listed,
//! never by parsing the name.
//!
//! Dispatch order for one call:
//!
//! 1. Resolve the registration from this listing. A tool of a package that was
//!    disabled, revoked or removed before the listing is absent and gives
//!    `not_found`. The listing belongs to one account: a call whose resolved
//!    account differs (another `acting_as`) gives `not_found` too.
//! 2. and 3. `ScopedToolGate` and `acting_as` run in the host before this
//!    toolset: in the built-in agent `GatedToolSet` treats an `ext__` name as a
//!    native tool, asks `NativeToolGate::check`, strips `acting_as` and sets
//!    `RequestContext::user_id` to the resolved account.
//! 4. Validate the arguments (`ExtensionManagement::validate_tool_input`).
//! 5. Ask the host decision function. It re-reads the install, so a package
//!    disabled or a grant revoked after the listing is refused here.
//! 6. Quota, 7. handler and 9. audit (`ExtensionManagement::run_package_tool`).
//! 8. Cut the result: `text` to 4 KiB, `data` to `maxResultBytes`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ai_toolset::{
    RequestContext, RequestSchema, SearchableTool, ToolCallError, ToolCallFuture, ToolInfo,
    ToolSet, ToolSetError,
};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use super::management::tool_error;
use super::ports::{
    Caller, ErrorCode, ExtensionManagement, HostToolDecision, ManagementError, PackageToolCall,
    PackageToolFacts, PackageToolRegistration, PackageToolResult, ToolDecision, codes,
};

/// Prefix of every package tool name.
pub const PACKAGE_TOOL_PREFIX: &str = "ext__";
/// Separator between the package and tool segments.
const SEPARATOR: &str = "__";
/// Upper bound of a model-facing name (section 9.2).
pub const MAX_TOOL_NAME_LEN: usize = 64;
/// Upper bound of the `text` of a result (section 9.2).
pub const MAX_RESULT_TEXT_BYTES: usize = 4096;
/// The toolset name the model sees in the tool-search hint.
const TOOLSET_NAME: &str = "Extensions";

/// `ext__<package>__<tool>`: `.` and `-` of the package id and `-` of the
/// contribution id become `_`. `None` when the name exceeds 64 characters or a
/// segment holds a character a provider refuses; manifest validation refuses
/// such a package first (`schema_invalid`, `tool_name_collision`).
#[must_use]
pub fn package_tool_name(package_id: &str, contribution_id: &str) -> Option<String> {
    let package = package_id.replace(['.', '-'], "_");
    let tool = contribution_id.replace('-', "_");
    let valid = |segment: &str| {
        !segment.is_empty()
            && !segment.contains(SEPARATOR)
            && segment
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    if !valid(&package) || !valid(&tool) {
        return None;
    }
    let name = format!("{PACKAGE_TOOL_PREFIX}{package}{SEPARATOR}{tool}");
    (name.len() <= MAX_TOOL_NAME_LEN).then_some(name)
}

/// Whether `tool_name` belongs to this toolset's namespace.
#[must_use]
pub fn is_package_tool(tool_name: &str) -> bool {
    tool_name.starts_with(PACKAGE_TOOL_PREFIX)
}

/// The package tools of one caller for one turn.
pub struct ExtensionToolSet {
    management: Arc<dyn ExtensionManagement>,
    decision: Arc<dyn HostToolDecision>,
    user_id: RoxUserIdStr<'static>,
    session_id: Option<Uuid>,
    tools: BTreeMap<String, PackageToolRegistration>,
}

impl std::fmt::Debug for ExtensionToolSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtensionToolSet")
            .field("user_id", &self.user_id)
            .field("session_id", &self.session_id)
            .field("tools", &self.tools.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl ExtensionToolSet {
    /// List the package tools of `user_id`'s effective profile. Writes nothing.
    /// A registration whose name cannot be built, or that repeats a name, is
    /// left out and logged: validation should have refused it.
    pub async fn for_caller(
        management: Arc<dyn ExtensionManagement>,
        decision: Arc<dyn HostToolDecision>,
        user_id: RoxUserIdStr<'static>,
        session_id: Option<Uuid>,
    ) -> Result<Self, ManagementError> {
        let caller = Caller::program(user_id.clone(), session_id);
        let mut tools = BTreeMap::new();
        for registration in management.package_tools(&caller).await? {
            // The service lists for the caller only; a foreign row is a bug there.
            if registration.user_id != user_id {
                tracing::error!(
                    package_id = %registration.package_id,
                    "package tool listed for another account was dropped"
                );
                continue;
            }
            let Some(name) =
                package_tool_name(&registration.package_id, &registration.contribution_id)
            else {
                tracing::warn!(
                    package_id = %registration.package_id,
                    contribution_id = %registration.contribution_id,
                    "package tool name is invalid; tool not listed"
                );
                continue;
            };
            if tools.contains_key(&name) {
                tracing::warn!(%name, "package tool name collision; second tool not listed");
                continue;
            }
            tools.insert(name, registration);
        }
        Ok(Self {
            management,
            decision,
            user_id,
            session_id,
            tools,
        })
    }

    /// Whether the listing holds no tool.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// Names listed, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.tools.keys().map(String::as_str)
    }

    /// Keep only the listed tools named in `names`.
    fn retain(&mut self, names: &BTreeSet<String>) {
        self.tools.retain(|name, _| names.contains(name));
    }

    fn schema_of(registration: &PackageToolRegistration) -> schemars::Schema {
        schemars::Schema::try_from(registration.input_schema.clone())
            .unwrap_or_else(|_| schemars::json_schema!({ "type": "object" }))
    }

    async fn call(
        &self,
        request_context: RequestContext,
        tool_name: &str,
        input: &serde_json::Value,
    ) -> Result<Result<PackageToolResult, ToolCallError>, ToolSetError> {
        // Step 1: the listing. Absent means disabled, revoked, removed or foreign.
        let Some(registration) = self.tools.get(tool_name) else {
            return Err(ToolSetError::NotFound(tool_name.to_owned()));
        };
        // The listing belongs to one account. A call resolved to another
        // account (a different `acting_as`) sees no tool of this profile.
        if request_context.user_id != self.user_id {
            return Ok(Err(refusal(
                codes::NOT_FOUND,
                "This extension tool is not available for the selected account.",
            )));
        }
        // Step 4: arguments against the manifest schema.
        if let Err(error) = self
            .management
            .validate_tool_input(registration, input)
            .await
        {
            return Ok(Err(tool_error(error)));
        }
        // Step 5: the host decision function, every call.
        let call_id = Uuid::now_v7();
        let facts = PackageToolFacts {
            session_id: self.session_id,
            user_id: request_context.user_id.clone(),
            profile_id: registration.profile_id,
            install_id: registration.install_id,
            contribution_id: registration.contribution_id.clone(),
            generation: registration.generation,
            authority_epoch: registration.authority_epoch,
            requires: registration.requires.clone(),
            class: registration.hint.into(),
            tool_call_id: call_id,
        };
        let decision = tokio::select! {
            biased;
            () = request_context.cancel.cancelled() => {
                return Ok(Err(refusal(CANCELLED, "The turn was cancelled; nothing was done.")));
            }
            decision = self.decision.decide(&facts) => decision,
        };
        match decision {
            ToolDecision::Run => {}
            ToolDecision::Hold { reason: _ } => {
                return Ok(Err(refusal(
                    ErrorCode::ConsentMissing,
                    "This extension tool call needs approval in the app before it can run.",
                )));
            }
            ToolDecision::Refuse { code } => {
                return Ok(Err(refusal(code, next_step_for(code))));
            }
        }
        // Steps 6, 7 and 9, cancelled with the turn.
        let caller = Caller::program(request_context.user_id.clone(), self.session_id);
        let run = self.management.run_package_tool(
            &caller,
            PackageToolCall {
                registration,
                call_id,
                input,
            },
        );
        let result = tokio::select! {
            biased;
            () = request_context.cancel.cancelled() => {
                return Ok(Err(refusal(CANCELLED, "The turn was cancelled; the extension tool was stopped.")));
            }
            result = run => result,
        };
        // Step 8.
        Ok(result
            .map(|result| cut(result, registration.max_result_bytes))
            .map_err(tool_error))
    }
}

/// Code of a turn cancelled while a package tool waited or ran (contract 6.6).
const CANCELLED: ErrorCode = ErrorCode::Cancelled;

/// What a model does after a refusal code.
fn next_step_for(code: ErrorCode) -> &'static str {
    match code {
        codes::DEACTIVATED => {
            "The extension was turned off. Do not call its tools; tell the user if they need it."
        }
        codes::PERMISSION_REVOKED | codes::PERMISSION_DENIED => {
            "The extension lacks a permission. Tell the user; only they can grant it in the app."
        }
        codes::QUOTA_EXCEEDED => "The extension reached its call limit. Try again later.",
        codes::HOST_UNAVAILABLE => "The extension service is unavailable. Try again later.",
        _ => "The call was refused. Do not retry it unchanged.",
    }
}

fn refusal(code: ErrorCode, next_step: &str) -> ToolCallError {
    tool_error(ManagementError::new(code, next_step))
}

/// Cut a result to its limits (section 9.2, step 8). `text` keeps whole
/// characters. `data` over the limit is dropped and `text` says so.
pub(crate) fn cut(mut result: PackageToolResult, max_data_bytes: usize) -> PackageToolResult {
    if result.text.len() > MAX_RESULT_TEXT_BYTES {
        let mut end = MAX_RESULT_TEXT_BYTES;
        while !result.text.is_char_boundary(end) {
            end -= 1;
        }
        result.text.truncate(end);
    }
    if let Some(data) = &result.data {
        let size = serde_json::to_vec(data).map_or(usize::MAX, |bytes| bytes.len());
        if size > max_data_bytes {
            result.data = None;
            let note = " [card data omitted: over the size limit]";
            if result.text.len() + note.len() <= MAX_RESULT_TEXT_BYTES {
                result.text.push_str(note);
            }
        }
    }
    result
}

impl<Context: Send + Sync + 'static> ToolSet<Context> for ExtensionToolSet {
    fn dispatch_tool_call<'a>(
        &'a self,
        _context: Context,
        request_context: RequestContext,
        tool_name: &'a str,
        json: &'a serde_json::Value,
    ) -> ToolCallFuture<'a> {
        Box::pin(async move {
            let result = self.call(request_context, tool_name, json).await?;
            Ok(result.and_then(|result| {
                serde_json::to_value(result).map_err(|error| ToolCallError {
                    description: "The extension returned a result that could not be read."
                        .to_owned(),
                    internal_error: error.into(),
                })
            }))
        })
    }

    /// Only `alwaysListed` tools go out with every request.
    fn request_schemas(&self) -> Option<Vec<RequestSchema>> {
        let schemas: Vec<_> = self
            .tools
            .iter()
            .filter(|(_, registration)| registration.always_listed)
            .map(|(name, registration)| RequestSchema {
                name: name.clone(),
                description: registration.description.clone(),
                schema: Self::schema_of(registration),
            })
            .collect();
        (!schemas.is_empty()).then_some(schemas)
    }

    /// Every other tool is found through tool search.
    fn searchable_catalog(&self) -> Vec<SearchableTool> {
        self.tools
            .iter()
            .filter(|(_, registration)| !registration.always_listed)
            .map(|(name, registration)| SearchableTool {
                name: name.clone(),
                description: registration.description.clone(),
                schema: Self::schema_of(registration),
            })
            .collect()
    }

    fn searchable_toolset_names(&self) -> Vec<String> {
        if self
            .tools
            .values()
            .any(|registration| !registration.always_listed)
        {
            vec![TOOLSET_NAME.to_owned()]
        } else {
            Vec::new()
        }
    }

    fn routing_description<'a>(&'a self, tool_name: &'a str) -> Option<ToolInfo> {
        self.tools
            .get(tool_name)
            .map(|registration| ToolInfo::ExternalTool {
                service_name: registration.package_id.clone(),
                tool_name: registration.contribution_id.clone(),
                display_name: None,
            })
    }
}

/// A turn's toolset with the package tools beside it. `ext__` names go to the
/// package tools; every other name goes to `inner`.
pub struct WithPackageTools<Context> {
    inner: Arc<dyn ToolSet<Context> + Send + Sync>,
    packages: ExtensionToolSet,
}

impl<Context> WithPackageTools<Context> {
    /// Put `packages` beside `inner`.
    pub fn new(inner: Arc<dyn ToolSet<Context> + Send + Sync>, packages: ExtensionToolSet) -> Self {
        Self { inner, packages }
    }
}

impl<Context: Send + Sync + 'static> ToolSet<Context> for WithPackageTools<Context> {
    fn dispatch_tool_call<'a>(
        &'a self,
        context: Context,
        request_context: RequestContext,
        tool_name: &'a str,
        json: &'a serde_json::Value,
    ) -> ToolCallFuture<'a> {
        if is_package_tool(tool_name) {
            ToolSet::<Context>::dispatch_tool_call(
                &self.packages,
                context,
                request_context,
                tool_name,
                json,
            )
        } else {
            self.inner
                .dispatch_tool_call(context, request_context, tool_name, json)
        }
    }

    fn request_schemas(&self) -> Option<Vec<RequestSchema>> {
        let mut schemas = self.inner.request_schemas().unwrap_or_default();
        schemas.extend(ToolSet::<Context>::request_schemas(&self.packages).unwrap_or_default());
        (!schemas.is_empty()).then_some(schemas)
    }

    fn searchable_catalog(&self) -> Vec<SearchableTool> {
        let mut tools = self.inner.searchable_catalog();
        tools.extend(ToolSet::<Context>::searchable_catalog(&self.packages));
        tools
    }

    fn searchable_toolset_names(&self) -> Vec<String> {
        let mut names = self.inner.searchable_toolset_names();
        names.extend(ToolSet::<Context>::searchable_toolset_names(&self.packages));
        names
    }

    fn routing_description<'a>(&'a self, tool_name: &'a str) -> Option<ToolInfo> {
        if is_package_tool(tool_name) {
            ToolSet::<Context>::routing_description(&self.packages, tool_name)
        } else {
            self.inner.routing_description(tool_name)
        }
    }
}

/// Which of its owner's package tools one session's turns are offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionToolScope {
    /// Every tool listed for the owner: a conversation the owner drives.
    All,
    /// Only these names, each still listed for the owner: an unattended
    /// session, such as a routine's step, offered what it was set up with.
    Only(BTreeSet<String>),
}

/// Says which package tools each session may be offered.
#[async_trait::async_trait]
pub trait SessionToolScopes: Send + Sync {
    /// The scope of `session_id`. An error offers the session no package
    /// tool.
    async fn scope(&self, session_id: Uuid) -> Result<SessionToolScope, ManagementError>;
}

/// Builds the package tools of a turn. A host holds one and calls it per turn,
/// so a package disabled between turns is absent from the next listing.
#[derive(Clone)]
pub struct PackageToolSource {
    management: Arc<dyn ExtensionManagement>,
    decision: Arc<dyn HostToolDecision>,
    scopes: Option<Arc<dyn SessionToolScopes>>,
}

impl PackageToolSource {
    /// A source over the management service and the host decision function.
    #[must_use]
    pub fn new(
        management: Arc<dyn ExtensionManagement>,
        decision: Arc<dyn HostToolDecision>,
    ) -> Self {
        Self {
            management,
            decision,
            scopes: None,
        }
    }

    /// Offer each session's turns only the tools `scopes` allows it.
    #[must_use]
    pub fn with_session_scopes(mut self, scopes: Arc<dyn SessionToolScopes>) -> Self {
        self.scopes = Some(scopes);
        self
    }

    /// The package tools of `user_id` for one turn, within the session's
    /// scope. `None` when the user has none the session may be offered, or
    /// when the listing or the scope failed: that offers no package tool and
    /// fails no turn.
    pub async fn for_turn(
        &self,
        user_id: RoxUserIdStr<'static>,
        session_id: Option<Uuid>,
    ) -> Option<ExtensionToolSet> {
        let scope = match (&self.scopes, session_id) {
            (Some(scopes), Some(session)) => match scopes.scope(session).await {
                Ok(SessionToolScope::Only(names)) if names.is_empty() => return None,
                Ok(scope) => scope,
                Err(error) => {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "package tool scope was not read"
                    );
                    return None;
                }
            },
            // Scoped, but no session to scope: offer nothing.
            (Some(_), None) => return None,
            (None, _) => SessionToolScope::All,
        };
        let mut tools = match ExtensionToolSet::for_caller(
            Arc::clone(&self.management),
            Arc::clone(&self.decision),
            user_id,
            session_id,
        )
        .await
        {
            Ok(tools) => tools,
            Err(error) => {
                tracing::warn!(code = error.code.as_str(), "package tools were not listed");
                return None;
            }
        };
        if let SessionToolScope::Only(names) = &scope {
            tools.retain(names);
        }
        (!tools.is_empty()).then_some(tools)
    }
}
