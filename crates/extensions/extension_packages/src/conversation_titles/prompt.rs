//! System prompt and JSON framing ported from DeepSeek Harness
//! `packages/experimental/session-title-all-prompts-llm/src/index.ts:83-105`
//! (MIT, Copyright (c) 2026 DeepSeek, rev `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`).

use crate::conversation_titles::host::{TitleConfig, UserPrompt};
use serde_json::json;

/// Language-aware system instruction with the 4 title-stability rules when an
/// existing generated title is anchored.
pub fn system_prompt(config: &TitleConfig, has_current_title: bool) -> String {
    let mut lines = vec![
        "Create a concise title for an AI assistant conversation from the supplied human messages."
            .to_owned(),
        "Return only the title on one line, in plain text of natural language, with no quotes, prefix, explanation, Markdown, XML, or terminal control codes. No code is allowed."
            .to_owned(),
        "Use the language of the messages.".to_owned(),
        format!(
            "Aim for about {} words in non-CJK languages or {} CJK characters.",
            config.target_words, config.target_cjk_characters
        ),
        "If the messages give little to name, still return a short best-effort title, such as Greeting, instead of explaining."
            .to_owned(),
    ];
    if has_current_title {
        lines.push(
            "An existing title is supplied as currentTitle. If it still accurately describes the main topic or task, return it exactly unchanged."
                .to_owned(),
        );
        lines.push(
            "Follow-up questions, additional details within the same topic, acknowledgements such as \"thanks\", and requests to continue do not by themselves justify a title change."
                .to_owned(),
        );
        lines.push(
            "Do not reword, polish, shorten, or replace synonyms in an adequate title. Keeping its exact wording takes priority over the target length."
                .to_owned(),
        );
        lines.push(
            "Change the title only when the messages materially change or expand the main topic or task so that the existing title is no longer accurate."
                .to_owned(),
        );
    }
    lines.join("\n")
}

/// Frames human prompts (and optional `currentTitle`) as JSON so user text
/// cannot break structural delimiters.
pub fn frame_messages(messages: &[UserPrompt], current_title: Option<&str>) -> String {
    match current_title {
        Some(title) => {
            let payload = json!({
                "currentTitle": title,
                "messages": messages,
            });
            format!("Update the session title from this JSON object:\n{payload}")
        }
        None => {
            let payload = json!(messages);
            format!("Generate the session title from this JSON array of human messages:\n{payload}")
        }
    }
}
