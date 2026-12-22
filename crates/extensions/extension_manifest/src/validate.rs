//! Steps 2 to 7 of validation. Install, enable and update run [`validate`],
//! which reports every failed check, each with one code. Every function here
//! is pure: the caller supplies the host facts, the module handler names, the
//! message names and the manifests of the profile.

use crate::capability::{Capability, CapabilityStatus};
use crate::contribution::{Contribution, PanelPlacement, RunsOn, model_tool_name};
use crate::decode::decode_manifest;
use crate::ids::PackageId;
use crate::manifest::{ExtensionManifest, Platform};
use crate::problem::{Problem, ProblemCode};
use crate::version::{HOST_FEATURES, MANIFEST_FORMAT, RoxVersion, SemVer, SemVerRange};
use std::collections::{BTreeMap, BTreeSet};

/// Most extension rail panels the enabled packages of one profile hold. The
/// web host lays them out in a zone of its own, ordered by package id.
pub const RAIL_PANEL_LIMIT: usize = 4;

/// The icon names a `panel` or `objectAction` may use. The web build maps
/// each to an icon (`apps/web/scripts/generate-extension-entries.ts`, which
/// checks it knows exactly these names).
// icon-names:start
pub const ICON_NAMES: &[&str] = &[
    "activity",
    "archive",
    "arrow-right-left",
    "bookmark",
    "brain",
    "bug",
    "calendar",
    "check",
    "check-square",
    "code",
    "coins",
    "columns-2",
    "eye",
    "eye-off",
    "file-code",
    "file-text",
    "flask-conical",
    "folder",
    "folder-tree",
    "gauge",
    "git-branch",
    "git-diff",
    "git-fork",
    "git-merge",
    "git-pull-request",
    "globe",
    "hand",
    "kanban",
    "languages",
    "layers",
    "link",
    "list-tree",
    "message-square",
    "mic",
    "monitor",
    "package-search",
    "palette",
    "pin",
    "plug",
    "repeat",
    "rotate-ccw",
    "search",
    "server",
    "shield-check",
    "shield-off",
    "sparkles",
    "table",
    "terminal",
    "upload",
    "user-plus",
    "users",
    "video",
    "volume-2",
];
// icon-names:end

/// What the running build is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFacts {
    pub rox: RoxVersion,
    pub api: HostApi,
    pub platform: Platform,
}

/// The extension API a build offers, apart from its Rox version: the SDK it
/// implements and the host features it provides. The manifest format it reads
/// is [`MANIFEST_FORMAT`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostApi {
    pub sdk: SemVer,
    pub features: BTreeSet<String>,
}

impl HostApi {
    /// This build: [`crate::SDK_VERSION`] and [`HOST_FEATURES`].
    pub fn current() -> Self {
        Self {
            sdk: SemVer::sdk(),
            features: HOST_FEATURES
                .iter()
                .map(|feature| (*feature).to_owned())
                .collect(),
        }
    }
}

/// The handler names each bundled module of the release exports. `None`
/// means the build's entry table has no row for that module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleExports {
    pub web: Option<BTreeSet<String>>,
    pub server: Option<BTreeSet<String>>,
}

/// The message names of the package namespace, per mandatory language.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocaleMessages {
    pub en: BTreeSet<String>,
    pub ru: BTreeSet<String>,
}

/// Everything one validation run reads.
#[derive(Debug, Clone, Copy)]
pub struct ValidationInput<'a> {
    pub manifest: &'a serde_json::Value,
    pub host: &'a HostFacts,
    pub exports: &'a ModuleExports,
    pub messages: &'a LocaleMessages,
    /// Manifests of the other packages of the profile. A manifest with the
    /// candidate's id (the release being replaced) is ignored.
    pub profile: &'a [ExtensionManifest],
}

/// Run steps 1 to 7 and return every problem, in validation order. A decode
/// failure stops the run: later steps need a decoded manifest.
pub fn validate(input: ValidationInput<'_>) -> Result<ExtensionManifest, Vec<Problem>> {
    let manifest = decode_manifest(input.manifest)?;
    let mut problems = Vec::new();
    problems.extend(check_host_fit(&manifest, input.host));
    problems.extend(check_entries(&manifest, input.exports));
    problems.extend(check_registrations(&manifest));
    problems.extend(check_data_and_text(&manifest, input.messages));
    problems.extend(check_capabilities(&manifest));
    problems.extend(check_set(input.profile, &manifest));
    if problems.is_empty() {
        Ok(manifest)
    } else {
        Err(problems)
    }
}

