//! Turns reached test nodes into commands.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::extract::{self, Language};
use crate::graph::{Confidence, NodeKind};
use crate::link::Linked;
use crate::link::rust::module_path;
use crate::repo::FileChange;
use crate::walk::{Cost, Reached};

/// A longer list is no easier to run than the whole package.
const MAX_NAMED_TESTS: usize = 40;

/// Tests found so far, by node id.
#[derive(Default)]
pub struct TestRun {
    tests: BTreeMap<String, (Cost, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Selection {
    /// Run these: a path of resolved or uniquely matching names leads to them.
    pub run: Vec<PackageTests>,
    /// Reached only through a name with several possible targets.
    pub maybe: Vec<PackageCount>,
    /// Run these whole: the graph cannot pick tests for part of the change.
    pub whole: Vec<WholePackage>,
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
    Browser,
    /// No script is known.
    Unknown,
}

impl TestRun {
    pub fn add(&mut self, linked: &Linked, reached: &Reached) {
        self.add_if(linked, reached, |_| true);
    }

    /// Adds tests of another revision that still exist in this one.
    pub fn add_known(&mut self, linked: &Linked, reached: &Reached, current: &Linked) {
        self.add_if(linked, reached, |id| current.graph.find(id).is_some());
    }

    fn add_if(&mut self, linked: &Linked, reached: &Reached, keeps: impl Fn(&str) -> bool) {
        for (node, cost) in reached.nodes() {
            let Some(test) = linked.graph.nodes.get(node) else {
                continue;
            };
            if test.kind != NodeKind::Test || !keeps(&test.id) {
                continue;
            }

            let is_better = self
                .tests
                .get(&test.id)
                .is_none_or(|(known, _)| cost < *known);
            if is_better {
                self.tests
                    .insert(test.id.clone(), (cost, reached.explain(node)));
            }
        }
    }
}

pub fn select(linked: &Linked, found: TestRun, changes: &[FileChange]) -> Selection {
    let mut run: BTreeMap<(String, RunnerKind), Vec<SelectedTest>> = BTreeMap::new();
    let mut maybe: BTreeMap<String, usize> = BTreeMap::new();

    for (id, (cost, why)) in found.tests {
        let Some(runner) = runner(linked, &id) else {
            continue;
        };
        if cost.confidence == Confidence::Ambiguous {
            *maybe.entry(runner.package).or_default() += 1;
            continue;
        }
        run.entry((runner.package, runner.kind))
            .or_default()
            .push(SelectedTest {
                name: runner.name,
                id,
                confidence: cost.confidence,
                steps: cost.steps,
                why,
            });
    }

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
        maybe: maybe
            .into_iter()
            .map(|(package, tests)| PackageCount { package, tests })
            .collect(),
        whole: whole_packages(linked, changes),
    }
}

fn runner(linked: &Linked, id: &str) -> Option<Runner> {
    let node = linked.graph.nodes.get(linked.graph.find(id)?)?;
    let file = node.file.as_deref()?;

    if extract::language(file) == Some(Language::Rust) {
        let (dir, package) = nearest(&linked.packages.crates, file)?;
        let mut name = module_path(dir, file);
        // `tests/crm/activity.rs` is module `activity` of the program `crm`.
        if name.first().is_some_and(|first| first == "tests") {
            name.drain(..name.len().min(2));
        }
        name.push(node.label.clone());

        return Some(Runner {
            package: package.clone(),
            name: name.join("::"),
            kind: RunnerKind::Cargo,
        });
    }

    let (dir, script) = nearest(&linked.packages.scripts, file)
        .map_or(("", None), |(dir, script)| (dir, script.clone()));
    let kind = if linked.packages.browser_tests.contains(file) {
        RunnerKind::Browser
    } else if script.is_some() {
        RunnerKind::Script
    } else {
        RunnerKind::Unknown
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
        RunnerKind::Browser => format!("browser tests of {package}: {names}"),
        RunnerKind::Unknown => format!("no test script is known for {package}: {names}"),
    }
}

/// Packages that hold a change the graph sees only in part.
fn whole_packages(linked: &Linked, changes: &[FileChange]) -> Vec<WholePackage> {
    let mut packages: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();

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
        } else {
            continue;
        };

        let entry = nearest_package(linked, path);
        if let Some(entry) = entry {
            packages
                .entry(entry)
                .or_default()
                .insert(format!("{reason}: {path}"));
        }
    }

    packages
        .into_iter()
        .map(|((package, command), reasons)| WholePackage {
            package,
            command,
            reasons,
        })
        .collect()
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
