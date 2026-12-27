//! Brings what a personal bot's automation found, or why it failed, into the
//! bot's direct chat with its owner. The run's inbox item is what notifies
//! them, so these posts are silent.

use std::sync::{Arc, OnceLock};

use agent_fold_core::lifecycle::LifecycleFold;
use agent_fold_core::model::Author;
use agent_session_core::model::AgentSessionId;
use agent_session_core::ports::AgentSessionLogRepo;
use anyhow::Result;
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::ports::{FinishedRoutineRun, RoutineRunObserver, RunEnd};
use tokio_util::task::TaskTracker;
use tracing::Instrument;
use uuid::Uuid;

use super::readers::{Readers, Wording};

#[cfg(test)]
mod test;

/// The most of an answer or an error that is posted; the run's own session
/// holds the rest.
const LONGEST: usize = 8_000;

/// Reads what a run's agent said last.
#[async_trait::async_trait]
pub(super) trait RunAnswers: Send + Sync + 'static {
    /// The last words of the agent in run `run`'s session, if it said any.
    async fn of_run(&self, run: Uuid) -> Result<Option<String>>;
}

/// [`RunAnswers`] over the stored sessions: a run's id is its session's.
pub(super) struct SessionAnswers<Logs>(pub(super) Logs);

#[async_trait::async_trait]
impl<Logs: AgentSessionLogRepo> RunAnswers for SessionAnswers<Logs> {
    async fn of_run(&self, run: Uuid) -> Result<Option<String>> {
        let log = self
            .0
            .list_by_session(AgentSessionId::new_from_uuid(run))
            .await?;
        let mut fold = LifecycleFold::new();
        for row in log {
            let _ = fold.push(row.entry);
        }
        let messages = fold.inner().messages();
        let mut by_agent = messages
            .iter()
            .filter(|message| matches!(message.author, Author::Agent));
        Ok(by_agent.next_back().and_then(|message| message.last_text()))
    }
}

/// Posts in bots' direct chats without notifying anyone.
#[async_trait::async_trait]
pub(super) trait ResultChats: Send + Sync + 'static {
    /// Post `text` as `bot` to `owner`, under the message id `id`.
    async fn post_quietly(
        &self,
        owner: &RoxUserIdStr<'static>,
        bot: BotId,
        id: Uuid,
        text: String,
    ) -> Result<()>;
}

/// Posts each result once the harness gave it the chats.
pub(super) struct RunResults {
    pub(super) answers: Arc<dyn RunAnswers>,
    pub(super) readers: Arc<dyn Readers>,
    /// Empty until the message service is composed, which happens before any
    /// run starts.
    pub(super) chats: Arc<OnceLock<Arc<dyn ResultChats>>>,
    pub(super) tracker: TaskTracker,
}

impl RunResults {
    fn post(&self, run: FinishedRoutineRun) {
        let (Some(bot), Some(chats)) = (run.bot, self.chats.get().cloned()) else {
            return;
        };
        let worth_telling = matches!(run.end, RunEnd::Succeeded | RunEnd::Failed);
        if run.dry_run || !worth_telling {
            return;
        }

        let (answers, readers) = (Arc::clone(&self.answers), Arc::clone(&self.readers));
        let posting = async move {
            let result = match run.end {
                RunEnd::Succeeded => answers.of_run(run.run_id).await?,
                _ => run.error.clone(),
            };
            let Some(result) = result else {
                return anyhow::Ok(());
            };
            let wording = readers.wording(&run.owner).await;
            let text = text(&run, wording, &result);
            chats.post_quietly(&run.owner, bot, run.run_id, text).await
        };
        self.tracker.spawn(
            async move {
                if let Err(error) = posting.await {
                    tracing::warn!(?error, "could not post an automation's result");
                }
            }
            .in_current_span(),
        );
    }
}

fn text(run: &FinishedRoutineRun, wording: Wording, result: &str) -> String {
    let name = &run.routine_name;
    let result = shortened(result, LONGEST);
    match (run.end, wording) {
        (RunEnd::Succeeded, _) => format!("**{name}**\n\n{result}"),
        (_, Wording::English) => format!("**{name}** didn't finish: {result}"),
        (_, Wording::Russian) => format!("**{name}**: запуск не удался. {result}"),
    }
}

/// `text`, cut to `longest` characters.
pub(super) fn shortened(text: &str, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

impl RoutineRunObserver for RunResults {
    fn run_finished(&self, run: FinishedRoutineRun) {
        self.post(run);
    }

    fn quiet_run_finished(&self, run: FinishedRoutineRun) {
        if run.end != RunEnd::Succeeded {
            self.post(run);
        }
    }
}
