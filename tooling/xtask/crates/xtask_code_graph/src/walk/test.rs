use super::*;
use crate::graph::{Node, NodeKind};

fn graph(edges: &[(&str, &str, Confidence)]) -> Graph {
    let mut graph = Graph::default();
    let file = graph.file("a.rs");
    for (from, to, confidence) in edges {
        let from = graph.node(Node::new(*from, NodeKind::Function, *from));
        let to = graph.node(Node::new(*to, NodeKind::Function, *to));
        graph.edges.push(Edge {
            from,
            to,
            kind: EdgeKind::Calls,
            confidence: *confidence,
            origin: Origin::Syntax,
            file,
            line: 1,
        });
    }
    graph.finish();
    graph
}

#[test]
fn a_longer_sure_path_beats_a_short_guess() {
    let graph = graph(&[
        ("a", "c", Confidence::Ambiguous),
        ("a", "b", Confidence::Resolved),
        ("b", "c", Confidence::Resolved),
    ]);
    let start = graph.find("a").expect("a node");
    let end = graph.find("c").expect("a node");

    let reached = reach(&graph, [start], Direction::Dependencies, is_code);

    assert_eq!(
        reached.cost(end),
        Some(Cost {
            confidence: Confidence::Resolved,
            steps: 2
        })
    );
    assert_eq!(
        reached.explain(end),
        [
            "a --calls--> b (a.rs:1)".to_string(),
            "b --calls--> c (a.rs:1)".to_string()
        ]
    );
}

#[test]
fn a_cycle_ends() {
    let graph = graph(&[
        ("a", "b", Confidence::Resolved),
        ("b", "a", Confidence::Resolved),
    ]);
    let start = graph.find("a").expect("a node");

    let reached = reach(&graph, [start], Direction::Dependents, is_code);

    assert_eq!(reached.nodes().count(), 2);
}
