//! The size of the daily limit for personal bots, as a platform owner sets it
//! for everyone, a team or one user. A part of the team limits domain: the same
//! signed command boundary, with a command of its own, because the command that
//! replaces a team's other limits would otherwise clear this one.

use ai_admission::bot_limit::{DEFAULT_DAILY_LIMIT_MICROS, MAX_LIMIT_MICROS};
use ai_admission::pg_bot_limits::{LimitScope, lock_size, store_size};
use rox_user_id::user_id::RoxUserIdStr;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::owner_change::{Change, ChangeError};

/// What a change of everyone's size is recorded against, having no row of its
/// own to name. Fixed forever.
const PLATFORM_TARGET: Uuid = Uuid::from_u128(0x4b0f_9c1e_7a52_4d36_8e71_05c3_d92a_61bf);

/// Whom the size is for.
#[derive(Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub(super) enum Target {
    Platform,
    Team { team_id: Uuid },
    User { user_id: String },
}

/// A checked change of one size.
pub(crate) struct Prepared {
    scope: LimitScope,
    limit_micros: Option<i64>,
}

/// The sizes that hold without one for a team or a user, and `user_id`'s own.
pub(super) async fn read(
    conn: &mut PgConnection,
    user_id: Option<String>,
) -> Result<Value, ChangeError> {
    let platform: Option<i64> = sqlx::query_scalar!(
        "SELECT limit_micros FROM bot_daily_limit WHERE user_id IS NULL AND team_id IS NULL",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let user = match user_id {
        Some(user_id) => {
            let limit_micros = sqlx::query_scalar!(
                "SELECT limit_micros FROM bot_daily_limit WHERE user_id = $1",
                user_id,
            )
            .fetch_optional(conn)
            .await?;
            json!({ "user_id": user_id, "limit_micros": limit_micros })
        }
        None => Value::Null,
    };
    Ok(json!({
        "default_micros": DEFAULT_DAILY_LIMIT_MICROS,
        "platform_micros": platform,
        "user": user,
    }))
}

pub(super) async fn prepare(
    conn: &mut PgConnection,
    target: Target,
    limit_micros: Option<i64>,
) -> Result<(Change, Prepared), ChangeError> {
    if limit_micros.is_some_and(|micros| !(0..=MAX_LIMIT_MICROS).contains(&micros)) {
        return Err(ChangeError::Invalid);
    }
    let (scope, name, recorded) = match target {
        Target::Platform => (LimitScope::Platform, "platform", PLATFORM_TARGET),
        Target::Team { team_id } => {
            sqlx::query_scalar!(
                "SELECT id FROM team WHERE id = $1 AND archived_at IS NULL FOR SHARE",
                team_id,
            )
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Missing)?;
            (LimitScope::Team(team_id), "team", team_id)
        }
        Target::User { user_id } => {
            // The journal names the account, never the id, which is an email.
            let account = sqlx::query_scalar!(
                r#"SELECT rox_user_id AS "rox_user_id!" FROM "User"
                   WHERE id = $1 AND NOT "isAgent" AND rox_user_id IS NOT NULL
                   FOR SHARE"#,
                user_id,
            )
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Missing)?;
            let user = RoxUserIdStr::try_from(user_id).map_err(|_| ChangeError::Invalid)?;
            (LimitScope::User(user), "user", account)
        }
    };

    let before = lock_size(conn, &scope).await?;
    let projection = |limit_micros: Option<i64>| json!({ "bot_daily_limit": { "scope": name, "limit_micros": limit_micros } });
    Ok((
        Change {
            target: recorded,
            before: projection(before),
            after: projection(limit_micros),
        },
        Prepared {
            scope,
            limit_micros,
        },
    ))
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        store_size(conn, &self.scope, self.limit_micros, command_id).await?;
        Ok(json!({ "bot_daily_limit_micros": self.limit_micros, "command_id": command_id }))
    }
}

#[cfg(test)]
mod test;
