//! Edges that files declare outright: specifications, manifests, migrations,
//! package dependencies and the vocabularies written as tables in code.

use std::collections::{BTreeMap, HashMap};

use super::routes::segments;
use super::rust::{Found, Memo, Place};
use super::symbols::{capability_node, effect_node, file_node, table_effect, table_node};
use super::{Context, FileNodes, Gap, GapKind, Linked, Pending, Target};
use crate::data;
use crate::extract::Language;
use crate::graph::{Confidence, Edge, EdgeKind, Node, NodeId, NodeKind, Origin};
use crate::rules::EffectKind;
use crate::snapshot::Snapshot;
use crate::sql;

const SPECIFICATIONS: &str = "packages/sdk/specs/";
const NOTIFICATION_TRAIT: &str = "Notification";
const NOTIFICATION_NAME: &str = "TYPE_NAME";
const TOPIC_CRATE_DIR: &str = "crates/platform/events/rox_event_topics/";
const CAPABILITY_SUMMARY: &str = "capability_summary";
const CAPABILITY_ENUM: &str = "Capability";
const HOST_METHOD_TABLE: &str = "DATA_CAPABILITIES";
const EXTENSION_CODE: &str = "apps/web/src/extensions/";
const EXTENSION_PACKAGES: &str = "crates/extensions/";
const PACKAGE_ID: &str = "PACKAGE_ID";

fn declared(from: NodeId, to: Target, kind: EdgeKind, line: u32) -> Pending {
    Pending {
        from,
        to,
        kind,
        confidence: Confidence::Resolved,
        origin: Origin::Declared,
        line,
    }
}

pub fn add_routes(linked: &mut Linked, context: &mut Context, snapshot: &Snapshot) {
    let specifications = snapshot
        .data
        .iter()
        .filter(|(path, _)| path.starts_with(SPECIFICATIONS));

    for (path, text) in specifications {
        for operation in data::operations(path, text).unwrap_or_default() {
            let label = format!("{} {}", operation.verb, operation.path);
            let mut node = Node::new(
                format!("route:{} {label}", operation.service),
                NodeKind::Route,
                format!("{} {label}", operation.service),
            );
            node.file = Some(path.clone());
            let node = linked.graph.node(node);

            context.routes.add(&operation, node);
            context
                .served
                .entry((operation.verb.clone(), segments(&operation.path)))
                .or_default()
                .push(node);
        }
    }
}

/// Notifications, topics, capabilities and the host's method table.
pub fn add_vocabularies(linked: &mut Linked, context: &mut Context, files: &[FileNodes]) {
    let mut notifications = Vec::new();
    let mut summaries = BTreeMap::new();

    for file in files {
        for variant in &file.facts.renamed_variants {
            if variant.owner == CAPABILITY_ENUM {
                context
                    .capabilities
                    .insert(variant.variant.clone(), variant.renamed.clone());
                linked
                    .capability_docs
                    .insert(variant.renamed.clone(), variant.doc.clone());
            }
        }

        for (symbol, node) in file.facts.symbols.iter().zip(&file.nodes) {
            if file.path.starts_with(TOPIC_CRATE_DIR) {
                context.topics.extend(symbol.entries.clone());
            }
            if symbol.name == HOST_METHOD_TABLE {
                for (method, capability) in &symbol.entries {
                    linked
                        .host_methods
                        .entry(capability.clone())
                        .or_default()
                        .insert(method.clone());
                }
            }

            if symbol.name == CAPABILITY_SUMMARY {
                summaries.extend(symbol.entries.clone());
            }

            let is_notification = symbol
                .trait_path
                .as_deref()
                .and_then(|path| path.rsplit("::").next())
                == Some(NOTIFICATION_TRAIT);
            if is_notification
                && symbol.short_name() == NOTIFICATION_NAME
                && !symbol.in_tests
                && let (Some(name), Some(owner)) = (symbol.entries.get("value"), &symbol.owner)
            {
                let place = Place {
                    file: file.path,
                    symbol,
                    memo: &Memo::default(),
                };
                let found = context.rust.path(&place, owner);
                notifications.push((name.clone(), found, *node, file.path, symbol.start));
            }
        }
    }

    for (variant, summary) in summaries {
        if let Some(name) = context.capabilities.get(&variant) {
            linked.capability_docs.insert(name.clone(), summary);
        }
    }

    for (name, found, constant, path, line) in notifications {
        let notification = linked.graph.node(Node::new(
            format!("notification:{name}"),
            NodeKind::Notification,
            name,
        ));
        linked.add(
            path,
            declared(notification, Target::Known(constant), EdgeKind::Uses, line),
        );
        if let Found::Nodes(types, _) = found {
            for node in types {
                context.notifications.insert(node, notification);
                linked.add(
                    path,
                    declared(notification, Target::Known(node), EdgeKind::Uses, line),
                );
            }
        }
    }
}

