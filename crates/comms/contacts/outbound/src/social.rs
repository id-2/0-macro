//! PostgreSQL store adapter for RX-08 social relationships.

use chrono::{DateTime, Utc};
use contacts_core::social::*;
use rox_user_id::handle::ROX_MAIL_DOMAIN;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row as _};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use uuid::Uuid;

#[derive(Default)]
struct LocalDmCache {
    threads: HashMap<(Uuid, Uuid), DmThreadRecord>,
    messages: HashMap<Uuid, Vec<DmMessageRecord>>,
}

/// PostgreSQL [`SocialStore`] backed by `contact_book_entries`, `friendships`,
/// `account_blocks`, `abuse_reports`, `public_profiles`, `handles`,
/// `published_channels`, and `channel_subscriptions`.
///
/// Uses runtime `sqlx::query` / `sqlx::query_scalar` calls so offline `.sqlx` caches
/// remain untouched. Never queries external login email columns.
#[derive(Clone)]
pub struct PgSocialStore {
    pool: PgPool,
    dm_cache: Arc<RwLock<LocalDmCache>>,
}

impl PgSocialStore {
    /// Wraps a PostgreSQL connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            dm_cache: Arc::new(RwLock::new(LocalDmCache::default())),
        }
    }
}

fn map_sqlx_err(err: sqlx::Error) -> SocialError {
    SocialError::Storage(err.to_string())
}

fn escape_like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len() + 2);
    escaped.push('%');
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    escaped.push('%');
    escaped
}

fn row_to_contact_book_entry(row: &PgRow) -> Result<ContactBookEntry, SocialError> {
    Ok(ContactBookEntry {
        owner_account_id: row.try_get("owner_account_id").map_err(map_sqlx_err)?,
        target_account_id: row.try_get("target_account_id").map_err(map_sqlx_err)?,
        nickname: row.try_get("nickname").map_err(map_sqlx_err)?,
        private_note: row.try_get("private_note").map_err(map_sqlx_err)?,
        tags: row.try_get("tags").map_err(map_sqlx_err)?,
        is_favorite: row.try_get("is_favorite").map_err(map_sqlx_err)?,
        created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
    })
}

fn row_to_friendship(row: &PgRow) -> Result<FriendshipRecord, SocialError> {
    let status_str: String = row.try_get("status").map_err(map_sqlx_err)?;
    Ok(FriendshipRecord {
        account_low: row.try_get("account_low").map_err(map_sqlx_err)?,
        account_high: row.try_get("account_high").map_err(map_sqlx_err)?,
        initiator_account_id: row.try_get("initiator_account_id").map_err(map_sqlx_err)?,
        status: FriendshipStatus::parse(&status_str)?,
        created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
        updated_at: row.try_get("updated_at").map_err(map_sqlx_err)?,
    })
}

fn row_to_block(row: &PgRow) -> Result<AccountBlockRecord, SocialError> {
    Ok(AccountBlockRecord {
        blocker_account_id: row.try_get("blocker_account_id").map_err(map_sqlx_err)?,
        blocked_account_id: row.try_get("blocked_account_id").map_err(map_sqlx_err)?,
        reason: row.try_get("reason").map_err(map_sqlx_err)?,
        created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
    })
}

fn row_to_subscription(row: &PgRow) -> Result<ChannelSubscriptionRecord, SocialError> {
    Ok(ChannelSubscriptionRecord {
        account_id: row.try_get("account_id").map_err(map_sqlx_err)?,
        published_channel_id: row.try_get("published_channel_id").map_err(map_sqlx_err)?,
        notifications_enabled: row.try_get("notifications_enabled").map_err(map_sqlx_err)?,
        read_cursor: row.try_get("read_cursor").map_err(map_sqlx_err)?,
        created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
    })
}

fn row_to_abuse_report(row: &PgRow) -> Result<AbuseReportRecord, SocialError> {
    let target_kind_str: String = row.try_get("target_kind").map_err(map_sqlx_err)?;
    let status_str: String = row.try_get("status").map_err(map_sqlx_err)?;
    Ok(AbuseReportRecord {
        id: row.try_get("id").map_err(map_sqlx_err)?,
        reporter_account_id: row.try_get("reporter_account_id").map_err(map_sqlx_err)?,
        target_kind: AbuseTargetKind::parse(&target_kind_str)?,
        target_id: row.try_get("target_id").map_err(map_sqlx_err)?,
        category: row.try_get("category").map_err(map_sqlx_err)?,
        summary: row.try_get("summary").map_err(map_sqlx_err)?,
        status: AbuseReportStatus::parse(&status_str)?,
        created_at: row.try_get("created_at").map_err(map_sqlx_err)?,
    })
}

