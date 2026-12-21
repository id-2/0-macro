//! Queries for a team's shareable invite link (legacy + unified v2).

use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use sqlx::PgPool;
use uuid::Uuid;

use crate::pg_invite_link_v2::PgInviteLinkV2Store;
use teams_core::{
    model::{TeamError, TeamInviteLinkTeam, TeamInviteLinkToken},
    team_service::invite_link_v2::{InviteLinkV2Keyring, MintedInviteLinkV2},
};

pub(super) async fn get_team_invite_link(
    pool: &PgPool,
    team_id: &uuid::Uuid,
) -> Result<Option<TeamInviteLinkToken>, TeamError> {
    let token = sqlx::query_scalar!(
        r#"
        SELECT token
        FROM team_invite_link
        WHERE team_id = $1
        "#,
        team_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(super::team_error)?;

    Ok(token.map(TeamInviteLinkToken::from_uuid))
}

#[allow(
    clippy::disallowed_methods,
    reason = "runtime query for additive team_invite_links_v2 and account_user_links tables"
)]
pub(super) async fn set_team_invite_link(
    pool: &PgPool,
    keyring: &InviteLinkV2Keyring,
    team_id: &uuid::Uuid,
    token: &TeamInviteLinkToken,
    created_by: &RoxUserIdStr<'_>,
) -> Result<(), TeamError> {
    let mut tx = pool.begin().await.map_err(super::team_error)?;

    sqlx::query!(
        r#"
        INSERT INTO team_invite_link (team_id, token, created_by)
        VALUES ($1, $2, $3)
        ON CONFLICT (team_id) DO UPDATE
        SET token = EXCLUDED.token,
            created_by = EXCLUDED.created_by,
            created_at = now()
        "#,
        team_id,
        token.as_uuid(),
        created_by.as_ref(),
    )
    .execute(&mut *tx)
    .await
    .map_err(super::team_error)?;

    let creator_account_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM account_user_links WHERE user_profile_id = $1 LIMIT 1",
    )
    .bind(created_by.as_ref())
    .fetch_optional(&mut *tx)
    .await
    .map_err(super::team_error)?;
    let creator_uuid = creator_account_id
        .unwrap_or_else(|| Uuid::new_v5(&Uuid::NAMESPACE_OID, created_by.as_ref().as_bytes()));

    PgInviteLinkV2Store::mint_or_rotate_in_tx(&mut tx, keyring, *team_id, creator_uuid, None, None)
        .await
        .map_err(super::team_error)?;

    tx.commit().await.map_err(super::team_error)?;
    Ok(())
}

#[allow(
    clippy::disallowed_methods,
    reason = "unified revocation across additive team_invite_links_v2 and legacy team_invite_link"
)]
pub(super) async fn delete_team_invite_link(
    pool: &PgPool,
    team_id: &uuid::Uuid,
) -> Result<(), TeamError> {
    let mut tx = pool.begin().await.map_err(super::team_error)?;

    // Unified revocation: invalidate active v2 links and delete the legacy row atomically.
    sqlx::query(
        r#"
        UPDATE team_invite_links_v2
        SET revoked_at = NOW()
        WHERE team_id = $1 AND revoked_at IS NULL
        "#,
    )
    .bind(team_id)
    .execute(&mut *tx)
    .await
    .map_err(super::team_error)?;

    sqlx::query!(
        r#"
        DELETE FROM team_invite_link
        WHERE team_id = $1
        "#,
        team_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(super::team_error)?;

    tx.commit().await.map_err(super::team_error)?;
    Ok(())
}

pub(super) async fn get_team_invite_link_v2(
    pool: &PgPool,
    keyring: &InviteLinkV2Keyring,
    team_id: &uuid::Uuid,
) -> Result<Option<MintedInviteLinkV2>, TeamError> {
    PgInviteLinkV2Store::get_active_link(pool, keyring, *team_id)
        .await
        .map_err(TeamError::StorageLayerError)
}

pub(super) async fn get_team_by_invite_link(
    pool: &PgPool,
    token: &TeamInviteLinkToken,
) -> Result<Option<TeamInviteLinkTeam>, TeamError> {
    sqlx::query_as!(
        TeamInviteLinkTeam,
        r#"
        SELECT t.id AS team_id, t.name AS team_name
        FROM team_invite_link l
        JOIN team t ON t.id = l.team_id
        WHERE l.token = $1
        "#,
        token.as_uuid(),
    )
    .fetch_optional(pool)
    .await
    .map_err(super::team_error)
}

pub(super) async fn get_team_invite_link_creator(
    pool: &PgPool,
    token: &TeamInviteLinkToken,
) -> Result<Option<RoxUserIdStr<'static>>, TeamError> {
    let created_by = sqlx::query_scalar!(
        r#"
        SELECT created_by
        FROM team_invite_link
        WHERE token = $1
        "#,
        token.as_uuid(),
    )
    .fetch_optional(pool)
    .await
    .map_err(super::team_error)?
    .flatten();
    // A creator id that no longer parses is skipped, not an error: it only
    // decides who gets a reward.
    Ok(created_by.and_then(|id| {
        RoxUserIdStr::parse_from_str(&id)
            .ok()
            .map(|id| id.into_owned())
    }))
}