pub fn add_migrations(linked: &mut Linked, context: &Context, snapshot: &Snapshot) {
    for (path, text) in snapshot.data.iter().filter(|(p, _)| p.ends_with(".sql")) {
        let mut uses = sql::table_uses(text, 1);
        uses.retain(|used| context.tables.contains(&used.table));

        if !context.rules.is_migration(path) {
            // A query file: its tables count for the code that includes it.
            let file = linked.graph.node(file_node(path));
            for used in uses {
                let mut edge = declared(
                    file,
                    Target::New(table_node(&used.table)),
                    super::symbols::table_edge(used.action),
                    used.line,
                );
                edge.origin = Origin::Syntax;
                linked.add(path, edge);
                if let Some((kind, label)) = table_effect(used.action, &used.table) {
                    let effect = Target::New(effect_node(kind, &label));
                    linked.add(path, declared(file, effect, EdgeKind::HasEffect, used.line));
                }
            }
            continue;
        }

        let name = path.rsplit('/').next().unwrap_or(path);
        let mut node = Node::new(format!("migration:{path}"), NodeKind::Migration, name);
        node.file = Some(path.clone());
        node.start = 1;
        node.end = text.lines().count() as u32;
        let migration = linked.graph.node(node);

        for used in uses {
            let table = linked.graph.node(table_node(&used.table));
            linked.add(
                path,
                declared(
                    table,
                    Target::Known(migration),
                    EdgeKind::DefinedBy,
                    used.line,
                ),
            );
            if let Some((kind, label)) = table_effect(used.action, &used.table) {
                let effect = Target::New(effect_node(kind, &label));
                linked.add(
                    path,
                    declared(migration, effect, EdgeKind::HasEffect, used.line),
                );
            }
        }

        // Types, functions and indexes change the schema without naming a table.
        let effect = Target::New(effect_node(
            EffectKind::SchemaChange,
            &format!("migration {name}"),
        ));
        linked.add(path, declared(migration, effect, EdgeKind::HasEffect, 1));
    }
}

pub fn add_packages(linked: &mut Linked, context: &Context) {
    let crates = context.rust.crates();
    let nodes: BTreeMap<&str, NodeId> = crates
        .iter()
        .map(|c| {
            let mut node = Node::new(
                format!("package:{}", c.package),
                NodeKind::Package,
                c.package.clone(),
            );
            node.file = Some(format!("{}/Cargo.toml", c.dir));
            (c.name.as_str(), linked.graph.node(node))
        })
        .collect();

    for package in crates {
        let Some(from) = nodes.get(package.name.as_str()) else {
            continue;
        };
        let manifest = format!("{}/Cargo.toml", package.dir);
        for to in package
            .dependencies
            .iter()
            .filter_map(|d| nodes.get(d.as_str()))
        {
            linked.add(
                &manifest,
                declared(*from, Target::Known(*to), EdgeKind::DependsOn, 1),
            );
        }
    }
}

/// Code behind a handler name.
struct Handler {
    node: NodeId,
    line: u32,
    file: String,
    confidence: Confidence,
}

/// Handlers by extension and name.
type Handlers = BTreeMap<(String, String), Vec<Handler>>;

