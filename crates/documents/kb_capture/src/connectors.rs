//! Deterministic normalizers and SSRF-guarded HTTP fetchers for external knowledge sources:
//! RSS 2.0 & Atom XML feeds, X / Twitter (FxEmbed JSON), YouTube (oEmbed + timed-text XML/JSON),
//! arXiv Atom API papers, Reddit threads & top comments, and Telegram channel/export JSON.

#[cfg(test)]
mod test;

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::clipper::html_fragment_to_markdown;
use crate::models::{
    CaptureSourceKind, CapturedKnowledgeItem, KbCaptureError, collapse_whitespace,
    decode_basic_html_entities, deduplicate_captured_items, normalize_markdown, sha256_hex,
};
use crate::ssrf::{SafeCaptureHttpClient, validate_public_capture_url};

/// A single timestamped caption segment from a YouTube timed-text transcript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    /// Segment start offset in milliseconds.
    pub start_ms: u64,
    /// Optional segment duration in milliseconds.
    pub duration_ms: Option<u64>,
    /// Cleaned caption text.
    pub text: String,
}

impl TranscriptSegment {
    /// Format `start_ms` as `[MM:SS]` or `[HH:MM:SS]`.
    pub fn timestamp_label(&self) -> String {
        let total_secs = self.start_ms / 1_000;
        let hours = total_secs / 3_600;
        let mins = (total_secs % 3_600) / 60;
        let secs = total_secs % 60;
        if hours > 0 {
            format!("[{hours:02}:{mins:02}:{secs:02}]")
        } else {
            format!("[{mins:02}:{secs:02}]")
        }
    }
}

// ============================================================================
// 1. RSS 2.0 & Atom 1.0 XML Feed Normalizer
// ============================================================================

#[derive(Default)]
struct RawFeedEntry {
    is_atom: bool,
    id: String,
    title: String,
    link: String,
    alternate_link: String,
    author: String,
    published: String,
    updated: String,
    summary: String,
    content: String,
    categories: Vec<String>,
}

/// Parse an RSS 2.0 or Atom 1.0 XML feed into content-hash-deduplicated [`CapturedKnowledgeItem`] items.
pub fn parse_feed_xml(
    xml: &str,
    feed_url: Option<&str>,
) -> Result<Vec<CapturedKnowledgeItem>, KbCaptureError> {
    let base_url = match feed_url {
        Some(raw) => Some(validate_public_capture_url(raw)?),
        None => None,
    };

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<(usize, RawFeedEntry)> = None;
    let mut entries: Vec<RawFeedEntry> = Vec::new();
    let mut saw_feed_root = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let qname = qualified_lower(&e);
                let local = local_lower(&e);
                if matches!(local.as_str(), "rss" | "feed" | "rdf") {
                    saw_feed_root = true;
                }
                stack.push(qname.clone());

                if current.is_none() && matches!(local.as_str(), "item" | "entry") {
                    saw_feed_root = true;
                    current = Some((
                        stack.len(),
                        RawFeedEntry {
                            is_atom: local == "entry",
                            ..Default::default()
                        },
                    ));
                } else if let Some((entry_depth, entry)) = &mut current {
                    handle_feed_start_attrs(&e, *entry_depth, stack.len(), &local, entry);
                }
            }
            Ok(Event::Empty(e)) => {
                let local = local_lower(&e);
                if let Some((entry_depth, entry)) = &mut current {
                    handle_feed_start_attrs(&e, *entry_depth, stack.len() + 1, &local, entry);
                }
            }
            Ok(Event::Text(e)) => {
                let decoded = e
                    .decode()
                    .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                append_feed_text(&stack, &mut current, &decoded);
            }
            Ok(Event::CData(e)) => {
                let decoded = e
                    .decode()
                    .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                append_feed_text(&stack, &mut current, &decoded);
            }
            Ok(Event::GeneralRef(e)) => {
                if let Some(resolved) = resolve_general_ref(&e)? {
                    append_feed_text(&stack, &mut current, &resolved);
                }
            }
            Ok(Event::End(_)) => {
                if current
                    .as_ref()
                    .is_some_and(|(depth, _)| *depth == stack.len())
                    && let Some((_, finished)) = current.take()
                {
                    entries.push(finished);
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(KbCaptureError::Parse(format!("invalid feed XML: {err}"))),
            _ => {}
        }
    }

    if !saw_feed_root {
        return Err(KbCaptureError::Parse(
            "XML document is neither an RSS nor an Atom feed".into(),
        ));
    }

    let mut items = Vec::with_capacity(entries.len());
    for raw in entries {
        let chosen_link = if !raw.alternate_link.trim().is_empty() {
            raw.alternate_link.trim().to_string()
        } else {
            raw.link.trim().to_string()
        };
        let resolved_url = resolve_feed_url(&chosen_link, base_url.as_ref());
        let external_id = if !raw.id.trim().is_empty() {
            raw.id.trim().to_string()
        } else if !resolved_url.is_empty() {
            resolved_url.clone()
        } else {
            sha256_hex(raw.title.trim().as_bytes())
        };

        let raw_body = if !raw.content.trim().is_empty() {
            raw.content.trim()
        } else {
            raw.summary.trim()
        };
        let rendered_body = if looks_like_html(raw_body) {
            html_fragment_to_markdown(raw_body, base_url.as_ref())
        } else {
            normalize_markdown(&decode_basic_html_entities(raw_body))
        };

        let title = collapse_whitespace(&decode_basic_html_entities(&raw.title));
        let published = if !raw.published.trim().is_empty() {
            Some(raw.published.trim().to_string())
        } else if !raw.updated.trim().is_empty() {
            Some(raw.updated.trim().to_string())
        } else {
            None
        };

        let mut tags = vec![if raw.is_atom {
            "atom".to_string()
        } else {
            "rss".to_string()
        }];
        tags.extend(raw.categories);

        let markdown_body = if rendered_body.is_empty() {
            format!(
                "# {}",
                if title.is_empty() {
                    "Feed Entry"
                } else {
                    &title
                }
            )
        } else if title.is_empty() || rendered_body.starts_with("# ") {
            rendered_body
        } else {
            format!("# {title}\n\n{rendered_body}")
        };

        let canonical_url = if !resolved_url.is_empty() {
            resolved_url
        } else if let Some(base) = &base_url {
            base.to_string()
        } else {
            external_id.clone()
        };

        items.push(CapturedKnowledgeItem::new(
            CaptureSourceKind::RssAtom,
            external_id,
            canonical_url,
            title,
            Some(raw.author),
            published,
            tags,
            markdown_body,
        ));
    }

    Ok(deduplicate_captured_items(items))
}

