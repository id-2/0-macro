//! Platform-owner commands against the same team, invitation and workspace records as the cabinet.

use std::{collections::HashSet, sync::Arc, time::Duration};

use entity_kind::EntityType;
use model_notifications::{InviteToTeamMetadata, InviteePlan};
use notification_core::{models::SendNotificationRequestBuilder, service::NotificationIngress};
use rox_db_client::user::handles::{HandleError, claim_handle_for_team_in_tx};
use rox_event_broker_core::Event;
use rox_user_id::{cowlike::CowLike, email::Email, handle::MailboxHandle, user_id::RoxUserIdStr};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use teams_core::{
    events::{TeamCreatedMetadata, TeamJoinMethod, TeamMemberJoinedMetadata, TeamTopicEvent},
    model::TeamRole,
};
use user_quota::storage_quota::TEAM_BASE_QUOTA_BYTES;
use uuid::Uuid;

use super::activation::{ActivationError, record_team_created_outbox_in_tx};
use super::owner_change::{Change, ChangeError};

#[cfg(test)]
pub(super) mod test;
mod workspace;

pub(crate) use workspace::read;

const TEAM_INVITE_NOTIFICATION: &str = "team.invite.notification";

pub(crate) fn lock_busy(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .as_deref()
        == Some("55P03")
}

fn lock_error(error: sqlx::Error) -> ChangeError {
    if lock_busy(&error) {
        ChangeError::Conflict
    } else {
        error.into()
    }
}

fn preview_lock_error(error: ChangeError) -> ChangeError {
    match error {
        ChangeError::Database(error) if lock_busy(&error) => ChangeError::Conflict,
        error => error,
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Member,
    Admin,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Admin => "admin",
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Command<'a> {
    CreateTeam {
        account_id: Uuid,
        name: &'a str,
        handle: &'a str,
    },
    RenameTeam {
        team_id: Uuid,
        name: &'a str,
    },
    Invite {
        team_id: Uuid,
        email: &'a str,
    },
    CancelInvite {
        team_id: Uuid,
        invite_id: Uuid,
    },
    ReviewApplication {
        team_id: Uuid,
        application_id: Uuid,
        approve: bool,
    },
    AddMember {
        team_id: Uuid,
        account_id: Uuid,
        role: Role,
    },
    SetRole {
        team_id: Uuid,
        account_id: Uuid,
        role: Role,
    },
    TransferOwnership {
        team_id: Uuid,
        account_id: Uuid,
    },
    RemoveMember {
        team_id: Uuid,
        account_id: Uuid,
        subject: Option<Uuid>,
    },
    ArchiveTeam {
        team_id: Uuid,
    },
}

struct Team {
    name: String,
    owner_id: String,
    owner_account_id: Uuid,
    version: i64,
    membership_conflict: bool,
}

pub(crate) async fn lock_billing(
    conn: &mut PgConnection,
    team_id: Uuid,
) -> Result<(), sqlx::Error> {
    // Same transaction-scoped lock as TeamService (including subscription
    // reconciliation and legacy subscription linking). Take it before team.
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        format!("team-billing:{team_id}")
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn try_member_admission(conn: &mut PgConnection, user: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtextextended('member-admission:' || $1, 0)) AS "locked!""#,
        user
    ).fetch_one(conn).await
}

pub(crate) async fn require_local_seats(
    conn: &mut PgConnection,
    team_id: Uuid,
) -> Result<(), ChangeError> {
    // Match the teams repository's owner customer lookup. An unbound team
    // with an owner customer may need the legacy live subscription backfill.
    // The owner transaction cannot make that determination or change billing.
    let coordinated_billing_required = sqlx::query_scalar!(
        r#"SELECT (t.enterprise OR t.paying OR t.subscription_id IS NOT NULL
                   OR u."stripeCustomerId" IS NOT NULL) AS "required!"
           FROM team t JOIN "User" u ON u.id=t.owner_id WHERE t.id=$1 FOR SHARE OF u NOWAIT"#,
        team_id
    )
    .fetch_one(conn)
    .await?;
    if coordinated_billing_required {
        return Err(ChangeError::Conflict);
    }
    Ok(())
}

