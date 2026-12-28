//! Explains what an extension's permissions open and why it asks for them.

use std::collections::{BTreeMap, BTreeSet};

use clap::ValueEnum;
use serde::Serialize;
use strum::AsRefStr;

use crate::data::{Contribution, Manifest, Permission};
use crate::graph::{Confidence, EdgeKind, NodeId, NodeKind};
use crate::link::Linked;
use crate::snapshot::Snapshot;
use crate::walk::{self, Direction};

#[cfg(test)]
mod test;

/// Language of the author's texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum Locale {
    En,
    Ru,
}

#[derive(Debug, Serialize)]
pub struct Answer {
    pub extensions: Vec<ExtensionReport>,
    /// Manifests that do not parse: what they ask for is not known.
    pub unread: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExtensionReport {
    pub extension: String,
    pub is_new: bool,
    /// The extension is gone from the repository.
    pub is_removed: bool,
    pub added: Vec<PermissionReport>,
    pub removed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PermissionReport {
    pub capability: String,
    pub optional: bool,
    pub scope: serde_json::Value,
    /// What the platform says the capability opens.
    pub opens: Option<String>,
    /// Host calls the capability lets web code make.
    pub host_methods: BTreeSet<String>,
    /// The author's reason, as the person sees it.
    pub reason: Option<String>,
    pub used_by: Vec<Use>,
    pub warnings: Vec<String>,
}

/// A part of the extension that needs the capability.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Use {
    pub contribution: String,
    pub title: Option<String>,
    pub hint: Option<String>,
    pub code: Vec<String>,
    /// Effects the code behind it reaches.
    pub effects: Vec<String>,
}

pub struct Revision<'r> {
    pub snapshot: &'r Snapshot,
    pub linked: &'r Linked,
}

/// Extensions whose permissions differ between two revisions.
pub fn changes(base: &Linked, head: &Revision, locale: Locale) -> Vec<ExtensionReport> {
    let gone = base
        .manifests
        .iter()
        .filter(|(id, _)| !head.linked.manifests.contains_key(*id))
        .filter(|(id, _)| {
            // A manifest that broke is listed as unread; the extension stays.
            let node = base.graph.find(&format!("extension:{id}"));
            let file = node.and_then(|n| base.graph.nodes.get(n)?.file.as_ref());
            file.is_none_or(|file| !head.linked.unread_manifests.contains(file))
        })
        .map(|(id, manifest)| ExtensionReport {
            extension: id.clone(),
            is_new: false,
            is_removed: true,
            added: Vec::new(),
            removed: manifest
                .permissions
                .iter()
                .map(|p| p.capability.clone())
                .collect(),
        });

    head.linked
        .manifests
        .iter()
        .filter_map(|(id, manifest)| {
            let before = base.manifests.get(id);
            let had = |capability: &str| {
                before.is_some_and(|m| m.permissions.iter().any(|p| p.capability == capability))
            };
            // A wider scope or a dropped "optional" asks for more under the same name.
            let is_same = |permission: &Permission| {
                before.is_some_and(|m| {
                    m.permissions.iter().any(|p| {
                        p.capability == permission.capability
                            && p.scope == permission.scope
                            && p.optional == permission.optional
                    })
                })
            };

            let added: Vec<PermissionReport> = manifest
                .permissions
                .iter()
                .filter(|p| !is_same(p))
                .map(|p| {
                    let mut report = explain(head, manifest, p, locale);
                    if had(&p.capability) {
                        report.warnings.push(
                            "the extension had this capability with another scope or as optional"
                                .to_string(),
                        );
                    }
                    report
                })
                .collect();
            let removed: Vec<String> = before
                .into_iter()
                .flat_map(|m| &m.permissions)
                .filter(|old| {
                    !manifest
                        .permissions
                        .iter()
                        .any(|p| p.capability == old.capability)
                })
                .map(|p| p.capability.clone())
                .collect();

            (!added.is_empty() || !removed.is_empty()).then(|| ExtensionReport {
                extension: id.clone(),
                is_new: before.is_none(),
                is_removed: false,
                added,
                removed,
            })
        })
        .chain(gone)
        .collect()
}

/// Every permission of one extension.
pub fn all(revision: &Revision, id: &str, locale: Locale) -> Option<ExtensionReport> {
    let manifest = revision.linked.manifests.get(id)?;

    Some(ExtensionReport {
        extension: id.to_string(),
        is_new: false,
        is_removed: false,
        added: manifest
            .permissions
            .iter()
            .map(|p| explain(revision, manifest, p, locale))
            .collect(),
        removed: Vec::new(),
    })
}

