use std::sync::Arc;

use ai_toolset::{RequestContext, ToolSet as _};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::json;

use skills_registry_core::{service::SkillsRegistryServiceImpl, testing::InMemorySkillsRepo};

use super::{SkillsRegistryToolContext, skills_registry_toolset};

const MCP_USER: &str = "macro|skills-mcp-user@rox.one";

fn req(user: &str) -> RequestContext {
    RequestContext::new(RoxUserIdStr::try_from(user.to_owned()).unwrap())
}

#[tokio::test]
async fn mcp_skills_toolset_executes_list_read_load_and_unload() {
    let svc = Arc::new(SkillsRegistryServiceImpl::new(InMemorySkillsRepo::default()));
    let tools = skills_registry_toolset::<SkillsRegistryServiceImpl<InMemorySkillsRepo>>();

    assert_eq!(tools.tools["skills_list"].annotations.title, "skills.list");
    assert_eq!(tools.tools["skills_read"].annotations.title, "skills.read");
    assert_eq!(tools.tools["skills_load"].annotations.title, "skills.load");
    assert_eq!(
        tools.tools["skills_unload"].annotations.title,
        "skills.unload"
    );

    let ctx = SkillsRegistryToolContext::new(svc).with_session_id(Some("mcp-session-1"));

    let listed = tools
        .try_tool_call(ctx.clone(), req(MCP_USER), "skills_list", &json!({}))
        .await
        .expect("skills_list dispatch")
        .expect("skills_list ok");
    assert_eq!(listed["items"].as_array().unwrap().len(), 6);

    let read_res = tools
        .try_tool_call(
            ctx.clone(),
            req(MCP_USER),
            "skills_read",
            &json!({ "id_or_slug": "routine-drafting" }),
        )
        .await
        .expect("skills_read dispatch")
        .expect("skills_read ok");
    assert_eq!(read_res["slug"], "routine-drafting");
    assert!(
        read_res["markdown_body"]
            .as_str()
            .unwrap()
            .contains("# Routine Drafting")
    );

    let loaded = tools
        .try_tool_call(
            ctx.clone(),
            req(MCP_USER),
            "skills_load",
            &json!({ "slug": "routine-drafting" }),
        )
        .await
        .expect("skills_load dispatch")
        .expect("skills_load ok");
    assert_eq!(loaded["session_id"], "mcp-session-1");
    assert_eq!(loaded["effective_skills"].as_array().unwrap().len(), 1);
    assert_eq!(loaded["journal_events_count"], 1);

    let unloaded = tools
        .try_tool_call(
            ctx,
            req(MCP_USER),
            "skills_unload",
            &json!({ "slug": "routine-drafting" }),
        )
        .await
        .expect("skills_unload dispatch")
        .expect("skills_unload ok");
    assert!(unloaded["effective_skills"].as_array().unwrap().is_empty());
    assert_eq!(unloaded["journal_events_count"], 2);
}
