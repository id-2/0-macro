//! Joins the facts of all files into one graph.

pub mod routes;
pub mod rust;
pub mod typescript;

mod declared;
mod symbols;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rootcause::Report;
use serde::Serialize;
use strum::{AsRefStr, EnumIter};

use crate::data::{self, Manifest};
use crate::extract::{self, Language};
use crate::facts::{FileFacts, SymbolKind, TableAction};
use crate::graph::{Confidence, Edge, EdgeKind, Graph, Node, NodeId, NodeKind, Origin};
use crate::rules::Rules;
use crate::snapshot::Snapshot;
use crate::sql;

use routes::Routes;
use rust::RustNames;
use typescript::TypeScriptNames;

#[cfg(test)]
mod test;

pub const PLAYWRIGHT: &str = "@playwright/test";
pub const BUN_TEST: &str = "bun:test";
pub const VITEST: &str = "vitest";
const TEST_LIBRARIES: [&str; 3] = [PLAYWRIGHT, BUN_TEST, VITEST];

/// A place where the graph knows that it does not know.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Gap {
    pub node: NodeId,
    pub kind: GapKind,
    pub line: u32,
    pub text: String,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, AsRefStr, EnumIter,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum GapKind {
    /// A call or name that points into the repository, but not to one place.
    UnresolvedName,
    /// SQL put together at run time: its tables are not known.
    DynamicSql,
    /// A name read as a table that nothing in the repository creates: a word
    /// of prose, a part of a query or a table of another system.
    UnknownTable,
    /// A request to a known host whose route is computed.
    UnknownRoute,
    /// An extension handler with no code found behind it.
    MissingHandler,
}

/// How names were resolved, per language.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct NameCounts {
    pub resolved: usize,
    pub inferred: usize,
    pub ambiguous: usize,
    /// Libraries, the language itself and local variables.
    pub external: usize,
    pub unresolved: usize,
}

pub struct Linked {
    pub graph: Graph,
    pub gaps: Vec<Gap>,
    pub names: BTreeMap<&'static str, NameCounts>,
    pub manifests: BTreeMap<String, Manifest>,
    /// Extension manifests that do not parse.
    pub unread_manifests: BTreeSet<String>,
    /// Documentation of a capability in the vocabulary.
    pub capability_docs: BTreeMap<String, String>,
    /// Host methods a capability opens, from the table in the web host.
    pub host_methods: BTreeMap<String, BTreeSet<String>>,
    pub packages: Packages,
    /// Code files with regions the parser could not read, or none at all.
    pub unreadable: BTreeSet<String>,
}

/// What the reports need to name a test command.
#[derive(Debug, Default)]
pub struct Packages {
    /// Rust: directory to package name.
    pub crates: BTreeMap<String, String>,
    /// Rust: files that `Cargo.toml` names as programs of their own.
    pub programs: BTreeSet<String>,
    /// npm: directory to its `test` script.
    pub scripts: BTreeMap<String, Option<String>>,
    /// The test library a TypeScript file imports.
    pub test_libraries: BTreeMap<String, &'static str>,
}

/// An edge whose target may not exist yet.
struct Pending {
    from: NodeId,
    to: Target,
    kind: EdgeKind,
    confidence: Confidence,
    origin: Origin,
    line: u32,
}

enum Target {
    Known(NodeId),
    New(Node),
}

/// Everything name resolution reads, shared by the workers.
struct Context<'a> {
    rules: &'a Rules,
    rust: RustNames<'a>,
    typescript: TypeScriptNames<'a>,
    routes: Routes<'a>,
    /// Types that are notifications, and the notification node.
    notifications: HashMap<NodeId, NodeId>,
    /// Topic type name to the topic.
    topics: HashMap<String, String>,
    /// Capability variant name to the serialized name.
    capabilities: HashMap<String, String>,
    paths: HashSet<&'a str>,
    /// Tables a migration or the code itself creates.
    tables: HashSet<String>,
    /// Documented routes by verb and path: one path may be in two services.
    served: HashMap<(String, Vec<String>), Vec<NodeId>>,
}

struct FileNodes<'a> {
    path: &'a str,
    language: Language,
    facts: &'a FileFacts,
    nodes: Vec<NodeId>,
}

