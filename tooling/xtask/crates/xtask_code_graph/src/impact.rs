//! What a change reaches, which effects it adds and which tests cover it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::change::{self, Touched};
use crate::extract::{self, Language};
use crate::graph::{Confidence, Edge, EdgeKind, NodeId, NodeKind};
use crate::link::Linked;
use crate::link::rust::is_common_method;
use crate::repo::FileChange;
use crate::testing::{Selection, TestRun};
use crate::walk::{self, Direction, Reached};

#[cfg(test)]
mod test;

/// Kinds a person or a program outside the code can see.
const SURFACES: [NodeKind; 6] = [
    NodeKind::Route,
    NodeKind::AgentTool,
    NodeKind::Command,
    NodeKind::Notification,
    NodeKind::Extension,
    NodeKind::Contribution,
];
const SDK_SOURCE: &str = "packages/sdk/src/";

pub struct Revision<'l> {
    pub commit: &'l str,
    pub linked: &'l Linked,
}

/// A node with the path that explains it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub id: String,
    pub place: String,
    pub confidence: Confidence,
    pub steps: u32,
    pub why: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct EffectChange {
    /// `sends_data`, `paid_llm`, `deletes`, `schema_change`, `plugin_permission`.
    pub effect: String,
    pub what: String,
    pub symbol: String,
    pub evidence: String,
}

#[derive(Debug, Serialize)]
pub struct Impact {
    pub base: String,
    pub head: String,
    pub changed: Vec<Finding>,
    /// Effects the changed code has now and had not before.
    pub new_effects: Vec<EffectChange>,
    pub removed_effects: Vec<EffectChange>,
    /// Effects the change can lead to through other code.
    pub reachable_effects: BTreeMap<String, Vec<Finding>>,
    /// Routes, tools, commands and extensions that depend on the change.
    pub surfaces: BTreeMap<String, Vec<Finding>>,
    pub new_logs: Vec<String>,
    pub removed_logs: Vec<String>,
    pub tests: Selection,
    pub unknown: Unknown,
}

/// The part of an impact that says what to run, with what it may have missed.
#[derive(Debug, Serialize)]
pub struct TestAnswer<'i> {
    pub tests: &'i Selection,
    pub unknown: &'i Unknown,
}

/// Where the answer may be short, for this change only.
#[derive(Debug, Default, Serialize)]
pub struct Unknown {
    /// Changed files no reader understands.
    pub unmodelled_files: BTreeSet<String>,
    /// Changed imports, attributes and other lines outside named items.
    pub loose_files: BTreeSet<String>,
    /// Names, SQL and routes in changed code that were not resolved.
    pub gaps: Vec<String>,
    /// Changed methods whose name says nothing, such as `remove`: a caller is
    /// found only where the type it calls them on is written.
    pub common_names: BTreeSet<String>,
    /// Changed items nothing in the graph refers to.
    pub unreferenced: Vec<String>,
}