/// Step 2: [`check_api_fit`], then `rox_too_old`, `rox_too_new`,
/// `platform_unsupported`. "Too old" means the host is below `min`.
pub fn check_host_fit(manifest: &ExtensionManifest, host: &HostFacts) -> Vec<Problem> {
    let compatibility = &manifest.compatibility;
    let mut problems = check_api_fit(
        &compatibility.sdk,
        compatibility.manifest_format,
        compatibility
            .requires
            .iter()
            .map(|feature| feature.as_str()),
        &host.api,
    );
    let rox = &compatibility.rox;
    if host.rox < rox.min {
        problems.push(Problem::new(
            ProblemCode::RoxTooOld,
            "compatibility.rox.min",
            format!("needs Rox {} or later; the host is {}", rox.min, host.rox),
        ));
    } else if host.rox >= rox.below {
        problems.push(Problem::new(
            ProblemCode::RoxTooNew,
            "compatibility.rox.below",
            format!("needs Rox below {}; the host is {}", rox.below, host.rox),
        ));
    }
    if !manifest.platforms.contains(&host.platform) {
        problems.push(Problem::new(
            ProblemCode::PlatformUnsupported,
            "platforms",
            "does not list the host platform",
        ));
    }
    problems
}

/// The extension-API part of step 2, in this order: `schema_invalid` for a
/// manifest format this build does not read, `capability_unavailable` for
/// each required feature `host` lacks, then [`check_sdk_fit`]. The service
/// admits signed catalog releases with it too, so an index entry and a
/// manifest meet the same rule, and an unknown feature name refuses the
/// release instead of passing unnoticed.
pub fn check_api_fit<S: AsRef<str>>(
    sdk: &SemVerRange,
    manifest_format: Option<u32>,
    requires: impl IntoIterator<Item = S>,
    host: &HostApi,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    problems.extend(check_manifest_format(manifest_format));
    for (index, feature) in requires.into_iter().enumerate() {
        if !host.features.contains(feature.as_ref()) {
            problems.push(Problem::new(
                ProblemCode::CapabilityUnavailable,
                format!("compatibility.requires[{index}]"),
                "needs a host feature this host does not provide",
            ));
        }
    }
    problems.extend(check_sdk_fit(sdk, &host.sdk));
    problems
}

/// `schema_invalid` unless `format`, absent meaning 1, is one this build
/// reads: 1 to [`MANIFEST_FORMAT`].
pub fn check_manifest_format(format: Option<u32>) -> Option<Problem> {
    let format = format.unwrap_or(1);
    (!(1..=MANIFEST_FORMAT).contains(&format)).then(|| {
        Problem::new(
            ProblemCode::SchemaInvalid,
            "compatibility.manifestFormat",
            format!(
                "should be a manifest format from 1 to {MANIFEST_FORMAT}, the ones this host reads"
            ),
        )
    })
}

/// The SDK part of step 2: `sdk_too_old` when `host` is below `range.min`,
/// `sdk_too_new` when it is at or above `range.below`. The service admits
/// catalog releases with it, because the server knows its SDK but serves
/// clients of every platform.
pub fn check_sdk_fit(range: &SemVerRange, host: &SemVer) -> Option<Problem> {
    if host < &range.min {
        Some(Problem::new(
            ProblemCode::SdkTooOld,
            "compatibility.sdk.min",
            format!("needs SDK {} or later; the host has {host}", range.min),
        ))
    } else if host >= &range.below {
        Some(Problem::new(
            ProblemCode::SdkTooNew,
            "compatibility.sdk.below",
            format!("needs an SDK below {}; the host has {host}", range.below),
        ))
    } else {
        None
    }
}

