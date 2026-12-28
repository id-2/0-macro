//! Finds what a Rust path or a method call refers to.
//!
//! This follows modules, imports, re-exports, receiver types and crate
//! dependencies. It does not infer types or expand macros, so every answer
//! carries how sure it is and a miss is counted, not hidden.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::facts::{Call, FileFacts, Symbol, SymbolKind};
use crate::graph::{Confidence, NodeId};

/// Re-exports may form long chains or loops.
const MAX_HOPS: u32 = 8;
/// More same-named methods than this say nothing about the target.
const MAX_GUESSES: usize = 4;

/// Containers that pass a method call on to what they hold.
const WRAPPERS: [&str; 9] = [
    "Arc",
    "Rc",
    "Box",
    "State",
    "Extension",
    "Cow",
    "Pin",
    "LazyLock",
    "Data",
];

/// The standard library, its prelude and the primitive types.
const STANDARD_ROOTS: [&str; 37] = [
    "std", "core", "alloc", "Vec", "Box", "String", "Option", "Result", "Some", "None", "Ok",
    "Err", "Default", "From", "Into", "Iterator", "ToString", "Clone", "Drop", "AsRef", "TryFrom",
    "str", "char", "bool", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64",
    "isize", "f32", "f64",
];

/// Methods of the standard library and common traits: a name alone is no hint.
const COMMON_METHODS: [&str; 97] = [
    "abort",
    "and_then",
    "append",
    "as_bytes",
    "as_mut",
    "as_ref",
    "as_str",
    "borrow",
    "chain",
    "clear",
    "clone",
    "cloned",
    "close",
    "collect",
    "contains",
    "contains_key",
    "context",
    "count",
    "default",
    "deref",
    "drain",
    "drop",
    "elapsed",
    "entry",
    "eq",
    "err",
    "execute",
    "expect",
    "extend",
    "fetch_all",
    "fetch_one",
    "fetch_optional",
    "filter",
    "find",
    "finish",
    "first",
    "flush",
    "fmt",
    "from",
    "get",
    "get_mut",
    "hash",
    "id",
    "insert",
    "into",
    "into_inner",
    "into_iter",
    "is_empty",
    "is_none",
    "is_some",
    "iter",
    "join",
    "keys",
    "kind",
    "last",
    "len",
    "load",
    "lock",
    "map",
    "map_err",
    "max",
    "message",
    "min",
    "name",
    "new",
    "next",
    "now",
    "ok",
    "open",
    "parse",
    "poll",
    "pop",
    "push",
    "read",
    "recv",
    "remove",
    "replace",
    "run",
    "send",
    "serialize",
    "set",
    "sort",
    "split",
    "start",
    "status",
    "stop",
    "store",
    "take",
    "to_owned",
    "to_string",
    "unwrap",
    "update",
    "url",
    "value",
    "values",
    "wait",
    "write",
];

pub struct Crate {
    /// The name code uses, with underscores.
    pub name: String,
    /// The name Cargo uses.
    pub package: String,
    pub dir: String,
    /// Names of direct dependencies as code writes them, development ones too.
    pub dependencies: BTreeSet<String>,
    /// Files the manifest names as programs, from the repository root.
    pub programs: BTreeSet<String>,
}

struct File<'a> {
    facts: &'a FileFacts,
    owner_crate: usize,
    module: Vec<String>,
}

struct Item<'a> {
    symbol: &'a Symbol,
    owner_crate: usize,
}

#[derive(Default)]
pub struct RustNames<'a> {
    crates: Vec<Crate>,
    crate_ids: HashMap<String, usize>,
    crate_dirs: HashMap<String, usize>,
    /// Every crate a crate can name, directly or through another one.
    reachable: Vec<HashSet<usize>>,
    files: HashMap<String, File<'a>>,
    /// The file that holds a module, inline modules included.
    modules: HashMap<(usize, String), String>,
    items: HashMap<NodeId, Item<'a>>,
    paths: HashMap<(usize, String), Vec<NodeId>>,
    short_names: HashMap<(usize, String), Vec<NodeId>>,
    methods: HashMap<String, Vec<NodeId>>,
}

