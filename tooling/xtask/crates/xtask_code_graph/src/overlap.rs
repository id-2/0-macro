//! Finds where branches that are open at the same time touch the same things.

use std::collections::{BTreeMap, BTreeSet};

use rootcause::Report;
use serde::Serialize;

use crate::change::{self, Side};
use crate::data;
use crate::extract;
use crate::facts::{SymbolKind, TableAction};
use crate::graph::{Confidence, EdgeKind, Graph, NodeId, NodeKind};
use crate::link::Linked;
use crate::repo::{FileChange, Repo};
use crate::rules::Rules;
use crate::sql;
use crate::walk;

#[cfg(test)]
mod test;

/// What one branch changes since it left the base.
pub struct Branch {
    pub name: String,
    pub commit: String,
    pub merge_base: String,
    pub files: BTreeSet<String>,
    /// The branch merged into the base, as a commit of its own.
    merged: String,
    /// Files that already conflict with the base.
    pub base_conflicts: BTreeSet<String>,
    /// `path#symbol` ids and the first changed line.
    pub symbols: BTreeMap<String, u32>,
    pub nodes: BTreeSet<NodeId>,
    /// Tables that changed code or migrations write, alter or delete from.
    pub tables: BTreeMap<String, BTreeSet<String>>,
    created_tables: BTreeSet<String>,
    /// Added migrations by version.
    pub migrations: BTreeMap<String, String>,
    /// Extension and capability pairs that are new.
    pub permissions: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Overlap {
    pub left: String,
    pub right: String,
    /// Files git cannot merge by itself.
    pub conflicts: Vec<String>,
    pub same_symbols: Vec<String>,
    pub same_files: Vec<String>,
    /// Code of one branch that uses code the other one changes.
    pub dependencies: Vec<String>,
    pub same_tables: Vec<String>,
    pub migrations: Vec<String>,
    pub same_permissions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct OverlapReport {
    pub base: String,
    pub branches: Vec<BranchSummary>,
    pub overlaps: Vec<Overlap>,
    pub late_migrations: Vec<String>,
    pub unknown: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct BranchSummary {
    pub name: String,
    pub commit: String,
    pub merge_base: String,
    pub files: usize,
    pub symbols: usize,
    pub base_conflicts: BTreeSet<String>,
}

impl Overlap {
    pub fn is_empty(&self) -> bool {
        self.conflicts.is_empty()
            && self.same_symbols.is_empty()
            && self.same_files.is_empty()
            && self.dependencies.is_empty()
            && self.same_tables.is_empty()
            && self.migrations.is_empty()
            && self.same_permissions.is_empty()
    }
}

pub fn read_branch(
    repo: &Repo,
    rules: &Rules,
    base: &Linked,
    base_commit: &str,
    name: &str,
) -> Result<Branch, Report> {
    let commit = repo.resolve(name)?;
    let merge_base = repo.merge_base(base_commit, &commit)?;
    let changes = repo.changes(&merge_base, &commit)?;
    let merge = repo.merge(base_commit, &commit)?;
    let mut branch = Branch {
        name: name.to_string(),
        merge_base: merge_base.clone(),
        files: changes.iter().map(|c| c.path().to_string()).collect(),
        merged: repo.loose_commit(&merge.tree, base_commit)?,
        base_conflicts: merge.conflicts,
        symbols: BTreeMap::new(),
        nodes: BTreeSet::new(),
        tables: BTreeMap::new(),
        created_tables: BTreeSet::new(),
        migrations: BTreeMap::new(),
        permissions: BTreeSet::new(),
        commit,
    };

    let sides = [(Side::New, branch.commit.clone()), (Side::Old, merge_base)];
    for (side, revision) in sides {
        read_side(repo, rules, &mut branch, &changes, side, &revision)?;
    }
    // The scan may take a word of a text for a table.
    branch.tables.retain(|table, _| {
        base.graph.find(&format!("table:{table}")).is_some()
            || branch.created_tables.contains(table)
    });
    branch.nodes = branch
        .symbols
        .keys()
        .filter_map(|id| base.graph.find(id))
        .collect();

    Ok(branch)
}

/// Reads only the changed files, so a branch costs no graph of its own.
fn read_side(
    repo: &Repo,
    rules: &Rules,
    branch: &mut Branch,
    changes: &[FileChange],
    side: Side,
    revision: &str,
) -> Result<(), Report> {
    let paths: BTreeMap<&str, &[(u32, u32)]> = changes
        .iter()
        .filter_map(|c| match side {
            Side::New => Some((c.new_path.as_deref()?, c.new_lines.as_slice())),
            Side::Old => Some((c.old_path.as_deref()?, c.old_lines.as_slice())),
        })
        .collect();
    let blobs: Vec<_> = repo
        .files(revision)?
        .into_iter()
        .filter(|b| paths.contains_key(b.path.as_str()))
        .collect();
    let oids: Vec<String> = blobs.iter().map(|b| b.oid.clone()).collect();
    let texts = repo.read(&oids)?;

    for blob in &blobs {
        let (Some(text), Some(lines)) = (texts.get(&blob.oid), paths.get(blob.path.as_str()))
        else {
            continue;
        };

        if side == Side::New && rules.is_migration(&blob.path) {
            read_migration(branch, &blob.path, text);
        }
        if side == Side::New && blob.path.ends_with("rox-extension.json") {
            let manifest = data::manifest(text).unwrap_or_default();
            let changed: Vec<&str> = text
                .lines()
                .enumerate()
                .filter(|(at, _)| covers(lines, *at as u32 + 1))
                .map(|(_, line)| line)
                .collect();
            branch.permissions.extend(
                manifest
                    .permissions
                    .iter()
                    .filter(|p| {
                        let quoted = format!("\"{}\"", p.capability);
                        changed.iter().any(|line| line.contains(&quoted))
                    })
                    .map(|p| format!("{} {}", manifest.id, p.capability)),
            );
        }
        if extract::language(&blob.path).is_none() {
            continue;
        }

        let facts = extract::extract(&blob.path, text).unwrap_or_default();
        for (start, end) in *lines {
            for line in *start..=*end {
                let found = facts
                    .symbols
                    .iter()
                    .filter(|s| s.start <= line && line <= s.end)
                    .min_by_key(|s| s.end - s.start);
                let Some(symbol) = found else {
                    continue;
                };
                if symbol.kind != SymbolKind::Module {
                    let id = format!("{}#{}", blob.path, symbol.name);
                    branch.symbols.entry(id).or_insert(line);
                }
                for used in symbol
                    .tables
                    .iter()
                    .filter(|t| t.action != TableAction::Reads && !symbol.in_tests)
                {
                    branch
                        .tables
                        .entry(used.table.clone())
                        .or_default()
                        .insert(format!("{}#{}", blob.path, symbol.name));
                }
            }
        }
    }

    Ok(())
}

fn covers(lines: &[(u32, u32)], line: u32) -> bool {
    lines
        .iter()
        .any(|(start, end)| *start <= line && line <= *end)
}

fn read_migration(branch: &mut Branch, path: &str, text: &str) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let version: String = name.chars().take_while(char::is_ascii_digit).collect();
    branch.migrations.insert(version, path.to_string());

    branch.created_tables.extend(sql::created_tables(text));

    for used in sql::table_uses(text, 1) {
        if used.action != TableAction::Reads {
            branch
                .tables
                .entry(used.table)
                .or_default()
                .insert(path.to_string());
        }
    }
}

/// Compares every pair of branches.
pub fn report(
    repo: &Repo,
    base: &Linked,
    base_commit: &str,
    branches: &[Branch],
) -> Result<OverlapReport, Report> {
    let mut overlaps = Vec::new();
    for (at, left) in branches.iter().enumerate() {
        for right in branches.iter().skip(at + 1) {
            let overlap = compare(repo, base, left, right)?;
            if !overlap.is_empty() {
                overlaps.push(overlap);
            }
        }
    }

    Ok(OverlapReport {
        base: base_commit.to_string(),
        branches: branches
            .iter()
            .map(|b| BranchSummary {
                name: b.name.clone(),
                commit: b.commit.clone(),
                merge_base: b.merge_base.clone(),
                files: b.files.len(),
                symbols: b.symbols.len(),
                base_conflicts: b.base_conflicts.clone(),
            })
            .collect(),
        overlaps,
        late_migrations: branches
            .iter()
            .flat_map(|b| late_migrations(base, b))
            .collect(),
        unknown: unknown(branches, &base.graph),
    })
}

fn compare(repo: &Repo, base: &Linked, left: &Branch, right: &Branch) -> Result<Overlap, Report> {
    let shared = |a: &BTreeSet<String>, b: &BTreeSet<String>| -> Vec<String> {
        a.intersection(b).cloned().collect()
    };
    let left_symbols: BTreeSet<String> = left.symbols.keys().cloned().collect();
    let right_symbols: BTreeSet<String> = right.symbols.keys().cloned().collect();

    let mut dependencies = depends(&base.graph, left, right);
    dependencies.extend(depends(&base.graph, right, left));

    let same_tables = left
        .tables
        .iter()
        .filter_map(|(table, ours)| {
            let theirs = right.tables.get(table)?;
            Some(format!("{table}: {} and {}", listed(ours), listed(theirs)))
        })
        .collect();

    // Both branches are merged into the base first. Compared as they are, two
    // branches of different age also conflict where only the base moved on.
    let conflicts = repo
        .merge(&left.merged, &right.merged)?
        .conflicts
        .into_iter()
        .filter(|path| !left.base_conflicts.contains(path) && !right.base_conflicts.contains(path))
        .collect();

    Ok(Overlap {
        left: left.name.clone(),
        right: right.name.clone(),
        conflicts,
        same_symbols: shared(&left_symbols, &right_symbols),
        same_files: shared(&left.files, &right.files),
        dependencies,
        same_tables,
        migrations: migration_order(left, right),
        same_permissions: shared(&left.permissions, &right.permissions),
    })
}

fn listed(places: &BTreeSet<String>) -> String {
    let first = places.first().map(String::as_str).unwrap_or_default();
    match places.len() {
        0 | 1 => first.to_string(),
        more => format!("{first} and {} more", more - 1),
    }
}

/// Edges of the base graph from code of one branch to code of the other.
fn depends(graph: &Graph, user: &Branch, changed: &Branch) -> Vec<String> {
    user.nodes
        .iter()
        .filter(|n| !changed.nodes.contains(n))
        .flat_map(|node| graph.outgoing(*node))
        .filter(|e| changed.nodes.contains(&e.to) && !user.nodes.contains(&e.to))
        .filter(|e| e.confidence < Confidence::Ambiguous && e.kind != EdgeKind::MemberOf)
        .filter(|e| {
            // A test that uses changed code is expected, not a clash.
            graph
                .nodes
                .get(e.from)
                .is_some_and(|n| !n.in_tests && n.kind != NodeKind::Test)
        })
        .map(|e| {
            format!(
                "{} uses {}: {}",
                user.name,
                changed.name,
                walk::describe(graph, e)
            )
        })
        .collect()
}

/// Migrations run in the order of their versions, on every database.
fn migration_order(left: &Branch, right: &Branch) -> Vec<String> {
    let mut notes = Vec::new();

    for (version, path) in &left.migrations {
        if let Some(other) = right.migrations.get(version)
            && other != path
        {
            notes.push(format!("both use version {version}: {path} and {other}"));
        }
    }
    let (Some((left_last, _)), Some((right_first, right_path))) = (
        left.migrations.last_key_value(),
        right.migrations.first_key_value(),
    ) else {
        return notes;
    };
    let (Some((left_first, left_path)), Some((right_last, _))) = (
        left.migrations.first_key_value(),
        right.migrations.last_key_value(),
    ) else {
        return notes;
    };

    if left_last > right_first && left_path != right_path {
        notes.push(format!(
            "{} must be merged before {}, or {right_path} runs after a newer version",
            right.name, left.name
        ));
    }
    if right_last > left_first && left_path != right_path {
        notes.push(format!(
            "{} must be merged before {}, or {left_path} runs after a newer version",
            left.name, right.name
        ));
    }

    notes
}

/// Migrations older than the newest one of the base.
fn late_migrations(base: &Linked, branch: &Branch) -> Vec<String> {
    let newest = base
        .graph
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Migration)
        .map(|n| (directory(n.file.as_deref().unwrap_or_default()), &n.label))
        .fold(
            BTreeMap::new(),
            |mut newest: BTreeMap<&str, &str>, (dir, name)| {
                let entry = newest.entry(dir).or_insert(name);
                if name.as_str() > *entry {
                    *entry = name;
                }
                newest
            },
        );

    branch
        .migrations
        .values()
        .filter_map(|path| {
            let name = path.rsplit('/').next()?;
            let last = newest.get(directory(path))?;
            (name < *last)
                .then(|| format!("{}: {path} is older than {last} of the base", branch.name))
        })
        .collect()
}

fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// What the comparison leaves out.
fn unknown(branches: &[Branch], base: &Graph) -> Vec<String> {
    let files = change::by_file(base);

    branches
        .iter()
        .filter_map(|branch| {
            let new = branch
                .symbols
                .keys()
                .filter(|id| base.find(id).is_none())
                .count();
            let unread = branch
                .files
                .iter()
                .filter(|f| extract::language(f).is_none() && !files.contains_key(f.as_str()))
                .count();
            (new + unread > 0).then(|| {
                format!(
                    "{}: {new} new items are not in the base graph, so only their files, tables and permissions are compared; {unread} changed files hold no code",
                    branch.name
                )
            })
        })
        .collect()
}
