//! One global policy grid, optimistic draft edits and immutable publications.
//! Preview and execute run inside the caller's signed owner transaction.
use super::owner_change::{Change, ChangeError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

mod engine;
mod impact;
mod model;
mod projection;
#[cfg(test)]
mod test;
mod windows;

use impact::{Impact, analyze, snapshots};
use model::*;
use projection::simulate;

type Stamp = DateTime<Utc>;
const GRID: Uuid = Uuid::from_u128(0x21aa4e81_5598_5d75_b321_1d5c1914e2b0);

fn parse<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, ChangeError> {
    T::deserialize(value).map_err(|_| ChangeError::Invalid)
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Draft {
        expected_version: i64,
        expected_revision: i64,
        policy: Value,
        #[serde(default)]
        remove_exceptions: BTreeSet<String>,
    },
    Publish {
        expected_version: i64,
        expected_revision: i64,
    },
    Rollback {
        expected_version: i64,
        expected_revision: i64,
        version: i64,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    account_id: Option<Uuid>,
    version: Option<i64>,
    offset: Option<i64>,
    limit: Option<i64>,
    request: Option<Simulation>,
}

struct Head {
    version: i64,
    revision: i64,
    draft: Option<Value>,
    now: Stamp,
}

async fn head(conn: &mut PgConnection, write: bool) -> Result<Head, ChangeError> {
    if write {
        sqlx::query!("SELECT singleton FROM owner_policy_head FOR UPDATE")
            .fetch_one(&mut *conn)
            .await?;
    }
    // The transaction may have started before this lock was available or
    // before evidence for an open package was observed.
    let row = sqlx::query!(
        r#"SELECT h.version,h.revision,h.draft,
            greatest(statement_timestamp(),v.published_at) AS "instant!"
           FROM owner_policy_head h LEFT JOIN owner_policy_versions v ON v.version=h.version"#
    )
    .fetch_one(conn)
    .await?;
    Ok(Head {
        version: row.version,
        revision: row.revision,
        draft: row.draft,
        now: row.instant,
    })
}

async fn release(conn: &mut PgConnection, version: i64) -> Result<Policy, ChangeError> {
    if version == 0 {
        return Ok(Policy::default());
    }
    let value = sqlx::query_scalar!(
        "SELECT policy FROM owner_policy_versions WHERE version=$1",
        version
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ChangeError::Missing)?;
    parse_policy(&value)
}

pub(crate) struct Prepared {
    revision: i64,
    version: i64,
    draft: bool,
    rollback_of: Option<i64>,
    policy: Value,
    impact: Impact,
}

// Ordinary base edits must not silently erase narrower personal exceptions.
fn retain_exceptions(
    current: &Policy,
    proposal: &mut Policy,
    mut remove: BTreeSet<String>,
) -> Result<(), ChangeError> {
    for rule in current.rules.iter().filter(|r| r.level >= Level::Account) {
        let replacement = proposal.rules.iter().find(|r| r.id == rule.id);
        if remove.remove(&rule.id) {
            if replacement.is_some() {
                return Err(ChangeError::Invalid);
            }
        } else if let Some(r) = replacement {
            if r.level != rule.level || r.subject != rule.subject || r.account_id != rule.account_id
            {
                return Err(ChangeError::Invalid);
            }
        } else {
            proposal.rules.push(rule.clone());
        }
    }
    if !remove.is_empty() {
        return Err(ChangeError::Invalid);
    }
    Ok(())
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let command: Command = parse(input)?;
    let state = head(conn, true).await?;
    let (version, revision) = match &command {
        Command::Draft {
            expected_version,
            expected_revision,
            ..
        }
        | Command::Publish {
            expected_version,
            expected_revision,
        }
        | Command::Rollback {
            expected_version,
            expected_revision,
            ..
        } => (*expected_version, *expected_revision),
    };
    if version != state.version || revision != state.revision {
        return Err(ChangeError::Conflict);
    }
    let live = release(conn, version).await?;
    let draft = matches!(command, Command::Draft { .. });
    let (candidate, rollback_of) = match command {
        Command::Draft {
            policy,
            remove_exceptions,
            ..
        } => {
            let mut candidate = parse_policy(&policy)?;
            let previous = state.draft.as_ref().map(parse_policy).transpose()?;
            retain_exceptions(
                previous.as_ref().unwrap_or(&live),
                &mut candidate,
                remove_exceptions,
            )?;
            (candidate, None)
        }
        Command::Publish { .. } => (
            parse_policy(state.draft.as_ref().ok_or(ChangeError::Conflict)?)?,
            None,
        ),
        Command::Rollback { version: old, .. } => {
            if old <= 0 || old >= version {
                return Err(ChangeError::Invalid);
            }
            (release(conn, old).await?, Some(old))
        }
    };
    let impact = analyze(conn, version, &live, &candidate, state.now).await?;
    let next_version = version + i64::from(!draft);
    let change = Change {
        target: GRID,
        before: json!({"version":version,"revision":revision,"has_draft":state.draft.is_some(),
            "rules":live.rules.len(),"models":live.models.len()}),
        after: json!({"version":next_version,"revision":revision+1,"has_draft":draft,
            "rollback_of":rollback_of,"rules":candidate.rules.len(),"models":candidate.models.len(),
            "affected_accounts":impact.accounts(),"affected_channels":impact.targets.len(),
            "impact_hash":impact.fingerprint,"publishable":impact.conflicts.is_empty(),"conflicts":impact.audit_examples()}),
    };
    Ok((
        change,
        Prepared {
            version: next_version,
            revision: revision + 1,
            draft,
            rollback_of,
            policy: json!(candidate),
            impact,
        },
    ))
}

#[cfg(test)]
pub(crate) async fn preview(conn: &mut PgConnection, input: &Value) -> Result<Change, ChangeError> {
    Ok(prepare(conn, input).await?.0)
}

#[cfg(test)]
pub(crate) async fn execute(
    conn: &mut PgConnection,
    owner: Uuid,
    command_id: Uuid,
    input: &Value,
) -> Result<Value, ChangeError> {
    let (_, prepared) = prepare(conn, input).await?;
    prepared.apply(conn, owner, command_id).await
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let Self {
            version,
            revision,
            draft,
            rollback_of,
            policy,
            impact,
        } = self;
        if !draft {
            if !impact.conflicts.is_empty() {
                return Err(ChangeError::Conflict);
            }
            sqlx::query!(
                "INSERT INTO owner_policy_versions
                 (version,revision,published_at,policy,rollback_of,command_id,actor_account_id)
                 VALUES ($1,$2,greatest(clock_timestamp(),(
                     SELECT published_at FROM owner_policy_versions WHERE version=$1::bigint-1
                 )),$3,$4,$5,$6)",
                version,
                revision,
                &policy,
                rollback_of,
                command_id,
                owner
            )
            .execute(&mut *conn)
            .await?;
            let (accounts, channels): (Vec<_>, Vec<_>) = impact
                .targets
                .iter()
                .map(|(account, channel)| (*account, channel.name().to_owned()))
                .unzip();
            sqlx::query!(
                "INSERT INTO owner_policy_targets (version,account_id,channel)
                 SELECT $1,t.account_id,t.channel FROM unnest($2::uuid[],$3::text[]) t(account_id,channel)",
                version,&accounts,&channels
            ).execute(&mut *conn).await?;
        }
        sqlx::query!(
            "UPDATE owner_policy_head SET revision=$1,version=$2,draft=$3,command_id=$4,actor_account_id=$5
             WHERE singleton",
            revision,version,draft.then_some(policy),command_id,owner
        ).execute(conn).await?;
        Ok(
            json!({"revision":revision,"version":version,"affected_accounts":impact.accounts(),
            "affected_channels":impact.targets.len()}),
        )
    }
}

async fn load_history(
    conn: &mut PgConnection,
    version: i64,
    at: Stamp,
) -> Result<Vec<Edition>, ChangeError> {
    sqlx::query!(
        "SELECT version,published_at,policy FROM owner_policy_versions
         WHERE version <= $1 AND published_at <= $2 ORDER BY version",
        version,
        at
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| {
        Ok(Edition {
            version: r.version,
            at: r.published_at,
            policy: parse_policy(&r.policy)?,
        })
    })
    .collect()
}

pub(super) async fn entitlement_rights(
    conn: &mut PgConnection,
    account_id: Uuid,
    points: &[(Stamp, Option<&str>, Option<&str>)],
) -> Result<(i64, Vec<(Value, Value)>), ChangeError> {
    let state = head(conn, false).await?;
    let dates: Vec<_> = points.iter().map(|&(at, _, _)| at).collect();
    let Some(last) = dates.iter().copied().max() else {
        return Ok((state.version, Vec::new()));
    };
    let history = load_history(conn, state.version, last).await?;
    let people = snapshots(conn, &dates, Some(account_id), None).await?;
    let mut by_date = BTreeMap::<_, Vec<_>>::new();
    for item in &people {
        by_date.entry(item.at).or_default().push(&item.identity);
    }
    let comparisons = points
        .iter()
        .map(|&(at, before, after)| {
            let identities = by_date.get(&at).ok_or(ChangeError::Missing)?;
            let baseline = projection::rights(&history, identities, at, before);
            let candidate = if before == after {
                baseline.clone()
            } else {
                projection::rights(&history, identities, at, after)
            };
            Ok((baseline, candidate))
        })
        .collect::<Result<_, ChangeError>>()?;
    Ok((state.version, comparisons))
}

async fn scenario(
    conn: &mut PgConnection,
    request: &Simulation,
    version: i64,
    draft: Option<Policy>,
    now: Stamp,
) -> Result<Value, ChangeError> {
    let at = request.at.unwrap_or(now);
    request.validate(at)?;
    let people = snapshots(conn, &[at], Some(request.account_id), None).await?;
    let mut matches = people.iter().map(|s| &s.identity).filter(|who| {
        request.user_id.is_none_or(|id| Some(id) == who.user_id)
            && request.team_id.is_none_or(|id| Some(id) == who.team_id)
    });
    let who = matches.next().ok_or(ChangeError::Missing)?;
    if !who.primary && request.user_id.is_none() && matches.next().is_some() {
        return Err(ChangeError::Conflict);
    }
    let mut history = load_history(conn, version, at).await?;
    let published = simulate(&history, who, request, at)?;
    let mut result = json!({"simulation":true,"account_id":who.account_id,
        "entitlement":{"plan":who.plan,"source":who.source,"expires_at":who.expires_at},
        "published":published,"core_acknowledged":null});
    if let Some(policy) = draft {
        let edition = Edition {
            version: version + 1,
            at: now,
            policy,
        };
        result["draft"] = projection::simulate_draft(&history, who, request, at, &edition)?;
        history.push(edition);
        result["rollout"] = simulate(&history, who, request, at)?;
    }
    Ok(result)
}

pub(crate) async fn read(conn: &mut PgConnection, query: Value) -> Result<Value, ChangeError> {
    let q: Query = parse(&query)?;
    if let Some(account_id) = q.account_id {
        if q.version.is_some() || q.offset.is_some() || q.limit.is_some() || q.request.is_some() {
            return Err(ChangeError::Invalid);
        }
        let state = head(conn, false).await?;
        let history = load_history(conn, state.version, state.now).await?;
        let people = snapshots(conn, &[state.now], Some(account_id), None).await?;
        let identities: Vec<_> = people.iter().map(|item| &item.identity).collect();
        let mut result = projection::rights_for_channel(
            &history,
            &identities,
            state.now,
            None,
            Some(Channel::External),
        );
        result["account_id"] = json!(account_id);
        result["evaluated_at"] = json!(state.now);
        return Ok(result);
    }
    let offset = q.offset.unwrap_or(0);
    let limit = q.limit.unwrap_or(25);
    if !(1..=100).contains(&limit) || offset < 0 || q.version.is_some_and(|v| v <= 0) {
        return Err(ChangeError::Invalid);
    }
    let state = head(conn, false).await?;
    let version = q.version.unwrap_or(state.version);
    let live = release(conn, version).await?;
    let draft = if q.version.is_none() {
        state.draft.as_ref().map(parse_policy).transpose()?
    } else {
        None
    };
    let history = sqlx::query!(
        r#"SELECT version,revision,published_at,rollback_of,command_id,
            lead(published_at) OVER (ORDER BY version) AS "until?"
           FROM owner_policy_versions WHERE version <= $1 ORDER BY version DESC LIMIT $2 OFFSET $3"#,
        state.version,limit,offset
    ).fetch_all(&mut *conn).await?.into_iter().map(|r| json!({
        "version":r.version,"revision":r.revision,"published_at":r.published_at,"until":r.until,
        "rollback_of":r.rollback_of,"command_id":r.command_id
    })).collect::<Vec<_>>();
    let targets = sqlx::query!(
        "SELECT account_id,channel FROM owner_policy_targets WHERE version=$1
         ORDER BY account_id,channel LIMIT $2 OFFSET $3",
        version,
        limit,
        offset
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|r| json!({"account_id":r.account_id,"channel":r.channel}))
    .collect::<Vec<_>>();
    let mut result = json!({"version":version,"current_version":state.version,"revision":state.revision,
        "live":live,"draft":draft,"history":history,"targets":targets,"limit":limit,"offset":offset});
    if let Some(candidate) = &draft {
        let impact = analyze(conn, version, &live, candidate, state.now).await?;
        result["comparison"] = json!({"affected_accounts":impact.accounts(),"conflicts":impact.conflicts,
            "targets":impact.targets.iter().skip(offset as usize).take(limit as usize)
                .map(|(id,channel)| json!({"account_id":id,"channel":channel})).collect::<Vec<_>>()});
    }
    if let Some(request) = &q.request {
        result["request"] = scenario(conn, request, version, draft, state.now).await?;
    }
    Ok(result)
}
