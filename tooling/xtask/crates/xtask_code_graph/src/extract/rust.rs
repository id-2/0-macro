//! Facts of one Rust file.

use std::collections::{BTreeMap, BTreeSet};

use tree_sitter::Node;

use super::source::{Source, children, is_test_path};
use crate::facts::{
    Arm, Call, FileFacts, Import, Log, NameUse, RenamedVariant, ServedRoute, Symbol, SymbolKind,
    Text,
};
use crate::sql;

const VERBS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];
const LOG_LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

/// Where the walk is: names and types visible to the code being read.
#[derive(Clone, Default)]
struct Scope {
    modules: Vec<String>,
    owner: Option<String>,
    trait_path: Option<String>,
    in_tests: bool,
    bounds: BTreeMap<String, Vec<String>>,
    symbol: usize,
}

struct Walk<'a> {
    source: Source<'a>,
    facts: FileFacts,
    /// Bare identifiers per symbol; kept only when they name an item or import.
    identifiers: Vec<BTreeSet<(String, u32)>>,
    reads_package_handlers: bool,
}

pub fn extract(path: &str, text: &str) -> Option<FileFacts> {
    let tree = super::source::parse(&tree_sitter_rust::LANGUAGE.into(), text)?;
    let root = tree.root_node();
    let mut walk = Walk {
        source: Source::new(text),
        facts: FileFacts {
            syntax_errors: super::source::syntax_errors(root),
            ..FileFacts::default()
        },
        identifiers: Vec::new(),
        reads_package_handlers: path.starts_with("crates/extensions/"),
    };

    let in_tests = is_test_path(path);
    let mut module = Symbol::new("<module>", SymbolKind::Module, 1, walk.source.end(root));
    module.in_tests = in_tests;
    let symbol = walk.push(module);

    walk.items(
        root,
        &Scope {
            in_tests,
            symbol,
            ..Scope::default()
        },
    );
    walk.keep_known_identifiers();

    Some(walk.facts)
}

