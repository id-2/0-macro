//! Project memory catalog builder (MIT-ported ordering & 3900-char cap from
//! `get-bb/bb` `plugins/memory/server.ts`, Copyright (c) 2026 Michael Yong).

use super::store::MemoryRecord;

pub const DEFAULT_CATALOG_MAX_CHARS: usize = 3900;

/// Builds a bounded summary catalog sorted by `(pinned DESC, importance DESC, updated_at DESC)`.
/// Active records only; returns `None` when there are no active records.
pub fn build_catalog(records: &[MemoryRecord], max_chars: usize) -> Option<String> {
    if records.is_empty() || max_chars == 0 {
        return None;
    }
    let mut sorted: Vec<&MemoryRecord> =
        records.iter().filter(|r| r.deleted_at.is_none()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.importance.cmp(&a.importance))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.name.cmp(&b.name))
    });

    let header = "# Project Memory Catalog\n";
    let mut out = String::from(header);
    for rec in sorted {
        let pin = if rec.pinned { "[pinned] " } else { "" };
        let line = format!(
            "- {pin}[{kind}] {name}: {summary} (source: {src})\n",
            kind = rec.kind.as_str(),
            name = rec.name,
            summary = rec.summary,
            src = rec.source.reference,
        );
        if out.chars().count() + line.chars().count() > max_chars {
            break;
        }
        out.push_str(&line);
    }
    if out == header { None } else { Some(out) }
}
