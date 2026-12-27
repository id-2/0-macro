//! The sites, logins and presence signals of bots' browsers in Postgres.

use bot_id::BotId;
use bots_core::browser_access::{
    models::{AddedSite, BotLogin, BotSite, CurrentAccess, SealedLogin, Site},
    ports::{BrowserAccessRepo, NewLogin},
};
use chrono::{DateTime, TimeDelta, Utc};
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool};

#[cfg(test)]
pub(crate) mod test;

/// How long a presence signal is kept. It counts for far less.
const PRESENCE_KEPT: TimeDelta = TimeDelta::days(1);

/// [`BrowserAccessRepo`] over the `bot_browser_*` tables.
#[derive(Clone)]
pub struct PgBrowserAccess {
    pool: PgPool,
}

impl PgBrowserAccess {
    /// Browser access stored in `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn storage(error: sqlx::Error) -> Report {
    rootcause::report!(error).into_dynamic()
}

/// Read a stored site. One this release does not take for a site must not be
/// skipped: an owner who can't see it can't remove it.
fn site(name: &str) -> Result<Site, Report> {
    Site::parse(name)
        .map_err(|_| rootcause::report!("a stored browser site is not a site").into_dynamic())
}

/// Hold a bot that is about to be given something: its row, so that it can't
/// be deleted before this commits, and its access. The revision, or `None`
/// when it is no live personal bot.
async fn hold(db: &mut PgConnection, bot: BotId) -> Result<Option<i64>, Report> {
    let live = sqlx::query_scalar!(
        "SELECT id FROM bots WHERE id = $1 AND personal AND deleted_at IS NULL FOR SHARE",
        bot.as_uuid(),
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(storage)?;
    if live.is_none() {
        return Ok(None);
    }
    let revision = sqlx::query_scalar!(
        r#"
        INSERT INTO bot_browser_access (bot_id) VALUES ($1)
        ON CONFLICT (bot_id) DO UPDATE SET revision = bot_browser_access.revision
        RETURNING revision
        "#,
        bot.as_uuid(),
    )
    .fetch_one(&mut *db)
    .await
    .map_err(storage)?;
    Ok(Some(revision))
}

/// Raise a bot's revision, which stops its open browsers, and hold its access.
async fn raise_revision(db: &mut PgConnection, bot: BotId) -> Result<(), Report> {
    sqlx::query!(
        r#"
        INSERT INTO bot_browser_access (bot_id, revision) VALUES ($1, 1)
        ON CONFLICT (bot_id) DO UPDATE SET revision = bot_browser_access.revision + 1
        "#,
        bot.as_uuid(),
    )
    .execute(db)
    .await
    .map_err(storage)?;
    Ok(())
}

impl BrowserAccessRepo for PgBrowserAccess {
    async fn access(&self, bot: BotId) -> Result<Option<CurrentAccess>, Report> {
        let row = sqlx::query!(
            r#"
            SELECT
                bot.owner_user_id AS "owner!: RoxUserIdStr<'static>",
                bot.paused_at IS NOT NULL AS "paused!",
                COALESCE(access.revision, 0) AS "revision!",
                ARRAY(
                    SELECT listed.site FROM bot_browser_sites AS listed
                    WHERE listed.bot_id = bot.id
                    ORDER BY listed.site
                ) AS "sites!"
            FROM bots AS bot
            LEFT JOIN bot_browser_access AS access ON access.bot_id = bot.id
            WHERE bot.id = $1
              AND bot.personal
              AND bot.deleted_at IS NULL
              AND bot.owner_user_id IS NOT NULL
            "#,
            bot.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        row.map(|row| {
            Ok(CurrentAccess {
                user_id: row.owner,
                paused: row.paused,
                sites: row
                    .sites
                    .iter()
                    .map(|name| site(name))
                    .collect::<Result<_, _>>()?,
                revision: row.revision,
            })
        })
        .transpose()
    }

    async fn sites(&self, bot: BotId) -> Result<Vec<BotSite>, Report> {
        sqlx::query!(
            "SELECT site, added_at FROM bot_browser_sites WHERE bot_id = $1 ORDER BY site",
            bot.as_uuid(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|row| {
            Ok(BotSite {
                site: site(&row.site)?,
                added_at: row.added_at,
            })
        })
        .collect()
    }

    async fn add_site(
        &self,
        bot: BotId,
        added: &Site,
        by: &RoxUserIdStr<'static>,
        limit: u16,
    ) -> Result<AddedSite, Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if hold(&mut tx, bot).await?.is_none() {
            return Ok(AddedSite::NoBot);
        }
        let listed = sqlx::query!(
            r#"
            SELECT
                count(*) AS "count!",
                max(added_at) FILTER (WHERE site = $2) AS added_at
            FROM bot_browser_sites
            WHERE bot_id = $1
            "#,
            bot.as_uuid(),
            added.as_str(),
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let added_at = match listed.added_at {
            Some(added_at) => added_at,
            None if listed.count >= i64::from(limit) => return Ok(AddedSite::Full),
            None => sqlx::query_scalar!(
                r#"
                INSERT INTO bot_browser_sites (bot_id, site, user_id)
                VALUES ($1, $2, $3)
                RETURNING added_at
                "#,
                bot.as_uuid(),
                added.as_str(),
                by.as_ref(),
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?,
        };
        tx.commit().await.map_err(storage)?;
        Ok(AddedSite::Listed(BotSite {
            site: added.clone(),
            added_at,
        }))
    }

    async fn remove_site(&self, bot: BotId, removed: &Site) -> Result<bool, Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        raise_revision(&mut tx, bot).await?;
        let deleted = sqlx::query!(
            "DELETE FROM bot_browser_sites WHERE bot_id = $1 AND site = $2",
            bot.as_uuid(),
            removed.as_str(),
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        tx.commit().await.map_err(storage)?;
        Ok(true)
    }

    async fn logins(&self, bot: BotId, now: DateTime<Utc>) -> Result<Vec<BotLogin>, Report> {
        sqlx::query!(
            r#"
            SELECT site, saved_at, expires_at FROM bot_browser_logins
            WHERE bot_id = $1 AND expires_at > $2
            ORDER BY site
            "#,
            bot.as_uuid(),
            now,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|row| {
            Ok(BotLogin {
                site: site(&row.site)?,
                saved_at: row.saved_at,
                expires_at: row.expires_at,
            })
        })
        .collect()
    }

    async fn revoke_login(&self, bot: BotId, revoked: &Site) -> Result<bool, Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        raise_revision(&mut tx, bot).await?;
        let deleted = sqlx::query!(
            "DELETE FROM bot_browser_logins WHERE bot_id = $1 AND site = $2",
            bot.as_uuid(),
            revoked.as_str(),
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if deleted.rows_affected() == 0 {
            return Ok(false);
        }
        tx.commit().await.map_err(storage)?;
        Ok(true)
    }

    async fn save_login(&self, bot: BotId, login: &NewLogin) -> Result<bool, Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if hold(&mut tx, bot).await? != Some(login.revision) {
            return Ok(false);
        }
        let saved = sqlx::query!(
            r#"
            INSERT INTO bot_browser_logins (
                bot_id, site, ciphertext, encrypted_data_key, nonce, kms_key_id,
                encryption_version, saved_at, expires_at
            )
            SELECT bot_id, site, $3, $4, $5, $6, $7, $8, $9
            FROM bot_browser_sites
            WHERE bot_id = $1 AND site = $2
            ON CONFLICT (bot_id, site) DO UPDATE SET
                ciphertext = EXCLUDED.ciphertext,
                encrypted_data_key = EXCLUDED.encrypted_data_key,
                nonce = EXCLUDED.nonce,
                kms_key_id = EXCLUDED.kms_key_id,
                encryption_version = EXCLUDED.encryption_version,
                saved_at = EXCLUDED.saved_at,
                expires_at = EXCLUDED.expires_at
            "#,
            bot.as_uuid(),
            login.site.as_str(),
            login.sealed.ciphertext,
            login.sealed.encrypted_data_key,
            login.sealed.nonce,
            login.sealed.kms_key_id,
            login.sealed.encryption_version,
            login.saved_at,
            login.expires_at,
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(saved.rows_affected() == 1)
    }

    async fn sealed_logins(
        &self,
        bot: BotId,
        now: DateTime<Utc>,
    ) -> Result<Vec<(Site, SealedLogin)>, Report> {
        sqlx::query!(
            "DELETE FROM bot_browser_logins WHERE bot_id = $1 AND expires_at <= $2",
            bot.as_uuid(),
            now,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        sqlx::query!(
            r#"
            SELECT site, ciphertext, encrypted_data_key, nonce, kms_key_id, encryption_version
            FROM bot_browser_logins
            WHERE bot_id = $1 AND expires_at > $2
            ORDER BY site
            "#,
            bot.as_uuid(),
            now,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|row| {
            let sealed = SealedLogin {
                encryption_version: row.encryption_version,
                ciphertext: row.ciphertext,
                encrypted_data_key: row.encrypted_data_key,
                nonce: row.nonce,
                kms_key_id: row.kms_key_id,
            };
            Ok((site(&row.site)?, sealed))
        })
        .collect()
    }

    async fn record_presence(
        &self,
        bot: BotId,
        browser_session: &str,
        at: DateTime<Utc>,
    ) -> Result<(), Report> {
        sqlx::query!(
            "DELETE FROM bot_browser_presence WHERE bot_id = $1 AND seen_at < $2",
            bot.as_uuid(),
            at - PRESENCE_KEPT,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        sqlx::query!(
            r#"
            INSERT INTO bot_browser_presence (bot_id, browser_session_id, seen_at)
            VALUES ($1, $2, $3)
            ON CONFLICT (bot_id, browser_session_id)
                DO UPDATE SET seen_at = GREATEST(bot_browser_presence.seen_at, EXCLUDED.seen_at)
            "#,
            bot.as_uuid(),
            browser_session,
            at,
        )
        .execute(&self.pool)
        .await
        .map_err(storage)?;
        Ok(())
    }

    async fn last_presence(
        &self,
        bot: BotId,
        browser_session: &str,
    ) -> Result<Option<DateTime<Utc>>, Report> {
        sqlx::query_scalar!(
            r#"
            SELECT seen_at FROM bot_browser_presence
            WHERE bot_id = $1 AND browser_session_id = $2
            "#,
            bot.as_uuid(),
            browser_session,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)
    }

    async fn delete_all_for_bot(&self, bot: BotId) -> Result<(), Report> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        // A login goes with its site.
        sqlx::query!(
            "DELETE FROM bot_browser_sites WHERE bot_id = $1",
            bot.as_uuid()
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query!(
            "DELETE FROM bot_browser_presence WHERE bot_id = $1",
            bot.as_uuid()
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query!(
            "DELETE FROM bot_browser_access WHERE bot_id = $1",
            bot.as_uuid()
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}
