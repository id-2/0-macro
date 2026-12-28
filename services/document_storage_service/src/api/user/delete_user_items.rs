use crate::api::context::{ApiContext, AuthorizationService};
use ai_chat_core::events::{ChatMacroEvent, ChatPermanentlyDeletedMetadata};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use documents_core::events::{DocumentMacroEvent, DocumentPurgedMetadata};
use folder_core::events::{ProjectMacroEvent, ProjectPermanentlyDeletedMetadata};
use model_owner::Owner;
use rox_event_broker_core::{EventBrokerError, RoxEventBroker};
use shared_types::response::{EmptyResponse, GenericErrorResponse};
use {
    rox_authorization_inbound::InternalOnly, rox_authorization_inbound::RoxAuthorizationExtractor,
};

#[cfg(test)]
mod test;

/// Announce the purged rows, so no consumer keeps them: search holds their
/// names and text until told. The rows are gone, so a failure is only logged.
fn publish_purged_items<B: RoxEventBroker>(
    broker: &B,
    owner: &Owner,
    document_ids: &[String],
    chat_ids: Vec<String>,
    project_ids: Vec<String>,
) {
    let log_failure = |id: &str, error: EventBrokerError| {
        tracing::error!(?error, %id, "unable to enqueue purge event of a deleted account's item");
    };
    for document_id in document_ids {
        let event = DocumentMacroEvent::purged(
            document_id.clone(),
            DocumentPurgedMetadata {
                document_id: document_id.clone(),
            },
        );
        if let Err(error) = broker.send_event(&event) {
            log_failure(document_id, error);
        }
    }
    for chat_id in chat_ids {
        let event = ChatMacroEvent::permanently_deleted(ChatPermanentlyDeletedMetadata {
            chat_id: chat_id.clone(),
            actor_user_id: None,
            project_id: None,
        });
        if let Err(error) = broker.send_event(&event) {
            log_failure(&chat_id, error);
        }
    }
    for project_id in project_ids {
        let event = ProjectMacroEvent::permanently_deleted(
            project_id.clone(),
            ProjectPermanentlyDeletedMetadata {
                project_id: project_id.clone(),
                owner: owner.clone(),
                actor_user_id: None,
                parent_project_id: None,
                purged_project_ids: vec![project_id.clone()],
                purged_document_ids: Vec::new(),
                purged_chat_ids: Vec::new(),
            },
        );
        if let Err(error) = broker.send_event(&event) {
            log_failure(&project_id, error);
        }
    }
}

#[derive(serde::Deserialize)]
pub struct Params {
    pub user_id: String,
}

/// deletes the users items
#[utoipa::path(
        delete,
        path = "/users/{user_id}/items",
        operation_id = "delete_user_items",
        params(
            ("user_id" = String, Path, description = "ID of the user")
        ),
        responses(
            (status = 200, body=EmptyResponse),
            (status = 401, body=GenericErrorResponse),
            (status = 500, body=GenericErrorResponse),
        )
    )]
#[tracing::instrument(skip(ctx, _auth))]
pub async fn delete_user_items_handler(
    State(ctx): State<ApiContext>,
    _auth: RoxAuthorizationExtractor<AuthorizationService, InternalOnly>,
    Path(Params { user_id }): Path<Params>,
) -> Result<Response, Response> {
    tracing::info!("deleting user dss items");
    // Checked before anything is deleted: the purge events name the owner.
    let owner = Owner::from_principal_str(&user_id).map_err(|e| {
        tracing::error!(error=?e, "the items' owner is not a principal");
        (StatusCode::INTERNAL_SERVER_ERROR).into_response()
    })?;
    let mut transaction = ctx.db.begin().await.map_err(|e| {
        tracing::error!(error=?e, "failed to begin transaction");
        (StatusCode::INTERNAL_SERVER_ERROR).into_response()
    })?;

    let document_ids =
        rox_db_client::user::delete_user_dss_items::delete_documents::delete_user_documents(
            &mut transaction,
            &user_id,
        )
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "failed to delete user documents");
            (StatusCode::INTERNAL_SERVER_ERROR).into_response()
        })?;

    let chat_ids = rox_db_client::user::delete_user_dss_items::delete_chats::delete_user_chats(
        &mut transaction,
        &user_id,
    )
    .await
    .map_err(|e| {
        tracing::error!(error=?e, "failed to delete user chats");
        (StatusCode::INTERNAL_SERVER_ERROR).into_response()
    })?;

    let project_ids =
        rox_db_client::user::delete_user_dss_items::delete_projects::delete_user_projects(
            &mut transaction,
            &user_id,
        )
        .await
        .map_err(|e| {
            tracing::error!(error=?e, "failed to delete user projects");
            (StatusCode::INTERNAL_SERVER_ERROR).into_response()
        })?;

    transaction.commit().await.map_err(|e| {
        tracing::error!(error=?e, "failed to commit transaction");
        (StatusCode::INTERNAL_SERVER_ERROR).into_response()
    })?;

    publish_purged_items(
        &ctx.rox_event_broker,
        &owner,
        &document_ids,
        chat_ids,
        project_ids,
    );

    let document_ids_with_owner: Vec<(String, String)> = document_ids
        .into_iter()
        .map(|id| (id, user_id.to_string()))
        .collect();

    if let Err(e) = ctx
        .sqs_client
        .bulk_enqueue_document_delete_with_owner(document_ids_with_owner)
        .await
    {
        tracing::error!(error=?e, "failed to enqueue document delete");
    }

    Ok((StatusCode::OK).into_response())
}
