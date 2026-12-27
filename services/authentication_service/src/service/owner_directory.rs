//! Owner directory. All command preparation and writes use the caller's transaction.
//! A directory command never creates an account or operates a payment provider.

mod delivery;
mod invitations;
mod lookup;
mod restoration;
#[cfg(test)]
mod test;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    owner_change::{Change, ChangeError},
    owner_policy::entitlement_rights,
};
pub(crate) use delivery::deliver_invitations;
pub(crate) use invitations::accept_invitation;
pub(crate) use lookup::read;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Invite {
        invitation_id: Uuid,
        email: String,
        display_name: String,
        plan_tier: String,
        ends_at: DateTime<Utc>,
        team_id: Option<Uuid>,
    },
    Resend {
        invitation_id: Uuid,
    },
    Cancel {
        invitation_id: Uuid,
    },
    Assign {
        account_id: Uuid,
        plan_tier: String,
        starts_at: DateTime<Utc>,
        ends_at: DateTime<Utc>,
    },
    Revoke {
        account_id: Uuid,
        assignment_id: Uuid,
    },
    RestoreAccount {
        account_id: Uuid,
    },
}

fn check_plan(tier: &str) -> Result<(), ChangeError> {
    if tier != "rox_pilot"
        && !matches!(tier.parse::<ai_billing_core::PlanTier>(), Ok(plan) if plan.is_paid())
    {
        return Err(ChangeError::Invalid);
    }
    Ok(())
}

struct Grant {
    account_id: Uuid,
    plan_tier: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

enum Action {
    Grant {
        grant: Grant,
        instant: DateTime<Utc>,
    },
    Revoke {
        assignment_id: Uuid,
        instant: DateTime<Utc>,
    },
    Invitation(invitations::Action),
    Restore,
}

pub(crate) struct Prepared {
    target: Uuid,
    action: Action,
}

// The caller must apply this result in the transaction that still holds its locks.
pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    let cmd = Command::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    let account_id = match cmd {
        Command::Assign { account_id, .. } | Command::Revoke { account_id, .. } => account_id,
        Command::RestoreAccount { account_id } => {
            let change = restoration::prepare(conn, account_id).await?;
            let prepared = Prepared {
                target: account_id,
                action: Action::Restore,
            };
            return Ok((change, prepared));
        }
        _ => {
            let (change, action) = invitations::prepare(conn, cmd).await?;
            let prepared = Prepared {
                target: change.target,
                action: Action::Invitation(action),
            };
            return Ok((change, prepared));
        }
    };
    let status = sqlx::query_scalar!(
        "SELECT status FROM accounts WHERE id=$1 FOR UPDATE",
        account_id,
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(ChangeError::Missing)?;
    // Read the wall clock only after the account lock has been acquired; its
    // wait must not backdate the entitlement comparison or the resulting write.
    let instant = sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "instant!""#)
        .fetch_one(&mut *conn)
        .await?;
    let mut before = json!({"status":status});
    let (mut after, action, starts_at, ends_at) = match cmd {
        Command::Assign {
            plan_tier,
            starts_at,
            ends_at,
            ..
        } => {
            check_plan(&plan_tier)?;
            // Use the same precision as PostgreSQL for both the grant and
            // policy checkpoints.
            let (starts_at, ends_at) = (database_time(starts_at)?, database_time(ends_at)?);
            if starts_at >= ends_at || ends_at <= instant {
                return Err(ChangeError::Invalid);
            }
            if status != "active"
                || overlaps_at(conn, account_id, starts_at, ends_at, Some(instant)).await?
            {
                return Err(ChangeError::Conflict);
            }
            (
                json!({"starts_at":starts_at, "ends_at":ends_at, "billing_changed":false}),
                Action::Grant {
                    grant: Grant {
                        account_id,
                        plan_tier,
                        starts_at,
                        ends_at,
                    },
                    instant,
                },
                starts_at,
                ends_at,
            )
        }
        Command::Revoke { assignment_id, .. } => {
            let grant = sqlx::query!(
                "SELECT plan_tier, starts_at, ends_at FROM owner_plan_assignments
                 WHERE account_id=$1 AND assignment_id=$2 AND revoked_at IS NULL AND ends_at > $3
                 FOR UPDATE",
                account_id,
                assignment_id,
                instant,
            )
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ChangeError::Conflict)?;
            before["grant"] = json!({"assignment_id":assignment_id,"plan_tier":grant.plan_tier,
                "starts_at":grant.starts_at,"ends_at":grant.ends_at});
            (
                json!({"revoked":assignment_id, "billing_changed":false}),
                Action::Revoke {
                    assignment_id,
                    instant,
                },
                grant.starts_at,
                grant.ends_at,
            )
        }
        _ => return Err(ChangeError::Invalid),
    };
    let during = starts_at.max(instant);
    let dates = [instant, during, ends_at];
    let phases = ["effective", "during", "after_end"];
    // An already-started interval has the same effective and during point.
    let first = usize::from(during == instant);
    let entitlements = sqlx::query_scalar!(
        r#"SELECT to_jsonb(e) AS "value!"
           FROM unnest($2::timestamptz[]) WITH ORDINALITY p(instant, ordinal)
           CROSS JOIN LATERAL owner_effective_entitlement($1,p.instant) e
           ORDER BY p.ordinal"#,
        account_id,
        &dates[first..],
    )
    .fetch_all(&mut *conn)
    .await?;
    let candidate: Vec<_> = dates[first..]
        .iter()
        .zip(&entitlements)
        .map(|(at, current)| match &action {
            Action::Grant { grant, .. } if *at >= starts_at && *at < ends_at => {
                let mut next = current.clone();
                next["source"] = json!("manual");
                next["plan_tier"] = json!(grant.plan_tier);
                next["subscribed"] = json!(grant.plan_tier != "rox_pilot");
                next["expires_at"] = json!(ends_at);
                next["assignment_id"] = Value::Null;
                next
            }
            Action::Revoke { assignment_id, .. } => {
                let mut next = current.clone();
                if current["assignment_id"] == json!(assignment_id) {
                    let subscription = subscription(current);
                    next["source"] = subscription["source"].clone();
                    next["plan_tier"] = subscription["plan_tier"].clone();
                    next["subscribed"] = subscription["subscribed"].clone();
                    next["expires_at"] = Value::Null;
                    next["assignment_id"] = Value::Null;
                }
                next
            }
            _ => current.clone(),
        })
        .collect();
    if matches!(action, Action::Grant { .. }) {
        after["subscription"] = subscription(&entitlements[0]);
    }

