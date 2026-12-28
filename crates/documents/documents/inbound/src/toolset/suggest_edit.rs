//! SuggestEdit tool: propose a replacement for the text a discussion is on.

use ai_toolset::{AsyncTool, RequestContext, ServiceContext, ToolCallError, ToolResult};
use ai_toolset::{ToolAnnotated, ToolAnnotations};
use async_trait::async_trait;
use documents_core::adapters::DocumentAdapters;
use documents_core::ports::{
    DocumentService, create::DocumentCreationService, editing::EditingWorkerService,
};
use documents_core::suggested_edit::{SuggestEditRequest, SuggestedEditError, SuggestedEdits};
use entity_access_core::ports::EntityAccessService;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{DocumentToolContext, comment_error};

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(
    title = "SuggestEdit",
    description = "Suggest replacing the text an inline comment thread is on, in a Rox markdown document. The document does not change: the suggestion is posted as a reply in the thread, where a person accepts or rejects it. Use it when asked to improve, rewrite or correct the passage a thread is on, or to propose rather than make an edit; to change the document directly, use EditDocument. Several suggestions can wait in one thread. Once one is accepted the text has changed, so the others can no longer be accepted; suggest again for the new text. To suggest an edit for text with no thread yet, start one with CommentOnText and pass its threadId."
)]
pub struct SuggestEdit {
    #[schemars(description = "The id of the document the thread is in.")]
    pub document_id: Uuid,

    #[schemars(
        description = "The id of the inline comment thread, from CommentOnText or ReadContent."
    )]
    pub thread_id: Uuid,

    #[schemars(
        description = "What the whole marked passage should read instead: plain text on one line, without markdown syntax. Repeat the parts that stay the same; their formatting is kept."
    )]
    pub replacement: String,

    #[schemars(
        description = "Why the text should change, in a sentence or two of Rox markdown, shown with the suggestion."
    )]
    pub reason: String,
}

/// The posted suggestion.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SuggestEditResponse {
    /// The document the thread is in.
    pub document_id: Uuid,
    /// The thread the suggestion was posted in.
    pub thread_id: Uuid,
    /// The reply that carries the suggestion.
    pub comment_id: Uuid,
    /// The text the suggestion would replace, as the document reads.
    pub original_text: String,
}

impl ToolAnnotated for SuggestEdit {
    const ANNOTATIONS: ToolAnnotations = ToolAnnotations::destructive("Suggest an edit");
}

#[async_trait]
impl<DSvc, ESvc, EDSvc, Adapters: DocumentAdapters>
    AsyncTool<DocumentToolContext<DSvc, ESvc, EDSvc, Adapters>> for SuggestEdit
where
    DSvc: DocumentService + DocumentCreationService,
    ESvc: EntityAccessService,
    EDSvc: EditingWorkerService,
{
    type Output = SuggestEditResponse;

    #[tracing::instrument(
        skip_all,
        fields(document_id = %self.document_id, thread_id = %self.thread_id),
        err
    )]
    async fn call(
        &self,
        ctx: ServiceContext<DocumentToolContext<DSvc, ESvc, EDSvc, Adapters>>,
        request_context: RequestContext,
    ) -> ToolResult<Self::Output> {
        let write = ctx
            .require_comment_write(&request_context, self.document_id)
            .await?;
        let view = ctx
            .require_comment_view(&request_context, self.document_id)
            .await?;
        let document = ctx
            .service
            .internal_get_basic_document(&self.document_id.to_string())
            .await
            .map_err(|e| ToolCallError {
                description: "unable to look up this document".to_string(),
                internal_error: e.into(),
            })?;
        let repo = ctx.adapters.suggested_edits();
        let edit = SuggestedEdits {
            editing: ctx.editing.as_ref(),
            messages: ctx.messages.as_ref(),
            replies: ctx.messages.as_ref(),
            repo: &repo,
            jwt_secret: &ctx.document_permission_jwt_secret,
        }
        .suggest(
            write,
            view,
            &document,
            ctx.attribution(),
            SuggestEditRequest {
                thread_id: self.thread_id,
                replacement: &self.replacement,
                reason: &self.reason,
            },
        )
        .await
        .map_err(tool_error)?;
        Ok(SuggestEditResponse {
            document_id: self.document_id,
            thread_id: edit.thread_id,
            comment_id: edit.message_id,
            original_text: edit.original_text,
        })
    }
}

fn tool_error(error: SuggestedEditError) -> ToolCallError {
    match error {
        SuggestedEditError::Message(error) => comment_error("unable to post the suggestion")(error),
        SuggestedEditError::Editing(error) => ToolCallError {
            description: "unable to read the text this thread is on".to_string(),
            internal_error: error,
        },
        SuggestedEditError::Storage(error) => ToolCallError {
            description: "unable to keep the suggestion".to_string(),
            internal_error: error,
        },
        SuggestedEditError::Document(error) => ToolCallError {
            description: "unable to suggest an edit in this document".to_string(),
            internal_error: error.into(),
        },
        refused => ToolCallError {
            description: refused.to_string(),
            internal_error: refused.into(),
        },
    }
}
