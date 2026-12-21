use super::*;
use crate::UsageContext;
use tokio::sync::mpsc;

struct Sent(mpsc::UnboundedSender<UsageEvent>);

impl UsageRecorder for Sent {
    fn record(&self, event: UsageEvent) {
        self.0.send(event).unwrap();
    }
}

const BOT: Uuid = Uuid::from_u128(1);
const RUNNING: Uuid = Uuid::from_u128(2);
const CHATTING: Uuid = Uuid::from_u128(3);
const TEAMS: Uuid = Uuid::from_u128(4);
const UNREADABLE: Uuid = Uuid::from_u128(5);
const RUNNING_UNLIMITED: Uuid = Uuid::from_u128(6);
const RUN: RoutineUsage = RoutineUsage {
    routine_id: Uuid::from_u128(10),
    root_id: Uuid::from_u128(11),
    run_id: Some(RUNNING),
    step: None,
};

struct Sessions;

impl BotSessions for Sessions {
    fn find(
        &self,
        id: Uuid,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<BotSession>>> + Send + '_>> {
        Box::pin(async move {
            match id {
                RUNNING => Ok(Some(BotSession {
                    bot_id: BOT,
                    running: Some(RUN),
                    held_to_limit: true,
                })),
                RUNNING_UNLIMITED => Ok(Some(BotSession {
                    bot_id: BOT,
                    running: Some(RUN),
                    held_to_limit: false,
                })),
                CHATTING => Ok(Some(BotSession {
                    bot_id: BOT,
                    running: None,
                    held_to_limit: false,
                })),
                UNREADABLE => Err(anyhow::anyhow!("the database is away")),
                _ => Ok(None),
            }
        })
    }
}

#[tokio::test]
async fn a_bots_session_spends_as_the_bot_and_its_run_as_background() {
    let (sender, mut recorded) = mpsc::unbounded_channel();
    let recorder = for_bot_sessions(Arc::new(Sent(sender)), Arc::new(Sessions));

    for (session, feature, expected) in [
        (
            Some(RUNNING),
            AiFeature::AgentSession,
            (AiFeature::BotBackground, Some(BOT), Some(RUN)),
        ),
        (
            Some(RUNNING),
            AiFeature::WebSearch,
            (AiFeature::BotBackground, Some(BOT), Some(RUN)),
        ),
        (
            Some(RUNNING),
            AiFeature::ChatRename,
            (AiFeature::ChatRename, Some(BOT), None),
        ),
        (
            Some(RUNNING_UNLIMITED),
            AiFeature::AgentSession,
            (AiFeature::AgentSession, Some(BOT), None),
        ),
        (
            Some(CHATTING),
            AiFeature::AgentSession,
            (AiFeature::AgentSession, Some(BOT), None),
        ),
        (
            Some(TEAMS),
            AiFeature::AgentSession,
            (AiFeature::AgentSession, None, None),
        ),
        (
            Some(UNREADABLE),
            AiFeature::AgentSession,
            (AiFeature::AgentSession, None, None),
        ),
        (None, AiFeature::Chat, (AiFeature::Chat, None, None)),
    ] {
        recorder.record(
            UsageContext::system(feature)
                .with_agent_session(session)
                .into_provider_credits_event("tavily".into(), 1),
        );
        let event = recorded.recv().await.unwrap();
        assert_eq!((event.feature, event.bot_id, event.routine), expected);
    }
}
