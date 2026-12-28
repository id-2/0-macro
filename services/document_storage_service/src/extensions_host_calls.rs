//! Backends for the `HostData` calls that act on workspace objects through
//! the services the app itself uses: markdown document bodies, task status,
//! channel posts, and model completions mediated by the extension broker.

use std::sync::Arc;

use agent_loop::PredefinedModel;
use agent_session_outbound::pinned_sessions::pg_pinned_sessions;
use ai_usage_core::{AiFeature, UsageContext, UsageRecorder};
use async_trait::async_trait;
use axum::http::StatusCode;
use documents_core::markdown_body::{DocumentMarkdownError, read_markdown, write_markdown};
use documents_core::models::DocumentError;
use documents_core::ports::DocumentService as DocumentStore;
use documents_core::ports::editing::EditingWorkerService;
use entity_access_core::models::{AccessError, EditAccessLevel, EntityType, ViewAccessLevel};
use entity_access_core::ports::EntityAccessService;
use extensions::compose::Platform;
use extensions::domain::authority::capability::Target;
use extensions::domain::authority::decide::Authorized;
use extensions::domain::authority::ids::{PackageId, TeamId};
use extensions::domain::authority::model::{Actor, ActorKind, AuthorityError};
use extensions::domain::authority::model_call::{
    ModelBackend, ModelCallLimits, ModelCompleteRequest, ModelRunBudget,
};
use extensions::domain::models::ErrorCode;
use messages_core::api::MessageServiceApi;
use messages_core::models::{PostMessage, PostMessageNotificationPolicy};
use messages_core::ports::MessageError;
use messages_core::service::MessageWrite;
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Value, json};
use sqlx::PgPool;
use system_properties_core::model::StatusOption;
use system_properties_core::service::SystemPropertiesService;
use tokio::sync::watch;
use uuid::Uuid;

use crate::extensions_runtime::RuntimeError;

const MODEL_SYSTEM_PROMPT: &str =
    "You are a model called by an installed extension. Answer the prompt directly and concisely.";

/// Workspace operations behind `documents.*`, `tasks.update` and `messages.post`.
/// Every call checks the user's own access to the object first.
#[async_trait]
pub(crate) trait WorkspaceHostCalls: Send + Sync {
    /// A markdown document's body and revision, as `DocumentSnapshot`.
    async fn read_document(
        &self,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
    ) -> Result<Value, RuntimeError>;

    /// Replace a markdown document's body if it is still at `expected_revision`.
    async fn write_document(
        &self,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
        expected_revision: &str,
        markdown: &str,
    ) -> Result<Value, RuntimeError>;

    /// Set a task's status.
    async fn set_task_status(
        &self,
        user: &RoxUserIdStr<'static>,
        task_id: &str,
        status: StatusOption,
    ) -> Result<(), RuntimeError>;

    /// Post a message as the user to a channel the user can write to.
    async fn post_message(
        &self,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
        message_id: Uuid,
        markdown: String,
    ) -> Result<(), RuntimeError>;
}

/// The storage service's own document, access, task property and message services.
pub(crate) struct ServiceWorkspace<D, E, W, S> {
    pub(crate) documents: Arc<D>,
    pub(crate) access: Arc<E>,
    pub(crate) editing_worker: Arc<W>,
    pub(crate) document_permission_jwt: String,
    pub(crate) properties: Arc<S>,
    pub(crate) messages: Arc<dyn MessageServiceApi>,
}