pub fn link(snapshot: &Snapshot, rules: &Rules) -> Result<Linked, Report> {
    let mut graph = Graph::default();
    let files = add_symbols(&mut graph, snapshot);

    let mut renamed = BTreeMap::new();
    if let Some(root) = snapshot.data.get("Cargo.toml") {
        renamed = data::renamed_dependencies(root);
    }
    let crates = snapshot
        .data
        .iter()
        .filter(|(path, _)| path.ends_with("Cargo.toml"))
        .filter_map(|(path, text)| data::cargo_package(path, text, &renamed))
        .collect();
    let npm: Vec<_> = snapshot
        .data
        .iter()
        .filter(|(path, _)| path.ends_with("package.json"))
        .filter_map(|(path, text)| data::npm_package(path, text))
        .collect();
    let aliases = snapshot
        .data
        .iter()
        .filter(|(path, _)| path.ends_with("tsconfig.json"))
        .filter_map(|(path, text)| data::aliases(path, text))
        .collect();

    let paths = snapshot.paths.iter().map(String::as_str).collect();
    let mut rust = RustNames::new(crates);
    let mut typescript = TypeScriptNames::new(
        snapshot.paths.iter().map(String::as_str).collect(),
        aliases,
        npm.clone(),
    );
    for file in &files {
        match file.language {
            Language::Rust => rust.add_file(file.path, file.facts, &file.nodes),
            Language::TypeScript => typescript.add_file(file.path, file.facts, &file.nodes),
        }
    }

    let mut context = Context {
        rules,
        rust,
        typescript,
        routes: Routes::new(rules),
        notifications: HashMap::new(),
        topics: HashMap::new(),
        capabilities: HashMap::new(),
        paths,
        tables: known_tables(snapshot, rules),
        served: HashMap::new(),
    };
    let mut linked = Linked {
        graph,
        gaps: Vec::new(),
        names: BTreeMap::new(),
        manifests: BTreeMap::new(),
        unread_manifests: BTreeSet::new(),
        capability_docs: BTreeMap::new(),
        host_methods: BTreeMap::new(),
        packages: Packages {
            crates: context
                .rust
                .crates()
                .iter()
                .map(|c| (c.dir.clone(), c.package.clone()))
                .collect(),
            programs: context
                .rust
                .crates()
                .iter()
                .flat_map(|c| c.programs.iter().cloned())
                .collect(),
            scripts: npm.into_iter().map(|p| (p.dir, p.test_script)).collect(),
            test_libraries: files
                .iter()
                .filter_map(|f| {
                    let library = TEST_LIBRARIES
                        .into_iter()
                        .find(|library| f.facts.imports.iter().any(|i| i.from == *library))?;
                    Some((f.path.to_string(), library))
                })
                .collect(),
        },
        unreadable: files
            .iter()
            .filter(|f| f.facts.syntax_errors > 0)
            .map(|f| f.path.to_string())
            .chain(snapshot.unreadable.iter().cloned())
            .collect(),
    };

    declared::add_routes(&mut linked, &mut context, snapshot);
    declared::add_vocabularies(&mut linked, &mut context, &files);
    symbols::add_edges(&mut linked, &context, &files)?;
    declared::add_migrations(&mut linked, &context, snapshot);
    declared::add_packages(&mut linked, &context);
    declared::add_extensions(&mut linked, snapshot, &files);
    symbols::rank_dispatches(&mut linked.graph);

    linked.graph.finish();
    linked.gaps.sort();
    linked.gaps.dedup();

    Ok(linked)
}

fn known_tables(snapshot: &Snapshot, rules: &Rules) -> HashSet<String> {
    let migrations = snapshot
        .data
        .iter()
        .filter(|(path, _)| rules.is_migration(path))
        .flat_map(|(_, text)| sql::created_tables(text));
    let code = snapshot
        .code
        .values()
        .flat_map(|facts| &facts.symbols)
        .filter(|symbol| !symbol.in_tests)
        .flat_map(|symbol| &symbol.tables)
        .filter(|used| used.action == TableAction::CreatesTable)
        .map(|used| used.table.clone());

    migrations.chain(code).collect()
}

fn add_symbols<'a>(graph: &mut Graph, snapshot: &'a Snapshot) -> Vec<FileNodes<'a>> {
    snapshot
        .code
        .iter()
        .filter_map(|(path, facts)| {
            let language = extract::language(path)?;
            let nodes = facts
                .symbols
                .iter()
                .map(|symbol| {
                    let kind = match symbol.kind {
                        SymbolKind::Function => NodeKind::Function,
                        SymbolKind::TraitMethod => NodeKind::TraitMethod,
                        SymbolKind::Type => NodeKind::Type,
                        SymbolKind::Value => NodeKind::Value,
                        SymbolKind::Test => NodeKind::Test,
                        SymbolKind::Module => NodeKind::Module,
                    };
                    let mut node =
                        Node::new(format!("{path}#{}", symbol.name), kind, symbol.name.clone());
                    node.file = Some(path.clone());
                    node.start = symbol.start;
                    node.end = symbol.end;
                    node.in_tests = symbol.in_tests || symbol.kind == SymbolKind::Test;
                    graph.numbered_node(node)
                })
                .collect();

            Some(FileNodes {
                path,
                language,
                facts,
                nodes,
            })
        })
        .collect()
}

impl Linked {
    fn add(&mut self, file: &str, pending: Pending) {
        let to = match pending.to {
            Target::Known(node) => node,
            Target::New(node) => self.graph.node(node),
        };
        let file = self.graph.file(file);
        self.graph.edges.push(Edge {
            from: pending.from,
            to,
            kind: pending.kind,
            confidence: pending.confidence,
            origin: pending.origin,
            file,
            line: pending.line,
        });
    }
}

impl NameCounts {
    fn add(&mut self, other: &Self) {
        self.resolved += other.resolved;
        self.inferred += other.inferred;
        self.ambiguous += other.ambiguous;
        self.external += other.external;
        self.unresolved += other.unresolved;
    }
}
