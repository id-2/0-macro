use axum::{
    extract::{self, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use comms_db_client::{
    channels::get_channels::get_org_channels,
    participants::remove_participant::{RemoveParticipantOptions, remove_participant},
};
use notification_core::ports::NotificationRepository;
use notification_outbound::repository::DbNotificationRepository;
use rox_user_id::user_id::RoxUserIdStr;
use shared_types::{authentication::webhooks::FusionAuthUserWebhook, user::UserInfo};
use sqlx::{Pool, Postgres};
use tracing::Instrument;
use {
    rox_authorization_inbound::InternalOnly, rox_authorization_inbound::RoxAuthorizationExtractor,
};

use crate::{
    api::context::{ApiContext, AuthorizationService},
    outbound::{
        closed_account_keys::CoreKeyRevoker,
        signup_recovery::{AccountDeletionGuard, AccountDeletionLockError},
    },
    service::{
        account_lifecycle::{
            AccountAccess, AccountClosure, ClosureState, LastAdmin, LifecycleError,
            SIGN_IN_DELETED, account_access, account_access_by_profile, account_access_by_rox_user,
            block_erasure, close_account, current_closure, erasure_receipts, mark_erased_in_tx,
            record_sign_in_deleted,
        },
        user::{
            closure_work::finish_closure,
            delete_user::{
                ErasureRunOutcome, erase_user_data_with_receipts, receipts_cover_required,
            },
        },
    },
};
use chrono::{DateTime, Duration, Utc};
use email_types::email::service::pubsub::LinkManagerSender;
use sqs_client::email::LinkManagerMessage;
use uuid::Uuid;

/// What the delete webhook must do for one FusionAuth id.
///
/// The directive is decided from durable lifecycle state, never from the mere
/// fact that FusionAuth deleted the user: a delayed or repeated webhook after
/// a restore must never erase, only close the account again, and erasure runs
/// only at/after the restore deadline for the current generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErasureDirective {
    /// Never closed, or restored since: nobody can sign in to it any more, so
    /// close the account first and stop live work.
    CloseFirst,
    /// Closed, current generation, due, and unblocked: run receipted erasure.
    Erase { generation: i64 },
    /// Do nothing: restored, erased, stale, not due, blocked, or account gone.
    Skip { reason: ErasureSkipReason },
}

/// Why an erasure-capable webhook takes no destructive action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErasureSkipReason {
    Restored,
    Erased,
    StaleGeneration,
    NotDue,
    Blocked,
    AccountGone,
}

/// Pure lifecycle decision behind [`decide_erasure`], unit-tested without a database.
pub(crate) fn decide_for_closure(
    closure: Option<&AccountClosure>,
    access: Option<&AccountAccess>,
    now: DateTime<Utc>,
) -> ErasureDirective {
    let Some(closure) = closure else {
        return ErasureDirective::CloseFirst;
    };
    if closure.state == ClosureState::Erased {
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::Erased,
        };
    }
    let Some(access) = access else {
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::AccountGone,
        };
    };
    if closure.state == ClosureState::Restored {
        if access.status != "closed" {
            return ErasureDirective::CloseFirst;
        }
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::Restored,
        };
    }
    if access.access_generation != closure.generation {
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::StaleGeneration,
        };
    }
    if now < closure.restore_deadline {
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::NotDue,
        };
    }
    if closure.erasure_blocked_reason.is_some() {
        return ErasureDirective::Skip {
            reason: ErasureSkipReason::Blocked,
        };
    }
    ErasureDirective::Erase {
        generation: closure.generation,
    }
}

/// Loads the closure and access rows and applies [`decide_for_closure`].
pub(crate) async fn decide_erasure(
    db: &Pool<Postgres>,
    account_id: Uuid,
) -> Result<ErasureDirective, LifecycleError> {
    let closure = current_closure(db, account_id).await?;
    let access = account_access(db, account_id).await?;
    Ok(decide_for_closure(
        closure.as_ref(),
        access.as_ref(),
        Utc::now(),
    ))
}

/// Maps a FusionAuth user id to its lifecycle account through
/// `account_user_links` (by legacy `rox_user` id, then by profile id).
async fn resolve_erasure_account(
    db: &Pool<Postgres>,
    fusionauth_user_id: Uuid,
    profile_ids: &[String],
) -> Result<Option<Uuid>, LifecycleError> {
    if let Some(access) = account_access_by_rox_user(db, fusionauth_user_id).await? {
        return Ok(Some(access.account_id));
    }
    for profile_id in profile_ids {
        if let Some(access) = account_access_by_profile(db, profile_id).await? {
            return Ok(Some(access.account_id));
        }
    }
    Ok(None)
}