#[async_trait]
impl<D, E, W, S> WorkspaceHostCalls for ServiceWorkspace<D, E, W, S>
where
    D: DocumentStore,
    E: EntityAccessService,
    W: EditingWorkerService + Send + Sync + 'static,
    S: SystemPropertiesService,
{
    #[tracing::instrument(skip_all, fields(document_id = %document_id), err(Debug))]
    async fn read_document(
        &self,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
    ) -> Result<Value, RuntimeError> {
        let receipt = self
            .access
            .generate_entity_access_receipt::<ViewAccessLevel>(
                &user.0,
                None,
                document_id,
                EntityType::Document,
            )
            .await
            .map_err(access_error)?;
        let document = self
            .documents
            .internal_get_basic_document(document_id)
            .await
            .map_err(document_error)?;
        let body = read_markdown(
            self.editing_worker.as_ref(),
            &self.document_permission_jwt,
            receipt,
            &document,
        )
        .await
        .map_err(markdown_error)?;
        Ok(json!({
            "documentId": document.document_id,
            "projectId": document.project_id,
            "title": document.document_name,
            "markdown": body.markdown,
            "revision": body.revision,
        }))
    }

    #[tracing::instrument(
        skip_all,
        fields(document_id = %document_id, markdown_len = markdown.len()),
        err(Debug)
    )]
    async fn write_document(
        &self,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
        expected_revision: &str,
        markdown: &str,
    ) -> Result<Value, RuntimeError> {
        let receipt = self
            .access
            .generate_entity_access_receipt::<EditAccessLevel>(
                &user.0,
                None,
                document_id,
                EntityType::Document,
            )
            .await
            .map_err(access_error)?;
        let document = self
            .documents
            .internal_get_basic_document(document_id)
            .await
            .map_err(document_error)?;
        let written = write_markdown(
            self.editing_worker.as_ref(),
            &self.document_permission_jwt,
            receipt,
            &document,
            expected_revision,
            markdown,
        )
        .await
        .map_err(markdown_error)?;
        Ok(json!({
            "documentId": document.document_id,
            "projectId": document.project_id,
            "title": document.document_name,
            "markdown": markdown,
            "revision": written.revision,
        }))
    }

    #[tracing::instrument(skip_all, fields(task_id = %task_id), err(Debug))]
    async fn set_task_status(
        &self,
        user: &RoxUserIdStr<'static>,
        task_id: &str,
        status: StatusOption,
    ) -> Result<(), RuntimeError> {
        self.access
            .generate_entity_access_receipt::<EditAccessLevel>(
                &user.0,
                None,
                task_id,
                EntityType::Document,
            )
            .await
            .map_err(access_error)?;
        self.properties
            .update_task_status(task_id, status.display_value())
            .await
            .map_err(|error| {
                tracing::warn!(error = ?error, "extension task status update failed");
                RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
            })
    }

    #[tracing::instrument(skip_all, fields(channel_id = %channel_id, message_id = %message_id), err(Debug))]
    async fn post_message(
        &self,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
        message_id: Uuid,
        markdown: String,
    ) -> Result<(), RuntimeError> {
        let access = self
            .access
            .generate_entity_access_receipt::<MessageWrite>(
                &user.0,
                None,
                &channel_id.to_string(),
                EntityType::Channel,
            )
            .await
            .map_err(access_error)?;
        self.messages
            .post(
                access,
                PostMessage {
                    id: Some(message_id),
                    attribution: Default::default(),
                    notification_policy: PostMessageNotificationPolicy::Default,
                    content: markdown,
                    thread_id: None,
                    anchor: None,
                    mentions: vec![],
                    attachments: vec![],
                    nonce: None,
                },
            )
            .await
            .map(|_| ())
            .map_err(message_error)
    }
}

/// Backends of the `HostData` calls served by the storage service.
pub(crate) struct HostCallBackends {
    pub(crate) workspace: Arc<dyn WorkspaceHostCalls>,
    pub(crate) platform: Arc<Platform>,
    pub(crate) recorder: Arc<dyn UsageRecorder>,
}