/// Step 3: `entry_missing` when a module with handlers has no entry row,
/// `handler_missing` when a declared handler is not exported.
pub fn check_entries(manifest: &ExtensionManifest, exports: &ModuleExports) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut server_names = manifest.handlers_on(RunsOn::Server);
    server_names.extend(manifest.handlers_on(RunsOn::Executor));
    let sides = [
        (
            "web",
            manifest.handlers_on(RunsOn::Web),
            exports.web.as_ref(),
        ),
        ("server", server_names, exports.server.as_ref()),
    ];
    for (side, names, exported) in sides {
        if names.is_empty() {
            continue;
        }
        let Some(exported) = exported else {
            problems.push(Problem::new(
                ProblemCode::EntryMissing,
                "execution",
                format!("the build has no {side} entry for this release"),
            ));
            continue;
        };
        for name in names {
            if !exported.contains(name.as_str()) {
                problems.push(Problem::new(
                    ProblemCode::HandlerMissing,
                    format!("handlers.{name}"),
                    format!("is not exported by the {side} module"),
                ));
            }
        }
    }
    problems
}

/// True when `name` is an allowlisted `--rox-*` CSS custom property for a `theme` contribution.
pub fn is_valid_theme_token_name(name: &str) -> bool {
    let Some(suffix) = name.strip_prefix("--rox-") else {
        return false;
    };
    (1..=64).contains(&suffix.len())
        && suffix
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Step 4: `registration_duplicate_id`, `registration_unknown_part`,
/// `chat_card_unknown_tool`, and `schema_invalid` for an icon outside
/// [`ICON_NAMES`], invalid `contentTransform` fields, invalid `theme` tokens,
/// or a document provider naming no agent tool of the package.
pub fn check_registrations(manifest: &ExtensionManifest) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if !seen.insert(contribution.id()) {
            problems.push(Problem::new(
                ProblemCode::RegistrationDuplicateId,
                format!("contributions[{index}].id"),
                format!("repeats the id {}", contribution.id()),
            ));
        }
    }
    let mut parts = BTreeSet::new();
    for (index, part) in manifest.parts.iter().enumerate() {
        if !parts.insert(&part.id) {
            problems.push(Problem::new(
                ProblemCode::RegistrationDuplicateId,
                format!("parts[{index}].id"),
                format!("repeats the part {}", part.id),
            ));
        }
    }
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if let Some(part) = contribution.part()
            && !parts.contains(part)
        {
            problems.push(Problem::new(
                ProblemCode::RegistrationUnknownPart,
                format!("contributions[{index}].part"),
                format!("names no part of this package: {part}"),
            ));
        }
    }
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if let Contribution::Panel {
            icon: Some(icon), ..
        }
        | Contribution::ObjectAction {
            icon: Some(icon), ..
        } = contribution
            && !ICON_NAMES.contains(&icon.as_str())
        {
            problems.push(Problem::new(
                ProblemCode::SchemaInvalid,
                format!("contributions[{index}].icon"),
                format!("{icon} is not an icon of the shared Rox icon set"),
            ));
        }
    }
    let tools: BTreeSet<_> = manifest.agent_tools().map(|tool| tool.id).collect();
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if let Contribution::ChatCard { tool, .. } = contribution
            && !tools.contains(tool)
        {
            problems.push(Problem::new(
                ProblemCode::ChatCardUnknownTool,
                format!("contributions[{index}].tool"),
                format!("names no agentTool of this package: {tool}"),
            ));
        }
        if let Contribution::DocumentProvider { agent_tools, .. } = contribution {
            for (tool_index, tool) in agent_tools.iter().enumerate() {
                if !tools.contains(tool) {
                    problems.push(Problem::new(
                        ProblemCode::SchemaInvalid,
                        format!("contributions[{index}].agentTools[{tool_index}]"),
                        format!("names no agentTool of this package: {tool}"),
                    ));
                }
            }
        }
    }
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if let Contribution::ContentTransform { target, ops, .. } = contribution {
            for (op_index, op) in ops.iter().enumerate() {
                for field in op.fields() {
                    if !target.fields().contains(&field) {
                        problems.push(Problem::new(
                            ProblemCode::SchemaInvalid,
                            format!("contributions[{index}].ops[{op_index}]"),
                            format!("names a field {} items do not have", target.as_str()),
                        ));
                    }
                }
            }
        }
    }
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        if let Contribution::Theme { tokens, .. } = contribution {
            if tokens.is_empty() {
                problems.push(Problem::new(
                    ProblemCode::SchemaInvalid,
                    format!("contributions[{index}].tokens"),
                    "should declare at least 1 --rox-* CSS custom property",
                ));
            }
            for (name, value) in tokens {
                if !is_valid_theme_token_name(name) {
                    problems.push(Problem::new(
                        ProblemCode::SchemaInvalid,
                        format!("contributions[{index}].tokens"),
                        "should only use --rox-* CSS custom property names",
                    ));
                }
                if !crate::decode::is_safe_css_token_value(value) {
                    problems.push(Problem::new(
                        ProblemCode::SchemaInvalid,
                        format!("contributions[{index}].tokens"),
                        "contains an unsafe CSS value",
                    ));
                }
            }
        }
    }
    problems
}

