//! Step 1 of validation: decode the manifest and check every rule that needs
//! the manifest alone and no host fact. A problem names where it is and what
//! belongs there, never what the manifest holds.

use crate::bot_template;
use crate::capability::{Capability, ScopeBound};
use crate::contribution::{
    AgentWhen, BACKGROUND_TASK_SECONDS, ChatCardRender, Contribution, DocumentCapability, EVENTS,
    HandlerSide, MAX_ADVISOR_TIMEOUT_MS, MAX_AGENT_INSTRUCTIONS_BYTES, MAX_AGENT_SKILL_BYTES,
    MAX_AGENT_SKILL_DESCRIPTION_BYTES, MAX_AGENT_SKILL_NAME_BYTES, MAX_ALWAYS_LISTED,
    MAX_TOOL_NAME_LEN, PanelPlacement, RunsOn, model_tool_name,
};
use crate::manifest::{Execution, ExtensionManifest, Limits, Setting, SourceKind, host_limits};
use crate::problem::{Problem, ProblemCode};
use crate::surface::MAX_TRANSFORM_OPS;
use crate::validate::check_manifest_format;
use crate::version::{DOCUMENT_CREATE_FEATURE, DOCUMENT_PROVIDER_FEATURE, TASK_RUNS_FEATURE};
use lazy_regex::regex_captures;
use serde_json::Value;
use std::collections::BTreeSet;

/// The largest manifest file the decoder reads.
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;

/// Decode `rox-extension.json` from its bytes.
pub fn decode_manifest_bytes(bytes: &[u8]) -> Result<ExtensionManifest, Vec<Problem>> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(vec![Problem::new(
            ProblemCode::SchemaInvalid,
            "manifest",
            format!("should be at most {MAX_MANIFEST_BYTES} bytes"),
        )]);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| {
        vec![Problem::new(
            ProblemCode::SchemaInvalid,
            "manifest",
            "should be a JSON object",
        )]
    })?;
    decode_manifest(&value)
}

/// Decode a manifest and check the rules of the decode step:
/// `schema_invalid`, `id_namespace_mismatch`, `compat_range_empty`, and
/// `capability_unknown` for a capability name outside the vocabulary.
pub fn decode_manifest(value: &Value) -> Result<ExtensionManifest, Vec<Problem>> {
    // A newer format may hold members this build does not know, so its number
    // is read first: the author learns the format is the problem.
    if let Some(format) = value
        .pointer("/compatibility/manifestFormat")
        .and_then(Value::as_u64)
        && let Some(problem) =
            check_manifest_format(Some(u32::try_from(format).unwrap_or(u32::MAX)))
    {
        return Err(vec![problem]);
    }
    let manifest: ExtensionManifest = serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        let message = error.into_inner().to_string();
        vec![decode_problem(&path, &message)]
    })?;
    let problems = check_shape(&manifest);
    if problems.is_empty() {
        Ok(manifest)
    } else {
        Err(problems)
    }
}

fn decode_problem(path: &str, message: &str) -> Problem {
    let place = match path {
        "." => "manifest".to_owned(),
        path => path.to_owned(),
    };
    // Serde buffers an internally tagged contribution, so a bad `requires`
    // entry names only the contribution; the expected list tells it apart.
    let names_capability = place.ends_with(".capability")
        || place.contains(".requires[")
        || message.contains("`tasks.read`");
    if names_capability && message.starts_with("unknown variant") {
        return Problem::new(
            ProblemCode::CapabilityUnknown,
            place,
            "should be a capability of the v0.1 vocabulary",
        );
    }
    Problem::new(ProblemCode::SchemaInvalid, place, without_content(message))
}

