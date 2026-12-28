//! Redis implementation of [LastOnlineRepo]

use chrono::{DateTime, Utc};
use last_online_tracker_core::ports::LastOnlineRepo;
use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use rootcause::Report;
use rox_user_id::user_id::RoxUserIdStr;

/// TTL for last_online keys: 30 days
const TTL_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Redis-backed implementation of [LastOnlineRepo]
pub struct RedisLastOnlineRepo {
    conn: MultiplexedConnection,
}

impl RedisLastOnlineRepo {
    /// Create a new [RedisLastOnlineRepo] with the given Redis connection
    pub fn new(conn: MultiplexedConnection) -> Self {
        Self { conn }
    }

    fn key(user: &RoxUserIdStr<'_>) -> String {
        format!("last_online:{}", user.as_ref())
    }
}

impl LastOnlineRepo for RedisLastOnlineRepo {
    async fn set_last_online(
        &self,
        user: RoxUserIdStr<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), Report> {
        let mut conn = self.conn.clone();
        let key = Self::key(&user);
        let value = now.to_rfc3339();
        conn.set_ex::<_, _, ()>(&key, value, TTL_SECONDS).await?;
        Ok(())
    }

    async fn get_last_online(
        &self,
        user: RoxUserIdStr<'_>,
    ) -> Result<Option<DateTime<Utc>>, Report> {
        let mut conn = self.conn.clone();
        let key = Self::key(&user);
        let value: Option<String> = conn.get(&key).await?;
        match value {
            Some(s) => Ok(Some(DateTime::parse_from_rfc3339(&s)?.with_timezone(&Utc))),
            None => Ok(None),
        }
    }

    #[tracing::instrument(err, skip_all, fields(users = users.len()))]
    async fn get_last_online_many(
        &self,
        users: &[RoxUserIdStr<'static>],
    ) -> Result<Vec<Option<DateTime<Utc>>>, Report> {
        if users.is_empty() {
            return Ok(Vec::new());
        }
        let mut conn = self.conn.clone();
        let keys: Vec<String> = users.iter().map(Self::key).collect();
        let values: Vec<Option<String>> =
            redis::cmd("MGET").arg(keys).query_async(&mut conn).await?;
        values
            .into_iter()
            .map(|value| {
                Ok(value
                    .map(|at| DateTime::parse_from_rfc3339(&at))
                    .transpose()?
                    .map(|at| at.with_timezone(&Utc)))
            })
            .collect()
    }
}
