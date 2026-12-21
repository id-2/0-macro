use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.branch-graph";
pub const VERSION: &str = "0.1.0";
pub const HANDLERS: &[&str] = &["toolInspect"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphError {
    pub code: &'static str,
    pub detail: String,
}

impl GraphError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for GraphError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefBadge {
    pub name: String,
    pub is_remote: bool,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInput {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub message: String,
    pub refs: Vec<RefBadge>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DagNode {
    pub sha: String,
    pub row: usize,
    pub lane: usize,
    pub is_merge: bool,
    pub in_cycle: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DagEdge {
    pub from: String,
    pub to: String,
    pub from_row: usize,
    pub to_row: usize,
    pub from_lane: usize,
    pub to_lane: usize,
    pub is_back_edge: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DagLayout {
    pub nodes: Vec<DagNode>,
    pub edges: Vec<DagEdge>,
    pub lane_count: usize,
    pub has_cycle: bool,
    pub cycle_commits: Vec<String>,
}

pub fn validate_sha(sha: &str) -> Result<(), GraphError> {
    let valid = !sha.is_empty()
        && sha.len() <= 64
        && sha.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !valid {
        return Err(GraphError::new("invalid_input", "invalid commit sha"));
    }
    Ok(())
}

/// Deterministic topological lane layout handling branches, merges, roots,
/// orphan parents, and cycles without non-termination.
pub fn layout_commit_dag(input: &[CommitInput], max_commits: usize) -> DagLayout {
    let limit = max_commits.clamp(1, 200);
    let mut seen = BTreeSet::new();
    let mut commits: Vec<&CommitInput> = Vec::new();
    for commit in input {
        if seen.insert(commit.sha.clone()) {
            commits.push(commit);
            if commits.len() >= limit {
                break;
            }
        }
    }

    let by_sha: BTreeMap<&str, &CommitInput> =
        commits.iter().map(|c| (c.sha.as_str(), *c)).collect();
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut parents_in_graph: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for c in &commits {
        in_degree.entry(c.sha.as_str()).or_insert(0);
        parents_in_graph.insert(c.sha.as_str(), Vec::new());
    }
    for c in &commits {
        for p in &c.parents {
            if by_sha.contains_key(p.as_str()) {
                *in_degree.entry(p.as_str()).or_insert(0) += 1;
                parents_in_graph
                    .get_mut(c.sha.as_str())
                    .expect("exists")
                    .push(p.as_str());
            }
        }
    }

    let mut queue = VecDeque::new();
    for c in &commits {
        if in_degree.get(c.sha.as_str()).copied().unwrap_or(0) == 0 {
            queue.push_back(c.sha.as_str());
        }
    }

    let mut ordered: Vec<&CommitInput> = Vec::new();
    let mut placed: BTreeSet<&str> = BTreeSet::new();
    while let Some(sha) = queue.pop_front() {
        if !placed.insert(sha) {
            continue;
        }
        ordered.push(by_sha[sha]);
        if let Some(parents) = parents_in_graph.get(sha) {
            for &parent_sha in parents {
                let entry = in_degree.entry(parent_sha).or_insert(0);
                if *entry > 0 {
                    *entry -= 1;
                }
                if *entry == 0 {
                    queue.push_back(parent_sha);
                }
            }
        }
    }

    let mut cycle_commits = Vec::new();
    let mut cycle_set: BTreeSet<&str> = BTreeSet::new();
    if ordered.len() < commits.len() {
        for c in &commits {
            if placed.insert(c.sha.as_str()) {
                cycle_set.insert(c.sha.as_str());
                cycle_commits.push(c.sha.clone());
                ordered.push(*c);
            }
        }
    }

    let row_of: BTreeMap<&str, usize> = ordered
        .iter()
        .enumerate()
        .map(|(row, c)| (c.sha.as_str(), row))
        .collect();

    let mut active_lanes: Vec<Option<&str>> = Vec::new();
    let mut lane_of: BTreeMap<&str, usize> = BTreeMap::new();
    let mut nodes = Vec::with_capacity(ordered.len());

    for (row, commit) in ordered.iter().enumerate() {
        let sha = commit.sha.as_str();
        let lane = if let Some(existing) = active_lanes.iter().position(|slot| *slot == Some(sha))
        {
            existing
        } else if let Some(free) = active_lanes.iter().position(Option::is_none) {
            active_lanes[free] = Some(sha);
            free
        } else {
            active_lanes.push(Some(sha));
            active_lanes.len() - 1
        };
        lane_of.insert(sha, lane);

        for (idx, slot) in active_lanes.iter_mut().enumerate() {
            if idx != lane && *slot == Some(sha) {
                *slot = None;
            }
        }

        let forward_parents: Vec<&str> = commit
            .parents
            .iter()
            .map(String::as_str)
            .filter(|p| row_of.get(p).is_some_and(|&pr| pr > row))
            .collect();

        if forward_parents.is_empty() {
            active_lanes[lane] = None;
        } else {
            active_lanes[lane] = Some(forward_parents[0]);
            for &secondary in &forward_parents[1..] {
                if !active_lanes.contains(&Some(secondary)) {
                    if let Some(free) = active_lanes.iter().position(Option::is_none) {
                        active_lanes[free] = Some(secondary);
                    } else {
                        active_lanes.push(Some(secondary));
                    }
                }
            }
        }

        nodes.push(DagNode {
            sha: commit.sha.clone(),
            row,
            lane,
            is_merge: commit.parents.len() > 1,
            in_cycle: cycle_set.contains(sha),
        });
    }

    let mut edges = Vec::new();
    let mut has_back_edge = false;
    for (row, commit) in ordered.iter().enumerate() {
        let from_lane = lane_of[commit.sha.as_str()];
        for parent_sha in &commit.parents {
            let (Some(&to_row), Some(&to_lane)) = (
                row_of.get(parent_sha.as_str()),
                lane_of.get(parent_sha.as_str()),
            ) else {
                continue;
            };
            let is_back_edge = to_row <= row;
            if is_back_edge {
                has_back_edge = true;
            }
            edges.push(DagEdge {
                from: commit.sha.clone(),
                to: parent_sha.clone(),
                from_row: row,
                to_row,
                from_lane,
                to_lane,
                is_back_edge,
            });
        }
    }

    let lane_count = if nodes.is_empty() {
        0
    } else {
        nodes.iter().map(|n| n.lane).max().unwrap_or(0) + 1
    };

    DagLayout {
        nodes,
        edges,
        lane_count,
        has_cycle: !cycle_commits.is_empty() || has_back_edge,
        cycle_commits,
    }
}

pub trait BranchGraphHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn load_commits(&self, project_id: Option<&str>) -> Result<Vec<CommitInput>, GraphError>;
}

pub struct BranchGraphService;

impl BranchGraphService {
    pub fn handle<H: BranchGraphHost>(
        host: &H,
        handler: &str,
        input: Value,
    ) -> Result<Value, GraphError> {
        match handler {
            "toolInspect" => Self::tool_inspect(host, input),
            other => Err(GraphError::new(
                "unknown_handler",
                format!("unsupported handler {other}"),
            )),
        }
    }

    pub fn tool_inspect<H: BranchGraphHost>(
        host: &H,
        input: Value,
    ) -> Result<Value, GraphError> {
        if !host.has_permission("projects.read") {
            return Err(GraphError::new(
                "permission_denied",
                "projects.read permission is required",
            ));
        }
        let project_id = input.get("projectId").and_then(Value::as_str);
        let branch_filter = input.get("branch").and_then(Value::as_str).unwrap_or("");
        let limit = input
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(60)
            .clamp(1, 200) as usize;
        let commits = host.load_commits(project_id)?;
        for c in &commits {
            validate_sha(&c.sha)?;
        }
        let filtered: Vec<CommitInput> = if branch_filter.is_empty() {
            commits
        } else {
            commits
                .into_iter()
                .filter(|c| c.refs.iter().any(|r| r.name == branch_filter))
                .collect()
        };
        let layout = layout_commit_dag(&filtered, limit);
        Ok(json!({
            "projectId": project_id,
            "layout": layout
        }))
    }
}
