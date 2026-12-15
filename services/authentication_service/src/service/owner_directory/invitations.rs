use super::{Change, ChangeError, Command, Grant, check_plan, grant, overlaps};
use crate::service::{owner_membership, signup_policy::SignupPolicy};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection};
use uuid::Uuid;

pub(super) enum Action {
    Create {
        email: String,
        display_name: String,
        plan_tier: String,
        ends_at: DateTime<Utc>,
        team_id: Option<Uuid>,
    },
    ExistingAccount,
    ExistingInvitation,
    Resend,
    Cancel,
}

// Only exact addresses are evidence, including '+' aliases. An ambiguous or
// unlinked legacy identity cannot be resolved by silently choosing one row.
async fn existing_account(
    conn: &mut PgConnection,
    email: &str,
) -> Result<Option<Uuid>, ChangeError> {
    let matches = sqlx::query_scalar!(
        r#"SELECT l.account_id AS "account_id?" FROM "User" u
            LEFT JOIN account_user_links l ON l.user_profile_id=u.id WHERE lower(u.email)=$1
           UNION SELECT l.account_id FROM rox_user r
            LEFT JOIN account_user_links l ON l.rox_user_id=r.id WHERE lower(r.email)=$1
           UNION SELECT l.account_id FROM account_user_links l WHERE lower(l.user_profile_id)='macro|' || $1
           LIMIT 2"#,
        email,
    ).fetch_all(conn).await?;
    match matches.as_slice() {
        [] => Ok(None),
        [Some(id)] => Ok(Some(*id)),
        _ => Err(ChangeError::Conflict),
    }
}

fn existing(target: Uuid, value: Value, action: Action) -> (Change, Action) {
    (
        Change {
            target,
            before: value.clone(),
            after: value,
        },
        action,
    )
}

async fn team_version(
    conn: &mut PgConnection,
    team: Option<Uuid>,
) -> Result<Option<i64>, ChangeError> {
    let Some(team_id) = team else { return Ok(None) };
    owner_membership::validate_invited_team(conn, team_id).await?;
    let version = sqlx::query_scalar!(
        r#"SELECT version AS "version!" FROM owner_workspace_state WHERE id=$1"#,
        team_id
    )
    .fetch_one(conn)
    .await?;
    Ok(Some(version))
}

