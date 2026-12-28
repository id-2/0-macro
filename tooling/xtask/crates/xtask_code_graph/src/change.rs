//! Maps changed lines to the nodes they touch.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::extract;
use crate::graph::{Graph, NodeId, NodeKind};
use crate::repo::FileChange;

/// What a change touches in one revision.
#[derive(Debug, Default)]
pub struct Touched {
    /// Changed nodes and the first changed line in each.
    pub nodes: BTreeMap<NodeId, u32>,
    /// Changed files the graph has no node for.
    pub unmodelled: BTreeSet<String>,
    /// Changed code outside any named item, such as imports.
    pub loose: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

/// Nodes by file, widest first.
pub fn by_file(graph: &Graph) -> HashMap<&str, Vec<NodeId>> {
    let mut files: HashMap<&str, Vec<NodeId>> = HashMap::new();
    for (id, node) in graph.nodes.iter().enumerate() {
        let is_place = !matches!(
            node.kind,
            NodeKind::Log | NodeKind::Route | NodeKind::Package
        );
        if let Some(file) = &node.file
            && is_place
        {
            files.entry(file).or_default().push(id);
        }
    }

    files
}

pub fn touched(graph: &Graph, changes: &[FileChange], side: Side) -> Touched {
    let files = by_file(graph);
    let mut touched = Touched::default();

    for change in changes {
        let (path, lines) = match side {
            Side::Old => (&change.old_path, &change.old_lines),
            Side::New => (&change.new_path, &change.new_lines),
        };
        let Some(path) = path else {
            continue;
        };
        // A renamed file with the same text still breaks who imports it.
        let is_move = change.old_path.is_some()
            && change.new_path.is_some()
            && change.old_path != change.new_path;

        let Some(nodes) = files.get(path.as_str()) else {
            touched.unmodelled.insert(path.clone());
            continue;
        };
        if extract::language(path).is_none() {
            let line = lines.first().map_or(1, |(start, _)| *start);
            touched.nodes.extend(nodes.iter().map(|n| (*n, line)));
            continue;
        }

        if is_move {
            touched.nodes.extend(nodes.iter().map(|n| (*n, 1)));
        }
        for (start, end) in lines {
            for line in *start..=*end {
                let Some(node) = innermost(graph, nodes, line) else {
                    continue;
                };
                let is_loose = graph
                    .nodes
                    .get(node)
                    .is_some_and(|n| n.kind == NodeKind::Module);
                if is_loose {
                    touched.loose.insert(path.clone());
                }
                touched.nodes.entry(node).or_insert(line);
            }
        }
    }

    touched
}

/// Both sides of a change. Code that only lost lines has none left to show in
/// the head, so its items are taken over from the base.
pub fn both(base: &Graph, head: &Graph, changes: &[FileChange]) -> (Touched, Touched) {
    let old = touched(base, changes, Side::Old);
    let mut new = touched(head, changes, Side::New);

    for node in old.nodes.keys() {
        let kept = base.nodes.get(*node).and_then(|n| head.find(&n.id));
        if let Some(kept) = kept {
            let start = head.nodes.get(kept).map_or(1, |n| n.start);
            new.nodes.entry(kept).or_insert(start);
        }
    }
    let kept = changes
        .iter()
        .filter(|c| c.old_path == c.new_path)
        .filter_map(|c| c.new_path.as_ref())
        .filter(|path| old.loose.contains(*path));
    new.loose.extend(kept.cloned());

    (old, new)
}

/// The smallest item that covers a line.
fn innermost(graph: &Graph, nodes: &[NodeId], line: u32) -> Option<NodeId> {
    nodes
        .iter()
        .filter_map(|id| Some((*id, graph.nodes.get(*id)?)))
        .filter(|(_, node)| node.start <= line && line <= node.end)
        .min_by_key(|(id, node)| (node.end - node.start, *id))
        .map(|(id, _)| id)
}
