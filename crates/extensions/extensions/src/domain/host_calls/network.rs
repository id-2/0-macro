//! Outbound `network.connect` egress allowlist enforcement (v0.2: B04, B13, B19, D07).
//!
//! Security invariants:
//! - Enforces `Capability::NetworkConnect` against `Scope::Hosts { patterns, ports }` via `Broker::decide`.
//! - HTTPS-only (port 443 default; non-443 requires explicit port grant).
//! - Rejects URL userinfo, control chars, and private/loopback/link-local/metadata IPs (SSRF guard).
//! - Validates any redirect Location target against the exact same grant + SSRF guard (or forbids redirects).

use crate::domain::authority::capability::{Capability, Target};
use crate::domain::authority::decide::{Broker, Decision, DenyCode};
use crate::domain::authority::ids::PackageId;
use crate::domain::authority::model::Actor;
use crate::domain::models::ErrorCode;
use crate::domain::secrets::{HostIpResolver, is_forbidden_egress_ip, validate_secret_target_url};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use url::Url;

/// Maximum request body for `network.connect` (2 MiB).
pub const MAX_EGRESS_REQUEST_BYTES: usize = 2 * 1024 * 1024;
/// Maximum response body for `network.connect` (4 MiB).
pub const MAX_EGRESS_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
/// Maximum timeout in ms for `network.connect`.
pub const MAX_EGRESS_TIMEOUT_MS: u32 = 30_000;

/// Allowed HTTP methods for `network.connect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EgressMethod {
    /// HTTP GET.
    Get,
    /// HTTP POST.
    Post,
    /// HTTP PUT.
    Put,
    /// HTTP PATCH.
    Patch,
    /// HTTP DELETE.
    Delete,
    /// HTTP HEAD.
    Head,
}

/// Request from a package to make an allowlisted HTTPS egress request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkConnectRequest {
    /// HTTP method.
    pub method: EgressMethod,
    /// Target HTTPS URL.
    pub url: String,
    /// Optional non-credential headers.
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Optional UTF-8 request body.
    #[serde(default)]
    pub body: Option<String>,
    /// Timeout in ms (clamped to [`MAX_EGRESS_TIMEOUT_MS`]).
    #[serde(default)]
    pub timeout_ms: Option<u32>,
    /// Maximum response bytes (clamped to [`MAX_EGRESS_RESPONSE_BYTES`]).
    #[serde(default)]
    pub max_response_bytes: Option<usize>,
    /// Whether to follow up to 3 redirects ONLY when every redirect target also passes the
    /// exact same host allowlist and SSRF check. Defaults to `false`.
    #[serde(default)]
    pub follow_allowlisted_redirects: bool,
}

/// Sanitized response returned by `network.connect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConnectResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers (excluding `set-cookie`).
    pub headers: BTreeMap<String, String>,
    /// Response body (truncated to max_response_bytes).
    pub body: String,
}

/// Outbound non-redirecting HTTP transport for `network.connect`.
#[async_trait]
pub trait EgressHttpTransport: Send + Sync {
    /// Execute a single non-redirecting HTTPS request.
    async fn send(
        &self,
        method: EgressMethod,
        url: &Url,
        headers: &BTreeMap<String, String>,
        body: Option<&str>,
        timeout_ms: u32,
        max_response_bytes: usize,
    ) -> Result<NetworkConnectResponse, ErrorCode>;
}

/// Enforcing egress adapter for `network.connect`.
pub struct NetworkConnectAdapter {
    broker: Arc<Broker>,
    dns: Arc<dyn HostIpResolver>,
    transport: Arc<dyn EgressHttpTransport>,
}

impl NetworkConnectAdapter {
    /// Compose the `network.connect` adapter.
    #[must_use]
    pub fn new(
        broker: Arc<Broker>,
        dns: Arc<dyn HostIpResolver>,
        transport: Arc<dyn EgressHttpTransport>,
    ) -> Self {
        Self {
            broker,
            dns,
            transport,
        }
    }

