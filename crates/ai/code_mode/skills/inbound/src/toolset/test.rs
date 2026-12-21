use ai_toolset::{RequestContext, ToolSet};
use bot_id::BotId;
use skills_core::service::SkillServiceImpl;
use skills_core::service::test::{
    FakeLister, FakeReader, FakeSearcher, FakeSkillSets, skill, user,
};

use super::{SkillToolContext, skill_toolset};

#[tokio::test]
async fn discovery_and_reading_work_through_json_tool_dispatch() {
    let id = uuid::Uuid::from_u128(1);
    let service = SkillServiceImpl::new(
        FakeSearcher::unused(),
        FakeLister::returning(vec![skill(1, "Review code", Some(100))]),
        FakeReader::skill(),
        FakeSkillSets::empty(),
    );
    let context = SkillToolContext::new(service);
    let tools = skill_toolset();
    let listed = tools
        .try_tool_call(
            context.clone(),
            RequestContext::new(user()),
            "ListSkills",
            &serde_json::json!({}),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(listed["results"][0]["documentId"], id.to_string());
    let args = serde_json::json!({"documentId": listed["results"][0]["documentId"]});
    let read = tools
        .try_tool_call(
            context.clone(),
            RequestContext::new(user()),
            "ReadSkill",
            &args,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read["name"], "Review code");
    assert_eq!(read["content"], "# Review\n\nFollow every step.\n");
    assert!(
        tools
            .try_tool_call(
                context,
                RequestContext::new(user()),
                "ReadSkill",
                &serde_json::json!({"documentId":"invalid"})
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn an_agents_tools_leave_out_and_refuse_the_skill_it_has_off() {
    let id = uuid::Uuid::from_u128(1);
    let sets = FakeSkillSets::owning(&[BotId::TEST_A, BotId::TEST_B]);
    sets.store(BotId::TEST_A, id, false);
    let context = |bot| {
        SkillToolContext::new(SkillServiceImpl::new(
            FakeSearcher::unused(),
            FakeLister::returning(vec![skill(1, "Review code", Some(100))]),
            FakeReader::skill(),
            sets.clone(),
        ))
        .with_actor(bot)
    };
    let tools = skill_toolset();
    // An id in the arguments does not choose whose skills are used.
    let arguments = serde_json::json!({
        "documentId": id,
        "botId": BotId::TEST_B.as_uuid(),
    });

    let off = context(BotId::TEST_A);
    let listed = tools
        .try_tool_call(
            off.clone(),
            RequestContext::new(user()),
            "ListSkills",
            &serde_json::json!({}),
        )
        .await
        .unwrap()
        .unwrap();
    let refused = tools
        .try_tool_call(off, RequestContext::new(user()), "ReadSkill", &arguments)
        .await
        .unwrap()
        .unwrap_err();
    let read = tools
        .try_tool_call(
            context(BotId::TEST_B),
            RequestContext::new(user()),
            "ReadSkill",
            &arguments,
        )
        .await
        .unwrap()
        .unwrap();

    assert!(!listed.to_string().contains(&id.to_string()));
    assert!(refused.description.contains("turned off"));
    assert_eq!(read["name"], "Review code");
}
