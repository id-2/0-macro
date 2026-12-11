//! `/extensions/dictation/transcribe` HTTP route stub & adapter (v0.2, D21).
//!
//! Mounted by `services/document_storage_service` at `/extensions/dictation`
//! (`POST /extensions/dictation/transcribe`).
//! Enforces:
//! - Authenticated human session (`CredentialAttribution::Person`, `is_human_session()`)
//! - CSRF header (`x-rox-extensions: 1`, non-cross-site)
//! - Strict allowlisted audio MIME types (`audio/webm`, `audio/wav`, `audio/ogg`, `audio/mpeg`, `audio/mp4`)
//! - Bounded payload size (<= 25 MiB decoded audio, <= 299 s duration hint)
//! - Default [`UnconfiguredDictationTranscriber`] returns `503 host_unavailable` when no speech backend
//!   is configured, without leaking audio or credentials into logs.

use crate::inbound::http::model::Failure;
use crate::inbound::http::ports::{Caller, ErrorCode};
use crate::inbound::http::router::{ApiError, csrf};
use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, State},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::{from_fn, map_response},
    response::{IntoResponse, Response},
    routing::post,
};
use base64::Engine as _;
use rox_authorization_core::{models::CredentialAttribution, ports::RoxAuthorizationService};
use rox_authorization_inbound::{
    RoxAuthorizationExtractor, RoxAuthorizationState, UserOnly,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Maximum decoded audio payload accepted by `/extensions/dictation/transcribe` (25 MiB).
pub const MAX_DICTATION_AUDIO_BYTES: usize = 25 * 1024 * 1024;
/// Maximum HTTP JSON body size (base64 overhead + metadata, ~35 MiB).
const MAX_DICTATION_HTTP_BODY_BYTES: usize = 35 * 1024 * 1024;
/// Maximum recording duration in seconds (D21 contract: 299 s).
pub const MAX_DICTATION_DURATION_SECONDS: u32 = 299;

/// Allowlisted audio MIME types for dictation upload.
pub const ALLOWED_AUDIO_MIMES: [&str; 5] = [
    "audio/webm",
    "audio/wav",
    "audio/ogg",
    "audio/mpeg",
    "audio/mp4",
];

/// Request body for `POST /extensions/dictation/transcribe`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DictationTranscribeRequest {
    /// Audio MIME type from [`ALLOWED_AUDIO_MIMES`].
    pub mime_type: String,
    /// Base64-encoded audio bytes (decoded <= 25 MiB).
    pub audio_base64: String,
    /// Optional BCP-47 language hint (e.g. `en`, `ru`, `en-US`).
    #[serde(default)]
    pub language: Option<String>,
    /// Optional client-measured duration in seconds (<= 299).
    #[serde(default)]
    pub duration_seconds: Option<u32>,
}

/// Response body for `POST /extensions/dictation/transcribe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DictationTranscribeResponse {
    /// Transcribed text.
    pub text: String,
    /// Detected or requested BCP-47 language code.
    pub language: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
}

/// Decoded, validated audio job passed to a [`DictationTranscriber`] backend.
pub struct ValidatedDictationInput {
    /// Authenticated human caller.
    pub caller: Caller,
    /// Validated audio MIME type.
    pub mime_type: String,
    /// Raw decoded audio bytes (never logged).
    pub audio_bytes: Vec<u8>,
    /// Optional validated language hint.
    pub language: Option<String>,
}

/// Pluggable speech-to-text backend port for `/extensions/dictation/transcribe`.
#[async_trait]
pub trait DictationTranscriber: Send + Sync {
    /// Transcribe validated audio bytes into text.
    async fn transcribe(
        &self,
        input: ValidatedDictationInput,
    ) -> Result<DictationTranscribeResponse, ErrorCode>;
}

/// Default stub backend when no cloud/local transcription provider is configured.
/// Fails cleanly with `503 host_unavailable`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnconfiguredDictationTranscriber;

#[async_trait]
impl DictationTranscriber for UnconfiguredDictationTranscriber {
    async fn transcribe(
        &self,
        _input: ValidatedDictationInput,
    ) -> Result<DictationTranscribeResponse, ErrorCode> {
        Err(ErrorCode::HostUnavailable)
    }
}

/// Router state for `/extensions/dictation/transcribe`.
pub struct DictationRouterState<A> {
    /// Speech-to-text backend port (or [`UnconfiguredDictationTranscriber`]).
    pub transcriber: Arc<dyn DictationTranscriber>,
    /// Shared Rox authorization boundary.
    pub authorization: RoxAuthorizationState<A>,
}

impl<A> Clone for DictationRouterState<A> {
    fn clone(&self) -> Self {
        Self {
            transcriber: self.transcriber.clone(),
            authorization: self.authorization.clone(),
        }
    }
}

impl<A> FromRef<DictationRouterState<A>> for RoxAuthorizationState<A> {
    fn from_ref(state: &DictationRouterState<A>) -> Self {
        state.authorization.clone()
    }
}

/// Build the `/extensions/dictation/transcribe` router. Host mounts it at `/extensions/dictation`.
pub fn dictation_router<A: RoxAuthorizationService, T: Send + Sync + 'static>(
    state: DictationRouterState<A>,
) -> Router<T> {
    Router::new()
        .route("/transcribe", post(transcribe::<A>))
        .layer(DefaultBodyLimit::max(MAX_DICTATION_HTTP_BODY_BYTES))
        .layer(from_fn(csrf))
        .layer(map_response(dictation_no_store))
        .with_state(state)
}

async fn dictation_no_store(mut response: Response) -> Response {
    if matches!(
        response.status(),
        StatusCode::BAD_REQUEST
            | StatusCode::UNPROCESSABLE_ENTITY
            | StatusCode::UNSUPPORTED_MEDIA_TYPE
            | StatusCode::PAYLOAD_TOO_LARGE
    ) {
        *response.status_mut() = StatusCode::BAD_REQUEST;
        *response.body_mut() = Json(Failure {
            code: ErrorCode::InvalidInput,
        })
        .into_response()
        .into_body();
        response.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        response
            .headers_mut()
            .remove(axum::http::header::CONTENT_LENGTH);
    }
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response
}

fn is_valid_language_tag(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    (2..=12).contains(&bytes.len())
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
}

/// Handle `POST /extensions/dictation/transcribe`.
#[tracing::instrument(skip_all, err, name = "dictation.transcribe")]
pub async fn transcribe<A: RoxAuthorizationService>(
    State(state): State<DictationRouterState<A>>,
    user: RoxAuthorizationExtractor<A, UserOnly>,
    Json(body): Json<DictationTranscribeRequest>,
) -> Result<Json<DictationTranscribeResponse>, ApiError> {
    if !user.authorization.is_human_session()
        || user.authorization.attribution() != CredentialAttribution::Person
    {
        return Err(ApiError::from(ErrorCode::Forbidden));
    }

    let mime = body.mime_type.trim().to_ascii_lowercase();
    if !ALLOWED_AUDIO_MIMES.contains(&mime.as_str()) {
        return Err(ErrorCode::InvalidInput.into());
    }
    if let Some(secs) = body.duration_seconds
        && (secs == 0 || secs > MAX_DICTATION_DURATION_SECONDS)
    {
        return Err(ErrorCode::InvalidInput.into());
    }
    if let Some(lang) = &body.language
        && !is_valid_language_tag(lang)
    {
        return Err(ErrorCode::InvalidInput.into());
    }

    let audio_bytes = base64::engine::general_purpose::STANDARD
        .decode(body.audio_base64.trim())
        .map_err(|_| ApiError::from(ErrorCode::InvalidInput))?;
    if audio_bytes.is_empty() || audio_bytes.len() > MAX_DICTATION_AUDIO_BYTES {
        return Err(ErrorCode::InvalidInput.into());
    }

    let response = state
        .transcriber
        .transcribe(ValidatedDictationInput {
            caller: Caller {
                user_id: user.authorization.macro_user_id,
            },
            mime_type: mime,
            audio_bytes,
            language: body.language,
        })
        .await?;
    Ok(Json(response))
}