/// Answers of one file: its symbols ask for the same names again and again.
#[derive(Default)]
pub struct Memo(RefCell<HashMap<(String, String), Found>>);

/// Where a name is read.
pub struct Place<'p> {
    pub file: &'p str,
    pub symbol: &'p Symbol,
    pub memo: &'p Memo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Nodes(Vec<NodeId>, Confidence),
    /// Outside this repository.
    External,
    /// Inside it as far as we know, but not found.
    Unresolved,
}

impl<'a> RustNames<'a> {
    pub fn new(crates: Vec<Crate>) -> Self {
        let crate_ids: HashMap<String, usize> = crates
            .iter()
            .enumerate()
            .map(|(id, c)| (c.name.clone(), id))
            .collect();
        let crate_dirs = crates
            .iter()
            .enumerate()
            .map(|(id, c)| (c.dir.clone(), id))
            .collect();

        let direct: Vec<Vec<usize>> = crates
            .iter()
            .map(|c| {
                let known = c.dependencies.iter().filter_map(|d| crate_ids.get(d));
                known.copied().collect()
            })
            .collect();
        let reachable = (0..crates.len())
            .map(|start| {
                let mut seen = HashSet::from([start]);
                let mut queue = vec![start];
                while let Some(at) = queue.pop() {
                    queue.extend(direct[at].iter().filter(|next| seen.insert(**next)));
                }
                seen
            })
            .collect();

        Self {
            crates,
            crate_ids,
            crate_dirs,
            reachable,
            ..Self::default()
        }
    }

    /// The crate whose directory holds the file.
    fn crate_of(&self, path: &str) -> Option<usize> {
        let mut directory = path;
        while let Some((parent, _)) = directory.rsplit_once('/') {
            directory = parent;
            if let Some(id) = self.crate_dirs.get(directory) {
                return Some(*id);
            }
        }

        None
    }

    pub fn crates(&self) -> &[Crate] {
        &self.crates
    }

    pub fn crate_at(&self, path: &str) -> Option<&Crate> {
        self.crates.get(self.crate_of(path)?)
    }

    pub fn add_file(&mut self, path: &str, facts: &'a FileFacts, nodes: &[NodeId]) {
        let Some(owner_crate) = self.crate_of(path) else {
            return;
        };
        let module = self
            .crates
            .get(owner_crate)
            .map(|c| module_path(&c.dir, path))
            .unwrap_or_default();

        let module_key = module.join("::");
        self.modules
            .entry((owner_crate, module_key))
            .or_insert_with(|| path.to_string());

        for (symbol, node) in facts.symbols.iter().zip(nodes) {
            self.items.insert(
                *node,
                Item {
                    symbol,
                    owner_crate,
                },
            );
            if symbol.kind == SymbolKind::Module {
                continue;
            }

            let short = symbol.short_name().to_string();
            if symbol.owner.is_some() {
                self.methods.entry(short).or_default().push(*node);
                continue;
            }

            let mut full = module.clone();
            full.push(symbol.name.clone());
            let full = full.join("::");
            if let Some((inline, _)) = full.rsplit_once("::") {
                self.modules
                    .entry((owner_crate, inline.to_string()))
                    .or_insert_with(|| path.to_string());
            }
            self.paths
                .entry((owner_crate, full))
                .or_default()
                .push(*node);
            self.short_names
                .entry((owner_crate, short))
                .or_default()
                .push(*node);
        }

        self.files.insert(
            path.to_string(),
            File {
                facts,
                owner_crate,
                module,
            },
        );
    }

