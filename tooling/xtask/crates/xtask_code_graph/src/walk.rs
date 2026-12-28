//! Best paths through the graph.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::graph::{Confidence, Edge, EdgeKind, Graph, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Everything that depends on the start.
    Dependents,
    /// Everything the start depends on.
    Dependencies,
}

/// How a node was reached: its weakest edge first, then the number of steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cost {
    pub confidence: Confidence,
    pub steps: u32,
}

#[derive(Debug, Clone, Copy)]
struct Step {
    cost: Cost,
    /// The edge that led here; `None` at a start.
    edge: Option<Edge>,
}

pub struct Reached<'g> {
    graph: &'g Graph,
    direction: Direction,
    steps: BTreeMap<NodeId, Step>,
}

/// Follows edges that pass the filter and keeps the surest path to each node.
pub fn reach<'g>(
    graph: &'g Graph,
    starts: impl IntoIterator<Item = NodeId>,
    direction: Direction,
    follows: impl Fn(&Edge) -> bool,
) -> Reached<'g> {
    let mut steps: BTreeMap<NodeId, Step> = BTreeMap::new();
    let mut queue = BinaryHeap::new();
    let start = Cost {
        confidence: Confidence::Resolved,
        steps: 0,
    };

    for node in starts {
        steps.insert(
            node,
            Step {
                cost: start,
                edge: None,
            },
        );
        queue.push(Reverse((start, node)));
    }

    while let Some(Reverse((cost, node))) = queue.pop() {
        if steps.get(&node).is_some_and(|known| known.cost < cost) {
            continue;
        }

        let edges: Vec<&Edge> = match direction {
            Direction::Dependents => graph.incoming(node).collect(),
            Direction::Dependencies => graph.outgoing(node).collect(),
        };
        for edge in edges.into_iter().filter(|edge| follows(edge)) {
            let next = match direction {
                Direction::Dependents => edge.from,
                Direction::Dependencies => edge.to,
            };
            let next_cost = Cost {
                confidence: cost.confidence.max(edge.confidence),
                steps: cost.steps + 1,
            };
            if steps.get(&next).is_none_or(|known| next_cost < known.cost) {
                steps.insert(
                    next,
                    Step {
                        cost: next_cost,
                        edge: Some(*edge),
                    },
                );
                queue.push(Reverse((next_cost, next)));
            }
        }
    }

    Reached {
        graph,
        direction,
        steps,
    }
}

/// Package edges answer a different question than code edges.
pub fn is_code(edge: &Edge) -> bool {
    edge.kind != EdgeKind::DependsOn
}

impl Reached<'_> {
    pub fn cost(&self, node: NodeId) -> Option<Cost> {
        self.steps.get(&node).map(|step| step.cost)
    }

    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, Cost)> {
        self.steps.iter().map(|(node, step)| (*node, step.cost))
    }

    /// The edges from a node back to where the walk started.
    pub fn path(&self, node: NodeId) -> Vec<Edge> {
        let mut path = Vec::new();
        let mut at = node;

        while let Some(edge) = self.steps.get(&at).and_then(|step| step.edge) {
            path.push(edge);
            at = match self.direction {
                Direction::Dependents => edge.to,
                Direction::Dependencies => edge.from,
            };
        }

        path
    }

    /// The path as text, one edge per line with its evidence.
    pub fn explain(&self, node: NodeId) -> Vec<String> {
        let mut path = self.path(node);
        if self.direction == Direction::Dependencies {
            path.reverse();
        }

        path.iter().map(|edge| describe(self.graph, edge)).collect()
    }
}

pub fn describe(graph: &Graph, edge: &Edge) -> String {
    let id = |node: NodeId| graph.nodes.get(node).map_or("", |n| n.id.as_str());

    format!(
        "{} --{}--> {} ({}, {}, {})",
        id(edge.from),
        edge.kind.as_ref(),
        id(edge.to),
        edge.confidence.as_ref(),
        edge.origin.as_ref(),
        graph.evidence(edge),
    )
}