impl Walk<'_> {
    fn push(&mut self, symbol: Symbol) -> usize {
        self.facts.symbols.push(symbol);
        self.identifiers.push(BTreeSet::new());
        self.facts.symbols.len() - 1
    }

    fn symbol(&mut self, scope: &Scope) -> &mut Symbol {
        &mut self.facts.symbols[scope.symbol]
    }

    /// Visits a list of siblings, pairing each item with the attributes above it.
    fn items(&mut self, parent: Node, scope: &Scope) {
        let mut attributes: Vec<Node> = Vec::new();

        for child in children(parent) {
            match child.kind() {
                "attribute_item" => {
                    attributes.push(child);
                    continue;
                }
                "line_comment" | "block_comment" => continue,
                _ => self.node(child, &attributes, scope),
            }

            attributes.clear();
        }
    }

    fn node(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        match node.kind() {
            "use_declaration" => self.import(node),
            "mod_item" => self.module(node, attributes, scope),
            "function_item" | "function_signature_item" => {
                self.function(node, attributes, scope);
            }
            "impl_item" => self.implementation(node, scope),
            "trait_item" => self.trait_item(node, attributes, scope),
            "struct_item" | "union_item" | "enum_item" | "type_item" | "macro_definition" => {
                self.type_item(node, attributes, scope);
            }
            "const_item" | "static_item" => self.value_item(node, attributes, scope),
            "macro_invocation" => self.macro_call(node, scope),
            "call_expression" => self.call(node, scope),
            "struct_expression" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let name = self.source.path(name);
                    self.use_name(name, node, true, scope);
                }
                self.items(node, scope);
            }
            "let_declaration" => {
                self.local_type(node, scope);
                self.items(node, scope);
            }
            "match_arm" => self.match_arm(node, scope),
            "scoped_identifier" | "scoped_type_identifier" => {
                let name = self.source.path(node);
                self.use_name(name, node, false, scope);

                self.path_arguments(node, scope);
            }
            "type_identifier" => {
                let name = self.source.text(node).to_string();
                self.use_name(name, node, false, scope);
            }
            "identifier" => {
                let name = self.source.text(node).to_string();
                let line = self.source.line(node);
                self.identifiers[scope.symbol].insert((name, line));
            }
            "string_literal" | "raw_string_literal" => self.string(node, scope),
            _ => self.items(node, scope),
        }
    }

    /// `a::B::<T>::c` names `T` as well.
    fn path_arguments(&mut self, node: Node, scope: &Scope) {
        for child in children(node) {
            match child.kind() {
                "type_arguments" | "bracketed_type" => self.items(child, scope),
                "scoped_identifier" | "scoped_type_identifier" | "generic_type" => {
                    self.path_arguments(child, scope);
                }
                _ => {}
            }
        }
    }

    fn use_name(&mut self, name: String, node: Node, builds: bool, scope: &Scope) {
        let line = self.source.line(node);
        self.symbol(scope)
            .uses
            .insert(NameUse { name, line, builds });
    }

    fn import(&mut self, node: Node) {
        let line = self.source.line(node);
        let public = children(node).any(|c| c.kind() == "visibility_modifier");

        if let Some(argument) = node.child_by_field_name("argument") {
            let mut found = Vec::new();
            self.import_tree(argument, "", &mut found);

            for (local, from) in found {
                if public && local == "*" {
                    self.facts.glob_exports.push(from.clone());
                } else if public {
                    self.facts.exports.insert(local.clone(), from.clone());
                }

                self.facts.imports.push(Import {
                    local,
                    from,
                    exported: String::new(),
                    type_only: false,
                    line,
                });
            }
        }
    }

    fn import_tree(&self, node: Node, prefix: &str, found: &mut Vec<(String, String)>) {
        let join = |name: &str| match (prefix, name) {
            ("", name) => name.to_string(),
            (prefix, "self") => prefix.to_string(),
            (prefix, name) => format!("{prefix}::{name}"),
        };

        match node.kind() {
            "use_as_clause" => {
                let path = node.child_by_field_name("path");
                let alias = node.child_by_field_name("alias");
                if let (Some(path), Some(alias)) = (path, alias) {
                    let from = join(&self.source.path(path));
                    found.push((self.source.text(alias).to_string(), from));
                }
            }
            "use_wildcard" => {
                let from = children(node)
                    .find(|c| c.is_named())
                    .map(|path| join(&self.source.path(path)))
                    .unwrap_or_else(|| prefix.to_string());
                found.push(("*".to_string(), from));
            }
            "scoped_use_list" => {
                let prefix = node
                    .child_by_field_name("path")
                    .map(|path| join(&self.source.path(path)))
                    .unwrap_or_else(|| prefix.to_string());
                if let Some(list) = node.child_by_field_name("list") {
                    self.import_tree(list, &prefix, found);
                }
            }
            "use_list" => {
                for child in children(node).filter(Node::is_named) {
                    self.import_tree(child, prefix, found);
                }
            }
            "identifier" | "scoped_identifier" | "self" | "crate" | "super" => {
                let from = join(&self.source.path(node));
                let local = from.rsplit("::").next().unwrap_or(&from).to_string();
                found.push((local, from));
            }
            _ => {}
        }
    }

    fn module(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };

        let mut inner = scope.clone();
        inner.modules.push(self.source.text(name).to_string());
        inner.in_tests |= self.is_test_only(attributes);
        self.items(body, &inner);
    }

    fn is_test_only(&self, attributes: &[Node]) -> bool {
        attributes
            .iter()
            .map(|a| self.source.text(*a).replace(' ', ""))
            .any(|text| text.starts_with("#[cfg(test") || text.starts_with("#[cfg(all(test"))
    }

    fn qualified(&self, scope: &Scope, name: &str) -> String {
        let mut parts = scope.modules.clone();
        parts.extend(scope.owner.clone());
        parts.push(name.to_string());
        parts.join("::")
    }

    /// Adds a symbol that starts at its first attribute, so a changed attribute counts.
    fn add_symbol(
        &mut self,
        node: Node,
        attributes: &[Node],
        name: &str,
        kind: SymbolKind,
        scope: &Scope,
    ) -> usize {
        let start = attributes.first().unwrap_or(&node);
        let mut symbol = Symbol::new(
            self.qualified(scope, name),
            kind,
            self.source.line(*start),
            self.source.end(node),
        );
        symbol.in_tests = scope.in_tests || self.is_test_only(attributes);
        symbol.owner = scope.owner.clone();
        symbol.trait_path = scope.trait_path.clone();
        self.push(symbol)
    }

    fn function(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.source.text(name).to_string();
        let is_test = attributes.iter().any(|a| self.is_test_attribute(*a));
        let declares_trait_method = scope.trait_path.is_some() && scope.owner == scope.trait_path;
        let kind = if is_test {
            SymbolKind::Test
        } else if declares_trait_method {
            SymbolKind::TraitMethod
        } else {
            SymbolKind::Function
        };

        let symbol = self.add_symbol(node, attributes, &name, kind, scope);
        let mut inner = scope.clone();
        inner.symbol = symbol;
        inner.in_tests = self.facts.symbols[symbol].in_tests || is_test;
        self.facts.symbols[symbol].in_tests = inner.in_tests;

        // A nested item is named after the function that holds it.
        inner.modules = vec![self.qualified(scope, &name)];
        inner.trait_path = None;

        let mut types = scope.bounds.clone();
        self.collect_bounds(node, &mut types);
        if let Some(parameters) = node.child_by_field_name("parameters") {
            for parameter in children(parameters).filter(|c| c.kind() == "parameter") {
                let pattern = parameter.child_by_field_name("pattern");
                let kind = parameter.child_by_field_name("type");
                if let (Some(pattern), Some(kind)) = (pattern, kind) {
                    let named = self.source.bound_name(pattern);
                    types.insert(named, self.source.type_names(kind));
                }
            }
        }
        self.facts.symbols[symbol].receiver_types = types;

        for attribute in attributes {
            self.function_attribute(*attribute, &name, &inner);
        }

        // Signature first, then the body; both can name types. `owner` stays for `Self`.
        let mut body_scope = inner;
        let owner = body_scope.owner.take();
        for child in children(node).filter(Node::is_named) {
            if Some(child) != node.child_by_field_name("name") {
                self.node(child, &[], &body_scope);
            }
        }
        body_scope.owner = owner;
    }

    fn is_test_attribute(&self, attribute: Node) -> bool {
        let text = self.source.text(attribute);
        let path = text
            .trim_start_matches("#[")
            .split(['(', ']', '='])
            .next()
            .unwrap_or_default()
            .trim();

        matches!(path, "test" | "rstest" | "proptest")
            || path.ends_with("::test")
            || path.ends_with("test_case")
    }

    fn function_attribute(&mut self, attribute: Node, function: &str, scope: &Scope) {
        let text = self.source.text(attribute);
        let line = self.source.line(attribute);

        if text.starts_with("#[utoipa::path") {
            if let Some(route) = self.documented_route(attribute, function) {
                self.symbol(scope).routes.push(route);
            }
            return;
        }

        let is_span = text.starts_with("#[tracing::instrument") || text.starts_with("#[instrument");
        if is_span {
            let name = self
                .named_literals(attribute)
                .remove("name")
                .unwrap_or_else(|| function.to_string());
            self.symbol(scope).logs.insert(Log {
                level: "span".to_string(),
                message: Some(name),
                line,
            });
        }
    }

    /// Top-level `key = "literal"` pairs of an attribute.
    fn named_literals(&self, attribute: Node) -> BTreeMap<String, String> {
        let mut pairs = BTreeMap::new();
        let Some(tokens) = self.source.find(attribute, "token_tree") else {
            return pairs;
        };
        let tokens: Vec<Node> = children(tokens).collect();

        for window in tokens.windows(3) {
            let [key, equals, value] = window else {
                continue;
            };
            if key.kind() == "identifier"
                && self.source.text(*equals) == "="
                && value.kind().ends_with("string_literal")
            {
                pairs.insert(
                    self.source.text(*key).to_string(),
                    self.source.string(*value),
                );
            }
        }

        pairs
    }

    fn documented_route(&self, attribute: Node, function: &str) -> Option<ServedRoute> {
        let tokens = self.source.find(attribute, "token_tree")?;
        let verb = children(tokens)
            .map(|t| self.source.text(t).to_string())
            .find(|t| VERBS.contains(&t.as_str()))?;
        let mut named = self.named_literals(attribute);

        Some(ServedRoute {
            verb: verb.to_uppercase(),
            path: named.remove("path")?,
            // utoipa names the operation after the function by default.
            operation_id: Some(
                named
                    .remove("operation_id")
                    .unwrap_or_else(|| function.to_string()),
            ),
            full_path: !named.contains_key("context_path"),
            handler: None,
            line: self.source.line(attribute),
        })
    }

    fn collect_bounds(&self, node: Node, types: &mut BTreeMap<String, Vec<String>>) {
        let mut add = |name: Node, bounds: Node| {
            types
                .entry(self.source.text(name).to_string())
                .or_default()
                .extend(self.source.type_names(bounds));
        };

        if let Some(parameters) = node.child_by_field_name("type_parameters") {
            for parameter in children(parameters) {
                let name = parameter
                    .child_by_field_name("name")
                    .or_else(|| parameter.child_by_field_name("left"));
                if let (Some(name), Some(bounds)) = (name, parameter.child_by_field_name("bounds"))
                {
                    add(name, bounds);
                }
            }
        }

        for clause in children(node).filter(|c| c.kind() == "where_clause") {
            for predicate in children(clause).filter(|c| c.kind() == "where_predicate") {
                let left = predicate.child_by_field_name("left");
                let bounds = predicate.child_by_field_name("bounds");
                if let (Some(left), Some(bounds)) = (left, bounds) {
                    add(left, bounds);
                }
            }
        }
    }

    fn implementation(&mut self, node: Node, scope: &Scope) {
        let Some(owner) = node.child_by_field_name("type") else {
            return;
        };
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };

        let mut inner = scope.clone();
        inner.owner = self.source.type_names(owner).into_iter().next();
        inner.trait_path = node
            .child_by_field_name("trait")
            .map(|t| self.source.path(t));
        self.collect_bounds(node, &mut inner.bounds);

        // The header names types; charge them to the enclosing module.
        self.items(body, &inner);
    }

    fn trait_item(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.source.text(name).to_string();
        let mut inner = scope.clone();
        inner.symbol = self.add_symbol(node, attributes, &name, SymbolKind::Type, scope);

        if let Some(bounds) = node.child_by_field_name("bounds") {
            self.items(bounds, &inner);
        }
        self.collect_bounds(node, &mut inner.bounds);

        inner.owner = Some(name.clone());
        inner.trait_path = Some(name);
        if let Some(body) = node.child_by_field_name("body") {
            self.items(body, &inner);
        }
    }

    fn type_item(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.source.text(name).to_string();
        let mut inner = scope.clone();
        inner.symbol = self.add_symbol(node, attributes, &name, SymbolKind::Type, scope);

        if let Some(body) = node.child_by_field_name("body") {
            let fields: Vec<(String, Vec<String>)> = children(body)
                .filter(|c| c.kind() == "field_declaration")
                .filter_map(|field| {
                    let name = field.child_by_field_name("name")?;
                    let kind = field.child_by_field_name("type")?;
                    Some((
                        self.source.text(name).to_string(),
                        self.source.type_names(kind),
                    ))
                })
                .collect();

            let mut types = BTreeMap::new();
            self.collect_bounds(node, &mut types);
            types.extend(fields);
            self.symbol(&inner).receiver_types = types;

            if node.kind() == "enum_item" {
                self.renamed_variants(&name, body);
            }
            self.items(body, &inner);
        } else if let Some(kind) = node.child_by_field_name("type") {
            self.node(kind, &[], &inner);
        }
    }

    fn renamed_variants(&mut self, owner: &str, body: Node) {
        let mut doc = Vec::new();
        let mut renamed = None;

        for child in children(body) {
            match child.kind() {
                "line_comment" => {
                    let text = self.source.text(child).trim();
                    if let Some(text) = text.strip_prefix("///") {
                        doc.push(text.trim().to_string());
                    }
                }
                "attribute_item" => {
                    if self.source.text(child).starts_with("#[serde(") {
                        renamed = self.named_literals(child).remove("rename");
                    }
                }
                "enum_variant" => {
                    let name = child.child_by_field_name("name");
                    if let (Some(name), Some(renamed)) = (name, renamed.take()) {
                        self.facts.renamed_variants.push(RenamedVariant {
                            owner: owner.to_string(),
                            variant: self.source.text(name).to_string(),
                            renamed,
                            doc: doc.join(" "),
                            line: self.source.line(child),
                        });
                    }
                    doc.clear();
                    renamed = None;
                }
                _ => {}
            }
        }
    }

    fn value_item(&mut self, node: Node, attributes: &[Node], scope: &Scope) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.source.text(name).to_string();
        let mut inner = scope.clone();
        inner.symbol = self.add_symbol(node, attributes, &name, SymbolKind::Value, scope);

        if let Some(value) = node.child_by_field_name("value") {
            if value.kind().ends_with("string_literal") {
                let text = self.source.string(value);
                self.symbol(&inner)
                    .entries
                    .insert("value".to_string(), text);
            } else if self.reads_package_handlers {
                self.listed_names(value, &inner);
            }
            self.node(value, &[], &inner);
        }
        if let Some(kind) = node.child_by_field_name("type") {
            self.node(kind, &[], &inner);
        }
    }

    /// `const HANDLERS: &[&str] = &["toolRun"]`
    fn listed_names(&mut self, value: Node, scope: &Scope) {
        let Some(list) = self.source.find(value, "array_expression") else {
            return;
        };

        for item in children(list).filter(|c| c.kind() == "string_literal") {
            let name = self.source.string(item);
            self.symbol(scope).entries.insert(name.clone(), name);
        }
    }

    fn call(&mut self, node: Node, scope: &Scope) {
        let Some(mut function) = node.child_by_field_name("function") else {
            return;
        };
        let line = self.source.line(node);
        let arguments = node.child_by_field_name("arguments");

        if function.kind() == "generic_function" {
            if let Some(types) = function.child_by_field_name("type_arguments") {
                self.items(types, scope);
            }
            if let Some(inner) = function.child_by_field_name("function") {
                function = inner;
            }
        }

        match function.kind() {
            "identifier" | "scoped_identifier" => {
                let name = self.source.path(function);
                self.flag_dynamic_sql(&name, arguments, scope);
                self.symbol(scope).calls.push(Call {
                    name,
                    receiver: None,
                    line,
                    in_macro: false,
                });
            }
            "field_expression" => {
                let name = function
                    .child_by_field_name("field")
                    .map(|f| self.source.text(f).to_string())
                    .unwrap_or_default();
                let value = function.child_by_field_name("value");
                let receiver = value.map(|v| self.receiver(v));

                if name == "route"
                    && let Some(arguments) = arguments
                {
                    self.router_line(arguments, scope);
                }

                // The method's own line: long chains span many.
                let line = function
                    .child_by_field_name("field")
                    .map_or(line, |f| self.source.line(f));
                self.symbol(scope).calls.push(Call {
                    name,
                    receiver,
                    line,
                    in_macro: false,
                });

                if let Some(value) = value {
                    self.node(value, &[], scope);
                }
            }
            _ => self.node(function, &[], scope),
        }

        if let Some(arguments) = arguments {
            self.items(arguments, scope);
        }
    }

    /// SQL passed to sqlx as anything but a literal cannot be read here.
    fn flag_dynamic_sql(&mut self, name: &str, arguments: Option<Node>, scope: &Scope) {
        let builds_text = name.ends_with("QueryBuilder::new");
        let runs_text = matches!(
            name,
            "sqlx::query"
                | "sqlx::query_as"
                | "sqlx::query_scalar"
                | "sqlx::raw_sql"
                | "sqlx::query_with"
                | "sqlx::query_as_with"
        );
        if !runs_text && !builds_text {
            return;
        }

        let first = arguments.and_then(|a| children(a).find(Node::is_named));
        let is_literal = first.is_some_and(|f| f.kind().ends_with("string_literal"));
        if builds_text || !is_literal {
            let line = arguments.map_or(0, |a| self.source.line(a));
            self.symbol(scope).dynamic_sql.push(line);
        }
    }

    /// Names what a method is called on, as far as the text says.
    fn receiver(&self, node: Node) -> String {
        match node.kind() {
            "self" => "self".to_string(),
            "identifier" => self.source.text(node).to_string(),
            "field_expression" => {
                let value = node.child_by_field_name("value");
                let field = node.child_by_field_name("field");
                match (value, field) {
                    (Some(value), Some(field)) if value.kind() == "self" => {
                        format!("self.{}", self.source.text(field))
                    }
                    _ => "?".to_string(),
                }
            }
            "reference_expression"
            | "parenthesized_expression"
            | "try_expression"
            | "await_expression"
            | "unary_expression" => children(node)
                .find(Node::is_named)
                .map_or_else(|| "?".to_string(), |inner| self.receiver(inner)),
            "call_expression" => {
                let function = node.child_by_field_name("function");
                match function {
                    // `x.clone().run()` runs on `x`.
                    Some(f) if f.kind() == "field_expression" => {
                        let field = f.child_by_field_name("field");
                        let keeps_type = field.is_some_and(|field| {
                            matches!(self.source.text(field), "clone" | "as_ref" | "borrow")
                        });
                        match f.child_by_field_name("value") {
                            Some(value) if keeps_type => self.receiver(value),
                            _ => "?".to_string(),
                        }
                    }
                    // `Type::new().run()` runs on `Type`.
                    Some(f) if f.kind() == "scoped_identifier" => {
                        constructor_type(&self.source.path(f))
                            .map_or_else(|| "?".to_string(), |t| format!("type {t}"))
                    }
                    _ => "?".to_string(),
                }
            }
            _ => "?".to_string(),
        }
    }

    fn local_type(&mut self, node: Node, scope: &Scope) {
        let Some(pattern) = node.child_by_field_name("pattern") else {
            return;
        };
        let name = self.source.bound_name(pattern);
        let types = if let Some(kind) = node.child_by_field_name("type") {
            self.source.type_names(kind)
        } else {
            let mut value = node.child_by_field_name("value");
            while let Some(v) = value
                && matches!(v.kind(), "try_expression" | "await_expression")
            {
                value = children(v).find(Node::is_named);
            }

            match value {
                Some(v) if v.kind() == "struct_expression" => v
                    .child_by_field_name("name")
                    .map(|n| self.source.type_names(n))
                    .unwrap_or_default(),
                Some(v) if v.kind() == "call_expression" => v
                    .child_by_field_name("function")
                    .filter(|f| f.kind() == "scoped_identifier")
                    .and_then(|f| constructor_type(&self.source.path(f)))
                    .into_iter()
                    .collect(),
                _ => Vec::new(),
            }
        };

        // An unknown local shadows a parameter of the same name.
        self.symbol(scope).receiver_types.insert(name, types);
    }

    /// `.route("/path", get(list).post(create))`
    fn router_line(&mut self, arguments: Node, scope: &Scope) {
        let mut named = children(arguments).filter(Node::is_named);
        let (Some(path), Some(service)) = (named.next(), named.next()) else {
            return;
        };
        if !path.kind().ends_with("string_literal") {
            return;
        }

        let path = self.source.string(path);
        let mut next = Some(service);
        while let Some(node) = next {
            next = None;
            if node.kind() != "call_expression" {
                break;
            }
            let Some(function) = node.child_by_field_name("function") else {
                break;
            };
            let verb = match function.kind() {
                "field_expression" => {
                    next = function.child_by_field_name("value");
                    function
                        .child_by_field_name("field")
                        .map(|f| self.source.text(f).to_string())
                }
                _ => Some(self.source.path(function)),
            };
            let verb = verb
                .as_deref()
                .and_then(|v| v.rsplit("::").next())
                .filter(|v| VERBS.contains(v))
                .map(str::to_uppercase);
            let handler = node
                .child_by_field_name("arguments")
                .and_then(|a| children(a).find(Node::is_named))
                .map(|h| self.source.path(h));

            if let Some(verb) = verb {
                let line = self.source.line(node);
                self.symbol(scope).routes.push(ServedRoute {
                    verb,
                    path: path.clone(),
                    operation_id: None,
                    full_path: false,
                    handler,
                    line,
                });
            }
        }
    }

    fn match_arm(&mut self, node: Node, scope: &Scope) {
        let pattern = node.child_by_field_name("pattern");
        let literal = pattern
            .and_then(|p| children(p).find(|c| c.kind() == "string_literal"))
            .map(|l| self.source.string(l))
            .filter(|_| self.reads_package_handlers)
            .filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric()));
        self.summary_arm(node, scope);
        let before = self.symbol(scope).calls.len();
        self.items(node, scope);

        if let Some(literal) = literal {
            let line = self.source.line(node);
            let symbol = self.symbol(scope);
            let calls = symbol.calls[before..].to_vec();
            symbol.arms.push(Arm {
                literal,
                calls,
                line,
            });
        }
    }

    /// `Capability::TasksRead => "Read visible tasks."`
    fn summary_arm(&mut self, node: Node, scope: &Scope) {
        let variant = node
            .child_by_field_name("pattern")
            .and_then(|p| children(p).find(|c| c.kind() == "scoped_identifier"))
            .and_then(|p| p.child_by_field_name("name"));
        let mut value = node.child_by_field_name("value");
        // A long text is wrapped in a block.
        if let Some(block) = value.filter(|v| v.kind() == "block") {
            value = children(block).next();
        }

        if let (true, Some(variant), Some(value)) = (self.reads_package_handlers, variant, value)
            && value.kind() == "string_literal"
        {
            let variant = self.source.text(variant).to_string();
            let text = self.source.string(value);
            self.symbol(scope).entries.insert(variant, text);
        }
    }

    fn string(&mut self, node: Node, scope: &Scope) {
        let text = self.source.string(node);
        let line = self.source.line(node);

        if sql::looks_like_sql(&text) {
            let tables = sql::table_uses(&text, line);
            self.symbol(scope).tables.extend(tables);
        } else if super::source::is_address(&text) {
            self.symbol(scope)
                .url_texts
                .insert(Text { value: text, line });
        }
    }

    fn macro_call(&mut self, node: Node, scope: &Scope) {
        let name = node
            .child_by_field_name("macro")
            .map(|m| self.source.path(m))
            .unwrap_or_default();
        let short = name.rsplit("::").next().unwrap_or_default().to_string();
        let Some(tokens) = children(node).find(|c| c.kind() == "token_tree") else {
            return;
        };
        let line = self.source.line(node);

        let level = if LOG_LEVELS.contains(&short.as_str()) {
            Some(short.clone())
        } else if short.ends_with("_span") || short == "span" {
            Some("span".to_string())
        } else {
            None
        };
        if let Some(level) = level {
            let message = self.log_message(tokens);
            self.symbol(scope).logs.insert(Log {
                level,
                message,
                line,
            });
        }

        if short.starts_with("query_file") || short.starts_with("include_") {
            let file = children(tokens).find(|c| c.kind().ends_with("string_literal"));
            if let Some(file) = file {
                let value = self.source.string(file);
                self.symbol(scope).files.insert(Text { value, line });
            }
        }

        if short == "topics" {
            self.topic_entries(tokens, scope);
        }

        self.macro_tokens(tokens, scope);
    }

    /// The first literal that is not the value of a field.
    fn log_message(&self, tokens: Node) -> Option<String> {
        let tokens: Vec<Node> = children(tokens).collect();

        tokens
            .iter()
            .enumerate()
            .find(|(index, token)| {
                token.kind().ends_with("string_literal")
                    && index
                        .checked_sub(1)
                        .and_then(|i| tokens.get(i))
                        .is_none_or(|before| self.source.text(*before) != "=")
            })
            .map(|(_, token)| self.source.string(*token))
    }

    /// `Name => "topic"` pairs of the topic registry.
    fn topic_entries(&mut self, tokens: Node, scope: &Scope) {
        let tokens: Vec<Node> = children(tokens).collect();

        for window in tokens.windows(3) {
            let [name, arrow, topic] = window else {
                continue;
            };
            if name.kind() == "identifier" && self.source.text(*arrow) == "=>" {
                let name = self.source.text(*name).to_string();
                let topic = self.source.string(*topic);
                self.symbol(scope).entries.insert(name, topic);
            }
        }
    }

    /// Macro arguments are raw tokens: `name (` is read as a call.
    fn macro_tokens(&mut self, tree: Node, scope: &Scope) {
        let tokens: Vec<Node> = children(tree).collect();
        let mut path = String::new();
        let mut after_dot = false;

        for (index, token) in tokens.iter().enumerate() {
            let text = self.source.text(*token);
            let next = tokens.get(index + 1).map(|t| self.source.text(*t));

            match token.kind() {
                "identifier" | "self" | "super" | "crate" => {
                    path.push_str(text);
                    if next == Some("::") {
                        path.push_str("::");
                        continue;
                    }

                    let line = self.source.line(*token);
                    if next.is_some_and(|n| n.starts_with('(')) {
                        self.symbol(scope).calls.push(Call {
                            name: std::mem::take(&mut path),
                            receiver: after_dot.then(|| "?".to_string()),
                            line,
                            in_macro: true,
                        });
                    } else if path.contains("::") {
                        let name = std::mem::take(&mut path);
                        self.symbol(scope).uses.insert(NameUse {
                            name,
                            line,
                            builds: false,
                        });
                    } else if !after_dot {
                        let name = std::mem::take(&mut path);
                        self.identifiers[scope.symbol].insert((name, line));
                    }
                    path.clear();
                    after_dot = false;
                }
                "token_tree" => {
                    self.macro_tokens(*token, scope);
                    after_dot = false;
                }
                "string_literal" | "raw_string_literal" => {
                    self.string(*token, scope);
                    after_dot = false;
                }
                _ => {
                    if text != "::" {
                        path.clear();
                    }
                    after_dot = text == ".";
                }
            }
        }
    }

    fn keep_known_identifiers(&mut self) {
        let mut known: BTreeSet<String> =
            self.facts.imports.iter().map(|i| i.local.clone()).collect();
        known.extend(
            self.facts
                .symbols
                .iter()
                .filter(|s| s.owner.is_none())
                .map(|s| s.short_name().to_string()),
        );

        let identifiers = std::mem::take(&mut self.identifiers);
        for (symbol, names) in self.facts.symbols.iter_mut().zip(identifiers) {
            let own_name = symbol.short_name().to_string();
            let kept = names
                .into_iter()
                .filter(|(name, _)| known.contains(name) && *name != own_name);
            symbol.uses.extend(kept.map(|(name, line)| NameUse {
                name,
                line,
                builds: false,
            }));
        }
    }
}

/// `Type` of `path::Type::new`.
fn constructor_type(path: &str) -> Option<String> {
    let mut parts = path.rsplit("::");
    parts.next()?;
    let owner = parts.next()?;

    owner
        .starts_with(|c: char| c.is_ascii_uppercase())
        .then(|| owner.to_string())
}