pub fn impact(base: &Revision, head: &Revision, changes: &[FileChange]) -> Impact {
    let (old, new) = change::both(&base.linked.graph, &head.linked.graph, changes);

    // Deleted items exist only in the base, so both graphs are asked.
    let removed: Touched = Touched {
        nodes: old
            .nodes
            .iter()
            .filter(|(node, _)| {
                let id = base.linked.graph.nodes.get(**node).map(|n| n.id.as_str());
                id.is_some_and(|id| head.linked.graph.find(id).is_none())
            })
            .map(|(node, line)| (*node, *line))
            .collect(),
        ..Touched::default()
    };

    let graph = &head.linked.graph;
    let dependents = walk::reach(
        graph,
        new.nodes.keys().copied(),
        Direction::Dependents,
        walk::is_code,
    );
    let old_dependents = walk::reach(
        &base.linked.graph,
        removed.nodes.keys().copied(),
        Direction::Dependents,
        walk::is_code,
    );
    // The best path to a test may cross a request while a longer one does not.
    let without_requests = |edge: &Edge| walk::is_code(edge) && edge.kind != EdgeKind::Requests;
    let local_dependents = walk::reach(
        graph,
        new.nodes.keys().copied(),
        Direction::Dependents,
        without_requests,
    );
    let old_local_dependents = walk::reach(
        &base.linked.graph,
        removed.nodes.keys().copied(),
        Direction::Dependents,
        without_requests,
    );
    let dependencies = walk::reach(
        graph,
        production(head.linked, &new),
        Direction::Dependencies,
        |edge| {
            // Reading a table does not run the migration that made it, and a
            // guess among several targets says too little about side effects.
            walk::is_code(edge)
                && edge.kind != EdgeKind::DefinedBy
                && edge.confidence < Confidence::Ambiguous
        },
    );

    let (new_effects, removed_effects) = effect_changes(base.linked, head.linked, &old, &new);
    let (new_logs, removed_logs) = log_changes(base.linked, head.linked, &old, &new);

    let mut tests = TestRun::new(changes);
    tests.add(head.linked, &local_dependents, head.linked);
    tests.add(base.linked, &old_local_dependents, head.linked);
    tests.add(head.linked, &dependents, head.linked);
    tests.add(base.linked, &old_dependents, head.linked);

    Impact {
        base: base.commit.to_string(),
        head: head.commit.to_string(),
        changed: changed(head.linked, &new, base.linked, &removed),
        new_effects,
        removed_effects,
        reachable_effects: reachable_effects(head.linked, &dependencies, &new),
        surfaces: surfaces(head.linked, &dependents, &new),
        new_logs,
        removed_logs,
        tests: tests.select(head.linked, changes),
        unknown: unknown(head.linked, &new, &old, changes),
    }
}

/// How well the graph finds the tests a finished change edited.
#[derive(Debug, Serialize)]
pub struct Recall {
    pub base: String,
    pub head: String,
    /// Edited tests that the changed production code leads to, with the path.
    pub found: Vec<Finding>,
    /// Edited tests it does not lead to.
    pub missed: Vec<String>,
}

/// Starts from the changed production code alone, as if the tests were hidden.
pub fn recall(base: &Revision, head: &Revision, changes: &[FileChange]) -> Recall {
    let graph = &head.linked.graph;
    let (_, new) = change::both(&base.linked.graph, graph, changes);
    let reached = walk::reach(
        graph,
        production(head.linked, &new),
        Direction::Dependents,
        walk::is_code,
    );

    let mut found = Vec::new();
    let mut missed = Vec::new();
    for node in new.nodes.keys() {
        let Some(test) = graph.nodes.get(*node).filter(|n| n.kind == NodeKind::Test) else {
            continue;
        };
        match finding(head.linked, &reached, *node) {
            Some(finding) => found.push(finding),
            None => missed.push(test.id.clone()),
        }
    }

    Recall {
        base: base.commit.to_string(),
        head: head.commit.to_string(),
        found: ranked(found),
        missed,
    }
}

fn production(linked: &Linked, touched: &Touched) -> Vec<NodeId> {
    touched
        .nodes
        .keys()
        .filter(|n| linked.graph.nodes.get(**n).is_some_and(|n| !n.in_tests))
        .copied()
        .collect()
}

fn changed(head: &Linked, new: &Touched, base: &Linked, removed: &Touched) -> Vec<Finding> {
    let describe = |linked: &Linked, node: NodeId, line: u32, why: &str| {
        let found = linked.graph.nodes.get(node)?;
        Some(Finding {
            id: found.id.clone(),
            place: match &found.file {
                Some(file) => format!("{file}:{line}"),
                None => found.id.clone(),
            },
            confidence: Confidence::Resolved,
            steps: 0,
            why: vec![why.to_string()],
        })
    };

    new.nodes
        .iter()
        .filter_map(|(node, line)| {
            let is_new = head
                .graph
                .nodes
                .get(*node)
                .is_some_and(|n| base.graph.find(&n.id).is_none());
            describe(head, *node, *line, if is_new { "added" } else { "changed" })
        })
        .chain(
            removed
                .nodes
                .iter()
                .filter_map(|(node, line)| describe(base, *node, *line, "removed")),
        )
        .collect()
}