fn handle_feed_start_attrs(
    e: &BytesStart<'_>,
    entry_depth: usize,
    elem_depth: usize,
    local: &str,
    entry: &mut RawFeedEntry,
) {
    if elem_depth != entry_depth + 1 {
        return;
    }
    if local == "link" {
        let href = attr_value(e, b"href");
        let rel = attr_value(e, b"rel").unwrap_or_else(|| "alternate".to_string());
        if let Some(href_val) = href.filter(|v| !v.trim().is_empty()) {
            if rel.eq_ignore_ascii_case("alternate") {
                entry.alternate_link = href_val;
            } else if entry.link.is_empty() {
                entry.link = href_val;
            }
        }
    } else if local == "category"
        && let Some(term) = attr_value(e, b"term").or_else(|| attr_value(e, b"label"))
        && !term.trim().is_empty()
    {
        entry.categories.push(term);
    }
}

fn append_feed_text(stack: &[String], current: &mut Option<(usize, RawFeedEntry)>, text: &str) {
    let Some((depth, entry)) = current.as_mut() else {
        return;
    };
    let Some(tag) = stack.last().map(String::as_str) else {
        return;
    };
    if stack.len() == *depth + 1 {
        match tag {
            "title" => entry.title.push_str(text),
            "link" => entry.link.push_str(text),
            "guid" | "id" => entry.id.push_str(text),
            "author" | "dc:creator" | "creator" => entry.author.push_str(text),
            "pubdate" | "published" | "dc:date" => entry.published.push_str(text),
            "updated" => entry.updated.push_str(text),
            "description" | "summary" => entry.summary.push_str(text),
            "content:encoded" | "encoded" | "content" => entry.content.push_str(text),
            "category" => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    entry.categories.push(trimmed.to_string());
                }
            }
            _ => {}
        }
    } else if stack.len() == *depth + 2
        && tag == "name"
        && stack
            .get(stack.len() - 2)
            .is_some_and(|parent| parent == "author")
    {
        entry.author.push_str(text);
    }
}

fn resolve_feed_url(raw_link: &str, base_url: Option<&Url>) -> String {
    let trimmed = raw_link.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(valid) = validate_public_capture_url(trimmed) {
        return valid.to_string();
    }
    if let Some(base) = base_url
        && let Ok(joined) = base.join(trimmed)
        && let Ok(valid) = validate_public_capture_url(joined.as_str())
    {
        return valid.to_string();
    }
    String::new()
}

fn looks_like_html(text: &str) -> bool {
    text.contains("<p")
        || text.contains("<div")
        || text.contains("<br")
        || text.contains("<a ")
        || text.contains("<ul")
        || text.contains("<ol")
        || text.contains("<h1")
        || text.contains("<h2")
        || text.contains("<h3")
        || text.contains("<pre")
        || text.contains("<blockquote")
}

// ============================================================================
// 2. X / Twitter via FxEmbed JSON Normalizer
// ============================================================================

/// Build the public FxEmbed JSON endpoint URL (`https://api.fxtwitter.com/<user>/status/<id>`)
/// from an `x.com`, `twitter.com`, or `api.fxtwitter.com` status URL.
pub fn fxembed_api_url(post_url: &str) -> Result<Url, KbCaptureError> {
    let parsed = validate_public_capture_url(post_url)?;
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_ascii_lowercase();
    if host == "api.fxtwitter.com" {
        return Ok(parsed);
    }
    if !matches!(
        host.as_str(),
        "x.com" | "twitter.com" | "mobile.twitter.com" | "fxtwitter.com" | "vxtwitter.com"
    ) {
        return Err(KbCaptureError::InvalidUrl(format!(
            "unsupported X/Twitter status host: {host}"
        )));
    }
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|it| it.filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let status_pos = segments
        .iter()
        .position(|seg| seg.eq_ignore_ascii_case("status") || seg.eq_ignore_ascii_case("statuses"))
        .ok_or_else(|| KbCaptureError::InvalidUrl("missing /status/<id> segment".into()))?;
    let status_id = segments
        .get(status_pos + 1)
        .copied()
        .filter(|id| id.chars().all(|c| c.is_ascii_digit()))
        .ok_or_else(|| KbCaptureError::InvalidUrl("invalid numeric status ID".into()))?;
    let handle = if status_pos > 0 {
        segments[status_pos - 1]
    } else {
        "i"
    };
    Url::parse(&format!(
        "https://api.fxtwitter.com/{handle}/status/{status_id}"
    ))
    .map_err(|err| KbCaptureError::InvalidUrl(err.to_string()))
}

