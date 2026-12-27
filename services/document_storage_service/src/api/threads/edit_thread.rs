use crate::api::context::ApiContext;
use crate::api::context::{AuthorizationService, EntityAccessService};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, extract};
use entity_access_core::models::EntityPermission;
use entity_access_inbound::axum_extractors::ProjectBodyAccessLevelExtractorV2;
use entity_access_inbound::axum_extractors::ThreadAccessLevelExtractor;
use permissions_types::share_permission::access_level::{
    AccessLevel, EditAccessLevel, OwnerAccessLevel,
};
use rox_db_client::share_permission::edit::edit_thread_permission;
use rox_middleware::cloud_storage::thread::ensure_thread_exists::insert_thread_share_permissions;
use shared_types::response::{
    ErrorResponse, GenericErrorResponse, GenericSuccessResponse, SuccessResponse,
};
use {
    rox_authorization_inbound::RoxAuthorizationExtractor, rox_authorization_inbound::UserOrInternal,
};

#[derive(serde::Deserialize)]
pub struct ThreadParams {
    pub thread_id: String,
}

#[derive(serde::Serialize, serde::Deserialize, Debug, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchThreadRequestV2 {
    /// The new project that the thread will belong to.
    pub project_id: Option<String>,
    /// The share permissions for the thread.
    pub share_permission:
        Option<permissions_types::share_permission::UpdateSharePermissionRequestV2>,
}

/// Edits the share permissions of a thread.
#[utoipa::path(
    tag = "threads",
    patch,
    operation_id="edit_thread_v2",
    path = "/threads/{thread_id}",
    params(
            ("thread_id" = String, Path, description = "thread ID")
    ),
    request_body = PatchThreadRequestV2,
    responses(
            (status = 200, body=SuccessResponse),
            (status = 401, body=GenericErrorResponse),
            (status = 500, body=GenericErrorResponse),
    )
)]
#[tracing::instrument(skip(ctx, user, project, thread_access), fields(user_id=?user.authorization.user.rox_user_id))]
pub async fn edit_thread_handler(
    thread_access: ThreadAccessLevelExtractor<
        OwnerAccessLevel,
        EntityAccessService,
        AuthorizationService,
    >,
    State(ctx): State<ApiContext>,
    user: RoxAuthorizationExtractor<AuthorizationService, UserOrInternal>,
    extract::Path(ThreadParams { thread_id }): extract::Path<ThreadParams>,
    project: ProjectBodyAccessLevelExtractorV2<
        EditAccessLevel,
        PatchThreadRequestV2,
        EntityAccessService,
        AuthorizationService,
    >,
) -> Result<Response, Response> {
    let req = project.into_inner();

    // A scoped session shares nothing; this route's path can't say whether
    // its body does.
    if let Err(refused) = agent_attribution::context::refuse_sharing(req.share_permission.is_some())
    {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse {
                message: refused.to_string().into(),
            }),
        )
            .into_response());
    }

    // A public link outlasts an account manager's access and reaches anybody.
    if req
        .share_permission
        .as_ref()
        .is_some_and(|share| share.opens_public_link())
    {
        rox_authorization_inbound::refuse_account_manager(&user.authorization.user)
            .map_err(IntoResponse::into_response)?;
    }

    let access_level = match thread_access.entity_access_receipt.entity_permission() {
        EntityPermission::AccessLevel { access_level } => *access_level,
        _ => AccessLevel::Owner,
    };

    if req.project_id.is_some() && access_level != AccessLevel::Owner {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                message: "you do not have valid permissions to move this item".into(),
            }),
        )
            .into_response());
    }

    if req.share_permission.is_some() && access_level != AccessLevel::Owner {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                message: "you do not have valid permission to modify share permissions".into(),
            }),
        )
            .into_response());
    }

    if let Some(share_permission) = req.share_permission {
<<<<<<< HEAD
        edit_thread_share_permission(
            &ctx.db,
            &thread_id,
||||||| 969dd62ca1
        let mut tx = ctx.db.begin().await.map_err(|e| {
            tracing::error!(error=?e, "unable to edit thread");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    message: "unable to edit thread".into(),
                }),
            )
                .into_response()
        })?;

        edit_thread_permission(
            &mut tx,
            &rox_uuid::string_to_uuid(&thread_id).unwrap(),
=======
        let thread_uuid = rox_uuid::string_to_uuid(&thread_id).map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    message: "invalid thread id".into(),
                }),
            )
                .into_response()
        })?;
        // Synced threads get their share permission on first share; only an
        // owner, authorized above, gets this far.
        let thread_context = insert_thread_share_permissions(&ctx.db, &thread_id)
            .await
            .map_err(|e| {
                tracing::error!(error=?e, "unable to ensure thread share permissions");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse {
                        message: "unable to edit thread".into(),
                    }),
                )
                    .into_response()
            })?;

        let mut tx = ctx.db.begin().await.map_err(|e| {
            tracing::error!(error=?e, "unable to edit thread");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    message: "unable to edit thread".into(),
                }),
            )
                .into_response()
        })?;

        edit_thread_permission(
            &mut tx,
            &thread_uuid,
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
            &thread_context.share_permission_id,
            &share_permission,
            &user.authorization.user.rox_user_id,
        )
        .await?;
    }

    Ok((
        StatusCode::OK,
        Json(SuccessResponse {
            error: false,
            data: GenericSuccessResponse::default(),
        }),
    )
        .into_response())
}

