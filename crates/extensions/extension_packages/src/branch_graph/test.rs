use super::*;
use serde_json::json;

struct MockGraphHost {
    allow_read: bool,
    commits: Vec<CommitInput>,
}

impl BranchGraphHost for MockGraphHost {
    fn has_permission(&self, capability: &str) -> bool {
        capability == "projects.read" && self.allow_read
    }

    fn load_commits(&self, _project_id: Option<&str>) -> Result<Vec<CommitInput>, GraphError> {
        Ok(self.commits.clone())
    }
}

fn c(sha: &str, parents: &[&str], branch: Option<&str>) -> CommitInput {
    CommitInput {
        sha: sha.to_owned(),
        parents: parents.iter().map(|s| (*s).to_owned()).collect(),
        author: "dev".to_owned(),
        message: format!("commit {sha}"),
        refs: branch
            .map(|name| {
                vec![RefBadge {
                    name: name.to_owned(),
                    is_remote: false,
                    ahead: 1,
                    behind: 0,
                }]
            })
            .unwrap_or_default(),
    }
}

#[test]
fn lays_out_linear_and_diamond_graphs_deterministically() {
    let diamond = vec![
        c("m1", &["a1", "b1"], Some("main")),
        c("a1", &["root"], None),
        c("b1", &["root"], Some("feat")),
        c("root", &[], None),
    ];
    let layout = layout_commit_dag(&diamond, 20);
    assert!(!layout.has_cycle);
    assert_eq!(layout.nodes.len(), 4);
    assert_eq!(layout.lane_count, 2);
    assert!(layout.nodes[0].is_merge);
    assert_eq!(layout.nodes[0].row, 0);
    assert_eq!(layout.nodes[3].row, 3);
    assert_eq!(layout.edges.len(), 4);
}

#[test]
fn handles_self_loops_and_multi_node_cycles_without_hanging() {
    let self_loop = vec![c("s1", &["s1"], None)];
    let loop_layout = layout_commit_dag(&self_loop, 20);
    assert!(loop_layout.has_cycle);
    assert_eq!(loop_layout.cycle_commits, vec!["s1"]);
    assert!(loop_layout.edges[0].is_back_edge);

    let three_cycle = vec![
        c("n1", &["n2"], None),
        c("n2", &["n3"], None),
        c("n3", &["n1"], None),
    ];
    let cycle_layout = layout_commit_dag(&three_cycle, 20);
    assert!(cycle_layout.has_cycle);
    assert_eq!(cycle_layout.nodes.len(), 3);
    assert_eq!(cycle_layout.cycle_commits.len(), 3);
    assert!(cycle_layout.edges.iter().any(|e| e.is_back_edge));
}

#[test]
fn handles_orphan_parents_and_respects_permissions() {
    let orphan = vec![c("head", &["missing-parent"], Some("main"))];
    let layout = layout_commit_dag(&orphan, 10);
    assert!(!layout.has_cycle);
    assert_eq!(layout.nodes.len(), 1);
    assert!(layout.edges.is_empty());

    let denied_host = MockGraphHost {
        allow_read: false,
        commits: orphan.clone(),
    };
    let err = BranchGraphService::handle(&denied_host, "toolInspect", json!({}))
        .expect_err("permission denied");
    assert_eq!(err.code, "permission_denied");

    let ok_host = MockGraphHost {
        allow_read: true,
        commits: orphan,
    };
    let resp = BranchGraphService::handle(&ok_host, "toolInspect", json!({ "branch": "main" }))
        .expect("inspect ok");
    assert_eq!(resp["layout"]["nodes"].as_array().expect("nodes").len(), 1);
}
