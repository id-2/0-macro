//! Edges that start at a symbol: calls, uses, requests, tables, logs, effects.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};

use rootcause::Report;

use super::routes::{Match, segments};
use super::rust::{Found as RustFound, Memo, Place};
use super::typescript::{Found as TypeScriptFound, Module, join};
use super::{Context, FileNodes, Gap, GapKind, Linked, NameCounts, Pending, Target};
use crate::extract::Language;
use crate::facts::{Symbol, SymbolKind, TableAction};
use crate::graph::{Confidence, EdgeKind, Graph, Node, NodeId, NodeKind, Origin};
use crate::rules::EffectKind;
use crate::snapshot::in_parallel;
use crate::sql;

const TOPIC_CRATE: &str = "rox_event_topics";
const TOOL_TRAIT: &str = "AsyncTool";

/// What one file adds.
#[derive(Default)]
struct Found {
    edges: Vec<Pending>,
    /// Edges from a node that code only mentions, such as a tool or a command.
    entry_points: Vec<(Node, NodeId, EdgeKind, u32)>,
    gaps: Vec<Gap>,
    names: NameCounts,
}

pub fn add_edges(
    linked: &mut Linked,
    context: &Context,
    files: &[FileNodes],
) -> Result<(), Report> {
    let next = AtomicUsize::new(0);
    let parts = in_parallel(|| {
        let mut found = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(file) = files.get(index) else {
                break found;
            };
            found.push((index, read_file(context, file)));
        }
    })?;

    // Workers finish in any order; the graph must not depend on it.
    let mut parts: Vec<(usize, Found)> = parts.into_iter().flatten().collect();
    parts.sort_by_key(|(index, _)| *index);

    for (index, found) in parts {
        let Some(file) = files.get(index) else {
            continue;
        };
        for edge in found.edges {
            linked.add(file.path, edge);
        }
        for (from, to, kind, line) in found.entry_points {
            let from = linked.graph.node(from);
            let edge = Pending {
                from,
                to: Target::Known(to),
                kind,
                confidence: Confidence::Resolved,
                origin: Origin::Declared,
                line,
            };
            linked.add(file.path, edge);
        }
        linked.gaps.extend(found.gaps);
        let language = match file.language {
            Language::Rust => "rust",
            Language::TypeScript => "typescript",
        };
        linked.names.entry(language).or_default().add(&found.names);
    }

    Ok(())
}

fn read_file(context: &Context, file: &FileNodes) -> Found {
    let mut found = Found::default();
    let memo = Memo::default();

    for (symbol, node) in file.facts.symbols.iter().zip(&file.nodes) {
        let mut reader = Reader {
            context,
            file,
            symbol,
            node: *node,
            memo: &memo,
            found: &mut found,
        };
        match file.language {
            Language::Rust => reader.rust_names(),
            Language::TypeScript => reader.typescript_names(),
        }
        reader.requests();
        reader.tables();
        reader.effects();
        reader.logs_and_commands();
        reader.data_files();
    }
    if file.language == Language::TypeScript {
        side_effect_imports(context, file, &mut found);
    }

    found
}

struct Reader<'r> {
    context: &'r Context<'r>,
    file: &'r FileNodes<'r>,
    symbol: &'r Symbol,
    node: NodeId,
    memo: &'r Memo,
    found: &'r mut Found,
}