/// Step 5:`settings_duplicate_key`, `migrations_not_contiguous`,
/// `locale_missing_message`.
pub fn check_data_and_text(
    manifest: &ExtensionManifest,
    messages: &LocaleMessages,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut keys = BTreeSet::new();
    for (index, setting) in manifest.settings.iter().enumerate() {
        if !keys.insert(setting.key()) {
            problems.push(Problem::new(
                ProblemCode::SettingsDuplicateKey,
                format!("settings[{index}].key"),
                format!("repeats the key {}", setting.key()),
            ));
        }
    }
    let contiguous = manifest
        .migrations
        .iter()
        .enumerate()
        .all(|(index, migration)| migration.to_data_version as usize == index + 1);
    if !contiguous || manifest.data_version as usize != manifest.migrations.len() {
        problems.push(Problem::new(
            ProblemCode::MigrationsNotContiguous,
            "migrations",
            "should step toDataVersion 1, 2, ... up to dataVersion",
        ));
    }
    for key in manifest.message_keys() {
        for (language, names) in [("en", &messages.en), ("ru", &messages.ru)] {
            if !names.contains(key.as_str()) {
                problems.push(Problem::new(
                    ProblemCode::LocaleMissingMessage,
                    format!("{}.{key}", manifest.locales.namespace),
                    format!("is missing in {language}"),
                ));
            }
        }
    }
    if messages.en != messages.ru {
        problems.push(Problem::new(
            ProblemCode::LocaleMissingMessage,
            manifest.locales.namespace.as_str(),
            "en and ru should hold the same message names",
        ));
    }
    problems
}

/// Step 6: `capability_unavailable` for a required reserved capability,
/// `tool_requires_undeclared` for a run requirement the permissions do not
/// declare or declare as optional, or for a document provider that writes
/// documents without declaring `documents.write` (optional is enough: a
/// person who leaves it off gets a provider that only shows documents).
/// `capability_unknown` comes from decoding.
pub fn check_capabilities(manifest: &ExtensionManifest) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, permission) in manifest.permissions.iter().enumerate() {
        if !permission.optional && permission.capability.status() == CapabilityStatus::Reserved {
            problems.push(Problem::new(
                ProblemCode::CapabilityUnavailable,
                format!("permissions[{index}].capability"),
                format!(
                    "{} is reserved in v0.2 and may only be optional",
                    permission.capability.as_str()
                ),
            ));
        }
    }
    let required: BTreeSet<_> = manifest.required_capabilities().collect();
    for (index, contribution) in manifest.contributions.iter().enumerate() {
        for capability in contribution.requires() {
            if !required.contains(capability) {
                problems.push(Problem::new(
                    ProblemCode::ToolRequiresUndeclared,
                    format!("contributions[{index}].requires"),
                    format!(
                        "{} is not a required permission of the package",
                        capability.as_str()
                    ),
                ));
            }
        }
        // A place or list reads host data: its capabilities are required
        // permissions, so the consent digest names them. A reserved one can
        // only be optional and counts once declared.
        for capability in contribution.surface_requirements() {
            let declared = manifest.permissions.iter().any(|permission| {
                permission.capability == capability
                    && (!permission.optional || capability.status() == CapabilityStatus::Reserved)
            });
            if !declared {
                problems.push(Problem::new(
                    ProblemCode::ToolRequiresUndeclared,
                    format!("contributions[{index}]"),
                    format!(
                        "reads data that needs the permission {}",
                        capability.as_str()
                    ),
                ));
            }
        }
        if let Contribution::DocumentProvider { capabilities, .. } = contribution
            && capabilities.iter().any(|capability| capability.writes())
            && !manifest
                .permissions
                .iter()
                .any(|permission| permission.capability == Capability::DocumentsWrite)
        {
            problems.push(Problem::new(
                ProblemCode::ToolRequiresUndeclared,
                format!("contributions[{index}].capabilities"),
                "writes documents, which needs the permission documents.write",
            ));
        }
    }
    problems
}