pub fn add_extensions(linked: &mut Linked, snapshot: &Snapshot, files: &[FileNodes]) {
    let handlers = handlers(linked, files);

    for (path, text) in &snapshot.data {
        let is_live = path.ends_with("/rox-extension.json")
            && path.starts_with("extensions/")
            && !path.starts_with("extensions/releases/")
            && !path.contains("/previous/")
            && !path.contains("/testdata/");
        if !is_live {
            continue;
        }
        let Some(manifest) = data::manifest(text) else {
            linked.unread_manifests.insert(path.clone());
            continue;
        };

        let line_of = |needle: &str| {
            let quoted = format!("\"{needle}\"");
            let line = text.lines().position(|line| line.contains(&quoted));
            line.map_or(1, |line| line as u32 + 1)
        };
        let mut node = Node::new(
            format!("extension:{}", manifest.id),
            NodeKind::Extension,
            manifest.id.clone(),
        );
        node.file = Some(path.clone());
        let extension = linked.graph.node(node);

        for permission in &manifest.permissions {
            let line = line_of(&permission.capability);
            let capability = Target::New(capability_node(&permission.capability));
            linked.add(
                path,
                declared(extension, capability, EdgeKind::Requires, line),
            );
            let effect = effect_node(EffectKind::PluginPermission, &permission.capability);
            linked.add(
                path,
                declared(extension, Target::New(effect), EdgeKind::HasEffect, line),
            );
        }

        for contribution in &manifest.contributions {
            let line = line_of(&contribution.id);
            let mut node = Node::new(
                format!("contribution:{}/{}", manifest.id, contribution.id),
                NodeKind::Contribution,
                format!("{} {}", contribution.kind, contribution.id),
            );
            node.file = Some(path.clone());
            node.start = line;
            let node = linked.graph.node(node);
            linked.add(
                path,
                declared(extension, Target::Known(node), EdgeKind::Contributes, line),
            );
            for capability in &contribution.requires {
                let capability = Target::New(capability_node(capability));
                linked.add(path, declared(node, capability, EdgeKind::Requires, line));
            }

            let Some(handler) = &contribution.handler else {
                continue;
            };
            let found = handlers.get(&(manifest.id.clone(), handler.clone()));
            for code in found.into_iter().flatten() {
                let mut edge = declared(
                    node,
                    Target::Known(code.node),
                    EdgeKind::HandledBy,
                    code.line,
                );
                edge.origin = Origin::Syntax;
                edge.confidence = code.confidence;
                linked.add(&code.file, edge);
            }

            // A name in a list shows where the handler lives, not what it runs.
            let runs = |code: &Handler| code.confidence == Confidence::Resolved;
            if !found.into_iter().flatten().any(runs) {
                linked.gaps.push(Gap {
                    node,
                    kind: GapKind::MissingHandler,
                    line,
                    text: handler.clone(),
                });
            }
        }

        linked.manifests.insert(manifest.id.clone(), manifest);
    }
}

/// Reads `handlers: { name: Component }` of the web packages and the
/// `"name" => call()` arms of the server ones.
fn handlers(linked: &Linked, files: &[FileNodes]) -> Handlers {
    let mut handlers = Handlers::new();
    let mut by_source: HashMap<NodeId, Vec<&Edge>> = HashMap::new();
    for edge in &linked.graph.edges {
        if matches!(edge.kind, EdgeKind::Calls | EdgeKind::Uses) {
            by_source.entry(edge.from).or_default().push(edge);
        }
    }

    for file in files {
        let extension = match file.language {
            Language::TypeScript => file
                .path
                .strip_prefix(EXTENSION_CODE)
                .and_then(|rest| rest.split('/').next())
                .map(str::to_string),
            Language::Rust if file.path.starts_with(EXTENSION_PACKAGES) => file
                .facts
                .symbols
                .iter()
                .find(|s| s.name == PACKAGE_ID)
                .and_then(|s| s.entries.get("value").cloned()),
            Language::Rust => None,
        };
        let Some(extension) = extension else {
            continue;
        };

        for (symbol, node) in file.facts.symbols.iter().zip(&file.nodes) {
            if symbol.in_tests {
                continue;
            }
            for arm in &symbol.arms {
                // The calls of an arm are among the symbol's own edges.
                let lines: Vec<u32> = arm.calls.iter().map(|c| c.line).collect();
                let mut targets: Vec<NodeId> = by_source
                    .get(node)
                    .into_iter()
                    .flatten()
                    .filter(|e| lines.contains(&e.line))
                    .map(|e| e.to)
                    .collect();
                targets.sort_unstable();
                targets.dedup();
                if targets.is_empty() {
                    targets.push(*node);
                }

                let key = (extension.clone(), arm.literal.clone());
                let found = targets.into_iter().map(|target| Handler {
                    node: target,
                    line: arm.line,
                    file: file.path.to_string(),
                    confidence: Confidence::Resolved,
                });
                handlers.entry(key).or_default().extend(found);
            }

            for name in symbol.entries.values() {
                let key = (extension.clone(), name.clone());
                handlers.entry(key).or_default().push(Handler {
                    node: *node,
                    line: symbol.start,
                    file: file.path.to_string(),
                    confidence: Confidence::Inferred,
                });
            }
        }
    }

    handlers
}