impl HostCallBackends {
    /// Re-check that a broker-minted [`Authorized`] proof is still current before a host effect.
    pub(crate) async fn verify_proof_current(
        &self,
        proof: &Authorized,
    ) -> Result<(), RuntimeError> {
        let current = self
            .platform
            .broker()
            .is_current(proof)
            .await
            .map_err(|_| RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable"))?;
        if !current {
            return Err(RuntimeError {
                status: StatusCode::FORBIDDEN,
                code: "permission_revoked",
                capability: Some(proof.capability().as_str().to_owned()),
            });
        }
        Ok(())
    }

    /// `documents.read` guarded by a broker-minted [`Authorized`] proof.
    pub(crate) async fn read_document_authorized(
        &self,
        proof: &Authorized,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
    ) -> Result<Value, RuntimeError> {
        self.verify_proof_current(proof).await?;
        self.workspace.read_document(user, document_id).await
    }

    /// `documents.write` guarded by a broker-minted [`Authorized`] proof.
    pub(crate) async fn write_document_authorized(
        &self,
        proof: &Authorized,
        user: &RoxUserIdStr<'static>,
        document_id: &str,
        expected_revision: &str,
        markdown: &str,
    ) -> Result<Value, RuntimeError> {
        self.verify_proof_current(proof).await?;
        self.workspace
            .write_document(user, document_id, expected_revision, markdown)
            .await
    }

    /// `tasks.update` guarded by a broker-minted [`Authorized`] proof.
    pub(crate) async fn set_task_status_authorized(
        &self,
        proof: &Authorized,
        user: &RoxUserIdStr<'static>,
        task_id: &str,
        status: StatusOption,
    ) -> Result<(), RuntimeError> {
        self.verify_proof_current(proof).await?;
        self.workspace.set_task_status(user, task_id, status).await
    }

    /// `messages.post` guarded by a broker-minted [`Authorized`] proof.
    pub(crate) async fn post_message_authorized(
        &self,
        proof: &Authorized,
        user: &RoxUserIdStr<'static>,
        channel_id: Uuid,
        message_id: Uuid,
        markdown: String,
    ) -> Result<(), RuntimeError> {
        self.verify_proof_current(proof).await?;
        self.workspace
            .post_message(user, channel_id, message_id, markdown)
            .await
    }

    /// `model.complete` guarded by a pre-checked [`Authorized`] proof in addition to the
    /// mediator's own broker check.
    pub(crate) async fn complete_model_with_proof(
        &self,
        pool: &PgPool,
        proof: &Authorized,
        user: RoxUserIdStr<'static>,
        package_id: &str,
        session: ModelSession,
        prompt: String,
        max_response_bytes: Option<usize>,
    ) -> Result<String, RuntimeError> {
        self.verify_proof_current(proof).await?;
        self.complete_model(pool, user, package_id, session, prompt, max_response_bytes)
            .await
    }

    /// `model.complete`: the broker authorizes `model.call` for the session,
    /// then the session's model answers within the manifest's limits. A session
    /// pinned to its own model refuses: the model picked here may be a helper's.
    /// The caller has checked access to the session.
    #[tracing::instrument(skip_all, fields(session_id = %session.id, prompt_len = prompt.len()), err(Debug))]
    pub(crate) async fn complete_model(
        &self,
        pool: &PgPool,
        user: RoxUserIdStr<'static>,
        package_id: &str,
        session: ModelSession,
        prompt: String,
        max_response_bytes: Option<usize>,
    ) -> Result<String, RuntimeError> {
        let session_id = session.id;
        let package = PackageId::parse(package_id).map_err(error_code)?;
        let pinned = pg_pinned_sessions(pool.clone())
            .is_pinned(session_id)
            .await
            .map_err(|error| {
                tracing::error!(?error, "could not read whether the session is pinned");
                error_code(ErrorCode::HostUnavailable)
            })?;
        if pinned {
            return Err(RuntimeError::new(
                StatusCode::FORBIDDEN,
                "processing_pinned",
            ));
        }
        let model = session_model(pool, session_id).await?;
        let actor = Actor {
            user: user.clone(),
            kind: ActorKind::PersonInSession,
            session: Some(session_id),
            operation: None,
        };
        let mediator = self.platform.model_mediator(Arc::new(SessionModel {
            model,
            user,
            session_id,
            recorder: self.recorder.clone(),
        }));
        let limits = ModelCallLimits::default();
        let response = mediator
            .complete_for_actor(
                &actor,
                &package,
                &ModelCompleteRequest {
                    session_id,
                    team_id: session.team,
                    prompt,
                    max_response_bytes,
                    idempotency_key: None,
                },
                limits,
                &ModelRunBudget::new(limits.max_calls_per_run),
            )
            .await
            .map_err(error_code)?;
        Ok(response.text)
    }
}

/// The session a `model.complete` call names.
pub(crate) struct ModelSession {
    pub(crate) id: Uuid,
    /// The team the broker compares with the grant, from the server and never from the request.
    pub(crate) team: Option<TeamId>,
}

impl ModelSession {
    pub(crate) fn new(id: Uuid, target: &Target) -> Self {
        let team = match target {
            Target::Entity { team, .. } => *team,
            _ => None,
        };
        Self { id, team }
    }
}

/// The model the session last ran on, or the fast model for a session without usage yet.
async fn session_model(pool: &PgPool, session_id: Uuid) -> Result<String, RuntimeError> {
    let model = sqlx::query_scalar::<_, String>(
        "SELECT model FROM ai_usage
         WHERE agent_session_id = $1
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(RuntimeError::db)?;
    Ok(model.unwrap_or_else(|| PredefinedModel::Fast.to_string()))
}

struct SessionModel {
    model: String,
    user: RoxUserIdStr<'static>,
    session_id: Uuid,
    recorder: Arc<dyn UsageRecorder>,
}

#[async_trait]
impl ModelBackend for SessionModel {
    async fn complete(
        &self,
        prompt: &str,
        max_response_bytes: usize,
        _cancel: &mut watch::Receiver<bool>,
    ) -> Result<String, AuthorityError> {
        let usage = UsageContext::new(AiFeature::AgentSession, self.user.clone())
            .with_agent_session(Some(self.session_id));
        let text = agent_loop::complete(
            &self.model,
            MODEL_SYSTEM_PROMPT,
            prompt,
            self.recorder.as_ref(),
            usage,
        )
        .await
        .map_err(|error| {
            tracing::warn!(error = ?error, "extension model completion failed");
            AuthorityError::HostUnavailable
        })?;
        Ok(truncate_utf8(text, max_response_bytes))
    }
}

fn truncate_utf8(mut text: String, max_bytes: usize) -> String {
    if text.len() > max_bytes {
        let mut end = max_bytes;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// A closed extension error code as the runtime's HTTP failure.
pub(crate) fn error_code(code: ErrorCode) -> RuntimeError {
    let status = match code {
        ErrorCode::InvalidInput => StatusCode::BAD_REQUEST,
        ErrorCode::NotFound => StatusCode::NOT_FOUND,
        ErrorCode::QuotaExceeded => StatusCode::TOO_MANY_REQUESTS,
        ErrorCode::HostUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        ErrorCode::Cancelled | ErrorCode::CapabilityUnavailable => StatusCode::CONFLICT,
        _ => StatusCode::FORBIDDEN,
    };
    RuntimeError::new(status, code.as_str())
}

/// No access reads as absent, so a package cannot probe for objects it cannot see.
fn access_error(error: AccessError) -> RuntimeError {
    match error {
        AccessError::Unavailable(_) | AccessError::Internal(_) => {
            tracing::warn!(error = ?error, "extension host call access check failed");
            RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
        }
        AccessError::BadRequest(_) => RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"),
        _ => RuntimeError::new(StatusCode::NOT_FOUND, "not_found"),
    }
}

fn document_error(error: DocumentError) -> RuntimeError {
    match error {
        DocumentError::NotFound(_)
        | DocumentError::Unauthorized
        | DocumentError::Forbidden(_)
        | DocumentError::Gone => RuntimeError::new(StatusCode::NOT_FOUND, "not_found"),
        DocumentError::BadRequest(_) => RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"),
        other => {
            tracing::warn!(error = ?other, "extension document call failed");
            RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
        }
    }
}

fn markdown_error(error: DocumentMarkdownError) -> RuntimeError {
    match error {
        DocumentMarkdownError::Document(error) => document_error(error),
        // The document changed since the caller read it: nothing was written.
        DocumentMarkdownError::Conflict => RuntimeError::new(StatusCode::CONFLICT, "invalid_input"),
        other => {
            tracing::warn!(error = ?other, "extension document body call failed");
            RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
        }
    }
}

fn message_error(error: MessageError) -> RuntimeError {
    match error {
        MessageError::Invalid(_) => RuntimeError::new(StatusCode::BAD_REQUEST, "invalid_input"),
        MessageError::Forbidden | MessageError::NotFound => {
            RuntimeError::new(StatusCode::NOT_FOUND, "not_found")
        }
        other => {
            tracing::warn!(error = ?other, "extension message post failed");
            RuntimeError::new(StatusCode::SERVICE_UNAVAILABLE, "host_unavailable")
        }
    }
}

/// `tasks.update` status text (`in progress`, `In Progress`, `in_progress`) as a task status.
pub(crate) fn parse_task_status(raw: &str) -> Option<StatusOption> {
    let normalized = raw.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    StatusOption::try_from(normalized.as_str()).ok()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn task_status_accepts_the_spellings_packages_send() {
        assert_eq!(
            parse_task_status("in progress"),
            Some(StatusOption::InProgress)
        );
        assert_eq!(
            parse_task_status("In Progress"),
            Some(StatusOption::InProgress)
        );
        assert_eq!(
            parse_task_status("not-started"),
            Some(StatusOption::NotStarted)
        );
        assert_eq!(parse_task_status("open"), None);
    }

    #[test]
    fn truncation_keeps_whole_characters() {
        assert_eq!(truncate_utf8("абв".to_owned(), 3), "а");
        assert_eq!(truncate_utf8("abc".to_owned(), 5), "abc");
    }
}