async fn edit_thread_share_permission(
    db: &sqlx::PgPool,
    thread_id: &str,
    share_permission_id: &str,
    share_permission: &permissions_types::share_permission::UpdateSharePermissionRequestV2,
    actor: &rox_user_id::user_id::RoxUserIdStr<'_>,
) -> Result<(), Response> {
    let mut tx = db.begin().await.map_err(|e| {
        tracing::error!(error=?e, "unable to edit thread");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                message: "unable to edit thread".into(),
            }),
        )
            .into_response()
    })?;

    edit_thread_permission(
        &mut tx,
        &rox_uuid::string_to_uuid(thread_id).unwrap(),
        share_permission_id,
        share_permission,
        actor,
    )
    .await
    .map_err(|e| {
        tracing::error!(error=?e, "unable to update thread share permissions");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                message: "unable to update thread share permissions".into(),
            }),
        )
            .into_response()
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!(error=?e, "unable to edit thread");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                message: "unable to edit thread".into(),
            }),
        )
            .into_response()
    })?;
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;
    use permissions_types::share_permission::{LinkShare, access_level::AccessLevel};
    use rox_user_id::user_id::RoxUserIdStr;

    async fn migrate_for_test(pool: &sqlx::PgPool) {
        let migrations = rox_db_migrator::ROX_DB_MIGRATIONS
            .iter()
            .map(|migration| {
                let mut migration = migration.clone();
                if migration.version == 20261110150956
                    && migration.description == "rox mailbox handles"
                {
                    migration.version = 20261110150959;
                }
                migration
            })
            .collect::<Vec<_>>();
        sqlx::migrate::Migrator {
            migrations: std::borrow::Cow::Owned(migrations),
            ..sqlx::migrate::Migrator::DEFAULT
        }
        .run(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = false)]
    async fn edit_thread_share_permission_commits_the_supplied_actor_audit(
        pool: sqlx::PgPool,
    ) -> anyhow::Result<()> {
        migrate_for_test(&pool).await;
        let thread_id = uuid::Uuid::now_v7();
        let permission_id = thread_id.to_string();
        sqlx::query("INSERT INTO \"SharePermission\" (id) VALUES ($1)")
            .bind(&permission_id)
            .execute(&pool)
            .await?;
        let actor = RoxUserIdStr::parse_from_str("macro|rest-thread@example.com")?;

        edit_thread_share_permission(
            &pool,
            &thread_id.to_string(),
            &permission_id,
            &permissions_types::share_permission::UpdateSharePermissionRequestV2 {
                link_share: Some(Some(LinkShare::Public)),
                link_share_access_level: Some(Some(AccessLevel::Edit)),
                team_share_access_level: None,
                channel_share_permissions: None,
            },
            &actor,
        )
        .await
        .expect("thread permission update commits");

        let audit_actor: String = sqlx::query_scalar(
            "SELECT actor_id FROM enterprise_audit WHERE resource_id = $1 AND action = 'share_link_create'",
        )
        .bind(thread_id.to_string())
        .fetch_one(&pool)
        .await?;
        assert_eq!(audit_actor, actor.as_ref());
        Ok(())
    }
}
