//! Unit tests for `rox.graph-studio`.

use serde_json::json;

use super::{
    GraphStudio, HANDLERS, RunStatus, WorkflowEdge, WorkflowGraph, WorkflowNode, WorkflowNodeKind,
    validate_graph,
};

fn sample_graph() -> WorkflowGraph {
    WorkflowGraph {
        id: "release-flow".to_owned(),
        name: "Release flow".to_owned(),
        entry_node_id: "start".to_owned(),
        nodes: vec![
            WorkflowNode {
                id: "start".to_owned(),
                label: "Plan".to_owned(),
                kind: WorkflowNodeKind::Step,
            },
            WorkflowNode {
                id: "checks".to_owned(),
                label: "Checks".to_owned(),
                kind: WorkflowNodeKind::Parallel,
            },
            WorkflowNode {
                id: "gate".to_owned(),
                label: "Approve".to_owned(),
                kind: WorkflowNodeKind::Approval,
            },
        ],
        edges: vec![
            WorkflowEdge {
                from: "start".to_owned(),
                to: "checks".to_owned(),
            },
            WorkflowEdge {
                from: "checks".to_owned(),
                to: "gate".to_owned(),
            },
        ],
    }
}

#[test]
fn handlers_match_manifest() {
    assert_eq!(HANDLERS, &["toolList", "toolRun", "toolStatus"]);
}

#[test]
fn detects_cycles_and_unreachable_nodes() {
    let mut g = sample_graph();
    assert!(validate_graph(&g).is_empty());

    g.edges.push(WorkflowEdge {
        from: "gate".to_owned(),
        to: "checks".to_owned(),
    });
    let cycle_issues = validate_graph(&g);
    assert!(cycle_issues.iter().any(|i| i.code == "cycle"));

    g.edges.pop();
    g.nodes.push(WorkflowNode {
        id: "orphan".to_owned(),
        label: "Orphan".to_owned(),
        kind: WorkflowNodeKind::Loop,
    });
    let orphan_issues = validate_graph(&g);
    assert!(
        orphan_issues
            .iter()
            .any(|i| i.code == "unreachable" && i.node_ids == vec!["orphan"])
    );
}

#[test]
fn runs_valid_graph_and_reports_timeline_status() {
    let mut studio = GraphStudio::new();
    studio.register_graph(sample_graph());

    let listed = studio.tool_list(&json!({ "status": "valid" })).unwrap();
    assert_eq!(listed["graphs"].as_array().unwrap().len(), 1);

    let run = studio
        .tool_run(&json!({ "graphId": "release-flow" }))
        .unwrap();
    let run_id = run["runId"].as_str().unwrap();
    assert_eq!(
        serde_json::from_value::<RunStatus>(run["status"].clone()).unwrap(),
        RunStatus::Waiting
    );

    let status = studio.tool_status(&json!({ "runId": run_id })).unwrap();
    assert_eq!(status["steps"].as_array().unwrap().len(), 3);
}