/// Normalize an FxEmbed JSON payload into a [`CapturedKnowledgeItem`].
pub fn parse_fxembed_json(json: &str) -> Result<CapturedKnowledgeItem, KbCaptureError> {
    let root: Value =
        serde_json::from_str(json).map_err(|err| KbCaptureError::Parse(err.to_string()))?;
    let tweet = root.get("tweet").unwrap_or(&root);
    if !tweet.is_object() {
        return Err(KbCaptureError::Parse(
            "FxEmbed payload missing `tweet` object".into(),
        ));
    }

    let id = value_str(tweet, "id")
        .ok_or_else(|| KbCaptureError::Parse("FxEmbed tweet missing `id`".into()))?;
    let author_obj = tweet.get("author");
    let screen_name = author_obj
        .and_then(|a| value_str(a, "screen_name"))
        .unwrap_or_else(|| "i".to_string());
    let author_name = author_obj.and_then(|a| value_str(a, "name"));
    let author_display = match &author_name {
        Some(name) if !name.is_empty() && name != &screen_name => {
            Some(format!("{name} (@{screen_name})"))
        }
        _ => Some(format!("@{screen_name}")),
    };

    let canonical_url = value_str(tweet, "url")
        .and_then(|u| validate_public_capture_url(&u).ok())
        .map(|u| u.to_string())
        .unwrap_or_else(|| format!("https://x.com/{screen_name}/status/{id}"));

    let published_at = tweet
        .get("created_timestamp")
        .and_then(Value::as_i64)
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
        .map(|dt| dt.to_rfc3339())
        .or_else(|| value_str(tweet, "created_at"));

    let text = value_str(tweet, "text").unwrap_or_default();
    let article_title = tweet.get("article").and_then(|art| value_str(art, "title"));
    let article_preview = tweet
        .get("article")
        .and_then(|art| value_str(art, "preview_text"));

    let title = if let Some(art_title) = &article_title {
        art_title.clone()
    } else {
        let first_line = text.lines().next().unwrap_or("").trim();
        let snippet = truncate_chars(&collapse_whitespace(first_line), 72);
        if snippet.is_empty() {
            format!("Post by @{screen_name} ({id})")
        } else {
            format!("@{screen_name}: {snippet}")
        }
    };

    let mut tags = vec!["x".to_string()];
    tags.extend(extract_hashtags(&text));

    let mut body_sections = Vec::new();
    body_sections.push(format!("# {title}"));
    let mut meta_lines = Vec::new();
    if let Some(author_str) = &author_display {
        meta_lines.push(format!("- **Author:** {author_str}"));
    }
    if let Some(pub_str) = &published_at {
        meta_lines.push(format!("- **Published:** {pub_str}"));
    }
    meta_lines.push(format!("- **Source:** {canonical_url}"));
    body_sections.push(meta_lines.join("\n"));

    if !text.trim().is_empty() {
        body_sections.push(text.trim().to_string());
    }
    if let Some(preview) = article_preview.filter(|p| !p.trim().is_empty()) {
        body_sections.push(preview.trim().to_string());
    }

    if let Some(quote) = tweet.get("quote").filter(|q| q.is_object()) {
        let quote_author = quote
            .get("author")
            .and_then(|a| value_str(a, "screen_name"))
            .unwrap_or_else(|| "quoted".to_string());
        let quote_text = value_str(quote, "text").unwrap_or_default();
        if !quote_text.trim().is_empty() {
            let quoted_lines = quote_text
                .trim()
                .lines()
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            body_sections.push(format!("> **@{quote_author}:**\n{quoted_lines}"));
        }
    }

    let mut media_links = Vec::new();
    if let Some(photos) = tweet
        .get("media")
        .and_then(|m| m.get("photos"))
        .and_then(Value::as_array)
    {
        for photo in photos {
            if let Some(url) = value_str(photo, "url") {
                media_links.push(format!("- [Photo]({url})"));
            }
        }
    }
    if let Some(videos) = tweet
        .get("media")
        .and_then(|m| m.get("videos"))
        .and_then(Value::as_array)
    {
        for video in videos {
            if let Some(url) = value_str(video, "url") {
                media_links.push(format!("- [Video]({url})"));
            }
        }
    }
    if !media_links.is_empty() {
        body_sections.push(format!("## Media\n\n{}", media_links.join("\n")));
    }

    Ok(CapturedKnowledgeItem::new(
        CaptureSourceKind::XTwitter,
        id,
        canonical_url,
        title,
        author_display,
        published_at,
        tags,
        body_sections.join("\n\n"),
    ))
}

// ============================================================================
// 3. YouTube oEmbed + Timed-Text / Transcript XML & JSON Normalizer
// ============================================================================

/// Extract a canonical 11-character YouTube video ID from a `youtube.com`, `youtu.be`, or bare ID string.
pub fn extract_youtube_video_id(input: &str) -> Result<String, KbCaptureError> {
    let trimmed = input.trim();
    if is_valid_youtube_id(trimmed) {
        return Ok(trimmed.to_string());
    }

    let parsed = validate_public_capture_url(trimmed)?;
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_start_matches("www.")
        .trim_start_matches("m.")
        .to_ascii_lowercase();

    let candidate = match host.as_str() {
        "youtu.be" => parsed
            .path_segments()
            .and_then(|mut segs| segs.next())
            .map(str::to_string),
        "youtube.com" | "youtube-nocookie.com" => {
            if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
                Some(v.into_owned())
            } else {
                let segs: Vec<&str> = parsed
                    .path_segments()
                    .map(|it| it.filter(|s| !s.is_empty()).collect())
                    .unwrap_or_default();
                if segs.len() >= 2 && matches!(segs[0], "shorts" | "embed" | "live" | "v") {
                    Some(segs[1].to_string())
                } else {
                    None
                }
            }
        }
        _ => None,
    };

    match candidate {
        Some(id) if is_valid_youtube_id(&id) => Ok(id),
        _ => Err(KbCaptureError::InvalidUrl(format!(
            "unable to extract valid YouTube video ID from `{trimmed}`"
        ))),
    }
}

fn is_valid_youtube_id(candidate: &str) -> bool {
    candidate.len() == 11
        && candidate
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

/// Parse YouTube timed-text captions in either XML (`<transcript><text>` / `<timedtext><body><p>`)
/// or JSON3 (`{"events": [{"tStartMs": ..., "segs": [{"utf8": ...}]}]}`) format.
pub fn parse_youtube_transcript(payload: &str) -> Result<Vec<TranscriptSegment>, KbCaptureError> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return parse_youtube_transcript_json(trimmed);
    }
    parse_youtube_transcript_xml(trimmed)
}