pub(super) async fn prepare(
    conn: &mut PgConnection,
    cmd: Command,
) -> Result<(Change, Action), ChangeError> {
    let invitation_id = match cmd {
        Command::Invite {
            invitation_id,
            email,
            display_name,
            plan_tier,
            ends_at,
            team_id,
        } => {
            check_plan(&plan_tier)?;
            let email = email.trim().to_ascii_lowercase();
            let display_name = display_name.trim().to_owned();
            if email.len() > 254
                || !email_validator::is_valid_email(&email)
                || SignupPolicy::allow_all()
                    .authorize_public_email(&email)
                    .is_err()
                || display_name.is_empty()
                || display_name.chars().count() > 120
                || display_name.chars().any(char::is_control)
                || invitation_id.is_nil()
            {
                return Err(ChangeError::Invalid);
            }
            // Serialize two independent invitation IDs for the same recipient,
            // including the case where there is no row yet to lock.
            let now = sqlx::query_scalar!(
                r#"SELECT now() AS "now!" FROM pg_advisory_xact_lock(hashtextextended($1, 41000))"#,
                email,
            )
            .fetch_one(&mut *conn)
            .await?;
            if ends_at.timestamp_micros() <= now.timestamp_micros() {
                return Err(ChangeError::Invalid);
            }
            if let Some(id) = existing_account(conn, &email).await? {
                return Ok(existing(
                    id,
                    json!({"account_id":id}),
                    Action::ExistingAccount,
                ));
            }
            if let Some(row) = sqlx::query!(
                "SELECT invitation_id, delivery_id FROM owner_invitations
                  WHERE email=$1 AND state='pending' AND ends_at>now() FOR UPDATE",
                email,
            )
            .fetch_optional(&mut *conn)
            .await?
            {
                return Ok(existing(
                    row.invitation_id,
                    json!({"invitation_id":row.invitation_id,"delivery_id":row.delivery_id}),
                    Action::ExistingInvitation,
                ));
            }
            if sqlx::query_scalar!(
                "SELECT invitation_id FROM owner_invitations WHERE invitation_id=$1",
                invitation_id
            )
            .fetch_optional(&mut *conn)
            .await?
            .is_some()
            {
                return Err(ChangeError::Conflict);
            }
            let version = team_version(conn, team_id).await?;
            let after = json!({"state":"pending", "delivery_state":"queued", "plan_tier":plan_tier,
                               "team_id":team_id, "team_version":version, "role":team_id.map(|_| "member"),
                               "ends_at":ends_at, "activation_required":true});
            return Ok((
                Change {
                    target: invitation_id,
                    before: Value::Null,
                    after,
                },
                Action::Create {
                    email,
                    display_name,
                    plan_tier,
                    ends_at,
                    team_id,
                },
            ));
        }
        Command::Resend { invitation_id } | Command::Cancel { invitation_id } => invitation_id,
        _ => return Err(ChangeError::Invalid),
    };
    let row = sqlx::query!(
        r#"SELECT state, delivery_state, delivery_id, email, plan_tier, team_id, ends_at, signup_account_id,
                  ends_at <= now() AS "expired!"
           FROM owner_invitations WHERE invitation_id=$1 FOR UPDATE"#,
        invitation_id,
    )
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(ChangeError::Missing)?;
    if row.state != "pending" || row.expired {
        return Err(ChangeError::Conflict);
    }
    let before = json!({"state":row.state, "delivery_state":row.delivery_state, "delivery_id":row.delivery_id,
                        "plan_tier":row.plan_tier, "team_id":row.team_id, "ends_at":row.ends_at,
                        "signup_verified":row.signup_account_id.is_some()});
    let (after, action) = if matches!(cmd, Command::Cancel { .. }) {
        (json!({"state":"cancelled"}), Action::Cancel)
    } else {
        if row.delivery_state == "sending" {
            return Err(ChangeError::Conflict);
        }
        if let Some(account_id) = existing_account(conn, &row.email).await?
            && Some(account_id) != row.signup_account_id
        {
            return Ok(existing(
                account_id,
                json!({"account_id":account_id}),
                Action::ExistingAccount,
            ));
        }
        let version = team_version(conn, row.team_id).await?;
        (
            json!({"state":"pending", "delivery_state":"queued", "team_version":version}),
            Action::Resend,
        )
    };
    Ok((
        Change {
            target: invitation_id,
            before,
            after,
        },
        action,
    ))
}

impl Action {
    pub(super) async fn apply(
        self,
        conn: &mut PgConnection,
        owner: Uuid,
        command_id: Uuid,
        target: Uuid,
    ) -> Result<Value, ChangeError> {
        match self {
            Self::ExistingAccount => return Ok(json!({"account_id":target})),
            Self::ExistingInvitation => {}
            Self::Create {
                email,
                display_name,
                plan_tier,
                ends_at,
                team_id,
            } => {
                sqlx::query!(
                    "UPDATE owner_invitations SET state='expired', resolved_at=now()
                      WHERE email=$1 AND state='pending' AND ends_at<=now()",
                    email,
                )
                .execute(&mut *conn)
                .await?;
                let result = sqlx::query(
                    "INSERT INTO owner_invitations(invitation_id,command_id,created_by,email,display_name,
                                                   team_id,plan_tier,ends_at,delivery_id,team_inviter_profile)
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$2,
                         CASE WHEN $6 IS NOT NULL THEN
                            (SELECT user_profile_id FROM account_user_links WHERE account_id=$3 AND is_primary)
                         END)
                     ON CONFLICT DO NOTHING",
                )
                .bind(target)
                .bind(command_id)
                .bind(owner)
                .bind(email)
                .bind(display_name)
                .bind(team_id)
                .bind(plan_tier)
                .bind(ends_at)
                .execute(conn)
                .await?;
                if result.rows_affected() != 1 {
                    return Err(ChangeError::Conflict);
                }
            }
            Self::Cancel => {
                sqlx::query!(
                    "UPDATE owner_invitations SET state='cancelled',resolved_at=now() WHERE invitation_id=$1",
                    target,
                ).execute(conn).await?;
            }
            Self::Resend => {
                sqlx::query!(
                    "UPDATE owner_invitations SET delivery_id=$2, delivery_state='queued',
                      queued_at=now(), claimed_at=NULL WHERE invitation_id=$1",
                    target,
                    command_id,
                )
                .execute(conn)
                .await?;
            }
        }
        Ok(json!({"invitation_id":target}))
    }
}

