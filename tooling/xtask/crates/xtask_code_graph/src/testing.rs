//! Turns reached test nodes into commands.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::change;
use crate::extract::{self, Language};
use crate::graph::{Confidence, EdgeKind, NodeKind};
use crate::link::rust::module_path;
use crate::link::{self, Linked};
use crate::repo::FileChange;
use crate::snapshot;
use crate::walk::{self, Cost, Direction, Reached};

/// A longer list is no easier to run than the whole package.
const MAX_NAMED_TESTS: usize = 40;

/// Tests found so far, by node id.
pub struct TestRun<'c> {
    changes: &'c [FileChange],
    tests: BTreeMap<String, FoundTest>,
}

struct FoundTest {
    cost: Cost,
    why: Vec<String>,
    /// The path crosses an HTTP request, so the test runs none of the change.
    is_remote: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Selection {
    /// Run these: a path of resolved or uniquely matching names leads to them.
    pub run: Vec<PackageTests>,
    /// Reached only through a name with several possible targets.
    pub maybe: Vec<PackageCount>,
    /// Tests of code that talks to the change over HTTP. They matter when the
    /// request or the answer changed.
    pub remote: Vec<PackageCount>,
    /// Run these whole: the graph cannot pick tests for part of the change.
    pub whole: Vec<WholePackage>,
    /// Changed files the graph does not read and no package's tests cover.
    pub uncovered: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackageTests {
    pub package: String,
    pub command: String,
    pub tests: Vec<SelectedTest>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SelectedTest {
    /// Rust: the name the runner prints. TypeScript: the file.
    pub name: String,
    pub id: String,
    pub confidence: Confidence,
    pub steps: u32,
    pub why: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackageCount {
    pub package: String,
    pub tests: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct WholePackage {
    pub package: String,
    pub command: String,
    pub reasons: BTreeSet<String>,
}

/// How to run a test file.
struct Runner {
    package: String,
    name: String,
    kind: RunnerKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RunnerKind {
    Cargo,
    /// The package's own `test` script.
    Script,
    /// No script; the file imports the library.
    Bun,
    Vitest,
    Browser,
    Unknown,
}

impl<'c> TestRun<'c> {
    pub fn new(changes: &'c [FileChange]) -> Self {
        Self {
            changes,
            tests: BTreeMap::new(),
        }
    }

    /// Adds the tests a walk reached that still exist in `current`.
    pub fn add(&mut self, linked: &Linked, reached: &Reached, current: &Linked) {
        let able = able_packages(linked, self.changes);

        for (node, cost) in reached.nodes() {
            let Some(test) = linked.graph.nodes.get(node) else {
                continue;
            };
            if test.kind != NodeKind::Test || current.graph.find(&test.id).is_none() {
                continue;
            }
            let package = test
                .file
                .as_deref()
                .filter(|file| extract::language(file) == Some(Language::Rust))
                .and_then(|file| nearest(&linked.packages.crates, file));
            if let (Some(able), Some((_, package))) = (&able, package)
                && !able.contains(package)
            {
                continue;
            }

            let is_remote = reached
                .path(node)
                .iter()
                .any(|edge| edge.kind == EdgeKind::Requests);
            let found = FoundTest {
                cost,
                why: reached.explain(node),
                is_remote,
            };
            let is_better = self
                .tests
                .get(&test.id)
                .is_none_or(|known| (is_remote, cost) < (known.is_remote, known.cost));
            if is_better {
                self.tests.insert(test.id.clone(), found);
            }
        }
    }

    pub fn select(self, linked: &Linked, changes: &[FileChange]) -> Selection {
        let mut run: BTreeMap<(String, RunnerKind), Vec<SelectedTest>> = BTreeMap::new();
        let mut maybe: BTreeMap<String, usize> = BTreeMap::new();
        let mut remote: BTreeMap<String, usize> = BTreeMap::new();

        for (id, found) in self.tests {
            let Some(runner) = runner(linked, &id) else {
                continue;
            };
            if found.is_remote {
                *remote.entry(runner.package).or_default() += 1;
                continue;
            }
            if found.cost.confidence == Confidence::Ambiguous {
                *maybe.entry(runner.package).or_default() += 1;
                continue;
            }
            run.entry((runner.package, runner.kind))
                .or_default()
                .push(SelectedTest {
                    name: runner.name,
                    id,
                    confidence: found.cost.confidence,
                    steps: found.cost.steps,
                    why: found.why,
                });
        }

        let (whole, uncovered) = whole_packages(linked, changes);
        Selection {
            run: run
                .into_iter()
                .map(|((package, kind), mut tests)| {
                    tests.sort_by(|a, b| {
                        (a.confidence, a.steps, &a.id).cmp(&(b.confidence, b.steps, &b.id))
                    });
                    PackageTests {
                        command: command(&package, kind, &tests),
                        package,
                        tests,
                    }
                })
                .collect(),
            maybe: counts(maybe),
            remote: counts(remote),
            whole,
            uncovered,
        }
    }
}

fn counts(packages: BTreeMap<String, usize>) -> Vec<PackageCount> {
    packages
        .into_iter()
        .map(|(package, tests)| PackageCount { package, tests })
        .collect()
}

/// Rust packages that compile changed code. A test elsewhere cannot run it, as
/// when a service is tested against a fake of the changed adapter. `None` when
/// a change is outside every package, so nothing can be ruled out.
fn able_packages(linked: &Linked, changes: &[FileChange]) -> Option<BTreeSet<String>> {
    let graph = &linked.graph;
    let mut changed = Vec::new();
    for change in changes {
        let path = change.path();
        let is_read = graph.find(&format!("file:{path}")).is_some();
        match nearest(&linked.packages.crates, path) {
            Some((_, package)) => changed.extend(graph.find(&format!("package:{package}"))),
            None if is_read && extract::language(path).is_none() => return None,
            None => {}
        }
    }

    let reached = walk::reach(graph, changed, Direction::Dependents, |edge| {
        edge.kind == EdgeKind::DependsOn
    });
    Some(
        reached
            .nodes()
            .filter_map(|(node, _)| graph.nodes.get(node))
            .map(|node| node.label.clone())
            .collect(),
    )
}

fn runner(linked: &Linked, id: &str) -> Option<Runner> {
    let node = linked.graph.nodes.get(linked.graph.find(id)?)?;
    let file = node.file.as_deref()?;

    if extract::language(file) == Some(Language::Rust) {
        let (dir, package) = nearest(&linked.packages.crates, file)?;
        let mut name = modules_in_program(linked, dir, file);
        name.push(node.label.clone());

        return Some(Runner {
            package: package.clone(),
            name: name.join("::"),
            kind: RunnerKind::Cargo,
        });
    }

    let (dir, script) = nearest(&linked.packages.scripts, file)
        .map_or(("", None), |(dir, script)| (dir, script.clone()));
    let kind = match linked.packages.test_libraries.get(file).copied() {
        Some(link::PLAYWRIGHT) => RunnerKind::Browser,
        _ if script.is_some() => RunnerKind::Script,
        Some(link::BUN_TEST) => RunnerKind::Bun,
        Some(link::VITEST) => RunnerKind::Vitest,
        _ => RunnerKind::Unknown,
    };
    let name = file
        .strip_prefix(dir)
        .unwrap_or(file)
        .trim_start_matches('/');

    Some(Runner {
        package: dir.to_string(),
        name: name.to_string(),
        kind,
    })
}

/// The modules a runner prints before a test: those inside its program.
fn modules_in_program(linked: &Linked, crate_dir: &str, file: &str) -> Vec<String> {
    let programs = &linked.packages.programs;
    if programs.contains(file) {
        return Vec::new();
    }

    // A program named in the manifest keeps its modules beside it. Directly in
    // `src` and `tests` they belong to the library or are programs themselves.
    let shared = [
        crate_dir.to_string(),
        format!("{crate_dir}/src"),
        format!("{crate_dir}/tests"),
    ];
    let mut at = file;
    while let Some((dir, _)) = at.rsplit_once('/') {
        if shared.iter().any(|known| known == dir) {
            break;
        }
        let holds_program = programs
            .iter()
            .any(|program| program.rsplit_once('/').is_some_and(|(own, _)| own == dir));
        if holds_program {
            return module_path(dir, file);
        }
        at = dir;
    }

    let mut modules = module_path(crate_dir, file);
    // `tests/crm/activity.rs` is module `activity` of the program `crm`, and
    // `src/bin` holds programs in the same way.
    if modules
        .first()
        .is_some_and(|first| first == "tests" || first == "bin")
    {
        modules.drain(..modules.len().min(2));
    }
    modules
}

/// The entry whose directory holds the file most closely.
fn nearest<'m, T>(directories: &'m BTreeMap<String, T>, file: &str) -> Option<(&'m str, &'m T)> {
    let mut directory = file;
    while let Some((parent, _)) = directory.rsplit_once('/') {
        directory = parent;
        if let Some((dir, value)) = directories.get_key_value(directory) {
            return Some((dir, value));
        }
    }

    None
}

fn command(package: &str, kind: RunnerKind, tests: &[SelectedTest]) -> String {
    let names: BTreeSet<&str> = tests.iter().map(|t| t.name.as_str()).collect();
    let is_long = names.len() > MAX_NAMED_TESTS;
    let names = names.into_iter().collect::<Vec<_>>().join(" ");

    match kind {
        RunnerKind::Cargo if is_long => format!("just rust-test -p {package}"),
        RunnerKind::Cargo => format!("just rust-test -p {package} -- --exact {names}"),
        RunnerKind::Script if is_long => format!("(\\cd {package} && bun run test)"),
        RunnerKind::Script => format!("(\\cd {package} && bun run test {names})"),
        RunnerKind::Bun => format!("(\\cd {package} && bun test {names})"),
        RunnerKind::Vitest => format!("(\\cd {package} && bunx vitest run {names})"),
        RunnerKind::Browser => format!("browser tests of {package}: {names}"),
        RunnerKind::Unknown => format!("no test script is known for {package}: {names}"),
    }
}

/// Packages that hold a change the graph sees only in part, and the changed
/// files of that sort that belong to no package.
fn whole_packages(
    linked: &Linked,
    changes: &[FileChange],
) -> (Vec<WholePackage>, BTreeSet<String>) {
    let read = change::by_file(&linked.graph);
    let mut packages: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut uncovered = BTreeSet::new();

    for change in changes {
        let path = change.path();
        let reason = if path.ends_with(".snap") {
            "a snapshot changed"
        } else if path.ends_with("Cargo.toml") || path.ends_with("package.json") {
            "a package manifest changed"
        } else if linked.unreadable.contains(path) {
            "a file did not parse"
        } else if extract::language(path).is_none()
            && !path.ends_with(".md")
            && linked.graph.find(&format!("file:{path}")).is_none()
            && linked.graph.find(&format!("migration:{path}")).is_none()
        {
            "a file the graph does not read changed"
        } else if extract::language(path).is_some()
            && change.new_path.is_some()
            && !read.contains_key(path)
        {
            // A generated client changes with its specification, which is read.
            if snapshot::skip_reason(path) == Some(snapshot::GENERATED) {
                uncovered.insert(format!("generated code changed: {path}"));
                continue;
            }
            "code the graph does not read changed"
        } else {
            continue;
        };

        let reason = format!("{reason}: {path}");
        match nearest_package(linked, path) {
            Some(entry) => {
                packages.entry(entry).or_default().insert(reason);
            }
            None => {
                uncovered.insert(reason);
            }
        }
    }

    let packages = packages
        .into_iter()
        .map(|((package, command), reasons)| WholePackage {
            package,
            command,
            reasons,
        })
        .collect();
    (packages, uncovered)
}

/// The name and the test command of the package that holds a file.
fn nearest_package(linked: &Linked, path: &str) -> Option<(String, String)> {
    let rust = nearest(&linked.packages.crates, path);
    let script = nearest(&linked.packages.scripts, path);

    match (rust, script) {
        (Some((dir, package)), other)
            if other.is_none_or(|(other_dir, _)| other_dir.len() <= dir.len()) =>
        {
            let command = command(package, RunnerKind::Cargo, &[]);
            let command = command.trim_end_matches(" -- --exact ").to_string();
            Some((package.clone(), command))
        }
        (_, Some((dir, Some(_)))) => {
            let command = format!("(\\cd {dir} && bun run test)");
            Some((dir.to_string(), command))
        }
        _ => None,
    }
}