fn explain(
    revision: &Revision,
    manifest: &Manifest,
    permission: &Permission,
    locale: Locale,
) -> PermissionReport {
    let linked = revision.linked;
    let texts = texts(revision.snapshot, manifest, locale);
    let capability = &permission.capability;
    let uses: Vec<Use> = manifest
        .contributions
        .iter()
        .filter(|c| c.requires.contains(capability))
        .map(|c| usage(linked, manifest, c, &texts))
        .collect();

    let mut warnings = Vec::new();
    if uses.is_empty() {
        warnings
            .push("no part of the extension declares that it needs this capability".to_string());
    }
    if permission.reason_key.is_none() {
        warnings.push("the author gives no reason".to_string());
    }
    for used in &uses {
        let changes_data = used
            .effects
            .iter()
            .any(|e| e.starts_with("deletes") || e.starts_with("schema_change"));
        if used.hint.as_deref() == Some("readonly") && changes_data {
            warnings.push(format!(
                "{} is declared read-only but its code deletes data",
                used.contribution
            ));
        }
        if used.hint.as_deref() == Some("readonly") && !capability.ends_with(".read") {
            warnings.push(format!(
                "{} is declared read-only but needs {capability}",
                used.contribution
            ));
        }
        if used.code.is_empty() {
            warnings.push(format!("no code was found behind {}", used.contribution));
        }
    }

    let reason = permission.reason_key.as_ref().and_then(|key| {
        let text = texts.get(key).cloned();
        if text.is_none() {
            warnings.push(format!("the text {key} is missing"));
        }
        text
    });

    PermissionReport {
        capability: capability.clone(),
        optional: permission.optional,
        scope: permission.scope.clone(),
        opens: opens(linked, capability),
        host_methods: linked
            .host_methods
            .get(capability)
            .cloned()
            .unwrap_or_default(),
        reason,
        used_by: uses,
        warnings,
    }
}

fn opens(linked: &Linked, capability: &str) -> Option<String> {
    linked
        .capability_docs
        .get(capability)
        .filter(|text| !text.is_empty())
        .cloned()
}

fn texts(snapshot: &Snapshot, manifest: &Manifest, locale: Locale) -> BTreeMap<String, String> {
    // `extAgentCalendar` is kept in `ext-agent-calendar.json`.
    let mut name = String::new();
    for c in manifest.locales.namespace.chars() {
        if c.is_ascii_uppercase() {
            name.push('-');
        }
        name.push(c.to_ascii_lowercase());
    }
    let path = format!("extensions/locales/{}/{name}.json", locale.as_ref());

    snapshot
        .data
        .get(&path)
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

fn usage(
    linked: &Linked,
    manifest: &Manifest,
    contribution: &Contribution,
    texts: &BTreeMap<String, String>,
) -> Use {
    let graph = &linked.graph;
    let node = graph.find(&format!("contribution:{}/{}", manifest.id, contribution.id));
    let handlers: Vec<NodeId> = node
        .into_iter()
        .flat_map(|node| graph.outgoing(node))
        .filter(|e| e.kind == EdgeKind::HandledBy)
        .map(|e| e.to)
        .collect();
    let code = node
        .into_iter()
        .flat_map(|node| graph.outgoing(node))
        .filter(|e| e.kind == EdgeKind::HandledBy)
        .filter_map(|e| {
            let target = graph.nodes.get(e.to)?;
            let note = if e.confidence == Confidence::Resolved {
                ""
            } else {
                " (only listed there)"
            };
            Some(format!("{} at {}{note}", target.id, target.place()))
        })
        .collect();

    let reached = walk::reach(graph, handlers, Direction::Dependencies, |edge| {
        walk::is_code(edge) && edge.confidence < Confidence::Ambiguous
    });
    let effects = reached
        .nodes()
        .filter_map(|(node, _)| graph.nodes.get(node))
        .filter(|n| n.kind == NodeKind::Effect)
        .map(|n| n.id.trim_start_matches("effect:").to_string())
        .collect();

    Use {
        contribution: format!("{} {}", contribution.kind, contribution.id),
        title: contribution
            .title_key
            .as_ref()
            .and_then(|key| texts.get(key).cloned())
            .or_else(|| contribution.description.clone()),
        hint: contribution.hint.clone(),
        code,
        effects,
    }
}
