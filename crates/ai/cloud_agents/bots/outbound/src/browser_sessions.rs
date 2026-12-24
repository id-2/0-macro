//! The browsers bots have open, what they asked their owners to do in them, and
//! the sites they wait to be signed in to, in Postgres.
//!
//! A row is written before its browser is opened, with what the owner's daily
//! limit sets aside for it, so no browser runs that nobody pays for. The
//! browser package keeps its own record of a session in `record`; nothing here
//! reads it.

use std::sync::Arc;

use ai_usage_core::RoutineUsage;
use async_trait::async_trait;
use bot_id::BotId;
use bots_core::browser_access::models::Site;
use chrono::{DateTime, TimeDelta, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use scheduled_action_core::waiting_runs::{AskedAction, OwnerAnswer, OwnerAnswers, RoutineEdited};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

#[cfg(test)]
mod test;

/// The longest an answer can take: the half hour the owner has to come, the
/// hour they may have the browser, and the time it takes to notice that either
/// is up. A run that waits is taken up as soon as there is one.
const LONGEST_ANSWER: TimeDelta = TimeDelta::minutes(95);

/// How long a row whose browser never opened is kept.
const RESERVATION_KEPT: TimeDelta = TimeDelta::minutes(10);

/// How long a finished browser is kept, for whoever still asks about it.
const FINISHED_KEPT: TimeDelta = TimeDelta::days(1);

/// What the id of a request to watch a browser begins with. All others ask the
/// owner to take it over.
const WATCH: &str = "watch-";

/// Browsers, requests and sites that wait for a sign-in.
#[derive(Clone)]
pub struct PgBrowserSessions {
    pool: PgPool,
}

/// A browser about to be opened.
#[derive(Clone, Copy, Debug)]
pub struct NewBrowser<'a> {
    /// The bot.
    pub bot: BotId,
    /// Its owner, who pays.
    pub owner: &'a RoxUserIdStr<'static>,
    /// The agent session that opens it.
    pub agent_session: Uuid,
    /// The run that session carries out, when the daily limit admitted it.
    pub run: Option<RoutineUsage>,
    /// What an hour costs, in micro-dollars.
    pub price_per_hour_micros: i64,
}

/// The browser package's record of a session.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserRecord {
    /// As the package wrote it.
    pub record: Value,
    /// Goes up with every write.
    pub revision: i64,
}

/// A request that nobody settled yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingRequest {
    /// Its id.
    pub id: String,
    /// The browser it is about.
    pub browser_session: String,
    /// The agent session that asked.
    pub agent_session: Uuid,
    /// The site it is about.
    pub site: Site,
}

/// How a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestEnd {
    /// The owner did it.
    Completed,
    /// They won't.
    Cancelled,
    /// They didn't come in time.
    Expired,
    /// The browser closed, or they left it alone, before they were done.
    Interrupted,
}

/// An ended request whose conversation hasn't heard of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedRequest {
    /// Its id.
    pub id: String,
    /// The bot's owner.
    pub owner: RoxUserIdStr<'static>,
    /// The bot.
    pub bot: BotId,
    /// The conversation.
    pub agent_session: Uuid,
    /// The site it was about.
    pub site: String,
    /// How it ended.
    pub end: RequestEnd,
}

impl WaitingRequest {
    /// Whether the owner is only asked to watch.
    #[must_use]
    pub fn is_to_watch(&self) -> bool {
        self.id.starts_with(WATCH)
    }
}

impl EndedRequest {
    /// Whether the owner was only asked to watch.
    #[must_use]
    pub fn is_to_watch(&self) -> bool {
        self.id.starts_with(WATCH)
    }
}

fn storage(error: sqlx::Error) -> Report {
    rootcause::report!(error).into_dynamic()
}

impl RequestEnd {
    fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Interrupted => "interrupted",
        }
    }

    fn stored(status: &str) -> Result<Self, Report> {
        [
            Self::Completed,
            Self::Cancelled,
            Self::Expired,
            Self::Interrupted,
        ]
        .into_iter()
        .find(|end| end.as_str() == status)
        .ok_or_else(|| {
            rootcause::report!("a stored browser request has an unknown end").into_dynamic()
        })
    }
}

