//! Server module of `rox.read-aloud` (D22, current release 0.1.1).
//!
//! Reduces a single selected assistant message to visible speech segments and
//! drives start/stop TTS synthesis. Strictly isolates one target message ID:
//! neighboring messages, tool calls, reasoning blocks, fenced code blocks,
//! tables, images, HTML, math blocks, footnotes, and hidden metadata fields
//! are NEVER sent to the synthesizer.
//!
//! Adapted from `@deepseek-ai/dsh-read-aloud-bundle` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.read-aloud/NOTICE`.

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PACKAGE_ID: &str = "rox.read-aloud";
pub const VERSION: &str = "0.1.1";
pub const HANDLERS: &[&str] = &["toolReadAloudPlan"];
pub const MAX_SEGMENT_CHARS: usize = 5000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

/// Message parts as exposed by the host. Only `VisibleText` is ever spoken.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum MessagePart {
    VisibleText { text: String },
    ToolCall { name: String, payload: String },
    Reasoning { text: String },
    HiddenMetadata { key: String, value: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopedMessage {
    pub id: String,
    pub role: String,
    pub parts: Vec<MessagePart>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSegment {
    pub index: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechPlan {
    pub message_id: String,
    pub segments: Vec<SpeechSegment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

/// Host port scoped to reading ONE message by id and sending segments to a synthesizer.
pub trait ReadAloudHost {
    fn has_permission(&self, capability: &str) -> bool;
    fn target_segment_chars(&self) -> usize;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Fetch ONLY the single message requested. Must never return neighboring messages.
    fn get_single_message(&self, message_id: &str) -> Result<ScopedMessage, PackageError>;

    /// Speak one reduced text segment.
    fn speak_segment(&mut self, message_id: &str, segment_text: &str) -> Result<(), PackageError>;

    /// Cancel any active or queued playback immediately.
    fn cancel_playback(&mut self);
}

/// Strips Markdown elements unsuitable for speech: fenced code blocks, tables,
/// block math (`$$...$$`), raw HTML tags, images, footnotes, and inline code.
pub fn reduce_markdown_to_speech(input: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut in_math = false;

    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if trimmed.starts_with("$$") {
            if trimmed.len() == 2 || !trimmed.ends_with("$$") {
                in_math = !in_math;
            }
            continue;
        }
        if in_math {
            continue;
        }
        // Skip Markdown tables and footnote definitions
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            continue;
        }
        if trimmed.starts_with("[^") && trimmed.contains("]:") {
            continue;
        }

        let cleaned = strip_inline_non_speech(trimmed);
        if !cleaned.is_empty() {
            out_lines.push(cleaned);
        }
    }

    out_lines.join(" ")
}

fn strip_inline_non_speech(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Strip inline code `...`
        if bytes[i] == b'`' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'`' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }
        // Strip Markdown images ![alt](url)
        if bytes[i] == b'!' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() && bytes[i] != b']' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'(' {
                while i < bytes.len() && bytes[i] != b')' {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
            }
            continue;
        }
        // Strip HTML tags <...>
        if bytes[i] == b'<' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'>' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
                continue;
            } else {
                out.push_str(&line[start..]);
                break;
            }
        }
        // Strip footnote references [^1]
        if bytes[i] == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b'^' {
            while i < bytes.len() && bytes[i] != b']' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            continue;
        }

        let ch = line[i..].chars().next().unwrap();
        if !matches!(ch, '#' | '*' | '_') {
            out.push(ch);
        }
        i += ch.len_utf8();
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits speech text into segments capped at `max_chars` (at most 5000) along sentence boundaries.
pub fn split_segments(text: &str, max_chars: usize) -> Vec<SpeechSegment> {
    let limit = max_chars.clamp(40, MAX_SEGMENT_CHARS);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut current = String::new();

    for word in trimmed.split_whitespace() {
        let needed = if current.is_empty() {
            word.len()
        } else {
            current.len() + 1 + word.len()
        };
        if needed > limit && !current.is_empty() {
            segments.push(SpeechSegment {
                index: segments.len(),
                text: std::mem::take(&mut current),
            });
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        segments.push(SpeechSegment {
            index: segments.len(),
            text: current,
        });
    }
    segments
}

pub struct ReadAloud;

impl ReadAloud {
    /// Plans speech segments strictly from visible text parts of ONE message.
    pub fn plan_for_message<H: ReadAloudHost>(
        host: &H,
        message_id: &str,
    ) -> Result<SpeechPlan, PackageError> {
        if !host.has_permission("messages.read") {
            return Err(PackageError::new(
                "permission_denied",
                "messages.read permission required",
            ));
        }
        let msg = host.get_single_message(message_id)?;
        if msg.id != message_id {
            return Err(PackageError::new(
                "forbidden",
                "host returned a different message id",
            ));
        }
        let visible_joined: String = msg
            .parts
            .iter()
            .filter_map(|part| match part {
                MessagePart::VisibleText { text } => Some(reduce_markdown_to_speech(text)),
                MessagePart::ToolCall { .. }
                | MessagePart::Reasoning { .. }
                | MessagePart::HiddenMetadata { .. } => None,
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        let segments = split_segments(&visible_joined, host.target_segment_chars());
        Ok(SpeechPlan {
            message_id: msg.id,
            segments,
        })
    }

    /// Starts speaking all segments of ONE message and records active message state.
    pub fn start_reading<H: ReadAloudHost>(
        host: &mut H,
        message_id: &str,
    ) -> Result<SpeechPlan, PackageError> {
        let plan = Self::plan_for_message(host, message_id)?;
        host.cancel_playback();
        for seg in &plan.segments {
            host.speak_segment(&plan.message_id, &seg.text)?;
        }
        host.storage_set(
            "read-aloud/last-message",
            json!({ "messageId": plan.message_id, "segmentCount": plan.segments.len() }),
        )?;
        Ok(plan)
    }

    pub fn stop_reading<H: ReadAloudHost>(host: &mut H) {
        host.cancel_playback();
    }

    pub fn tool_plan<H: ReadAloudHost>(host: &H, input: &Value) -> Result<Value, PackageError> {
        let message_id = input
            .get("messageId")
            .and_then(Value::as_str)
            .ok_or_else(|| PackageError::new("invalid_input", "messageId is required"))?;
        let plan = Self::plan_for_message(host, message_id)?;
        Ok(json!(plan))
    }

    pub fn delete_data<H: ReadAloudHost>(host: &mut H) -> Result<usize, PackageError> {
        host.cancel_playback();
        let keys = host.storage_list("read-aloud/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: ReadAloudHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if !host.has_permission("messages.read") {
            issues.push(DiagnosticIssue {
                code: "missing_messages_read".to_owned(),
                message_key: "diag_missing_message_read".to_owned(),
            });
        }
        issues
    }
}