async fn lock_team(
    conn: &mut PgConnection,
    team_id: Uuid,
    explicit_removal: bool,
) -> Result<Team, ChangeError> {
    // Take the parent first, like cabinet mutations. Read the owner and seat
    // version in a fresh snapshot after any competing transfer has committed.
    let owner_id = sqlx::query_scalar!("SELECT owner_id FROM team WHERE id=$1 FOR UPDATE", team_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(ChangeError::Missing)?;
    load_locked_team(conn, team_id, owner_id, explicit_removal)
        .await
        .map_err(preview_lock_error)
}

async fn load_locked_team(
    conn: &mut PgConnection,
    team_id: Uuid,
    owner_id: String,
    explicit_removal: bool,
) -> Result<Team, ChangeError> {
    let team = sqlx::query!(
        r#"SELECT s.name AS "name!", s.version AS "version!", s.owner_account_id AS "account_id!",
                  s.membership_conflict AS "membership_conflict!"
           FROM owner_workspace_state s
           JOIN team_user m ON m.team_id=s.id AND m.user_id=$2 AND m.team_role='owner'
           JOIN account_user_links l ON l.user_profile_id=m.user_id AND l.account_id=s.owner_account_id
           WHERE s.id=$1 AND s.archived_at IS NULL AND ($3 OR NOT s.membership_conflict)
           FOR UPDATE OF m,l NOWAIT"#,
        team_id,
        owner_id,
        explicit_removal
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ChangeError::Conflict)?;
    Ok(Team {
        name: team.name,
        owner_id,
        owner_account_id: team.account_id,
        version: team.version,
        membership_conflict: team.membership_conflict,
    })
}

pub(crate) async fn validate_invited_team(
    conn: &mut PgConnection,
    team_id: Uuid,
) -> Result<(), ChangeError> {
    if !try_invited_team(conn, team_id)
        .await
        .map_err(preview_lock_error)?
    {
        return Err(ChangeError::Conflict);
    }
    Ok(())
}

struct Profile {
    id: String,
    subject: Uuid,
    version: i64,
    occupied: bool,
    admission_pending: bool,
}

// Grants require the registered person's primary profile. Conflicts are account-wide:
// a secondary profile never gives its holder another team slot.
async fn profile(
    conn: &mut PgConnection,
    account: Uuid,
    require_free: bool,
) -> Result<Profile, ChangeError> {
    // Signup or recovery may already hold this account and be waiting for
    // the team. Do not wait on it after acquiring the billing and team locks.
    let row = sqlx::query!(
        r#"SELECT a.status, u.id, u.rox_user_id AS "subject!" FROM accounts a
           JOIN account_user_links l ON l.account_id=a.id AND l.is_primary
           JOIN "User" u ON u.id=l.user_profile_id AND NOT u."isAgent" AND u.rox_user_id=l.rox_user_id
           WHERE a.id=$1 FOR UPDATE OF a,l,u NOWAIT"#,
        account
    ).fetch_optional(&mut *conn).await?.ok_or(ChangeError::Missing)?;
    if row.status != "active" {
        return Err(ChangeError::Forbidden);
    }
    let state = sqlx::query!(
        r#"SELECT EXISTS (SELECT 1 FROM account_user_links l JOIN team_user m ON m.user_id=l.user_profile_id
                          WHERE l.account_id=$1) AS "occupied!",
                  EXISTS (SELECT 1 FROM account_user_links l JOIN team_user m ON m.user_id=l.user_profile_id
                          WHERE l.account_id=$1 AND m.admission_id IS NOT NULL) AS "admission_pending!",
                  COALESCE((SELECT COALESCE(ended_version,version) FROM owner_team_membership_history
                            WHERE account_id=$1 ORDER BY version DESC LIMIT 1),0) AS "version!""#,
        account
    ).fetch_one(conn).await?;
    if require_free && state.occupied {
        return Err(ChangeError::Conflict);
    }
    Ok(Profile {
        id: row.id,
        subject: row.subject,
        version: state.version,
        occupied: state.occupied,
        admission_pending: state.admission_pending,
    })
}

async fn insert_member(
    conn: &mut PgConnection,
    team_id: Uuid,
    user: &str,
    role: &str,
) -> Result<(), ChangeError> {
    if !try_member_admission(conn, user).await? {
        return Err(ChangeError::Conflict);
    }
    sqlx::query!(
        "INSERT INTO team_user(team_id,user_id,team_role) VALUES ($1,$2,$3::text::team_role)",
        team_id,
        user,
        role
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "INSERT INTO comms_channel_participants(channel_id,user_id,role)
         SELECT id,$2,'member'::comms_participant_role FROM comms_channels WHERE team_id=$1 AND auto_join_team
         ON CONFLICT (channel_id,user_id) DO UPDATE SET joined_at=now(),left_at=NULL,role=EXCLUDED.role
         WHERE comms_channel_participants.left_at IS NOT NULL",
        team_id, user
    ).execute(&mut *conn).await?;
    sqlx::query!(
        r#"DELETE FROM team_invite i USING "User" u
           WHERE i.team_id=$1 AND u.id=$2 AND lower(i.email)=lower(u.email)"#,
        team_id,
        user
    )
    .execute(&mut *conn)
    .await?;
    sync_seats(conn, team_id).await
}

