//! PostgreSQL records of open sponsored scheduled runs
//! (`scheduled_sponsorship_runs`).

use anyhow::{Context, Result};
use bot_id::BotId;
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use rox_uuid::Uuid;
use sqlx::PgPool;
use sqlx::postgres::PgRow;

use scheduled_action_core::sponsorship::{SponsoredRun, SponsoredRuns};

/// [`SponsoredRuns`] over `scheduled_sponsorship_runs`. Only the run's
/// facts are stored; its signed binding never is.
#[derive(Clone)]
pub struct PgSponsoredRuns {
    db: PgPool,
}

impl PgSponsoredRuns {
    /// Open sponsored runs kept in `db`.
    #[must_use]
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    fn run(row: &PgRow) -> SponsoredRun {
        use sqlx::Row as _;
        SponsoredRun {
            run_id: row.get("run_id"),
            scheduled_action_id: row.get("scheduled_action_id"),
            bot_id: BotId::new_from_uuid(row.get::<Uuid, _>("bot_id")),
            payer: row.get("payer_user_id"),
            terms_version: row.get("terms_version"),
            membership_generation: row.get("membership_generation"),
            expires_at: row.get::<DateTime<Utc>, _>("expires_at"),
        }
    }
}

impl SponsoredRuns for PgSponsoredRuns {
    fn open<'a>(&'a self, run: &'a SponsoredRun) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            // A run that waited for its owner opens again for its next turn,
            // under the terms it was first opened with.
            let opened = sqlx::query(
                r#"INSERT INTO scheduled_sponsorship_runs (
                       run_id, scheduled_action_id, bot_id, payer_user_id,
                       terms_version, membership_generation, expires_at
                   ) VALUES ($1, $2, $3, $4, $5, $6, $7)
                   ON CONFLICT (run_id) DO UPDATE
                   SET opened_at = now(), expires_at = EXCLUDED.expires_at, closed_at = NULL
                   WHERE scheduled_sponsorship_runs.scheduled_action_id = EXCLUDED.scheduled_action_id
                     AND scheduled_sponsorship_runs.bot_id = EXCLUDED.bot_id
                     AND scheduled_sponsorship_runs.payer_user_id = EXCLUDED.payer_user_id
                     AND scheduled_sponsorship_runs.terms_version = EXCLUDED.terms_version
                     AND scheduled_sponsorship_runs.membership_generation
                         = EXCLUDED.membership_generation"#,
            )
            .bind(run.run_id)
            .bind(run.scheduled_action_id)
            .bind(run.bot_id.as_uuid())
            .bind(&run.payer)
            .bind(run.terms_version)
            .bind(run.membership_generation)
            .bind(run.expires_at)
            .execute(&self.db)
            .await
            .context("could not open the sponsored run")?;
            anyhow::ensure!(
                opened.rows_affected() == 1,
                "the sponsored run was opened under other terms"
            );
            Ok(())
        })
    }

    fn close(&self, run_id: Uuid) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            sqlx::query(
                r#"UPDATE scheduled_sponsorship_runs
                   SET closed_at = now()
                   WHERE run_id = $1 AND closed_at IS NULL"#,
            )
            .bind(run_id)
            .execute(&self.db)
            .await
            .context("could not close the sponsored run")?;
            Ok(())
        })
    }

    fn open_for_bot(&self, bot: BotId) -> BoxFuture<'_, Result<Option<SponsoredRun>>> {
        Box::pin(async move {
            let row = sqlx::query(
                r#"SELECT run_id, scheduled_action_id, bot_id, payer_user_id,
                          terms_version, membership_generation, expires_at
                   FROM scheduled_sponsorship_runs
                   WHERE bot_id = $1 AND closed_at IS NULL AND expires_at > now()
                   ORDER BY opened_at DESC
                   LIMIT 1"#,
            )
            .bind(bot.as_uuid())
            .fetch_optional(&self.db)
            .await
            .context("could not read the bot's open sponsored run")?;
            Ok(row.as_ref().map(Self::run))
        })
    }

    fn get(&self, run_id: Uuid) -> BoxFuture<'_, Result<Option<SponsoredRun>>> {
        Box::pin(async move {
            let row = sqlx::query(
                r#"SELECT run_id, scheduled_action_id, bot_id, payer_user_id,
                          terms_version, membership_generation, expires_at
                   FROM scheduled_sponsorship_runs
                   WHERE run_id = $1 AND closed_at IS NULL"#,
            )
            .bind(run_id)
            .fetch_optional(&self.db)
            .await
            .context("could not read the sponsored run")?;
            Ok(row.as_ref().map(Self::run))
        })
    }
}

#[cfg(test)]
mod test {
    use chrono::{Duration, SubsecRound};
    use rox_db_migrator::ROX_DB_MIGRATIONS;
    use sqlx::PgPool;

    use scheduled_action_core::ports::ScheduledActionRepo;
    use scheduled_action_core::sponsorship::SponsoredRuns;

    use super::*;
    use crate::pg_scheduled_action_repo::test::{
        USER_A, insert_user, sample_action, test_repo, user_owner,
    };

    #[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
    async fn a_run_is_open_for_its_bot_until_closed_or_expired(pool: PgPool) {
        insert_user(&pool, USER_A).await;
        let action = test_repo(pool.clone())
            .create_action(sample_action(user_owner(USER_A), "sponsored"), None)
            .await
            .expect("create action");
        let runs = PgSponsoredRuns::new(pool);
        let bot = BotId::new_from_uuid(Uuid::now_v7());
        let mut run = SponsoredRun {
            run_id: Uuid::now_v7(),
            scheduled_action_id: action.id.expect("created action id"),
            bot_id: bot,
            payer: USER_A.to_owned(),
            terms_version: 3,
            membership_generation: 7,
            // As precise as PostgreSQL stores it.
            expires_at: (Utc::now() + Duration::minutes(5)).trunc_subsecs(6),
        };
        runs.open(&run).await.expect("open run");

        assert_eq!(runs.open_for_bot(bot).await.unwrap(), Some(run.clone()));
        assert_eq!(runs.get(run.run_id).await.unwrap(), Some(run.clone()));

        runs.close(run.run_id).await.expect("close run");
        assert_eq!(runs.open_for_bot(bot).await.unwrap(), None);
        assert_eq!(runs.get(run.run_id).await.unwrap(), None);

        // It waited for its owner and goes on, at nobody else's cost.
        let elsewhere = SponsoredRun {
            payer: "macro|other@rox.one".to_owned(),
            ..run.clone()
        };
        runs.open(&elsewhere).await.unwrap_err();
        assert_eq!(runs.get(run.run_id).await.unwrap(), None);
        run.expires_at += Duration::minutes(5);
        runs.open(&run).await.expect("open the run again");
        assert_eq!(runs.open_for_bot(bot).await.unwrap(), Some(run.clone()));
        runs.close(run.run_id).await.expect("close run");

        run.run_id = Uuid::now_v7();
        run.expires_at = (Utc::now() - Duration::seconds(1)).trunc_subsecs(6);
        runs.open(&run).await.expect("open expired run");
        assert_eq!(runs.open_for_bot(bot).await.unwrap(), None);
        assert_eq!(runs.get(run.run_id).await.unwrap(), Some(run));
    }
}