impl Reader<'_> {
    fn edge(&mut self, to: Target, kind: EdgeKind, confidence: Confidence, line: u32) {
        self.edge_from(Origin::Syntax, to, kind, confidence, line);
    }

    fn edge_from(
        &mut self,
        origin: Origin,
        to: Target,
        kind: EdgeKind,
        confidence: Confidence,
        line: u32,
    ) {
        self.found.edges.push(Pending {
            from: self.node,
            to,
            kind,
            confidence,
            origin,
            line,
        });
    }

    fn gap(&mut self, kind: GapKind, line: u32, text: impl Into<String>) {
        self.found.gaps.push(Gap {
            node: self.node,
            kind,
            line,
            text: text.into(),
        });
    }

    fn rust_names(&mut self) {
        let place = Place {
            file: self.file.path,
            symbol: self.symbol,
            memo: self.memo,
        };
        let names = &self.context.rust;

        for call in &self.symbol.calls {
            let found = if call.receiver.is_some() {
                names.method(&place, call)
            } else {
                names.path(&place, &call.name)
            };
            // Tokens of a macro only look like calls.
            let floor = if call.in_macro {
                Confidence::Inferred
            } else {
                Confidence::Resolved
            };
            self.rust_target(found, EdgeKind::Calls, floor, call.line, &call.name);
            self.special_rust_name(&call.name, call.line);
        }

        for used in &self.symbol.uses {
            let found = names.path(&place, &used.name);
            if used.builds
                && let RustFound::Nodes(nodes, _) = &found
            {
                self.notifies(nodes, used.line);
            }
            self.rust_target(
                found,
                EdgeKind::Uses,
                Confidence::Resolved,
                used.line,
                &used.name,
            );
            self.special_rust_name(&used.name, used.line);
        }

        let Some(owner) = &self.symbol.owner else {
            return;
        };
        if self.symbol.trait_path.as_ref() == Some(owner) {
            return;
        }
        if let RustFound::Nodes(nodes, confidence) = names.path(&place, owner) {
            for node in nodes {
                self.edge(
                    Target::Known(node),
                    EdgeKind::MemberOf,
                    confidence,
                    self.symbol.start,
                );
            }
        }
        self.implemented_trait(&place, owner);
    }

    fn rust_target(
        &mut self,
        found: RustFound,
        kind: EdgeKind,
        floor: Confidence,
        line: u32,
        name: &str,
    ) {
        match found {
            RustFound::Nodes(nodes, confidence) => {
                let confidence = confidence.max(floor);
                match confidence {
                    Confidence::Resolved => self.found.names.resolved += 1,
                    Confidence::Inferred => self.found.names.inferred += 1,
                    Confidence::Ambiguous => self.found.names.ambiguous += 1,
                }
                if kind == EdgeKind::Calls {
                    self.notifies(&nodes, line);
                }
                for node in nodes {
                    self.edge(Target::Known(node), kind, confidence, line);
                }
            }
            RustFound::External => self.found.names.external += 1,
            RustFound::Unresolved => {
                self.found.names.unresolved += 1;
                self.gap(GapKind::UnresolvedName, line, name);
            }
        }
    }

    /// Building a notification value is how a notification is sent.
    fn notifies(&mut self, built: &[NodeId], line: u32) {
        let context = self.context;
        for node in built {
            if let Some(notification) = context.notifications.get(node)
                && !self.symbol.in_tests
            {
                self.edge(
                    Target::Known(*notification),
                    EdgeKind::Notifies,
                    Confidence::Inferred,
                    line,
                );
            }
        }
    }

    /// Topics are made by a macro and capabilities are enum variants, so
    /// neither has a symbol of its own.
    fn special_rust_name(&mut self, name: &str, line: u32) {
        let context = self.context;
        let mut parts = name.rsplit("::");
        let last = parts.next().unwrap_or(name);

        let topic = name
            .split("::")
            .find_map(|part| Some((part, context.topics.get(part)?)));
        if let Some((part, topic)) = topic {
            let is_topic = name.starts_with(TOPIC_CRATE)
                || self
                    .file
                    .facts
                    .imports
                    .iter()
                    .any(|i| i.local == part && i.from.starts_with(TOPIC_CRATE));
            if is_topic {
                let node = Node::new(format!("topic:{topic}"), NodeKind::Topic, topic.clone());
                self.edge(
                    Target::New(node),
                    EdgeKind::Streams,
                    Confidence::Resolved,
                    line,
                );
            }
        }

        if parts.next() == Some("Capability")
            && let Some(capability) = context.capabilities.get(last)
        {
            self.edge(
                Target::New(capability_node(capability)),
                EdgeKind::Requires,
                Confidence::Resolved,
                line,
            );
        }
    }

    fn implemented_trait(&mut self, place: &Place, owner: &str) {
        let Some(implemented) = &self.symbol.trait_path else {
            return;
        };
        let method = self.symbol.short_name();
        let line = self.symbol.start;

        if implemented.rsplit("::").next() == Some(TOOL_TRAIT)
            && method == "call"
            && !self.symbol.in_tests
        {
            let tool = Node::new(format!("tool:{owner}"), NodeKind::AgentTool, owner);
            self.reversed(tool, EdgeKind::Runs, line);
        }

        // Written backwards: the declaration runs this implementation.
        let path = format!("{implemented}::{method}");
        if let RustFound::Nodes(nodes, confidence) = self.context.rust.path(place, &path) {
            for node in nodes {
                self.found.edges.push(Pending {
                    from: node,
                    to: Target::Known(self.node),
                    kind: EdgeKind::Dispatches,
                    confidence,
                    origin: Origin::Syntax,
                    line,
                });
            }
        }
    }

    /// An edge from a new node to this symbol.
    fn reversed(&mut self, from: Node, kind: EdgeKind, line: u32) {
        self.found.entry_points.push((from, self.node, kind, line));
    }

    fn typescript_names(&mut self) {
        let names = &self.context.typescript;
        let path = self.file.path;

        for call in &self.symbol.calls {
            if let Some(receiver) = &call.receiver
                && let Some((route, confidence)) =
                    self.context.routes.operation(receiver, &call.name)
            {
                self.edge(
                    Target::Known(route),
                    EdgeKind::Requests,
                    confidence,
                    call.line,
                );
                self.found.names.resolved += 1;
                continue;
            }

            let dotted = match &call.receiver {
                Some(receiver) => format!("{receiver}.{}", call.name),
                None => call.name.clone(),
            };
            let found = names.name(path, self.symbol, &dotted);
            self.typescript_target(found, EdgeKind::Calls, call.line, &dotted);
        }

        for used in &self.symbol.uses {
            let found = names.name(path, self.symbol, &used.name);
            self.typescript_target(found, EdgeKind::Uses, used.line, &used.name);
        }

        // Code that takes the whole object may run any member.
        if let (Some(owner), SymbolKind::Function) = (&self.symbol.owner, self.symbol.kind) {
            let holder = self
                .file
                .facts
                .symbols
                .iter()
                .zip(&self.file.nodes)
                .find(|(s, _)| s.name == *owner)
                .map(|(_, node)| *node);
            if let Some(holder) = holder {
                self.found.edges.push(Pending {
                    from: holder,
                    to: Target::Known(self.node),
                    kind: EdgeKind::Holds,
                    confidence: Confidence::Inferred,
                    origin: Origin::Syntax,
                    line: self.symbol.start,
                });
            }
        }
    }

    fn typescript_target(&mut self, found: TypeScriptFound, kind: EdgeKind, line: u32, name: &str) {
        match found {
            TypeScriptFound::Node(node) => {
                self.found.names.resolved += 1;
                self.edge(Target::Known(node), kind, Confidence::Resolved, line);
            }
            TypeScriptFound::Data(file) => {
                self.found.names.resolved += 1;
                self.edge(
                    Target::New(file_node(&file)),
                    EdgeKind::Includes,
                    Confidence::Resolved,
                    line,
                );
            }
            TypeScriptFound::Whole(file) => {
                self.found.names.inferred += 1;
                for node in self.context.typescript.module_items(&file) {
                    self.edge(Target::Known(node), kind, Confidence::Inferred, line);
                }
            }
            TypeScriptFound::External => self.found.names.external += 1,
            TypeScriptFound::Unresolved => {
                self.found.names.unresolved += 1;
                self.gap(GapKind::UnresolvedName, line, name);
            }
        }
    }

    fn requests(&mut self) {
        let context = self.context;
        for request in &self.symbol.requests {
            match context.routes.request(request) {
                Match::One(route) => {
                    let confidence = if request.host.is_some() && request.verb.is_some() {
                        Confidence::Resolved
                    } else {
                        Confidence::Inferred
                    };
                    self.edge(
                        Target::Known(route),
                        EdgeKind::Requests,
                        confidence,
                        request.line,
                    );
                }
                Match::Unknown if !self.symbol.in_tests && !request.path.is_empty() => {
                    let host = request.host.as_deref().unwrap_or_default();
                    let text = format!("{host} {}", request.path);
                    self.gap(GapKind::UnknownRoute, request.line, text);
                }
                _ => {}
            }
        }

        // `#[utoipa::path]` sits on the handler and names the full route.
        for route in self
            .symbol
            .routes
            .iter()
            .filter(|r| r.operation_id.is_some())
        {
            let key = (route.verb.clone(), segments(&route.path));
            let known = context.served.get(&key).cloned().unwrap_or_default();
            let confidence = if known.len() > 1 {
                Confidence::Ambiguous
            } else {
                Confidence::Resolved
            };
            for node in &known {
                self.found.edges.push(Pending {
                    from: *node,
                    to: Target::Known(self.node),
                    kind: EdgeKind::Serves,
                    confidence,
                    origin: Origin::Declared,
                    line: route.line,
                });
            }
            if known.is_empty() && !self.symbol.in_tests {
                let id = format!("{} {}", route.verb, route.path);
                let node = Node::new(format!("route:undocumented {id}"), NodeKind::Route, id);
                self.reversed(node, EdgeKind::Serves, route.line);
            }
        }
    }

    fn tables(&mut self) {
        for used in &self.symbol.tables {
            if !self.context.tables.contains(&used.table) {
                if !self.symbol.in_tests && !sql::is_catalog(&used.table) {
                    self.gap(GapKind::UnknownTable, used.line, used.table.clone());
                }
                continue;
            }
            let kind = table_edge(used.action);
            self.edge(
                Target::New(table_node(&used.table)),
                kind,
                Confidence::Resolved,
                used.line,
            );
            if let Some((effect, label)) = table_effect(used.action, &used.table) {
                self.effect(
                    effect,
                    &label,
                    Origin::Syntax,
                    Confidence::Resolved,
                    used.line,
                );
            }
        }

        if !self.symbol.in_tests {
            for line in &self.symbol.dynamic_sql {
                self.gap(GapKind::DynamicSql, *line, "SQL built at run time");
            }
        }
    }

    fn effect(
        &mut self,
        kind: EffectKind,
        label: &str,
        origin: Origin,
        confidence: Confidence,
        line: u32,
    ) {
        if !self.symbol.in_tests {
            self.edge_from(
                origin,
                Target::New(effect_node(kind, label)),
                EdgeKind::HasEffect,
                confidence,
                line,
            );
        }
    }

    fn effects(&mut self) {
        let context = self.context;
        let path = self.file.path;
        let found: Vec<_> = context
            .rules
            .matches(path, self.file.facts, self.symbol)
            .collect();
        if found.is_empty() {
            return;
        }

        let package = context
            .rust
            .crate_at(path)
            .map(|c| c.package.clone())
            .filter(|_| self.file.language == Language::Rust)
            .or_else(|| context.typescript.package_at(path).map(|p| p.name.clone()))
            .unwrap_or_else(|| path.to_string());
        for (rule, line) in found {
            let label = rule.label.replace("{package}", &package);
            self.effect(
                rule.effect,
                &label,
                Origin::Rule,
                Confidence::Inferred,
                line,
            );
        }
    }

    fn logs_and_commands(&mut self) {
        if self.symbol.in_tests {
            return;
        }

        for log in &self.symbol.logs {
            let message = log.message.as_deref().unwrap_or("(computed text)");
            let label = format!("{} {message}", log.level);
            // The same words in two places are two logs.
            let id = format!("log:{}#{}:{label}", self.file.path, self.symbol.name);
            let mut node = Node::new(id, NodeKind::Log, label);
            node.file = Some(self.file.path.to_string());
            node.start = log.line;
            self.edge(
                Target::New(node),
                EdgeKind::Logs,
                Confidence::Resolved,
                log.line,
            );
        }

        for command in &self.symbol.commands {
            let node = Node::new(
                format!("command:{}", command.value),
                NodeKind::Command,
                command.value.clone(),
            );
            self.reversed(node, EdgeKind::Runs, command.line);
        }
    }

    fn data_files(&mut self) {
        let context = self.context;
        for used in &self.symbol.files {
            let beside = self.file.path.rsplit_once('/').map_or("", |(dir, _)| dir);
            let in_crate = context
                .rust
                .crate_at(self.file.path)
                .map(|c| join(&c.dir, &used.value));
            let known = [Some(join(beside, &used.value)), in_crate]
                .into_iter()
                .flatten()
                .find(|path| context.paths.contains(path.as_str()));
            if let Some(path) = known {
                self.edge(
                    Target::New(file_node(&path)),
                    EdgeKind::Includes,
                    Confidence::Resolved,
                    used.line,
                );
            }
        }
    }
}

