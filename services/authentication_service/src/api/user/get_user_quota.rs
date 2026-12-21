use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use rox_user_id::user_id::RoxUserId;
use user_quota::UserQuota;

use crate::api::{context::ApiContext, permissions_extractor::DbPermissionsExtractor};

use shared_types::response::ErrorResponse;

/// Retrieves the user's storage byte quota contract (`storage_accounts`, 1 TB default)
/// and entity usage counts without capping active users at a legacy 10-document limit.
#[utoipa::path(
        get,
        path = "/user/quota",
        operation_id = "get_user_quota",
        responses(
            (status = 200, body=UserQuota),
            (status = 401, body=String),
            (status = 500, body=ErrorResponse),
        ),
    )]
#[tracing::instrument(skip(ctx, db_permissions), fields(user_id=?db_permissions.authorization.authorization.user.user_context.user_id))]
pub async fn handler(
    State(ctx): State<ApiContext>,
    db_permissions: DbPermissionsExtractor,
) -> Result<Response, Response> {
    let user_context = &db_permissions.authorization.authorization.user.user_context;

    let user_id = RoxUserId::parse_from_str(&user_context.user_id)
        .map_err(|e| {
            tracing::error!(error=?e, user_id=?user_context.user_id, "unable to parse user id");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    message: "unable to parse user id".into(),
                }),
            )
                .into_response()
        })?
        .lowercase();

    let quota = rox_db_client::user_quota::get_user_quota(&ctx.db, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error=?e, user_id=?user_context.user_id, "unable to get user quota");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        })?;

    Ok((StatusCode::OK, Json(quota)).into_response())
}

#[cfg(test)]
mod tests {
    use user_quota::{
        CreateUserQuotaRequest, DEFAULT_STORAGE_QUOTA_BYTES, UNLIMITED_ENTITY_QUOTA, UserQuota,
    };

    #[test]
    fn quota_payload_exposes_1tb_storage_contract_and_uncapped_documents() {
        let fallback = UserQuota::from(CreateUserQuotaRequest {
            documents: 18,
            ai_chat_messages: 5,
        });
        let json = serde_json::to_value(&fallback).expect("serialize UserQuota");
        assert_eq!(json["quota_bytes"], DEFAULT_STORAGE_QUOTA_BYTES);
        assert_eq!(json["used_bytes"], 0);
        assert_eq!(json["reserved_bytes"], 0);
        assert_eq!(json["available_bytes"], DEFAULT_STORAGE_QUOTA_BYTES);
        assert_eq!(json["max_documents"], UNLIMITED_ENTITY_QUOTA);
    }
}
