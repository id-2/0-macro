//! Server handlers and validation for `rox.graph-studio`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Package id matching `rox-extension.json`.
pub const PACKAGE_ID: &str = "rox.graph-studio";
/// Package version.
pub const VERSION: &str = "0.1.0";
/// Declared server handler names from `rox-extension.json`.
pub const HANDLERS: &[&str] = &["toolList", "toolRun", "toolStatus"];

/// Typed package error without external error-derive dependencies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: String,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

/// Supported node types in a workflow graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkflowNodeKind {
    Step,
    Loop,
    Approval,
    Parallel,
}

/// Directed workflow node definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNode {
    pub id: String,
    pub label: String,
    pub kind: WorkflowNodeKind,
}

/// Directed edge between workflow nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowEdge {
    pub from: String,
    pub to: String,
}

/// Saved visual agent workflow graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowGraph {
    pub id: String,
    pub name: String,
    pub entry_node_id: String,
    pub nodes: Vec<WorkflowNode>,
    pub edges: Vec<WorkflowEdge>,
}

/// Graph validation problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub code: String,
    pub node_ids: Vec<String>,
}

/// Run state for a workflow execution or node step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunStatus {
    Pending,
    Running,
    Waiting,
    Done,
    Failed,
}

/// One node step in a run timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineStep {
    pub node_id: String,
    pub label: String,
    pub status: RunStatus,
}

/// Persisted workflow run snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRun {
    pub run_id: String,
    pub graph_id: String,
    pub status: RunStatus,
    pub steps: Vec<TimelineStep>,
}

/// Checks node and edge identity, references, reachability, and cycles.
pub fn validate_graph(graph: &WorkflowGraph) -> Vec<ValidationIssue> {
    if graph.nodes.is_empty() {
        return vec![ValidationIssue {
            code: "empty".to_owned(),
            node_ids: Vec::new(),
        }];
    }

    let mut issues = Vec::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in &graph.nodes {
        if node.id.trim().is_empty() {
            issues.push(ValidationIssue {
                code: "invalid_node_id".to_owned(),
                node_ids: Vec::new(),
            });
        } else if adj.insert(node.id.as_str(), Vec::new()).is_some() {
            issues.push(ValidationIssue {
                code: "duplicate_node".to_owned(),
                node_ids: vec![node.id.clone()],
            });
        }
    }

    let entry = graph.entry_node_id.as_str();
    if !adj.contains_key(entry) {
        issues.push(ValidationIssue {
            code: "missing_entry".to_owned(),
            node_ids: vec![graph.entry_node_id.clone()],
        });
    }
    let mut seen = BTreeSet::new();
    for edge in &graph.edges {
        let from = edge.from.as_str();
        let to = edge.to.as_str();
        let missing_target = !adj.contains_key(to);
        let targets = adj.get_mut(from);
        if targets.is_none() {
            issues.push(ValidationIssue {
                code: "missing_source".to_owned(),
                node_ids: vec![edge.from.clone(), edge.to.clone()],
            });
        }
        if missing_target {
            issues.push(ValidationIssue {
                code: "missing_target".to_owned(),
                node_ids: vec![edge.from.clone(), edge.to.clone()],
            });
        } else if let Some(targets) = targets {
            if seen.insert((from, to)) {
                targets.push(to);
            } else {
                issues.push(ValidationIssue {
                    code: "duplicate_edge".to_owned(),
                    node_ids: vec![edge.from.clone(), edge.to.clone()],
                });
            }
        }
    }

    // Reachability and cycle reports require unambiguous node identities.
    if !issues.is_empty() {
        return issues;
    }

    let mut reachable = BTreeSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(entry);
    while let Some(curr) = queue.pop_front() {
        if !reachable.insert(curr) {
            continue;
        }
        if let Some(neighbors) = adj.get(curr) {
            for &next in neighbors {
                if !reachable.contains(next) {
                    queue.push_back(next);
                }
            }
        }
    }
    let unreachable: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| !reachable.contains(n.id.as_str()))
        .map(|n| n.id.clone())
        .collect();
    if !unreachable.is_empty() {
        issues.push(ValidationIssue {
            code: "unreachable".to_owned(),
            node_ids: unreachable,
        });
    }

    // 3-color DFS cycle detection.
    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut cycle_nodes = BTreeSet::new();

    fn dfs<'a>(
        id: &'a str,
        adj: &BTreeMap<&'a str, Vec<&'a str>>,
        state: &mut BTreeMap<&'a str, u8>,
        stack: &mut Vec<&'a str>,
        cycle_nodes: &mut BTreeSet<String>,
    ) {
        state.insert(id, 1);
        stack.push(id);
        if let Some(neighbors) = adj.get(id) {
            for &next in neighbors {
                match state.get(next).copied().unwrap_or(0) {
                    1 => {
                        if let Some(pos) = stack.iter().position(|&item| item == next) {
                            for &member in &stack[pos..] {
                                cycle_nodes.insert(member.to_owned());
                            }
                        }
                    }
                    0 => dfs(next, adj, state, stack, cycle_nodes),
                    _ => {}
                }
            }
        }
        stack.pop();
        state.insert(id, 2);
    }

    for node in &graph.nodes {
        if state.get(node.id.as_str()).copied().unwrap_or(0) == 0 {
            dfs(
                node.id.as_str(),
                &adj,
                &mut state,
                &mut stack,
                &mut cycle_nodes,
            );
        }
    }
    if !cycle_nodes.is_empty() {
        issues.push(ValidationIssue {
            code: "cycle".to_owned(),
            node_ids: cycle_nodes.into_iter().collect(),
        });
    }

    issues
}

