//! Storage and authentication adapters for the email domain's setup policy.

use anyhow::Context as _;
use authentication_service_rpc::client::AuthRpcClient;
use authentication_service_rpc::{AccountLinks, ErrorCode};
use email_core::inbox_link_completion::LinkCompletionDigest;
use email_core::mailbox::initialization::*;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

#[cfg(test)]
mod test;

#[derive(Clone)]
pub struct MicrosoftGrantSource(pub AuthRpcClient);

impl CompletedMailboxGrantSource for MicrosoftGrantSource {
    async fn completed_grant(
        &self,
        attempt: Uuid,
        owner: Uuid,
    ) -> Result<VerifiedMailboxGrant, InitializationError> {
        let grant = self
            .0
            .completed_microsoft_grant(attempt, owner)
            .await
            .map_err(|error| match error.code() {
                Some(ErrorCode::Forbidden | ErrorCode::ReauthorizationRequired) => {
                    InitializationError::InvalidAttempt
                }
                _ => InitializationError::Unavailable,
            })?;
        Ok(VerifiedMailboxGrant {
            scopes: grant.scopes,
            calendar_requested: grant.calendar_requested,
            id: grant.grant_id,
            generation: grant.generation,
            owner: grant.owner,
            email: grant.email,
            tenant_id: grant.tenant_id,
            mailbox_id: grant.mailbox_id,
        })
    }
}

#[derive(Clone)]
pub struct PgMailboxInitialization(pub PgPool);

/// System labels seeded for every first-party `@rox.one` mailbox link.
const ROX_SYSTEM_LABELS: [&str; 8] = [
    "INBOX",
    "SENT",
    "DRAFT",
    "TRASH",
    "SPAM",
    "UNREAD",
    "STARRED",
    "IMPORTANT",
];

/// Seeds `email_settings`, system `email_labels`, and (when an `accounts` row
/// exists) `rox_mailboxes` idempotently without overwriting `'blocked'` state.
pub(crate) async fn ensure_rox_mailbox_state(
    conn: &mut PgConnection,
    link_id: Uuid,
    handle: &rox_user_id::handle::MailboxHandle,
    rox_id: &str,
    fusionauth_user_id: &str,
) -> anyhow::Result<()> {
    sqlx::query!(
        "INSERT INTO email_settings (link_id) VALUES ($1) ON CONFLICT (link_id) DO NOTHING",
        link_id,
    )
    .execute(&mut *conn)
    .await?;

    let label_ids: Vec<Uuid> = (0..ROX_SYSTEM_LABELS.len())
        .map(|_| rox_uuid::generate_uuid_v7())
        .collect();
    let label_names: Vec<String> = ROX_SYSTEM_LABELS.iter().map(|s| (*s).to_owned()).collect();
    sqlx::query!(
        r#"
        INSERT INTO email_labels (id, link_id, provider_label_id, name, type)
        SELECT id, $2, label, label, 'System'::email_label_type_enum
        FROM UNNEST($1::uuid[], $3::text[]) AS t(id, label)
        ON CONFLICT (link_id, provider_label_id) DO NOTHING
        "#,
        &label_ids,
        link_id,
        &label_names,
    )
    .execute(&mut *conn)
    .await?;

    let fusion_uuid = Uuid::parse_str(fusionauth_user_id).ok();
    let account_id = sqlx::query_scalar!(
        r#"
        SELECT account_id
        FROM account_user_links
        WHERE user_profile_id = $1
           OR ($2::uuid IS NOT NULL AND rox_user_id = $2)
        ORDER BY (user_profile_id = $1) DESC
        LIMIT 1
        "#,
        rox_id,
        fusion_uuid,
    )
    .fetch_optional(&mut *conn)
    .await?;

    let Some(account_id) = account_id else {
        return Ok(());
    };

    let existing_owner = sqlx::query_scalar!(
        "SELECT account_id FROM rox_mailboxes WHERE handle = $1",
        handle.as_str(),
    )
    .fetch_optional(&mut *conn)
    .await?;
    if existing_owner.is_some_and(|owner| owner != account_id) {
        anyhow::bail!("Rox mailbox handle belongs to a different account");
    }

    sqlx::query!(
        r#"
        INSERT INTO rox_mailboxes (account_id, handle, state, inbound_ready, outbound_ready, updated_at)
        VALUES ($1, $2, 'outbound_ready', true, true, NOW())
        ON CONFLICT (account_id) DO UPDATE
        SET handle = EXCLUDED.handle,
            state = CASE WHEN rox_mailboxes.state = 'blocked' THEN 'blocked' ELSE 'outbound_ready' END,
            inbound_ready = CASE WHEN rox_mailboxes.state = 'blocked' THEN false ELSE true END,
            outbound_ready = CASE WHEN rox_mailboxes.state = 'blocked' THEN false ELSE true END,
            updated_at = NOW()
        "#,
        account_id,
        handle.as_str(),
    )
    .execute(&mut *conn)
    .await?;

    Ok(())
}