/// What serde says is wrong, without the value it found.
fn without_content(message: &str) -> String {
    if let Some((_, field)) = regex_captures!(r"^missing field `([^`]*)`", message) {
        return format!("is missing \"{field}\"");
    }
    if let Some((_, expected)) = regex_captures!(r"^unknown field `[^`]*`, expected (.*)$", message)
    {
        return format!("has a member the manifest does not name; expected {expected}");
    }
    if regex_captures!(r"^unknown field", message).is_some() {
        return "has a member the manifest does not name".to_owned();
    }
    if let Some((_, expected)) =
        regex_captures!(r"^unknown variant `[^`]*`, expected (.*)$", message)
    {
        return format!("should be {expected}");
    }
    if let Some((_, expected)) = regex_captures!(r"^invalid type: [^,]*, expected (.*)$", message) {
        return format!("should be {expected}");
    }
    if let Some((_, expected)) = regex_captures!(r"^invalid value: [^,]*, expected (.*)$", message)
    {
        return format!("should be {expected}");
    }
    // Our checked strings already name only the expected shape.
    if message.starts_with("should be ") {
        return message.to_owned();
    }
    "is not valid".to_owned()
}

struct Found(Vec<Problem>);

impl Found {
    fn schema(&mut self, place: impl Into<String>, detail: impl Into<String>) {
        self.0
            .push(Problem::new(ProblemCode::SchemaInvalid, place, detail));
    }
}

/// Rules over one decoded manifest that the types alone do not hold.
fn check_shape(manifest: &ExtensionManifest) -> Vec<Problem> {
    let mut found = Found(Vec::new());

    // This also keeps `rox.` to publisher `rox`. That the publisher really is
    // Rox is the catalog's check, not the manifest's.
    if manifest.id.publisher() != manifest.publisher.id.as_str() {
        found.0.push(Problem::new(
            ProblemCode::IdNamespaceMismatch,
            "id",
            "should start with publisher.id and a dot",
        ));
    }
    let compatibility = &manifest.compatibility;
    if compatibility.rox.is_empty() {
        found.0.push(Problem::new(
            ProblemCode::CompatRangeEmpty,
            "compatibility.rox",
            "min should be below below",
        ));
    }
    if compatibility.sdk.is_empty() {
        found.0.push(Problem::new(
            ProblemCode::CompatRangeEmpty,
            "compatibility.sdk",
            "min should be below below",
        ));
    }
    for (index, dependency) in manifest.dependencies.iter().enumerate() {
        if dependency.version.is_empty() {
            found.0.push(Problem::new(
                ProblemCode::CompatRangeEmpty,
                format!("dependencies[{index}].version"),
                "min should be below below",
            ));
        }
        if dependency.id == manifest.id {
            found.schema(
                format!("dependencies[{index}].id"),
                "should name another package",
            );
        }
    }

    let name_len = manifest.publisher.name.chars().count();
    if !(1..=80).contains(&name_len) {
        found.schema("publisher.name", "should have 1 to 80 characters");
    }
    if manifest.display.categories.len() > 4 {
        found.schema("display.categories", "should have at most 4 entries");
    }
    unique(
        &mut found,
        "display.categories",
        manifest.display.categories.iter(),
    );
    if let Some(first_run) = manifest
        .listing
        .as_ref()
        .and_then(|listing| listing.first_run.as_ref())
    {
        check_first_run(&mut found, manifest, first_run);
    }

    if manifest.platforms.is_empty() {
        found.schema("platforms", "should have at least 1 entry");
    }
    unique(&mut found, "platforms", manifest.platforms.iter());
    let supported: BTreeSet<&str> = manifest
        .locales
        .supported
        .iter()
        .map(|tag| tag.as_str())
        .collect();
    if !supported.contains("en") || !supported.contains("ru") {
        found.schema("locales.supported", "should contain en and ru");
    }
    unique(
        &mut found,
        "locales.supported",
        manifest.locales.supported.iter(),
    );

    if let Execution::Bundled {
        web: false,
        server: false,
    } = manifest.execution
    {
        found.schema(
            "execution",
            "should set web, server or both for a bundled package",
        );
    }
    check_contributions(&mut found, manifest);
    check_permissions(&mut found, manifest);
    check_remote_mcp(&mut found, manifest);
    check_settings(&mut found, manifest);
    check_limits(&mut found, manifest.limits.as_ref());
    if let Some(template) = &manifest.bot_template {
        found.0.extend(bot_template::check(manifest, template));
    }

    if manifest.source.kind == SourceKind::Adaptation && manifest.source.upstream.is_none() {
        found.schema("source.upstream", "is required for an adaptation");
    }
    if let Some(path) = manifest
        .source
        .upstream
        .as_ref()
        .and_then(|upstream| upstream.path.as_ref())
        && path.escapes()
    {
        found.schema(
            "source.upstream.path",
            "should not contain . or .. segments",
        );
    }
    found.0
}