fn parse_youtube_transcript_json(json: &str) -> Result<Vec<TranscriptSegment>, KbCaptureError> {
    let root: Value =
        serde_json::from_str(json).map_err(|err| KbCaptureError::Parse(err.to_string()))?;
    let events = if let Some(arr) = root.get("events").and_then(Value::as_array) {
        arr
    } else if let Some(arr) = root.as_array() {
        arr
    } else {
        return Err(KbCaptureError::Parse(
            "YouTube JSON transcript missing `events` array".into(),
        ));
    };

    let mut segments = Vec::new();
    for ev in events {
        let start_ms = ev
            .get("tStartMs")
            .and_then(Value::as_u64)
            .or_else(|| {
                ev.get("start")
                    .and_then(Value::as_f64)
                    .map(|secs| (secs * 1_000.0).round() as u64)
            })
            .unwrap_or(0);
        let duration_ms = ev.get("dDurationMs").and_then(Value::as_u64).or_else(|| {
            ev.get("dur")
                .and_then(Value::as_f64)
                .map(|secs| (secs * 1_000.0).round() as u64)
        });

        let raw_text = if let Some(segs) = ev.get("segs").and_then(Value::as_array) {
            segs.iter()
                .filter_map(|seg| seg.get("utf8").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        } else {
            ev.get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };

        let clean = collapse_whitespace(&decode_basic_html_entities(&raw_text));
        if !clean.is_empty() {
            segments.push(TranscriptSegment {
                start_ms,
                duration_ms,
                text: clean,
            });
        }
    }
    Ok(segments)
}

fn parse_youtube_transcript_xml(xml: &str) -> Result<Vec<TranscriptSegment>, KbCaptureError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut segments = Vec::new();
    let mut active: Option<(String, u64, Option<u64>, String)> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let local = local_lower(&e);
                if local == "text" && active.is_none() {
                    let start_ms = attr_value(&e, b"start")
                        .and_then(|v| v.parse::<f64>().ok())
                        .map(|secs| (secs * 1_000.0).round() as u64)
                        .unwrap_or(0);
                    let dur_ms = attr_value(&e, b"dur")
                        .and_then(|v| v.parse::<f64>().ok())
                        .map(|secs| (secs * 1_000.0).round() as u64);
                    active = Some((local, start_ms, dur_ms, String::new()));
                } else if local == "p" && active.is_none() {
                    let start_ms = attr_value(&e, b"t")
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(0);
                    let dur_ms = attr_value(&e, b"d").and_then(|v| v.parse::<u64>().ok());
                    active = Some((local, start_ms, dur_ms, String::new()));
                }
            }
            Ok(Event::Text(e)) => {
                if let Some((_, _, _, buf)) = &mut active {
                    let decoded = e
                        .decode()
                        .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                    buf.push_str(&decoded);
                }
            }
            Ok(Event::CData(e)) => {
                if let Some((_, _, _, buf)) = &mut active {
                    let decoded = e
                        .decode()
                        .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                    buf.push_str(&decoded);
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if let Some((_, _, _, buf)) = &mut active
                    && let Some(resolved) = resolve_general_ref(&e)?
                {
                    buf.push_str(&resolved);
                }
            }
            Ok(Event::End(e)) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if active
                    .as_ref()
                    .is_some_and(|(open_tag, _, _, _)| open_tag == &local)
                    && let Some((_, start_ms, duration_ms, raw_text)) = active.take()
                {
                    let clean = collapse_whitespace(&decode_basic_html_entities(&raw_text));
                    if !clean.is_empty() {
                        segments.push(TranscriptSegment {
                            start_ms,
                            duration_ms,
                            text: clean,
                        });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(KbCaptureError::Parse(format!(
                    "invalid YouTube timed-text XML: {err}"
                )));
            }
            _ => {}
        }
    }

    Ok(segments)
}

/// Normalize a YouTube oEmbed JSON payload and optional timed-text transcript (XML or JSON3)
/// into a [`CapturedKnowledgeItem`].
pub fn parse_youtube_capture(
    video_url_or_id: &str,
    oembed_json: &str,
    transcript_payload: Option<&str>,
) -> Result<CapturedKnowledgeItem, KbCaptureError> {
    let video_id = extract_youtube_video_id(video_url_or_id)?;
    let canonical_url = format!("https://www.youtube.com/watch?v={video_id}");
    let oembed: Value =
        serde_json::from_str(oembed_json).map_err(|err| KbCaptureError::Parse(err.to_string()))?;

    let title = value_str(&oembed, "title").unwrap_or_else(|| format!("YouTube Video {video_id}"));
    let author = value_str(&oembed, "author_name");
    let author_url = value_str(&oembed, "author_url");
    let thumbnail_url = value_str(&oembed, "thumbnail_url");

    let segments = match transcript_payload {
        Some(raw) if !raw.trim().is_empty() => parse_youtube_transcript(raw)?,
        _ => Vec::new(),
    };

    let mut tags = vec!["youtube".to_string(), "video".to_string()];
    if !segments.is_empty() {
        tags.push("transcript".to_string());
    }

    let mut sections = Vec::new();
    sections.push(format!("# {title}"));
    let mut meta = Vec::new();
    if let Some(channel) = &author {
        match &author_url {
            Some(ch_url) => meta.push(format!("- **Channel:** [{channel}]({ch_url})")),
            None => meta.push(format!("- **Channel:** {channel}")),
        }
    }
    meta.push(format!("- **Video URL:** {canonical_url}"));
    if let Some(thumb) = &thumbnail_url {
        meta.push(format!("- **Thumbnail:** {thumb}"));
    }
    sections.push(meta.join("\n"));

    if !segments.is_empty() {
        let lines = segments
            .iter()
            .map(|seg| format!("{} {}", seg.timestamp_label(), seg.text))
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(format!("## Transcript\n\n{lines}"));
    }

    Ok(CapturedKnowledgeItem::new(
        CaptureSourceKind::YouTube,
        video_id,
        canonical_url,
        title,
        author,
        None,
        tags,
        sections.join("\n\n"),
    ))
}

// ============================================================================
// 4. arXiv Atom API Paper Metadata & Abstract Parser
// ============================================================================

#[derive(Default)]
struct RawArxivEntry {
    id_url: String,
    title: String,
    summary: String,
    published: String,
    updated: String,
    authors: Vec<String>,
    current_author: String,
    categories: Vec<String>,
    doi: String,
    comment: String,
    pdf_url: String,
}

/// Build the public arXiv Atom API query URL for an arXiv identifier or `arxiv.org/abs/<id>` link.
pub fn arxiv_api_url(paper_id_or_url: &str) -> Result<Url, KbCaptureError> {
    let trimmed = paper_id_or_url.trim();
    let raw_id = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let parsed = validate_public_capture_url(trimmed)?;
        let path = parsed.path();
        path.strip_prefix("/abs/")
            .or_else(|| path.strip_prefix("/pdf/"))
            .unwrap_or(path.trim_start_matches('/'))
            .trim_end_matches(".pdf")
            .to_string()
    } else {
        trimmed
            .strip_prefix("arXiv:")
            .or_else(|| trimmed.strip_prefix("arxiv:"))
            .unwrap_or(trimmed)
            .to_string()
    };

    if raw_id.is_empty()
        || !raw_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '/' | 'v'))
    {
        return Err(KbCaptureError::InvalidUrl(format!(
            "invalid arXiv identifier `{trimmed}`"
        )));
    }

    Url::parse(&format!(
        "https://export.arxiv.org/api/query?id_list={raw_id}"
    ))
    .map_err(|err| KbCaptureError::InvalidUrl(err.to_string()))
}