    /// Modules a name in this place may be relative to, innermost first.
    fn bases(&self, place: &Place) -> Vec<Vec<String>> {
        let Some(file) = self.files.get(place.file) else {
            return Vec::new();
        };

        let mut inline: Vec<&str> = place.symbol.name.split("::").collect();
        inline.pop();
        if place.symbol.owner.is_some() {
            inline.pop();
        }

        let mut bases = Vec::new();
        while !inline.is_empty() {
            let mut base = file.module.clone();
            base.extend(inline.iter().map(ToString::to_string));
            bases.push(base);
            inline.pop();
        }
        bases.push(file.module.clone());
        bases
    }

    pub fn path(&self, place: &Place, path: &str) -> Found {
        // The enclosing item decides what `Self` and relative names mean.
        let scope = place
            .symbol
            .name
            .rsplit_once("::")
            .map_or("", |(scope, _)| scope);
        let key = (scope.to_string(), path.to_string());
        if let Some(known) = place.memo.0.borrow().get(&key) {
            return known.clone();
        }

        let found = self.find_path(place, path);
        place.memo.0.borrow_mut().insert(key, found.clone());
        found
    }

    fn find_path(&self, place: &Place, path: &str) -> Found {
        let mut segments: Vec<String> = path.split("::").map(str::to_string).collect();
        if let (Some(first), Some(owner)) = (segments.first_mut(), &place.symbol.owner)
            && first == "Self"
        {
            // `Self::method` is found by the owner's own methods first.
            *first = owner.clone();
            if let [_, method] = segments.as_slice() {
                let owned = self.owned_methods(place, owner, method);
                if !owned.is_empty() {
                    return Found::Nodes(owned, Confidence::Resolved);
                }
            }
        }

        let Some(file) = self.files.get(place.file) else {
            return Found::Unresolved;
        };
        let mut external = false;
        for base in self.bases(place) {
            match self.lookup_from_module(file, &base, &segments, 0) {
                Found::Nodes(nodes, confidence) => return Found::Nodes(nodes, confidence),
                Found::External => external = true,
                Found::Unresolved => {}
            }
        }

        if external {
            Found::External
        } else {
            Found::Unresolved
        }
    }

    /// Resolves a path written in a module of a file.
    fn lookup_from_module(
        &self,
        file: &File,
        base: &[String],
        path: &[String],
        hops: u32,
    ) -> Found {
        let Some((first, rest)) = path.split_first() else {
            return Found::Unresolved;
        };
        if hops > MAX_HOPS {
            return Found::Unresolved;
        }

        match first.as_str() {
            "crate" => return self.lookup(file.owner_crate, rest, hops),
            "self" => {
                let full = [base, rest].concat();
                return self.lookup(file.owner_crate, &full, hops);
            }
            "super" => {
                let mut full = base.to_vec();
                full.pop();
                let mut rest = rest;
                while let Some((next, after)) = rest.split_first()
                    && next == "super"
                {
                    full.pop();
                    rest = after;
                }
                full.extend_from_slice(rest);
                return self.lookup(file.owner_crate, &full, hops);
            }
            name if STANDARD_ROOTS.contains(&name) && !self.is_own(file, base, name) => {
                return Found::External;
            }
            _ => {}
        }

        // The module's own items shadow globs; an import names its target outright.
        for import in file.facts.imports.iter().filter(|i| i.local == *first) {
            let mut full: Vec<String> = import.from.split("::").map(str::to_string).collect();
            if full.first() == Some(first) && full.len() == 1 {
                continue;
            }
            full.extend_from_slice(rest);
            let found = self.lookup_from_module(file, base, &full, hops + 1);
            if found != Found::Unresolved {
                return found;
            }
        }

        if self.is_own(file, base, first) {
            return self.lookup(file.owner_crate, &[base, path].concat(), hops);
        }

        if let Some(named) = self.crate_ids.get(first) {
            return self.lookup(*named, rest, hops);
        }
        let is_dependency = self
            .crates
            .get(file.owner_crate)
            .is_some_and(|c| c.dependencies.contains(first));
        if is_dependency {
            return Found::External;
        }

        for import in file.facts.imports.iter().filter(|i| i.local == "*") {
            let mut full: Vec<String> = import.from.split("::").map(str::to_string).collect();
            full.extend_from_slice(path);
            let found = self.lookup_from_module(file, base, &full, hops + 1);
            if matches!(
                found,
                Found::External | Found::Nodes(_, Confidence::Resolved)
            ) {
                return found;
            }
        }

        // A lone name nobody declares or imports: a prelude item or a local.
        if rest.is_empty() {
            Found::External
        } else {
            Found::Unresolved
        }
    }