/// Delete user webhook
#[tracing::instrument(
    skip(ctx, req, _internal_authorization),
    fields(
        event_id = %req.event.id,
        event_type = %req.event.event_type,
        email = %req.event.user.email,
        fusionauth_user_id = %req.event.user.id,
    )
)]
pub async fn handler(
    State(ctx): State<ApiContext>,
    _internal_authorization: RoxAuthorizationExtractor<AuthorizationService, InternalOnly>,
    extract::Json(req): extract::Json<FusionAuthUserWebhook>,
) -> Result<Response, Response> {
    tracing::info!("received FusionAuth delete user webhook");
    let start_time = std::time::Instant::now();
    let fusionauth_user_id = req.event.user.id;

    // if fusionauth_user_id is part of an account_merge_request, return early as we are in
    // the process of merging the accounts
    if rox_db_client::account_merge_request::check_merge_request_for_to_merge_rox_user_id(
        &ctx.db,
        &fusionauth_user_id,
    )
    .await
    .map_err(|e| {
        tracing::error!(error=?e, "unable to check for an account merge request");
        (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    })?
    .is_some()
    {
        tracing::info!(
            "account merge request exists, skipping deletion since we will handle merging accounts"
        );
        return Ok(StatusCode::OK.into_response());
    }

    let fusionauth_user_uuid = rox_uuid::string_to_uuid(&fusionauth_user_id).map_err(|e| {
        tracing::error!(error=?e, "invalid FusionAuth user id in delete webhook");
        (StatusCode::BAD_REQUEST, e.to_string()).into_response()
    })?;

    // Share the per-account exclusion guard with signup recovery before reading
    // profile IDs so an in-flight deletion and a replacement signup cannot race
    // on shared `macro|<email>` profile IDs. Awaits a replica concurrency permit
    // (holding no DB connection while queued) so overflow deletions are queued
    // rather than discarded with 503, since FusionAuth does not redeliver.
    let deletion_guard = AccountDeletionGuard::acquire(&ctx.db, fusionauth_user_uuid)
        .await
        .map_err(|e| {
            let status = match &e {
                AccountDeletionLockError::AlreadyInProgress => StatusCode::CONFLICT,
                AccountDeletionLockError::SemaphoreClosed
                | AccountDeletionLockError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            };
            tracing::warn!(error=?e, "unable to acquire account deletion guard");
            (status, e.to_string()).into_response()
        })?;

    let result = async {
        let rox_user =
            match rox_db_client::rox_user::get_rox_user(&ctx.db, &fusionauth_user_id).await {
                Ok(user) => Some(user),
                // The legacy profile row may already be gone (retry after completion
                // or manual cleanup): the lifecycle decision below still guards erasure.
                Err(error)
                    if matches!(
                        error.downcast_ref::<sqlx::Error>(),
                        Some(sqlx::Error::RowNotFound)
                    ) =>
                {
                    tracing::info!(
                        "macro user not found; resolving account through lifecycle links"
                    );
                    None
                }
                Err(error) => {
                    tracing::error!(error=?error, "unable to get macro user");
                    return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
                }
            };

        let user_ids: Vec<String> =
            rox_db_client::user::get::get_user_profiles_by_fusionauth_user_id(
                &ctx.db,
                &fusionauth_user_id,
            )
            .await
            .map_err(|e| {
                tracing::error!(error=?e, "unable to get user profiles for FusionAuth user");
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
            })?;

        // FusionAuth does not redeliver this event: `user.delete.complete` is
        // non-transactional, so a failure here is reported but never retried.
        // Inbox removal has its own sweep in `email_refresh_handler`.
        delete_user(ctx, rox_user, fusionauth_user_id, user_ids)
            .await
            .map_err(|error| {
                tracing::error!(error=?error, "unable to complete user deletion; FusionAuth does not retry");
                StatusCode::INTERNAL_SERVER_ERROR.into_response()
            })?;

        tracing::info!(
            elapsed_ms = start_time.elapsed().as_millis() as u64,
            "completed FusionAuth delete user webhook"
        );

        Ok(StatusCode::OK.into_response())
    }
    .await;

    deletion_guard.release().await;

    result
}

#[tracing::instrument(
    skip(ctx, rox_user, fusionauth_user_id, user_ids),
    fields(
        fusionauth_user_id = %fusionauth_user_id,
        stripe_customer_id = ?rox_user.as_ref().and_then(|user| user.stripe_customer_id.clone()),
        user_ids = ?user_ids,
        profile_count = user_ids.len(),
    ),
    err
)]
async fn delete_user(
    ctx: ApiContext,
    rox_user: Option<rox_db_client::rox_user::RoxUser>,
    fusionauth_user_id: String,
    user_ids: Vec<String>,
) -> anyhow::Result<()> {
    tracing::info!("resolving account for FusionAuth delete webhook");
    let fusionauth_uuid = rox_uuid::string_to_uuid(&fusionauth_user_id)
        .map_err(|error| anyhow::anyhow!("invalid FusionAuth user id: {error}"))?;
    let Some(account_id) = resolve_erasure_account(&ctx.db, fusionauth_uuid, &user_ids)
        .await
        .map_err(|error| anyhow::anyhow!("unable to resolve erasure account: {error}"))?
    else {
        tracing::warn!(
            "no lifecycle account for FusionAuth user; nothing lifecycle-managed to close or erase"
        );
        return Ok(());
    };

    let directive = decide_erasure(&ctx.db, account_id)
        .await
        .map_err(|error| anyhow::anyhow!("unable to decide erasure: {error}"))?;
    let generation = match directive {
        ErasureDirective::Skip { reason } => {
            tracing::info!(
                ?reason,
                "skipping delete webhook: lifecycle state forbids erasure"
            );
            if reason != ErasureSkipReason::NotDue {
                return Ok(());
            }
            let recorded = record_sign_in_deleted(&ctx.db, account_id)
                .await
                .map_err(|error| {
                    anyhow::anyhow!("unable to record the deleted sign-in: {error}")
                })?;
            if recorded {
                return Ok(());
            }
            // The account was restored after the decision above.
            return close_account_first(&ctx, account_id, &user_ids).await;
        }
        ErasureDirective::CloseFirst => {
            return close_account_first(&ctx, account_id, &user_ids).await;
        }
        ErasureDirective::Erase { generation } => {
            tracing::info!(generation, "closure is due: running receipted erasure");
            generation
        }
    };

    // Everything below runs only for a due closure. Best-effort cleanups first,
    // then the receipted gateway run, receipt verification, and the mark.

    // Enqueue email link deletion via the link manager queue
    tokio::spawn({
        let sqs_client = ctx.sqs_client.clone();
        let fusionauth_user_id = fusionauth_user_id.clone();
        async move {
            let message = LinkManagerMessage::DeleteUser {
                fusionauth_user_id: fusionauth_user_id.clone(),
            };
            match sqs_client
                .enqueue_link_manager_notification(message, LinkManagerSender::Event)
                .await
            {
                Ok(_) => tracing::info!("enqueued email link deletion"),
                Err(e) => {
                    tracing::error!(error=?e, "unable to enqueue email link deletion");
                }
            }
        }
        .in_current_span()
    });

    tokio::spawn({
        let user_ids = user_ids.clone();
        let sqs_client = ctx.sqs_client.clone();
        async move {
            for user_id in user_ids {
                match sqs_client
                    .send_message_to_search_event_queue(
                        sqs_client::search::SearchQueueMessage::RemoveUserProfile(
                            user_id.clone(),
                        ),
                    )
                    .await
                {
                    Ok(_) => {
                        tracing::info!(user_id, "enqueued user profile removal from search");
                    }
                    Err(e) => {
                        tracing::error!(error=?e, user_id, "unable to send delete user message to search event queue");
                    }
                }
            }
        }
        .in_current_span()
    });

    // `user_ids` are `User.id` profile ids (`macro|<email>`), so look them up by
    // id rather than by the email column.
    let user_info_futures = user_ids
        .clone()
        .into_iter()
        .map(|user_id| {
            let db = ctx.db.clone();
            async move {
                let result = rox_db_client::user::get::get_user_profile(&db, &user_id).await;
                (user_id, result)
            }
        })
        .collect::<Vec<_>>();

    // Await all futures concurrently
    let user_info_results = futures::future::join_all(user_info_futures).await;

    // Lookups are best-effort: a profile whose info cannot be loaded still has
    // its durable data deleted below, but skips the cache/channel/notification
    // cleanup, so record which ones were skipped.
    let user_infos: Vec<UserInfo> = user_info_results
        .into_iter()
        .filter_map(|(user_id, result)| {
            result
                .inspect_err(|e| {
                    tracing::error!(error=?e, user_id, "unable to load user info; skipping channel and notification cleanup for this profile");
                })
                .ok()
        })
        .collect();
    tracing::info!(
        loaded_profile_count = user_infos.len(),
        "loaded user info for profiles"
    );

    // RoxCache deletion (sessions must stop at closure and at erasure).
    spawn_redis_session_clear(&ctx, user_ids.clone());

    // Remove user from organization channels
    tokio::spawn(
        {
            let db = ctx.db.clone();
            let user_infos = user_infos.clone();
            async move {
                for user_info in user_infos {
                    let user_id = user_info.id.clone();
                    // TODO: create delete user endpoint in comms service and handle removing this user and
                    // deleting all of their channels. Keep the messages for now.
                    let Some(org_id) = user_info.organization_id else {
                        tracing::info!(user_id, "user has no organization; no organization channels to leave");
                        continue;
                    };
                    match remove_user_from_org_channels(&db, &user_id, org_id as i64).await {
                        Ok(channel_count) => {
                            tracing::info!(user_id, organization_id = org_id, channel_count, "removed user from organization channels");
                        }
                        Err(err) => {
                            tracing::error!(error=?err, user_id, organization_id = org_id, "unable to remove user from org channels");
                        }
                    }
                }
            }
        }
        .in_current_span(),
    );

    // Delete user notifications directly from the database
    // TODO: technically we should be calling into the notification service here
    // but since the service method would just be a straight passthrough to the repo, this is simpler than plumbing the entire service down
    tokio::spawn(
        {
            let user_infos = user_infos.clone();
            let notification_repo = DbNotificationRepository::new(ctx.db.clone());
            async move {
                for user_info in user_infos {
                    let user_id = user_info.id.clone();
                    match RoxUserIdStr::parse_from_str(&user_id) {
                        Ok(rox_user_id) => {
                            match notification_repo
                                .delete_all_user_notifications(rox_user_id)
                                .await
                            {
                                Ok(_) => tracing::info!(user_id, "deleted user notifications"),
                                Err(e) => {
                                    tracing::error!(error=?e, user_id, "unable to delete user notifications");
                                }
                            }
                        }
                        Err(e) => {
                            tracing::error!(error=?e, user_id, "unable to parse user id for notification cleanup");
                        }
                    }
                }
            }
        }
        .in_current_span(),
    );

    // Use the authoritative profile ids, not the best-effort user-info lookups.
    let users = user_ids
        .iter()
        .map(|id| RoxUserIdStr::try_from(id.clone()))
        .collect::<Result<Vec<_>, _>>()?;
    let start_time = std::time::Instant::now();
    let mut conn = ctx
        .db
        .acquire()
        .await
        .map_err(|error| anyhow::anyhow!("unable to acquire db connection: {error}"))?;
    let outcome = erase_user_data_with_receipts(
        ctx.user_deletion.as_ref(),
        &mut conn,
        &account_id,
        &users,
        generation,
    )
    .await
    .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    match outcome {
        ErasureRunOutcome::Complete => {
            let receipts = erasure_receipts(&ctx.db, account_id, generation)
                .await
                .map_err(|error| anyhow::anyhow!("unable to read erasure receipts: {error}"))?;
            if !receipts_cover_required(&receipts) {
                return Err(anyhow::anyhow!(
                    "required erasure receipts are missing or unsuccessful; refusing to mark erased"
                ));
            }
            match mark_erased_in_tx(&mut conn, account_id, generation, Utc::now()).await {
                Ok(closure) => {
                    tracing::info!(
                        erased_at = ?closure.erased_at,
                        elapsed_ms = start_time.elapsed().as_millis() as u64,
                        "marked account erased after verified receipts"
                    );
                }
                // A concurrent run already finished: erasure is idempotent.
                Err(LifecycleError::AlreadyErased) => {
                    tracing::info!("closure already erased by a concurrent run");
                }
                // An owner blocked erasure concurrently with the run.
                Err(LifecycleError::ErasureBlocked(reason)) => {
                    tracing::info!(
                        reason = %reason,
                        "erasure blocked concurrently with the run; leaving closure for owner review"
                    );
                    return Ok(());
                }
                Err(error) => {
                    return Err(anyhow::anyhow!("unable to mark closure erased: {error}"));
                }
            }
            // FusionAuth deletion is deferred to erasure time: delete the user
            // now that the data is erased, tolerating an already-gone user.
            match ctx.auth_client.delete_user(&fusionauth_user_id).await {
                Ok(()) => tracing::info!("deleted FusionAuth user at erasure time"),
                Err(fusionauth::error::FusionAuthClientError::UserDoesNotExist) => {
                    tracing::info!("FusionAuth user already gone at erasure time");
                }
                Err(error) => {
                    return Err(anyhow::anyhow!("unable to delete FusionAuth user: {error}"));
                }
            }
        }
        ErasureRunOutcome::Blocked { service, reason } => {
            let review_at = Utc::now() + Duration::days(7);
            block_erasure(&mut conn, account_id, generation, &reason, Some(review_at))
                .await
                .map_err(|error| anyhow::anyhow!("unable to record erasure block: {error}"))?;
            tracing::warn!(
                service,
                reason = %reason,
                "erasure blocked pending owner review; closure stays closed"
            );
        }
        ErasureRunOutcome::Failed { service } => {
            return Err(anyhow::anyhow!(
                "erasure step {service} failed; closure stays closed for retry"
            ));
        }
    }

    Ok(())
}