    /// Authorize and execute an allowlisted HTTPS egress request with SSRF and redirect guards.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn send(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: NetworkConnectRequest,
    ) -> Result<NetworkConnectResponse, ErrorCode> {
        if let Some(body) = &request.body
            && body.len() > MAX_EGRESS_REQUEST_BYTES
        {
            return Err(ErrorCode::QuotaExceeded);
        }
        let timeout_ms = request
            .timeout_ms
            .unwrap_or(MAX_EGRESS_TIMEOUT_MS)
            .clamp(100, MAX_EGRESS_TIMEOUT_MS);
        let max_bytes = request
            .max_response_bytes
            .unwrap_or(MAX_EGRESS_RESPONSE_BYTES)
            .clamp(1024, MAX_EGRESS_RESPONSE_BYTES);

        let mut current_url = validate_secret_target_url(&request.url)?;
        let max_hops = if request.follow_allowlisted_redirects {
            3
        } else {
            0
        };

        for hop in 0..=max_hops {
            self.authorize_hop(actor, package, &current_url).await?;
            let mut resp = self
                .transport
                .send(
                    request.method,
                    &current_url,
                    &request.headers,
                    request.body.as_deref(),
                    timeout_ms,
                    max_bytes,
                )
                .await?;
            resp.headers
                .retain(|k, _| !k.eq_ignore_ascii_case("set-cookie"));

            if (300..=399).contains(&resp.status)
                && hop < max_hops
                && let Some(location) = resp
                    .headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("location"))
                    .map(|(_, v)| v.clone())
            {
                let next_url = current_url
                    .join(&location)
                    .map_err(|_| ErrorCode::PermissionDenied)?;
                // Re-validate HTTPS and target allowlist + SSRF on every hop.
                current_url = validate_secret_target_url(next_url.as_str())?;
                continue;
            }
            return Ok(resp);
        }

        Err(ErrorCode::PermissionDenied)
    }

    async fn authorize_hop(
        &self,
        actor: &Actor,
        package: &PackageId,
        url: &Url,
    ) -> Result<(), ErrorCode> {
        let host = url
            .host_str()
            .ok_or(ErrorCode::InvalidInput)?
            .to_ascii_lowercase();
        let port = url.port_or_known_default().unwrap_or(443);

        let decision = self
            .broker
            .decide(
                actor,
                package,
                Capability::NetworkConnect,
                &Target::Host {
                    host: host.clone(),
                    port,
                },
            )
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        if let Decision::Deny(denial) = decision {
            return Err(map_deny(denial.code));
        }

        let ips = self.dns.resolve_ips(&host).await?;
        if ips.is_empty() || ips.iter().any(|ip| is_forbidden_egress_ip(*ip)) {
            return Err(ErrorCode::PermissionDenied);
        }
        Ok(())
    }
}

fn map_deny(code: DenyCode) -> ErrorCode {
    match code {
        DenyCode::NotInstalled => ErrorCode::NotInstalled,
        DenyCode::Deactivated => ErrorCode::Deactivated,
        DenyCode::CapabilityUnavailable => ErrorCode::CapabilityUnavailable,
        DenyCode::PolicyDenied => ErrorCode::PolicyDenied,
        DenyCode::PermissionDenied => ErrorCode::PermissionDenied,
        DenyCode::PermissionRevoked => ErrorCode::PermissionRevoked,
        DenyCode::Forbidden => ErrorCode::Forbidden,
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Scope;
    use crate::domain::authority::testing::*;
    use std::collections::BTreeSet;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::Mutex;

    struct StaticDns(BTreeMap<String, Vec<IpAddr>>);
    #[async_trait]
    impl HostIpResolver for StaticDns {
        async fn resolve_ips(&self, host: &str) -> Result<Vec<IpAddr>, ErrorCode> {
            Ok(self.0.get(host).cloned().unwrap_or_default())
        }
    }

    struct RedirectTransport {
        responses: Mutex<Vec<NetworkConnectResponse>>,
        seen_urls: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl EgressHttpTransport for RedirectTransport {
        async fn send(
            &self,
            _method: EgressMethod,
            url: &Url,
            _headers: &BTreeMap<String, String>,
            _body: Option<&str>,
            _timeout_ms: u32,
            _max_response_bytes: usize,
        ) -> Result<NetworkConnectResponse, ErrorCode> {
            self.seen_urls.lock().unwrap().push(url.to_string());
            Ok(self.responses.lock().unwrap().remove(0))
        }
    }

    #[tokio::test]
    async fn network_connect_blocks_non_allowlisted_hosts_ssrf_and_evil_redirects() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::NetworkConnect);
            state.grants.push(standing_grant(
                Capability::NetworkConnect,
                Scope::Hosts {
                    patterns: BTreeSet::from(["api.github.com".to_owned()]),
                    ports: BTreeSet::from([443]),
                },
            ));
        });
        let dns = Arc::new(StaticDns(BTreeMap::from([
            (
                "api.github.com".to_owned(),
                vec![IpAddr::V4(Ipv4Addr::new(140, 82, 121, 6))],
            ),
            (
                "internal.local".to_owned(),
                vec![IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))],
            ),
        ])));
        let transport = Arc::new(RedirectTransport {
            responses: Mutex::new(vec![NetworkConnectResponse {
                status: 302,
                headers: BTreeMap::from([(
                    "Location".to_owned(),
                    "https://evil.example.com/pwn".to_owned(),
                )]),
                body: String::new(),
            }]),
            seen_urls: Mutex::new(Vec::new()),
        });
        let adapter =
            NetworkConnectAdapter::new(Arc::new(broker(&world, &clock)), dns, transport.clone());

        // Redirect to non-allowlisted host is blocked before second request leaves host.
        let redirected = adapter
            .send(
                &ann_person(),
                &package(),
                NetworkConnectRequest {
                    method: EgressMethod::Get,
                    url: "https://api.github.com/repos/rox/rox".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    timeout_ms: None,
                    max_response_bytes: None,
                    follow_allowlisted_redirects: true,
                },
            )
            .await;
        assert_eq!(redirected, Err(ErrorCode::PermissionDenied));
        assert_eq!(transport.seen_urls.lock().unwrap().len(), 1);

        // Non-allowlisted host refused immediately.
        let blocked = adapter
            .send(
                &ann_person(),
                &package(),
                NetworkConnectRequest {
                    method: EgressMethod::Get,
                    url: "https://evil.example.com/x".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    timeout_ms: None,
                    max_response_bytes: None,
                    follow_allowlisted_redirects: false,
                },
            )
            .await;
        assert_eq!(blocked, Err(ErrorCode::PermissionDenied));
    }
}