fn finding(linked: &Linked, reached: &Reached, node: NodeId) -> Option<Finding> {
    let cost = reached.cost(node)?;
    let found = linked.graph.nodes.get(node)?;

    Some(Finding {
        id: found.id.clone(),
        place: found.place(),
        confidence: cost.confidence,
        steps: cost.steps,
        why: reached.explain(node),
    })
}

/// Sorts the surest and nearest first.
fn ranked(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| (a.confidence, a.steps, &a.id).cmp(&(b.confidence, b.steps, &b.id)));
    findings
}

type Changes<T> = (Vec<T>, Vec<T>);
/// Effects by symbol id and effect id.
type Effects = BTreeMap<(String, String), EffectChange>;

fn effects_of(linked: &Linked, nodes: &Touched) -> Effects {
    let graph = &linked.graph;
    let mut effects = BTreeMap::new();

    for node in nodes.nodes.keys() {
        let Some(symbol) = graph.nodes.get(*node) else {
            continue;
        };
        for edge in graph
            .outgoing(*node)
            .filter(|e| e.kind == EdgeKind::HasEffect)
        {
            let Some(effect) = graph.nodes.get(edge.to) else {
                continue;
            };
            let kind = effect.id.split(':').nth(1).unwrap_or_default();
            effects.insert(
                (symbol.id.clone(), effect.id.clone()),
                EffectChange {
                    effect: kind.to_string(),
                    what: effect.label.clone(),
                    symbol: symbol.id.clone(),
                    evidence: graph.evidence(edge),
                },
            );
        }
    }

    effects
}

fn effect_changes(
    base: &Linked,
    head: &Linked,
    old: &Touched,
    new: &Touched,
) -> Changes<EffectChange> {
    let before = effects_of(base, old);
    let after = effects_of(head, new);
    let missing = |from: &Effects, other: &Linked| {
        let mut found: Vec<EffectChange> = from
            .iter()
            .filter(|((symbol, effect), _)| !has_effect(other, symbol, effect))
            .map(|(_, change)| change.clone())
            .collect();
        found.sort();
        found
    };

    // An untouched twin line keeps an effect, so the whole other graph is asked.
    (missing(&after, base), missing(&before, head))
}

fn has_effect(linked: &Linked, symbol: &str, effect: &str) -> bool {
    let graph = &linked.graph;
    graph
        .find(symbol)
        .zip(graph.find(effect))
        .is_some_and(|(symbol, effect)| graph.outgoing(symbol).any(|e| e.to == effect))
}

fn log_changes(base: &Linked, head: &Linked, old: &Touched, new: &Touched) -> Changes<String> {
    let logs = |linked: &Linked, touched: &Touched| -> BTreeSet<(String, String)> {
        touched
            .nodes
            .keys()
            .flat_map(|node| linked.graph.outgoing(*node))
            .filter(|edge| edge.kind == EdgeKind::Logs)
            .filter_map(|edge| {
                let log = linked.graph.nodes.get(edge.to)?;
                Some((log.id.clone(), format!("{} ({})", log.label, log.place())))
            })
            .collect()
    };
    let missing = |from: BTreeSet<(String, String)>, other: &Linked| {
        from.into_iter()
            .filter(|(id, _)| other.graph.find(id).is_none())
            .map(|(_, text)| text)
            .collect()
    };

    (
        missing(logs(head, new), base),
        missing(logs(base, old), head),
    )
}

fn reachable_effects(
    linked: &Linked,
    reached: &Reached,
    touched: &Touched,
) -> BTreeMap<String, Vec<Finding>> {
    let mut effects: BTreeMap<String, Vec<Finding>> = BTreeMap::new();

    for (node, cost) in reached.nodes() {
        let Some(found) = linked.graph.nodes.get(node) else {
            continue;
        };
        // One step is the changed code's own effect, already listed.
        if found.kind != NodeKind::Effect || cost.steps < 2 || touched.nodes.contains_key(&node) {
            continue;
        }
        let kind = found.id.split(':').nth(1).unwrap_or_default().to_string();
        effects
            .entry(kind)
            .or_default()
            .extend(finding(linked, reached, node));
    }

    effects
        .into_iter()
        .map(|(kind, found)| (kind, ranked(found)))
        .collect()
}