    let points: Vec<_> = dates[first..]
        .iter()
        .zip(&entitlements)
        .zip(&candidate)
        .map(|((&at, current), next)| {
            (
                at,
                current["plan_tier"].as_str(),
                next["plan_tier"].as_str(),
            )
        })
        .collect();
    let (version, rights) = entitlement_rights(conn, account_id, &points).await?;
    before["policy_version"] = json!(version);
    after["policy_version"] = json!(version);
    for (((phase, mut current), mut next), (before_rights, after_rights)) in phases[first..]
        .iter()
        .zip(entitlements)
        .zip(candidate)
        .zip(rights)
    {
        current["rights"] = before_rights;
        next["rights"] = after_rights;
        before[*phase] = current;
        after[*phase] = next;
    }
    if first != 0 {
        before["effective"] = before["during"].clone();
        after["effective"] = after["during"].clone();
    }
    Ok((
        Change {
            target: account_id,
            before,
            after,
        },
        Prepared {
            target: account_id,
            action,
        },
    ))
}

fn database_time(time: DateTime<Utc>) -> Result<DateTime<Utc>, ChangeError> {
    DateTime::from_timestamp_micros(time.timestamp_micros()).ok_or(ChangeError::Invalid)
}

fn subscription(entitlement: &Value) -> Value {
    let tier = &entitlement["subscription_tier"];
    json!({"plan_tier":tier, "source":entitlement["subscription_source"],
        "subscribed":matches!(tier.as_str(), Some("premium"|"business"|"max"))})
}

// Verified invitation activation keeps its transaction-relative behavior.
async fn overlaps(
    conn: &mut PgConnection,
    account_id: Uuid,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    overlaps_at(conn, account_id, starts_at, ends_at, None).await
}

// Both callers hold the account lock, preventing concurrent grants.
async fn overlaps_at(
    conn: &mut PgConnection,
    account_id: Uuid,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    instant: Option<DateTime<Utc>>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT FROM owner_plan_assignments WHERE account_id=$1
            AND revoked_at IS NULL AND starts_at < $3
            AND ends_at > greatest(coalesce($4,now()),$2)) AS "overlaps!""#,
        account_id,
        starts_at,
        ends_at,
        instant,
    )
    .fetch_one(conn)
    .await
}

async fn grant(
    conn: &mut PgConnection,
    owner: Uuid,
    command_id: Uuid,
    grant: Grant,
) -> Result<(), sqlx::Error> {
    grant_at(conn, owner, command_id, grant, None)
        .await
        .map(|_| ())
}

