//! Turns one file into facts.

mod rust;
mod source;
mod typescript;

pub use source::loose_json;

use crate::facts::FileFacts;

/// How a file takes part in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Rust,
    TypeScript,
}

pub fn language(path: &str) -> Option<Language> {
    let extension = path.rsplit('.').next()?;

    match extension {
        "rs" => Some(Language::Rust),
        "ts" | "tsx" | "mts" | "cts" => Some(Language::TypeScript),
        _ => None,
    }
}

/// `None` when the parser gives up on the whole file.
pub fn extract(path: &str, text: &str) -> Option<FileFacts> {
    match language(path)? {
        Language::Rust => rust::extract(path, text),
        Language::TypeScript => typescript::extract(path, text),
    }
}
