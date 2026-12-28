//! Counts what the graph read and names what it cannot see.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::graph::{EdgeKind, NodeKind};
use crate::link::{Linked, NameCounts};
use crate::snapshot::Snapshot;

/// Areas no reader covers, whatever the revision.
const NOT_MODELLED: [&str; 10] = [
    "calls observed in a running system: every edge comes from committed text",
    "GraphQL: operations are not joined to resolvers, only to the code that names them",
    "code made by macros and derives, except the names written inside a macro call",
    "Rust types: a method call is matched by the receiver's written type or by a unique name, and by its type alone when the name is an everyday one such as `get` or `remove`",
    "TypeScript types: a receiver's class is known from its written type, a field or `new`, not from what a call returns",
    "browser tests: the page they open is not joined to the code behind it",
    "routes, topics and SQL put together at run time",
    "Swift, Kotlin, Python, shell, CSS, Nix and workflow files",
    "generated TypeScript clients: requests are joined to routes by verb and path instead",
    "prompts, feature flags in PostHog, and anything configured outside the repository",
];

#[derive(Debug, Serialize)]
pub struct Coverage {
    pub commit: String,
    pub code_files: usize,
    /// Code left out on purpose, by reason.
    pub skipped: BTreeMap<String, usize>,
    pub unreadable: Vec<String>,
    /// Files with regions the parser could not read.
    pub partly_read: usize,
    pub nodes: BTreeMap<String, usize>,
    /// Edges by origin and confidence.
    pub edges: BTreeMap<String, usize>,
    pub names: BTreeMap<String, NameCounts>,
    pub routes_with_code: usize,
    pub routes_without_code: usize,
    pub gaps: BTreeMap<String, usize>,
    pub not_modelled: Vec<&'static str>,
}

pub fn coverage(snapshot: &Snapshot, linked: &Linked) -> Coverage {
    let graph = &linked.graph;
    let mut nodes: BTreeMap<String, usize> = BTreeMap::new();
    let mut routes = (0, 0);

    for (id, node) in graph.nodes.iter().enumerate() {
        *nodes.entry(node.kind.as_ref().to_string()).or_default() += 1;
        if node.kind == NodeKind::Route {
            if graph.outgoing(id).any(|e| e.kind == EdgeKind::Serves) {
                routes.0 += 1;
            } else {
                routes.1 += 1;
            }
        }
    }

    let mut edges: BTreeMap<String, usize> = BTreeMap::new();
    for edge in &graph.edges {
        let key = format!("{} {}", edge.origin.as_ref(), edge.confidence.as_ref());
        *edges.entry(key).or_default() += 1;
    }
    let mut gaps: BTreeMap<String, usize> = BTreeMap::new();
    for gap in &linked.gaps {
        *gaps.entry(gap.kind.as_ref().to_string()).or_default() += 1;
    }

    Coverage {
        commit: snapshot.commit.clone(),
        code_files: snapshot.code.len(),
        skipped: snapshot
            .skipped
            .iter()
            .map(|(reason, count)| ((*reason).to_string(), *count))
            .collect(),
        unreadable: snapshot.unreadable.clone(),
        partly_read: linked.unreadable.len() - snapshot.unreadable.len(),
        nodes,
        edges,
        names: linked
            .names
            .iter()
            .map(|(language, counts)| ((*language).to_string(), counts.clone()))
            .collect(),
        routes_with_code: routes.0,
        routes_without_code: routes.1,
        gaps,
        not_modelled: NOT_MODELLED.to_vec(),
    }
}