fn row_to_account_summary(row: &PgRow) -> Result<SocialAccountSummary, SocialError> {
    let account_id: Uuid = row.try_get("account_id").map_err(map_sqlx_err)?;
    let handle: Option<String> = row.try_get("handle").map_err(map_sqlx_err)?;
    let display_name: Option<String> = row.try_get("display_name").map_err(map_sqlx_err)?;
    let avatar_url: Option<String> = row.try_get("avatar_public_url").map_err(map_sqlx_err)?;
    let show_rox_email: bool = row.try_get("show_rox_email").map_err(map_sqlx_err)?;
    let rox_email = if show_rox_email {
        handle.as_deref().map(|h| format!("{h}@{ROX_MAIL_DOMAIN}"))
    } else {
        None
    };
    Ok(SocialAccountSummary {
        account_id,
        handle,
        display_name,
        avatar_url,
        rox_email,
    })
}

impl SocialStore for PgSocialStore {
    fn upsert_contact_book_entry<'a>(
        &'a self,
        entry: ContactBookEntry,
    ) -> SocialFuture<'a, ContactBookEntry> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO contact_book_entries ( \
                     owner_account_id, target_account_id, nickname, private_note, \
                     tags, is_favorite, created_at, updated_at \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 ON CONFLICT (owner_account_id, target_account_id) DO UPDATE SET \
                     nickname = EXCLUDED.nickname, \
                     private_note = EXCLUDED.private_note, \
                     tags = EXCLUDED.tags, \
                     is_favorite = EXCLUDED.is_favorite, \
                     updated_at = EXCLUDED.updated_at \
                 RETURNING owner_account_id, target_account_id, nickname, private_note, \
                           tags, is_favorite, created_at, updated_at",
            )
            .bind(entry.owner_account_id)
            .bind(entry.target_account_id)
            .bind(&entry.nickname)
            .bind(&entry.private_note)
            .bind(&entry.tags)
            .bind(entry.is_favorite)
            .bind(entry.created_at)
            .bind(entry.updated_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row_to_contact_book_entry(&row)
        })
    }

    fn get_contact_book_entry<'a>(
        &'a self,
        owner: Uuid,
        target: Uuid,
    ) -> SocialFuture<'a, Option<ContactBookEntry>> {
        Box::pin(async move {
            let row = sqlx::query(
                "SELECT owner_account_id, target_account_id, nickname, private_note, \
                        tags, is_favorite, created_at, updated_at \
                 FROM contact_book_entries \
                 WHERE owner_account_id = $1 AND target_account_id = $2",
            )
            .bind(owner)
            .bind(target)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row.as_ref().map(row_to_contact_book_entry).transpose()
        })
    }

    fn list_contact_book_entries<'a>(
        &'a self,
        owner: Uuid,
    ) -> SocialFuture<'a, Vec<ContactBookEntry>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT owner_account_id, target_account_id, nickname, private_note, \
                        tags, is_favorite, created_at, updated_at \
                 FROM contact_book_entries \
                 WHERE owner_account_id = $1 \
                 ORDER BY is_favorite DESC, updated_at DESC",
            )
            .bind(owner)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            rows.iter().map(row_to_contact_book_entry).collect()
        })
    }

    fn delete_contact_book_entry<'a>(
        &'a self,
        owner: Uuid,
        target: Uuid,
    ) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let res = sqlx::query(
                "DELETE FROM contact_book_entries \
                 WHERE owner_account_id = $1 AND target_account_id = $2",
            )
            .bind(owner)
            .bind(target)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            Ok(res.rows_affected() > 0)
        })
    }

    fn get_friendship<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<FriendshipRecord>> {
        Box::pin(async move {
            let row = sqlx::query(
                "SELECT account_low, account_high, initiator_account_id, status, \
                        created_at, updated_at \
                 FROM friendships \
                 WHERE account_low = $1 AND account_high = $2",
            )
            .bind(low)
            .bind(high)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row.as_ref().map(row_to_friendship).transpose()
        })
    }

    fn upsert_friendship<'a>(
        &'a self,
        record: FriendshipRecord,
    ) -> SocialFuture<'a, FriendshipRecord> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO friendships ( \
                     account_low, account_high, initiator_account_id, status, \
                     created_at, updated_at \
                 ) VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (account_low, account_high) DO UPDATE SET \
                     initiator_account_id = EXCLUDED.initiator_account_id, \
                     status = EXCLUDED.status, \
                     updated_at = EXCLUDED.updated_at \
                 RETURNING account_low, account_high, initiator_account_id, status, \
                           created_at, updated_at",
            )
            .bind(record.account_low)
            .bind(record.account_high)
            .bind(record.initiator_account_id)
            .bind(record.status.as_str())
            .bind(record.created_at)
            .bind(record.updated_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row_to_friendship(&row)
        })
    }

    fn list_friendships_for_account<'a>(
        &'a self,
        account_id: Uuid,
        status: Option<FriendshipStatus>,
    ) -> SocialFuture<'a, Vec<FriendshipRecord>> {
        Box::pin(async move {
            let rows = if let Some(status) = status {
                sqlx::query(
                    "SELECT account_low, account_high, initiator_account_id, status, \
                            created_at, updated_at \
                     FROM friendships \
                     WHERE (account_low = $1 OR account_high = $1) \
                       AND status = $2 \
                     ORDER BY updated_at DESC",
                )
                .bind(account_id)
                .bind(status.as_str())
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?
            } else {
                sqlx::query(
                    "SELECT account_low, account_high, initiator_account_id, status, \
                            created_at, updated_at \
                     FROM friendships \
                     WHERE account_low = $1 OR account_high = $1 \
                     ORDER BY updated_at DESC",
                )
                .bind(account_id)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?
            };

            rows.iter().map(row_to_friendship).collect()
        })
    }

    fn block_account_and_sever_relations<'a>(
        &'a self,
        block: AccountBlockRecord,
    ) -> SocialFuture<'a, AccountBlockRecord> {
        Box::pin(async move {
            let (low, high) =
                canonical_account_pair(block.blocker_account_id, block.blocked_account_id)?;
            let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;

            let row = sqlx::query(
                "INSERT INTO account_blocks ( \
                     blocker_account_id, blocked_account_id, reason, created_at \
                 ) VALUES ($1, $2, $3, $4) \
                 ON CONFLICT (blocker_account_id, blocked_account_id) DO UPDATE SET \
                     reason = EXCLUDED.reason \
                 RETURNING blocker_account_id, blocked_account_id, reason, created_at",
            )
            .bind(block.blocker_account_id)
            .bind(block.blocked_account_id)
            .bind(&block.reason)
            .bind(block.created_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

            sqlx::query(
                "UPDATE friendships \
                 SET status = 'removed', updated_at = $3 \
                 WHERE account_low = $1 AND account_high = $2 \
                   AND status IN ('pending', 'accepted')",
            )
            .bind(low)
            .bind(high)
            .bind(block.created_at)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

            sqlx::query(
                "DELETE FROM channel_subscriptions cs \
                 USING published_channels pc \
                 WHERE cs.published_channel_id = pc.id \
                   AND pc.owner_kind = 'account' \
                   AND ( \
                       (cs.account_id = $1 AND pc.owner_id = $2) \
                       OR (cs.account_id = $2 AND pc.owner_id = $1) \
                   )",
            )
            .bind(block.blocker_account_id)
            .bind(block.blocked_account_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

            tx.commit().await.map_err(map_sqlx_err)?;
            row_to_block(&row)
        })
    }

    fn unblock_account<'a>(&'a self, blocker: Uuid, blocked: Uuid) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let res = sqlx::query(
                "DELETE FROM account_blocks \
                 WHERE blocker_account_id = $1 AND blocked_account_id = $2",
            )
            .bind(blocker)
            .bind(blocked)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            Ok(res.rows_affected() > 0)
        })
    }

    fn is_blocked_either_way<'a>(&'a self, a: Uuid, b: Uuid) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS( \
                     SELECT 1 FROM account_blocks \
                     WHERE (blocker_account_id = $1 AND blocked_account_id = $2) \
                        OR (blocker_account_id = $2 AND blocked_account_id = $1) \
                 )",
            )
            .bind(a)
            .bind(b)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            Ok(exists)
        })
    }

    fn list_blocked_accounts<'a>(
        &'a self,
        blocker: Uuid,
    ) -> SocialFuture<'a, Vec<AccountBlockRecord>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT blocker_account_id, blocked_account_id, reason, created_at \
                 FROM account_blocks \
                 WHERE blocker_account_id = $1 \
                 ORDER BY created_at DESC",
            )
            .bind(blocker)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            rows.iter().map(row_to_block).collect()
        })
    }

    fn get_account_summary<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, SocialAccountSummary> {
        Box::pin(async move {
            // Queries ONLY handles and public_profiles (never external login email).
            let row = sqlx::query(
                "SELECT $1::uuid AS account_id, \
                        h.normalized AS handle, \
                        pp.display_name, \
                        pp.avatar_public_url, \
                        COALESCE(pp.visibility = 'public' AND pp.show_rox_email, FALSE) AS show_rox_email \
                 FROM (SELECT 1) AS _one \
                 LEFT JOIN handles h \
                   ON h.account_id = $1 AND h.owner_kind = 'account' AND h.state = 'active' \
                 LEFT JOIN public_profiles pp \
                   ON pp.owner_kind = 'account' AND pp.owner_id = $1",
            )
            .bind(account_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            match row {
                Some(row) => row_to_account_summary(&row),
                None => Ok(SocialAccountSummary::opaque(account_id)),
            }
        })
    }

    fn get_dm_policy<'a>(&'a self, account_id: Uuid) -> SocialFuture<'a, DmPolicy> {
        Box::pin(async move {
            let raw: Option<String> = sqlx::query_scalar(
                "SELECT dm_policy \
                 FROM public_profiles \
                 WHERE owner_kind = 'account' AND owner_id = $1",
            )
            .bind(account_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            match raw {
                Some(value) => DmPolicy::parse(&value),
                None => Ok(DmPolicy::default()),
            }
        })
    }

    fn set_dm_policy<'a>(
        &'a self,
        account_id: Uuid,
        policy: DmPolicy,
        now: DateTime<Utc>,
    ) -> SocialFuture<'a, DmPolicy> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO public_profiles ( \
                     owner_kind, owner_id, dm_policy, version, updated_at \
                 ) VALUES ('account', $1, $2, 1, $3) \
                 ON CONFLICT (owner_kind, owner_id) DO UPDATE SET \
                     dm_policy = EXCLUDED.dm_policy, \
                     version = public_profiles.version + 1, \
                     updated_at = EXCLUDED.updated_at",
            )
            .bind(account_id)
            .bind(policy.as_str())
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            Ok(policy)
        })
    }

    fn search_public_account_profiles<'a>(
        &'a self,
        query_lower: &'a str,
        limit: usize,
    ) -> SocialFuture<'a, Vec<SocialAccountSummary>> {
        Box::pin(async move {
            let pattern = escape_like_pattern(query_lower);
            let rows = sqlx::query(
                "SELECT pp.owner_id AS account_id, \
                        h.normalized AS handle, \
                        pp.display_name, \
                        pp.avatar_public_url, \
                        pp.show_rox_email \
                 FROM public_profiles pp \
                 LEFT JOIN handles h \
                   ON h.account_id = pp.owner_id \
                  AND h.owner_kind = 'account' \
                  AND h.state = 'active' \
                 WHERE pp.owner_kind = 'account' \
                   AND pp.visibility = 'public' \
                   AND ( \
                       LOWER(COALESCE(h.normalized, '')) LIKE $1 ESCAPE '\\' \
                       OR LOWER(COALESCE(pp.display_name, '')) LIKE $1 ESCAPE '\\' \
                   ) \
                 ORDER BY h.normalized NULLS LAST, pp.owner_id \
                 LIMIT $2",
            )
            .bind(&pattern)
            .bind(limit as i64)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            rows.iter().map(row_to_account_summary).collect()
        })
    }

    fn get_published_channel<'a>(
        &'a self,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, Option<PublishedChannelInfo>> {
        Box::pin(async move {
            let row = sqlx::query(
                "SELECT pc.id, pc.owner_kind, pc.owner_id, pc.slug, pc.title, \
                        pc.subscription_policy, \
                        (pc.published_at IS NOT NULL AND pc.unpublished_at IS NULL) AS is_published, \
                        h.normalized AS owner_handle \
                 FROM published_channels pc \
                 INNER JOIN public_profiles pp \
                   ON pp.owner_kind = pc.owner_kind \
                  AND pp.owner_id = pc.owner_id \
                  AND pp.visibility = 'public' \
                 LEFT JOIN handles h \
                   ON h.state = 'active' \
                  AND h.owner_kind = pc.owner_kind \
                  AND ( \
                      (pc.owner_kind = 'account' AND h.account_id = pc.owner_id) \
                      OR (pc.owner_kind = 'team' AND h.team_id = pc.owner_id) \
                  ) \
                 WHERE pc.id = $1",
            )
            .bind(published_channel_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            match row {
                Some(row) => {
                    let owner_kind_str: String =
                        row.try_get("owner_kind").map_err(map_sqlx_err)?;
                    let policy_str: String =
                        row.try_get("subscription_policy").map_err(map_sqlx_err)?;
                    Ok(Some(PublishedChannelInfo {
                        id: row.try_get("id").map_err(map_sqlx_err)?,
                        owner_kind: ChannelOwnerKind::parse(&owner_kind_str)?,
                        owner_id: row.try_get("owner_id").map_err(map_sqlx_err)?,
                        owner_handle: row.try_get("owner_handle").map_err(map_sqlx_err)?,
                        slug: row.try_get("slug").map_err(map_sqlx_err)?,
                        title: row.try_get("title").map_err(map_sqlx_err)?,
                        subscription_policy: ChannelSubscriptionPolicy::parse(&policy_str)?,
                        is_published: row.try_get("is_published").map_err(map_sqlx_err)?,
                    }))
                }
                None => Ok(None),
            }
        })
    }

    fn upsert_channel_subscription<'a>(
        &'a self,
        subscription: ChannelSubscriptionRecord,
    ) -> SocialFuture<'a, ChannelSubscriptionRecord> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO channel_subscriptions ( \
                     account_id, published_channel_id, notifications_enabled, \
                     read_cursor, created_at \
                 ) VALUES ($1, $2, $3, $4, $5) \
                 ON CONFLICT (account_id, published_channel_id) DO UPDATE SET \
                     notifications_enabled = EXCLUDED.notifications_enabled, \
                     read_cursor = EXCLUDED.read_cursor \
                 RETURNING account_id, published_channel_id, notifications_enabled, \
                           read_cursor, created_at",
            )
            .bind(subscription.account_id)
            .bind(subscription.published_channel_id)
            .bind(subscription.notifications_enabled)
            .bind(subscription.read_cursor)
            .bind(subscription.created_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row_to_subscription(&row)
        })
    }

    fn delete_channel_subscription<'a>(
        &'a self,
        account_id: Uuid,
        published_channel_id: Uuid,
    ) -> SocialFuture<'a, bool> {
        Box::pin(async move {
            let res = sqlx::query(
                "DELETE FROM channel_subscriptions \
                 WHERE account_id = $1 AND published_channel_id = $2",
            )
            .bind(account_id)
            .bind(published_channel_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            Ok(res.rows_affected() > 0)
        })
    }

    fn list_channel_subscriptions<'a>(
        &'a self,
        account_id: Uuid,
    ) -> SocialFuture<'a, Vec<ChannelSubscriptionRecord>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT cs.account_id, cs.published_channel_id, cs.notifications_enabled, \
                        cs.read_cursor, cs.created_at \
                 FROM channel_subscriptions cs \
                 INNER JOIN published_channels pc \
                   ON pc.id = cs.published_channel_id \
                 INNER JOIN public_profiles pp \
                   ON pp.owner_kind = pc.owner_kind \
                  AND pp.owner_id = pc.owner_id \
                  AND pp.visibility = 'public' \
                 WHERE cs.account_id = $1 \
                   AND pc.published_at IS NOT NULL \
                   AND pc.unpublished_at IS NULL \
                 ORDER BY cs.created_at DESC",
            )
            .bind(account_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            rows.iter().map(row_to_subscription).collect()
        })
    }

    fn get_dm_thread<'a>(
        &'a self,
        low: Uuid,
        high: Uuid,
    ) -> SocialFuture<'a, Option<DmThreadRecord>> {
        Box::pin(async move {
            let guard = self
                .dm_cache
                .read()
                .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
            Ok(guard.threads.get(&(low, high)).cloned())
        })
    }

    fn upsert_dm_thread<'a>(
        &'a self,
        thread: DmThreadRecord,
    ) -> SocialFuture<'a, DmThreadRecord> {
        Box::pin(async move {
            let mut guard = self
                .dm_cache
                .write()
                .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
            guard
                .threads
                .insert((thread.account_low, thread.account_high), thread.clone());
            Ok(thread)
        })
    }

    fn insert_dm_message<'a>(
        &'a self,
        message: DmMessageRecord,
    ) -> SocialFuture<'a, DmMessageRecord> {
        Box::pin(async move {
            let mut guard = self
                .dm_cache
                .write()
                .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
            guard
                .messages
                .entry(message.thread_id)
                .or_default()
                .push(message.clone());
            Ok(message)
        })
    }

    fn list_dm_messages<'a>(
        &'a self,
        thread_id: Uuid,
    ) -> SocialFuture<'a, Vec<DmMessageRecord>> {
        Box::pin(async move {
            let guard = self
                .dm_cache
                .read()
                .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
            Ok(guard.messages.get(&thread_id).cloned().unwrap_or_default())
        })
    }

    fn count_dm_messages_by_sender<'a>(
        &'a self,
        thread_id: Uuid,
        sender: Uuid,
    ) -> SocialFuture<'a, usize> {
        Box::pin(async move {
            let guard = self
                .dm_cache
                .read()
                .map_err(|_| SocialError::Storage("dm cache lock poisoned".to_owned()))?;
            Ok(guard
                .messages
                .get(&thread_id)
                .map(|msgs| {
                    msgs.iter()
                        .filter(|msg| msg.sender_account_id == sender)
                        .count()
                })
                .unwrap_or(0))
        })
    }

    fn insert_abuse_report<'a>(
        &'a self,
        report: AbuseReportRecord,
    ) -> SocialFuture<'a, AbuseReportRecord> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO abuse_reports ( \
                     id, reporter_account_id, target_kind, target_id, \
                     category, summary, status, created_at \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 RETURNING id, reporter_account_id, target_kind, target_id, \
                           category, summary, status, created_at",
            )
            .bind(report.id)
            .bind(report.reporter_account_id)
            .bind(report.target_kind.as_str())
            .bind(report.target_id)
            .bind(&report.category)
            .bind(&report.summary)
            .bind(report.status.as_str())
            .bind(report.created_at)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row_to_abuse_report(&row)
        })
    }

    fn list_abuse_reports_by_reporter<'a>(
        &'a self,
        reporter: Uuid,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT id, reporter_account_id, target_kind, target_id, \
                        category, summary, status, created_at \
                 FROM abuse_reports \
                 WHERE reporter_account_id = $1 \
                 ORDER BY created_at DESC",
            )
            .bind(reporter)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
            rows.iter().map(row_to_abuse_report).collect()
        })
    }

    fn list_abuse_report_queue<'a>(
        &'a self,
        status: Option<AbuseReportStatus>,
        limit: usize,
    ) -> SocialFuture<'a, Vec<AbuseReportRecord>> {
        Box::pin(async move {
            let rows = if let Some(status) = status {
                sqlx::query(
                    "SELECT id, reporter_account_id, target_kind, target_id, \
                            category, summary, status, created_at \
                     FROM abuse_reports \
                     WHERE status = $1 \
                     ORDER BY created_at ASC \
                     LIMIT $2",
                )
                .bind(status.as_str())
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?
            } else {
                sqlx::query(
                    "SELECT id, reporter_account_id, target_kind, target_id, \
                            category, summary, status, created_at \
                     FROM abuse_reports \
                     ORDER BY created_at ASC \
                     LIMIT $1",
                )
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(map_sqlx_err)?
            };
            rows.iter().map(row_to_abuse_report).collect()
        })
    }

    fn update_abuse_report_status<'a>(
        &'a self,
        report_id: Uuid,
        status: AbuseReportStatus,
    ) -> SocialFuture<'a, Option<AbuseReportRecord>> {
        Box::pin(async move {
            let row = sqlx::query(
                "UPDATE abuse_reports \
                 SET status = $2 \
                 WHERE id = $1 \
                 RETURNING id, reporter_account_id, target_kind, target_id, \
                           category, summary, status, created_at",
            )
            .bind(report_id)
            .bind(status.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

            row.as_ref().map(row_to_abuse_report).transpose()
        })
    }
}