    /// Whether a module declares this name itself.
    fn is_own(&self, file: &File, base: &[String], name: &str) -> bool {
        let mut full = base.join("::");
        if !full.is_empty() {
            full.push_str("::");
        }
        full.push_str(name);
        let key = (file.owner_crate, full);

        self.paths.contains_key(&key) || self.modules.contains_key(&key)
    }

    /// Finds a path that starts at a crate root.
    fn lookup(&self, owner: usize, path: &[String], hops: u32) -> Found {
        if hops > MAX_HOPS {
            return Found::Unresolved;
        }
        if let Some(nodes) = self.paths.get(&(owner, path.join("::"))) {
            return Found::Nodes(nodes.clone(), Confidence::Resolved);
        }

        // `Type::method`, `Trait::method` or `Enum::Variant`.
        if let Some((name, type_path)) = path.split_last()
            && let Some(types) = self.paths.get(&(owner, type_path.join("::")))
        {
            return Found::Nodes(self.members(types, name), Confidence::Resolved);
        }

        let forwarded = self.forwarded(owner, path, hops);
        if forwarded != Found::Unresolved {
            return forwarded;
        }

        self.by_short_name(owner, path)
    }

    /// The named member of a type, or the type when the member has no body here.
    fn members(&self, types: &[NodeId], name: &str) -> Vec<NodeId> {
        let mut found = Vec::new();
        for node in types {
            let Some(item) = self.items.get(node) else {
                continue;
            };
            let methods = self.methods_of(item.owner_crate, item.symbol.short_name(), name);
            if methods.is_empty() {
                found.push(*node);
            } else {
                found.extend(methods);
            }
        }

        found
    }

    /// Follows `pub use` and, for `super::*`, a module's private imports.
    fn forwarded(&self, owner: usize, path: &[String], hops: u32) -> Found {
        let mut external = false;
        for length in (0..path.len()).rev() {
            let Some((module, rest)) = path.split_at_checked(length) else {
                continue;
            };
            let Some(file) = self
                .modules
                .get(&(owner, module.join("::")))
                .and_then(|path| self.files.get(path))
            else {
                continue;
            };
            let Some((name, after)) = rest.split_first() else {
                continue;
            };

            for import in file.facts.imports.iter().filter(|i| i.local == *name) {
                let mut full: Vec<String> = import.from.split("::").map(str::to_string).collect();
                full.extend_from_slice(after);
                let found = self.lookup_from_module(file, module, &full, hops + 1);
                if found != Found::Unresolved {
                    return found;
                }
            }

            // Private globs count too: child modules see them through `super::*`.
            for import in file.facts.imports.iter().filter(|i| i.local == "*") {
                let mut full: Vec<String> = import.from.split("::").map(str::to_string).collect();
                full.extend_from_slice(rest);
                match self.lookup_from_module(file, module, &full, hops + 1) {
                    Found::Nodes(nodes, confidence) => return Found::Nodes(nodes, confidence),
                    // A lone name is called external for want of anything better.
                    Found::External => external |= !after.is_empty(),
                    Found::Unresolved => {}
                }
            }

            // Only the innermost module that exists can hold the name.
            break;
        }

        if external {
            Found::External
        } else {
            Found::Unresolved
        }
    }

    fn by_short_name(&self, owner: usize, path: &[String]) -> Found {
        let Some((last, before)) = path.split_last() else {
            return Found::Unresolved;
        };
        let only = |name: &String| {
            self.short_names
                .get(&(owner, name.clone()))
                .filter(|nodes| nodes.len() == 1)
        };

        if let Some(nodes) = only(last) {
            return Found::Nodes(nodes.clone(), Confidence::Inferred);
        }
        if let Some(types) = before.last().and_then(only) {
            return Found::Nodes(self.members(types, last), Confidence::Inferred);
        }

        Found::Unresolved
    }