/// Step 7, over the profile plus the candidate: `dependency_missing`,
/// `dependency_version_out_of_range`, `dependency_cycle`, `conflict_declared`,
/// `registration_slot_taken` (an executor scheme, a document file type, or a
/// rail panel past [`RAIL_PANEL_LIMIT`]), `tool_name_collision`.
pub fn check_set(profile: &[ExtensionManifest], candidate: &ExtensionManifest) -> Vec<Problem> {
    let others: Vec<&ExtensionManifest> = profile
        .iter()
        .filter(|other| other.id != candidate.id)
        .collect();
    let by_id: BTreeMap<&PackageId, &ExtensionManifest> = others
        .iter()
        .map(|other| (&other.id, *other))
        .chain(std::iter::once((&candidate.id, candidate)))
        .collect();
    let mut problems = Vec::new();

    for (index, dependency) in candidate.dependencies.iter().enumerate() {
        let place = format!("dependencies[{index}]");
        match by_id.get(&dependency.id) {
            None if !dependency.optional => problems.push(Problem::new(
                ProblemCode::DependencyMissing,
                place,
                format!("{} is not in the profile", dependency.id),
            )),
            Some(found) if !dependency.version.contains(&found.version) => {
                problems.push(Problem::new(
                    ProblemCode::DependencyVersionOutOfRange,
                    place,
                    format!(
                        "{} {} is outside {} to below {}",
                        dependency.id,
                        found.version,
                        dependency.version.min,
                        dependency.version.below
                    ),
                ))
            }
            _ => {}
        }
    }

    if let Some(cycle) = cycle_through(&by_id, &candidate.id) {
        problems.push(Problem::new(
            ProblemCode::DependencyCycle,
            "dependencies",
            format!("forms the cycle {}", cycle.join(" -> ")),
        ));
    }

    for other in &others {
        let declared_here = candidate
            .conflicts
            .iter()
            .any(|conflict| conflict.id == other.id);
        let declared_there = other
            .conflicts
            .iter()
            .any(|conflict| conflict.id == candidate.id);
        if declared_here || declared_there {
            problems.push(Problem::new(
                ProblemCode::ConflictDeclared,
                "conflicts",
                format!("{} and {} declare a conflict", candidate.id, other.id),
            ));
        }
    }

    let held: BTreeMap<&str, &PackageId> = others
        .iter()
        .flat_map(|other| schemes(other).map(move |scheme| (scheme, &other.id)))
        .collect();
    for (index, contribution) in candidate.contributions.iter().enumerate() {
        if let Contribution::ExecutorAdapter { scheme, .. } = contribution
            && let Some(holder) = held.get(scheme.as_str())
        {
            problems.push(Problem::new(
                ProblemCode::RegistrationSlotTaken,
                format!("contributions[{index}].scheme"),
                format!("the slot {scheme} is held by {holder}"),
            ));
        }
    }

    // One provider opens each file type, so a document never has two editors.
    let provided: BTreeMap<&str, &PackageId> = others
        .iter()
        .flat_map(|other| file_types(other).map(move |file_type| (file_type, &other.id)))
        .collect();
    // The candidate's own providers count too: two of them may not share a type.
    let mut own: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, contribution) in candidate.contributions.iter().enumerate() {
        if let Contribution::DocumentProvider { formats, .. } = contribution {
            for (format_index, format) in formats.iter().enumerate() {
                let file_type = format.file_type.as_str();
                let at = format!("contributions[{index}].formats[{format_index}].fileType");
                if let Some(holder) = provided.get(file_type) {
                    problems.push(Problem::new(
                        ProblemCode::RegistrationSlotTaken,
                        at,
                        format!("{file_type} documents are opened by {holder}"),
                    ));
                } else if let Some(first) = own.get(file_type).filter(|first| **first != index) {
                    problems.push(Problem::new(
                        ProblemCode::RegistrationSlotTaken,
                        at,
                        format!("{file_type} documents are opened by contributions[{first}]"),
                    ));
                } else {
                    own.insert(file_type, index);
                }
            }
        }
    }

    // A candidate already in the profile keeps its rail place (update,
    // rollback); only new rail panels count against the limit.
    let adding = rail_panels(candidate);
    let replaces = profile.iter().any(|other| other.id == candidate.id);
    let held: usize = others.iter().map(|other| rail_panels(other)).sum();
    if adding > 0 && !replaces && held + adding > RAIL_PANEL_LIMIT {
        problems.push(Problem::new(
            ProblemCode::RegistrationSlotTaken,
            "contributions",
            format!(
                "the rail holds at most {RAIL_PANEL_LIMIT} extension panels and {held} are taken"
            ),
        ));
    }

    let mut names: BTreeMap<String, &PackageId> = BTreeMap::new();
    for other in &others {
        for tool in other.agent_tools() {
            names.insert(model_tool_name(&other.id, tool.id), &other.id);
        }
    }
    for (index, contribution) in candidate.contributions.iter().enumerate() {
        if let Contribution::AgentTool { id, .. } = contribution {
            let name = model_tool_name(&candidate.id, id);
            if let Some(holder) = names.insert(name.clone(), &candidate.id) {
                problems.push(Problem::new(
                    ProblemCode::ToolNameCollision,
                    format!("contributions[{index}].id"),
                    format!("{name} is also a tool of {holder}"),
                ));
            }
        }
    }
    problems
}

