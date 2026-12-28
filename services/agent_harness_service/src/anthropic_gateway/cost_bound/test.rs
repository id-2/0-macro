use serde_json::json;

use super::*;

/// Opus 5.5's published rates, in picodollars per token.
const OPUS: TokenRates = TokenRates {
    input: 4_000_000,
    output: 20_000_000,
    cache_read: 200_000,
    cache_write: 5_000_000,
    reasoning: 20_000_000,
};
const MODEL_INPUT: u64 = 1_000_000;
const OUTPUT: u64 = 32_000;

fn micro_usd(request: &Value, rates: TokenRates) -> u64 {
    let sent = serde_json::to_vec(request).unwrap().len();
    most_expensive(request, sent, MODEL_INPUT, OUTPUT, rates)
        .unwrap()
        .units()
        / 1_000_000
}

fn turn(content: Value) -> Value {
    json!({
        "model": "claude-opus-5-5",
        "max_tokens": OUTPUT,
        "system": [{ "type": "text", "text": "Work.", "cache_control": { "type": "ephemeral" } }],
        "tools": [{ "name": "read", "input_schema": { "type": "object" } }],
        "thinking": { "type": "adaptive" },
        "messages": [{ "role": "user", "content": content }],
    })
}

#[test]
fn an_ordinary_turn_on_a_large_model_fits_the_default_ceiling() {
    // About 60,000 tokens of English, far more than a routine starts with.
    let request = turn(json!([{ "type": "text", "text": "a word ".repeat(34_000) }]));

    let bound = i64::try_from(micro_usd(&request, OPUS)).unwrap();

    assert!(
        bound < scheduled_action_core::sponsorship::DEFAULT_SUGGESTED_CEILING_MICRO_USD / 2,
        "{bound}"
    );
}

#[test]
fn the_bound_covers_a_token_for_every_byte_at_the_dearest_rate() {
    let request = turn(json!("Привет ".repeat(1_000)));
    let sent = u64::try_from(serde_json::to_vec(&request).unwrap().len()).unwrap();

    for (rates, dearest) in [
        (OPUS, OPUS.cache_write),
        (
            TokenRates {
                input: 9_000_000,
                ..OPUS
            },
            9_000_000,
        ),
    ] {
        let every_byte = (sent * dearest + OUTPUT * rates.output) / 1_000_000;
        assert!(micro_usd(&request, rates) >= every_byte);
    }
}

#[test]
fn a_longer_request_is_bounded_higher_up_to_the_models_input() {
    let short = micro_usd(&turn(json!("a")), OPUS);
    let long = micro_usd(&turn(json!("a".repeat(100_000))), OPUS);
    let over = micro_usd(&turn(json!("a".repeat(3_000_000))), OPUS);

    assert!(short < long && long < over);
    assert_eq!(
        over,
        (MODEL_INPUT * OPUS.cache_write + OUTPUT * OPUS.output) / 1_000_000
    );
}

#[test]
fn a_tool_added_with_its_definition_is_bounded_by_its_text() {
    let added = turn(json!([{
        "type": "tool_addition",
        "tool": { "type": "tool_definition", "definition": { "name": "read" } },
    }]));

    assert!(micro_usd(&added, OPUS) < micro_usd(&turn(json!("a".repeat(1_000))), OPUS));
}

#[test]
fn the_bound_leaves_room_for_every_notice_one_call_can_carry() {
    let notices = 20 * 2_000 * OPUS.cache_write / 1_000_000;
    let request = turn(json!("a"));

    assert!(micro_usd(&request, OPUS) >= notices + OUTPUT * OPUS.output / 1_000_000);
}

#[test]
fn what_the_provider_may_expand_is_bounded_by_the_models_input() {
    let whole = (MODEL_INPUT * OPUS.cache_write + OUTPUT * OPUS.output) / 1_000_000;
    let with = |field: &str, value: Value| {
        let mut request = turn(json!("a"));
        request[field] = value;
        request
    };

    for request in [
        with("mcp_servers", json!([{ "url": "https://mcp.example" }])),
        with("fallbacks", json!([{ "model": "claude-opus-5" }])),
        with("context_management", json!({ "edits": [] })),
        with("messages", json!("not a list")),
        turn(json!([{ "type": "search_result", "source": "a" }])),
        turn(json!([{
            "type": "tool_result",
            "tool_use_id": "t",
            "content": [{ "type": "tool_reference", "tool_name": "read" }],
        }])),
        turn(json!([{ "text": "a block without a type" }])),
        turn(json!([{
            "type": "tool_addition",
            "tool": { "type": "tool_reference", "name": "read" },
        }])),
        turn(json!([{
            "type": "tool_addition",
            "tool": {
                "type": "tool_definition",
                "definition": { "type": "web_search_20250305", "name": "web_search" },
            },
        }])),
    ] {
        assert_eq!(micro_usd(&request, OPUS), whole, "{request}");
    }
}