/// First-party mailbox links, for callers that must not hold the pool.
#[derive(Clone)]
pub struct RoxMailboxLinks(pub PgPool);

impl RoxMailboxLinks {
    /// See [`ensure_rox_mailbox`].
    pub async fn ensure(
        &self,
        fusionauth_user_id: &str,
        rox_id: RoxUserIdStr<'static>,
        writers_enabled: bool,
    ) -> anyhow::Result<Option<email_types::email::service::link::Link>> {
        ensure_rox_mailbox(&self.0, fusionauth_user_id, rox_id, writers_enabled).await
    }
}

/// Returns the existing first-party link or creates it from the claimed handle.
/// No provider client is involved: Rox provisioning is a separate capability,
/// and this link does not start a Gmail backfill or provider synchronization.
pub async fn ensure_rox_mailbox(
    db: &PgPool,
    fusionauth_user_id: &str,
    rox_id: RoxUserIdStr<'static>,
    writers_enabled: bool,
) -> anyhow::Result<Option<email_types::email::service::link::Link>> {
    use email_links_core::ports::LinkReads;
    use email_types::email::service::link::{Link, UserProvider};

    let user = rox_db_client::rox_user::get_rox_user(db, fusionauth_user_id).await?;
    let Ok(handle) = rox_user_id::handle::MailboxHandle::parse(&user.username) else {
        return Ok(None);
    };
    let address = handle.email_address();
    if let Some(link) = email_links_outbound::PgEmailLinks::new(db.clone())
        .link_by_email(&address, UserProvider::Rox)
        .await?
    {
        if link.rox_id.as_ref() != rox_id.as_ref() || link.fusionauth_user_id != fusionauth_user_id
        {
            anyhow::bail!("Rox mailbox link belongs to a different account");
        }
        let mut tx = db.begin().await?;
        ensure_rox_mailbox_state(
            tx.as_mut(),
            link.id,
            &handle,
            rox_id.as_ref(),
            fusionauth_user_id,
        )
        .await?;
        tx.commit().await?;
        return Ok(Some(link));
    }
    if !writers_enabled {
        return Ok(None);
    }

    let mut tx = db.begin().await?;
    sqlx::query!(
        "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1, 0))",
        format!("rox-mailbox:{address}")
    )
    .fetch_one(&mut *tx)
    .await?;
    // A stored username alone cannot authorize issuing a protected address.
    // The existing-link path above already verifies both owner identifiers.
    if handle.reserved_for_claim()
        && !rox_db_client::user::handles::owns_protected_handle_in_tx(&mut tx, user.id, &handle)
            .await?
    {
        return Ok(None);
    }
    let raced_existing = sqlx::query_scalar!(
        r#"SELECT EXISTS (
            SELECT 1 FROM email_links WHERE lower(email_address) = lower($1) AND provider = 'ROX'
        ) AS "exists!""#,
        address
    )
    .fetch_one(&mut *tx)
    .await?;
    if raced_existing {
        tx.rollback().await?;
        let link = email_links_outbound::PgEmailLinks::new(db.clone())
            .link_by_email(&address, UserProvider::Rox)
            .await?
            .context("ROX link disappeared during initialization")?;
        if link.rox_id.as_ref() != rox_id.as_ref() || link.fusionauth_user_id != fusionauth_user_id
        {
            anyhow::bail!("Rox mailbox link belongs to a different account");
        }
        let mut tx = db.begin().await?;
        ensure_rox_mailbox_state(
            tx.as_mut(),
            link.id,
            &handle,
            rox_id.as_ref(),
            fusionauth_user_id,
        )
        .await?;
        tx.commit().await?;
        return Ok(Some(link));
    }

    // Never demote an existing active external primary Gmail/Outlook/IMAP inbox.
    // The `email_links_preserve_legacy_primary` trigger only demotes previous
    // primaries when `NEW.is_primary` is true, so inserting ROX with
    // `is_primary = false` preserves the active external primary.
    let has_active_external_primary = sqlx::query_scalar!(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM email_links
            WHERE rox_id = $1
              AND is_primary
              AND deleting_at IS NULL
              AND provider <> 'ROX'
        ) AS "exists!"
        "#,
        rox_id.as_ref(),
    )
    .fetch_one(&mut *tx)
    .await?;

    let email_address = rox_user_id::email::EmailStr::try_from(address)?;
    let link = Link {
        id: rox_uuid::generate_uuid_v7(),
        rox_id: rox_id.clone(),
        fusionauth_user_id: fusionauth_user_id.to_owned(),
        email_address,
        provider: UserProvider::Rox,
        is_sync_active: false,
        is_primary: !has_active_external_primary,
        needs_reauth: false,
        last_sync_error_at: None,
        created_at: Default::default(),
        updated_at: Default::default(),
    };
    let link = email_links_outbound::upsert_link(tx.as_mut(), link).await?;
    ensure_rox_mailbox_state(
        tx.as_mut(),
        link.id,
        &handle,
        rox_id.as_ref(),
        fusionauth_user_id,
    )
    .await?;
    sqlx::query!(
        "INSERT INTO enterprise_audit (id, actor_id, action, resource_id, result) VALUES ($1, $2, $3, $4, 'local_link_created')",
        rox_uuid::generate_uuid_v7(),
        rox_id.as_ref(),
        enterprise::audit::AuditAction::MailboxProvision.as_ref(),
        link.id.to_string()
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(link))
}