impl PgBrowserSessions {
    /// Browsers stored in `pool`, which must be the primary.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Write the row of a browser about to be opened. The daily limit admits
    /// it next. `None` while the agent session has another one that isn't
    /// finished: calls made together open one between them.
    pub async fn announce(&self, browser: NewBrowser<'_>) -> Result<Option<Uuid>, Report> {
        let id = rox_uuid::generate_uuid_v7();
        let announced = sqlx::query!(
            r#"
            INSERT INTO bot_browser_sessions (
                id, bot_id, user_id, agent_session_id, run_id, routine_id, routine_root_id,
                price_per_hour_micros
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (agent_session_id) WHERE finished_at IS NULL DO NOTHING
            "#,
            id,
            browser.bot.as_uuid(),
            browser.owner.as_ref(),
            browser.agent_session,
            browser.run.and_then(|run| run.run_id),
            browser.run.map(|run| run.routine_id),
            browser.run.map(|run| run.root_id),
            browser.price_per_hour_micros,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok((announced.rows_affected() == 1).then_some(id))
    }

    /// The browser that agent session `agent_session` of `bot` has, once it is
    /// open.
    pub async fn open_in(&self, bot: BotId, agent_session: Uuid) -> Result<Option<String>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT browser_session_id AS "browser_session_id!"
            FROM bot_browser_sessions
            WHERE bot_id = $1 AND agent_session_id = $2 AND finished_at IS NULL
              AND browser_session_id IS NOT NULL
            "#,
            bot.as_uuid(),
            agent_session,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    /// The browsers of `bot` with a step its owner can still approve.
    pub async fn awaiting_approval(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT browser.browser_session_id AS "browser_session_id!"
            FROM bot_browser_sessions AS browser
            WHERE browser.bot_id = $1 AND browser.finished_at IS NULL
              AND browser.browser_session_id IS NOT NULL
              AND EXISTS (
                  SELECT 1 FROM bot_action_requests AS asked
                  WHERE asked.agent_session_id = browser.agent_session_id
                    AND asked.status = 'pending' AND asked.expires_at > $2
                    AND asked.content ->> 'browserSessionId' = browser.browser_session_id
              )
            "#,
            bot.as_uuid(),
            now,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)
    }

    /// Forget a browser that didn't open, and what was set aside for it.
    pub async fn forget_unopened(&self, id: Uuid) -> Result<(), Report> {
        sqlx::query!(
            "DELETE FROM bot_browser_sessions WHERE id = $1 AND browser_session_id IS NULL",
            id,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Give the announced browser `id` its first record; whether it was still
    /// without one.
    pub async fn opened(
        &self,
        id: Uuid,
        browser_session: &str,
        record: &Value,
    ) -> Result<bool, Report> {
        let opened = sqlx::query!(
            r#"
            UPDATE bot_browser_sessions
            SET browser_session_id = $2, record = $3, revision = revision + 1
            WHERE id = $1 AND browser_session_id IS NULL
            "#,
            id,
            browser_session,
            record,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(opened.rows_affected() == 1)
    }

    /// The record of a browser of `bot`.
    pub async fn record(
        &self,
        bot: BotId,
        browser_session: &str,
    ) -> Result<Option<BrowserRecord>, Report> {
        sqlx::query_as!(
            BrowserRecord,
            r#"
            SELECT record AS "record!", revision
            FROM bot_browser_sessions
            WHERE bot_id = $1 AND browser_session_id = $2 AND record IS NOT NULL
            "#,
            bot.as_uuid(),
            browser_session,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    /// Write the record of a browser of `bot`, only over `revision` when one
    /// is given; whether it was written.
    pub async fn write_record(
        &self,
        bot: BotId,
        browser_session: &str,
        record: &Value,
        revision: Option<i64>,
    ) -> Result<bool, Report> {
        let written = sqlx::query!(
            r#"
            UPDATE bot_browser_sessions SET record = $3, revision = revision + 1
            WHERE bot_id = $1 AND browser_session_id = $2
              AND ($4::bigint IS NULL OR revision = $4)
            "#,
            bot.as_uuid(),
            browser_session,
            record,
            revision,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(written.rows_affected() == 1)
    }

    /// The agent session that opened a browser of `bot`.
    pub async fn opener(&self, bot: BotId, browser_session: &str) -> Result<Option<Uuid>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT agent_session_id FROM bot_browser_sessions
            WHERE bot_id = $1 AND browser_session_id = $2
            "#,
            bot.as_uuid(),
            browser_session,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    /// The browsers of `bot` that have a record, oldest first.
    pub async fn sessions(&self, bot: BotId) -> Result<Vec<String>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT browser_session_id AS "browser_session_id!"
            FROM bot_browser_sessions
            WHERE bot_id = $1 AND browser_session_id IS NOT NULL
            ORDER BY id
            "#,
            bot.as_uuid(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)
    }

    /// The bots with a browser that is open or not paid for.
    pub async fn bots_with_browsers(&self) -> Result<Vec<BotId>, Report> {
        let bots = sqlx::query_scalar!(
            r#"
            SELECT DISTINCT bot_id FROM bot_browser_sessions
            WHERE finished_at IS NULL AND browser_session_id IS NOT NULL
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        Ok(bots.into_iter().map(BotId::new_from_uuid).collect())
    }

    /// The browsers of `bot` that have used up the time set aside for them.
    pub async fn out_of_time(&self, bot: BotId, now: DateTime<Utc>) -> Result<Vec<String>, Report> {
        // The time is what the money buys: 3,600 seconds cost the price.
        sqlx::query_scalar!(
            r#"
            SELECT browser_session_id AS "browser_session_id!"
            FROM bot_browser_sessions
            WHERE bot_id = $1 AND finished_at IS NULL AND browser_session_id IS NOT NULL
              AND price_per_hour_micros > 0
              AND EXTRACT(EPOCH FROM $2::timestamptz - opened_at)::float8
                  >= COALESCE(reserved_micros, 0)::float8 * 3600 / price_per_hour_micros::float8
            "#,
            bot.as_uuid(),
            now,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)
    }

    /// A browser is closed and all of its time is recorded.
    pub async fn finish(&self, bot: BotId, browser_session: &str) -> Result<(), Report> {
        sqlx::query!(
            r#"
            UPDATE bot_browser_sessions SET finished_at = now()
            WHERE bot_id = $1 AND browser_session_id = $2 AND finished_at IS NULL
            "#,
            bot.as_uuid(),
            browser_session,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Remove the finished browsers of a deleted bot.
    pub async fn delete_finished(&self, bot: BotId) -> Result<(), Report> {
        sqlx::query!(
            "DELETE FROM bot_browser_sessions WHERE bot_id = $1 AND finished_at IS NOT NULL",
            bot.as_uuid(),
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Remove browsers that never opened and those finished long ago.
    pub async fn sweep(&self, now: DateTime<Utc>) -> Result<(), Report> {
        sqlx::query!(
            r#"
            DELETE FROM bot_browser_sessions
            WHERE (browser_session_id IS NULL AND opened_at < $1) OR finished_at < $2
            "#,
            now - RESERVATION_KEPT,
            now - FINISHED_KEPT,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Record that the bot asked its owner to take a browser over on `site`.
    /// Safe to repeat.
    pub async fn asked(
        &self,
        bot: BotId,
        browser_session: &str,
        request: &str,
        site: &Site,
    ) -> Result<(), Report> {
        sqlx::query!(
            r#"
            INSERT INTO bot_browser_requests (id, browser_id, agent_session_id, site)
            SELECT $3, id, agent_session_id, $4
            FROM bot_browser_sessions
            WHERE bot_id = $1 AND browser_session_id = $2
            ON CONFLICT (id) DO NOTHING
            "#,
            bot.as_uuid(),
            browser_session,
            request,
            site.as_str(),
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Record that the bot waits for its owner to watch a browser on `site`,
    /// where it works only while they do. Safe to repeat while it waits.
    pub async fn waits_to_be_watched(
        &self,
        bot: BotId,
        browser_session: &str,
        site: &Site,
    ) -> Result<(), Report> {
        sqlx::query!(
            r#"
            INSERT INTO bot_browser_requests (id, browser_id, agent_session_id, site)
            SELECT $3, browser.id, browser.agent_session_id, $4
            FROM bot_browser_sessions AS browser
            WHERE browser.bot_id = $1 AND browser.browser_session_id = $2
              AND NOT EXISTS (
                  SELECT 1 FROM bot_browser_requests AS asked
                  WHERE asked.browser_id = browser.id AND asked.status = 'waiting'
                    AND starts_with(asked.id, $5)
              )
            "#,
            bot.as_uuid(),
            browser_session,
            format!("{WATCH}{}", rox_uuid::generate_uuid_v7()),
            site.as_str(),
            WATCH,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// The requests of `bot` that haven't ended.
    pub async fn waiting(&self, bot: BotId) -> Result<Vec<WaitingRequest>, Report> {
        sqlx::query!(
            r#"
            SELECT request.id, request.agent_session_id, request.site,
                   browser.browser_session_id AS "browser_session_id!"
            FROM bot_browser_requests AS request
            JOIN bot_browser_sessions AS browser ON browser.id = request.browser_id
            WHERE browser.bot_id = $1 AND request.status = 'waiting'
              AND browser.browser_session_id IS NOT NULL
            ORDER BY request.asked_at
            "#,
            bot.as_uuid(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|row| {
            Ok(WaitingRequest {
                id: row.id,
                browser_session: row.browser_session_id,
                agent_session: row.agent_session_id,
                site: Site::parse(&row.site).map_err(|_| {
                    rootcause::report!("a stored browser request names no site").into_dynamic()
                })?,
            })
        })
        .collect()
    }

    /// End a request; whether it was still waiting. One nobody came for holds
    /// its site: no run opens a browser there until the owner signed in.
    pub async fn end_request(
        &self,
        bot: BotId,
        request: &WaitingRequest,
        end: RequestEnd,
    ) -> Result<bool, Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let ended = sqlx::query!(
            r#"
            UPDATE bot_browser_requests SET status = $2, ended_at = now()
            WHERE id = $1 AND status = 'waiting'
            "#,
            request.id,
            end.as_str(),
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if ended.rows_affected() == 0 {
            return Ok(false);
        }
        if end == RequestEnd::Expired {
            sqlx::query!(
                r#"
                INSERT INTO bot_browser_login_holds (bot_id, site)
                SELECT bot_id, site FROM bot_browser_sites WHERE bot_id = $1 AND site = $2
                ON CONFLICT (bot_id, site) DO NOTHING
                "#,
                bot.as_uuid(),
                request.site.as_str(),
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(true)
    }

    /// Whether `bot` waits for its owner to sign in to `site`.
    pub async fn needs_login(&self, bot: BotId, site: &Site) -> Result<bool, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM bot_browser_login_holds WHERE bot_id = $1 AND site = $2
            ) AS "held!"
            "#,
            bot.as_uuid(),
            site.as_str(),
        )
        .fetch_one(&self.pool)
        .await
        .map_err(storage)
    }

    /// The owner handed a browser back on `site`: runs may go there again.
    pub async fn signed_in(&self, bot: BotId, site: &Site) -> Result<(), Report> {
        sqlx::query!(
            "DELETE FROM bot_browser_login_holds WHERE bot_id = $1 AND site = $2",
            bot.as_uuid(),
            site.as_str(),
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    /// Take ended requests whose conversations are to hear of it, at most
    /// `limit`. Each is given out once: a prompt that may have arrived is never
    /// sent again. A routine's run hears of its own when it goes on, and one
    /// nobody came for is news to the owner, not to the bot.
    pub async fn take_ended(&self, limit: u16) -> Result<Vec<EndedRequest>, Report> {
        sqlx::query!(
            r#"
            UPDATE bot_browser_requests AS request SET told_at = now()
            FROM bot_browser_sessions AS browser
            WHERE browser.id = request.browser_id AND request.id IN (
                SELECT ended.id
                FROM bot_browser_requests AS ended
                JOIN bot_browser_sessions AS its_browser ON its_browser.id = ended.browser_id
                JOIN bots AS bot ON bot.id = its_browser.bot_id
                WHERE ended.told_at IS NULL AND ended.ended_at IS NOT NULL
                  AND ended.status <> 'expired'
                  AND bot.deleted_at IS NULL AND bot.paused_at IS NULL
                  AND NOT EXISTS (
                      SELECT 1 FROM scheduled_action_run AS run
                      WHERE run.run_id = ended.agent_session_id
                        AND (run.finished_at IS NULL OR run.finished_at >= ended.asked_at)
                  )
                ORDER BY ended.ended_at
                LIMIT $1
                FOR UPDATE OF ended SKIP LOCKED
            )
            RETURNING request.id, request.agent_session_id, request.site, request.status,
                      browser.bot_id, browser.user_id AS "owner: RoxUserIdStr<'static>"
            "#,
            i64::from(limit),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|row| {
            Ok(EndedRequest {
                id: row.id,
                owner: row.owner,
                bot: BotId::new_from_uuid(row.bot_id),
                agent_session: row.agent_session_id,
                site: row.site,
                end: RequestEnd::stored(&row.status)?,
            })
        })
        .collect()
    }

    /// What `run` asked its owner to do in its browser: what is still open,
    /// and what ended since `since`. One that is still open when no answer can
    /// come any more, because nobody looks after its browser, counts as one
    /// the owner didn't come for: else its run would wait for ever.
    async fn asked_by_run(
        &self,
        run: Uuid,
        since: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Vec<AskedAction>, Report> {
        let rows = sqlx::query!(
            r#"
            SELECT id, site, status, asked_at
            FROM bot_browser_requests
            WHERE agent_session_id = $1 AND (ended_at IS NULL OR ended_at >= $2)
            ORDER BY asked_at
            "#,
            run,
            since,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.into_iter()
            .map(|row| {
                let asked_for = if row.id.starts_with(WATCH) {
                    "to be watched"
                } else {
                    "for help"
                };
                let mut summary =
                    format!("Your request {asked_for} in your browser on {}", row.site);
                let expires_at = row.asked_at + LONGEST_ANSWER;
                let answer = match row.status.as_str() {
                    "waiting" if expires_at <= now => OwnerAnswer::NeverCame,
                    "waiting" => OwnerAnswer::AtBrowser,
                    status => match RequestEnd::stored(status)? {
                        RequestEnd::Completed => OwnerAnswer::Done,
                        RequestEnd::Cancelled => OwnerAnswer::Declined,
                        RequestEnd::Interrupted => {
                            summary.push_str(", which closed before they were done");
                            OwnerAnswer::Declined
                        }
                        RequestEnd::Expired => OwnerAnswer::NeverCame,
                    },
                };
                Ok(AskedAction {
                    summary,
                    answer,
                    expires_at,
                })
            })
            .collect()
    }
}

/// What runs asked their owners: actions to approve, and help in a browser.
pub struct AnswersAndBrowsers<Answers> {
    /// The answers to what runs wanted to do.
    pub actions: Arc<Answers>,
    /// The requests for help.
    pub browsers: PgBrowserSessions,
}

#[async_trait]
impl<Answers: OwnerAnswers> OwnerAnswers for AnswersAndBrowsers<Answers> {
    async fn of_run(&self, run: Uuid, since: DateTime<Utc>) -> anyhow::Result<Vec<AskedAction>> {
        let mut asked = self.actions.of_run(run, since).await?;
        let in_browser = self
            .browsers
            .asked_by_run(run, since, Utc::now())
            .await
            .map_err(|report| {
                anyhow::anyhow!("reading a run's browser requests failed: {report}")
            })?;
        asked.extend(in_browser);
        Ok(asked)
    }

    async fn routine_edited(&self, owner: &RoxUserIdStr<'static>) -> anyhow::Result<RoutineEdited> {
        self.actions.routine_edited(owner).await
    }
}