/// Parse an arXiv Atom API XML response into content-hash-deduplicated [`CapturedKnowledgeItem`] items.
pub fn parse_arxiv_atom_xml(xml: &str) -> Result<Vec<CapturedKnowledgeItem>, KbCaptureError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<(usize, RawArxivEntry)> = None;
    let mut entries = Vec::new();
    let mut saw_feed = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let qname = qualified_lower(&e);
                let local = local_lower(&e);
                if local == "feed" {
                    saw_feed = true;
                }
                stack.push(qname);
                if current.is_none() && local == "entry" {
                    saw_feed = true;
                    current = Some((stack.len(), RawArxivEntry::default()));
                } else if let Some((depth, entry)) = &mut current {
                    handle_arxiv_attrs(&e, *depth, stack.len(), &local, entry);
                }
            }
            Ok(Event::Empty(e)) => {
                let local = local_lower(&e);
                if let Some((depth, entry)) = &mut current {
                    handle_arxiv_attrs(&e, *depth, stack.len() + 1, &local, entry);
                }
            }
            Ok(Event::Text(e)) => {
                let decoded = e
                    .decode()
                    .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                append_arxiv_text(&stack, &mut current, &decoded);
            }
            Ok(Event::CData(e)) => {
                let decoded = e
                    .decode()
                    .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
                append_arxiv_text(&stack, &mut current, &decoded);
            }
            Ok(Event::GeneralRef(e)) => {
                if let Some(resolved) = resolve_general_ref(&e)? {
                    append_arxiv_text(&stack, &mut current, &resolved);
                }
            }
            Ok(Event::End(e)) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                if let Some((depth, entry)) = &mut current
                    && stack.len() == *depth + 1
                    && local == "author"
                {
                    let author_name = collapse_whitespace(&entry.current_author);
                    if !author_name.is_empty() {
                        entry.authors.push(author_name);
                    }
                    entry.current_author.clear();
                }
                if current
                    .as_ref()
                    .is_some_and(|(depth, _)| *depth == stack.len())
                    && let Some((_, finished)) = current.take()
                {
                    entries.push(finished);
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(KbCaptureError::Parse(format!("invalid arXiv XML: {err}"))),
            _ => {}
        }
    }

    if !saw_feed {
        return Err(KbCaptureError::Parse(
            "expected arXiv Atom <feed> document".into(),
        ));
    }

    let mut items = Vec::with_capacity(entries.len());
    for raw in entries {
        let trimmed_id = raw.id_url.trim();
        let arxiv_id = trimmed_id
            .rsplit_once("/abs/")
            .map(|(_, id)| id)
            .unwrap_or(trimmed_id)
            .trim()
            .to_string();
        if arxiv_id.is_empty() {
            continue;
        }
        let canonical_url = format!("https://arxiv.org/abs/{arxiv_id}");
        let title = collapse_whitespace(&raw.title);
        let author = (!raw.authors.is_empty()).then(|| raw.authors.join(", "));
        let published_at = if !raw.published.trim().is_empty() {
            Some(raw.published.trim().to_string())
        } else if !raw.updated.trim().is_empty() {
            Some(raw.updated.trim().to_string())
        } else {
            None
        };

        let mut tags = vec!["arxiv".to_string(), "paper".to_string()];
        tags.extend(raw.categories.iter().cloned());

        let abstract_text = normalize_markdown(
            &raw.summary
                .lines()
                .map(str::trim)
                .collect::<Vec<_>>()
                .join("\n"),
        );

        let mut meta_lines = Vec::new();
        meta_lines.push(format!("- **arXiv ID:** {arxiv_id}"));
        if let Some(authors_str) = &author {
            meta_lines.push(format!("- **Authors:** {authors_str}"));
        }
        if let Some(pub_str) = &published_at {
            meta_lines.push(format!("- **Published:** {pub_str}"));
        }
        if !raw.categories.is_empty() {
            meta_lines.push(format!("- **Categories:** {}", raw.categories.join(", ")));
        }
        if !raw.doi.trim().is_empty() {
            meta_lines.push(format!("- **DOI:** {}", raw.doi.trim()));
        }
        if !raw.pdf_url.trim().is_empty() {
            meta_lines.push(format!("- **PDF:** {}", raw.pdf_url.trim()));
        }
        if !raw.comment.trim().is_empty() {
            meta_lines.push(format!(
                "- **Notes:** {}",
                collapse_whitespace(&raw.comment)
            ));
        }

        let markdown_body = format!(
            "# {}\n\n{}\n\n## Abstract\n\n{}",
            if title.is_empty() { &arxiv_id } else { &title },
            meta_lines.join("\n"),
            abstract_text
        );

        items.push(CapturedKnowledgeItem::new(
            CaptureSourceKind::Arxiv,
            arxiv_id,
            canonical_url,
            title,
            author,
            published_at,
            tags,
            markdown_body,
        ));
    }

    Ok(deduplicate_captured_items(items))
}

fn handle_arxiv_attrs(
    e: &BytesStart<'_>,
    entry_depth: usize,
    elem_depth: usize,
    local: &str,
    entry: &mut RawArxivEntry,
) {
    if elem_depth != entry_depth + 1 {
        return;
    }
    if matches!(local, "category" | "primary_category")
        && let Some(term) = attr_value(e, b"term")
        && !term.trim().is_empty()
        && !entry.categories.contains(&term)
    {
        entry.categories.push(term);
    } else if local == "link" {
        let title_attr = attr_value(e, b"title").unwrap_or_default();
        let type_attr = attr_value(e, b"type").unwrap_or_default();
        if (title_attr.eq_ignore_ascii_case("pdf") || type_attr == "application/pdf")
            && let Some(href) = attr_value(e, b"href")
        {
            entry.pdf_url = href.replace("http://arxiv.org/", "https://arxiv.org/");
        }
    }
}

fn append_arxiv_text(stack: &[String], current: &mut Option<(usize, RawArxivEntry)>, text: &str) {
    let Some((depth, entry)) = current.as_mut() else {
        return;
    };
    let Some(tag) = stack.last().map(String::as_str) else {
        return;
    };
    if stack.len() == *depth + 1 {
        match tag {
            "id" => entry.id_url.push_str(text),
            "title" => entry.title.push_str(text),
            "summary" => entry.summary.push_str(text),
            "published" => entry.published.push_str(text),
            "updated" => entry.updated.push_str(text),
            "arxiv:doi" | "doi" => entry.doi.push_str(text),
            "arxiv:comment" | "comment" => entry.comment.push_str(text),
            _ => {}
        }
    } else if stack.len() == *depth + 2
        && tag == "name"
        && stack
            .get(stack.len() - 2)
            .is_some_and(|parent| parent == "author")
    {
        entry.current_author.push_str(text);
    }
}

// ============================================================================
// 5. Reddit Thread & Top-Comments JSON Normalizer
// ============================================================================

/// Convert a public Reddit thread URL into its `.json` listing API URL.
pub fn reddit_json_url(thread_url: &str) -> Result<Url, KbCaptureError> {
    let mut parsed = validate_public_capture_url(thread_url)?;
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_start_matches("www.")
        .trim_start_matches("old.")
        .to_ascii_lowercase();
    if host != "reddit.com" {
        return Err(KbCaptureError::InvalidUrl(format!(
            "unsupported Reddit host: {host}"
        )));
    }
    let path = parsed.path().trim_end_matches('/').to_string();
    if !path.ends_with(".json") {
        parsed.set_path(&format!("{path}.json"));
    }
    parsed.set_query(Some("raw_json=1"));
    Ok(parsed)
}