    /// Methods with this owner or declared by this trait, near its crate.
    fn methods_of(&self, owner_crate: usize, owner: &str, name: &str) -> Vec<NodeId> {
        let Some(named) = self.methods.get(name) else {
            return Vec::new();
        };
        let owned: Vec<NodeId> = named
            .iter()
            .filter(|node| {
                self.items
                    .get(node)
                    .is_some_and(|i| i.symbol.owner.as_deref() == Some(owner))
            })
            .copied()
            .collect();

        let crate_of = |node: &NodeId| self.items.get(node).map(|i| i.owner_crate);
        let near: Vec<NodeId> = owned
            .iter()
            .filter(|n| crate_of(n) == Some(owner_crate))
            .copied()
            .collect();
        if !near.is_empty() {
            return near;
        }

        // A trait implemented for the type in another crate, if only one does.
        let crates: BTreeSet<Option<usize>> = owned.iter().map(crate_of).collect();
        if crates.len() == 1 { owned } else { Vec::new() }
    }

    fn owned_methods(&self, place: &Place, owner: &str, name: &str) -> Vec<NodeId> {
        self.files
            .get(place.file)
            .map(|file| self.methods_of(file.owner_crate, owner, name))
            .unwrap_or_default()
    }

    pub fn method(&self, place: &Place, call: &Call) -> Found {
        let receiver = call.receiver.as_deref().unwrap_or("?");
        let name = call.name.as_str();

        if receiver == "self"
            && let Some(owner) = &place.symbol.owner
        {
            let owned = self.owned_methods(place, owner, name);
            if !owned.is_empty() {
                return Found::Nodes(owned, Confidence::Resolved);
            }

            // A default method of the trait this `impl` is for.
            if let Some(implemented) = &place.symbol.trait_path {
                let path = format!("{implemented}::{name}");
                if let Found::Nodes(nodes, confidence) = self.path(place, &path)
                    && nodes.iter().any(|n| self.is_method(*n))
                {
                    return Found::Nodes(nodes, confidence);
                }
            }
        }

        let types = self.receiver_types(place, receiver);
        let mut known_external = false;
        let mut confidence = Confidence::Resolved;
        for type_name in &types {
            match self.path(place, &format!("{type_name}::{name}")) {
                Found::Nodes(nodes, found) => {
                    let methods: Vec<NodeId> =
                        nodes.into_iter().filter(|n| self.is_method(*n)).collect();
                    if !methods.is_empty() {
                        return Found::Nodes(methods, confidence.max(found));
                    }
                }
                Found::External => known_external = true,
                Found::Unresolved => {}
            }
            if !WRAPPERS.contains(&type_name.as_str()) {
                confidence = Confidence::Inferred;
            }
        }

        if known_external && types.len() == 1 {
            return Found::External;
        }
        self.by_method_name(place, name)
    }

    fn is_method(&self, node: NodeId) -> bool {
        self.items
            .get(&node)
            .is_some_and(|i| i.symbol.owner.is_some())
    }

    /// Type names of a receiver, with generic parameters replaced by their bounds.
    fn receiver_types(&self, place: &Place, receiver: &str) -> Vec<String> {
        if let Some(type_name) = receiver.strip_prefix("type ") {
            return bounded(&place.symbol.receiver_types, vec![type_name.to_string()]);
        }

        // `state.service`: the type of `state`, then the type of its field.
        let mut parts = receiver.split('.');
        let first = parts.next().unwrap_or_default();
        let mut types = if first == "self" {
            place.symbol.owner.iter().cloned().collect()
        } else {
            let own = &place.symbol.receiver_types;
            bounded(own, own.get(first).cloned().unwrap_or_default())
        };
        for field in parts {
            types = types
                .iter()
                .filter_map(|name| self.type_symbol(place, name))
                .find_map(|owner| {
                    let known = owner.receiver_types.get(field)?.clone();
                    // A field typed `S` may be bound on the struct or on the method.
                    let known = bounded(&owner.receiver_types, known);
                    Some(bounded(&place.symbol.receiver_types, known))
                })
                .unwrap_or_default();
        }

        types
    }

