//! How bot routes answer a refusal or a failure.

use axum::{Json, http::StatusCode, response::IntoResponse};
pub use bots_core::proposals::BotChangeProposed;
use bots_core::{
    ports::{BotError, PersonalBotRefusal},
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

/// A proposal could not be answered.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BotProposalRefused {
    /// Why.
    pub message: String,
    /// When the bot was edited after the proposal was made, its present values
    /// of what the proposal would have changed.
    pub current: Option<BotEdit>,
}

/// Why a personal bot was not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PersonalBotRefusedCode {
    /// The owner has as many personal bots as one person may.
    BotLimitReached,
    /// Another bot has the handle.
    HandleTaken,
}

/// A personal bot was not saved.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PersonalBotRefused {
    /// Why, for a person.
    pub message: String,
    /// Why, for the app.
    pub code: PersonalBotRefusedCode,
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
            Self::Proposed(proposal) => {
                (status, Json(BotChangeProposed::from(*proposal))).into_response()
            }
            Self::Bot(BotError::Proposal(refusal)) => {
                let current = match *refusal {
                    ProposalRefusal::Stale { current } => current,
                    ProposalRefusal::Closed(_) => None,
                };
                (status, Json(BotProposalRefused { message, current })).into_response()
            }
            Self::Bot(BotError::PersonalBotRefused(refusal)) => {
                let code = match refusal {
                    PersonalBotRefusal::LimitReached => PersonalBotRefusedCode::BotLimitReached,
                    PersonalBotRefusal::HandleTaken => PersonalBotRefusedCode::HandleTaken,
                };
                (status, Json(PersonalBotRefused { message, code })).into_response()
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
