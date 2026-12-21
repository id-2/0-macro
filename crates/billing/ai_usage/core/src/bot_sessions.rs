//! Attribute what an agent session spends to the user-owned bot it runs.

use std::pin::Pin;
use std::sync::Arc;

use rox_uuid::Uuid;

use crate::tracking::UsageTracking;
use crate::{AiFeature, RoutineUsage, UsageEvent, UsageRecorder, is_billable_feature};

#[cfg(test)]
mod test;

/// A session that runs a user-owned bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotSession {
    /// The bot.
    pub bot_id: Uuid,
    /// The routine run the session is carrying out now. `None` in a
    /// conversation: a finished run's follow-up chat, and talk while a run
    /// waits for its owner.
    pub running: Option<RoutineUsage>,
    /// Whether the run is held to its owner's daily limit for bots, which
    /// then pays for it. Only a personal bot's own routine is.
    pub held_to_limit: bool,
}

/// Looks up the user-owned bot behind an agent session.
pub trait BotSessions: Send + Sync {
    /// The session's bot, or `None` when the session is unknown or runs a
    /// bot no user owns.
    fn find(
        &self,
        agent_session_id: Uuid,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<BotSession>>> + Send + '_>>;
}

/// Record every event of a user-owned bot's session as that bot's. While the
/// session carries out a routine run the daily limit for bots pays for, its
/// billable usage is recorded as [`AiFeature::BotBackground`] of that run,
/// whatever feature spent it. Any other run stays what it was: background work
/// has no allowance, so without a limit nobody would pay for it.
///
/// The session is looked up off the recording call. When the lookup fails the
/// event is recorded as it came, so usage is never lost.
pub fn for_bot_sessions(
    recorder: Arc<dyn UsageRecorder>,
    sessions: Arc<dyn BotSessions>,
) -> Arc<dyn UsageRecorder> {
    Arc::new(BotSessionRecorder { recorder, sessions })
}

struct BotSessionRecorder {
    recorder: Arc<dyn UsageRecorder>,
    sessions: Arc<dyn BotSessions>,
}

impl UsageRecorder for BotSessionRecorder {
    fn record(&self, mut event: UsageEvent) {
        let Some(session_id) = event.agent_session_id else {
            self.recorder.record(event);
            return;
        };

        let recorder = self.recorder.clone();
        let sessions = self.sessions.clone();
        tokio::spawn(tracing::Instrument::in_current_span(async move {
            match sessions.find(session_id).await {
                Ok(Some(session)) => attribute(&mut event, session),
                Ok(None) => {}
                Err(error) => {
                    tracing::error!(
                        ?error,
                        %session_id,
                        "could not look up the bot a session's ai usage belongs to"
                    );
                }
            }
            recorder.record(event);
        }));
    }

    fn tracking(&self) -> Option<Arc<dyn UsageTracking>> {
        self.recorder.tracking()
    }
}

fn attribute(event: &mut UsageEvent, session: BotSession) {
    event.bot_id = Some(session.bot_id);

    // Usage nobody is billed for, such as a session's title, stays apart from
    // what the owner's daily limit is spent on.
    if let Some(run) = session.running
        && session.held_to_limit
        && is_billable_feature(event.feature)
    {
        event.feature = AiFeature::BotBackground;
        event.routine.get_or_insert(run);
    }
}
