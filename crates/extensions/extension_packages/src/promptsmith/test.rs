use super::*;
use serde_json::json;

#[test]
fn promptsmith_flags_vague_prompt_and_returns_unified_diff() {
    let value = Promptsmith::call_tool(
        "refine",
        &json!({ "prompt": "maybe improve this somehow", "tone": "structured" }),
    )
    .unwrap();
    let result: RefinementResult = serde_json::from_value(value).unwrap();
    let codes: Vec<&str> = result.hints.iter().map(|h| h.code.as_str()).collect();
    assert!(codes.contains(&"vague_verb"));
    assert!(codes.contains(&"missing_acceptance"));
    assert!(codes.contains(&"ambiguous_scope"));
    assert!(result.patch.contains("--- a/prompt.md"));
    assert!(result.patch.contains("+++ b/prompt.md"));
    assert!(result.additions > result.deletions);
}

#[test]
fn promptsmith_rejects_empty_prompt_and_unknown_tool() {
    let empty = Promptsmith::call_tool("refine", &json!({ "prompt": "   " }));
    assert_eq!(empty.unwrap_err().code, "invalid_input");

    let unknown = Promptsmith::call_tool("other", &json!({}));
    assert_eq!(unknown.unwrap_err().code, "not_found");
}

#[test]
fn promptsmith_strict_mode_preserves_declared_scope() {
    let result = refine_prompt(
        "Update src/auth.rs and verify unit tests pass; output summary.",
        PromptTone::Strict,
    )
    .unwrap();
    assert!(result.hints.is_empty());
    assert!(result.refined.contains("restrict edits strictly"));
}
