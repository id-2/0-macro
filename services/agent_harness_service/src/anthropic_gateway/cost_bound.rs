//! The most one sponsored call can cost, which its hold reserves.
//!
//! A hold as large as the model's whole context would exceed an ordinary
//! ceiling before any work is done, so a request is bounded by what it
//! carries.

use ai_usage_core::financial::{FinancialResult, PublicUsage, TokenRates, TrustedTokenUsage};
use serde_json::Value;

#[cfg(test)]
mod test;

/// Input tokens the request's bytes don't show: the prompt the provider adds
/// for tool use, and screen notices, which are claimed after the hold. One
/// claim takes up to 20 notices with a note of up to 2,000 characters each.
const UNSEEN_INPUT_TOKENS: u64 = 65_536;

/// Request fields that add no input beyond their own text. Anything else, such
/// as `mcp_servers`, `fallbacks` or `context_management`, may make the
/// provider read or run more than was sent.
const PLAIN_FIELDS: &[&str] = &[
    "cache_control",
    "max_tokens",
    "messages",
    "metadata",
    "model",
    "output_config",
    "service_tier",
    "stop_sequences",
    "stream",
    "system",
    "temperature",
    "thinking",
    "tool_choice",
    "tools",
    "top_k",
    "top_p",
];

/// Content blocks whose tokens are all in their own text.
const PLAIN_BLOCKS: &[&str] = &[
    "redacted_thinking",
    "text",
    "thinking",
    "tool_removal",
    "tool_result",
    "tool_use",
];

/// The most `request`, sent as `sent_bytes` of JSON, can cost at `rates` when
/// the model takes at most `model_input` tokens and answers `output` at most.
///
/// Input is billed once, as uncached, read from the cache or written to it, so
/// all of it is priced at the dearest of the three; an answer's reasoning is
/// likewise part of its output.
pub(super) fn most_expensive(
    request: &Value,
    sent_bytes: usize,
    model_input: u64,
    output: u64,
    rates: TokenRates,
) -> FinancialResult<PublicUsage> {
    let input = if is_plain(request) {
        // A token stands for at least one byte of the text it encodes.
        u64::try_from(sent_bytes)
            .unwrap_or(u64::MAX)
            .saturating_add(UNSEEN_INPUT_TOKENS)
            .min(model_input)
    } else {
        model_input
    };
    let dearest = TokenRates {
        input: rates.input.max(rates.cache_read).max(rates.cache_write),
        output: rates.output.max(rates.reasoning),
        cache_read: 0,
        cache_write: 0,
        reasoning: 0,
    };
    dearest.price(TrustedTokenUsage::from_disjoint(input, output, 0, 0, 0))
}

/// Whether everything the model reads for `request` is text within it.
fn is_plain(request: &Value) -> bool {
    let Some(fields) = request.as_object() else {
        return false;
    };
    let text_or_blocks = |content: Option<&Value>| content.is_none_or(is_plain_content);
    fields
        .keys()
        .all(|field| PLAIN_FIELDS.contains(&field.as_str()))
        && text_or_blocks(fields.get("system"))
        && fields.get("messages").is_none_or(|messages| {
            messages.as_array().is_some_and(|messages| {
                messages
                    .iter()
                    .all(|message| text_or_blocks(message.get("content")))
            })
        })
}

/// Text, or blocks that are all in [`PLAIN_BLOCKS`], nested ones included.
fn is_plain_content(content: &Value) -> bool {
    match content {
        Value::Null | Value::String(_) => true,
        Value::Array(blocks) => {
            blocks
                .iter()
                .all(|block| match block.get("type").and_then(Value::as_str) {
                    Some("tool_addition") => defines_a_client_tool(block),
                    Some(kind) => {
                        PLAIN_BLOCKS.contains(&kind)
                            && block.get("content").is_none_or(is_plain_content)
                    }
                    None => false,
                })
        }
        Value::Bool(_) | Value::Number(_) | Value::Object(_) => false,
    }
}

/// Whether a `tool_addition` spells out the tool it adds, one the caller runs.
/// By reference, the provider renders a definition the block doesn't carry.
fn defines_a_client_tool(addition: &Value) -> bool {
    addition.pointer("/tool/type").and_then(Value::as_str) == Some("tool_definition")
        && addition
            .pointer("/tool/definition")
            .and_then(Value::as_object)
            .is_some_and(|definition| definition.get("type").is_none_or(|kind| kind == "custom"))
}
