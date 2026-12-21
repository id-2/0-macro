//! SSRF-hardened URL validation, DNS preflight, and HTTP fetching for external knowledge capture.

#[cfg(test)]
mod test;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use egress_guard::{is_blocked_host, is_blocked_ip};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use url::Url;

use crate::models::KbCaptureError;

/// Maximum upstream HTTP response payload accepted by the capture client (5 MiB).
pub const MAX_CAPTURE_RESPONSE_BYTES: usize = 5 * 1024 * 1024;

/// Maximum number of HTTP 3xx redirects followed while validating every hop against SSRF rules.
pub const MAX_CAPTURE_REDIRECTS: usize = 5;

const DEFAULT_HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const CAPTURE_USER_AGENT: &str = "RoxKnowledgeCapture/1.0";

/// Parse and validate that `raw_url` uses `http` or `https`, carries no embedded
/// credentials, and does not target localhost, `.local`, `.internal`, or any
/// private, loopback, link-local, CGNAT, multicast, or IPv6-wrapped internal IP literal.
pub fn validate_public_capture_url(raw_url: &str) -> Result<Url, KbCaptureError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(KbCaptureError::InvalidUrl("URL must not be empty".into()));
    }

    let mut url = Url::parse(trimmed).map_err(|err| KbCaptureError::InvalidUrl(err.to_string()))?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err(KbCaptureError::InvalidScheme(url.scheme().to_string()));
    }

    if !url.username().is_empty() || url.password().is_some() {
        return Err(KbCaptureError::InvalidUrl(
            "embedded URL credentials are not permitted".into(),
        ));
    }

    let host = url
        .host_str()
        .ok_or_else(|| KbCaptureError::InvalidUrl("URL is missing a host".into()))?;
    let lower_host = host
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase();

    if lower_host.is_empty() {
        return Err(KbCaptureError::InvalidUrl("URL host is empty".into()));
    }

    if is_blocked_host(&lower_host)
        || lower_host.ends_with(".local")
        || lower_host.ends_with(".internal")
        || lower_host == "metadata.google.internal"
    {
        return Err(KbCaptureError::BlockedEndpoint(host.to_string()));
    }

    url.set_fragment(None);
    Ok(url)
}

/// Resolve `url`'s host via DNS and reject the endpoint if any returned address is non-public.
pub async fn assert_public_dns(url: &Url) -> Result<(), KbCaptureError> {
    let validated = validate_public_capture_url(url.as_str())?;
    let host = validated
        .host_str()
        .ok_or_else(|| KbCaptureError::InvalidUrl("URL is missing a host".into()))?;
    let port = validated.port_or_known_default().unwrap_or(80);
    let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|err| KbCaptureError::Http(format!("DNS lookup failed for {host}: {err}")))?
        .collect();

    if resolved.is_empty() {
        return Err(KbCaptureError::Http(format!(
            "DNS lookup returned no addresses for {host}"
        )));
    }

    for addr in resolved {
        if is_blocked_ip(addr.ip()) {
            tracing::warn!(host, ip = %addr.ip(), "blocked capture request to non-public IP");
            return Err(KbCaptureError::BlockedEndpoint(addr.ip().to_string()));
        }
    }

    Ok(())
}

struct PublicOnlyDnsResolver;

impl Resolve for PublicOnlyDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let hostname = name.as_str().to_owned();
            let lookup = tokio::net::lookup_host((hostname.as_str(), 0u16))
                .await
                .map_err(|err| Box::new(err) as Box<dyn std::error::Error + Send + Sync>)?;

            let public_addrs: Vec<SocketAddr> =
                lookup.filter(|addr| !is_blocked_ip(addr.ip())).collect();

            if public_addrs.is_empty() {
                return Err(Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("refusing connection to non-public host {hostname}"),
                ))
                    as Box<dyn std::error::Error + Send + Sync>);
            }

            let iter: Addrs = Box::new(public_addrs.into_iter());
            Ok(iter)
        })
    }
}

