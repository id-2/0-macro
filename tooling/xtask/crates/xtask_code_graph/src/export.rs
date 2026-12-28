//! Writes the graph in one order, so equal inputs give equal bytes.

use std::fs;
use std::path::Path;

use rootcause::{Report, prelude::ResultExt};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::graph::{Graph, NodeId};
use crate::link::{GapKind, Linked};
use crate::rules;
use crate::snapshot::Snapshot;

#[cfg(test)]
mod test;

const GRAPH_FILE: &str = "graph.jsonl";
const MANIFEST_FILE: &str = "manifest.json";

#[derive(Serialize)]
#[serde(tag = "record", rename_all = "snake_case")]
enum Record<'g> {
    Node(&'g crate::graph::Node),
    Edge {
        from: &'g str,
        to: &'g str,
        kind: &'g str,
        confidence: &'g str,
        origin: &'g str,
        evidence: String,
    },
    Gap {
        node: &'g str,
        kind: GapKind,
        line: u32,
        text: &'g str,
    },
}

/// What was built from what. It holds no time, so two builds compare equal.
#[derive(Debug, PartialEq, Serialize)]
pub struct BuildManifest {
    pub commit: String,
    pub rules_sha256: String,
    pub tool_version: &'static str,
    pub nodes: usize,
    pub edges: usize,
    pub gaps: usize,
    pub graph_sha256: String,
}

pub fn write(snapshot: &Snapshot, linked: &Linked, out: &Path) -> Result<BuildManifest, Report> {
    let text = lines(linked)?;
    let manifest = BuildManifest {
        commit: snapshot.commit.clone(),
        rules_sha256: sha256(rules::SOURCE),
        tool_version: env!("CARGO_PKG_VERSION"),
        nodes: linked.graph.nodes.len(),
        edges: linked.graph.edges.len(),
        gaps: linked.gaps.len(),
        graph_sha256: sha256(&text),
    };

    fs::create_dir_all(out).context("could not create the output directory")?;
    fs::write(out.join(GRAPH_FILE), text).context("could not write the graph")?;
    fs::write(
        out.join(MANIFEST_FILE),
        serde_json::to_string_pretty(&manifest)? + "\n",
    )
    .context("could not write the manifest")?;

    Ok(manifest)
}

fn sha256(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One JSON object per line: nodes, then edges, then gaps, each sorted.
pub fn lines(linked: &Linked) -> Result<String, Report> {
    let graph = &linked.graph;
    let mut nodes: Vec<_> = graph.nodes.iter().collect();
    nodes.sort_by(|a, b| a.id.cmp(&b.id));

    let mut text = String::new();
    for node in nodes {
        push(&mut text, &Record::Node(node))?;
    }

    let mut edges: Vec<_> = graph
        .edges
        .iter()
        .map(|edge| {
            (
                id(graph, edge.from),
                id(graph, edge.to),
                edge.kind,
                edge.confidence,
                edge.origin,
                graph.evidence(edge),
            )
        })
        .collect();
    edges.sort();
    for (from, to, kind, confidence, origin, evidence) in edges {
        push(
            &mut text,
            &Record::Edge {
                from,
                to,
                kind: kind.as_ref(),
                confidence: confidence.as_ref(),
                origin: origin.as_ref(),
                evidence,
            },
        )?;
    }

    let mut gaps: Vec<_> = linked
        .gaps
        .iter()
        .map(|gap| (id(graph, gap.node), gap.kind, gap.line, gap.text.as_str()))
        .collect();
    gaps.sort();
    for (node, kind, line, gap) in gaps {
        push(
            &mut text,
            &Record::Gap {
                node,
                kind,
                line,
                text: gap,
            },
        )?;
    }

    Ok(text)
}

fn id(graph: &Graph, node: NodeId) -> &str {
    graph.nodes.get(node).map_or("", |n| n.id.as_str())
}

fn push(text: &mut String, record: &Record) -> Result<(), Report> {
    text.push_str(&serde_json::to_string(record)?);
    text.push('\n');
    Ok(())
}