async fn grant_at(
    conn: &mut PgConnection,
    owner: Uuid,
    command_id: Uuid,
    grant: Grant,
    instant: Option<DateTime<Utc>>,
) -> Result<bool, sqlx::Error> {
    // Manual commands keep the signed entitlement instant but cannot apply
    // after the deadline. Verified signup keeps its transaction-relative grant.
    let inserted = sqlx::query!(
        "INSERT INTO owner_plan_assignments
            (assignment_id, account_id, created_by, plan_tier, starts_at, ends_at, created_at)
         SELECT $1,$2,$3,$4,$5,$6,coalesce($7,now())
         WHERE $7 IS NULL OR $6 > clock_timestamp()",
        command_id,
        grant.account_id,
        owner,
        grant.plan_tier,
        grant.starts_at,
        grant.ends_at,
        instant,
    )
    .execute(&mut *conn)
    .await?;
    if inserted.rows_affected() == 0 {
        return Ok(false);
    }
    publish(conn, command_id, grant.account_id).await?;
    Ok(true)
}

async fn publish(
    conn: &mut PgConnection,
    command_id: Uuid,
    account_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO domain_outbox(id,event_type,event_version,aggregate_id,payload)
         VALUES ($1,'account.entitlement.changed',1,$2,
                 jsonb_build_object('account_id',$2::uuid,'command_id',$1::uuid))",
        command_id,
        account_id,
    )
    .execute(conn)
    .await?;
    Ok(())
}

impl Prepared {
    pub(crate) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
    ) -> Result<Value, ChangeError> {
        let assignment_id = match self.action {
            Action::Invitation(action) => {
                return action.apply(conn, owner, command_id, self.target).await;
            }
            Action::Restore => return restoration::apply(conn, owner, self.target).await,
            Action::Grant { grant, instant } => {
                if !grant_at(conn, owner, command_id, grant, Some(instant)).await? {
                    return Err(ChangeError::Conflict);
                }
                command_id
            }
            Action::Revoke {
                assignment_id,
                instant,
            } => {
                let revoked = sqlx::query!(
                    "UPDATE owner_plan_assignments SET revoked_at=$3, revoke_command_id=$2
                     WHERE assignment_id=$1 AND ends_at > clock_timestamp()",
                    assignment_id,
                    command_id,
                    instant,
                )
                .execute(&mut *conn)
                .await?;
                if revoked.rows_affected() == 0 {
                    return Err(ChangeError::Conflict);
                }
                publish(conn, command_id, self.target).await?;
                assignment_id
            }
        };
        Ok(json!({"account_id":self.target, "assignment_id":assignment_id}))
    }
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
    prepare(conn, input)
        .await?
        .1
        .apply(conn, owner, command_id)
        .await
}

#[cfg(test)]
mod expiry_tests {
    use super::*;
    use chrono::Duration;
    use sqlx::PgPool;

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn assignment_expiry_after_prepare_prevents_write_and_outbox(db: PgPool) {
        let mut tx = db.begin().await.unwrap();
        let target = Uuid::now_v7();
        let owner = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO accounts(id,status) VALUES ($1,'active')",
            target
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let ends_at = sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "instant!""#)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        // Model a completed recomputation before the deadline, without sleeping.
        let instant = ends_at - Duration::seconds(1);
        let grant_id = Uuid::now_v7();
        let grant = Prepared {
            target,
            action: Action::Grant {
                grant: Grant {
                    account_id: target,
                    plan_tier: "max".into(),
                    starts_at: instant,
                    ends_at,
                },
                instant,
            },
        };
        assert!(matches!(
            grant.apply(&mut tx, owner, grant_id).await,
            Err(ChangeError::Conflict)
        ));

        let assignment_id = Uuid::now_v7();
        sqlx::query!(
            "INSERT INTO owner_plan_assignments
                (assignment_id,account_id,created_by,plan_tier,starts_at,ends_at,created_at)
             VALUES ($1,$2,$3,'max',$4,$5,$4)",
            assignment_id,
            target,
            owner,
            instant,
            ends_at,
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let revoke_id = Uuid::now_v7();
        let revoke = Prepared {
            target,
            action: Action::Revoke {
                assignment_id,
                instant,
            },
        };
        assert!(matches!(
            revoke.apply(&mut tx, owner, revoke_id).await,
            Err(ChangeError::Conflict)
        ));
        let assignments = sqlx::query!(
            "SELECT assignment_id,revoked_at FROM owner_plan_assignments WHERE account_id=$1",
            target
        )
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(assignments.len(), 1);
        assert_eq!(assignments[0].assignment_id, assignment_id);
        assert_eq!(assignments[0].revoked_at, None);
        assert!(
            sqlx::query_scalar!(
                "SELECT id FROM domain_outbox WHERE id=ANY($1::uuid[])",
                &[grant_id, revoke_id],
            )
            .fetch_all(&mut *tx)
            .await
            .unwrap()
            .is_empty()
        );
    }
}