fn unique<'a, T: Ord + 'a>(found: &mut Found, place: &str, items: impl Iterator<Item = &'a T>) {
    let mut seen = BTreeSet::new();
    if !items.into_iter().all(|item| seen.insert(item)) {
        found.schema(place, "should not repeat an entry");
    }
}

fn check_first_run(
    found: &mut Found,
    manifest: &ExtensionManifest,
    first_run: &crate::manifest::FirstRun,
) {
    let place = "listing.firstRun";
    let target = match (&first_run.command, &first_run.panel) {
        (Some(command), None) => Some((command, true)),
        (None, Some(panel)) => Some((panel, false)),
        _ => None,
    };
    let Some((id, is_command)) = target else {
        found.schema(place, "should name exactly one of command or panel");
        return;
    };
    let exists = manifest.contributions.iter().any(|contribution| {
        contribution.id() == id
            && matches!(
                (contribution, is_command),
                (Contribution::Command { .. }, true) | (Contribution::Panel { .. }, false)
            )
    });
    if !exists {
        found.schema(
            place,
            "should name a command or panel contribution of this package",
        );
    }
}

fn check_contributions(found: &mut Found, manifest: &ExtensionManifest) {
    if manifest.contributions.is_empty() && manifest.bot_template.is_none() {
        found.schema("contributions", "should have at least 1 entry");
    }
    let (web, server) = match manifest.execution {
        Execution::Bundled { web, server } => (web, server),
        Execution::Declarative {} => (false, false),
    };
    let declarative = matches!(manifest.execution, Execution::Declarative {});
    if declarative
        && manifest
            .contributions
            .iter()
            .any(|contribution| contribution.handler().is_some())
    {
        found.schema(
            "execution",
            "should be bundled: a contribution names a handler",
        );
    }
    let mut always_listed = 0;
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        let place = format!("contributions[{index}]");
        if !contribution.platforms().is_empty() {
            unique(
                found,
                &format!("{place}.platforms"),
                contribution.platforms().iter(),
            );
            if contribution
                .platforms()
                .iter()
                .any(|p| !manifest.platforms.contains(p))
            {
                found.schema(
                    format!("{place}.platforms"),
                    "should be a subset of the package platforms",
                );
            }
        }
        if contribution.handler().is_some() && !declarative {
            let module_present = match contribution.runs_on() {
                RunsOn::Web => web,
                RunsOn::Server | RunsOn::Executor => server,
            };
            if !module_present {
                found.schema(
                    format!("{place}.handler"),
                    "runs in a module the execution field does not declare",
                );
            }
        }
        match contribution {
            Contribution::Panel {
                handler,
                view,
                placement,
                object_types,
                ..
            } => {
                if handler.is_some() == view.is_some() {
                    found.schema(&place, "should have exactly one of handler or view");
                }
                if *placement == PanelPlacement::SidePanel && object_types.is_empty() {
                    found.schema(
                        format!("{place}.objectTypes"),
                        "is required for a side-panel",
                    );
                }
                unique(found, &format!("{place}.objectTypes"), object_types.iter());
            }
            Contribution::ObjectAction { object_types, .. } => {
                if object_types.is_empty() {
                    found.schema(
                        format!("{place}.objectTypes"),
                        "should have at least 1 entry",
                    );
                }
                unique(found, &format!("{place}.objectTypes"), object_types.iter());
            }
            Contribution::ChatCard {
                render, handler, ..
            } => {
                if (*render == ChatCardRender::Component) != handler.is_some() {
                    found.schema(
                        format!("{place}.handler"),
                        "is required for render component and absent for render view",
                    );
                }
            }
            Contribution::EventHandler {
                events, runs_on, ..
            } => {
                if events.is_empty() {
                    found.schema(format!("{place}.events"), "should have at least 1 entry");
                }
                unique(found, &format!("{place}.events"), events.iter());
                for (event_index, event) in events.iter().enumerate() {
                    match EVENTS.iter().find(|(name, _, _)| *name == event.as_str()) {
                        None => found.schema(
                            format!("{place}.events[{event_index}]"),
                            "should be an event of the v0.1 list",
                        ),
                        Some((_, side, _)) if side != runs_on => found.schema(
                            format!("{place}.events[{event_index}]"),
                            "is not delivered on the side runsOn names",
                        ),
                        Some(_) => {}
                    }
                }
            }
            Contribution::AgentTool { .. } => {
                let tool = contribution.as_agent_tool().expect("an agent tool");
                let description_len = tool.description.chars().count();
                if !(1..=host_limits::AGENT_TOOL_DESCRIPTION_LENGTH).contains(&description_len) {
                    found.schema(
                        format!("{place}.description"),
                        format!(
                            "should have 1 to {} characters",
                            host_limits::AGENT_TOOL_DESCRIPTION_LENGTH
                        ),
                    );
                }
                if ["oneOf", "anyOf", "allOf"]
                    .iter()
                    .any(|key| tool.input_schema.contains_key(*key))
                {
                    found.schema(
                        format!("{place}.inputSchema"),
                        "should have no oneOf, anyOf or allOf at the root",
                    );
                }
                if tool.input_schema.get("type").and_then(Value::as_str) != Some("object") {
                    found.schema(
                        format!("{place}.inputSchema"),
                        "should have type object at the root",
                    );
                }
                if model_tool_name(&manifest.id, tool.id).len() > MAX_TOOL_NAME_LEN {
                    found.schema(
                        format!("{place}.id"),
                        format!(
                            "makes a model tool name longer than {MAX_TOOL_NAME_LEN} characters"
                        ),
                    );
                }
                if let Some(limits) = tool.limits {
                    at_most(
                        found,
                        &format!("{place}.limits.timeoutMs"),
                        limits.timeout_ms,
                        host_limits::TOOL_TIMEOUT_MS,
                    );
                    at_most(
                        found,
                        &format!("{place}.limits.maxResultBytes"),
                        limits.max_result_bytes,
                        host_limits::TOOL_MAX_RESULT_BYTES,
                    );
                }
                unique(found, &format!("{place}.requires"), tool.requires.iter());
                always_listed += usize::from(tool.always_listed);
            }
            Contribution::BackgroundTask {
                runs_on,
                every_seconds,
                requires,
                ..
            } => {
                match (runs_on, every_seconds) {
                    (Some(HandlerSide::Web), Some(_)) => found.schema(
                        format!("{place}.everySeconds"),
                        "is not allowed on a web task, which runs on demand",
                    ),
                    (Some(HandlerSide::Web), None) => {}
                    (_, Some(seconds)) if BACKGROUND_TASK_SECONDS.contains(seconds) => {}
                    _ => found.schema(format!("{place}.everySeconds"), "should be 60 to 86400"),
                }
                unique(found, &format!("{place}.requires"), requires.iter());
            }
            Contribution::BeforeToolCallAdvisor { timeout_ms, .. } => {
                at_most(
                    found,
                    &format!("{place}.timeoutMs"),
                    *timeout_ms,
                    MAX_ADVISOR_TIMEOUT_MS,
                );
            }
            Contribution::StyleSlot {
                allowed_tokens,
                handler,
                tokens,
                ..
            } => {
                if allowed_tokens.is_empty() {
                    found.schema(
                        format!("{place}.allowedTokens"),
                        "should list at least 1 allowlisted CSS token",
                    );
                }
                unique(
                    found,
                    &format!("{place}.allowedTokens"),
                    allowed_tokens.iter(),
                );
                if handler.is_some() != tokens.is_empty() {
                    found.schema(
                        &place,
                        "should have exactly one of handler or non-empty tokens",
                    );
                }
                for (name, value) in tokens {
                    if !allowed_tokens.contains(name) {
                        found.schema(
                            format!("{place}.tokens"),
                            "should only set tokens listed in allowedTokens",
                        );
                    }
                    if !is_safe_css_token_value(value) {
                        found.schema(format!("{place}.tokens"), "contains an unsafe CSS value");
                    }
                }
            }
            Contribution::Slot {
                slot,
                mode,
                object_types,
                qualifiers,
                handler,
                view,
                ..
            } => {
                if *mode != slot.mode() {
                    found.schema(format!("{place}.mode"), "should be the mode the slot fixes");
                }
                if handler.is_some() == view.is_some() {
                    found.schema(&place, "should have exactly one of handler or view");
                }
                if slot.takes_object_types() == object_types.is_empty() {
                    found.schema(
                        format!("{place}.objectTypes"),
                        "is required for an object slot and absent for the others",
                    );
                }
                unique(found, &format!("{place}.objectTypes"), object_types.iter());
                if !slot.takes_qualifiers() && !qualifiers.is_empty() {
                    found.schema(
                        format!("{place}.qualifiers"),
                        "is allowed only for chat-code-block, document-preview, tool-result-view, message-directive, pending-interaction and provider-icon",
                    );
                }
                unique(found, &format!("{place}.qualifiers"), qualifiers.iter());
            }
            Contribution::ContentTransform { ops, .. } => {
                if ops.is_empty() || ops.len() > MAX_TRANSFORM_OPS {
                    found.schema(
                        format!("{place}.ops"),
                        format!("should have 1 to {MAX_TRANSFORM_OPS} entries"),
                    );
                }
            }
            Contribution::AgentSkill {
                name,
                description,
                markdown,
                when,
                ..
            } => {
                bounded(
                    found,
                    &format!("{place}.name"),
                    name,
                    MAX_AGENT_SKILL_NAME_BYTES,
                );
                bounded(
                    found,
                    &format!("{place}.description"),
                    description,
                    MAX_AGENT_SKILL_DESCRIPTION_BYTES,
                );
                bounded(
                    found,
                    &format!("{place}.markdown"),
                    markdown,
                    MAX_AGENT_SKILL_BYTES,
                );
                check_when(found, &place, when);
            }
            Contribution::AgentInstructions { text, when, .. } => {
                bounded(
                    found,
                    &format!("{place}.text"),
                    text,
                    MAX_AGENT_INSTRUCTIONS_BYTES,
                );
                check_when(found, &place, when);
            }
            Contribution::McpServer {
                url,
                connection,
                when,
                ..
            } => {
                if !is_https_url(url) {
                    found.schema(format!("{place}.url"), "should be an https address");
                }
                if !manifest
                    .remote_mcp
                    .iter()
                    .any(|entry| entry.connection == *connection)
                {
                    found.schema(
                        format!("{place}.connection"),
                        "should name a remoteMcp entry of this package",
                    );
                }
                check_when(found, &place, when);
            }
            Contribution::DocumentProvider {
                formats,
                capabilities,
                agent_tools,
                ..
            } => {
                if formats.is_empty() {
                    found.schema(format!("{place}.formats"), "should have at least 1 entry");
                }
                unique(
                    found,
                    &format!("{place}.formats"),
                    formats.iter().map(|format| &format.file_type),
                );
                for (format_index, format) in formats.iter().enumerate() {
                    if format.version == 0 {
                        found.schema(
                            format!("{place}.formats[{format_index}].version"),
                            "should be 1 or more",
                        );
                    }
                }
                unique(found, &format!("{place}.capabilities"), capabilities.iter());
                if !capabilities.iter().any(|capability| {
                    matches!(
                        capability,
                        DocumentCapability::Preview | DocumentCapability::Edit
                    )
                }) {
                    found.schema(
                        format!("{place}.capabilities"),
                        "should include preview or edit",
                    );
                }
                if capabilities.contains(&DocumentCapability::AgentTools) == agent_tools.is_empty()
                {
                    found.schema(
                        format!("{place}.agentTools"),
                        "should list agent tools exactly when capabilities include agentTools",
                    );
                }
                unique(found, &format!("{place}.agentTools"), agent_tools.iter());
            }
            Contribution::SidebarGroup { .. }
            | Contribution::ComposerSource { .. }
            | Contribution::Command { .. }
            | Contribution::SettingsPage { .. }
            | Contribution::ExecutorAdapter { .. }
            | Contribution::Theme { .. } => {}
        }
    }
    let requires_feature = |feature: &str| {
        manifest
            .compatibility
            .requires
            .iter()
            .any(|required| required.as_str() == feature)
    };
    let provides_documents = manifest
        .contributions
        .iter()
        .any(|contribution| matches!(contribution, Contribution::DocumentProvider { .. }));
    if provides_documents && !requires_feature(DOCUMENT_PROVIDER_FEATURE) {
        found.schema(
            "compatibility.requires",
            "should include documentProvider: a contribution is a documentProvider",
        );
    }
    let creates_documents = manifest.contributions.iter().any(|contribution| {
        matches!(
            contribution,
            Contribution::DocumentProvider { capabilities, .. }
                if capabilities.contains(&DocumentCapability::Create)
        )
    });
    if creates_documents && !requires_feature(DOCUMENT_CREATE_FEATURE) {
        found.schema(
            "compatibility.requires",
            "should include documentCreate: a documentProvider declares create",
        );
    }
    let runs_web_tasks = manifest.contributions.iter().any(|contribution| {
        matches!(contribution, Contribution::BackgroundTask { .. })
            && contribution.runs_on() == RunsOn::Web
    });
    if runs_web_tasks && !requires_feature(TASK_RUNS_FEATURE) {
        found.schema(
            "compatibility.requires",
            "should include taskRuns: a backgroundTask runs on the web",
        );
    }
    if always_listed > MAX_ALWAYS_LISTED {
        found.schema(
            "contributions",
            format!("should set alwaysListed on at most {MAX_ALWAYS_LISTED} tools"),
        );
    }
}