async fn sync_seats(conn: &mut PgConnection, team: Uuid) -> Result<(), ChangeError> {
    sqlx::query!(
        "UPDATE team SET seat_count=(SELECT count(*) FROM team_user WHERE team_id=$1) WHERE id=$1",
        team
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn try_invited_team(conn: &mut PgConnection, team_id: Uuid) -> Result<bool, ChangeError> {
    // Registration holds the account, and a directory command may hold an
    // invite that registration needs. Do not wait on admission's billing lock.
    let locked = sqlx::query_scalar!(
        r#"SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0)) AS "locked!""#,
        format!("team-billing:{team_id}")
    )
    .fetch_one(&mut *conn)
    .await?;
    if !locked {
        return Ok(false);
    }
    let owner = match sqlx::query_scalar!(
        "SELECT owner_id FROM team WHERE id=$1 FOR UPDATE NOWAIT",
        team_id
    )
    .fetch_optional(&mut *conn)
    .await
    {
        Ok(Some(owner)) => owner,
        Ok(None) => return Err(ChangeError::Missing),
        Err(error) if lock_busy(&error) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    load_locked_team(conn, team_id, owner, false).await?;
    require_local_seats(conn, team_id).await?;
    Ok(true)
}

/// Returns the new member's profile, or None when signup must be retried.
pub(crate) async fn add_invited_member(
    conn: &mut PgConnection,
    team_id: Uuid,
    account_id: Uuid,
) -> Result<Option<String>, ChangeError> {
    if !try_invited_team(conn, team_id).await? {
        return Ok(None);
    }
    let member = profile(conn, account_id, false).await?;
    if member.admission_pending || !try_member_admission(conn, &member.id).await? {
        return Ok(None);
    }
    if member.occupied {
        return Err(ChangeError::Conflict);
    }
    insert_member(conn, team_id, &member.id, "member").await?;
    Ok(Some(member.id))
}

pub(crate) async fn record_invited_member_joined(
    conn: &mut PgConnection,
    team_id: Uuid,
    member: &str,
    invitation_id: Uuid,
    invited_by: &str,
) -> Result<(), sqlx::Error> {
    let teammate_profiles = sqlx::query_scalar::<_, String>(
        "SELECT user_id FROM team_user WHERE team_id=$1 AND user_id<>$2",
    )
    .bind(team_id)
    .bind(member)
    .fetch_all(&mut *conn)
    .await?;
    let member_id = event_user(member)?;
    let mut teammate_ids = teammate_profiles
        .iter()
        .map(|user| event_user(user))
        .collect::<Result<Vec<_>, _>>()?;
    teammate_ids.retain(|teammate| teammate != &member_id);
    teammate_ids.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));
    teammate_ids.dedup();
    let event = TeamTopicEvent::MemberJoined(TeamMemberJoinedMetadata {
        team_id,
        member_id,
        teammate_ids,
        role: TeamRole::Member,
        join_method: TeamJoinMethod::InviteAccepted {
            invite_id: invitation_id,
            invited_by: event_user(invited_by)?,
        },
    });
    record_team_event(conn, team_id, event).await
}

fn event_user(user: &str) -> Result<RoxUserIdStr<'static>, sqlx::Error> {
    RoxUserIdStr::parse_from_str(user)
        .map(|user| user.into_owned())
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

async fn record_team_event(
    conn: &mut PgConnection,
    team_id: Uuid,
    event: TeamTopicEvent,
) -> Result<(), sqlx::Error> {
    let event = Event::new(event);
    sqlx::query("INSERT INTO owner_team_event_outbox (id, team_id, payload) VALUES ($1,$2,$3)")
        .bind(event.event_id)
        .bind(team_id)
        .bind(sqlx::types::Json(event))
        .execute(conn)
        .await?;
    Ok(())
}

fn name(value: &str) -> Result<&str, ChangeError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 80 || value.chars().any(char::is_control) {
        return Err(ChangeError::Invalid);
    }
    Ok(value)
}

// Values in an effect can contain internal profile keys or addresses. Only the
// separate, public Change goes into the preview hash, audit and confirmation.
enum Effect {
    Create {
        owner: String,
        handle: MailboxHandle,
        name: String,
    },
    Rename(String),
    Invite {
        email: String,
        existing: Option<Uuid>,
    },
    Cancel(Uuid),
    Review {
        application: Uuid,
        approved_profile: Option<String>,
    },
    Add(String, Role),
    SetRole(String, Role),
    Transfer {
        previous: String,
        next: String,
    },
    Remove {
        account: Uuid,
        profile: String,
        withdraw_contribution: bool,
    },
    Archive,
}

