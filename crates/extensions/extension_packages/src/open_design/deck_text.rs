//! The text a person sees in an Open Design deck, and exact text changes to
//! it. An HTML tokenizer finds the text nodes, so tags, attributes, comments,
//! `<script>`, `<style>`, `<title>` and `<textarea>` content never match and a
//! change cannot touch markup or code. Character references are decoded so
//! the model reads and quotes text as shown; a replacement is written escaped.

use std::ops::Range;

use lol_html::html_content::TextType;
use lol_html::{HtmlRewriter, Settings, doc_text};

/// Longest character reference decoded, `&` and `;` included.
const MAX_REFERENCE_BYTES: usize = 40;

/// One text node: its decoded characters with whitespace collapsed to single
/// spaces and trimmed, as `deck_text` shows them, each with the raw range of
/// the deck it came from.
struct TextRun {
    decoded: String,
    /// For each byte of `decoded`, the raw range of the character it is part of.
    raw_of: Vec<Range<usize>>,
}

/// The raw byte ranges of the deck's text nodes (not raw text, RCDATA or
/// CDATA), in document order; `None` when the deck cannot be tokenized.
fn text_nodes(html: &str) -> Option<Vec<Range<usize>>> {
    let mut nodes = Vec::new();
    let mut open: Option<Range<usize>> = None;
    let mut rewriter = HtmlRewriter::new(
        Settings {
            document_content_handlers: vec![doc_text!(|chunk| {
                let at = chunk.source_location().bytes();
                if chunk.text_type() == TextType::Data && !at.is_empty() {
                    open = Some(open.take().map_or(at.clone(), |node| node.start..at.end));
                }
                if chunk.last_in_text_node()
                    && let Some(node) = open.take()
                {
                    nodes.push(node);
                }
                Ok(())
            })],
            strict: false,
            ..Settings::default()
        },
        |_: &[u8]| {},
    );
    rewriter.write(html.as_bytes()).ok()?;
    rewriter.end().ok()?;
    Some(nodes)
}

/// The character reference at the start of `raw` (`&name;`, `&#n;`, `&#xh;`)
/// and its raw length.
fn reference(raw: &str) -> Option<(String, usize)> {
    let end = raw
        .bytes()
        .take(MAX_REFERENCE_BYTES)
        .position(|b| b == b';')?;
    let token = &raw[..=end];
    let decoded = html_escape::decode_html_entities(token);
    (decoded != token).then(|| (decoded.into_owned(), token.len()))
}

fn decode_run(html: &str, range: Range<usize>) -> TextRun {
    let mut decoded = String::new();
    let mut raw_of = Vec::new();
    // Raw range of the whitespace since the last visible character.
    let mut space: Option<Range<usize>> = None;
    let mut at = range.start;
    while at < range.end {
        let rest = &html[at..range.end];
        let (text, len) = match rest.starts_with('&').then(|| reference(rest)).flatten() {
            Some(found) => found,
            None => {
                let ch = rest.chars().next().unwrap_or_default();
                (ch.to_string(), ch.len_utf8())
            }
        };
        let raw = at..at + len;
        at += len;
        for ch in text.chars() {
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
    }
    TextRun { decoded, raw_of }
}

/// The text runs of a deck, in document order; empty ones are left out.
fn text_runs(html: &str) -> Vec<TextRun> {
    text_nodes(html)
        .unwrap_or_default()
        .into_iter()
        .map(|node| decode_run(html, node))
        .filter(|run| !run.decoded.is_empty())
        .collect()
}

/// The deck's visible text, one line per text run with whitespace collapsed,
/// cut at `max_bytes` on a character boundary.
pub fn deck_text(html: &str, max_bytes: usize) -> String {
    let mut text = String::new();
    for run in text_runs(html) {
        let line = run.decoded;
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

/// Every start of `needle` in `haystack`, overlapping ones included.
fn occurrences<'a>(haystack: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + haystack.get(from..)?.find(needle)?;
        from = start + haystack[start..].chars().next().map_or(1, char::len_utf8);
        Some(start)
    })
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
        for run in &runs {
            for start in occurrences(&run.decoded, &find) {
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