/// Normalize a Reddit thread & comments JSON payload into a [`CapturedKnowledgeItem`].
pub fn parse_reddit_thread_json(
    json: &str,
    max_comments: usize,
) -> Result<CapturedKnowledgeItem, KbCaptureError> {
    let root: Value =
        serde_json::from_str(json).map_err(|err| KbCaptureError::Parse(err.to_string()))?;

    let (post_data, comment_children) = if let Some(listings) = root.as_array() {
        let post = listings
            .first()
            .and_then(|l| l.get("data"))
            .and_then(|d| d.get("children"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("data"))
            .ok_or_else(|| {
                KbCaptureError::Parse("Reddit listing missing submission data".into())
            })?;
        let comments = listings
            .get(1)
            .and_then(|l| l.get("data"))
            .and_then(|d| d.get("children"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        (post, comments)
    } else if let Some(data) = root.get("data") {
        (data, Vec::new())
    } else {
        return Err(KbCaptureError::Parse(
            "unrecognized Reddit thread JSON payload".into(),
        ));
    };

    let post_id = value_str(post_data, "id")
        .or_else(|| value_str(post_data, "name"))
        .ok_or_else(|| KbCaptureError::Parse("Reddit post missing `id`".into()))?;
    let title = decode_basic_html_entities(
        &value_str(post_data, "title").unwrap_or_else(|| format!("Reddit Thread {post_id}")),
    );
    let author = value_str(post_data, "author")
        .filter(|a| a != "[deleted]")
        .map(|a| format!("u/{a}"));
    let subreddit = value_str(post_data, "subreddit").unwrap_or_else(|| "reddit".to_string());
    let permalink = value_str(post_data, "permalink")
        .unwrap_or_else(|| format!("/r/{subreddit}/comments/{post_id}/"));
    let canonical_url = if permalink.starts_with("http") {
        permalink
    } else {
        format!("https://www.reddit.com{}", permalink)
    };

    let published_at = post_data
        .get("created_utc")
        .and_then(Value::as_f64)
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts as i64, 0))
        .map(|dt| dt.to_rfc3339());

    let score = post_data.get("score").and_then(Value::as_i64);
    let external_link = value_str(post_data, "url").filter(|u| u != &canonical_url);
    let selftext =
        decode_basic_html_entities(&value_str(post_data, "selftext").unwrap_or_default());

    let mut tags = vec!["reddit".to_string(), format!("r/{subreddit}")];
    if let Some(flair) = value_str(post_data, "link_flair_text").filter(|f| !f.trim().is_empty()) {
        tags.push(flair);
    }

    let mut sections = Vec::new();
    sections.push(format!("# {title}"));

    let mut meta = vec![format!("- **Subreddit:** r/{subreddit}")];
    if let Some(author_str) = &author {
        meta.push(format!("- **Author:** {author_str}"));
    }
    if let Some(pts) = score {
        meta.push(format!("- **Score:** {pts}"));
    }
    if let Some(pub_str) = &published_at {
        meta.push(format!("- **Published:** {pub_str}"));
    }
    meta.push(format!("- **Permalink:** {canonical_url}"));
    if let Some(ext) = &external_link {
        meta.push(format!("- **Linked URL:** {ext}"));
    }
    sections.push(meta.join("\n"));

    if !selftext.trim().is_empty() {
        sections.push(normalize_markdown(&selftext));
    }

    let mut rendered_comments = Vec::new();
    for child in comment_children {
        if rendered_comments.len() >= max_comments {
            break;
        }
        if value_str(&child, "kind").as_deref() != Some("t1") {
            continue;
        }
        let Some(c_data) = child.get("data") else {
            continue;
        };
        let body = decode_basic_html_entities(&value_str(c_data, "body").unwrap_or_default());
        let trimmed_body = body.trim();
        if trimmed_body.is_empty() || matches!(trimmed_body, "[deleted]" | "[removed]") {
            continue;
        }
        let c_author = value_str(c_data, "author").unwrap_or_else(|| "anonymous".to_string());
        let c_score = c_data.get("score").and_then(Value::as_i64).unwrap_or(0);
        rendered_comments.push(format!(
            "### u/{c_author} ({c_score} points)\n\n{}",
            normalize_markdown(trimmed_body)
        ));
    }

    if !rendered_comments.is_empty() {
        sections.push(format!(
            "## Top Comments\n\n{}",
            rendered_comments.join("\n\n")
        ));
    }

    Ok(CapturedKnowledgeItem::new(
        CaptureSourceKind::Reddit,
        post_id,
        canonical_url,
        title,
        author,
        published_at,
        tags,
        sections.join("\n\n"),
    ))
}

// ============================================================================
// 6. Telegram Channel / Export JSON Message & Thread Normalizer
// ============================================================================

#[derive(Clone)]
struct ParsedTelegramMessage {
    id: i64,
    reply_to_id: Option<i64>,
    author: Option<String>,
    published_at: Option<String>,
    markdown_text: String,
    hashtags: Vec<String>,
}

/// Normalize a Telegram Desktop channel/chat JSON export or Bot API update payload into
/// thread-grouped, content-hash-deduplicated [`CapturedKnowledgeItem`] items.
pub fn parse_telegram_export_json(
    json: &str,
) -> Result<Vec<CapturedKnowledgeItem>, KbCaptureError> {
    let root: Value =
        serde_json::from_str(json).map_err(|err| KbCaptureError::Parse(err.to_string()))?;

    if let Some(messages_arr) = root.get("messages").and_then(Value::as_array) {
        return parse_telegram_desktop_export(&root, messages_arr);
    }

    if let Some(updates) = root
        .get("result")
        .and_then(Value::as_array)
        .or_else(|| root.as_array())
    {
        return parse_telegram_bot_updates(updates);
    }

    Err(KbCaptureError::Parse(
        "unrecognized Telegram JSON export or Bot API payload".into(),
    ))
}

fn parse_telegram_desktop_export(
    root: &Value,
    messages_arr: &[Value],
) -> Result<Vec<CapturedKnowledgeItem>, KbCaptureError> {
    let channel_name = value_str(root, "name").unwrap_or_else(|| "Telegram".to_string());
    let channel_id = root
        .get("id")
        .and_then(Value::as_i64)
        .map(|v| v.to_string())
        .or_else(|| value_str(root, "id"))
        .unwrap_or_else(|| "0".to_string());
    let username = value_str(root, "username")
        .map(|u| u.trim_start_matches('@').to_string())
        .filter(|u| !u.is_empty());

    let mut parsed_msgs: Vec<ParsedTelegramMessage> = Vec::new();
    for msg in messages_arr {
        if let Some(msg_type) = value_str(msg, "type")
            && msg_type != "message"
        {
            continue;
        }
        let Some(id) = msg.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let (markdown_text, hashtags) = extract_telegram_rich_text(msg);
        if markdown_text.trim().is_empty() {
            continue;
        }
        let reply_to_id = msg.get("reply_to_message_id").and_then(Value::as_i64);
        let author = value_str(msg, "from")
            .or_else(|| value_str(msg, "actor"))
            .or_else(|| Some(channel_name.clone()));
        let published_at = msg
            .get("date_unixtime")
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            })
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
            .map(|dt| dt.to_rfc3339())
            .or_else(|| value_str(msg, "date"));

        parsed_msgs.push(ParsedTelegramMessage {
            id,
            reply_to_id,
            author,
            published_at,
            markdown_text,
            hashtags,
        });
    }

    Ok(group_telegram_threads(
        &channel_name,
        &channel_id,
        username.as_deref(),
        parsed_msgs,
    ))
}

