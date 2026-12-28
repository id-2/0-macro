//! What a team consumed over a period.

#[cfg(test)]
mod test;

use ai_usage_core::BROWSER_TIME;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use team_usage_core::models::MemberDisk;
use team_usage_core::ports::{ReadReportError, TeamConsumptionRepo};
use team_usage_core::report::{
    ConsumedResource, Consumption, MemberSeat, ReportAmount, ReportPeriod, ReportPerson,
    ReportRows, Slice,
};
use uuid::Uuid;

use super::{PgTeamUsageRepo, count, decode};

const QUERY_CANCELED: &str = "57014";

fn read_error(error: sqlx::Error) -> ReadReportError<sqlx::Error> {
    let too_slow = error
        .as_database_error()
        .and_then(|it| it.code())
        .is_some_and(|code| code == QUERY_CANCELED);
    if too_slow {
        ReadReportError::TooSlow
    } else {
        ReadReportError::Other(error)
    }
}

fn person(id: &str) -> Result<RoxUserIdStr<'static>, sqlx::Error> {
    Ok(RoxUserIdStr::parse_from_str(id)
        .map_err(decode)?
        .into_owned())
}

impl PgTeamUsageRepo {
    async fn read_consumption(
        &self,
        team_id: Uuid,
        period: ReportPeriod,
    ) -> Result<ReportRows, sqlx::Error> {
        let (start, end) = (period.start(), period.end());
        // Every call of the team in the period is added up, so a read that
        // takes too long gives its connection back.
        let mut transaction = self.pool.begin().await?;
        sqlx::query!("SET LOCAL statement_timeout = '15s'")
            .execute(&mut *transaction)
            .await?;

        // Who was on the team when is kept by triggers since the history was
        // introduced. People it knows nothing about are listed, not counted.
        let people = sqlx::query!(
            r#"
            SELECT
                person.user_id as "user_id!",
                person.recorded_since,
                seat.user_id IS NOT NULL as "current!",
                COALESCE(account."isAgent", FALSE) as "agent!",
                disk.used_bytes as "used_bytes?",
                disk.quota_bytes as "quota_bytes?",
                disk.usage_complete as "usage_complete?"
            FROM (
                SELECT history.user_profile_id as user_id,
                       MIN(history.valid_from) as recorded_since
                FROM owner_team_membership_history history
                WHERE history.team_id = $1 AND history.user_profile_id IS NOT NULL
                GROUP BY history.user_profile_id
                HAVING BOOL_OR(
                    history.valid_from < $3
                    AND (history.valid_until IS NULL OR history.valid_until > $2)
                )
                UNION ALL
                SELECT member.user_id, NULL
                FROM team_user member
                WHERE member.team_id = $1
                  AND NOT EXISTS (
                      SELECT 1 FROM owner_team_membership_history history
                      WHERE history.team_id = $1
                        AND history.user_profile_id = member.user_id
                  )
            ) person
            LEFT JOIN team_user seat ON seat.team_id = $1 AND seat.user_id = person.user_id
            LEFT JOIN "User" account ON account.id = person.user_id
            LEFT JOIN account_user_links link ON link.user_profile_id = seat.user_id
            LEFT JOIN storage_accounts disk
                ON disk.owner_kind = 'account' AND disk.owner_id = link.account_id
            ORDER BY person.user_id
            "#,
            team_id,
            start,
            end,
        )
        .fetch_all(&mut *transaction)
        .await?;

        let recorded_since = sqlx::query_scalar!(
            "SELECT MIN(valid_from) FROM owner_team_membership_history WHERE team_id = $1",
            team_id,
        )
        .fetch_one(&mut *transaction)
        .await?;

        // A change of role ends one interval and starts the next, so they are
        // merged first: no call is in two. Each merged interval is one range
        // of an `ai_usage` index on (user_id, created_at). Every call is
        // rounded to a billionth of a dollar before adding up, so both
        // groupings give the same total to the last digit.
        let amounts = sqlx::query!(
            r#"
            WITH seat AS MATERIALIZED (
                SELECT history.user_profile_id as user_id,
                       unnest(range_agg(tstzrange(history.valid_from, history.valid_until)))
                           as during
                FROM owner_team_membership_history history
                WHERE history.team_id = $1 AND history.user_profile_id IS NOT NULL
                  AND history.valid_from < $3
                  AND (history.valid_until IS NULL OR history.valid_until > $2)
                GROUP BY history.user_profile_id
            ), call AS (
                SELECT usage.user_id, usage.feature, usage.model,
                       (usage.created_at AT TIME ZONE 'UTC')::date as day,
                       usage.input_tokens, usage.output_tokens,
                       usage.cache_read_input_tokens + usage.cache_write_input_tokens
                           as cached_tokens,
                       ROUND(usage.audio_seconds * 1000)::bigint as audio_ms,
                       usage.model = $4 as browser,
                       usage.agent_api_key_id IS NOT NULL as own_key,
                       ROUND(usage.total::float8 * 1000000000)::bigint as nano_usd
                FROM seat
                JOIN ai_usage usage
                  ON usage.user_id = seat.user_id
                 AND usage.created_at >= GREATEST($2, lower(seat.during))
                 AND usage.created_at < LEAST($3, upper(seat.during))
            )
            SELECT
                call.user_id as "user_id!",
                call.day as "day?",
                call.feature as "feature?",
                call.model as "model?",
                COUNT(*) FILTER (WHERE NOT browser) as "calls!",
                SUM(input_tokens)::bigint as "input_tokens!",
                SUM(output_tokens)::bigint as "output_tokens!",
                SUM(cached_tokens)::bigint as "cached_tokens!",
                COALESCE(SUM(audio_ms), 0)::bigint as "audio_ms!",
                COALESCE(SUM(nano_usd) FILTER (WHERE NOT own_key), 0)::bigint as "nano_usd!",
                COALESCE(SUM(nano_usd) FILTER (WHERE NOT own_key AND browser), 0)::bigint
                    as "browser_nano_usd!",
                COUNT(*) FILTER (WHERE NOT own_key AND nano_usd IS NULL) as "unpriced_calls!",
                COUNT(*) FILTER (WHERE own_key) as "own_key_calls!"
            FROM call
            GROUP BY GROUPING SETS (
                (call.user_id, call.day),
                (call.user_id, call.feature, call.model)
            )
            "#,
            team_id,
            start,
            end,
            BROWSER_TIME,
        )
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;

        let people = people
            .into_iter()
            .map(|row| {
                Ok(ReportPerson {
                    user_id: person(&row.user_id)?,
                    seat: if row.current {
                        MemberSeat::Current
                    } else {
                        MemberSeat::Former
                    },
                    agent: row.agent,
                    recorded_since: row.recorded_since,
                    disk: match (row.used_bytes, row.quota_bytes, row.usage_complete) {
                        (Some(used_bytes), Some(quota_bytes), Some(complete)) => Some(MemberDisk {
                            used_bytes: count(used_bytes)?,
                            quota_bytes: count(quota_bytes)?,
                            complete,
                        }),
                        _ => None,
                    },
                })
            })
            .collect::<Result<_, sqlx::Error>>()?;
        let amounts = amounts
            .into_iter()
            .map(|row| {
                let slice = match (row.day, row.feature, row.model) {
                    (Some(day), _, _) => Slice::Day(day),
                    (None, Some(feature), Some(model)) => {
                        Slice::Resource(ConsumedResource { feature, model })
                    }
                    _ => return Err(sqlx::Error::RowNotFound),
                };
                Ok(ReportAmount {
                    user_id: person(&row.user_id)?,
                    slice,
                    used: Consumption {
                        calls: count(row.calls)?,
                        input_tokens: count(row.input_tokens)?,
                        output_tokens: count(row.output_tokens)?,
                        cached_tokens: count(row.cached_tokens)?,
                        audio_ms: count(row.audio_ms)?,
                        cost_nano_usd: count(row.nano_usd)?,
                        browser_cost_nano_usd: count(row.browser_nano_usd)?,
                        unpriced_calls: count(row.unpriced_calls)?,
                        own_key_calls: count(row.own_key_calls)?,
                    },
                })
            })
            .collect::<Result<_, sqlx::Error>>()?;

        Ok(ReportRows {
            recorded_since,
            people,
            amounts,
        })
    }
}

impl TeamConsumptionRepo for PgTeamUsageRepo {
    type Err = sqlx::Error;

    #[tracing::instrument(err, skip_all, fields(%team_id))]
    async fn consumption(
        &self,
        team_id: Uuid,
        period: ReportPeriod,
    ) -> Result<ReportRows, ReadReportError<Self::Err>> {
        self.read_consumption(team_id, period)
            .await
            .map_err(read_error)
    }
}