/// `import './setup'` runs a module and names nothing.
fn side_effect_imports(context: &Context, file: &FileNodes, found: &mut Found) {
    let Some(from) = file.nodes.first() else {
        return;
    };

    for import in file.facts.imports.iter().filter(|i| i.local.is_empty()) {
        if let Module::File(path) = context.typescript.module(file.path, &import.from)
            && let Some(node) = context.typescript.module_node(&path)
        {
            found.edges.push(Pending {
                from: *from,
                to: Target::Known(node),
                kind: EdgeKind::Includes,
                confidence: Confidence::Resolved,
                origin: Origin::Syntax,
                line: import.line,
            });
        }
    }
}

/// A trait method with several implementations runs one of them, not all.
pub fn rank_dispatches(graph: &mut Graph) {
    let mut implementations: HashMap<NodeId, BTreeSet<NodeId>> = HashMap::new();
    for edge in &graph.edges {
        let is_real = graph.nodes.get(edge.to).is_some_and(|n| !n.in_tests);
        if edge.kind == EdgeKind::Dispatches && is_real {
            implementations
                .entry(edge.from)
                .or_default()
                .insert(edge.to);
        }
    }

    for edge in &mut graph.edges {
        let several = implementations
            .get(&edge.from)
            .is_some_and(|found| found.len() > 1);
        if edge.kind == EdgeKind::Dispatches && several {
            edge.confidence = edge.confidence.max(Confidence::Inferred);
        }
    }
}

