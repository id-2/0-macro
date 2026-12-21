use std::sync::Arc;

use ai_toolset::{RequestContext, ToolSet as _};
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::json;

use skills_core::service::test::FakeSkillSets;
use skills_registry_core::{
    service::SkillsRegistryServiceImpl, starter_catalog::builtin_starter_skills,
    testing::InMemorySkillsRepo,
};

use super::{SkillsRegistryToolContext, skills_registry_toolset};

const MCP_USER: &str = "macro|skills-mcp-user@rox.one";

fn req(user: &str) -> RequestContext {
    RequestContext::new(RoxUserIdStr::try_from(user.to_owned()).unwrap())
}

#[tokio::test]
async fn mcp_skills_toolset_executes_list_read_load_and_unload() {
    let svc = Arc::new(SkillsRegistryServiceImpl::new(
        InMemorySkillsRepo::default(),
        FakeSkillSets::empty(),
    ));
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
    assert_eq!(
        listed["items"].as_array().unwrap().len(),
        builtin_starter_skills().len()
    );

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

#[tokio::test]
async fn a_bots_tools_refuse_the_skill_it_has_off_by_slug_too() {
    let off = builtin_starter_skills()[0].clone();
    let sets = FakeSkillSets::owning(&[BotId::TEST_A]);
    sets.store(BotId::TEST_A, off.skill_id, false);
    let tools = skills_registry_toolset::<SkillsRegistryServiceImpl<InMemorySkillsRepo>>();
    let context = SkillsRegistryToolContext::new(Arc::new(SkillsRegistryServiceImpl::new(
        InMemorySkillsRepo::default(),
        sets,
    )))
    .with_session_id(Some("session"))
    .with_actor(BotId::TEST_A);

    for (tool, arguments) in [
        ("skills_read", json!({ "id_or_slug": off.slug })),
        ("skills_load", json!({ "slug": off.slug })),
    ] {
        let refused = tools
            .try_tool_call(context.clone(), req(MCP_USER), tool, &arguments)
            .await
            .unwrap()
            .unwrap_err();
        assert!(refused.description.contains("turned off"), "{tool}");
    }
}