/// A non-empty text of at most `max` bytes.
fn bounded(found: &mut Found, place: &str, text: &str, max: usize) {
    if text.trim().is_empty() || text.len() > max {
        found.schema(place, format!("should be 1 to {max} bytes"));
    }
}

fn check_when(found: &mut Found, place: &str, when: &AgentWhen) {
    if when
        .projects
        .iter()
        .any(|project| project.trim().is_empty())
    {
        found.schema(
            format!("{place}.when.projects"),
            "should not hold an empty id",
        );
    }
    unique(
        found,
        &format!("{place}.when.projects"),
        when.projects.iter(),
    );
    unique(
        found,
        &format!("{place}.when.providers"),
        when.providers.iter(),
    );
}

/// An absolute `https` address with a host and no user part.
fn is_https_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty()
        && !authority.contains('@')
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn check_permissions(found: &mut Found, manifest: &ExtensionManifest) {
    unique(
        found,
        "permissions",
        manifest
            .permissions
            .iter()
            .map(|permission| &permission.capability),
    );
    for (index, permission) in manifest.permissions.iter().enumerate() {
        let place = format!("permissions[{index}].scope");
        let capability = permission.capability;
        match &permission.scope {
            Some(scope) if !capability.scope_forms().contains(&scope.form()) => {
                found.schema(place, "is not a scope form this capability takes");
            }
            Some(ScopeBound::Hosts { patterns, .. }) if patterns.is_empty() => {
                found.schema(place, "should list at least 1 host");
            }
            Some(ScopeBound::Entities { object_types }) if object_types.is_empty() => {
                found.schema(place, "should list at least 1 object type");
            }
            None if capability == Capability::NetworkConnect => {
                found.schema(place, "is required for network.connect and lists the hosts");
            }
            None if capability == Capability::SecretsUse => {
                found.schema(place, "is required for secrets.use and lists allowedHosts");
            }
            _ => {}
        }
    }
}