pub(crate) struct Prepared {
    target: Uuid,
    effect: Effect,
}

pub(crate) async fn prepare(
    conn: &mut PgConnection,
    input: &Value,
) -> Result<(Change, Prepared), ChangeError> {
    use Command::*;
    let command = Command::deserialize(input).map_err(|_| ChangeError::Invalid)?;
    let action = &input["action"];
    let team_id = match command {
        CreateTeam {
            account_id,
            name: raw_name,
            handle,
        } => {
            let name = name(raw_name)?;
            let handle =
                MailboxHandle::parse_normalized(handle).map_err(|_| ChangeError::Invalid)?;
            let owner = profile(conn, account_id, true)
                .await
                .map_err(preview_lock_error)?;
            let unavailable = sqlx::query_scalar!(
                r#"SELECT EXISTS (SELECT 1 FROM handles WHERE normalized=$1 AND
                        (state<>'reserved' OR expires_at>now())
                    UNION ALL SELECT 1 FROM rox_user WHERE lower(username)=$1) AS "taken!""#,
                handle.as_str()
            )
            .fetch_one(conn)
            .await?;
            if unavailable {
                return Err(ChangeError::Conflict);
            }
            return Ok((
                Change {
                    target: account_id,
                    before: json!({"action":action,"account_id":account_id,"subject":owner.subject,"membership_version":owner.version,"team_id":null}),
                    after: json!({"action":action,"owner_account_id":account_id,"name":name,"handle":handle.as_str(),"quota_bytes":TEAM_BASE_QUOTA_BYTES}),
                },
                Prepared {
                    target: account_id,
                    effect: Effect::Create {
                        owner: owner.id,
                        handle,
                        name: name.to_owned(),
                    },
                },
            ));
        }
        RenameTeam { team_id, .. }
        | Invite { team_id, .. }
        | CancelInvite { team_id, .. }
        | ReviewApplication { team_id, .. }
        | AddMember { team_id, .. }
        | SetRole { team_id, .. }
        | TransferOwnership { team_id, .. }
        | RemoveMember { team_id, .. }
        | ArchiveTeam { team_id } => team_id,
    };
    let seat_change = matches!(
        command,
        AddMember { .. }
            | ReviewApplication { approve: true, .. }
            | RemoveMember { .. }
            | TransferOwnership { .. }
            | ArchiveTeam { .. }
    );
    if seat_change || matches!(command, Invite { .. }) {
        lock_billing(conn, team_id).await?;
    }
    let explicit_removal = matches!(
        command,
        RemoveMember {
            subject: Some(_),
            ..
        }
    );
    let team = lock_team(conn, team_id, explicit_removal).await?;
    if seat_change {
        require_local_seats(conn, team_id)
            .await
            .map_err(preview_lock_error)?;
    }
    let mut before = json!({"action":action,"team_id":team_id,"name":team.name,"version":team.version,"owner_account_id":team.owner_account_id});
    let mut after = json!({"action":action,"team_id":team_id});
    let effect = match command {
        CreateTeam { .. } => unreachable!(),
        RenameTeam { name: raw_name, .. } => {
            let new_name = name(raw_name)?;
            if new_name == team.name {
                return Err(ChangeError::Conflict);
            }
            after["name"] = json!(new_name);
            Effect::Rename(new_name.to_owned())
        }
        Invite { email, .. } => {
            if sqlx::query_scalar!(
                r#"SELECT (NOT enterprise AND NOT paying AND subscription_id IS NOT NULL)
                          AS "lapsed!" FROM team WHERE id=$1"#,
                team_id
            )
            .fetch_one(&mut *conn)
            .await?
            {
                return Err(ChangeError::Conflict);
            }
            let email = email.trim().to_ascii_lowercase();
            if email.len() > 254 {
                return Err(ChangeError::Invalid);
            }
            Email::parse_from_str(&email).map_err(|_| ChangeError::Invalid)?;
            let occupied = sqlx::query_scalar!(
                r#"SELECT EXISTS (
                    SELECT 1 FROM "User" u JOIN team_user m ON m.user_id=u.id WHERE lower(u.email)=$1
                    UNION ALL SELECT 1 FROM "User" u JOIN account_user_links l ON l.user_profile_id=u.id
                    JOIN owner_team_membership_history h ON h.account_id=l.account_id AND h.valid_until IS NULL
                    WHERE lower(u.email)=$1) AS "occupied!""#,
                email
            ).fetch_one(&mut *conn).await?;
            if occupied {
                return Err(ChangeError::Conflict);
            }
            let existing = sqlx::query_scalar!(
                "SELECT id FROM team_invite WHERE team_id=$1 AND lower(email)=$2 ORDER BY id LIMIT 1 FOR UPDATE",
                team_id, email
            ).fetch_optional(&mut *conn).await?;
            if existing.is_none() && sqlx::query_scalar!(
                r#"SELECT count(*) >= 50 AS "limited!" FROM team_invite WHERE team_id=$1 AND created_at>now()-interval '1 day'"#,
                team_id
            ).fetch_one(conn).await? {
                return Err(ChangeError::Conflict);
            }
            before["invite_id"] = json!(existing);
            after["status"] = json!(if existing.is_some() {
                "already_invited"
            } else {
                "invited"
            });
            Effect::Invite { email, existing }
        }
        CancelInvite { invite_id, .. } => {
            sqlx::query_scalar!(
                "SELECT id FROM team_invite WHERE team_id=$1 AND id=$2 FOR UPDATE",
                team_id,
                invite_id
            )
            .fetch_optional(conn)
            .await?
            .ok_or(ChangeError::Missing)?;
            before["invite_id"] = json!(invite_id);
            after["status"] = json!("cancelled");
            Effect::Cancel(invite_id)
        }
        ReviewApplication {
            application_id,
            approve,
            ..
        } => {
            let application = sqlx::query!(
                "SELECT status,account_id FROM team_join_applications WHERE team_id=$1 AND id=$2 FOR UPDATE",
                team_id,application_id
            ).fetch_optional(&mut *conn).await?.ok_or(ChangeError::Missing)?;
            if application.status != "pending" {
                return Err(ChangeError::Conflict);
            }
            before["application_id"] = json!(application_id);
            before["account_id"] = json!(application.account_id);
            before["status"] = json!(application.status);
            after["status"] = json!(if approve { "approved" } else { "rejected" });
            let approved_profile = if approve {
                let member = profile(conn, application.account_id, true)
                    .await
                    .map_err(preview_lock_error)?;
                before["subject"] = json!(member.subject);
                before["membership_version"] = json!(member.version);
                after["role"] = json!("member");
                Some(member.id)
            } else {
                None
            };
            Effect::Review {
                application: application_id,
                approved_profile,
            }
        }
        AddMember {
            account_id, role, ..
        } => {
            let member = profile(conn, account_id, true)
                .await
                .map_err(preview_lock_error)?;
            before["account_id"] = json!(account_id);
            before["subject"] = json!(member.subject);
            before["membership_version"] = json!(member.version);
            after["role"] = json!(role);
            Effect::Add(member.id, role)
        }
        SetRole { account_id, .. }
        | TransferOwnership { account_id, .. }
        | RemoveMember { account_id, .. } => {
            let subject = match command {
                RemoveMember { subject, .. } => subject,
                _ => None,
            };
            let member = sqlx::query!(
                r#"SELECT m.user_id, m.team_role::text AS "role!",a.status, u."isAgent" AS agent,
                          l.rox_user_id AS subject, m.admission_id,
                          (u."stripeCustomerId" IS NOT NULL) AS "has_stripe_customer!",
                          EXISTS(SELECT 1 FROM team_agents t WHERE t.user_id=m.user_id AND t.team_id=m.team_id)
                              AS "teammate!",
                          (u.rox_user_id IS NOT NULL AND u.rox_user_id IS NOT DISTINCT FROM l.rox_user_id) AS "linked!"
                   FROM account_user_links l JOIN team_user m ON m.user_id=l.user_profile_id
                   JOIN accounts a ON a.id=l.account_id JOIN "User" u ON u.id=m.user_id
                   WHERE m.team_id=$1 AND l.account_id=$2 AND ($3::uuid IS NULL OR l.rox_user_id=$3)
                   FOR UPDATE OF m,l,a,u NOWAIT"#,
                team_id,
                account_id,
                subject
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(lock_error)?
            .ok_or(ChangeError::Missing)?;
            if member.user_id == team.owner_id || member.role == "owner" {
                return Err(ChangeError::Conflict);
            }
            before["account_id"] = json!(account_id);
            before["role"] = json!(member.role);
            before["admission_pending"] = json!(member.admission_id.is_some());
            if !try_member_admission(conn, &member.user_id).await? {
                return Err(ChangeError::Conflict);
            }
            match command {
                RemoveMember { .. } => {
                    // Agent teammates must go through their credential and
                    // runtime cleanup, rather than losing only the seat.
                    if member.teammate || (subject.is_some() && !member.linked) {
                        return Err(ChangeError::Conflict);
                    }
                    // Storage contributions belong to the account, not to an
                    // alias. Preserve them if a different seat still remains here.
                    let withdraw_contribution = !sqlx::query_scalar!(
                        r#"SELECT EXISTS(SELECT 1 FROM account_user_links l
                             JOIN team_user m ON m.user_id=l.user_profile_id
                             WHERE m.team_id=$1 AND l.account_id=$2 AND m.user_id<>$3) AS "remains!""#,
                        team_id, account_id, member.user_id
                    ).fetch_one(&mut *conn).await?;
                    before["subject"] = json!(member.subject);
                    before["membership_conflict"] = json!(team.membership_conflict);
                    workspace::departure(
                        conn,
                        team_id,
                        Some((account_id, &member.user_id, withdraw_contribution)),
                        &mut before,
                        &mut after,
                    )
                    .await?;
                    after["role"] = Value::Null;
                    Effect::Remove {
                        account: account_id,
                        profile: member.user_id,
                        withdraw_contribution,
                    }
                }
                _ if member.status != "active" || member.agent || !member.linked => {
                    return Err(ChangeError::Forbidden);
                }
                SetRole { role, .. } => {
                    if member.admission_id.is_some() || member.role == role.as_str() {
                        return Err(ChangeError::Conflict);
                    }
                    after["role"] = json!(role);
                    Effect::SetRole(member.user_id, role)
                }
                TransferOwnership { .. } => {
                    if member.admission_id.is_some() || member.has_stripe_customer {
                        return Err(ChangeError::Conflict);
                    }
                    after["owner_account_id"] = json!(account_id);
                    after["previous_owner_role"] = json!("admin");
                    Effect::Transfer {
                        previous: team.owner_id,
                        next: member.user_id,
                    }
                }
                _ => unreachable!(),
            }
        }
        ArchiveTeam { .. } => {
            // Reservation creation locks this same team. Conversion swaps one
            // reservation for one runtime in a transaction, so read both together.
            let has_computers = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM hosted_runtime WHERE team_id=$1
                     UNION ALL SELECT 1 FROM computer_reservation WHERE team_id=$1)",
            )
            .bind(team_id)
            .fetch_one(&mut *conn)
            .await?;
            if has_computers {
                return Err(ChangeError::Conflict);
            }
            let pending = sqlx::query_scalar!(
                "SELECT user_id FROM team_user WHERE team_id=$1 AND admission_id IS NOT NULL",
                team_id
            )
            .fetch_all(&mut *conn)
            .await?;
            for user in &pending {
                if !try_member_admission(conn, user).await? {
                    return Err(ChangeError::Conflict);
                }
            }
            before["pending_admissions"] = json!(pending.len());
            workspace::departure(conn, team_id, None, &mut before, &mut after).await?;
            before["archived"] = json!(false);
            after["archived"] = json!(true);
            Effect::Archive
        }
    };
    Ok((
        Change {
            target: team_id,
            before,
            after,
        },
        Prepared {
            target: team_id,
            effect,
        },
    ))
}

