//! Server module of `rox.russian-glossary` (B17, release 0.1.1).
//!
//! Pure local glossary lookup for third-party extension descriptions, commands,
//! and hints. Never makes network calls, never accepts logs, field values,
//! chat messages, or code blocks (`NOT_ELIGIBLE`).
//!
//! Policy semantics adapted from g94590/bb-plugin-russian (MIT,
//! Copyright (c) 2026 Vitalli Fotich). Notice: `extensions/rox.russian-glossary/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const PACKAGE_ID: &str = "rox.russian-glossary";
pub const VERSION: &str = "0.1.1";
pub const MAX_ENTRY_CHARS: usize = 2400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    ExtensionDescription,
    CommandTitle,
    ToolHint,
    SettingLabel,
    Log,
    FieldValue,
    ChatMessage,
    CodeBlock,
}

impl SourceKind {
    pub fn is_eligible(self) -> bool {
        matches!(
            self,
            Self::ExtensionDescription | Self::CommandTitle | Self::ToolHint | Self::SettingLabel
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryResult {
    pub status: String,
    pub original: String,
    pub russian: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlossaryErr {
    pub code: &'static str,
    pub detail: String,
}

impl GlossaryErr {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// Extracts backtick-enclosed command fragments that must be preserved verbatim.
pub fn backtick_fragments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else { break };
        out.push(format!("`{}`", &after[..end]));
        rest = &after[end + 1..];
    }
    out
}

pub fn preserves_protected(source: &str, russian: &str, protected_names: &[&str]) -> bool {
    for frag in backtick_fragments(source) {
        if !russian.contains(&frag) {
            return false;
        }
    }
    for name in protected_names {
        if source.contains(name) && !russian.contains(name) {
            return false;
        }
    }
    true
}

#[derive(Default)]
pub struct LocalGlossaryStore {
    pub user_entries: BTreeMap<String, String>,
    pub meta: BTreeMap<String, Value>,
}

pub struct RussianGlossary;

impl RussianGlossary {
    pub const HANDLERS: &'static [&'static str] = &["toolGlossaryLookup", "migrateToV1"];

    const BUNDLED: &'static [(&'static str, &'static str)] = &[
        (
            "Run `rox sync --all` with GitHub.",
            "Запустите `rox sync --all` для синхронизации с GitHub.",
        ),
        (
            "Connect an MCP server over HTTPS using OAuth.",
            "Подключите сервер MCP по протоколу HTTPS с использованием OAuth.",
        ),
    ];

    const PROTECTED_BRANDS: &'static [&'static str] = &["GitHub", "Rox", "MCP", "HTTPS", "OAuth"];

    pub fn lookup(
        store: &LocalGlossaryStore,
        source_kind: SourceKind,
        original: &str,
    ) -> Result<GlossaryResult, GlossaryErr> {
        if !source_kind.is_eligible() {
            return Err(GlossaryErr::new(
                "NOT_ELIGIBLE",
                "logs, field values, chat messages and code blocks are excluded",
            ));
        }
        let clean = original.trim();
        if clean.chars().count() > MAX_ENTRY_CHARS {
            return Err(GlossaryErr::new(
                "ENTRY_TOO_LONG",
                "text exceeds 2400 characters",
            ));
        }
        if let Some(ru) = store.user_entries.get(clean)
            && preserves_protected(clean, ru, Self::PROTECTED_BRANDS)
        {
            return Ok(GlossaryResult {
                status: "translated".to_owned(),
                original: clean.to_owned(),
                russian: Some(ru.clone()),
            });
        }
        for (en, ru) in Self::BUNDLED {
            if *en == clean && preserves_protected(clean, ru, Self::PROTECTED_BRANDS) {
                return Ok(GlossaryResult {
                    status: "translated".to_owned(),
                    original: clean.to_owned(),
                    russian: Some((*ru).to_owned()),
                });
            }
        }
        Ok(GlossaryResult {
            status: "no_translation".to_owned(),
            original: clean.to_owned(),
            russian: None,
        })
    }

    pub fn save_user_entry(
        store: &mut LocalGlossaryStore,
        source_kind: SourceKind,
        original: &str,
        russian: &str,
    ) -> Result<(), GlossaryErr> {
        if !source_kind.is_eligible() {
            return Err(GlossaryErr::new("NOT_ELIGIBLE", "source kind excluded"));
        }
        if original.chars().count() > MAX_ENTRY_CHARS || russian.chars().count() > MAX_ENTRY_CHARS {
            return Err(GlossaryErr::new("ENTRY_TOO_LONG", "exceeds 2400 chars"));
        }
        if !preserves_protected(original, russian, Self::PROTECTED_BRANDS) {
            return Err(GlossaryErr::new(
                "FRAGMENT_LOST",
                "protected command or brand name missing from Russian wording",
            ));
        }
        store
            .user_entries
            .insert(original.trim().to_owned(), russian.trim().to_owned());
        Ok(())
    }

    pub fn migrate_to_v1(store: &mut LocalGlossaryStore) -> usize {
        let count = store.user_entries.len();
        store.meta.insert(
            "meta/data_version".to_owned(),
            json!({ "version": 1, "entries": count }),
        );
        count
    }
}
