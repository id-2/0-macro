//! The dial-out link to the harness service's runtime gateway.
//!
//! Exposes [`WebSocketDialer`] implementing [`crate::runtime::RuntimeDialer`],
//! presenting the harness bearer token, accepted capabilities, and
//! `x-macro-runtime-version` (aligned with `agent_harness_service`'s
//! `ClientVersion` telemetry parser).

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use agent_runtime_protocol_core::connection::RuntimeChannel;
use agent_runtime_protocol_core::schema::executor::ExecutorCapabilities;
use agent_runtime_protocol_core::schema::v0::{ACCEPTS_AGENTS_CHANGED, RUNTIME_ACCEPTS_HEADER};
use agent_runtime_protocol_outbound::websocket::connect_runtime;
use macrod_core::ports::DialError;
use tokio_tungstenite::tungstenite;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;

use crate::config::RoxApi;
use crate::runtime::RuntimeDialer;

/// Header carrying `macrod`'s semver package version so `agent_harness_service`
/// records structured `agent.runtime.client_version` telemetry.
pub(crate) const RUNTIME_VERSION_HEADER: &str = "x-macro-runtime-version";

/// Default [`RuntimeDialer`] implementation using `/runtime/ws` over WebSocket.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct WebSocketDialer;

impl RuntimeDialer for WebSocketDialer {
    fn transport_name(&self) -> &'static str {
        "ws"
    }

    fn dial<'a>(
        &'a self,
        rox_api: &'a RoxApi,
        token: &'a str,
        capabilities: ExecutorCapabilities,
    ) -> Pin<Box<dyn Future<Output = Result<RuntimeChannel, DialError>> + Send + 'a>> {
        let gateway_url = rox_api.gateway_url();
        Box::pin(async move {
            dial(&gateway_url, token, capabilities)
                .await
                .map_err(map_ws_error)
        })
    }
}

/// Dial the runtime gateway, presenting the harness credential, client version,
/// and `capabilities` in `x-macro-runtime-accepts`. Pass the running engine's
/// own set: it refuses every request outside it.
pub async fn dial(
    gateway_url: &str,
    harness_token: &str,
    capabilities: ExecutorCapabilities,
) -> Result<RuntimeChannel, tungstenite::Error> {
    let mut request = gateway_url.into_client_request()?;
    let headers = request.headers_mut();
    let token = harness_token.parse().map_err(bad_header)?;
    headers.insert(crate::config::HARNESS_TOKEN_HEADER, token);
    // The service sends optional messages and executor commands only for the
    // capability tags this daemon explicitly lists alongside `leases`.
    headers.insert(
        RUNTIME_ACCEPTS_HEADER,
        capabilities
            .to_header_value(&[ACCEPTS_AGENTS_CHANGED])
            .parse()
            .map_err(bad_header)?,
    );
    headers.insert(
        RUNTIME_VERSION_HEADER,
        crate::update::VERSION.parse().map_err(bad_header)?,
    );
    let (stream, _response) = tokio_tungstenite::connect_async(request).await?;
    Ok(connect_runtime(stream))
}

/// Convert a WebSocket dial failure into a transport-agnostic [`DialError`].
/// Retry transport failures, server errors, 408, and 429 (honoring
/// `Retry-After` when present); other 4xx responses require operator action.
pub(crate) fn map_ws_error(error: tungstenite::Error) -> DialError {
    if matches!(error, tungstenite::Error::Url(_)) {
        return DialError::fatal(error.to_string());
    }
    let tungstenite::Error::Http(ref response) = error else {
        return DialError::retryable(error.to_string(), None);
    };
    let status = response.status();
    let retry_after = response
        .headers()
        .get(tungstenite::http::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let retryable = !status.is_client_error()
        || status == tungstenite::http::StatusCode::REQUEST_TIMEOUT
        || status == tungstenite::http::StatusCode::TOO_MANY_REQUESTS;
    if retryable {
        DialError::retryable(error.to_string(), retry_after)
    } else {
        DialError::fatal(error.to_string())
    }
}

fn bad_header(_: tungstenite::http::header::InvalidHeaderValue) -> tungstenite::Error {
    tungstenite::Error::Url(tungstenite::error::UrlError::UnableToConnect(
        "the harness credential or accepts header is not a valid header value".to_owned(),
    ))
}
