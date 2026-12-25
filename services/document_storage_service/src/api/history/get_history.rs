use crate::api::context::{ApiContext, AuthorizationService};
use crate::model::response::history::GetUserHistoryResponse;
use axum::extract::State;
use axum::{Extension, http::StatusCode, response::IntoResponse};
use entity_access_outbound::documents_withheld_from_agent;
use rox_user_id::user_id::RoxUserIdStr;
use shared_types::item::Item;
use shared_types::response::{GenericErrorResponse, GenericResponse};
use shared_types::version::ApiVersionEnum;
use {
    rox_authorization_inbound::RoxAuthorizationExtractor, rox_authorization_inbound::UserOrInternal,
};

/// `history` without the documents their owners now keep from the agent
/// `user` names; a person's history is left as it is.
async fn without_withheld(
    db: &sqlx::PgPool,
    user: &RoxUserIdStr<'_>,
    mut history: Vec<Item>,
) -> Result<Vec<Item>, sqlx::Error> {
    if !user.is_agent_account() {
        return Ok(history);
    }
    let documents: Vec<String> = history
        .iter()
        .filter_map(|item| match item {
            Item::Document(document) => Some(document.document_id.clone()),
            _ => None,
        })
        .collect();
    let withheld = documents_withheld_from_agent(db, user, &documents).await?;
    history.retain(|item| {
        !matches!(item, Item::Document(document) if withheld.contains_key(&document.document_id))
    });
    Ok(history)
}

/// Gets the users history
#[utoipa::path(
        get,
        path = "/history",
        responses(
            (status = 200, body=GetUserHistoryResponse),
            (status = 401, body=GenericErrorResponse),
            (status = 500, body=GenericErrorResponse),
        )
    )]
#[tracing::instrument(skip(ctx, user), fields(user_id=?user.authorization.user.rox_user_id))]
pub async fn get_history_handler(
    State(ctx): State<ApiContext>,
    api_version: Extension<ApiVersionEnum>,
    user: RoxAuthorizationExtractor<AuthorizationService, UserOrInternal>,
) -> impl IntoResponse {
    tracing::info!("get_history_handler");

    let history = match rox_db_client::history::get_user_history(
        &ctx.db,
        user.authorization.user.rox_user_id.as_ref(),
    )
    .await
    {
        Ok(history) => history,
        Err(e) => {
            tracing::error!(error=?e, user_id=?user.authorization.user.rox_user_id, "unable to get history");
            return GenericResponse::builder()
                .message("unable to get history")
                .is_error(true)
                .send(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let history =
        match without_withheld(&ctx.db, &user.authorization.user.rox_user_id, history).await {
            Ok(history) => history,
            Err(e) => {
                tracing::error!(error=?e, "unable to check history against agent levels");
                return GenericResponse::builder()
                    .message("unable to get history")
                    .is_error(true)
                    .send(StatusCode::INTERNAL_SERVER_ERROR);
            }
        };

    GenericResponse::builder()
        .data(&history)
        .send(StatusCode::OK)
}
