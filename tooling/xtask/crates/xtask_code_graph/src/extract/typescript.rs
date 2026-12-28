//! Facts of one TypeScript or TSX file.

use std::collections::{BTreeMap, BTreeSet};

use tree_sitter::Node;

use super::source::{self, Source, children, is_test_path};
use crate::facts::{
    Arm, BASE_CLASS, Call, FileFacts, Import, Log, NameUse, Request, Symbol, SymbolKind, Text,
};
use crate::sql;

/// The one table of backend hosts in the web app.
const HOST_TABLE: &str = "SERVER_HOSTS";
const DEFAULT_EXPORT: &str = "default";

struct Walk<'a> {
    source: Source<'a>,
    facts: FileFacts,
    identifiers: Vec<BTreeSet<(String, u32)>>,
    /// Constants that hold a host and maybe the start of a path.
    addresses: BTreeMap<String, Address>,
}

#[derive(Clone, Default)]
struct Address {
    host: Option<String>,
    path: String,
}

#[derive(Clone, Copy)]
struct Scope {
    symbol: usize,
    in_tests: bool,
}

pub fn extract(path: &str, text: &str) -> Option<FileFacts> {
    let language = if path.ends_with("x") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let tree = source::parse(&language.into(), text)?;
    let root = tree.root_node();
    let mut walk = Walk {
        source: Source::new(text),
        facts: FileFacts {
            syntax_errors: source::syntax_errors(root),
            ..FileFacts::default()
        },
        identifiers: Vec::new(),
        addresses: BTreeMap::new(),
    };

    let name = path.rsplit('/').next().unwrap_or(path);
    let runs_tests = name.contains(".test.") || name.contains(".spec.");
    let kind = if runs_tests {
        SymbolKind::Test
    } else {
        SymbolKind::Module
    };
    let in_tests = is_test_path(path);
    let mut module = Symbol::new("<module>", kind, 1, walk.source.end(root));
    module.in_tests = in_tests;
    let symbol = walk.push(module);

    let scope = Scope { symbol, in_tests };
    walk.collect_addresses(root);
    for statement in children(root) {
        walk.statement(statement, scope);
    }
    walk.keep_known_identifiers();

    Some(walk.facts)
}

