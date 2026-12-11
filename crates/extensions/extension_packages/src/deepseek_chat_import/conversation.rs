//! Branch selection and fragment conversion for DeepSeek chat exports.
//!
//! Adapted from DeepSeek Harness `@deepseek-ai/dsh-deepseek-chat-import`
//! (`packages/experimental/deepseek-chat-import/src/conversation.ts`, rev
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`, MIT, Copyright (c) 2026 DeepSeek).
//! Notices: `extensions/rox.ext.deepseek-chat-import/NOTICE`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PackageError;
use super::format::{
    ExportFileEntry, ExportMessage, ExportRole, ExportSessionFile, ReadLinkItem, SearchResultItem,
    is_valid_timestamp,
};

/// One converted Rox chat message produced from a DeepSeek export turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedMessage {
    pub role: String,
    pub markdown: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
    pub timestamp: String,
}

/// One converted DeepSeek conversation ready for Rox chat creation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertedConversation {
    pub source_id: String,
    pub title: String,
    pub created_at: String,
    pub messages: Vec<ImportedMessage>,
}

/// Select the active branch from root to `current_message_id` (or greatest id).
/// Detects empty trees, duplicate ids, missing parents, and parent cycles.
pub fn select_branch(file: &ExportSessionFile) -> Result<Vec<&ExportMessage>, PackageError> {
    let mut by_id: BTreeMap<u64, &ExportMessage> = BTreeMap::new();
    let mut newest: Option<&ExportMessage> = None;
    for msg in &file.messages {
        if by_id.insert(msg.id, msg).is_some() {
            return Err(PackageError::new(
                "invalid_input",
                format!("duplicate message id {}", msg.id),
            ));
        }
        if newest.is_none_or(|n| msg.id > n.id) {
            newest = Some(msg);
        }
    }
    let Some(newest) = newest else {
        return Err(PackageError::new(
            "invalid_input",
            "conversation has no messages",
        ));
    };

    let start = file
        .current_message_id
        .and_then(|id| by_id.get(&id).copied())
        .unwrap_or(newest);

    let mut chain = Vec::new();
    let mut current = start;
    loop {
        if chain.len() == by_id.len() {
            return Err(PackageError::new(
                "invalid_input",
                format!("message {} is part of a parent cycle", current.id),
            ));
        }
        chain.push(current);
        match current.parent_id {
            None => {
                chain.reverse();
                return Ok(chain);
            }
            Some(parent_id) => {
                let Some(parent) = by_id.get(&parent_id).copied() else {
                    return Err(PackageError::new(
                        "invalid_input",
                        format!("message parent {parent_id} does not exist"),
                    ));
                };
                current = parent;
            }
        }
    }
}

/// Normalize whitespace and truncate title to `max_title_chars`.
pub fn normalize_title(raw: Option<&str>, max_title_chars: usize) -> String {
    let collapsed: String = raw
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.is_empty() {
        return "Imported chat".to_owned();
    }
    collapsed.chars().take(max_title_chars.max(1)).collect()
}

/// Convert one DeepSeek export conversation into Rox chat messages.
pub fn convert_conversation(
    file: &ExportSessionFile,
    max_title_chars: usize,
) -> Result<ConvertedConversation, PackageError> {
    let chain = select_branch(file)?;
    let title = normalize_title(file.title.as_deref(), max_title_chars);
    let mut messages = Vec::new();

    let mut idx = 0usize;
    while idx < chain.len() {
        let user = chain[idx];
        if user.role != ExportRole::USER {
            idx += 1;
            continue;
        }
        if !is_valid_timestamp(&user.inserted_at) {
            return Err(PackageError::new(
                "invalid_input",
                format!("message {} has invalid inserted_at", user.id),
            ));
        }

        let reply = chain
            .get(idx + 1)
            .copied()
            .filter(|m| m.role == ExportRole::ASSISTANT);
        if reply.is_some() {
            idx += 2;
        } else {
            idx += 1;
        }

        // Question withdrawn by content filtering is omitted together with its reply.
        if reply.is_some_and(|r| r.status == "CONTENT_FILTER") {
            continue;
        }

        messages.push(ImportedMessage {
            role: "user".to_owned(),
            markdown: format_user_fragments(&user.fragments),
            reasoning: None,
            timestamp: user.inserted_at.clone(),
        });

        if let Some(assistant) = reply {
            if !is_valid_timestamp(&assistant.inserted_at) {
                return Err(PackageError::new(
                    "invalid_input",
                    format!("message {} has invalid inserted_at", assistant.id),
                ));
            }
            if assistant.status == "FINISHED" {
                let (markdown, reasoning) = format_assistant_fragments(&assistant.fragments);
                if !markdown.is_empty() || reasoning.is_some() {
                    messages.push(ImportedMessage {
                        role: "assistant".to_owned(),
                        markdown,
                        reasoning,
                        timestamp: assistant.inserted_at.clone(),
                    });
                }
            }
        }
    }

    if messages.is_empty() {
        return Err(PackageError::new(
            "invalid_input",
            "conversation has no importable turns",
        ));
    }

    let created_at = messages[0].timestamp.clone();
    Ok(ConvertedConversation {
        source_id: file.id.clone(),
        title,
        created_at,
        messages,
    })
}

fn format_user_fragments(fragments: &[Value]) -> String {
    let mut lines = Vec::new();
    for frag in fragments {
        let kind = frag.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "REQUEST" => {
                if let Some(content) = frag.get("content").and_then(Value::as_str) {
                    lines.push(content.to_owned());
                }
            }
            "FILE" => {
                // Keep file names as plain text (no fake unopenable file cards).
                if let Some(files_val) = frag.get("files")
                    && let Ok(files) =
                        serde_json::from_value::<Vec<ExportFileEntry>>(files_val.clone())
                {
                    for f in files {
                        let leaf = f
                            .file_name
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or("file")
                            .trim();
                        if !leaf.is_empty() {
                            lines.push(format!("[Attachment: {leaf}]"));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    lines.join("\n")
}

fn format_assistant_fragments(fragments: &[Value]) -> (String, Option<String>) {
    let mut body_parts = Vec::new();
    let mut thoughts = Vec::new();

    for frag in fragments {
        let kind = frag.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "THINK" => {
                if let Some(c) = frag.get("content").and_then(Value::as_str)
                    && !c.is_empty()
                {
                    thoughts.push(c.to_owned());
                }
            }
            "RESPONSE" => {
                if let Some(c) = frag.get("content").and_then(Value::as_str)
                    && !c.is_empty()
                {
                    body_parts.push(c.to_owned());
                }
            }
            "TOOL_SEARCH" => {
                if frag.get("status").and_then(Value::as_str) == Some("WIP") {
                    continue;
                }
                if let Some(results_val) = frag.get("results")
                    && let Ok(items) =
                        serde_json::from_value::<Vec<SearchResultItem>>(results_val.clone())
                {
                    let links: Vec<String> = items
                        .into_iter()
                        .filter(|i| i.url.starts_with("https://") || i.url.starts_with("http://"))
                        .map(|i| {
                            let label = i
                                .title
                                .filter(|t| !t.trim().is_empty())
                                .unwrap_or_else(|| i.url.clone());
                            format!("- [{label}]({})", i.url)
                        })
                        .collect();
                    if !links.is_empty() {
                        body_parts.push(links.join("\n"));
                    }
                }
            }
            "TOOL_OPEN" => {
                if frag.get("status").and_then(Value::as_str) == Some("FINISHED")
                    && let Some(url) = frag.get("url").and_then(Value::as_str)
                    && (url.starts_with("https://") || url.starts_with("http://"))
                {
                    let title = frag
                        .get("title")
                        .and_then(Value::as_str)
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or(url);
                    body_parts.push(format!("- [{title}]({url})"));
                }
            }
            "READ_LINK" => {
                if let Some(results_val) = frag.get("results")
                    && let Ok(items) =
                        serde_json::from_value::<Vec<ReadLinkItem>>(results_val.clone())
                {
                    for item in items {
                        match (item.title.as_deref(), item.url.as_deref()) {
                            (Some(t), Some(u))
                                if u.starts_with("https://") || u.starts_with("http://") =>
                            {
                                body_parts.push(format!("- [{t}]({u})"));
                            }
                            (None, Some(u))
                                if u.starts_with("https://") || u.starts_with("http://") =>
                            {
                                body_parts.push(format!("- [{u}]({u})"));
                            }
                            (Some(t), None) if !t.trim().is_empty() => {
                                body_parts.push(t.to_owned())
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let reasoning = if thoughts.is_empty() {
        None
    } else {
        Some(thoughts.join("\n\n"))
    };
    (body_parts.join("\n\n"), reasoning)
}