fn parse_telegram_bot_updates(
    updates: &[Value],
) -> Result<Vec<CapturedKnowledgeItem>, KbCaptureError> {
    let mut by_chat: BTreeMap<String, (String, Option<String>, Vec<ParsedTelegramMessage>)> =
        BTreeMap::new();

    for entry in updates {
        let post = entry
            .get("channel_post")
            .or_else(|| entry.get("message"))
            .unwrap_or(entry);
        let Some(msg_id) = post
            .get("message_id")
            .or_else(|| post.get("id"))
            .and_then(Value::as_i64)
        else {
            continue;
        };
        let text = value_str(post, "text")
            .or_else(|| value_str(post, "caption"))
            .unwrap_or_default();
        if text.trim().is_empty() {
            continue;
        }
        let chat = post.get("chat");
        let chat_id = chat
            .and_then(|c| c.get("id"))
            .and_then(Value::as_i64)
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".to_string());
        let chat_title = chat
            .and_then(|c| value_str(c, "title"))
            .unwrap_or_else(|| "Telegram".to_string());
        let chat_username = chat
            .and_then(|c| value_str(c, "username"))
            .map(|u| u.trim_start_matches('@').to_string())
            .filter(|u| !u.is_empty());
        let author = post
            .get("from")
            .and_then(|f| value_str(f, "first_name").or_else(|| value_str(f, "username")))
            .or_else(|| Some(chat_title.clone()));
        let published_at = post
            .get("date")
            .and_then(Value::as_i64)
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
            .map(|dt| dt.to_rfc3339());
        let reply_to_id = post
            .get("reply_to_message")
            .and_then(|r| r.get("message_id"))
            .and_then(Value::as_i64);
        let hashtags = extract_hashtags(&text);

        let slot = by_chat
            .entry(chat_id.clone())
            .or_insert_with(|| (chat_title, chat_username, Vec::new()));
        slot.2.push(ParsedTelegramMessage {
            id: msg_id,
            reply_to_id,
            author,
            published_at,
            markdown_text: normalize_markdown(&text),
            hashtags,
        });
    }

    let mut all_items = Vec::new();
    for (chat_id, (chat_title, username, msgs)) in by_chat {
        all_items.extend(group_telegram_threads(
            &chat_title,
            &chat_id,
            username.as_deref(),
            msgs,
        ));
    }
    Ok(deduplicate_captured_items(all_items))
}

fn group_telegram_threads(
    channel_name: &str,
    channel_id: &str,
    username: Option<&str>,
    messages: Vec<ParsedTelegramMessage>,
) -> Vec<CapturedKnowledgeItem> {
    let parent_lookup: HashMap<i64, Option<i64>> =
        messages.iter().map(|m| (m.id, m.reply_to_id)).collect();

    let resolve_root = |mut msg_id: i64| -> i64 {
        let mut hops = 0usize;
        while let Some(Some(parent_id)) = parent_lookup.get(&msg_id) {
            if !parent_lookup.contains_key(parent_id) || hops >= 32 {
                break;
            }
            msg_id = *parent_id;
            hops += 1;
        }
        msg_id
    };

    let mut threads: BTreeMap<i64, Vec<ParsedTelegramMessage>> = BTreeMap::new();
    for msg in messages {
        let root_id = resolve_root(msg.id);
        threads.entry(root_id).or_default().push(msg);
    }

    let mut items = Vec::with_capacity(threads.len());
    for (root_id, mut thread_msgs) in threads {
        thread_msgs.sort_by_key(|m| m.id);
        let root_msg = &thread_msgs[0];
        let external_id = format!("{channel_id}:{root_id}");
        let canonical_url = match username {
            Some(handle) => format!("https://t.me/{handle}/{root_id}"),
            None => format!("https://t.me/c/{channel_id}/{root_id}"),
        };

        let first_line = root_msg
            .markdown_text
            .lines()
            .next()
            .unwrap_or("")
            .trim_start_matches('#')
            .trim();
        let snippet = truncate_chars(&collapse_whitespace(first_line), 72);
        let title = if snippet.is_empty() {
            format!("{channel_name} #{root_id}")
        } else {
            format!("{channel_name}: {snippet}")
        };

        let mut tags = vec!["telegram".to_string()];
        if let Some(handle) = username {
            tags.push(handle.to_string());
        }
        for msg in &thread_msgs {
            tags.extend(msg.hashtags.iter().cloned());
        }

        let mut body_parts = Vec::new();
        body_parts.push(format!("# {title}"));
        body_parts.push(root_msg.markdown_text.clone());

        if thread_msgs.len() > 1 {
            let mut replies = Vec::new();
            for reply in &thread_msgs[1..] {
                let who = reply.author.as_deref().unwrap_or(channel_name);
                let when = reply.published_at.as_deref().unwrap_or("");
                let header = if when.is_empty() {
                    format!("### {who} (#{})", reply.id)
                } else {
                    format!("### {who} ({when})")
                };
                replies.push(format!("{header}\n\n{}", reply.markdown_text));
            }
            body_parts.push(format!("## Thread Replies\n\n{}", replies.join("\n\n")));
        }

        items.push(CapturedKnowledgeItem::new(
            CaptureSourceKind::Telegram,
            external_id,
            canonical_url,
            title,
            root_msg.author.clone(),
            root_msg.published_at.clone(),
            tags,
            body_parts.join("\n\n"),
        ));
    }

    deduplicate_captured_items(items)
}

