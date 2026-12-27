//! Agent context of a release: the `agentSkill`, `agentInstructions` and `mcpServer` contributions of its
//! manifest, and what the enabled installs of one profile give the agent. Everything here is static text and
//! addresses a person read before consent; no package code runs.

use extension_manifest::{
    AgentWhen, Contribution, ExtensionManifest, MAX_PROFILE_INSTRUCTIONS_BYTES,
};
use uuid::Uuid;

use crate::domain::models::{Install, PartId};
use crate::inbound::agent_tools::ports::{
    AgentScope, PackageAgentContext, PackageInstructions, PackageMcpServer, PackageSkill,
};

/// Namespace of the skill ids derived from `<package>/<contribution>`.
const SKILL_ID_NAMESPACE: Uuid = Uuid::from_u128(0x6f1c_2b0e_4a57_4d3e_9a61_52c8_1e0b_7d24);

/// One agent contribution of a release, with the part that enables it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Declared<T> {
    part: Option<String>,
    item: T,
}

/// The agent context one release declares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentContextDecl {
    skills: Vec<Declared<PackageSkill>>,
    instructions: Vec<Declared<PackageInstructions>>,
    mcp_servers: Vec<Declared<PackageMcpServer>>,
}

/// The id `ListSkills` and `ReadSkill` use for a package skill. It does not change across releases.
#[must_use]
pub fn skill_id(package_id: &str, contribution_id: &str) -> Uuid {
    Uuid::new_v5(
        &SKILL_ID_NAMESPACE,
        format!("{package_id}/{contribution_id}").as_bytes(),
    )
}

fn scope(when: &AgentWhen) -> AgentScope {
    AgentScope {
        projects: when.projects.clone(),
        providers: when
            .providers
            .iter()
            .map(|provider| provider.as_str().to_owned())
            .collect(),
    }
}

impl AgentContextDecl {
    /// The agent contributions of a decoded manifest.
    #[must_use]
    pub fn of_manifest(manifest: &ExtensionManifest) -> Self {
        let package_id = manifest.id.as_str();
        let mut decl = Self::default();
        for contribution in &manifest.contributions {
            let part = contribution.part().map(|part| part.as_str().to_owned());
            let contribution_id = contribution.id().as_str().to_owned();
            match contribution {
                Contribution::AgentSkill {
                    name,
                    description,
                    markdown,
                    when,
                    ..
                } => decl.skills.push(Declared {
                    part,
                    item: PackageSkill {
                        id: skill_id(package_id, &contribution_id),
                        package_id: package_id.to_owned(),
                        contribution_id,
                        name: name.clone(),
                        description: description.clone(),
                        markdown: markdown.clone(),
                        scope: scope(when),
                    },
                }),
                Contribution::AgentInstructions { text, when, .. } => {
                    decl.instructions.push(Declared {
                        part,
                        item: PackageInstructions {
                            package_id: package_id.to_owned(),
                            contribution_id,
                            text: text.clone(),
                            scope: scope(when),
                        },
                    });
                }
                Contribution::McpServer {
                    url,
                    connection,
                    when,
                    ..
                } => decl.mcp_servers.push(Declared {
                    part,
                    item: PackageMcpServer {
                        package_id: package_id.to_owned(),
                        contribution_id,
                        url: url.clone(),
                        connection: connection.as_str().to_owned(),
                        scope: scope(when),
                    },
                }),
                _ => {}
            }
        }
        decl
    }

    /// The agent contributions of a manifest JSON value. One that does not decode declares none.
    #[must_use]
    pub fn of_manifest_value(manifest: &serde_json::Value) -> Self {
        extension_manifest::decode_manifest(manifest)
            .map(|decoded| Self::of_manifest(&decoded))
            .unwrap_or_default()
    }
}

fn enabled_in<T: Clone>(install: &Install, declared: &[Declared<T>]) -> Vec<T> {
    declared
        .iter()
        .filter(|entry| {
            entry.part.as_deref().is_none_or(|part| {
                PartId::parse(part).is_ok_and(|part| install.part_enabled(&part))
            })
        })
        .map(|entry| entry.item.clone())
        .collect()
}

/// What the installs give the agent, each with the declaration of its pinned release. Disabled and removed
/// installs give nothing. Instructions are kept in package id order until the profile budget of
/// [`MAX_PROFILE_INSTRUCTIONS_BYTES`]; a text that does not fit is left out whole.
#[must_use]
pub fn profile_agent_context<'a>(
    installs: impl IntoIterator<Item = (&'a Install, &'a AgentContextDecl)>,
) -> PackageAgentContext {
    let mut installs: Vec<_> = installs
        .into_iter()
        .filter(|(install, _)| install.enabled && install.removed_at.is_none())
        .collect();
    installs.sort_by(|(a, _), (b, _)| a.package_id.as_str().cmp(b.package_id.as_str()));
    let mut context = PackageAgentContext::default();
    let mut budget = MAX_PROFILE_INSTRUCTIONS_BYTES;
    for (install, decl) in installs {
        context.skills.extend(enabled_in(install, &decl.skills));
        context
            .mcp_servers
            .extend(enabled_in(install, &decl.mcp_servers));
        for instructions in enabled_in(install, &decl.instructions) {
            if let Some(left) = budget.checked_sub(instructions.text.len()) {
                budget = left;
                context.instructions.push(instructions);
            } else {
                tracing::warn!(
                    package_id = %instructions.package_id,
                    "extension instructions exceed the profile budget and are left out"
                );
            }
        }
    }
    context
}