impl Walk<'_> {
    fn push(&mut self, symbol: Symbol) -> usize {
        self.facts.symbols.push(symbol);
        self.identifiers.push(BTreeSet::new());
        self.facts.symbols.len() - 1
    }

    fn symbol(&mut self, scope: Scope) -> &mut Symbol {
        &mut self.facts.symbols[scope.symbol]
    }

    fn add_symbol(&mut self, name: String, kind: SymbolKind, node: Node, scope: Scope) -> Scope {
        let mut symbol = Symbol::new(name, kind, self.source.line(node), self.source.end(node));
        symbol.in_tests = scope.in_tests;

        Scope {
            symbol: self.push(symbol),
            ..scope
        }
    }

    fn statement(&mut self, node: Node, scope: Scope) {
        match node.kind() {
            "import_statement" => self.import(node),
            "export_statement" => self.export(node, scope),
            "comment" => {}
            _ if self.declaration(node, scope).is_empty() => self.node(node, scope),
            _ => {}
        }
    }

    /// Adds the symbols a top-level declaration makes and returns their names.
    fn declaration(&mut self, node: Node, scope: Scope) -> Vec<String> {
        let name = node
            .child_by_field_name("name")
            .map(|n| self.source.text(n).to_string());

        match (node.kind(), name) {
            ("function_declaration" | "generator_function_declaration", Some(name)) => {
                let inner = self.add_symbol(name.clone(), SymbolKind::Function, node, scope);
                self.parts(node, inner);
                vec![name]
            }
            ("class_declaration" | "abstract_class_declaration", Some(name)) => {
                self.class(node, &name, scope);
                vec![name]
            }
            (
                "interface_declaration" | "type_alias_declaration" | "enum_declaration",
                Some(name),
            ) => {
                let inner = self.add_symbol(name.clone(), SymbolKind::Type, node, scope);
                self.parts(node, inner);
                vec![name]
            }
            ("lexical_declaration" | "variable_declaration", _) => {
                let declarators: Vec<Node> = children(node)
                    .filter(|c| c.kind() == "variable_declarator")
                    .collect();
                declarators
                    .into_iter()
                    .flat_map(|declarator| self.variable(declarator, node, scope))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn class(&mut self, node: Node, name: &str, scope: Scope) {
        let class = self.add_symbol(name.to_string(), SymbolKind::Type, node, scope);
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };

        for part in children(node).filter(|c| c.kind() == "class_heritage") {
            let base = children(part)
                .find(|c| c.kind() == "extends_clause")
                .and_then(|c| c.child_by_field_name("value"))
                .map(|value| self.dotted(value));
            self.symbol(class)
                .receiver_types
                .insert(BASE_CLASS.to_string(), base.into_iter().collect());
            self.node(part, class);
        }

        for member in children(body) {
            self.fields(member, class);
            let member_name = member
                .child_by_field_name("name")
                .map(|n| self.source.text(n).to_string());
            match (member.kind(), member_name) {
                (
                    "method_definition" | "public_field_definition" | "abstract_method_signature",
                    Some(member_name),
                ) => {
                    let full = format!("{name}.{member_name}");
                    let inner = self.add_symbol(full, SymbolKind::Function, member, class);
                    self.symbol(inner).owner = Some(name.to_string());
                    self.parts(member, inner);
                }
                _ => self.node(member, class),
            }
        }
    }

    /// Types of the fields a member declares: `a: A`, `constructor(private a: A)`.
    fn fields(&mut self, member: Node, class: Scope) {
        if member.kind() == "public_field_definition" {
            self.binding(member, "name", class);
        }

        let parameters = member.child_by_field_name("parameters");
        for parameter in parameters.iter().flat_map(|p| children(*p)) {
            if children(parameter)
                .any(|c| matches!(c.kind(), "accessibility_modifier" | "readonly"))
            {
                self.binding(parameter, "pattern", class);
            }
        }
    }

    /// Records the class a name holds, when a type or `new` says so.
    fn binding(&mut self, node: Node, name_field: &str, scope: Scope) {
        let Some(name) = node.child_by_field_name(name_field) else {
            return;
        };
        let name = self.source.text(name).to_string();

        let mut types = Vec::new();
        if let Some(kind) = node.child_by_field_name("type") {
            self.outer_types(kind, &mut types);
        } else if let Some(class) = node
            .child_by_field_name("value")
            .filter(|v| v.kind() == "new_expression")
            .and_then(|v| v.child_by_field_name("constructor"))
        {
            types.push(self.dotted(class));
        }

        // Closures of one symbol may use a name for different things.
        let known = self.symbol(scope).receiver_types.entry(name).or_default();
        for kind in types {
            if !known.contains(&kind) {
                known.push(kind);
            }
        }
    }

    /// `A | undefined` holds an `A`; `Promise<A>` and `A[]` do not.
    fn outer_types(&self, node: Node, types: &mut Vec<String>) {
        match node.kind() {
            "type_identifier" => types.push(self.source.text(node).to_string()),
            "generic_type" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.outer_types(name, types);
                }
            }
            "type_annotation" | "union_type" | "intersection_type" | "parenthesized_type" => {
                for part in children(node) {
                    self.outer_types(part, types);
                }
            }
            _ => {}
        }
    }

    fn variable(&mut self, declarator: Node, statement: Node, scope: Scope) -> Vec<String> {
        let Some(pattern) = declarator.child_by_field_name("name") else {
            return Vec::new();
        };

        let names = self.pattern_names(pattern);
        let value = declarator.child_by_field_name("value").map(unwrap_value);
        let is_function =
            value.is_some_and(|v| matches!(v.kind(), "arrow_function" | "function_expression"));
        let kind = if is_function {
            SymbolKind::Function
        } else {
            SymbolKind::Value
        };

        // `const [a, b] = make()` is one symbol per name with the same content.
        for name in &names {
            let inner = self.add_symbol(name.clone(), kind, statement, scope);
            if let Some(kind) = declarator.child_by_field_name("type") {
                self.node(kind, inner);
            }

            match value {
                Some(object) if object.kind() == "object" => self.object(object, name, inner),
                Some(value) => self.node(value, inner),
                None => {}
            }
        }

        names
    }

    fn pattern_names(&self, pattern: Node) -> Vec<String> {
        match pattern.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                vec![self.source.text(pattern).to_string()]
            }
            "pair_pattern" => pattern
                .child_by_field_name("value")
                .map(|v| self.pattern_names(v))
                .unwrap_or_default(),
            "assignment_pattern" | "object_assignment_pattern" => pattern
                .child_by_field_name("left")
                .map(|v| self.pattern_names(v))
                .unwrap_or_default(),
            "object_pattern" | "array_pattern" | "rest_pattern" => children(pattern)
                .flat_map(|c| self.pattern_names(c))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A top-level object: members that run code are symbols of their own.
    fn object(&mut self, object: Node, name: &str, scope: Scope) {
        for member in children(object) {
            let key = match member.kind() {
                "pair" => member.child_by_field_name("key"),
                "method_definition" => member.child_by_field_name("name"),
                _ => None,
            };
            let key = key.map(|k| self.key(k));
            let value = member.child_by_field_name("value").map(unwrap_value);

            if let (Some(key), Some(value)) = (&key, value)
                && value.kind() == "string"
            {
                let text = self.source.string(value);
                self.symbol(scope).entries.insert(key.clone(), text);
            }

            let runs_code = member.kind() == "method_definition"
                || value.is_some_and(|v| {
                    matches!(
                        v.kind(),
                        "arrow_function" | "function_expression" | "call_expression"
                    )
                });
            match key {
                Some(key) if runs_code => {
                    let full = format!("{name}.{key}");
                    let inner = self.add_symbol(full, SymbolKind::Function, member, scope);
                    self.symbol(inner).owner = Some(name.to_string());
                    self.parts(member, inner);
                }
                _ => self.node(member, scope),
            }
        }
    }

    fn key(&self, node: Node) -> String {
        if node.kind() == "string" {
            self.source.string(node)
        } else {
            self.source.text(node).to_string()
        }
    }

    fn import(&mut self, node: Node) {
        let Some(from) = node.child_by_field_name("source") else {
            return;
        };
        let from = self.source.string(from);
        let type_only = children(node).any(|c| c.kind() == "type");
        let line = self.source.line(node);
        let mut names = Vec::new();

        for clause in children(node).filter(|c| c.kind() == "import_clause") {
            for part in children(clause) {
                match part.kind() {
                    "identifier" => {
                        names.push((self.source.text(part).to_string(), DEFAULT_EXPORT.into()));
                    }
                    "namespace_import" => {
                        if let Some(name) = children(part).find(|c| c.kind() == "identifier") {
                            names.push((self.source.text(name).to_string(), "*".to_string()));
                        }
                    }
                    "named_imports" => {
                        for specifier in children(part).filter(|c| c.kind() == "import_specifier") {
                            names.extend(self.specifier(specifier).map(|(from, to)| (to, from)));
                        }
                    }
                    _ => {}
                }
            }
        }

        // An import for its side effects binds nothing.
        if names.is_empty() {
            names.push((String::new(), String::new()));
        }
        for (local, exported) in names {
            self.facts.imports.push(Import {
                local,
                from: from.clone(),
                exported,
                type_only,
                line,
            });
        }
    }

    /// `name as alias` of an import or export list.
    fn specifier(&self, node: Node) -> Option<(String, String)> {
        let name = self.key(node.child_by_field_name("name")?);
        let alias = node
            .child_by_field_name("alias")
            .map_or_else(|| name.clone(), |a| self.key(a));

        Some((name, alias))
    }

    fn export(&mut self, node: Node, scope: Scope) {
        let from = node
            .child_by_field_name("source")
            .map(|s| self.source.string(s));
        let is_default = children(node).any(|c| c.kind() == DEFAULT_EXPORT);

        if let Some(declaration) = node.child_by_field_name("declaration") {
            let names = self.declaration(declaration, scope);
            for name in names {
                let exported = if is_default {
                    DEFAULT_EXPORT.to_string()
                } else {
                    name.clone()
                };
                self.facts.exports.insert(exported, name);
            }
            return;
        }

        if let Some(value) = node.child_by_field_name("value") {
            if value.kind() == "identifier" {
                let name = self.source.text(value).to_string();
                self.facts.exports.insert(DEFAULT_EXPORT.into(), name);
            } else {
                let inner = self.add_symbol(DEFAULT_EXPORT.into(), SymbolKind::Value, node, scope);
                self.node(value, inner);
                self.facts
                    .exports
                    .insert(DEFAULT_EXPORT.into(), DEFAULT_EXPORT.into());
            }
            return;
        }

        let line = self.source.line(node);
        let mut forwarded = Vec::new();
        let mut lists_names = false;
        for part in children(node) {
            match part.kind() {
                "export_clause" => {
                    lists_names = true;
                    let specifiers = children(part).filter(|c| c.kind() == "export_specifier");
                    forwarded.extend(specifiers.filter_map(|s| self.specifier(s)));
                }
                "namespace_export" => {
                    lists_names = true;
                    if let Some(name) = children(part).find(|c| c.kind() == "identifier") {
                        forwarded.push(("*".to_string(), self.source.text(name).to_string()));
                    }
                }
                _ => {}
            }
        }

        match from {
            Some(from) if !lists_names => self.facts.glob_exports.push(from),
            Some(from) => {
                for (exported, name) in forwarded {
                    // A name no code in this file can refer to.
                    let local = format!("{name} from {from}");
                    self.facts.exports.insert(name, local.clone());
                    self.facts.imports.push(Import {
                        local,
                        from: from.clone(),
                        exported,
                        type_only: false,
                        line,
                    });
                }
            }
            None => {
                for (local, exported) in forwarded {
                    self.facts.exports.insert(exported, local);
                }
            }
        }
    }

    /// Visits a declaration without counting its own name as a use.
    fn parts(&mut self, node: Node, scope: Scope) {
        let name = node
            .child_by_field_name("name")
            .or_else(|| node.child_by_field_name("key"));

        for child in children(node).filter(|c| Some(*c) != name) {
            self.node(child, scope);
        }
    }

    fn node(&mut self, node: Node, scope: Scope) {
        match node.kind() {
            "comment" => {}
            "identifier" | "type_identifier" | "shorthand_property_identifier" => {
                let name = self.source.text(node).to_string();
                let line = self.source.line(node);
                self.identifiers[scope.symbol].insert((name, line));
            }
            "member_expression" => {
                self.member_use(node, scope);
                if let Some(object) = node.child_by_field_name("object") {
                    self.node(object, scope);
                }
            }
            "call_expression" => self.call(node, scope),
            "required_parameter" | "optional_parameter" => {
                self.binding(node, "pattern", scope);
                self.all(node, scope);
            }
            "variable_declarator" => {
                self.binding(node, "name", scope);
                self.all(node, scope);
            }
            "new_expression" => {
                if let Some(constructor) = node.child_by_field_name("constructor") {
                    let name = self.dotted(constructor);
                    let line = self.source.line(node);
                    self.symbol(scope).uses.insert(NameUse {
                        name,
                        line,
                        builds: true,
                    });
                }
                self.all(node, scope);
            }
            "string" => {
                let text = self.source.string(node);
                self.text(text, node, scope);
            }
            "template_string" => self.template(node, None, scope),
            "pair" => {
                let is_handlers = node
                    .child_by_field_name("key")
                    .is_some_and(|k| self.source.text(k) == "handlers");
                let value = node.child_by_field_name("value");
                if let Some(value) = value.filter(|v| is_handlers && v.kind() == "object") {
                    self.handlers(value, scope);
                }
                self.parts(node, scope);
            }
            "jsx_attribute" => {
                // The attribute's name is not an identifier in scope.
                for child in children(node).skip(1) {
                    self.node(child, scope);
                }
            }
            _ => self.all(node, scope),
        }
    }

    fn all(&mut self, node: Node, scope: Scope) {
        for child in children(node) {
            self.node(child, scope);
        }
    }

    fn member_use(&mut self, node: Node, scope: Scope) {
        let name = self.dotted(node);
        if name.starts_with('?') {
            return;
        }

        let line = self.source.line(node);
        self.symbol(scope).uses.insert(NameUse {
            name,
            line,
            builds: false,
        });
    }

    /// `a.b.c` as text, or `?` when part of it is computed.
    fn dotted(&self, node: Node) -> String {
        match node.kind() {
            "identifier" | "this" | "type_identifier" => self.source.text(node).to_string(),
            "member_expression" => {
                let object = node.child_by_field_name("object");
                let property = node.child_by_field_name("property");
                match (object, property) {
                    (Some(object), Some(property)) => {
                        format!("{}.{}", self.dotted(object), self.source.text(property))
                    }
                    _ => "?".to_string(),
                }
            }
            "non_null_expression" | "parenthesized_expression" => children(node)
                .find(Node::is_named)
                .map_or_else(|| "?".to_string(), |inner| self.dotted(inner)),
            _ => "?".to_string(),
        }
    }

    fn call(&mut self, node: Node, scope: Scope) {
        let Some(function) = node.child_by_field_name("function") else {
            return self.all(node, scope);
        };
        let arguments = node.child_by_field_name("arguments");
        let line = self.source.line(node);

        if function.kind() == "import" {
            self.dynamic_import(arguments, scope, line);
            return;
        }

        let full = self.dotted(function);
        let (receiver, name) = match full.rsplit_once('.') {
            Some((receiver, name)) => (Some(receiver.to_string()), name.to_string()),
            None => (None, full.clone()),
        };
        self.console(&full, arguments, line, scope);
        self.command(&name, arguments, line, scope);

        if name != "?" {
            self.symbol(scope).calls.push(Call {
                name,
                receiver,
                line,
                in_macro: false,
            });
        }

        // The callee was recorded as a call; only what it is called on is left.
        match function.kind() {
            "identifier" => {}
            "member_expression" => {
                if let Some(object) = function.child_by_field_name("object") {
                    self.node(object, scope);
                }
            }
            _ => self.node(function, scope),
        }

        for part in children(node).filter(|c| c.kind() == "type_arguments") {
            self.node(part, scope);
        }
        if let Some(arguments) = arguments {
            self.arguments(arguments, scope);
        }
    }

    /// The first argument may be an address whose verb is in the second.
    fn arguments(&mut self, arguments: Node, scope: Scope) {
        if arguments.kind() == "template_string" {
            self.template_sql(arguments, scope);
        }

        let verb = children(arguments)
            .filter(|a| a.kind() == "object")
            .find_map(|options| self.property(options, "method"))
            .filter(|m| m.kind() == "string")
            .map(|m| self.source.string(m).to_uppercase());
        let has_options = children(arguments).any(|a| a.kind() == "object");

        for (index, argument) in children(arguments).filter(Node::is_named).enumerate() {
            // `fetch(url)` without a method is a GET.
            let verb = match (&verb, has_options) {
                (Some(verb), _) => Some(verb.clone()),
                (None, false) => Some("GET".to_string()),
                (None, true) => None,
            };

            match argument.kind() {
                "template_string" if index == 0 => self.template(argument, verb, scope),
                "identifier" if index == 0 => {
                    let name = self.source.text(argument);
                    if let Some(address) = self.addresses.get(name).cloned() {
                        let line = self.source.line(argument);
                        self.request(address, verb, line, scope);
                    }
                    self.node(argument, scope);
                }
                "string" if index == 0 => {
                    let text = self.source.string(argument);
                    if text.starts_with('/') && text.len() > 1 {
                        let line = self.source.line(argument);
                        let address = Address {
                            host: None,
                            path: text.clone(),
                        };
                        self.request(address, verb, line, scope);
                    }
                    self.text(text, argument, scope);
                }
                _ => self.node(argument, scope),
            }
        }
    }

    fn property<'t>(&self, object: Node<'t>, name: &str) -> Option<Node<'t>> {
        children(object)
            .filter(|c| c.kind() == "pair")
            .find(|pair| {
                pair.child_by_field_name("key")
                    .is_some_and(|k| self.key(k) == name)
            })?
            .child_by_field_name("value")
    }

    fn request(&mut self, address: Address, verb: Option<String>, line: u32, scope: Scope) {
        let path = address
            .path
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_string();

        self.symbol(scope).requests.push(Request {
            host: address.host,
            verb,
            path,
            line,
        });
    }

    fn template(&mut self, node: Node, verb: Option<String>, scope: Scope) {
        let address = self.address(node);
        let line = self.source.line(node);

        self.template_sql(node, scope);
        if address.host.is_some() || address.path.starts_with('/') {
            self.request(address, verb, line, scope);
        } else if source::is_address(&address.path) {
            self.symbol(scope).url_texts.insert(Text {
                value: address.path,
                line,
            });
        }

        for part in children(node).filter(|c| c.kind() == "template_substitution") {
            self.all(part, scope);
        }
    }

    /// SQL in a template, tagged or not.
    fn template_sql(&mut self, node: Node, scope: Scope) {
        let text: String = children(node)
            .map(|part| match part.kind() {
                "string_fragment" => self.source.text(part),
                "template_substitution" => sql::COMPUTED,
                _ => "",
            })
            .collect();
        if !sql::looks_like_sql(&text) {
            return;
        }

        let line = self.source.line(node);
        let symbol = self.symbol(scope);
        symbol.tables.extend(sql::table_uses(&text, line));
        if sql::has_computed_table(&text) {
            symbol.dynamic_sql.push(line);
        }
    }

    /// Reads `${host}/path/${id}` as a host and `/path/{}`.
    fn address(&self, node: Node) -> Address {
        let mut address = Address::default();

        for part in children(node) {
            match part.kind() {
                "string_fragment" => address.path.push_str(self.source.text(part)),
                "template_substitution" => {
                    let known = children(part)
                        .find(Node::is_named)
                        .and_then(|value| self.known_address(value));
                    match known {
                        Some(known) if address.path.is_empty() => address = known,
                        _ => address.path.push_str("{}"),
                    }
                }
                _ => {}
            }
        }

        address
    }

    fn known_address(&self, value: Node) -> Option<Address> {
        let host = |name: String| Address {
            host: Some(name),
            path: String::new(),
        };

        match value.kind() {
            "identifier" => self.addresses.get(self.source.text(value)).cloned(),
            "subscript_expression" => {
                let object = value.child_by_field_name("object")?;
                let index = value.child_by_field_name("index")?;
                (self.source.text(object) == HOST_TABLE && index.kind() == "string")
                    .then(|| host(self.source.string(index)))
            }
            "member_expression" => {
                let object = value.child_by_field_name("object")?;
                let property = value.child_by_field_name("property")?;
                (self.source.text(object) == HOST_TABLE)
                    .then(|| host(self.source.text(property).to_string()))
            }
            "template_string" => {
                let address = self.address(value);
                address.host.is_some().then_some(address)
            }
            _ => None,
        }
    }

    /// Constants such as `const BASE = `${SERVER_HOSTS['x']}/y``, at any depth.
    fn collect_addresses(&mut self, node: Node) {
        if node.kind() == "variable_declarator" {
            let name = node.child_by_field_name("name");
            let value = node.child_by_field_name("value").map(unwrap_value);
            if let (Some(name), Some(value)) = (name, value)
                && let Some(address) = self.known_address(value)
            {
                self.addresses
                    .insert(self.source.text(name).to_string(), address);
            }
        }

        for child in children(node) {
            self.collect_addresses(child);
        }
    }

    fn text(&mut self, text: String, node: Node, scope: Scope) {
        let line = self.source.line(node);

        if sql::looks_like_sql(&text) {
            let tables = sql::table_uses(&text, line);
            self.symbol(scope).tables.extend(tables);
        } else if source::is_address(&text) {
            self.symbol(scope)
                .url_texts
                .insert(Text { value: text, line });
        }
    }

    fn dynamic_import(&mut self, arguments: Option<Node>, scope: Scope, line: u32) {
        let from = arguments
            .and_then(|a| children(a).find(|c| c.kind() == "string"))
            .map(|s| self.source.string(s));
        let Some(from) = from else {
            return;
        };

        // What is taken from the module is not known, so it counts whole.
        let local = format!("import {from}");
        self.symbol(scope).uses.insert(NameUse {
            name: local.clone(),
            line,
            builds: false,
        });
        self.facts.imports.push(Import {
            local,
            from,
            exported: "*".to_string(),
            type_only: false,
            line,
        });
    }

    fn console(&mut self, callee: &str, arguments: Option<Node>, line: u32, scope: Scope) {
        let level = match callee.rsplit_once('.') {
            Some(("console", level)) => level,
            Some((logger, level @ ("debug" | "info" | "warn" | "error")))
                if logger.to_ascii_lowercase().ends_with("logger") =>
            {
                level
            }
            Some((telemetry, "startSpan" | "span"))
                if telemetry.to_ascii_lowercase().ends_with("telemetry") =>
            {
                "span"
            }
            _ => return,
        };
        let message = arguments
            .and_then(|a| children(a).find(Node::is_named))
            .filter(|a| a.kind() == "string")
            .map(|a| self.source.string(a));

        self.symbol(scope).logs.insert(Log {
            level: level.to_string(),
            message,
            line,
        });
    }

    /// `registerHotkey({ hotkeyToken, description })` is a user-visible action.
    fn command(&mut self, callee: &str, arguments: Option<Node>, line: u32, scope: Scope) {
        if callee != "registerHotkey" {
            return;
        }
        let Some(options) = arguments.and_then(|a| children(a).find(|c| c.kind() == "object"))
        else {
            return;
        };

        let label = self
            .property(options, "description")
            .and_then(|d| match d.kind() {
                "string" => Some(d),
                _ => self.source.find(d, "string"),
            })
            .map(|s| self.source.string(s))
            .or_else(|| {
                self.property(options, "hotkeyToken")
                    .map(|t| self.source.text(t).to_string())
            });
        if let Some(value) = label {
            self.symbol(scope).commands.insert(Text { value, line });
        }
    }

    /// `handlers: { name: Component }` of an extension package.
    fn handlers(&mut self, object: Node, scope: Scope) {
        for member in children(object) {
            let line = self.source.line(member);
            let (literal, target) = match member.kind() {
                "shorthand_property_identifier" => {
                    let name = self.source.text(member).to_string();
                    (name.clone(), Some(name))
                }
                "pair" => {
                    let Some(key) = member.child_by_field_name("key") else {
                        continue;
                    };
                    let value = member.child_by_field_name("value").map(unwrap_value);
                    let target = value
                        .map(|v| self.dotted(v))
                        .filter(|t| !t.starts_with('?'));
                    (self.key(key), target)
                }
                _ => continue,
            };

            let calls = target
                .map(|name| Call {
                    name,
                    receiver: None,
                    line,
                    in_macro: false,
                })
                .into_iter()
                .collect();
            self.symbol(scope).arms.push(Arm {
                literal,
                calls,
                line,
            });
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
                .map(|s| s.name.clone()),
        );

        let identifiers = std::mem::take(&mut self.identifiers);
        for (symbol, names) in self.facts.symbols.iter_mut().zip(identifiers) {
            let kept = names
                .into_iter()
                .filter(|(name, _)| known.contains(name) && *name != symbol.name);
            symbol.uses.extend(kept.map(|(name, line)| NameUse {
                name,
                line,
                builds: false,
            }));

            // Member chains matter only when they start at something known.
            symbol.uses.retain(|name| {
                let root = name.name.split('.').next().unwrap_or_default();
                root == "this" || known.contains(root) || known.contains(&name.name)
            });
        }
    }
}

/// Strips `as const`, `satisfies T` and parentheses.
fn unwrap_value(mut node: Node) -> Node {
    while matches!(
        node.kind(),
        "as_expression" | "satisfies_expression" | "parenthesized_expression"
    ) {
        let Some(inner) = children(node).find(Node::is_named) else {
            break;
        };
        node = inner;
    }

    node
}
