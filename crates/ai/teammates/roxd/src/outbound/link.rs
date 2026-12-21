//! The dial-out link to the harness service's runtime gateway.

use agent_runtime_protocol_core::connection::RuntimeChannel;
use agent_runtime_protocol_core::schema::executor::ExecutorCapabilities;
use agent_runtime_protocol_outbound::websocket::connect_runtime;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use {
    agent_runtime_protocol_core::schema::v0::ACCEPTS_AGENTS_CHANGED,
    agent_runtime_protocol_core::schema::v0::RUNTIME_ACCEPTS_HEADER,
};

/// Dial the runtime gateway with the default v0.1 `roxd` executor capabilities.
pub async fn dial(
    gateway_url: &str,
    harness_token: &str,
) -> Result<RuntimeChannel, tokio_tungstenite::tungstenite::Error> {
    dial_with_capabilities(
        gateway_url,
        harness_token,
        ExecutorCapabilities::default_roxd(),
    )
    .await
}

/// Dial the runtime gateway, presenting the harness credential and advertising
/// the exact set of executor capability tags in `x-macro-runtime-accepts`.
pub async fn dial_with_capabilities(
    gateway_url: &str,
    harness_token: &str,
    capabilities: ExecutorCapabilities,
) -> Result<RuntimeChannel, tokio_tungstenite::tungstenite::Error> {
    let mut request = gateway_url.into_client_request()?;
    let headers = request.headers_mut();
    let token = harness_token.parse().map_err(bad_header)?;
    headers.insert(crate::config::HARNESS_TOKEN_HEADER, token);
    // The service sends optional messages and executor commands only for the
    // capability tags this daemon explicitly lists alongside `leases`.
    let accepts_value = capabilities.to_header_value(&[ACCEPTS_AGENTS_CHANGED]);
    let header_value = accepts_value.parse().map_err(bad_header)?;
    headers.insert(RUNTIME_ACCEPTS_HEADER, header_value);
    let (stream, _response) = tokio_tungstenite::connect_async(request).await?;
    Ok(connect_runtime(stream))
}

fn bad_header(
    _: tokio_tungstenite::tungstenite::http::header::InvalidHeaderValue,
) -> tokio_tungstenite::tungstenite::Error {
    tokio_tungstenite::tungstenite::Error::Url(
        tokio_tungstenite::tungstenite::error::UrlError::UnableToConnect(
            "the harness credential or accepts header is not a valid header value".to_owned(),
        ),
    )
}