/// Fence legacy Gmail initialization against concurrent connections of either provider.
/// The email domain owns the limit; storage supplies fresh facts under the same
/// actor lock used by Outlook initialization and holds it until access commits.
pub async fn lock_gmail_connection(
    conn: &mut PgConnection,
    actor: &str,
    address: &str,
) -> Result<(), InitializationError> {
    sqlx::query!(
        "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1,0))",
        format!("inbox-entitlement:{actor}")
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    sqlx::query!(
        r#"
        SELECT
            1 AS locked
        FROM
            pg_advisory_xact_lock(hashtextextended($1, 0))
        "#,
        address.to_ascii_lowercase(),
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    let conflicting = sqlx::query_scalar!(
        r#"
        SELECT
            EXISTS (
                SELECT
                    1
                FROM
                    email_links l
                WHERE
                    lower(l.email_address) = lower($1)
                    AND l.provider <> 'GMAIL'
                    -- Another user's IMAP link is a private claim made with credentials
                    -- for a server they chose; it neither blocks nor reveals this one.
                    AND (l.provider <> 'IMAP'
                        OR l.rox_id = $2
                        OR EXISTS (
                            SELECT
                                1
                            FROM
                                rox_user_links u
                            WHERE
                                u.link_id = l.id
                                AND u.primary_rox_id = $2)
                        OR EXISTS (
                            SELECT
                                1
                            FROM
                                "User" account
                            WHERE
                                account.id = l.rox_id
                                AND lower(account.email) = lower($1)))) AS "conflict!"
        "#,
        address,
        actor,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    if conflicting {
        return Err(InitializationError::IdentityConflict);
    }
    let (professional, inbox_providers, reconnecting): (bool, Vec<String>, bool) = sqlx::query_as(
        r#"
        SELECT
            EXISTS (
                SELECT 1
                FROM "RolesOnUsers" ru
                JOIN "RolesOnPermissions" rp ON rp."roleId" = ru."roleId"
                WHERE ru."userId" = $1
                  AND rp."permissionId" = 'read:professional_features'
            ) AS professional,
            ARRAY(
                SELECT l.provider::text
                FROM email_links l
                WHERE l.rox_id = $1
                   OR EXISTS (
                       SELECT 1
                       FROM rox_user_links u
                       WHERE u.link_id = l.id
                         AND u.primary_rox_id = $1
                   )
            ) AS inbox_providers,
            EXISTS (
                SELECT 1
                FROM email_links l
                WHERE l.provider = 'GMAIL'
                  AND lower(l.email_address) = lower($2)
                  AND (
                      l.rox_id = $1
                      OR EXISTS (
                          SELECT 1
                          FROM rox_user_links u
                          WHERE u.link_id = l.id
                            AND u.primary_rox_id = $1
                      )
                  )
            ) AS reconnecting
        "#,
    )
    .bind(actor)
    .bind(address)
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    if !(email_core::inbox_entitlement::InboxConnectionFacts {
        professional,
        accessible_inboxes: email_core::inbox_entitlement::count_countable_provider_tags(
            inbox_providers.iter().map(String::as_str),
        ),
        reconnecting,
    })
    .permits_connection()
    {
        return Err(InitializationError::PaymentRequired);
    }
    Ok(())
}

/// A lock timeout means the inbox was busy, and connecting again succeeds.
fn unavailable<E: Into<anyhow::Error>>(error: E) -> InitializationError {
    let error = error.into();
    if crate::outbound::link_lock::caused_by_lock_timeout(&error) {
        return InitializationError::Contended;
    }
    tracing::error!(?error, "mailbox initialization persistence failed");
    InitializationError::Unavailable
}

async fn snapshot(
    conn: &mut PgConnection,
    request: &InitializeMailbox,
    grant: &VerifiedMailboxGrant,
) -> Result<InitializationSnapshot, InitializationError> {
    let conflicting = sqlx::query_scalar!(
        r#"
        SELECT
            EXISTS (
                SELECT
                    1
                FROM
                    email_links l
                WHERE
                    lower(l.email_address) = lower($1)
                    AND l.provider <> 'OUTLOOK'
                    -- Another user's IMAP link is a private claim made with credentials
                    -- for a server they chose; it neither blocks nor reveals this one.
                    AND (l.provider <> 'IMAP'
                        OR l.rox_id = $2
                        OR EXISTS (
                            SELECT
                                1
                            FROM
                                rox_user_links u
                            WHERE
                                u.link_id = l.id
                                AND u.primary_rox_id = $2)
                        OR EXISTS (
                            SELECT
                                1
                            FROM
                                "User" account
                            WHERE
                                account.id = l.rox_id
                                AND lower(account.email) = lower($1)))) AS "conflict!"
        "#,
        grant.email,
        request.actor.as_ref(),
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    if conflicting {
        return Err(InitializationError::IdentityConflict);
    }
    let row = sqlx::query!(r#"
        SELECT l.id,l.rox_id,l.grant_id,l.grant_generation,l.sync_generation,
            l.provider_tenant_id,l.provider_mailbox_id,
            (l.disconnect_requested_at IS NOT NULL OR l.deleting_at IS NOT NULL) AS "being_removed!",
            EXISTS(SELECT 1 FROM rox_user_links e WHERE e.link_id = l.id
                AND e.primary_rox_id = $4 AND e.child_rox_id = l.rox_id) AS "actor_has_access!"
        FROM email_links l WHERE l.provider = 'OUTLOOK'
            AND ((l.provider_tenant_id = $1 AND l.provider_mailbox_id = $2) OR lower(l.email_address) = lower($3))
        ORDER BY (l.provider_tenant_id = $1 AND l.provider_mailbox_id = $2) DESC NULLS LAST,l.id
        LIMIT 1 FOR UPDATE OF l
    "#,grant.tenant_id,grant.mailbox_id,grant.email,request.actor.as_ref())
        .fetch_optional(&mut *conn).await.map_err(unavailable)?;
    let existing = match row {
        None => None,
        Some(row) => {
            // Lock the owner's account so it cannot be deleted between this
            // check and the access edges a commit writes for it.
            let owner_account_exists = sqlx::query_scalar!(
                r#"SELECT 1 AS "locked!" FROM "User" WHERE id = $1 FOR KEY SHARE"#,
                row.rox_id
            )
            .fetch_optional(&mut *conn)
            .await
            .map_err(unavailable)?
            .is_some();
            Some(ExistingMailbox {
                id: row.id,
                owner: RoxUserIdStr::try_from(row.rox_id).map_err(unavailable)?,
                grant_id: row.grant_id,
                grant_generation: row.grant_generation,
                sync_generation: row.sync_generation,
                tenant_id: row.provider_tenant_id,
                mailbox_id: row.provider_mailbox_id,
                actor_has_access: row.actor_has_access,
                owner_account_exists,
                being_removed: row.being_removed,
            })
        }
    };
    let account_for_email = sqlx::query_scalar!(
        r#"SELECT id FROM "User" WHERE lower(email) = lower($1)"#,
        grant.email
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(unavailable)?
    .map(RoxUserIdStr::try_from)
    .transpose()
    .map_err(unavailable)?;
    let (professional, inbox_providers): (bool, Vec<String>) = sqlx::query_as(
        r#"
        SELECT
            EXISTS (
                SELECT 1
                FROM "RolesOnUsers" ru
                JOIN "RolesOnPermissions" rp ON rp."roleId" = ru."roleId"
                WHERE ru."userId" = $1
                  AND rp."permissionId" = 'read:professional_features'
            ) AS professional,
            ARRAY(
                SELECT l.provider::text
                FROM email_links l
                WHERE l.rox_id = $1
                   OR EXISTS (
                       SELECT 1
                       FROM rox_user_links u
                       WHERE u.link_id = l.id
                         AND u.primary_rox_id = $1
                   )
            ) AS inbox_providers
        "#,
    )
    .bind(request.actor.as_ref())
    .fetch_one(&mut *conn)
    .await
    .map_err(unavailable)?;
    let entitlement = email_core::inbox_entitlement::InboxConnectionFacts {
        professional,
        accessible_inboxes: email_core::inbox_entitlement::count_countable_provider_tags(
            inbox_providers.iter().map(String::as_str),
        ),
        reconnecting: existing
            .as_ref()
            .is_some_and(|existing| existing.owner == request.actor || existing.actor_has_access),
    };
    Ok(InitializationSnapshot {
        entitlement,
        existing,
        account_for_email,
    })
}

impl MailboxInitializationRepository for PgMailboxInitialization {
    async fn recognizes(&self, request: &InitializeMailbox) -> Result<bool, InitializationError> {
        sqlx::query_scalar!(r#"
            SELECT (EXISTS(SELECT 1 FROM in_progress_user_link WHERE id = $1
                AND rox_user_id = $2 AND email_provider = 'OUTLOOK') OR
                EXISTS(SELECT 1 FROM email_link_initializations WHERE attempt_id = $1 AND actor_id = $3)) AS "recognized!"
        "#,request.attempt,request.actor_fusion_id,request.actor.as_ref())
            .fetch_one(&self.0).await.map_err(unavailable)
    }
    async fn completed(
        &self,
        request: &InitializeMailbox,
    ) -> Result<Option<Uuid>, InitializationError> {
        sqlx::query_scalar!(r#"
            SELECT r.link_id FROM email_link_initializations r JOIN email_links l ON l.id = r.link_id
            WHERE r.attempt_id = $1 AND r.actor_id = $2 AND (l.rox_id = $2 OR EXISTS (
                SELECT 1 FROM rox_user_links e WHERE e.link_id = l.id
                    AND e.primary_rox_id = $2 AND e.child_rox_id = l.rox_id))
        "#,request.attempt,request.actor.as_ref()).fetch_optional(&self.0).await.map_err(unavailable)
    }

    async fn completion(
        &self,
        request: &InitializeMailbox,
    ) -> Result<Option<LinkCompletionDigest>, InitializationError> {
        let stored = sqlx::query_scalar!(
            r#"
            SELECT completion_digest FROM in_progress_user_link
            WHERE id = $1 AND rox_user_id = $2 AND email_provider = 'OUTLOOK'
        "#,
            request.attempt,
            request.actor_fusion_id
        )
        .fetch_optional(&self.0)
        .await
        .map_err(unavailable)?
        .flatten();
        Ok(stored
            .as_deref()
            .and_then(LinkCompletionDigest::from_stored))
    }

    async fn inspect(
        &self,
        request: &InitializeMailbox,
        grant: &VerifiedMailboxGrant,
    ) -> Result<InitializationSnapshot, InitializationError> {
        let mut tx = crate::outbound::link_lock::begin(&self.0)
            .await
            .map_err(unavailable)?;
        let current = snapshot(&mut tx, request, grant).await?;
        tx.commit().await.map_err(unavailable)?;
        Ok(current)
    }

    async fn commit(
        &self,
        request: &InitializeMailbox,
        grant: &VerifiedMailboxGrant,
        expected: &InitializationSnapshot,
        decision: InitializationDecision,
    ) -> Result<Uuid, InitializationError> {
        let mut tx = crate::outbound::link_lock::begin(&self.0)
            .await
            .map_err(unavailable)?;
        sqlx::query!(
            "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1,0))",
            format!("inbox-entitlement:{}", request.actor)
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        // Serialize address collisions and identity-stable alias changes. Lock
        // identity first everywhere to keep concurrent reconnects deterministic.
        let identity_lock = format!("outlook:{}:{}", grant.tenant_id, grant.mailbox_id);
        sqlx::query!(
            "SELECT 1 AS locked FROM pg_advisory_xact_lock(hashtextextended($1,0))",
            identity_lock
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        sqlx::query!(
            r#"
            SELECT
                1 AS locked
            FROM
                pg_advisory_xact_lock(hashtextextended($1, 0))
            "#,
            grant.email.to_ascii_lowercase(),
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        let current = snapshot(&mut tx, request, grant).await?;
        if current.entitlement != expected.entitlement
            || current.existing != expected.existing
            || current.account_for_email != expected.account_for_email
        {
            return Err(InitializationError::Changed);
        }
        let consumed = sqlx::query!(
            r#"
            DELETE FROM in_progress_user_link
            WHERE id = $1
                AND rox_user_id = $2
                AND email_provider = 'OUTLOOK'
                AND linked_email = $3
                AND created_at > now() - interval '24 hours'
            "#,
            request.attempt,
            request.actor_fusion_id,
            grant.email.to_ascii_lowercase(),
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        if consumed.rows_affected() != 1 {
            return Err(InitializationError::Changed);
        }

        let (link_id, owner, restart) = match (decision, &current.existing) {
            (InitializationDecision::Create { owner }, None) => {
                let id = rox_uuid::generate_uuid_v7();
                sqlx::query!(r#"
                    INSERT INTO email_links (id,rox_id,fusionauth_user_id,email_address,provider,
                        grant_id,grant_generation,provider_tenant_id,provider_mailbox_id,is_sync_active)
                    VALUES ($1,$2,$3,$4,'OUTLOOK',$5,$6,$7,$8,true)
                "#,id,owner.as_ref(),grant.owner.to_string(),grant.email,grant.id,grant.generation,grant.tenant_id,grant.mailbox_id)
                    .execute(&mut *tx).await.map_err(unavailable)?;
                (id, owner, true)
            }
            (InitializationDecision::Promote, Some(existing)) => {
                let organization = sqlx::query_scalar!(
                    r#"SELECT "organizationId" FROM "User" WHERE id = $1"#,
                    existing.owner.as_ref()
                )
                .fetch_optional(&mut *tx)
                .await
                .map_err(unavailable)?
                // A vanished owner is a changed snapshot: the retry takes the
                // link over instead.
                .ok_or(InitializationError::Changed)?;
                let promoted = rox_db_client::shared_inbox::promote_link_to_shared(
                    &mut tx,
                    existing.id,
                    existing.owner.as_ref(),
                    request.actor.as_ref(),
                    &grant.email,
                    organization,
                )
                .await
                .map_err(unavailable)?;
                (
                    existing.id,
                    RoxUserIdStr::try_from(promoted.mailbox_rox_id).map_err(unavailable)?,
                    true,
                )
            }
            (InitializationDecision::Rehome { owner }, Some(existing)) => {
                // Promote's re-home, onto an account that already exists: the
                // link keeps its id and synced copy, and a previous owner who
                // still has an account keeps access through an edge.
                sqlx::query!(
                    "UPDATE email_links SET rox_id = $2 WHERE id = $1",
                    existing.id,
                    owner.as_ref()
                )
                .execute(&mut *tx)
                .await
                .map_err(unavailable)?;
                if existing.owner_account_exists {
                    rox_db_client::rox_user_links::insert_edge(
                        &mut *tx,
                        existing.owner.as_ref(),
                        owner.as_ref(),
                        existing.id,
                    )
                    .await
                    .map_err(unavailable)?;
                }
                (existing.id, owner, true)
            }
            (
                InitializationDecision::Reconnect | InitializationDecision::Delegate,
                Some(existing),
            ) => (
                existing.id,
                existing.owner.clone(),
                existing.grant_id != Some(grant.id)
                    || existing.grant_generation != grant.generation,
            ),
            _ => return Err(InitializationError::Changed),
        };
        // The grant's encryption owner remains its consenting principal. Rox
        // inbox ownership is independent and access is always scoped to this link.
        // An explicit, identity-checked reconnect can replace the custodian.
        let link = sqlx::query!(r#"
            UPDATE email_links l SET grant_id = $2,grant_generation = $3,
                fusionauth_user_id = $4,email_address = $5,is_sync_active = true,needs_reauth = false,
                last_sync_error_at = NULL,mailbox_unavailable_at = NULL,updated_at = now(),
                sync_generation = l.sync_generation + CASE WHEN $6 AND $7 THEN 1 ELSE 0 END
            FROM (SELECT id,mailbox_unavailable_at FROM email_links WHERE id = $1 FOR UPDATE) previous
            WHERE l.id = previous.id
            RETURNING l.sync_generation,previous.mailbox_unavailable_at IS NOT NULL AS "had_no_mailbox!"
        "#,link_id,grant.id,grant.generation,grant.owner.to_string(),grant.email,restart,current.existing.is_some())
            .fetch_one(&mut *tx).await.map_err(unavailable)?;
        email_outbound::mailbox_pg::parked_work_recovery::unpark_link_page(&mut tx, link_id, 64)
            .await
            .map_err(unavailable)?;
        if link.had_no_mailbox && !restart {
            // The same grant, so no new generation resets the work the mark
            // held: wake it without moving earlier than a provider retry floor,
            // as the catalog commit that finds the mailbox does.
            sqlx::query!(
                r#"
                UPDATE
                    email_sync_streams
                SET
                    next_run_at = GREATEST(now(), provider_retry_at)
                WHERE
                    link_id = $1 AND generation = $2 AND next_run_at > now()
                "#,
                link_id,
                link.sync_generation,
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            sqlx::query!(
                "UPDATE email_mailbox_watch_work SET next_run_at = now(),revision = revision + 1,failures = 0 WHERE link_id = $1",
                link_id
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            sqlx::query!(
                "UPDATE email_mailbox_settings_work SET next_run_at = now() WHERE link_id = $1",
                link_id
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        }
        sqlx::query!(r#"INSERT INTO email_mailbox_custodians(link_id,actor_id,fusionauth_user_id,grant_id,grant_generation,granted_scopes)
            VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT(link_id,actor_id) DO UPDATE SET fusionauth_user_id = EXCLUDED.fusionauth_user_id,
                grant_id = EXCLUDED.grant_id,grant_generation = EXCLUDED.grant_generation,granted_scopes = EXCLUDED.granted_scopes,verified_at = now()"#,
            link_id,request.actor.as_ref(),grant.owner.to_string(),grant.id,grant.generation,&grant.scopes).execute(&mut *tx).await.map_err(unavailable)?;
        sqlx::query!(r#"INSERT INTO email_link_microsoft_scopes(link_id,grant_generation,granted_scopes) VALUES ($1,$2,$3)
            ON CONFLICT(link_id) DO UPDATE SET grant_generation = EXCLUDED.grant_generation,granted_scopes = EXCLUDED.granted_scopes,
                calendar_disabled_at = CASE WHEN $4 THEN NULL ELSE email_link_microsoft_scopes.calendar_disabled_at END,updated_at = now()"#,
            link_id,grant.generation,&grant.scopes,grant.calendar_requested).execute(&mut *tx).await.map_err(unavailable)?;
        if owner != request.actor {
            rox_db_client::rox_user_links::insert_edge(
                &mut *tx,
                request.actor.as_ref(),
                owner.as_ref(),
                link_id,
            )
            .await
            .map_err(unavailable)?;
        }
        sqlx::query!(
            "INSERT INTO email_settings (link_id) VALUES ($1) ON CONFLICT DO NOTHING",
            link_id
        )
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
        if restart {
            // Claims only take the current generation, so older sync work is
            // dead and would otherwise stay due, read past by every claim.
            sqlx::query!(
                "DELETE FROM email_sync_streams WHERE link_id = $1 AND generation < $2",
                link_id,
                link.sync_generation
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            sqlx::query!(
                "DELETE FROM email_message_reconciliation WHERE link_id = $1 AND generation < $2",
                link_id,
                link.sync_generation
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            // Resume the exact recorded phase under the verified replacement
            // grant. Submitting/confirming phases perform reads only, never sends.
            sqlx::query!(
                r#"
                UPDATE email_mailbox_drafts SET generation = $2,lease_id = NULL,lease_until = NULL,
                    state = CASE WHEN state = 'running' THEN 'pending' ELSE state END,
                    available_at = now(),updated_at = now()
                WHERE link_id = $1 AND generation <> $2
            "#,
                link_id,
                link.sync_generation
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            sqlx::query!(
                r#"
                INSERT INTO email_sync_streams (id,link_id,generation,kind,scope_id)
                VALUES ($1,$2,$3,'folder_catalog','mail') ON CONFLICT DO NOTHING
            "#,
                rox_uuid::generate_uuid_v7(),
                link_id,
                link.sync_generation
            )
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
            sqlx::query!("INSERT INTO email_mailbox_settings_work(id,link_id,kind,resource_key) VALUES($1,$2,'catalog','') ON CONFLICT(link_id,kind,resource_key) DO UPDATE SET next_run_at=now()", rox_uuid::generate_uuid_v7(), link_id)
                .execute(&mut *tx).await.map_err(unavailable)?;
            sqlx::query!("INSERT INTO email_mailbox_watch_work(link_id) VALUES($1) ON CONFLICT(link_id) DO UPDATE SET next_run_at=now(),revision=email_mailbox_watch_work.revision+1,failures=0",link_id)
                .execute(&mut *tx).await.map_err(unavailable)?;
            for kind in ["contacts_catalog", "contacts_profile"] {
                sqlx::query!(
                    "INSERT INTO email_sync_streams(id,link_id,generation,kind,scope_id) VALUES ($1,$2,$3,$4,'address_book') ON CONFLICT DO NOTHING",
                    rox_uuid::generate_uuid_v7(),link_id,link.sync_generation,kind
                ).execute(&mut *tx).await.map_err(unavailable)?;
            }
            // Old leases cannot write into this generation. Organization commands
            // read provider state before every write, so the replacement grant
            // resumes them, with their pending state, instead of abandoning them.
            sqlx::query!(r#"
                UPDATE email_mailbox_commands SET generation = $2,lease_id = NULL,lease_until = NULL,
                    status = 'pending',available_at = now(),updated_at = now()
                WHERE link_id = $1 AND generation <> $2 AND status IN ('pending','running','confirming')
            "#,link_id,link.sync_generation).execute(&mut *tx).await.map_err(unavailable)?;
        }
        sqlx::query!("INSERT INTO email_link_initializations (attempt_id,actor_id,link_id) VALUES ($1,$2,$3)",request.attempt,request.actor.as_ref(),link_id)
            .execute(&mut *tx).await.map_err(unavailable)?;
        let event = serde_json::json!({"kind":"link_connected","actor_id":request.actor.as_ref(),"is_new":current.existing.is_none()});
        sqlx::query!("INSERT INTO email_projection_outbox (id,link_id,generation,payload) VALUES ($1,$2,$3,$4)",rox_uuid::generate_uuid_v7(),link_id,link.sync_generation,event)
            .execute(&mut *tx).await.map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        if restart {
            email_core::mailbox::progress::log_import_started(link_id, link.sync_generation);
        }
        email_outbound::mailbox_pg::parked_work_recovery::resume_link(&self.0, link_id).await;
        Ok(link_id)
    }
}