#[cfg(test)]
pub(crate) async fn preview(conn: &mut PgConnection, input: &Value) -> Result<Change, ChangeError> {
    prepare(conn, input).await.map(|(change, _)| change)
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
        let team_id = self.target;
        let mut receipt = json!({"team_id":team_id,"command_id":command_id});
        match self.effect {
            Effect::Create {
                owner: user,
                name,
                handle,
            } => {
                let id = Uuid::now_v7();
                let slug = sqlx::query_scalar!(
                    "INSERT INTO team(id,name,owner_id,slug) VALUES ($1,$2,$3,
                     COALESCE(NULLIF(rtrim(left(trim(both '_' from regexp_replace(upper($4::text),'[^A-Z]+','_','g')),20),'_'),''),'ROX'))
                     RETURNING slug",
                    id, name, user, handle.as_str()
                ).fetch_one(&mut *conn).await?;
                insert_member(conn, id, &user, "owner").await?;
                claim_handle_for_team_in_tx(conn, id, &handle)
                    .await
                    .map_err(|error| match error {
                        HandleError::Database(error) => ChangeError::Database(error),
                        _ => ChangeError::Conflict,
                    })?;
                sqlx::query!(
                "INSERT INTO public_profiles(owner_kind,owner_id,display_name,dm_policy) VALUES ('team',$1,$2,'nobody')",
                id,name
            ).execute(&mut *conn).await?;
                sqlx::query!(
                "INSERT INTO storage_accounts(owner_kind,owner_id,quota_bytes) VALUES ('team',$1,$2)",
                id,TEAM_BASE_QUOTA_BYTES
            ).execute(&mut *conn).await?;
                record_team_created_outbox_in_tx(conn, id, handle.as_str(), self.target)
                    .await
                    .map_err(|error| match error {
                        ActivationError::Database(error) => ChangeError::Database(error),
                        _ => ChangeError::Conflict,
                    })?;
                record_team_event(
                    conn,
                    id,
                    TeamTopicEvent::Created(TeamCreatedMetadata {
                        team_id: id,
                        name,
                        slug,
                        owner: event_user(&user)?,
                        enterprise: false,
                        paid: false,
                        auto_join_domain: None,
                    }),
                )
                .await?;
                receipt["team_id"] = json!(id);
            }
            Effect::Rename(name) => {
                sqlx::query!(
                    "UPDATE team SET name=$2,workspace_version=workspace_version+1 WHERE id=$1",
                    team_id,
                    name
                )
                .execute(&mut *conn)
                .await?;
                sqlx::query!(
                "UPDATE public_profiles SET display_name=$2,version=version+1,updated_at=now() WHERE owner_kind='team' AND owner_id=$1",
                team_id,name
            ).execute(conn).await?;
            }
            Effect::Invite { email, existing } => {
                let id = if let Some(id) = existing {
                    id
                } else {
                    let inviter = profile(conn, owner, false).await?;
                    let id = Uuid::now_v7();
                    sqlx::query!(
                        "INSERT INTO team_invite(id,team_id,email,invited_by) VALUES ($1,$2,$3,$4)",
                        id,
                        team_id,
                        email,
                        inviter.id
                    )
                    .execute(&mut *conn)
                    .await?;
                    sqlx::query!(
                    "INSERT INTO domain_outbox(id,event_type,event_version,aggregate_id,payload)
                     VALUES ($1,$2,1,$3,'{}')",
                    id, TEAM_INVITE_NOTIFICATION, team_id
                )
                    .execute(conn)
                    .await?;
                    id
                };
                receipt["invite_id"] = json!(id);
            }
            Effect::Cancel(id) => {
                let deleted = sqlx::query!(
                    "DELETE FROM team_invite WHERE id=$1 AND team_id=$2",
                    id,
                    team_id
                )
                .execute(conn)
                .await?;
                if deleted.rows_affected() != 1 {
                    return Err(ChangeError::Conflict);
                }
                receipt["invite_id"] = json!(id);
            }
            Effect::Review {
                application,
                approved_profile,
            } => {
                let status = if let Some(user) = approved_profile {
                    insert_member(conn, team_id, &user, "member").await?;
                    "approved"
                } else {
                    "rejected"
                };
                sqlx::query!(
                "UPDATE team_join_applications SET status=$3, reviewed_by=$4, reviewed_at=clock_timestamp() WHERE team_id=$1 AND id=$2",
                team_id,application,status,owner
            ).execute(conn).await?;
                receipt["application_id"] = json!(application);
            }
            Effect::Add(user, role) => insert_member(conn, team_id, &user, role.as_str()).await?,
            Effect::SetRole(user, role) => {
                let changed = sqlx::query!(
                    "UPDATE team_user SET team_role=$3::text::team_role
                 WHERE team_id=$1 AND user_id=$2 AND team_role<>'owner'",
                    team_id,
                    user,
                    role.as_str()
                )
                .execute(conn)
                .await?;
                if changed.rows_affected() != 1 {
                    return Err(ChangeError::Conflict);
                }
            }
            Effect::Transfer { previous, next } => {
                let changed = sqlx::query!(
                "UPDATE team_user SET team_role=CASE WHEN user_id=$2 THEN 'owner'::team_role ELSE 'admin'::team_role END
                 WHERE team_id=$1 AND ((user_id=$2 AND team_role<>'owner') OR (user_id=$3 AND team_role='owner'))",
                team_id, next, previous
            ).execute(&mut *conn).await?;
                if changed.rows_affected() != 2 {
                    return Err(ChangeError::Conflict);
                }
                sqlx::query!("UPDATE team SET owner_id=$2 WHERE id=$1", team_id, next)
                    .execute(conn)
                    .await?;
            }
            Effect::Remove {
                account,
                profile,
                withdraw_contribution,
            } => {
                workspace::revoke(
                    conn,
                    team_id,
                    Some((account, &profile, withdraw_contribution)),
                )
                .await?;
                sync_seats(conn, team_id).await?;
            }
            Effect::Archive => workspace::archive(conn, team_id, owner).await?,
        }
        Ok(receipt)
    }
}

