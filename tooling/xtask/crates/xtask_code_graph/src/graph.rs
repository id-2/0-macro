//! Nodes, edges and where each edge comes from.

use std::collections::HashMap;

use serde::Serialize;
use strum::{AsRefStr, EnumIter};

pub type NodeId = usize;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, AsRefStr, EnumIter,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum NodeKind {
    Function,
    TraitMethod,
    Type,
    Value,
    /// Code of a file outside any named item.
    Module,
    Test,
    /// A file read as data: SQL, a manifest, a snapshot.
    File,
    Package,
    Route,
    AgentTool,
    Notification,
    Topic,
    /// A command a person can run from the keyboard or the command menu.
    Command,
    Log,
    Table,
    Migration,
    Extension,
    /// Something an extension adds: a panel, a tool, an event handler.
    Contribution,
    Capability,
    Effect,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, AsRefStr, EnumIter,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum EdgeKind {
    Calls,
    Uses,
    /// A trait method runs one of its implementations.
    Dispatches,
    /// A class or an object holds a member.
    Holds,
    /// A method belongs to a type.
    MemberOf,
    Requests,
    Serves,
    Reads,
    Writes,
    Deletes,
    SoftDeletes,
    CreatesTable,
    AltersTable,
    DropsTable,
    /// A table's shape comes from a migration.
    DefinedBy,
    Includes,
    Runs,
    Notifies,
    Streams,
    Registers,
    Logs,
    Requires,
    Contributes,
    HandledBy,
    HasEffect,
    DependsOn,
}

/// How the edge is known. Nothing here watches a running system, so there is no
/// "observed at run time" value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Origin {
    /// A manifest, a specification or an attribute says so.
    Declared,
    /// Read from the syntax of the code.
    Syntax,
    /// Matched by a pattern in `rules.toml`.
    Rule,
}

/// How sure the target is, from best to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, AsRefStr)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Confidence {
    /// The names lead to exactly this target.
    Resolved,
    /// The only target that fits, found by name alone.
    Inferred,
    /// One of several targets that fit; at most one is right.
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub start: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub end: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_tests: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes skip predicates a reference"
)]
fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    pub confidence: Confidence,
    pub origin: Origin,
    /// Index into [`Graph::files`]: the file that holds the evidence.
    pub file: u32,
    pub line: u32,
}

#[derive(Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub files: Vec<String>,
    ids: HashMap<String, NodeId>,
    file_ids: HashMap<String, u32>,
    /// Edge indexes by target and by source, filled by [`Graph::finish`].
    incoming: Vec<Vec<u32>>,
    outgoing: Vec<Vec<u32>>,
}

impl Node {
    pub fn new(id: impl Into<String>, kind: NodeKind, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            label: label.into(),
            file: None,
            start: 0,
            end: 0,
            in_tests: false,
        }
    }

    /// `path:line`, or the id of a node that is not in one file.
    pub fn place(&self) -> String {
        match &self.file {
            Some(file) if self.start > 0 => format!("{file}:{}", self.start),
            Some(file) => file.clone(),
            None => self.id.clone(),
        }
    }
}

impl Graph {
    /// Adds a node, or returns the one that already has this id.
    pub fn node(&mut self, node: Node) -> NodeId {
        if let Some(known) = self.ids.get(&node.id) {
            return *known;
        }

        let id = self.nodes.len();
        self.ids.insert(node.id.clone(), id);
        self.nodes.push(node);
        id
    }

    /// Adds a code symbol. Two items may share a name, as `impl From<A>` and
    /// `impl From<B>` do; the later ones get a number.
    pub fn numbered_node(&mut self, mut node: Node) -> NodeId {
        let base = node.id.clone();
        let mut number = 2;
        while self.ids.contains_key(&node.id) {
            node.id = format!("{base}~{number}");
            number += 1;
        }

        self.node(node)
    }

    pub fn find(&self, id: &str) -> Option<NodeId> {
        self.ids.get(id).copied()
    }

    pub fn file(&mut self, path: &str) -> u32 {
        if let Some(known) = self.file_ids.get(path) {
            return *known;
        }

        let id = self.files.len() as u32;
        self.files.push(path.to_string());
        self.file_ids.insert(path.to_string(), id);
        id
    }

    /// Puts edges in one order, keeps the best of equal ones and indexes them.
    pub fn finish(&mut self) {
        let key = |e: &Edge| (e.from, e.to, e.kind, e.confidence, e.line, e.file, e.origin);
        self.edges.retain(|e| e.from != e.to);
        self.edges.sort_unstable_by_key(key);
        self.edges.dedup_by_key(|e| (e.from, e.to, e.kind));

        self.incoming = vec![Vec::new(); self.nodes.len()];
        self.outgoing = vec![Vec::new(); self.nodes.len()];
        for (index, edge) in self.edges.iter().enumerate() {
            self.incoming[edge.to].push(index as u32);
            self.outgoing[edge.from].push(index as u32);
        }
    }

    pub fn incoming(&self, node: NodeId) -> impl Iterator<Item = &Edge> {
        self.incoming[node].iter().map(|e| &self.edges[*e as usize])
    }

    pub fn outgoing(&self, node: NodeId) -> impl Iterator<Item = &Edge> {
        self.outgoing[node].iter().map(|e| &self.edges[*e as usize])
    }

    /// `file:line` of the text behind an edge.
    pub fn evidence(&self, edge: &Edge) -> String {
        let file = self
            .files
            .get(edge.file as usize)
            .map(String::as_str)
            .unwrap_or_default();
        format!("{file}:{}", edge.line)
    }
}
