//! Finds what a TypeScript name refers to, across modules and packages.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::facts::{FileFacts, Symbol, SymbolKind};
use crate::graph::NodeId;

/// Re-exports may form long chains or loops.
const MAX_HOPS: u32 = 12;
const SOURCE_ENDINGS: [&str; 7] = [
    "",
    ".ts",
    ".tsx",
    ".d.ts",
    "/index.ts",
    "/index.tsx",
    ".mts",
];

/// Path aliases of one `tsconfig.json`, relative to its directory.
#[derive(Debug, Clone, Default)]
pub struct Aliases {
    pub dir: String,
    pub paths: BTreeMap<String, Vec<String>>,
}

/// A workspace package other packages import by name.
#[derive(Debug, Clone, Default)]
pub struct NodePackage {
    pub name: String,
    pub dir: String,
    /// `.`, `./core`, `./generated/*` and the files behind them.
    pub exports: BTreeMap<String, String>,
    pub test_script: Option<String>,
}

struct File<'a> {
    facts: &'a FileFacts,
    nodes: &'a [NodeId],
    /// Top-level names and `Owner.member` names.
    names: HashMap<&'a str, NodeId>,
}

pub struct TypeScriptNames<'a> {
    known_files: HashSet<&'a str>,
    aliases: Vec<Aliases>,
    packages: Vec<NodePackage>,
    files: HashMap<String, File<'a>>,
    /// Files by their first node: nodes of one file are consecutive.
    first_nodes: BTreeMap<NodeId, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Module {
    File(String),
    /// From npm or the runtime.
    External,
    /// It looks local but no file answers to it.
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Node(NodeId),
    /// A file read as data, such as a JSON manifest.
    Data(String),
    /// Everything a module holds.
    Whole(String),
    External,
    Unresolved,
}

impl<'a> TypeScriptNames<'a> {
    pub fn new(
        known_files: HashSet<&'a str>,
        mut aliases: Vec<Aliases>,
        packages: Vec<NodePackage>,
    ) -> Self {
        // The nearest configuration wins.
        aliases.sort_by_key(|a| std::cmp::Reverse(a.dir.len()));

        Self {
            known_files,
            aliases,
            packages,
            files: HashMap::new(),
            first_nodes: BTreeMap::new(),
        }
    }

    pub fn add_file(&mut self, path: &str, facts: &'a FileFacts, nodes: &'a [NodeId]) {
        let names = facts
            .symbols
            .iter()
            .zip(nodes)
            .filter(|(symbol, _)| symbol.kind != SymbolKind::Module)
            .map(|(symbol, node)| (symbol.name.as_str(), *node))
            .collect();

        if let Some(first) = nodes.first() {
            self.first_nodes.insert(*first, path.to_string());
        }
        self.files.insert(
            path.to_string(),
            File {
                facts,
                nodes,
                names,
            },
        );
    }

    pub fn module(&self, from: &str, specifier: &str) -> Module {
        // `./icon.svg?component-solid`
        let specifier = specifier.split('?').next().unwrap_or(specifier);

        if specifier.starts_with('.') {
            return match self.file_at(&join(parent(from), specifier)) {
                Some(file) => Module::File(file),
                None => Module::Missing,
            };
        }

        if let Some(file) = self.aliased(from, specifier) {
            return Module::File(file);
        }

        self.packaged(specifier)
    }

    fn aliased(&self, from: &str, specifier: &str) -> Option<String> {
        let config = self.aliases.iter().find(|a| {
            from.strip_prefix(&a.dir)
                .is_some_and(|r| r.starts_with('/'))
        })?;

        // The longest matching pattern wins, as in the compiler.
        let mut matches: Vec<(&String, &str)> = config
            .paths
            .keys()
            .filter_map(|pattern| Some((pattern, wildcard(pattern, specifier)?)))
            .collect();
        matches.sort_by_key(|(pattern, _)| std::cmp::Reverse(pattern.len()));

        matches.into_iter().find_map(|(pattern, rest)| {
            config
                .paths
                .get(pattern)?
                .iter()
                .find_map(|target| self.file_at(&join(&config.dir, &target.replace('*', rest))))
        })
    }

    fn packaged(&self, specifier: &str) -> Module {
        let package = self
            .packages
            .iter()
            .filter(|p| !p.name.is_empty())
            .find(|p| {
                specifier
                    .strip_prefix(&p.name)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            });
        let Some(package) = package else {
            return Module::External;
        };

        let inside = format!(".{}", specifier.strip_prefix(&package.name).unwrap_or(""));
        let exported = package.exports.iter().find_map(|(pattern, target)| {
            let rest = wildcard(pattern, &inside)?;
            // Packages point at build output; the source sits beside it.
            let target = target
                .replace('*', rest)
                .replacen("./dist/", "./", 1)
                .replace(".d.ts", ".ts");
            let base = target.strip_suffix(".js").unwrap_or(&target);
            self.file_at(&join(&package.dir, base))
        });
        let guess = || {
            let inside = if inside == "." { "src/index" } else { &inside };
            self.file_at(&join(&package.dir, inside))
        };

        match exported.or_else(guess) {
            Some(file) => Module::File(file),
            None => Module::Missing,
        }
    }

