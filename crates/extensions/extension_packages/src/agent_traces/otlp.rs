//! Scrubbed OTLP/JSON export builder for `rox.agent-traces`.

use serde_json::{Value, json};

use super::host::SessionSnapshot;
use super::redact::scrub_text;
use super::trace::Turn;

fn hash32(input: &str, seed: u32) -> u32 {
    let mut hash = 0x811c_9dc5_u32 ^ seed;
    for b in input.bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2c1b_3c6d);
    hash ^ (hash >> 12)
}

fn hex_id(input: &str, words: usize) -> String {
    let mut out = String::with_capacity(words * 8);
    for w in 0..words {
        let seed = (w as u32).wrapping_mul(0x9e37_79b9);
        out.push_str(&format!("{:08x}", hash32(input, seed)));
    }
    if out.bytes().all(|b| b == b'0') {
        out.pop();
        out.push('1');
    }
    out
}

fn nanos(ms: i64) -> String {
    format!("{}000000", ms.max(0))
}

/// Serializes turns into OTLP JSON (`ExportTraceServiceRequest`) with every
/// string attribute scrubbed via [`scrub_text`].
pub fn to_otlp_json(
    session: &SessionSnapshot,
    turns: &[Turn],
    now_ms: i64,
    version: &str,
    include_arguments: bool,
) -> Value {
    let mut spans = Vec::new();

    for turn in turns {
        let trace_id = hex_id(&format!("{}/{}", session.id, turn.id), 4);
        let root_id = hex_id(&format!("{}/{}/turn", session.id, turn.id), 2);
        let turn_end = turn.end_ms.unwrap_or_else(|| now_ms.max(turn.start_ms));

        spans.push(json!({
            "traceId": trace_id,
            "spanId": root_id,
            "name": format!("turn #{}", turn.index),
            "kind": 1,
            "startTimeUnixNano": nanos(turn.start_ms),
            "endTimeUnixNano": nanos(turn_end),
            "attributes": [
                { "key": "gen_ai.operation.name", "value": { "stringValue": "invoke_agent" } },
                { "key": "rox.turn.prompt", "value": { "stringValue": scrub_text(&turn.prompt) } },
                { "key": "rox.turn.status", "value": { "stringValue": turn.status } }
            ],
            "status": if turn.status == "failed" {
                json!({ "code": 2, "message": "turn failed" })
            } else {
                json!({ "code": 0 })
            }
        }));

        for span in &turn.spans {
            let sid = hex_id(&format!("{}/{}/{}", session.id, turn.id, span.id), 2);
            let parent = span
                .parent_id
                .as_ref()
                .map(|p| hex_id(&format!("{}/{}/{}", session.id, turn.id, p), 2))
                .unwrap_or_else(|| root_id.clone());
            let clean_name = scrub_text(&span.name);
            let clean_detail = scrub_text(&span.detail);
            let mut attrs = vec![
                json!({ "key": "gen_ai.operation.name", "value": { "stringValue": if span.kind == "subagent" { "invoke_agent" } else { "execute_tool" } } }),
                json!({ "key": "gen_ai.tool.name", "value": { "stringValue": clean_name } }),
                json!({ "key": "rox.span.kind", "value": { "stringValue": span.kind } }),
            ];
            if include_arguments && !clean_detail.is_empty() {
                attrs.push(
                    json!({ "key": "rox.span.detail", "value": { "stringValue": clean_detail } }),
                );
            }
            spans.push(json!({
                "traceId": trace_id,
                "spanId": sid,
                "parentSpanId": parent,
                "name": format!("execute_tool {clean_name}"),
                "kind": 1,
                "startTimeUnixNano": nanos(span.start_ms),
                "endTimeUnixNano": nanos(span.end_ms.unwrap_or_else(|| now_ms.max(span.start_ms))),
                "attributes": attrs,
                "status": if span.status == "failed" {
                    json!({ "code": 2, "message": span.error.as_deref().map(scrub_text).unwrap_or_else(|| "failed".to_owned()) })
                } else {
                    json!({ "code": 0 })
                }
            }));
        }
    }

    json!({
        "resourceSpans": [{
            "resource": {
                "attributes": [
                    { "key": "service.name", "value": { "stringValue": "rox" } },
                    { "key": "rox.session.id", "value": { "stringValue": session.id } },
                    { "key": "rox.session.title", "value": { "stringValue": scrub_text(&session.title) } }
                ]
            },
            "scopeSpans": [{
                "scope": { "name": "rox.agent-traces", "version": version },
                "spans": spans
            }]
        }]
    })
}
