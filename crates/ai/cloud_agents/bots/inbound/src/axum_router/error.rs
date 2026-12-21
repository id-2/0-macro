//! How bot routes answer a refusal or a failure.

use axum::{Json, http::StatusCode, response::IntoResponse};
use bots_core::{
    ports::BotError,
    proposals::{BotEdit, BotProposal, PROPOSED_NOT_APPLIED, ProposalRefusal},
};
use model_error_response::ErrorResponse;
use serde::{Deserialize, Serialize};

/// Bots handler error.
#[derive(Debug, thiserror::Error)]
pub enum BotsHandlerErr {
    /// Bad request.
    #[error("{0}")]
    BadRequest(&'static str),
    /// The caller may not do this.
    #[error("{0}")]
    Forbidden(&'static str),
    /// A program's change was not made and waits for the bot's owner.
    #[error("{}", PROPOSED_NOT_APPLIED)]
    Proposed(Box<BotProposal>),
    /// Domain error.
    #[error(transparent)]
    Bot(#[from] BotError),
}

/// A program asked for a change only the bot's owner can make. Nothing
/// changed; the change waits as a proposal.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotChangeProposed {
    /// What happened and what to do next.
    pub message: String,
    /// The proposal the owner can apply or reject.
    pub proposal: BotProposal,
}

/// A proposal could not be answered.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotProposalRefused {
    /// Why.
    pub message: String,
    /// When the bot was edited after the proposal was made, its present values
    /// of what the proposal would have changed.
    pub current: Option<BotEdit>,
}

impl BotsHandlerErr {
    fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) | Self::Bot(BotError::BadRequest(_)) => StatusCode::BAD_REQUEST,
            Self::Forbidden(_) | Self::Proposed(_) | Self::Bot(BotError::OwnerOnly(_)) => {
                StatusCode::FORBIDDEN
            }
            Self::Bot(BotError::NotFound(_)) => StatusCode::NOT_FOUND,
            Self::Bot(
                BotError::AgentTeammateComputer
                | BotError::PersonalBotRefused(_)
                | BotError::ChangedSince
                | BotError::Proposal(_),
            ) => StatusCode::CONFLICT,
            Self::Bot(BotError::Unauthorized) => StatusCode::UNAUTHORIZED,
            Self::Bot(BotError::Unavailable(_)) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Bot(BotError::Repo(_)) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for BotsHandlerErr {
    fn into_response(self) -> axum::response::Response {
        let status = self.status();
        if matches!(
            status,
            StatusCode::INTERNAL_SERVER_ERROR | StatusCode::SERVICE_UNAVAILABLE
        ) {
            tracing::error!(error=?self, "bots handler error");
        }
        let message = self.to_string();
        match self {
            Self::Proposed(proposal) => (
                status,
                Json(BotChangeProposed {
                    message,
                    proposal: *proposal,
                }),
            )
                .into_response(),
            Self::Bot(BotError::Proposal(refusal)) => {
                let current = match *refusal {
                    ProposalRefusal::Stale { current } => current,
                    ProposalRefusal::Closed(_) => None,
                };
                (status, Json(BotProposalRefused { message, current })).into_response()
            }
            _ => (
                status,
                Json(ErrorResponse {
                    message: message.into(),
                }),
            )
                .into_response(),
        }
    }
}