#[cfg(test)]
mod test {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Method, Request, header::CONTENT_TYPE};
    use rox_authorization_core::models::{
        AuthorizedUserApiKey, CredentialOrigin, InternalIdentityClaims, RoxAuthorizationError,
        ValidatedCredential,
    };
    use rox_authorization_inbound::RoxAuthorizationState;
    use model_user::UserContext;
    use rootcause::Report;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct StubAuth;
    impl RoxAuthorizationService for StubAuth {
        async fn authorize(
            &self,
            _token: &str,
        ) -> Result<UserContext, Report<RoxAuthorizationError>> {
            Ok(UserContext {
                user_id: "macro|owner@example.test".into(),
                fusion_user_id: "fixture".into(),
                permissions: None,
                organization_id: None,
            })
        }
        async fn authorize_identity(
            &self,
            token: &str,
        ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
            let mut cred = ValidatedCredential::session(self.authorize(token).await?);
            cred.origin = match token {
                "human" => CredentialOrigin::Session,
                _ => return Err(Report::new(RoxAuthorizationError::InvalidCredentials)),
            };
            Ok(cred)
        }
        async fn authorize_user_api_key(
            &self,
            _: &str,
        ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>>
        {
            Ok(AuthorizedUserApiKey {
                user_context: self.authorize("human").await?,
                account_manager: None,
            })
        }
        async fn authorize_internal(
            &self,
            _: &str,
            _: InternalIdentityClaims,
        ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
            Ok(Some(self.authorize("human").await?))
        }
    }

    struct EchoTranscriber;
    #[async_trait]
    impl DictationTranscriber for EchoTranscriber {
        async fn transcribe(
            &self,
            input: ValidatedDictationInput,
        ) -> Result<DictationTranscribeResponse, ErrorCode> {
            Ok(DictationTranscribeResponse {
                text: format!("transcribed {} bytes", input.audio_bytes.len()),
                language: input.language.unwrap_or_else(|| "en".to_owned()),
                duration_ms: 1200,
            })
        }
    }

    fn post_req(body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method(Method::POST)
            .uri("/transcribe")
            .header(CONTENT_TYPE, "application/json")
            .header("authorization", "Bearer human")
            .header("x-rox-extensions", "1")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    #[tokio::test]
    async fn d21_dictation_stub_returns_503_and_rejects_disallowed_mime() {
        let app: Router = dictation_router(DictationRouterState {
            transcriber: Arc::new(UnconfiguredDictationTranscriber),
            authorization: RoxAuthorizationState::new(Arc::new(StubAuth)),
        });

        let bad_mime = app
            .clone()
            .oneshot(post_req(serde_json::json!({
                "mimeType": "application/javascript",
                "audioBase64": "AQID"
            })))
            .await
            .unwrap();
        assert_eq!(bad_mime.status(), StatusCode::BAD_REQUEST);

        let stub_resp = app
            .oneshot(post_req(serde_json::json!({
                "mimeType": "audio/webm",
                "audioBase64": "AQID",
                "language": "ru",
                "durationSeconds": 5
            })))
            .await
            .unwrap();
        assert_eq!(stub_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let bytes = to_bytes(stub_resp.into_body(), 4096).await.unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed["code"], "host_unavailable");
    }

    #[tokio::test]
    async fn d21_dictation_adapter_succeeds_with_configured_transcriber() {
        let app: Router = dictation_router(DictationRouterState {
            transcriber: Arc::new(EchoTranscriber),
            authorization: RoxAuthorizationState::new(Arc::new(StubAuth)),
        });
        let resp = app
            .oneshot(post_req(serde_json::json!({
                "mimeType": "audio/wav",
                "audioBase64": "AQIDBA==",
                "language": "en-US",
                "durationSeconds": 2
            })))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 4096).await.unwrap();
        let parsed: DictationTranscribeResponse = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.text, "transcribed 4 bytes");
        assert_eq!(parsed.language, "en-US");
    }
}
