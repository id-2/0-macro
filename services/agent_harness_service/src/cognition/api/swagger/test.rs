use ai_chat_core::models::FREE_MODEL;
use utoipa::OpenApi;

#[test]
fn openapi_publishes_the_chat_free_tier_model() {
    let doc = serde_json::to_value(super::ApiDoc::openapi()).unwrap();
    assert_eq!(
        doc["components"]["schemas"]["FreeTierModel"]["enum"],
        serde_json::json!([FREE_MODEL])
    );
}

#[test]
fn openapi_exports_stable_onboarding_sdk_operations() {
    let doc = serde_json::to_value(super::ApiDoc::openapi()).unwrap();
    for (path, method, operation) in [
        ("/onboarding/agent", "get", "get_agent_onboarding"),
        ("/onboarding/agent/start", "post", "start_agent_onboarding"),
        (
            "/onboarding/agent/advance",
            "post",
            "advance_agent_onboarding",
        ),
        (
            "/onboarding/agent/rollback",
            "post",
            "rollback_agent_onboarding",
        ),
    ] {
        assert_eq!(doc["paths"][path][method]["operationId"], operation);
    }
    assert_eq!(
        doc["components"]["schemas"]["AgentOnboardingClient"]["enum"],
        serde_json::json!(["claude", "chatgpt", "cursor", "cli", "other"])
    );
}