/// How many `panel` contributions with `placement: rail` a manifest declares.
pub fn rail_panels(manifest: &ExtensionManifest) -> usize {
    manifest
        .contributions
        .iter()
        .filter(|contribution| {
            matches!(
                contribution,
                Contribution::Panel {
                    placement: PanelPlacement::Rail,
                    ..
                }
            )
        })
        .count()
}

fn schemes(manifest: &ExtensionManifest) -> impl Iterator<Item = &str> {
    manifest
        .contributions
        .iter()
        .filter_map(|contribution| match contribution {
            Contribution::ExecutorAdapter { scheme, .. } => Some(scheme.as_str()),
            _ => None,
        })
}

fn file_types(manifest: &ExtensionManifest) -> impl Iterator<Item = &str> {
    manifest
        .contributions
        .iter()
        .flat_map(|contribution| match contribution {
            Contribution::DocumentProvider { formats, .. } => formats.as_slice(),
            _ => &[],
        })
        .map(|format| format.file_type.as_str())
}

/// A dependency path from `start` back to itself, if one exists. Optional
/// dependencies count: enabling them would close the cycle.
fn cycle_through(
    by_id: &BTreeMap<&PackageId, &ExtensionManifest>,
    start: &PackageId,
) -> Option<Vec<String>> {
    fn walk<'a>(
        by_id: &BTreeMap<&'a PackageId, &'a ExtensionManifest>,
        start: &PackageId,
        at: &'a PackageId,
        path: &mut Vec<&'a PackageId>,
        visited: &mut BTreeSet<&'a PackageId>,
    ) -> bool {
        let Some(&manifest) = by_id.get(at) else {
            return false;
        };
        for dependency in &manifest.dependencies {
            if &dependency.id == start {
                return true;
            }
            if visited.insert(&dependency.id) {
                path.push(&dependency.id);
                if walk(by_id, start, &dependency.id, path, visited) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let (&start_key, _) = by_id.get_key_value(start)?;
    let mut path = vec![start_key];
    let mut visited = BTreeSet::from([start_key]);
    walk(by_id, start, start_key, &mut path, &mut visited).then(|| {
        path.iter()
            .map(|id| id.to_string())
            .chain(std::iter::once(start.to_string()))
            .collect()
    })
}
