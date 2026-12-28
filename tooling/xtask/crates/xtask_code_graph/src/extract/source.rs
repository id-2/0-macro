//! Reading helpers over a parsed file.

use serde_json::Value;
use tree_sitter::{Language, Node, Parser, Tree};

pub struct Source<'a> {
    text: &'a str,
}

pub fn parse(language: &Language, text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    parser.parse(text, None)
}

pub fn children<'t>(node: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    let mut cursor = node.walk();
    let nodes: Vec<Node<'t>> = node.children(&mut cursor).collect();
    nodes.into_iter()
}

pub fn syntax_errors(node: Node) -> u32 {
    if !node.has_error() {
        return 0;
    }

    let own = u32::from(node.is_error() || node.is_missing());
    own + children(node).map(syntax_errors).sum::<u32>()
}

/// Paths whose code runs only in tests.
pub fn is_test_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let in_test_directory = path.split('/').rev().skip(1).any(|part| {
        matches!(
            part,
            "test" | "tests" | "__tests__" | "e2e" | "testdata" | "fixtures"
        )
    });
    let stem = name.split('.').next().unwrap_or(name);

    in_test_directory
        || matches!(stem, "test" | "tests" | "test_support" | "testing")
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || name.contains(".test.")
        || name.contains(".spec.")
}

/// Strings that name a host or an HTTP path, `{}/path` included.
pub fn is_address(text: &str) -> bool {
    let path = text.strip_prefix("{}").unwrap_or(text);

    text.len() < 300
        && !text.contains(char::is_whitespace)
        && (text.contains("://") || (path.starts_with('/') && path.len() > 1))
}

/// JSON with comments and trailing commas, as in `tsconfig.json`.
pub fn loose_json(text: &str) -> Option<Value> {
    let code = format!("x = {text}");
    let tree = parse(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(), &code)?;
    let source = Source::new(&code);
    let object = source.find(tree.root_node(), "object")?;
    source.json(object)
}

impl<'a> Source<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    pub fn text(&self, node: Node) -> &'a str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    pub fn line(&self, node: Node) -> u32 {
        node.start_position().row as u32 + 1
    }

    pub fn end(&self, node: Node) -> u32 {
        node.end_position().row as u32 + 1
    }

    /// First descendant of a kind, depth first.
    pub fn find<'t>(&self, node: Node<'t>, kind: &str) -> Option<Node<'t>> {
        for child in children(node) {
            if child.kind() == kind {
                return Some(child);
            }
            if let Some(found) = self.find(child, kind) {
                return Some(found);
            }
        }

        None
    }

    /// The content of a string literal, without quotes.
    pub fn string(&self, node: Node) -> String {
        children(node)
            .filter(|c| {
                matches!(
                    c.kind(),
                    "string_content" | "string_fragment" | "escape_sequence"
                )
            })
            .map(|c| match self.text(c) {
                // SQL quotes its names inside a quoted string.
                "\\\"" => "\"",
                text => text,
            })
            .collect()
    }

    fn json(&self, node: Node) -> Option<Value> {
        match node.kind() {
            "object" => children(node)
                .filter(|c| c.kind() == "pair")
                .map(|pair| {
                    let key = self.string(pair.child_by_field_name("key")?);
                    let value = self.json(pair.child_by_field_name("value")?)?;
                    Some((key, value))
                })
                .collect::<Option<serde_json::Map<_, _>>>()
                .map(Value::Object),
            "array" => children(node)
                .filter(|c| c.is_named() && c.kind() != "comment")
                .map(|item| self.json(item))
                .collect::<Option<Vec<_>>>()
                .map(Value::Array),
            "string" => Some(Value::String(self.string(node))),
            _ => serde_json::from_str(self.text(node)).ok(),
        }
    }

    /// A Rust path without its generic arguments: `a::B::<T>::c` is `a::B::c`.
    pub fn path(&self, node: Node) -> String {
        match node.kind() {
            "scoped_identifier" | "scoped_type_identifier" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| self.text(n))
                    .unwrap_or_default();
                match node.child_by_field_name("path") {
                    Some(path) => format!("{}::{name}", self.path(path)),
                    None => name.to_string(),
                }
            }
            "generic_type" | "generic_type_with_turbofish" => node
                .child_by_field_name("type")
                .map(|t| self.path(t))
                .unwrap_or_default(),
            "generic_function" => node
                .child_by_field_name("function")
                .map(|f| self.path(f))
                .unwrap_or_default(),
            "bracketed_type" => children(node)
                .find(Node::is_named)
                .map(|inner| self.path(inner))
                .unwrap_or_default(),
            // `<T as Trait>::method` calls the trait's method.
            "qualified_type" => node
                .child_by_field_name("alias")
                .map(|t| self.path(t))
                .unwrap_or_default(),
            _ => self.text(node).to_string(),
        }
    }

    /// The name a simple pattern binds; the whole text of any other.
    pub fn bound_name(&self, pattern: Node) -> String {
        match pattern.kind() {
            "mut_pattern" | "ref_pattern" | "reference_pattern" => children(pattern)
                .filter(Node::is_named)
                .last()
                .map_or_else(String::new, |inner| self.bound_name(inner)),
            // `State(service): State<Service>`
            "tuple_struct_pattern" => children(pattern)
                .filter(Node::is_named)
                .nth(1)
                .map_or_else(String::new, |inner| self.bound_name(inner)),
            _ => self.text(pattern).to_string(),
        }
    }

    /// Every type name in a type, outermost first.
    pub fn type_names(&self, node: Node) -> Vec<String> {
        let mut names = Vec::new();
        self.collect_type_names(node, &mut names);
        names
    }

    fn collect_type_names(&self, node: Node, names: &mut Vec<String>) {
        match node.kind() {
            "type_identifier" => names.push(self.text(node).to_string()),
            "scoped_type_identifier" => {
                if let Some(name) = node.child_by_field_name("name") {
                    names.push(self.text(name).to_string());
                }
            }
            _ => {
                for child in children(node) {
                    self.collect_type_names(child, names);
                }
            }
        }
    }
}
