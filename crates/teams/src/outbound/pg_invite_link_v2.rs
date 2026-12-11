//! PostgreSQL adapter for v2 team invite links (`team_invite_links_v2`) and
//! single-use invite-to-intent exchange (`team_invite_intents`).

use chrono::{DateTime, Duration, Utc};
use macro_user_id::handle::MailboxHandle;
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::domain::team_service::invite_link_v2::{
    ExchangeInviteRequest, ExchangeInviteResponse, INVITE_INTENT_TTL_SECS, InviteExchangeError,
    InviteExchangeService, InviteFormat, InviteLinkV2Keyring, InviteRedeemError,
    MintedInviteLinkV2, TeamInviteLinkV2Record, format_v2_invite_url, validate_raw_code,
};

/// PostgreSQL-backed multi-replica store for v2 invite links and
/// `POST /public/invites/exchange` intents (`team_invite_intents`).
#[derive(Clone)]
pub struct PgInviteLinkV2Store {
    pool: PgPool,
    keyring: InviteLinkV2Keyring,
}

impl PgInviteLinkV2Store {
    /// Creates a new PostgreSQL v2 invite link store.
    pub fn new(pool: PgPool, keyring: InviteLinkV2Keyring) -> Self {
        Self { pool, keyring }
    }

    /// Mints or rotates a team's v2 invite link inside an existing PostgreSQL
    /// transaction, revoking all previously active generations for that team.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 table"
    )]
    pub async fn mint_or_rotate_in_tx(
        conn: &mut PgConnection,
        keyring: &InviteLinkV2Keyring,
        team_id: Uuid,
        created_by: Uuid,
        max_uses: Option<i32>,
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<(TeamInviteLinkV2Record, String), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET revoked_at = NOW()
            WHERE team_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        let next_generation: i32 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(MAX(generation), 0) + 1
            FROM team_invite_links_v2
            WHERE team_id = $1
            "#,
        )
        .bind(team_id)
        .fetch_one(&mut *conn)
        .await?;

        let code = InviteLinkV2Keyring::generate_code();
        let token_hmac = keyring.compute_hmac(&code).to_vec();
        let token_ciphertext = keyring
            .encrypt_code(team_id, next_generation, &code)
            .map_err(|err| sqlx::Error::Protocol(err.to_string()))?;
        let id = Uuid::now_v7();

        let row = sqlx::query(
            r#"
            INSERT INTO team_invite_links_v2 (
                id, team_id, generation, token_hmac, token_ciphertext,
                max_uses, uses_count, expires_at, revoked_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, 0, $7, NULL, $8)
            RETURNING created_at
            "#,
        )
        .bind(id)
        .bind(team_id)
        .bind(next_generation)
        .bind(&token_hmac)
        .bind(&token_ciphertext)
        .bind(max_uses)
        .bind(expires_at)
        .bind(created_by)
        .fetch_one(&mut *conn)
        .await?;

        let created_at: DateTime<Utc> = row.try_get("created_at")?;
        Ok((
            TeamInviteLinkV2Record {
                id,
                team_id,
                generation: next_generation,
                token_hmac,
                token_ciphertext,
                max_uses,
                uses_count: 0,
                expires_at,
                revoked_at: None,
                created_by,
                created_at,
            },
            code,
        ))
    }

    /// Reads and decrypts the team's active v2 invite link without rotating it.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 and handles tables"
    )]
    pub async fn get_active_link(
        pool: &PgPool,
        keyring: &InviteLinkV2Keyring,
        team_id: Uuid,
    ) -> Result<Option<MintedInviteLinkV2>, anyhow::Error> {
        let row = sqlx::query(
            r#"
            SELECT l.id, l.team_id, l.generation, l.token_ciphertext,
                   l.max_uses, l.uses_count, l.expires_at, h.normalized AS handle
            FROM team_invite_links_v2 l
            LEFT JOIN handles h
              ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
            WHERE l.team_id = $1 AND l.revoked_at IS NULL
            ORDER BY l.generation DESC
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        let Some(handle): Option<String> = row.try_get("handle")? else {
            return Ok(None);
        };
        let id: Uuid = row.try_get("id")?;
        let generation: i32 = row.try_get("generation")?;
        let ciphertext: Vec<u8> = row.try_get("token_ciphertext")?;
        let max_uses: Option<i32> = row.try_get("max_uses")?;
        let uses_count: i32 = row.try_get("uses_count")?;
        let expires_at: Option<DateTime<Utc>> = row.try_get("expires_at")?;

        let code = keyring.decrypt_code(team_id, generation, &ciphertext)?;
        let url = format_v2_invite_url(&handle, &code);
        Ok(Some(MintedInviteLinkV2 {
            id,
            team_id,
            generation,
            handle,
            code,
            url,
            max_uses,
            uses_count,
            expires_at,
        }))
    }

    /// Unified revocation in PostgreSQL: revokes active `team_invite_links_v2`
    /// rows and removes any legacy `team_invite_link` row in one transaction.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 table"
    )]
    pub async fn revoke_all_in_tx(
        conn: &mut PgConnection,
        team_id: Uuid,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET revoked_at = NOW()
            WHERE team_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        sqlx::query("DELETE FROM team_invite_link WHERE team_id = $1")
            .bind(team_id)
            .execute(&mut *conn)
            .await?;

        sqlx::query(
            r#"
            UPDATE team_invite_intents
            SET status = 'revoked'
            WHERE team_id = $1 AND status = 'pending'
            "#,
        )
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        Ok(())
    }

    /// Atomically locks a v2 invite row (`FOR UPDATE`), verifies active handle,
    /// non-revoked, non-expired, and `uses_count < max_uses`, then increments
    /// `uses_count` by 1.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2 and handles tables"
    )]
    pub async fn consume_v2_use_in_tx(
        conn: &mut PgConnection,
        keyring: &InviteLinkV2Keyring,
        code: &str,
        expected_handle: &str,
    ) -> Result<(Uuid, i32), InviteRedeemError> {
        let normalized_handle = MailboxHandle::parse_normalized(expected_handle)
            .map_err(|_| InviteRedeemError::HandleMismatch)?;
        let token_hmac = keyring.compute_hmac(code).to_vec();

        let row = sqlx::query(
            r#"
            SELECT id, team_id, max_uses, uses_count, expires_at, revoked_at
            FROM team_invite_links_v2
            WHERE token_hmac = $1
            FOR UPDATE
            "#,
        )
        .bind(&token_hmac)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkRevoked)?;

        let link_id: Uuid = row
            .try_get("id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let team_id: Uuid = row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let max_uses: Option<i32> = row
            .try_get("max_uses")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let uses_count: i32 = row
            .try_get("uses_count")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let expires_at: Option<DateTime<Utc>> = row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let revoked_at: Option<DateTime<Utc>> = row
            .try_get("revoked_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        let active_handle: Option<String> = sqlx::query_scalar(
            r#"
            SELECT normalized
            FROM handles
            WHERE owner_kind = 'team' AND team_id = $1 AND state = 'active'
            LIMIT 1
            "#,
        )
        .bind(team_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if active_handle.as_deref() != Some(normalized_handle.as_str()) {
            return Err(InviteRedeemError::HandleMismatch);
        }
        if revoked_at.is_some() {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if expires_at.is_some_and(|exp| exp <= Utc::now()) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }
        if max_uses.is_some_and(|max| uses_count >= max) {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        let updated_uses: i32 = sqlx::query_scalar(
            r#"
            UPDATE team_invite_links_v2
            SET uses_count = uses_count + 1
            WHERE id = $1
              AND revoked_at IS NULL
              AND (max_uses IS NULL OR uses_count < max_uses)
            RETURNING uses_count
            "#,
        )
        .bind(link_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkExpiredOrExhausted)?;

        Ok((team_id, updated_uses))
    }

    /// Consumes a previously minted single-use intent token in PostgreSQL across replicas.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_intents and team_invite_links_v2 tables"
    )]
    pub async fn redeem_intent_in_tx(
        &self,
        conn: &mut PgConnection,
        intent_token: &str,
    ) -> Result<Uuid, InviteRedeemError> {
        self.redeem_intent_for_account_in_tx(conn, intent_token, None)
            .await
    }

    /// Atomically consumes a previously minted single-use intent token in PostgreSQL
    /// (`team_invite_intents`) recording `consumed_by_account_id` and incrementing
    /// `team_invite_links_v2.uses_count` inside the caller's transaction.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_intents and team_invite_links_v2 tables"
    )]
    pub async fn redeem_intent_for_account_in_tx(
        &self,
        conn: &mut PgConnection,
        intent_token: &str,
        consumed_by_account_id: Option<Uuid>,
    ) -> Result<Uuid, InviteRedeemError> {
        let token_hash = self.keyring.compute_intent_hmac(intent_token).to_vec();
        let now = Utc::now();

        let intent_row = sqlx::query(
            r#"
            SELECT intent_id, invite_id, team_id, status, expires_at
            FROM team_invite_intents
            WHERE token_hash = $1
            LIMIT 1
            "#,
        )
        .bind(&token_hash)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::IntentNotFound)?;

        let intent_id: Uuid = intent_row
            .try_get("intent_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let invite_id: Uuid = intent_row
            .try_get("invite_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let team_id: Uuid = intent_row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let status: String = intent_row
            .try_get("status")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let intent_expires_at: DateTime<Utc> = intent_row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        match status.as_str() {
            "consumed" => return Err(InviteRedeemError::IntentAlreadyConsumed),
            "revoked" => return Err(InviteRedeemError::LinkRevoked),
            "expired" => return Err(InviteRedeemError::IntentExpired),
            "pending" => {}
            _ => {
                return Err(InviteRedeemError::Internal(format!(
                    "unexpected intent status: {status}"
                )));
            }
        }
        if intent_expires_at <= now {
            return Err(InviteRedeemError::IntentExpired);
        }

        // Atomic single-use transition guarded by status='pending' AND expires_at > NOW().
        let consume_result = sqlx::query(
            r#"
            UPDATE team_invite_intents
            SET status = 'consumed',
                consumed_by_account_id = $2,
                consumed_at = NOW()
            WHERE intent_id = $1
              AND status = 'pending'
              AND expires_at > NOW()
            "#,
        )
        .bind(intent_id)
        .bind(consumed_by_account_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if consume_result.rows_affected() != 1 {
            if intent_expires_at <= Utc::now() {
                return Err(InviteRedeemError::IntentExpired);
            }
            return Err(InviteRedeemError::IntentAlreadyConsumed);
        }

        let row = sqlx::query(
            r#"
            SELECT team_id, max_uses, uses_count, expires_at, revoked_at
            FROM team_invite_links_v2
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(invite_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?
        .ok_or(InviteRedeemError::LinkRevoked)?;

        let link_team_id: Uuid = row
            .try_get("team_id")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let max_uses: Option<i32> = row
            .try_get("max_uses")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let uses_count: i32 = row
            .try_get("uses_count")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let expires_at: Option<DateTime<Utc>> = row
            .try_get("expires_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        let revoked_at: Option<DateTime<Utc>> = row
            .try_get("revoked_at")
            .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;

        if link_team_id != team_id {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if revoked_at.is_some() {
            return Err(InviteRedeemError::LinkRevoked);
        }
        if expires_at.is_some_and(|exp| exp <= now) || max_uses.is_some_and(|max| uses_count >= max)
        {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        let update_result = sqlx::query(
            r#"
            UPDATE team_invite_links_v2
            SET uses_count = uses_count + 1
            WHERE id = $1
              AND revoked_at IS NULL
              AND (expires_at IS NULL OR expires_at > NOW())
              AND (max_uses IS NULL OR uses_count < max_uses)
            "#,
        )
        .bind(invite_id)
        .execute(&mut *conn)
        .await
        .map_err(|e| InviteRedeemError::Internal(e.to_string()))?;
        if update_result.rows_affected() != 1 {
            return Err(InviteRedeemError::LinkExpiredOrExhausted);
        }

        Ok(team_id)
    }
}

impl InviteExchangeService for PgInviteLinkV2Store {
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_invite_links_v2, team_invite_intents, and handles tables"
    )]
    async fn exchange_invite_to_intent(
        &self,
        req: ExchangeInviteRequest,
    ) -> Result<ExchangeInviteResponse, InviteExchangeError> {
        let parsed_format = InviteFormat::parse(&req.format)?;
        validate_raw_code(&req.code)?;
        let now = Utc::now();

        let (invite_id, team_id) = match parsed_format {
            InviteFormat::V2 => {
                let raw_handle = req.handle.as_deref().ok_or_else(|| {
                    InviteExchangeError::Invalid("handle is required for v2 invites".to_owned())
                })?;
                let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                    .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                let token_hmac = self.keyring.compute_hmac(&req.code).to_vec();

                let row = sqlx::query(
                    r#"
                    SELECT l.id, l.team_id, l.max_uses, l.uses_count, l.expires_at, l.revoked_at,
                           h.normalized AS active_handle
                    FROM team_invite_links_v2 l
                    LEFT JOIN handles h
                      ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
                    WHERE l.token_hmac = $1
                    LIMIT 1
                    "#,
                )
                .bind(&token_hmac)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::NotFound)?;

                let link_id: Uuid = row
                    .try_get("id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let team_id: Uuid = row
                    .try_get("team_id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let max_uses: Option<i32> = row
                    .try_get("max_uses")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let uses_count: i32 = row
                    .try_get("uses_count")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let expires_at: Option<DateTime<Utc>> = row
                    .try_get("expires_at")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let revoked_at: Option<DateTime<Utc>> = row
                    .try_get("revoked_at")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let active_handle: Option<String> = row
                    .try_get("active_handle")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

                if active_handle.as_deref() != Some(parsed_handle.as_str()) {
                    return Err(InviteExchangeError::HandleMismatch);
                }
                if revoked_at.is_some() {
                    return Err(InviteExchangeError::Revoked);
                }
                if expires_at.is_some_and(|exp| exp <= now)
                    || max_uses.is_some_and(|max| uses_count >= max)
                {
                    return Err(InviteExchangeError::Expired);
                }

                (link_id, team_id)
            }
            InviteFormat::Legacy => {
                let legacy_uuid =
                    Uuid::parse_str(req.code.trim()).map_err(|_| InviteExchangeError::NotFound)?;
                let row = sqlx::query(
                    r#"
                    SELECT l.team_id, h.normalized AS active_handle
                    FROM team_invite_link l
                    LEFT JOIN handles h
                      ON h.owner_kind = 'team' AND h.team_id = l.team_id AND h.state = 'active'
                    WHERE l.token = $1
                    LIMIT 1
                    "#,
                )
                .bind(legacy_uuid)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::NotFound)?;

                let team_id: Uuid = row
                    .try_get("team_id")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;
                let active_handle: Option<String> = row
                    .try_get("active_handle")
                    .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

                if let Some(raw_handle) = req.handle.as_deref() {
                    let parsed_handle = MailboxHandle::parse_normalized(raw_handle)
                        .map_err(|_| InviteExchangeError::Invalid("invalid handle".to_owned()))?;
                    if active_handle.as_deref() != Some(parsed_handle.as_str()) {
                        return Err(InviteExchangeError::HandleMismatch);
                    }
                }

                let backing_link_id: Uuid = sqlx::query_scalar(
                    r#"
                    SELECT id
                    FROM team_invite_links_v2
                    WHERE team_id = $1 AND revoked_at IS NULL
                    ORDER BY generation DESC
                    LIMIT 1
                    "#,
                )
                .bind(team_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| InviteExchangeError::Internal(e.to_string()))?
                .ok_or(InviteExchangeError::Revoked)?;

                (backing_link_id, team_id)
            }
        };

        let intent_id = Uuid::now_v7();
        let intent_token = InviteLinkV2Keyring::generate_intent_token();
        let token_hash = self.keyring.compute_intent_hmac(&intent_token).to_vec();
        let expires_at = now + Duration::seconds(INVITE_INTENT_TTL_SECS);

        sqlx::query(
            r#"
            INSERT INTO team_invite_intents (
                intent_id, invite_id, team_id, token_hash, status, expires_at
            )
            VALUES ($1, $2, $3, $4, 'pending', $5)
            "#,
        )
        .bind(intent_id)
        .bind(invite_id)
        .bind(team_id)
        .bind(&token_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| InviteExchangeError::Internal(e.to_string()))?;

        Ok(ExchangeInviteResponse {
            intent_token,
            expires_at,
        })
    }
}