struct Pending {
    invitation_id: Uuid,
    command_id: Uuid,
    created_by: Uuid,
    created_at: DateTime<Utc>,
    display_name: String,
    team_id: Option<Uuid>,
    plan_tier: String,
    ends_at: DateTime<Utc>,
    starts_at: DateTime<Utc>,
    signup_account_id: Option<Uuid>,
    sent_at: Option<DateTime<Utc>>,
    signup_due: bool,
}

async fn pending(conn: &mut PgConnection, email: &str) -> Result<Option<Pending>, sqlx::Error> {
    sqlx::query_as!(
        Pending,
        r#"SELECT invitation_id, command_id, created_by, created_at, display_name, team_id, plan_tier,
                  ends_at, now() AS "starts_at!", signup_account_id, sent_at,
                  (signup_retry_at<=statement_timestamp()) AS "signup_due!"
           FROM owner_invitations WHERE email=$1 AND state='pending' AND ends_at>clock_timestamp()
           FOR UPDATE"#,
        email,
    ).fetch_optional(conn).await
}

async fn matches_signup(
    conn: &mut PgConnection,
    account_id: Uuid,
    email: &str,
    invitation: &Pending,
    fresh: bool,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query_scalar!(
        r#"SELECT l.account_id FROM accounts a
           JOIN account_user_links l ON l.account_id=a.id AND l.is_primary
           JOIN "User" u ON u.id=l.user_profile_id AND u.rox_user_id=l.rox_user_id AND NOT u."isAgent"
           JOIN rox_user r ON r.id=l.rox_user_id
           WHERE a.id=$1 AND a.status='active' AND a.created_at>=$3
             AND a.activated_at IS NOT NULL AND (NOT $4 OR a.activated_at=now())
             AND lower(u.email)=$2 AND lower(r.email)=$2
             AND EXISTS(SELECT FROM webauthn_credentials w WHERE w.account_id=a.id AND w.revoked_at IS NULL)
           FOR SHARE OF u, l, r"#,
        account_id, email, invitation.created_at, fresh,
    ).fetch_optional(conn).await?.is_some())
}

/// Called only after the server verified the email challenge and Passkey
/// and activated and locked the account in this transaction.
pub(crate) async fn accept_invitation(
    conn: &mut PgConnection,
    account_id: Uuid,
    verified_email: &str,
) -> Result<(), sqlx::Error> {
    let email = verified_email.trim().to_ascii_lowercase();
    let Some(invitation) = pending(conn, &email).await? else {
        return Ok(());
    };
    if invitation
        .signup_account_id
        .is_some_and(|id| id != account_id)
        || !matches_signup(conn, account_id, &email, &invitation, true).await?
    {
        return Ok(());
    }

    if invitation.sent_at.is_some() {
        return apply_signup(conn, account_id, invitation).await;
    }

    // Mail can still be in flight, its acknowledgment lost, or its worker
    // restarted. Record the verified account without granting any rights.
    sqlx::query!(
        "UPDATE owner_invitations SET signup_account_id=$2 WHERE invitation_id=$1",
        invitation.invitation_id,
        account_id,
    )
    .execute(conn)
    .await?;
    Ok(())
}