fn check_remote_mcp(found: &mut Found, manifest: &ExtensionManifest) {
    unique(
        found,
        "remoteMcp",
        manifest.remote_mcp.iter().map(|entry| &entry.connection),
    );
    for (index, entry) in manifest.remote_mcp.iter().enumerate() {
        let place = format!("remoteMcp[{index}]");
        if entry.read_tools.len() > 64 {
            found.schema(
                format!("{place}.readTools"),
                "should have at most 64 entries",
            );
        }
        if entry.write_tools.len() > 64 {
            found.schema(
                format!("{place}.writeTools"),
                "should have at most 64 entries",
            );
        }
        unique(
            found,
            &format!("{place}.readTools"),
            entry.read_tools.iter(),
        );
        unique(
            found,
            &format!("{place}.writeTools"),
            entry.write_tools.iter(),
        );
        let read_set: BTreeSet<_> = entry.read_tools.iter().collect();
        if entry.write_tools.iter().any(|t| read_set.contains(t)) {
            found.schema(
                format!("{place}.writeTools"),
                "should be disjoint from readTools",
            );
        }
    }
}

/// Safe CSS custom-property value check: forbids `url(...)`, `expression(...)`,
/// `@import`, `javascript:`, braces, semicolons, control characters, and values > 128 chars.
pub(crate) fn is_safe_css_token_value(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return false;
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, ';' | '{' | '}' | '<' | '>' | '\\'))
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !lower.contains("url(")
        && !lower.contains("expression(")
        && !lower.contains("@import")
        && !lower.contains("javascript:")
}

