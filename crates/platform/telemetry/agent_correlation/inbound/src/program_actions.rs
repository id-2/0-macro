//! Holding a personal bot's requests to its owner's action modes.
//!
//! [`crate::propagate`] calls [`review`] for every request whose credential
//! signs, or is stored with, the personal-bot scope, before any handler runs.

use agent_correlation_core::program_actions::{
    ProgramActions, ProgramRefusal, ProgramRequest, ProgramVerdict,
};
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::Request,
    http::{StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The largest body a personal bot's program may send. The whole body is read
/// before the owner's choice can be applied to it.
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

/// How an allowed request is handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Allowed {
    /// Within the bot's scope.
    InScope,
    /// As the owner's own.
    AsOwner {
        /// Whether they approved this very request, not just this kind.
        approved: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RefusalBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    request_id: Option<Uuid>,
}

fn refused(status: StatusCode, refusal: ProgramRefusal) -> Response {
    let ProgramRefusal {
        code,
        message,
        request_id,
    } = refusal;
    (
        status,
        Json(RefusalBody {
            code,
            message,
            request_id,
        }),
    )
        .into_response()
}

/// Ask `actions` about the request of `session`'s program. The request comes
/// back unchanged when it may be handled; otherwise its answer does.
pub(crate) async fn review(
    actions: &dyn ProgramActions,
    session: Uuid,
    parts: Parts,
    body: Body,
) -> Result<(Request, Allowed), Response> {
    let Ok(bytes) = to_bytes(body, MAX_BODY_BYTES).await else {
        return Err(refused(
            StatusCode::PAYLOAD_TOO_LARGE,
            ProgramRefusal {
                code: "body_unreadable",
                message:
                    "A bot's request body could not be read, or is over 64 MB; nothing was done."
                        .to_owned(),
                request_id: None,
            },
        ));
    };
    // Some routes read JSON whatever its content type, so the bytes decide.
    let content = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({
                "contentType": parts
                    .headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok()),
                "bytes": bytes.len(),
                "sha256": format!("{:x}", Sha256::digest(&bytes)),
            })
        })
    };
    let verdict = actions
        .review(ProgramRequest {
            session,
            method: parts.method.as_str(),
            path: parts.uri.path(),
            query: parts.uri.query(),
            body: &content,
        })
        .await;
    let allowed = match verdict {
        Ok(ProgramVerdict::Allow) => Allowed::InScope,
        Ok(ProgramVerdict::AllowAsOwner) => Allowed::AsOwner { approved: false },
        Ok(ProgramVerdict::Approved) => Allowed::AsOwner { approved: true },
        Ok(ProgramVerdict::Refuse(refusal)) => {
            tracing::info!(
                code = refusal.code,
                method = %parts.method,
                agent_session_id = %session,
                "a personal bot's request was not handled"
            );
            return Err(refused(StatusCode::FORBIDDEN, refusal));
        }
        Err(error) => {
            tracing::error!(error = ?error, agent_session_id = %session, "could not check a personal bot's request");
            return Err(refused(
                StatusCode::SERVICE_UNAVAILABLE,
                ProgramRefusal {
                    code: "permission_unavailable",
                    message: "Whether the bot may do this could not be checked; nothing was done."
                        .to_owned(),
                    request_id: None,
                },
            ));
        }
    };
    Ok((Request::from_parts(parts, Body::from(bytes)), allowed))
}