    fn file_at(&self, path: &str) -> Option<String> {
        // `./x.js` in a TypeScript file means `./x.ts`.
        let stem = path.strip_suffix(".js").unwrap_or(path);

        [path, stem].into_iter().find_map(|base| {
            SOURCE_ENDINGS
                .iter()
                .map(|ending| format!("{base}{ending}"))
                .find(|file| self.known_files.contains(file.as_str()))
        })
    }

    fn export(&self, file: &str, name: &str, hops: u32) -> Found {
        if hops > MAX_HOPS {
            return Found::Unresolved;
        }
        let Some(module) = self.files.get(file) else {
            return Found::Data(file.to_string());
        };
        if name == "*" {
            return Found::Whole(file.to_string());
        }

        if let Some(local) = module.facts.exports.get(name) {
            return self.local(file, local, hops + 1);
        }

        for from in &module.facts.glob_exports {
            if let Module::File(next) = self.module(file, from)
                && let found @ (Found::Node(_) | Found::Data(_)) =
                    self.export(&next, name, hops + 1)
            {
                return found;
            }
        }

        Found::Unresolved
    }

    /// A name as code in the file sees it.
    fn local(&self, file: &str, name: &str, hops: u32) -> Found {
        let Some(module) = self.files.get(file) else {
            return Found::Unresolved;
        };

        if let Some(import) = module.facts.imports.iter().find(|i| i.local == name) {
            return match self.module(file, &import.from) {
                Module::File(from) => self.export(&from, &import.exported, hops + 1),
                Module::External => Found::External,
                Module::Missing => Found::Unresolved,
            };
        }

        match module.names.get(name) {
            Some(node) => Found::Node(*node),
            None => Found::External,
        }
    }

    /// Resolves `name` or `name.member.more` used inside a symbol.
    pub fn name(&self, file: &str, symbol: &Symbol, dotted: &str) -> Found {
        let mut parts = dotted.split('.');
        let root = parts.next().unwrap_or_default();
        let member = parts.next();

        if root == "this" {
            let owned = symbol
                .owner
                .as_ref()
                .zip(member)
                .and_then(|(owner, member)| {
                    let name = format!("{owner}.{member}");
                    self.files.get(file)?.names.get(name.as_str()).copied()
                });
            return owned.map_or(Found::External, Found::Node);
        }

        let found = self.local(file, root, 0);
        let Some(member) = member else {
            return found;
        };

        match &found {
            Found::Node(node) => self.member(*node, member).map_or(found, Found::Node),
            Found::Whole(module) => match self.export(module, member, 0) {
                Found::Unresolved => found,
                exact => exact,
            },
            _ => found,
        }
    }

    fn member(&self, owner: NodeId, member: &str) -> Option<NodeId> {
        let (file, index) = self.owner_file(owner)?;
        let symbol = file.facts.symbols.get(index)?;
        let name = format!("{}.{member}", symbol.name);
        file.names.get(name.as_str()).copied()
    }

    /// The file of a node and the node's place in it.
    fn owner_file(&self, node: NodeId) -> Option<(&File<'a>, usize)> {
        let (first, path) = self.first_nodes.range(..=node).next_back()?;
        let file = self.files.get(path)?;
        let index = node.checked_sub(*first)?;
        (index < file.nodes.len()).then_some((file, index))
    }

    /// The node that stands for a whole module.
    pub fn module_node(&self, file: &str) -> Option<NodeId> {
        self.files.get(file)?.nodes.first().copied()
    }

    /// Every top-level node of a module: what `import *` may use.
    pub fn module_items(&self, file: &str) -> Vec<NodeId> {
        self.files
            .get(file)
            .map(|f| f.nodes.to_vec())
            .unwrap_or_default()
    }

    /// The nearest package that holds a file.
    pub fn package_at(&self, path: &str) -> Option<&NodePackage> {
        self.packages
            .iter()
            .filter(|p| {
                path.strip_prefix(&p.dir)
                    .is_some_and(|r| r.starts_with('/'))
            })
            .max_by_key(|p| p.dir.len())
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// Joins and removes `.` and `..`.
pub fn join(dir: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }

    parts.join("/")
}

/// The text `*` stands for, or an empty text for an exact match.
fn wildcard<'t>(pattern: &str, text: &'t str) -> Option<&'t str> {
    match pattern.split_once('*') {
        Some((before, after)) => text.strip_prefix(before)?.strip_suffix(after),
        None => (pattern == text).then_some(""),
    }
}