fn surfaces(
    linked: &Linked,
    reached: &Reached,
    touched: &Touched,
) -> BTreeMap<String, Vec<Finding>> {
    let mut surfaces: BTreeMap<String, Vec<Finding>> = BTreeMap::new();

    for (node, _) in reached.nodes() {
        let Some(found) = linked.graph.nodes.get(node) else {
            continue;
        };
        let is_sdk = found.kind == NodeKind::Function
            && !found.in_tests
            && found
                .file
                .as_deref()
                .is_some_and(|f| f.starts_with(SDK_SOURCE))
            // The method that sends the request, not everything that holds it.
            && linked
                .graph
                .outgoing(node)
                .any(|e| e.kind == EdgeKind::Requests && reached.cost(e.to).is_some());
        let kind = if is_sdk {
            "sdk".to_string()
        } else if SURFACES.contains(&found.kind) {
            found.kind.as_ref().to_string()
        } else {
            continue;
        };
        surfaces
            .entry(kind)
            .or_default()
            .extend(finding(linked, reached, node));
    }

    // Notifications hang below the code that sends them.
    let sent = touched
        .nodes
        .keys()
        .flat_map(|node| linked.graph.outgoing(*node))
        .filter(|edge| matches!(edge.kind, EdgeKind::Notifies | EdgeKind::Streams))
        .filter_map(|edge| {
            let target = linked.graph.nodes.get(edge.to)?;
            Some(Finding {
                id: target.id.clone(),
                place: linked.graph.evidence(edge),
                confidence: edge.confidence,
                steps: 1,
                why: vec![walk::describe(&linked.graph, edge)],
            })
        });
    let sent: Vec<Finding> = sent.collect();
    if !sent.is_empty() {
        surfaces.entry("sent".to_string()).or_default().extend(sent);
    }

    surfaces
        .into_iter()
        .map(|(kind, found)| (kind, ranked(found)))
        .collect()
}

fn unknown(linked: &Linked, new: &Touched, old: &Touched, changes: &[FileChange]) -> Unknown {
    let graph = &linked.graph;
    let deleted = changes
        .iter()
        .filter(|c| c.new_path.is_none())
        .filter_map(|c| c.old_path.clone())
        .filter(|path| old.unmodelled.contains(path));

    let mut gaps: Vec<String> = linked
        .gaps
        .iter()
        .filter(|gap| new.nodes.contains_key(&gap.node))
        .filter(|gap| graph.nodes.get(gap.node).is_some_and(|n| !n.in_tests))
        .map(|gap| {
            let file = graph
                .nodes
                .get(gap.node)
                .and_then(|n| n.file.as_deref())
                .unwrap_or_default();
            format!("{}: {} ({file}:{})", gap.kind.as_ref(), gap.text, gap.line)
        })
        .collect();
    gaps.sort();
    gaps.dedup();

    let unreferenced = new
        .nodes
        .keys()
        .filter(|node| graph.incoming(**node).next().is_none())
        .filter_map(|node| graph.nodes.get(*node))
        .filter(|n| !n.in_tests && matches!(n.kind, NodeKind::Function | NodeKind::Type))
        .filter(|n| n.label.rsplit("::").next() != Some("main"))
        .map(|n| n.id.clone())
        .collect();

    let common_names = new
        .nodes
        .keys()
        .filter_map(|node| graph.nodes.get(*node))
        .filter(|n| !n.in_tests && matches!(n.kind, NodeKind::Function | NodeKind::TraitMethod))
        .filter(|n| {
            // These are called by the type's name, which is resolved.
            let is_constructor = |name: &str| matches!(name, "new" | "default" | "from");
            n.label
                .rsplit_once("::")
                .is_some_and(|(_, name)| is_common_method(name) && !is_constructor(name))
        })
        .map(|n| n.id.clone())
        .collect();

    Unknown {
        common_names,
        unmodelled_files: new.unmodelled.iter().cloned().chain(deleted).collect(),
        loose_files: new
            .loose
            .iter()
            .filter(|path| {
                extract::language(path) == Some(Language::Rust) || !path.contains(".test.")
            })
            .cloned()
            .collect(),
        gaps,
        unreferenced,
    }
}
