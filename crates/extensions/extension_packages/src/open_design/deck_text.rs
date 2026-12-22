//! The text a person sees in an Open Design deck, and exact text changes to
//! it. Only text between tags counts: tags, attributes, comments, `<script>`,
//! `<style>` and `<template>` content never match, so a change cannot touch
//! markup or code. A few entities are decoded so the model reads and quotes
//! text as shown; a replacement is written escaped.

use std::ops::Range;

/// Elements whose content is not visible text.
const RAW_TEXT: &[&str] = &["script", "style", "template", "noscript", "title"];

/// One text run between tags: its decoded characters with whitespace
/// collapsed to single spaces and trimmed, as `deck_text` shows them, each
/// with the raw range it came from.
struct TextRun {
    decoded: String,
    /// For each byte of `decoded`, the raw range of the character it is part of.
    raw_of: Vec<Range<usize>>,
}

fn entity(raw: &str) -> Option<(char, usize)> {
    const ENTITIES: &[(&str, char)] = &[
        ("&amp;", '&'),
        ("&lt;", '<'),
        ("&gt;", '>'),
        ("&quot;", '"'),
        ("&#39;", '\''),
        ("&apos;", '\''),
        ("&nbsp;", '\u{a0}'),
    ];
    ENTITIES
        .iter()
        .find(|(name, _)| raw.starts_with(name))
        .map(|(name, ch)| (*ch, name.len()))
}

fn decode_run(html: &str, range: Range<usize>) -> TextRun {
    let mut decoded = String::new();
    let mut raw_of = Vec::new();
    // Raw range of the whitespace since the last visible character.
    let mut space: Option<Range<usize>> = None;
    let mut at = range.start;
    while at < range.end {
        let rest = &html[at..range.end];
        let (ch, len) = match entity(rest) {
            Some(found) => found,
            None => {
                let ch = rest.chars().next().unwrap_or_default();
                (ch, ch.len_utf8())
            }
        };
        let raw = at..at + len;
        at += len;
        if ch.is_whitespace() {
            space = Some(space.map_or(raw.clone(), |run| run.start..raw.end));
            continue;
        }
        if let Some(run) = space.take()
            && !decoded.is_empty()
        {
            decoded.push(' ');
            raw_of.push(run);
        }
        for _ in 0..ch.len_utf8() {
            raw_of.push(raw.clone());
        }
        decoded.push(ch);
    }
    TextRun { decoded, raw_of }
}

/// The text runs of a deck, in document order.
fn text_runs(html: &str) -> Vec<(Range<usize>, TextRun)> {
    let bytes = html.as_bytes();
    let mut runs = Vec::new();
    let mut at = 0;
    let mut text_start = 0;
    while at < bytes.len() {
        if bytes[at] != b'<' {
            at += 1;
            continue;
        }
        if text_start < at {
            runs.push((text_start..at, decode_run(html, text_start..at)));
        }
        let rest = &html[at..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map_or(html.len(), |end| at + end + 3)
        } else {
            let close = rest.find('>').map_or(html.len(), |end| at + end + 1);
            let name: String = rest[1..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            if RAW_TEXT.contains(&name.as_str()) {
                let closing = format!("</{name}");
                html[close..]
                    .to_ascii_lowercase()
                    .find(&closing)
                    .map_or(html.len(), |end| {
                        let from = close + end;
                        html[from..]
                            .find('>')
                            .map_or(html.len(), |gt| from + gt + 1)
                    })
            } else {
                close
            }
        };
        at = end;
        text_start = end;
    }
    if text_start < html.len() {
        runs.push((
            text_start..html.len(),
            decode_run(html, text_start..html.len()),
        ));
    }
    runs
}

/// The deck's visible text, one line per text run with whitespace collapsed,
/// cut at `max_bytes` on a character boundary.
pub fn deck_text(html: &str, max_bytes: usize) -> String {
    let mut text = String::new();
    for (_, run) in text_runs(html) {
        let line = run.decoded;
        if line.is_empty() {
            continue;
        }
        if text.len() + line.len() + 1 > max_bytes {
            let room = max_bytes.saturating_sub(text.len());
            let mut cut = room.min(line.len());
            while !line.is_char_boundary(cut) {
                cut -= 1;
            }
            text.push_str(&line[..cut]);
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// One exact text change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// Text as shown, within one text run; runs of whitespace match any
    /// whitespace of the deck.
    pub find: String,
    /// Its new text, plain (it is escaped).
    pub replace: String,
}

/// Why a change was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// `find` is empty.
    Empty(usize),
    /// `find` is not in the deck's text (or spans tags).
    NotFound(usize),
    /// `find` is in the deck's text more than once.
    Ambiguous(usize),
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The deck with every replacement applied. Each `find` must occur exactly
/// once in the text of the deck as it was before any of them.
pub fn replace_text(html: &str, replacements: &[Replacement]) -> Result<String, EditError> {
    let runs = text_runs(html);
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for (index, replacement) in replacements.iter().enumerate() {
        let find = replacement
            .find
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if find.is_empty() {
            return Err(EditError::Empty(index));
        }
        let mut found = None;
        for (_, run) in &runs {
            for (start, _) in run.decoded.match_indices(&find) {
                if found.is_some() {
                    return Err(EditError::Ambiguous(index));
                }
                let end = start + find.len();
                found = Some(run.raw_of[start].start..run.raw_of[end - 1].end);
            }
        }
        let range = found.ok_or(EditError::NotFound(index))?;
        if edits
            .iter()
            .any(|(other, _)| other.start < range.end && range.start < other.end)
        {
            return Err(EditError::Ambiguous(index));
        }
        edits.push((range, escape(&replacement.replace)));
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut out = html.to_owned();
    for (range, text) in edits {
        out.replace_range(range, &text);
    }
    Ok(out)
}
