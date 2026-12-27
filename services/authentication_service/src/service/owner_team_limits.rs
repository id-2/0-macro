//! Federated per-team workspace limits across all Rox apps, APIs, AI pools,
//! storage, routines, custom agents, mailboxes, and seats.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::owner_bot_limit;
use super::owner_change::{Change, ChangeError};

pub const ALL_ROX_APPS: &[&str] = &[
    "mail",
    "calendar",
    "passwords",
    "contacts",
    "chats",
    "agents",
    "storage",
    "crm",
    "tasks",
    "automations",
    "skills",
    "calls",
    "kb",
    "extensions",
];

pub fn validate_enabled_apps(apps: &[String]) -> Result<Vec<String>, ChangeError> {
    let mut out = Vec::with_capacity(apps.len());
    for raw in apps {
        let slug = raw.trim().to_ascii_lowercase();
        if !ALL_ROX_APPS.contains(&slug.as_str()) {
            return Err(ChangeError::Invalid);
        }
        if !out.contains(&slug) {
            out.push(slug);
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TeamLimitsQuery {
    #[serde(default)]
    search: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    /// Also read this user's own daily limit for their bots.
    #[serde(default)]
    bot_limit_user_id: Option<String>,
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q = TeamLimitsQuery::deserialize(query).map_err(|_| ChangeError::Invalid)?;
    let bot_daily_limit = owner_bot_limit::read(conn, q.bot_limit_user_id).await?;
    let lim = q.limit.unwrap_or(50).clamp(1, 200);
    let needle = q
        .search
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    let rows = sqlx::query(
        r#"SELECT t.id AS team_id, t.name, t.slug::text AS slug,
                  (SELECT COUNT(*)::bigint FROM team_user m WHERE m.team_id = t.id) AS member_count,
                  l.max_members, l.ai_budget_usd_month, l.ai_ru_limit_window,
                  l.storage_quota_gb, l.max_active_routines, l.max_custom_agents,
                  l.max_mailboxes, l.max_api_keys, l.enabled_apps,
                  COALESCE(l.fallback_to_free_pool, true) AS fallback_to_free_pool,
                  l.updated_at, bots.limit_micros AS bot_daily_limit_micros
           FROM team t
           LEFT JOIN bot_daily_limit bots ON bots.team_id = t.id
           LEFT JOIN owner_team_limits l ON l.team_id = t.id
           WHERE t.archived_at IS NULL
             AND ($1::text IS NULL
                  OR t.name ILIKE '%' || $1 || '%'
                  OR COALESCE(t.slug::text, '') ILIKE '%' || $1 || '%'
                  OR t.id::text ILIKE '%' || $1 || '%')
           ORDER BY t.name ASC, t.id ASC
           LIMIT $2"#,
    )
    .bind(needle)
    .bind(lim)
    .fetch_all(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let default_apps = json!(ALL_ROX_APPS);
    let mut teams = Vec::with_capacity(rows.len());
    for row in rows {
        let enabled_apps: Value = row
            .try_get::<Option<Value>, _>("enabled_apps")
            .map_err(ChangeError::Database)?
            .unwrap_or_else(|| default_apps.clone());
        teams.push(json!({
            "team_id": row.try_get::<Uuid, _>("team_id").map_err(ChangeError::Database)?,
            "name": row.try_get::<String, _>("name").map_err(ChangeError::Database)?,
            "slug": row.try_get::<Option<String>, _>("slug").map_err(ChangeError::Database)?,
            "member_count": row.try_get::<i64, _>("member_count").map_err(ChangeError::Database)?,
            "limits": {
                "max_members": row.try_get::<Option<i32>, _>("max_members").map_err(ChangeError::Database)?,
                "ai_budget_usd_month": row.try_get::<Option<f64>, _>("ai_budget_usd_month").map_err(ChangeError::Database)?,
                "ai_ru_limit_window": row.try_get::<Option<f64>, _>("ai_ru_limit_window").map_err(ChangeError::Database)?,
                "storage_quota_gb": row.try_get::<Option<i32>, _>("storage_quota_gb").map_err(ChangeError::Database)?,
                "max_active_routines": row.try_get::<Option<i32>, _>("max_active_routines").map_err(ChangeError::Database)?,
                "max_custom_agents": row.try_get::<Option<i32>, _>("max_custom_agents").map_err(ChangeError::Database)?,
                "max_mailboxes": row.try_get::<Option<i32>, _>("max_mailboxes").map_err(ChangeError::Database)?,
                "max_api_keys": row.try_get::<Option<i32>, _>("max_api_keys").map_err(ChangeError::Database)?,
                "enabled_apps": enabled_apps,
                "fallback_to_free_pool": row.try_get::<bool, _>("fallback_to_free_pool").map_err(ChangeError::Database)?,
            },
            "bot_daily_limit_micros": row.try_get::<Option<i64>, _>("bot_daily_limit_micros").map_err(ChangeError::Database)?,
            "updated_at": row.try_get::<Option<DateTime<Utc>>, _>("updated_at").map_err(ChangeError::Database)?,
        }));
    }

    Ok(json!({
        "teams": teams,
        "available_apps": ALL_ROX_APPS,
        "bot_daily_limit": bot_daily_limit,
        "generated_at": Utc::now(),
    }))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum TeamLimitsCommand {
    UpsertTeamLimits {
        team_id: Uuid,
        #[serde(default)]
        max_members: Option<i32>,
        #[serde(default)]
        ai_budget_usd_month: Option<f64>,
        #[serde(default)]
        ai_ru_limit_window: Option<f64>,
        #[serde(default)]
        storage_quota_gb: Option<i32>,
        #[serde(default)]
        max_active_routines: Option<i32>,
        #[serde(default)]
        max_custom_agents: Option<i32>,
        #[serde(default)]
        max_mailboxes: Option<i32>,
        #[serde(default)]
        max_api_keys: Option<i32>,
        #[serde(default)]
        enabled_apps: Option<Vec<String>>,
        #[serde(default = "default_true")]
        fallback_to_free_pool: bool,
    },
    /// Set the daily limit for personal bots, or remove it with `null`.
    SetBotDailyLimit {
        target: owner_bot_limit::Target,
        limit_micros: Option<i64>,
    },
}

fn default_true() -> bool {
    true
}

pub(crate) enum Prepared {
    TeamLimits(TeamLimits),
    BotDailyLimit(owner_bot_limit::Prepared),
}

pub(crate) struct TeamLimits {
    team_id: Uuid,
    max_members: Option<i32>,
    ai_budget_usd_month: Option<f64>,
    ai_ru_limit_window: Option<f64>,
    storage_quota_gb: Option<i32>,
    max_active_routines: Option<i32>,
    max_custom_agents: Option<i32>,
    max_mailboxes: Option<i32>,
    max_api_keys: Option<i32>,
    enabled_apps: Value,
    fallback_to_free_pool: bool,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let (
        team_id,
        max_members,
        ai_budget_usd_month,
        ai_ru_limit_window,
        storage_quota_gb,
        max_active_routines,
        max_custom_agents,
        max_mailboxes,
        max_api_keys,
        enabled_apps,
        fallback_to_free_pool,
    ) = match TeamLimitsCommand::deserialize(input).map_err(|_| ChangeError::Invalid)? {
        TeamLimitsCommand::SetBotDailyLimit {
            target,
            limit_micros,
        } => {
            let (change, prepared) = owner_bot_limit::prepare(conn, target, limit_micros).await?;
            return Ok((change, Prepared::BotDailyLimit(prepared)));
        }
        TeamLimitsCommand::UpsertTeamLimits {
            team_id,
            max_members,
            ai_budget_usd_month,
            ai_ru_limit_window,
            storage_quota_gb,
            max_active_routines,
            max_custom_agents,
            max_mailboxes,
            max_api_keys,
            enabled_apps,
            fallback_to_free_pool,
        } => (
            team_id,
            max_members,
            ai_budget_usd_month,
            ai_ru_limit_window,
            storage_quota_gb,
            max_active_routines,
            max_custom_agents,
            max_mailboxes,
            max_api_keys,
            enabled_apps,
            fallback_to_free_pool,
        ),
    };

    if team_id.is_nil()
        || max_members.is_some_and(|v| v < 1)
        || ai_budget_usd_month.is_some_and(|v| !v.is_finite() || v < 0.0)
        || ai_ru_limit_window.is_some_and(|v| !v.is_finite() || v < 0.0)
        || storage_quota_gb.is_some_and(|v| v < 1)
        || max_active_routines.is_some_and(|v| v < 0)
        || max_custom_agents.is_some_and(|v| v < 0)
        || max_mailboxes.is_some_and(|v| v < 0)
        || max_api_keys.is_some_and(|v| v < 0)
    {
        return Err(ChangeError::Invalid);
    }

    let team_exists: bool = sqlx::query(
        "SELECT EXISTS(SELECT 1 FROM team WHERE id = $1 AND archived_at IS NULL) AS present",
    )
    .bind(team_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(ChangeError::Database)?
    .try_get("present")
    .map_err(ChangeError::Database)?;
    if !team_exists {
        return Err(ChangeError::Missing);
    }

    let validated_apps = match enabled_apps {
        Some(list) => json!(validate_enabled_apps(&list)?),
        None => json!(ALL_ROX_APPS),
    };

    let existing = sqlx::query(
        "SELECT max_members, ai_budget_usd_month, ai_ru_limit_window, storage_quota_gb,
                max_active_routines, max_custom_agents, max_mailboxes, max_api_keys,
                enabled_apps, fallback_to_free_pool
         FROM owner_team_limits WHERE team_id = $1 FOR UPDATE",
    )
    .bind(team_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(ChangeError::Database)?;

    let before = match existing {
        Some(row) => json!({
            "team_id": team_id,
            "max_members": row.try_get::<Option<i32>, _>("max_members").map_err(ChangeError::Database)?,
            "ai_budget_usd_month": row.try_get::<Option<f64>, _>("ai_budget_usd_month").map_err(ChangeError::Database)?,
            "ai_ru_limit_window": row.try_get::<Option<f64>, _>("ai_ru_limit_window").map_err(ChangeError::Database)?,
            "storage_quota_gb": row.try_get::<Option<i32>, _>("storage_quota_gb").map_err(ChangeError::Database)?,
            "max_active_routines": row.try_get::<Option<i32>, _>("max_active_routines").map_err(ChangeError::Database)?,
            "max_custom_agents": row.try_get::<Option<i32>, _>("max_custom_agents").map_err(ChangeError::Database)?,
            "max_mailboxes": row.try_get::<Option<i32>, _>("max_mailboxes").map_err(ChangeError::Database)?,
            "max_api_keys": row.try_get::<Option<i32>, _>("max_api_keys").map_err(ChangeError::Database)?,
            "enabled_apps": row.try_get::<Value, _>("enabled_apps").map_err(ChangeError::Database)?,
            "fallback_to_free_pool": row.try_get::<bool, _>("fallback_to_free_pool").map_err(ChangeError::Database)?,
        }),
        None => json!(null),
    };
    let after = json!({
        "team_id": team_id,
        "max_members": max_members,
        "ai_budget_usd_month": ai_budget_usd_month,
        "ai_ru_limit_window": ai_ru_limit_window,
        "storage_quota_gb": storage_quota_gb,
        "max_active_routines": max_active_routines,
        "max_custom_agents": max_custom_agents,
        "max_mailboxes": max_mailboxes,
        "max_api_keys": max_api_keys,
        "enabled_apps": validated_apps,
        "fallback_to_free_pool": fallback_to_free_pool,
    });

    Ok((
        Change {
            target: team_id,
            before,
            after,
        },
        Prepared::TeamLimits(TeamLimits {
            team_id,
            max_members,
            ai_budget_usd_month,
            ai_ru_limit_window,
            storage_quota_gb,
            max_active_routines,
            max_custom_agents,
            max_mailboxes,
            max_api_keys,
            enabled_apps: validated_apps,
            fallback_to_free_pool,
        }),
    ))
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Self::TeamLimits(limits) => limits.apply(conn, owner, command_id).await,
            Self::BotDailyLimit(limit) => limit.apply(conn, command_id).await,
        }
    }
}

impl TeamLimits {
    async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        sqlx::query(
            "INSERT INTO owner_team_limits (
                team_id, max_members, ai_budget_usd_month, ai_ru_limit_window,
                storage_quota_gb, max_active_routines, max_custom_agents,
                max_mailboxes, max_api_keys, enabled_apps, fallback_to_free_pool,
                updated_by_command_id, updated_at
            ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,now())
            ON CONFLICT (team_id) DO UPDATE SET
                max_members = EXCLUDED.max_members,
                ai_budget_usd_month = EXCLUDED.ai_budget_usd_month,
                ai_ru_limit_window = EXCLUDED.ai_ru_limit_window,
                storage_quota_gb = EXCLUDED.storage_quota_gb,
                max_active_routines = EXCLUDED.max_active_routines,
                max_custom_agents = EXCLUDED.max_custom_agents,
                max_mailboxes = EXCLUDED.max_mailboxes,
                max_api_keys = EXCLUDED.max_api_keys,
                enabled_apps = EXCLUDED.enabled_apps,
                fallback_to_free_pool = EXCLUDED.fallback_to_free_pool,
                updated_by_command_id = EXCLUDED.updated_by_command_id,
                updated_at = now()",
        )
        .bind(self.team_id)
        .bind(self.max_members)
        .bind(self.ai_budget_usd_month)
        .bind(self.ai_ru_limit_window)
        .bind(self.storage_quota_gb)
        .bind(self.max_active_routines)
        .bind(self.max_custom_agents)
        .bind(self.max_mailboxes)
        .bind(self.max_api_keys)
        .bind(&self.enabled_apps)
        .bind(self.fallback_to_free_pool)
        .bind(command_id)
        .execute(&mut *conn)
        .await
        .map_err(ChangeError::Database)?;

        Ok(json!({
            "team_id": self.team_id,
            "max_members": self.max_members,
            "ai_budget_usd_month": self.ai_budget_usd_month,
            "storage_quota_gb": self.storage_quota_gb,
            "enabled_apps": self.enabled_apps,
            "fallback_to_free_pool": self.fallback_to_free_pool,
            "owner_account_id": owner,
            "command_id": command_id,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_deduplicates_enabled_apps() {
        let ok = validate_enabled_apps(&[
            "Mail".to_owned(),
            "agents".to_owned(),
            "mail".to_owned(),
            "kb".to_owned(),
        ])
        .expect("valid apps");
        assert_eq!(ok, vec!["mail", "agents", "kb"]);
        assert!(validate_enabled_apps(&["unknown_app".to_owned()]).is_err());
    }
}