fn check_settings(found: &mut Found, manifest: &ExtensionManifest) {
    let has_settings_page = manifest
        .contributions
        .iter()
        .any(|contribution| matches!(contribution, Contribution::SettingsPage { .. }));
    for (index, setting) in manifest.settings.iter().enumerate() {
        let place = format!("settings[{index}]");
        match setting {
            Setting::String {
                max_length,
                default,
                ..
            } => {
                if !(1..=host_limits::STRING_SETTING_LENGTH).contains(max_length) {
                    found.schema(format!("{place}.maxLength"), "should be 1 to 2000");
                }
                if default.chars().count() > *max_length as usize {
                    found.schema(
                        format!("{place}.default"),
                        "should be at most maxLength characters",
                    );
                }
            }
            Setting::Number {
                min, max, default, ..
            } => {
                if !default.is_finite()
                    || min.is_some_and(|min| *default < min)
                    || max.is_some_and(|max| *default > max)
                {
                    found.schema(
                        format!("{place}.default"),
                        "should be a finite number between min and max",
                    );
                }
                if let (Some(min), Some(max)) = (min, max)
                    && min > max
                {
                    found.schema(format!("{place}.min"), "should not be above max");
                }
            }
            Setting::Enum {
                options, default, ..
            } => {
                if options.len() < 2 {
                    found.schema(format!("{place}.options"), "should have at least 2 entries");
                }
                unique(
                    found,
                    &format!("{place}.options"),
                    options.iter().map(|option| &option.value),
                );
                if !options.iter().any(|option| &option.value == default) {
                    found.schema(
                        format!("{place}.default"),
                        "should be one of the option values",
                    );
                }
            }
            Setting::Json { .. } if !has_settings_page => {
                found.schema(&place, "of type json needs a settingsPage contribution");
            }
            Setting::Boolean { .. } | Setting::Json { .. } => {}
        }
    }
}