/// In-memory server state for `rox.graph-studio`.
#[derive(Default)]
pub struct GraphStudio {
    graphs: BTreeMap<String, WorkflowGraph>,
    runs: BTreeMap<String, WorkflowRun>,
    run_counter: u64,
}

impl GraphStudio {
    pub const HANDLERS: &'static [&'static str] = HANDLERS;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_graph(&mut self, graph: WorkflowGraph) {
        self.graphs.insert(graph.id.clone(), graph);
    }

    pub fn tool_list(&self, input: &Value) -> Result<Value, PackageError> {
        let status_filter = input.get("status").and_then(Value::as_str).unwrap_or("all");
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .min(50) as usize;

        let mut items = Vec::new();
        for graph in self.graphs.values() {
            let issues = validate_graph(graph);
            let valid = issues.is_empty();
            let state_label = if valid { "valid" } else { "invalid" };
            if status_filter != "all" && status_filter != "draft" && status_filter != state_label {
                continue;
            }
            items.push(json!({
                "id": graph.id,
                "name": graph.name,
                "nodeCount": graph.nodes.len(),
                "edgeCount": graph.edges.len(),
                "valid": valid,
                "issues": issues,
            }));
            if items.len() >= limit {
                break;
            }
        }
        Ok(json!({ "graphs": items }))
    }

    pub fn tool_run(&mut self, input: &Value) -> Result<Value, PackageError> {
        let graph_id = input
            .get("graphId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing graphId"))?;
        let graph = self
            .graphs
            .get(graph_id)
            .ok_or_else(|| PackageError::new("not_found", "workflow graph not found"))?;
        let issues = validate_graph(graph);
        if !issues.is_empty() {
            return Err(PackageError::new(
                "invalid_input",
                format!("graph validation failed with {} issue(s)", issues.len()),
            ));
        }

        self.run_counter += 1;
        let run_id = format!("run-{}", self.run_counter);
        let mut waiting = false;
        let steps: Vec<TimelineStep> = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| {
                let status = if node.kind == WorkflowNodeKind::Approval {
                    waiting = true;
                    RunStatus::Waiting
                } else if idx == 0 {
                    RunStatus::Done
                } else {
                    RunStatus::Running
                };
                TimelineStep {
                    node_id: node.id.clone(),
                    label: node.label.clone(),
                    status,
                }
            })
            .collect();
        let run = WorkflowRun {
            run_id: run_id.clone(),
            graph_id: graph.id.clone(),
            status: if waiting {
                RunStatus::Waiting
            } else {
                RunStatus::Running
            },
            steps,
        };
        let payload =
            serde_json::to_value(&run).map_err(|e| PackageError::new("internal", e.to_string()))?;
        self.runs.insert(run_id, run);
        Ok(payload)
    }

    pub fn tool_status(&self, input: &Value) -> Result<Value, PackageError> {
        let run_id = input
            .get("runId")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| PackageError::new("invalid_input", "missing runId"))?;
        let run = self
            .runs
            .get(run_id)
            .ok_or_else(|| PackageError::new("not_found", "workflow run not found"))?;
        serde_json::to_value(run).map_err(|e| PackageError::new("internal", e.to_string()))
    }
}