// The caller commits this as one unit. Like registration and plan commands,
// acquire the account lock before locking the invitation (and its workspace).
pub(super) async fn recover(
    conn: &mut PgConnection,
    policy: &SignupPolicy,
) -> Result<bool, sqlx::Error> {
    let candidate = sqlx::query!(
        "SELECT a.id AS account_id, i.invitation_id, i.email
         FROM owner_invitations i JOIN accounts a ON a.id=i.signup_account_id
         WHERE i.state='pending' AND i.sent_at IS NOT NULL AND i.ends_at>clock_timestamp()
           AND i.signup_retry_at<=statement_timestamp()
         ORDER BY i.signup_retry_at, i.created_at, i.invitation_id
         LIMIT 1 FOR UPDATE OF a SKIP LOCKED",
    )
    .fetch_optional(&mut *conn)
    .await?;
    let Some(candidate) = candidate else {
        return Ok(false);
    };

    let Some(invitation) = pending(conn, &candidate.email).await? else {
        return Ok(false);
    };
    if invitation.invitation_id != candidate.invitation_id
        || invitation.signup_account_id != Some(candidate.account_id)
        || invitation.sent_at.is_none()
        || !invitation.signup_due
    {
        return Ok(false);
    }

    if policy.authorize_public_email(&candidate.email).is_err()
        || !matches_signup(
            conn,
            candidate.account_id,
            &candidate.email,
            &invitation,
            false,
        )
        .await?
    {
        conflict(conn, invitation.invitation_id).await?;
    } else {
        apply_signup(conn, candidate.account_id, invitation).await?;
    }
    Ok(true)
}

