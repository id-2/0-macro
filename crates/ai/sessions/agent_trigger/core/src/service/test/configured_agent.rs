use super::*;

#[tokio::test]
async fn non_coding_agent_mentions_dispatch_when_the_agent_flag_is_enabled() {
    for enabled in [false, true] {
        let posted = message(vec![mention_of(BotId::TEST_A)]);
        let mut bots = MockAgentBotLookup::new();
        bots.expect_get_agent().once().return_once(move |bot_id| {
            Box::pin(async move {
                let mut agent = private_agent(bot_id);
                agent.bot.has_agent = enabled;
                agent.is_coding = false;
                Ok(Some(agent))
            })
        });

        assert_eq!(mention_yields_event(&posted, bots).await, enabled);
    }
}

#[tokio::test]
async fn a_personal_bot_added_to_a_channel_answers_only_its_owner() {
    let owner = user().as_ref().to_owned();
    let coworker = "macro|some-owner@example.com".to_owned();
    for (bot_owner, answers) in [(owner, true), (coworker, false)] {
        let posted = message(vec![mention_of(BotId::TEST_A)]);
        let mut bots = MockAgentBotLookup::new();
        bots.expect_get_agent().once().return_once(move |bot_id| {
            Box::pin(async move {
                let owner = BotOwner::User { user_id: bot_owner };
                let mut agent = agent_with(bot_id, owner, AgentChannelScope::Selected);
                agent.personal = true;
                Ok(Some(agent))
            })
        });
        // The bot is in the channel, which used to be enough for anyone there.
        let mut facts = FactMocks::from(bots);
        facts
            .channels
            .expect_bot_active_in_channel()
            .returning(|_, _| Box::pin(async { Ok(true) }));

        assert_eq!(mention_yields_event(&posted, facts).await, answers);
    }
}