fn extract_telegram_rich_text(msg: &Value) -> (String, Vec<String>) {
    let Some(text_field) = msg.get("text") else {
        return (String::new(), Vec::new());
    };
    if let Some(plain) = text_field.as_str() {
        return (normalize_markdown(plain), extract_hashtags(plain));
    }
    let Some(parts) = text_field.as_array() else {
        return (String::new(), Vec::new());
    };

    let mut out = String::new();
    let mut hashtags = Vec::new();
    for part in parts {
        if let Some(s) = part.as_str() {
            out.push_str(s);
            hashtags.extend(extract_hashtags(s));
            continue;
        }
        let kind = value_str(part, "type").unwrap_or_default();
        let inner = value_str(part, "text").unwrap_or_default();
        match kind.as_str() {
            "bold" => out.push_str(&format!("**{inner}**")),
            "italic" => out.push_str(&format!("*{inner}*")),
            "code" => out.push_str(&format!("`{inner}`")),
            "pre" => out.push_str(&format!("\n```\n{}\n```\n", inner.trim_matches('\n'))),
            "text_link" => {
                if let Some(href) = value_str(part, "href") {
                    out.push_str(&format!("[{inner}]({href})"));
                } else {
                    out.push_str(&inner);
                }
            }
            "link" => out.push_str(&inner),
            "hashtag" => {
                out.push_str(&inner);
                let clean = inner.trim().trim_start_matches('#').to_ascii_lowercase();
                if !clean.is_empty() {
                    hashtags.push(clean);
                }
            }
            _ => out.push_str(&inner),
        }
    }

    (normalize_markdown(&out), hashtags)
}

// ============================================================================
// SSRF-Guarded Async HTTP Connector Methods on SafeCaptureHttpClient
// ============================================================================

impl SafeCaptureHttpClient {
    /// Fetch and normalize an RSS 2.0 or Atom 1.0 XML feed over SSRF-guarded HTTP(S).
    pub fn fetch_feed<'a>(
        &'a self,
        feed_url: &'a str,
    ) -> impl std::future::Future<Output = Result<Vec<CapturedKnowledgeItem>, KbCaptureError>> + Send + 'a
    {
        async move {
            let (final_url, xml) = self.get_text(feed_url).await?;
            parse_feed_xml(&xml, Some(final_url.as_str()))
        }
    }

    /// Fetch and normalize an X / Twitter post via FxEmbed over SSRF-guarded HTTP(S).
    pub fn fetch_x_post<'a>(
        &'a self,
        post_url: &'a str,
    ) -> impl std::future::Future<Output = Result<CapturedKnowledgeItem, KbCaptureError>> + Send + 'a
    {
        async move {
            let api_url = fxembed_api_url(post_url)?;
            let (_, json) = self.get_text(api_url.as_str()).await?;
            parse_fxembed_json(&json)
        }
    }

    /// Fetch and normalize a YouTube video's oEmbed metadata and optional timed-text transcript URL.
    pub fn fetch_youtube_video<'a>(
        &'a self,
        video_url: &'a str,
        transcript_url: Option<&'a str>,
    ) -> impl std::future::Future<Output = Result<CapturedKnowledgeItem, KbCaptureError>> + Send + 'a
    {
        async move {
            let video_id = extract_youtube_video_id(video_url)?;
            let canonical = format!("https://www.youtube.com/watch?v={video_id}");
            let oembed_endpoint = format!(
                "https://www.youtube.com/oembed?url={}&format=json",
                url::form_urlencoded::byte_serialize(canonical.as_bytes()).collect::<String>()
            );
            let (_, oembed_json) = self.get_text(&oembed_endpoint).await?;
            let transcript = match transcript_url {
                Some(t_url) => Some(self.get_text(t_url).await?.1),
                None => None,
            };
            parse_youtube_capture(&video_id, &oembed_json, transcript.as_deref())
        }
    }

    /// Fetch and normalize an arXiv paper via the arXiv Atom API over SSRF-guarded HTTP(S).
    pub fn fetch_arxiv_paper<'a>(
        &'a self,
        paper_id_or_url: &'a str,
    ) -> impl std::future::Future<Output = Result<Vec<CapturedKnowledgeItem>, KbCaptureError>> + Send + 'a
    {
        async move {
            let api_url = arxiv_api_url(paper_id_or_url)?;
            let (_, xml) = self.get_text(api_url.as_str()).await?;
            parse_arxiv_atom_xml(&xml)
        }
    }

    /// Fetch and normalize a Reddit thread and its top comments over SSRF-guarded HTTP(S).
    pub fn fetch_reddit_thread<'a>(
        &'a self,
        thread_url: &'a str,
        max_comments: usize,
    ) -> impl std::future::Future<Output = Result<CapturedKnowledgeItem, KbCaptureError>> + Send + 'a
    {
        async move {
            let api_url = reddit_json_url(thread_url)?;
            let (_, json) = self.get_text(api_url.as_str()).await?;
            parse_reddit_thread_json(&json, max_comments)
        }
    }
}

// ============================================================================
// Shared XML / JSON Helpers
// ============================================================================

fn qualified_lower(e: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase()
}

fn local_lower(e: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase()
}

fn attr_value(e: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref().eq_ignore_ascii_case(key) {
            return Some(String::from_utf8_lossy(&attr.value).into_owned());
        }
    }
    None
}

fn resolve_general_ref(
    e: &quick_xml::events::BytesRef<'_>,
) -> Result<Option<String>, KbCaptureError> {
    if let Some(ch) = e
        .resolve_char_ref()
        .map_err(|err| KbCaptureError::Parse(err.to_string()))?
    {
        return Ok(Some(ch.to_string()));
    }
    let name = e
        .decode()
        .map_err(|err| KbCaptureError::Parse(err.to_string()))?;
    let mapped = match name.as_ref() {
        "amp" => Some("&"),
        "lt" => Some("<"),
        "gt" => Some(">"),
        "quot" => Some("\""),
        "apos" => Some("'"),
        "nbsp" => Some(" "),
        _ => None,
    };
    Ok(mapped.map(str::to_string))
}

fn value_str(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extract_hashtags(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for token in text.split_whitespace() {
        if let Some(rest) = token.strip_prefix('#') {
            let clean: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if clean.len() >= 2 && !clean.chars().all(|c| c.is_ascii_digit()) {
                tags.push(clean.to_ascii_lowercase());
            }
        }
    }
    tags
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let mut chars = input.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}...", collected.trim_end())
    } else {
        collected
    }
}