/// Clears cached sessions for the profiles in the background. Best-effort:
/// delivery is not receipted and a failure never blocks closure or erasure.
fn spawn_redis_session_clear(ctx: &ApiContext, user_ids: Vec<String>) {
    tokio::spawn(
        {
            let redis_client = ctx.rox_cache_client.clone();
            async move {
                for user_id in user_ids {
                    match redis_client.delete_user(&user_id).await {
                        Ok(_) => tracing::info!(user_id, "deleted user session from cache"),
                        Err(e) => {
                            tracing::error!(error=?e, user_id, "unable to delete user from redis");
                        }
                    }
                }
            }
        }
        .in_current_span(),
    );
}

/// Closes an account that is still open (e.g. the FusionAuth user was deleted
/// outside self-delete, or after a restore) and ends its live work. Idempotent:
/// for an already-closed account only the work that hasn't ended yet is repeated.
#[tracing::instrument(skip(ctx, user_ids), fields(account_id = %account_id), err)]
async fn close_account_first(
    ctx: &ApiContext,
    account_id: Uuid,
    user_ids: &[String],
) -> anyhow::Result<()> {
    let closed = close_account(
        &ctx.db,
        &ctx.admin_sources,
        account_id,
        SIGN_IN_DELETED,
        None,
        LastAdmin::Report,
    )
    .await;
    match closed {
        Ok(closed) => {
            tracing::info!(
                generation = closed.access_generation,
                already_closed = closed.already_closed,
                "account closed from delete webhook"
            );
            // Its span has any error, and the sweep repeats what is left.
            let _ = finish_closure(
                &ctx.db,
                ctx.user_deletion.as_ref(),
                &CoreKeyRevoker,
                account_id,
                closed.closure.generation,
            )
            .await;
        }
        // No lifecycle row for this account: nothing lifecycle-managed exists,
        // so there is nothing to close and nothing to erase.
        Err(LifecycleError::AccountNotFound) => {
            tracing::warn!("closure requested for unknown account; skipping");
            return Ok(());
        }
        Err(error) => {
            return Err(anyhow::anyhow!("unable to close account: {error}"));
        }
    }
    spawn_redis_session_clear(ctx, user_ids.to_vec());

    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::service::{account_lifecycle::restore_account, owner_admins::sources::AdminSources};

    fn test_closure(
        state: ClosureState,
        generation: i64,
        deadline_offset: Duration,
        blocked: bool,
    ) -> AccountClosure {
        let now = Utc::now();
        AccountClosure {
            account_id: Uuid::now_v7(),
            state,
            generation,
            reason: "test".to_owned(),
            actor_account_id: None,
            closed_at: now - Duration::days(40),
            restore_deadline: now + deadline_offset,
            restored_at: None,
            erased_at: None,
            erasure_blocked_reason: blocked.then(|| "untied shared team resources".to_owned()),
            erasure_review_at: None,
        }
    }

    fn test_access(account_id: Uuid, status: &str, generation: i64) -> AccountAccess {
        AccountAccess {
            account_id,
            status: status.to_owned(),
            access_generation: generation,
        }
    }

    #[test]
    fn missing_closure_closes_first() {
        assert_eq!(
            decide_for_closure(None, None, Utc::now()),
            ErasureDirective::CloseFirst
        );
    }

    #[test]
    fn due_current_closure_erases() {
        let closure = test_closure(ClosureState::Closed, 5, Duration::hours(-1), false);
        let access = test_access(closure.account_id, "closed", 5);
        assert_eq!(
            decide_for_closure(Some(&closure), Some(&access), Utc::now()),
            ErasureDirective::Erase { generation: 5 }
        );
    }

    #[test]
    fn restored_and_erased_closures_never_erase() {
        let now = Utc::now();
        for state in [ClosureState::Restored, ClosureState::Erased] {
            let closure = test_closure(state, 6, Duration::hours(-1), false);
            let access = test_access(closure.account_id, "closed", 6);
            let expected = if state == ClosureState::Restored {
                ErasureSkipReason::Restored
            } else {
                ErasureSkipReason::Erased
            };
            assert_eq!(
                decide_for_closure(Some(&closure), Some(&access), now),
                ErasureDirective::Skip { reason: expected }
            );
        }
    }

    #[test]
    fn a_restored_account_that_is_open_closes_again() {
        let closure = test_closure(ClosureState::Restored, 6, Duration::hours(-1), false);
        for status in ["active", "suspended"] {
            let access = test_access(closure.account_id, status, 6);
            assert_eq!(
                decide_for_closure(Some(&closure), Some(&access), Utc::now()),
                ErasureDirective::CloseFirst,
                "{status}"
            );
        }
        assert_eq!(
            decide_for_closure(Some(&closure), None, Utc::now()),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::AccountGone
            }
        );
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn a_restored_account_closes_when_its_sign_in_is_deleted(db: Pool<Postgres>) {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'active', 'rox_pilot')",
        )
        .bind(id)
        .execute(&db)
        .await
        .unwrap();
        let admins = AdminSources::default();
        let first = close_account(&db, &admins, id, "self_delete", None, LastAdmin::Refuse)
            .await
            .unwrap();
        let restored = restore_account(&db, id, None).await.unwrap();

        assert_eq!(
            decide_erasure(&db, id).await.unwrap(),
            ErasureDirective::CloseFirst
        );
        let again = close_account(&db, &admins, id, SIGN_IN_DELETED, None, LastAdmin::Report)
            .await
            .unwrap();
        assert!(!again.already_closed);
        assert!(again.closure.generation > restored.generation);
        assert!(again.closure.restore_deadline >= first.closure.restore_deadline);
        assert_eq!(again.closure.reason, SIGN_IN_DELETED);
        // A repeated webhook neither erases the account nor closes it once more.
        assert_eq!(
            decide_erasure(&db, id).await.unwrap(),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::NotDue
            }
        );
    }

    #[test]
    fn stale_generation_after_restore_never_erases() {
        // Delayed webhook read generation 5, but restore bumped access to 6.
        let closure = test_closure(ClosureState::Closed, 5, Duration::hours(-1), false);
        let access = test_access(closure.account_id, "active", 6);
        assert_eq!(
            decide_for_closure(Some(&closure), Some(&access), Utc::now()),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::StaleGeneration
            }
        );
    }

    #[test]
    fn closure_inside_the_window_is_not_due() {
        let closure = test_closure(ClosureState::Closed, 5, Duration::hours(1), false);
        let access = test_access(closure.account_id, "closed", 5);
        assert_eq!(
            decide_for_closure(Some(&closure), Some(&access), Utc::now()),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::NotDue
            }
        );
    }

    #[test]
    fn blocked_and_missing_account_skip_erasure() {
        let blocked = test_closure(ClosureState::Closed, 5, Duration::hours(-1), true);
        let blocked_access = test_access(blocked.account_id, "closed", 5);
        assert_eq!(
            decide_for_closure(Some(&blocked), Some(&blocked_access), Utc::now()),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::Blocked
            }
        );

        let closed = test_closure(ClosureState::Closed, 5, Duration::hours(-1), false);
        assert_eq!(
            decide_for_closure(Some(&closed), None, Utc::now()),
            ErasureDirective::Skip {
                reason: ErasureSkipReason::AccountGone
            }
        );
    }
}

/// Removes a user from all organization channels.
///
/// Returns the number of organization channels the user was removed from.
async fn remove_user_from_org_channels(
    db: &Pool<Postgres>,
    user_id: &str,
    org_id: i64,
) -> anyhow::Result<usize> {
    let org_channels = get_org_channels(db, &org_id).await?;

    for channel in org_channels.iter() {
        remove_participant(
            db,
            RemoveParticipantOptions {
                channel_id: &channel.id,
                user_id,
            },
        )
        .await?;
    }

    Ok(org_channels.len())
}