/// SSRF-hardened HTTP client for Web Clipper and external knowledge connectors.
#[derive(Clone)]
pub struct SafeCaptureHttpClient {
    client: reqwest::Client,
    max_response_bytes: usize,
}

impl SafeCaptureHttpClient {
    /// Construct a new [`SafeCaptureHttpClient`] enforcing public-only DNS resolution and redirect guards.
    pub fn new() -> Result<Self, KbCaptureError> {
        Self::with_max_bytes(MAX_CAPTURE_RESPONSE_BYTES)
    }

    /// Construct a [`SafeCaptureHttpClient`] with an explicit byte limit for response bodies.
    pub fn with_max_bytes(max_response_bytes: usize) -> Result<Self, KbCaptureError> {
        let client = reqwest::Client::builder()
            .redirect(Policy::none())
            .timeout(DEFAULT_HTTP_TIMEOUT)
            .user_agent(CAPTURE_USER_AGENT)
            .dns_resolver(Arc::new(PublicOnlyDnsResolver))
            .build()
            .map_err(|err| KbCaptureError::Http(err.to_string()))?;
        Ok(Self {
            client,
            max_response_bytes,
        })
    }

    /// Fetch a UTF-8 text payload from `raw_url`, validating every redirect hop against SSRF rules.
    ///
    /// Returns the final resolved [`Url`] alongside the response body text.
    pub fn get_text<'a>(
        &'a self,
        raw_url: &'a str,
    ) -> impl std::future::Future<Output = Result<(Url, String), KbCaptureError>> + Send + 'a {
        self.get_text_inner(raw_url)
    }

    async fn get_text_inner(&self, raw_url: &str) -> Result<(Url, String), KbCaptureError> {
        let mut current = validate_public_capture_url(raw_url)?;

        for hop in 0..=MAX_CAPTURE_REDIRECTS {
            assert_public_dns(&current).await?;
            let mut response = self
                .client
                .get(current.as_str())
                .header(
                    reqwest::header::ACCEPT,
                    "application/json, application/atom+xml, application/rss+xml, application/xml, text/xml, text/html;q=0.9, text/plain;q=0.8",
                )
                .send()
                .await
                .map_err(|err| KbCaptureError::Http(err.to_string()))?;

            if response.status().is_redirection() {
                if hop == MAX_CAPTURE_REDIRECTS {
                    return Err(KbCaptureError::Http(format!(
                        "exceeded maximum redirect limit ({MAX_CAPTURE_REDIRECTS})"
                    )));
                }
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .ok_or_else(|| {
                        KbCaptureError::Http("redirect response missing Location header".into())
                    })?
                    .to_str()
                    .map_err(|err| {
                        KbCaptureError::Http(format!("invalid Location header: {err}"))
                    })?;
                let next_url = current
                    .join(location)
                    .map_err(|err| KbCaptureError::InvalidUrl(err.to_string()))?;
                current = validate_public_capture_url(next_url.as_str())?;
                continue;
            }

            if !response.status().is_success() {
                return Err(KbCaptureError::Http(format!(
                    "upstream returned HTTP {}",
                    response.status()
                )));
            }

            if let Some(len) = response.content_length()
                && len > self.max_response_bytes as u64
            {
                return Err(KbCaptureError::PayloadTooLarge {
                    actual: len,
                    max: self.max_response_bytes as u64,
                });
            }

            let mut body_bytes = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|err| KbCaptureError::Http(err.to_string()))?
            {
                let next_len = body_bytes.len().saturating_add(chunk.len());
                if next_len > self.max_response_bytes {
                    return Err(KbCaptureError::PayloadTooLarge {
                        actual: next_len as u64,
                        max: self.max_response_bytes as u64,
                    });
                }
                body_bytes.extend_from_slice(&chunk);
            }

            let text = String::from_utf8_lossy(&body_bytes).into_owned();
            return Ok((current, text));
        }

        Err(KbCaptureError::Http("redirect loop terminated".into()))
    }
}
