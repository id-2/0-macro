//! Finds where branches that are open at the same time touch the same things.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rootcause::Report;
use serde::Serialize;

use crate::change::{self, Side};
use crate::data;
use crate::extract::{self, Language};
use crate::facts::{FileFacts, Symbol, SymbolKind, TableAction};
use crate::graph::{Confidence, EdgeKind, Graph, Node, NodeId, NodeKind};
use crate::link::Linked;
use crate::link::rust::is_common_method;
use crate::repo::{FileChange, Repo};
use crate::rules::Rules;
use crate::sql;
use crate::walk;

#[cfg(test)]
mod test;

/// A name shared by more items than this says nothing about the one meant.
const MAX_NAMESAKES: usize = 4;

/// Items of the base by language and the last part of their name.
type Namesakes<'g> = HashMap<(Language, &'g str), usize>;
/// Places by table.
type Tables = BTreeMap<String, BTreeSet<String>>;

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
    pub tables: Tables,
    /// Tables that changed code only reads.
    reads: Tables,
    /// Tables that added migrations alter or drop.
    reshaped: Tables,
    created_tables: BTreeSet<String>,
    /// Names that changed code uses now and did not before, as written, by
    /// symbol id.
    new_names: BTreeMap<String, BTreeSet<String>>,
    /// Changed files that do not parse, so nothing in them is compared.
    unread: BTreeSet<String>,
    /// Added migrations by directory and version.
    pub migrations: BTreeMap<(String, String), String>,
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
    /// Code of one branch that newly names something the other one changes.
    /// Matched by name alone, because the base graph has no such edge.
    pub possible_dependencies: Vec<String>,
    pub same_tables: Vec<String>,
    /// Tables one branch alters or drops and the other one reads.
    pub read_tables: Vec<String>,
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
            && self.possible_dependencies.is_empty()
            && self.same_tables.is_empty()
            && self.read_tables.is_empty()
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
        // Both names of a renamed file: another branch may still edit the old one.
        files: changes
            .iter()
            .flat_map(|c| [&c.old_path, &c.new_path])
            .flatten()
            .cloned()
            .collect(),
        merged: repo.loose_commit(&merge.tree, base_commit)?,
        base_conflicts: merge.conflicts,
        symbols: BTreeMap::new(),
        nodes: BTreeSet::new(),
        tables: BTreeMap::new(),
        reads: BTreeMap::new(),
        reshaped: BTreeMap::new(),
        created_tables: BTreeSet::new(),
        new_names: BTreeMap::new(),
        unread: BTreeSet::new(),
        migrations: BTreeMap::new(),
        permissions: BTreeSet::new(),
        commit,
    };

    let sides = [(Side::New, branch.commit.clone()), (Side::Old, merge_base)];
    for (side, revision) in sides {
        read_side(repo, rules, &mut branch, &changes, side, &revision)?;
    }
    // The scan may take a word of a text for a table.
    let is_table = |table: &String| {
        base.graph.find(&format!("table:{table}")).is_some()
            || branch.created_tables.contains(table)
    };
    branch.tables.retain(|table, _| is_table(table));
    branch.reads.retain(|table, _| is_table(table));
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
    let paths: BTreeMap<&str, &FileChange> = changes
        .iter()
        .filter_map(|c| {
            let path = match side {
                Side::New => c.new_path.as_deref()?,
                Side::Old => c.old_path.as_deref()?,
            };
            Some((path, c))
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
        let (Some(text), Some(change)) = (texts.get(&blob.oid), paths.get(blob.path.as_str()))
        else {
            continue;
        };
        let is_move = change.new_path.is_some() && change.new_path.as_ref() != Some(&blob.path);
        let whole = [(1, text.lines().count() as u32)];
        let lines = match side {
            Side::New => change.new_lines.as_slice(),
            // Everything in a file that moved away breaks who uses it.
            Side::Old if is_move => &whole,
            Side::Old => change.old_lines.as_slice(),
        };

        if side == Side::New && rules.is_migration(&blob.path) {
            read_migration(branch, &blob.path, text);
        }
        if side == Side::New && blob.path.ends_with("rox-extension.json") {
            let manifest = data::manifest(text).unwrap_or_else(|| {
                branch.unread.insert(blob.path.clone());
                data::Manifest::default()
            });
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

        let Some(facts) = extract::extract(&blob.path, text) else {
            branch.unread.insert(blob.path.clone());
            continue;
        };
        if facts.syntax_errors > 0 && side == Side::New {
            branch.unread.insert(blob.path.clone());
        }
        read_symbols(branch, &blob.path, &facts, lines, side);
        if side == Side::Old {
            // Names the item had before are in the base graph already.
            let path = change.new_path.as_ref().unwrap_or(&blob.path);
            for symbol in &facts.symbols {
                let id = format!("{path}#{}", symbol.name);
                if let Some(new) = branch.new_names.get_mut(&id) {
                    let old = names_in(symbol);
                    new.retain(|name| !old.contains(name));
                }
            }
        }
    }

    Ok(())
}

/// Every name a symbol calls or uses, as written.
fn names_in(symbol: &Symbol) -> BTreeSet<String> {
    let calls = symbol.calls.iter().map(|c| match &c.receiver {
        Some(receiver) => format!("{receiver}.{}", c.name),
        None => c.name.clone(),
    });
    let uses = symbol.uses.iter().map(|u| u.name.clone());
    calls.chain(uses).collect()
}

fn last_part(name: &str) -> &str {
    name.rsplit([':', '.']).next().unwrap_or(name)
}

/// `Type::new` of a path. An everyday name says something only with its type.
fn with_owner(path: &str) -> Option<&str> {
    let (rest, _) = path.rsplit_once("::")?;
    let start = rest.rfind("::").map_or(0, |at| at + 2);
    path.get(start..)
}

fn read_symbols(
    branch: &mut Branch,
    path: &str,
    facts: &FileFacts,
    lines: &[(u32, u32)],
    side: Side,
) {
    // Two `impl` blocks may hold methods of one name, so the line counts too.
    let mut touched: BTreeMap<(&str, u32), (&Symbol, u32)> = BTreeMap::new();
    for line in lines.iter().flat_map(|(start, end)| *start..=*end) {
        let found = facts
            .symbols
            .iter()
            .filter(|s| s.start <= line && line <= s.end)
            .min_by_key(|s| s.end - s.start);
        if let Some(symbol) = found {
            touched
                .entry((&symbol.name, symbol.start))
                .or_insert((symbol, line));
        }
    }

    for (symbol, line) in touched.into_values() {
        let id = format!("{path}#{}", symbol.name);
        if symbol.kind != SymbolKind::Module {
            branch.symbols.entry(id.clone()).or_insert(line);
        }
        if symbol.in_tests {
            continue;
        }

        if side == Side::New {
            branch
                .new_names
                .entry(id.clone())
                .or_default()
                .extend(names_in(symbol));
        }
        for used in &symbol.tables {
            let tables = if used.action == TableAction::Reads {
                &mut branch.reads
            } else {
                &mut branch.tables
            };
            tables
                .entry(used.table.clone())
                .or_default()
                .insert(id.clone());
        }
    }
}

fn covers(lines: &[(u32, u32)], line: u32) -> bool {
    lines
        .iter()
        .any(|(start, end)| *start <= line && line <= *end)
}

fn read_migration(branch: &mut Branch, path: &str, text: &str) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let version: String = name.chars().take_while(char::is_ascii_digit).collect();
    branch
        .migrations
        .insert((directory(path).to_string(), version), path.to_string());

    branch.created_tables.extend(sql::created_tables(text));

    for used in sql::table_uses(text, 1) {
        if matches!(
            used.action,
            TableAction::AltersTable | TableAction::DropsTable
        ) {
            branch
                .reshaped
                .entry(used.table.clone())
                .or_default()
                .insert(path.to_string());
        }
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
    let namesakes = namesakes(&base.graph);
    let mut overlaps = Vec::new();
    for (at, left) in branches.iter().enumerate() {
        for right in branches.iter().skip(at + 1) {
            let overlap = compare(repo, base, &namesakes, left, right)?;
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

fn compare(
    repo: &Repo,
    base: &Linked,
    namesakes: &Namesakes,
    left: &Branch,
    right: &Branch,
) -> Result<Overlap, Report> {
    let shared = |a: &BTreeSet<String>, b: &BTreeSet<String>| -> Vec<String> {
        a.intersection(b).cloned().collect()
    };
    let left_symbols: BTreeSet<String> = left.symbols.keys().cloned().collect();
    let right_symbols: BTreeSet<String> = right.symbols.keys().cloned().collect();

    let mut dependencies = depends(&base.graph, left, right);
    dependencies.extend(depends(&base.graph, right, left));

    let mut possible_dependencies = may_depend(&base.graph, namesakes, left, right);
    possible_dependencies.extend(may_depend(&base.graph, namesakes, right, left));
    let mut read_tables = reads_reshaped(left, right);
    read_tables.extend(reads_reshaped(right, left));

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
        possible_dependencies,
        same_tables,
        read_tables,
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

fn namesakes(graph: &Graph) -> Namesakes<'_> {
    let mut counts = HashMap::new();
    for node in graph.nodes.iter().filter(|n| is_item(n)) {
        if let Some(language) = node.file.as_deref().and_then(extract::language) {
            *counts
                .entry((language, last_part(&node.label)))
                .or_default() += 1;
        }
    }

    counts
}

fn is_item(node: &Node) -> bool {
    !node.in_tests
        && matches!(
            node.kind,
            NodeKind::Function | NodeKind::TraitMethod | NodeKind::Type | NodeKind::Value
        )
}

/// Names one branch adds that mean an item the other one changes.
fn may_depend(
    graph: &Graph,
    namesakes: &Namesakes,
    user: &Branch,
    changed: &Branch,
) -> Vec<String> {
    let mut targets: HashMap<(Language, &str), Vec<&str>> = HashMap::new();
    for node in changed
        .nodes
        .iter()
        .filter(|n| !user.nodes.contains(n))
        .filter_map(|n| graph.nodes.get(*n))
        .filter(|n| is_item(n))
    {
        let name = last_part(&node.label);
        let Some(language) = node.file.as_deref().and_then(extract::language) else {
            continue;
        };
        let is_rare = namesakes
            .get(&(language, name))
            .is_some_and(|count| *count <= MAX_NAMESAKES);
        let key = if is_common_method(name) {
            with_owner(&node.label)
        } else {
            is_rare.then_some(name)
        };
        if let Some(key) = key {
            targets.entry((language, key)).or_default().push(&node.id);
        }
    }

    let mut found = BTreeSet::new();
    for (id, names) in &user.new_names {
        let path = id.split_once('#').map_or(id.as_str(), |(path, _)| path);
        let Some(language) = extract::language(path) else {
            continue;
        };
        for name in names {
            let last = last_part(name);
            let key = if is_common_method(last) {
                with_owner(name).unwrap_or(last)
            } else {
                last
            };
            for target in targets.get(&(language, key)).into_iter().flatten() {
                found.insert(format!(
                    "{} may use {}: {id} now names {name}, as in {target}",
                    user.name, changed.name
                ));
            }
        }
    }

    found.into_iter().collect()
}

fn reads_reshaped(reader: &Branch, changed: &Branch) -> Vec<String> {
    changed
        .reshaped
        .iter()
        .filter_map(|(table, migrations)| {
            let readers = reader.reads.get(table)?;
            Some(format!(
                "{table}: {} changes it and {} reads it",
                listed(migrations),
                listed(readers)
            ))
        })
        .collect()
}

/// Migrations of one database run in the order of their versions.
fn migration_order(left: &Branch, right: &Branch) -> Vec<String> {
    let mut notes = Vec::new();

    for (version, path) in &left.migrations {
        if let Some(other) = right.migrations.get(version)
            && other != path
        {
            let (_, number) = version;
            notes.push(format!("both use version {number}: {path} and {other}"));
        }
    }

    let directories: BTreeSet<&String> = left.migrations.keys().map(|(dir, _)| dir).collect();
    for dir in directories {
        let (Some((left_first, left_path, left_last)), Some((right_first, right_path, right_last))) =
            (versions(left, dir), versions(right, dir))
        else {
            continue;
        };
        if left_path == right_path {
            continue;
        }

        if left_last > right_first {
            notes.push(format!(
                "{} must be merged before {}, or {right_path} runs after a newer version",
                right.name, left.name
            ));
        }
        if right_last > left_first {
            notes.push(format!(
                "{} must be merged before {}, or {left_path} runs after a newer version",
                left.name, right.name
            ));
        }
    }

    notes
}

/// The first version a branch adds to a directory, its file and the last one.
fn versions<'b>(branch: &'b Branch, dir: &str) -> Option<(&'b str, &'b str, &'b str)> {
    let mut added = branch
        .migrations
        .iter()
        .filter(|((own, _), _)| own == dir)
        .map(|((_, version), path)| (version.as_str(), path.as_str()));
    let (first, path) = added.next()?;
    let last = added.next_back().map_or(first, |(version, _)| version);

    Some((first, path, last))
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

    let everyday = branches.iter().filter_map(|branch| {
        let count = branch
            .new_names
            .values()
            .flatten()
            .filter(|name| is_common_method(last_part(name)) && with_owner(name).is_none())
            .count();
        (count > 0).then(|| {
            format!(
                "{}: {count} added calls have an everyday name such as `get` and are not matched",
                branch.name
            )
        })
    });
    let not_parsed = branches.iter().flat_map(|branch| {
        branch
            .unread
            .iter()
            .map(|path| format!("{}: {path} does not parse in full", branch.name))
    });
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
                    "{}: {new} new items are not in the base graph, so what they use is matched by name only; {unread} changed files hold no code",
                    branch.name
                )
            })
        })
        .chain(everyday)
        .chain(not_parsed)
        .collect()
}
