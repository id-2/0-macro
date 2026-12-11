//! Response parsing and title normalization ported from DeepSeek Harness
//! `packages/experimental/session-title-all-prompts-llm/src/index.ts:108-145`
//! (MIT, Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).

use crate::conversation_titles::PackageError;
use crate::conversation_titles::host::{ModelFinish, ModelResponse};

/// Extracts the title from raw model output: first non-empty line, stripping
/// full-line asterisk emphasis (`*...*`, `**...**`, `***...***`) unless the
/// inner text itself contains that marker.
pub fn title_from_output(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|item| !item.is_empty())
        .unwrap_or("");
    for marker in ["***", "**", "*"] {
        if let Some(rest) = line.strip_prefix(marker)
            && let Some(inner) = rest.strip_suffix(marker)
            && !inner.is_empty()
            && !inner.starts_with(char::is_whitespace)
            && !inner.ends_with(char::is_whitespace)
            && !inner.contains(marker)
        {
            return inner.to_owned();
        }
    }
    line.to_owned()
}

/// Strips control characters and collapses whitespace into single spaces.
pub fn normalize_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Validates model completion and returns a clean, non-empty title.
pub fn parse_model_response(response: &ModelResponse) -> Result<String, PackageError> {
    match response.finish {
        ModelFinish::Stop => {}
        ModelFinish::ToolCalls => {
            return Err(PackageError::new(
                "invalid_input",
                "tool_calls_rejected",
                "title output must contain text only",
            ));
        }
        ModelFinish::MaxTokens => {
            return Err(PackageError::new(
                "invalid_input",
                "max_tokens_reached",
                "title output reached maxOutputTokens",
            ));
        }
    }
    if response.has_tool_call {
        return Err(PackageError::new(
            "invalid_input",
            "tool_calls_rejected",
            "title output must contain text only",
        ));
    }
    let title = normalize_title(&title_from_output(&response.text));
    if title.is_empty() {
        return Err(PackageError::new(
            "invalid_input",
            "empty_title",
            "title model produced no text",
        ));
    }
    Ok(title)
}