struct InviteMail {
    team_id: Uuid,
    team_name: String,
    email: String,
    invited_by: String,
    inviter_name: Option<String>,
    premium: bool,
    is_agent: bool,
}

async fn publish_invitation(
    db: &PgPool,
    invite_id: Uuid,
    send: impl AsyncFnOnce(InviteMail) -> bool,
) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let Some(team_id) = sqlx::query_scalar!(
        "SELECT aggregate_id FROM domain_outbox
         WHERE id=$1 AND event_type=$2 AND published_at IS NULL AND available_at<=now()
         FOR UPDATE SKIP LOCKED",
        invite_id,
        TEAM_INVITE_NOTIFICATION
    )
    .fetch_optional(&mut *tx)
    .await?
    else {
        return Ok(());
    };

    // Lock in the same team -> invite order as cancellation/archive. Keep
    // both locks through the bounded queue handoff, not through email delivery.
    let team = sqlx::query!(
        r#"SELECT (archived_at IS NULL) AS "active!",
                  (NOT enterprise AND NOT paying AND subscription_id IS NOT NULL) AS "lapsed!"
           FROM team WHERE id=$1 FOR SHARE"#,
        team_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    let mail = if team.as_ref().is_some_and(|team| team.active) {
        sqlx::query_as!(
            InviteMail,
            r#"SELECT i.team_id, t.name AS team_name, i.email, i.invited_by,
               NULLIF(concat_ws(' ',NULLIF(p.first_name,'N/A'),NULLIF(p.last_name,'N/A')), '') AS "inviter_name?",
               (t.enterprise OR (t.paying AND t.subscription_id IS NOT NULL)) AS "premium!", i.is_agent
               FROM team_invite i JOIN team t ON t.id=i.team_id
               LEFT JOIN "User" u ON i.invited_by=u.id
               LEFT JOIN rox_user_info p ON p.rox_user_id=u.rox_user_id
               WHERE i.id=$1 AND i.team_id=$2 FOR UPDATE OF i"#,
            invite_id, team_id
        ).fetch_optional(&mut *tx).await?
    } else {
        None
    };
    if let Some(mail) = mail {
        if team.is_some_and(|team| team.lapsed) || !send(mail).await {
            sqlx::query!(
                "UPDATE domain_outbox SET available_at=now()+interval '1 minute' WHERE id=$1",
                invite_id
            )
            .execute(&mut *tx)
            .await?;
            return tx.commit().await;
        }
        sqlx::query!(
            "UPDATE team_invite SET last_sent_at=now() WHERE id=$1",
            invite_id
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE domain_outbox SET published_at=now() WHERE id=$1",
        invite_id
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

pub(crate) async fn deliver_team_invitations<S: NotificationIngress>(db: PgPool, ingress: Arc<S>) {
    let mut ticks = tokio::time::interval(Duration::from_secs(2));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        let batch = match sqlx::query_scalar!(
            "SELECT id FROM domain_outbox
             WHERE event_type=$1 AND published_at IS NULL AND available_at<=now()
             ORDER BY available_at,id LIMIT 16",
            TEAM_INVITE_NOTIFICATION
        )
        .fetch_all(&db)
        .await
        {
            Ok(batch) => batch,
            Err(error) => {
                tracing::error!(?error, "could not load owner team invitations");
                continue;
            }
        };
        let db = &db;
        let ingress = &ingress;
        futures::future::join_all(batch.into_iter().map(|invite_id| async move {
            if let Err(error) = publish_invitation(db, invite_id, async |mail| {
                let (Ok(recipient), Ok(sender)) = (
                    RoxUserIdStr::try_from_email(&mail.email),
                    RoxUserIdStr::parse_from_str(&mail.invited_by),
                ) else {
                    tracing::warn!(%invite_id, "invalid owner team invitation parties");
                    return false;
                };
                let request = SendNotificationRequestBuilder {
                    notification_entity: EntityType::Team.with_entity_string(invite_id.to_string()),
                    secondary_notification_entity: None,
                    sender_id: Some(sender.clone()),
                    notification: InviteToTeamMetadata {
                        team_id: mail.team_id,
                        team_invite_id: invite_id,
                        invited_by: sender.into_owned(),
                        team_name: mail.team_name,
                        role: None,
                        sender_profile_picture_url: None,
                        invitee_plan: if mail.premium {
                            InviteePlan::Premium
                        } else {
                            InviteePlan::Free
                        },
                        reminder: false,
                        is_agent: mail.is_agent,
                        inviter_name: mail.inviter_name,
                    },
                    recipient_ids: HashSet::from([recipient]),
                }
                .into_request_with_id(invite_id)
                .with_email()
                .with_conn_gateway();
                // Stable notification id makes queue retrials idempotent.
                if matches!(
                    tokio::time::timeout(
                        Duration::from_secs(5),
                        ingress.send_notification(request)
                    )
                    .await,
                    Ok(Ok(_))
                ) {
                    true
                } else {
                    tracing::warn!(%invite_id, "could not hand off owner team invitation");
                    false
                }
            })
            .await
            {
                tracing::error!(?error, %invite_id, "could not publish owner team invitation");
            }
        }))
        .await;
    }
}