    fn type_symbol(&self, place: &Place, name: &str) -> Option<&'a Symbol> {
        let Found::Nodes(nodes, _) = self.path(place, name) else {
            return None;
        };
        nodes
            .iter()
            .filter_map(|n| self.items.get(n))
            .map(|i| i.symbol)
            .find(|s| s.kind == SymbolKind::Type)
    }

    /// Last resort: every method of this name the crate could call.
    fn by_method_name(&self, place: &Place, name: &str) -> Found {
        if is_common_method(name) {
            return Found::External;
        }
        let Some(named) = self.methods.get(name) else {
            return Found::External;
        };
        let Some(file) = self.files.get(place.file) else {
            return Found::Unresolved;
        };

        // One entry per trait or type: a trait stands for all of its methods.
        let mut groups: HashMap<&str, Vec<NodeId>> = HashMap::new();
        for node in named {
            let Some(item) = self.items.get(node) else {
                continue;
            };
            let is_visible = self
                .reachable
                .get(file.owner_crate)
                .is_some_and(|r| r.contains(&item.owner_crate));
            let is_foreign_fake = item.symbol.in_tests
                && !(place.symbol.in_tests && item.owner_crate == file.owner_crate);
            if !is_visible || is_foreign_fake {
                continue;
            }

            let group = item
                .symbol
                .trait_path
                .as_deref()
                .and_then(|path| path.rsplit("::").next())
                .or(item.symbol.owner.as_deref())
                .unwrap_or_default();
            groups.entry(group).or_default().push(*node);
        }

        let confidence = match groups.len() {
            0 => return Found::External,
            1 => Confidence::Inferred,
            2..=MAX_GUESSES => Confidence::Ambiguous,
            _ => return Found::Unresolved,
        };
        let mut nodes: Vec<NodeId> = groups
            .into_values()
            .flat_map(|group| {
                let declared: Vec<NodeId> = group
                    .iter()
                    .filter(|n| {
                        self.items
                            .get(n)
                            .is_some_and(|i| i.symbol.kind == SymbolKind::TraitMethod)
                    })
                    .copied()
                    .collect();
                // The declaration leads to every implementation by itself.
                if declared.is_empty() { group } else { declared }
            })
            .collect();
        nodes.sort_unstable();

        Found::Nodes(nodes, confidence)
    }
}

/// True for a name so usual that it does not hint at the method meant.
pub fn is_common_method(name: &str) -> bool {
    COMMON_METHODS.binary_search(&name).is_ok()
}

/// `src/a/b.rs` is `a::b`; `lib.rs`, `main.rs` and `mod.rs` name their directory.
pub fn module_path(crate_dir: &str, path: &str) -> Vec<String> {
    let inside = path
        .strip_prefix(crate_dir)
        .unwrap_or(path)
        .trim_start_matches('/');
    let inside = inside.strip_prefix("src/").unwrap_or(inside);
    let inside = inside.strip_suffix(".rs").unwrap_or(inside);

    let mut parts: Vec<String> = inside.split('/').map(str::to_string).collect();
    if parts
        .last()
        .is_some_and(|last| matches!(last.as_str(), "lib" | "main" | "mod"))
    {
        parts.pop();
    }
    parts
}

/// Replaces generic parameters by their bounds.
fn bounded(bounds: &BTreeMap<String, Vec<String>>, names: Vec<String>) -> Vec<String> {
    names
        .into_iter()
        .flat_map(|name| match bounds.get(&name) {
            Some(bound) if !bound.is_empty() => bound.clone(),
            _ => vec![name],
        })
        .collect()
}