pub fn table_edge(action: TableAction) -> EdgeKind {
    match action {
        TableAction::Reads => EdgeKind::Reads,
        TableAction::Writes => EdgeKind::Writes,
        TableAction::Deletes => EdgeKind::Deletes,
        TableAction::SoftDeletes => EdgeKind::SoftDeletes,
        TableAction::CreatesTable => EdgeKind::CreatesTable,
        TableAction::AltersTable => EdgeKind::AltersTable,
        TableAction::DropsTable => EdgeKind::DropsTable,
    }
}

pub fn table_effect(action: TableAction, table: &str) -> Option<(EffectKind, String)> {
    match action {
        TableAction::Reads | TableAction::Writes => None,
        TableAction::Deletes => Some((EffectKind::Deletes, format!("rows of {table}"))),
        TableAction::SoftDeletes => Some((
            EffectKind::Deletes,
            format!("marks rows of {table} as deleted"),
        )),
        TableAction::CreatesTable => Some((EffectKind::SchemaChange, format!("creates {table}"))),
        TableAction::AltersTable => Some((EffectKind::SchemaChange, format!("alters {table}"))),
        TableAction::DropsTable => Some((EffectKind::SchemaChange, format!("drops {table}"))),
    }
}

pub fn effect_node(kind: EffectKind, label: &str) -> Node {
    Node::new(
        format!("effect:{}:{label}", kind.as_ref()),
        NodeKind::Effect,
        label,
    )
}

pub fn table_node(name: &str) -> Node {
    Node::new(format!("table:{name}"), NodeKind::Table, name)
}

pub fn capability_node(name: &str) -> Node {
    Node::new(format!("capability:{name}"), NodeKind::Capability, name)
}

pub fn file_node(path: &str) -> Node {
    let mut node = Node::new(format!("file:{path}"), NodeKind::File, path);
    node.file = Some(path.to_string());
    node
}