fn check_limits(found: &mut Found, limits: Option<&Limits>) {
    let Some(limits) = limits else { return };
    at_most(
        found,
        "limits.callsPerMinute",
        limits.calls_per_minute,
        host_limits::CALLS_PER_MINUTE,
    );
    at_most(
        found,
        "limits.storageBytes",
        limits.storage_bytes,
        host_limits::STORAGE_BYTES,
    );
    at_most(
        found,
        "limits.eventHandlerTimeoutMs",
        limits.event_handler_timeout_ms,
        host_limits::EVENT_HANDLER_TIMEOUT_MS,
    );
    at_most(
        found,
        "limits.backgroundTaskTimeoutMs",
        limits.background_task_timeout_ms,
        host_limits::BACKGROUND_TASK_TIMEOUT_MS,
    );
    at_most(
        found,
        "limits.modelCallsPerRun",
        limits.model_calls_per_run,
        host_limits::MODEL_CALLS_PER_RUN,
    );
    at_most(
        found,
        "limits.modelResponseBytes",
        limits.model_response_bytes,
        host_limits::MODEL_RESPONSE_BYTES,
    );
}

fn at_most(found: &mut Found, place: &str, value: Option<u32>, host_default: u32) {
    if let Some(value) = value
        && (value == 0 || value > host_default)
    {
        found.schema(
            place,
            format!("should be 1 to the host default {host_default}"),
        );
    }
}