async fn conflict(conn: &mut PgConnection, invitation_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE owner_invitations SET state='conflict', resolved_at=now() WHERE invitation_id=$1",
        invitation_id,
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn apply_signup(
    conn: &mut PgConnection,
    account_id: Uuid,
    invitation: Pending,
) -> Result<(), sqlx::Error> {
    if overlaps(conn, account_id, invitation.starts_at, invitation.ends_at).await? {
        return conflict(conn, invitation.invitation_id).await;
    }
    if let Some(team) = invitation.team_id {
        // Preserve the original actor even if their primary profile changes after
        // issuance. Invitations predating the snapshot use the verified account link.
        let invited_by = sqlx::query_scalar::<_, Option<String>>(
            "SELECT COALESCE(i.team_inviter_profile,
                      (SELECT user_profile_id FROM account_user_links WHERE account_id=i.created_by AND is_primary))
             FROM owner_invitations i WHERE i.invitation_id=$1",
        )
        .bind(invitation.invitation_id)
        .fetch_one(&mut *conn)
        .await?;
        let Some(invited_by) = invited_by else {
            return conflict(conn, invitation.invitation_id).await;
        };
        let mut savepoint = conn.begin().await?;
        let result = owner_membership::add_invited_member(&mut savepoint, team, account_id).await;
        let result = match result {
            Err(ChangeError::Database(error)) if owner_membership::lock_busy(&error) => Ok(None),
            result => result,
        };
        match result {
            Ok(Some(profile)) => {
                owner_membership::record_invited_member_joined(
                    &mut savepoint,
                    team,
                    &profile,
                    invitation.invitation_id,
                    &invited_by,
                )
                .await?;
                savepoint.commit().await?;
            }
            Ok(None) => {
                savepoint.rollback().await?;
                sqlx::query!(
                    "UPDATE owner_invitations
                     SET signup_account_id=$2, signup_retry_at=clock_timestamp()+interval '15 seconds'
                     WHERE invitation_id=$1",
                    invitation.invitation_id,
                    account_id
                )
                .execute(conn)
                .await?;
                return Ok(());
            }
            Err(ChangeError::Database(err)) => return Err(err),
            Err(_) => {
                savepoint.rollback().await?;
                return conflict(conn, invitation.invitation_id).await;
            }
        }
    }
    grant(
        conn,
        invitation.created_by,
        invitation.command_id,
        Grant {
            account_id,
            plan_tier: invitation.plan_tier,
            starts_at: invitation.starts_at,
            ends_at: invitation.ends_at,
        },
    )
    .await?;
    sqlx::query!(
        "INSERT INTO public_profiles(owner_kind,owner_id,display_name) VALUES ('account',$1,$2)
         ON CONFLICT (owner_kind,owner_id) DO UPDATE SET display_name=excluded.display_name,
           updated_at=now(), version=public_profiles.version+1 WHERE public_profiles.display_name IS NULL",
        account_id, invitation.display_name,
    ).execute(&mut *conn).await?;
    sqlx::query!(
        "UPDATE owner_invitations SET state='accepted', account_id=$2, resolved_at=now() WHERE invitation_id=$1",
        invitation.invitation_id, account_id,
    ).execute(conn).await?;
    Ok(())
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn verified_signup_retries_after_busy_team_billing(pool: sqlx::PgPool) {
    verified_signup_retries_after_lock_contention(&pool, true).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn verified_signup_retries_after_busy_team_owner_profile(pool: sqlx::PgPool) {
    verified_signup_retries_after_lock_contention(&pool, false).await;
}

#[cfg(test)]
async fn verified_signup_retries_after_lock_contention(pool: &sqlx::PgPool, advisory: bool) {
    use owner_membership::test::person;

    let mut setup = pool.begin().await.unwrap();
    let (owner, owner_profile) = person(&mut setup).await;
    let (account, profile) = person(&mut setup).await;
    let email = profile.strip_prefix("macro|").unwrap();
    let receipt = owner_membership::execute(
        &mut setup,
        owner,
        Uuid::now_v7(),
        &json!({"action":"create_team","account_id":owner,"name":"Studio","handle":"waitbilling"}),
    )
    .await
    .unwrap();
    let team: Uuid = serde_json::from_value(receipt["team_id"].clone()).unwrap();
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO owner_invitations(invitation_id,command_id,created_by,email,display_name,
             team_id,plan_tier,ends_at,created_at,delivery_id,delivery_state,sent_at)
         VALUES ($1,$1,$2,$3,'Candidate',$4,'premium',now()+interval '1 day',
                 now()-interval '1 minute',$1,'sent',now())",
        id,
        owner,
        email,
        team
    )
    .execute(&mut *setup)
    .await
    .unwrap();
    setup.commit().await.unwrap();

    let mut blocker = pool.begin().await.unwrap();
    if advisory {
        sqlx::query!(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
            format!("team-billing:{team}")
        )
        .execute(&mut *blocker)
        .await
        .unwrap();
    } else {
        sqlx::query(r#"SELECT id FROM "User" WHERE id=$1 FOR UPDATE"#)
            .bind(owner_profile)
            .fetch_one(&mut *blocker)
            .await
            .unwrap();
    }
    let mut signup = pool.begin().await.unwrap();
    sqlx::query!(
        "UPDATE accounts SET activated_at=now() WHERE id=$1",
        account
    )
    .execute(&mut *signup)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
         VALUES ($1,$2,$3,$3,0)",
        Uuid::now_v7(),
        account,
        account.as_bytes().as_slice()
    )
    .execute(&mut *signup)
    .await
    .unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        accept_invitation(&mut signup, account, email),
    )
    .await
    .expect("registration must not wait on team admission locks")
    .unwrap();
    signup.commit().await.unwrap();

    let policy = SignupPolicy::allow_all();
    let mut retry = pool.begin().await.unwrap();
    let queued = pending(&mut retry, email).await.unwrap().unwrap();
    assert_eq!(queued.signup_account_id, Some(account));
    assert!(!queued.signup_due);
    assert!(!recover(&mut retry, &policy).await.unwrap());
    assert!(
        sqlx::query!(
            "SELECT user_id FROM team_user WHERE team_id=$1 AND user_id=$2",
            team,
            profile
        )
        .fetch_optional(&mut *retry)
        .await
        .unwrap()
        .is_none()
    );
    retry.rollback().await.unwrap();
    blocker.rollback().await.unwrap();

    let mut retry = pool.begin().await.unwrap();
    sqlx::query!(
        "UPDATE owner_invitations SET signup_retry_at=now() WHERE invitation_id=$1",
        id
    )
    .execute(&mut *retry)
    .await
    .unwrap();
    assert!(recover(&mut retry, &policy).await.unwrap());
    let resolved = sqlx::query!(
        "SELECT state,account_id FROM owner_invitations WHERE invitation_id=$1",
        id
    )
    .fetch_one(&mut *retry)
    .await
    .unwrap();
    assert_eq!(
        (resolved.state.as_str(), resolved.account_id),
        ("accepted", Some(account))
    );
    assert!(
        sqlx::query!(
            "SELECT user_id FROM team_user WHERE team_id=$1 AND user_id=$2",
            team,
            profile
        )
        .fetch_optional(&mut *retry)
        .await
        .unwrap()
        .is_some()
    );
}
