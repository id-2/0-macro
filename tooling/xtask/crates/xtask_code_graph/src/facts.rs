//! What one file says about itself, before any cross-file resolution.
//!
//! Facts are a pure function of a file's path and bytes, so they are cached by
//! content and two revisions share every unchanged file.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FileFacts {
    pub symbols: Vec<Symbol>,
    pub imports: Vec<Import>,
    /// Modules re-exported whole: `export * from './x'`, `pub use x::*`.
    pub glob_exports: Vec<String>,
    /// Top-level names this file exports, with the local name behind each.
    pub exports: BTreeMap<String, String>,
    /// Enum variants with a serialized name, such as the capability vocabulary.
    pub renamed_variants: Vec<RenamedVariant>,
    /// Regions the parser could not read. Anything in them is invisible.
    pub syntax_errors: u32,
}

/// The key of [`Symbol::receiver_types`] that holds the class a class extends.
pub const BASE_CLASS: &str = "super";

/// One named thing a change can touch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Symbol {
    /// Name inside the file: `outer::Type::method`, `client.list`.
    pub name: String,
    pub kind: SymbolKind,
    pub start: u32,
    pub end: u32,
    /// Test code, including the helpers beside the tests.
    pub in_tests: bool,
    /// The `impl` type or class a method belongs to.
    pub owner: Option<String>,
    /// The trait a method declares or implements.
    pub trait_path: Option<String>,
    pub calls: Vec<Call>,
    pub uses: BTreeSet<NameUse>,
    /// Type names known for a receiver: a parameter, a field, a generic bound.
    pub receiver_types: BTreeMap<String, Vec<String>>,
    pub tables: BTreeSet<TableUse>,
    pub dynamic_sql: Vec<u32>,
    pub requests: Vec<Request>,
    pub routes: Vec<ServedRoute>,
    pub logs: BTreeSet<Log>,
    pub url_texts: BTreeSet<Text>,
    /// Files read at compile time: `query_file!`, `include_str!`.
    pub files: BTreeSet<Text>,
    /// `"literal" => call()` arms: how package handlers are dispatched.
    pub arms: Vec<Arm>,
    /// String values of a constant or an object, for the tables other files read.
    pub entries: BTreeMap<String, String>,
    /// User-visible commands registered here.
    pub commands: BTreeSet<Text>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    TraitMethod,
    Type,
    Value,
    Test,
    /// Code outside any named item.
    Module,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    /// `a::b`, `foo`, or the method name when there is a receiver.
    pub name: String,
    pub receiver: Option<String>,
    pub line: u32,
    /// Read out of a macro's tokens, so the shape is a guess.
    pub in_macro: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NameUse {
    pub name: String,
    pub line: u32,
    /// A value of the type is built here, not only named.
    pub builds: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Import {
    /// Name in this file; `*` for a glob.
    pub local: String,
    /// Rust: the full path. TypeScript: the module.
    pub from: String,
    /// TypeScript: the exported name, `*` for a namespace. Empty in Rust.
    pub exported: String,
    pub type_only: bool,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableAction {
    Reads,
    Writes,
    Deletes,
    /// Marks rows as deleted and keeps them.
    SoftDeletes,
    CreatesTable,
    AltersTable,
    DropsTable,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TableUse {
    pub table: String,
    pub action: TableAction,
    pub line: u32,
}

/// An HTTP call written in this repository's client style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// The host key, such as `contacts` in `SERVER_HOSTS.contacts`.
    pub host: Option<String>,
    pub verb: Option<String>,
    pub path: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServedRoute {
    pub verb: String,
    pub path: String,
    pub operation_id: Option<String>,
    /// `utoipa` names the full path; a router line knows only its own segment.
    pub full_path: bool,
    /// The handler, when the route names another function.
    pub handler: Option<String>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Log {
    pub level: String,
    /// The fixed message or span name; `None` when it is computed.
    pub message: Option<String>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Text {
    pub value: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arm {
    pub literal: String,
    pub calls: Vec<Call>,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenamedVariant {
    pub owner: String,
    pub variant: String,
    pub renamed: String,
    pub doc: String,
    pub line: u32,
}

impl Symbol {
    pub fn new(name: impl Into<String>, kind: SymbolKind, start: u32, end: u32) -> Self {
        Self {
            name: name.into(),
            kind,
            start,
            end,
            in_tests: false,
            owner: None,
            trait_path: None,
            calls: Vec::new(),
            uses: BTreeSet::new(),
            receiver_types: BTreeMap::new(),
            tables: BTreeSet::new(),
            dynamic_sql: Vec::new(),
            requests: Vec::new(),
            routes: Vec::new(),
            logs: BTreeSet::new(),
            url_texts: BTreeSet::new(),
            files: BTreeSet::new(),
            arms: Vec::new(),
            entries: BTreeMap::new(),
            commands: BTreeSet::new(),
        }
    }

    /// The last segment of the name.
    pub fn short_name(&self) -> &str {
        let after_colons = self.name.rsplit("::").next().unwrap_or(&self.name);
        after_colons.rsplit('.').next().unwrap_or(after_colons)
    }
}
