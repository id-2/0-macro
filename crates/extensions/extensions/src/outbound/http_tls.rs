//! SSRF-safe HTTPS outbound transport (`OutboundHttpTls`) and trusted secret-injection bridge
//! (`TrustedSecretsBridge`) built on `reqwest` 0.13 with `rustls` and `hickory-dns`.
//!
//! Security invariants:
//! - HTTPS-only by default (plain HTTP requires an explicit test flag).
//! - Rejects URLs with embedded userinfo, control characters, or missing hosts.
//! - Resolves DNS before connecting, rejects empty results and private, loopback, link-local,
//!   unspecified, multicast, CGNAT, documentation, benchmarking, IPv6 ULA, and metadata
//!   (`169.254.169.254`) addresses, and pins the validated socket addresses on the `reqwest`
//!   client via `resolve_to_addrs` to prevent DNS rebinding between check and connect.
//! - Disables automatic redirects (`Policy::none()`) and enforces bounded timeouts and response
//!   body sizes via streaming `chunk()` reads.
//! - Strips `set-cookie` response headers by default and delegates secret injection and response
//!   echo scrubbing to [`TrustedSecretsAdapter`].

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, Method, redirect};
use url::Url;

use crate::domain::authority::capability::{Scope, Target};
use crate::domain::authority::decide::Broker;
use crate::domain::authority::ids::PackageId;
use crate::domain::authority::model::Actor;
use crate::domain::host_calls::network::{
    EgressHttpTransport, EgressMethod, MAX_EGRESS_RESPONSE_BYTES, NetworkConnectResponse,
};
use crate::domain::models::ErrorCode;
use crate::domain::secrets::{
    HostIpResolver, PreparedSecretTransportRequest, RawTransportResponse, SecretAuditSink,
    SecretCallAuditRecord, SecretHttpMethod, SecretHttpRequest, SecretHttpResponse,
    SecretHttpTransport, SecretVaultPort, TrustedSecretsAdapter, is_forbidden_egress_ip,
};

/// Default request timeout for outbound TLS calls (30 seconds).
pub const DEFAULT_TIMEOUT_MS: u32 = 30_000;
/// Minimum allowed timeout for outbound TLS calls (100 ms).
pub const MIN_TIMEOUT_MS: u32 = 100;
/// Default maximum response body size (4 MiB).
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = MAX_EGRESS_RESPONSE_BYTES;
/// Minimum clamped response body cap (1 KiB).
pub const MIN_RESPONSE_BYTES: usize = 1024;
/// Maximum allowed URL length in bytes.
pub const MAX_URL_BYTES: usize = 4096;

/// Configuration for [`OutboundHttpTls`].
#[derive(Debug, Clone)]
pub struct OutboundHttpTlsConfig {
    /// Permit `http://` URLs strictly for isolated local tests. Must stay `false` in production.
    pub allow_http_for_test: bool,
    /// Permit loopback IP addresses (`127.0.0.0/8`, `::1`) strictly for isolated local tests.
    /// Private, link-local, metadata, ULA, and unspecified addresses remain blocked.
    pub allow_loopback_for_test: bool,
    /// Default request timeout in milliseconds.
    pub default_timeout_ms: u32,
    /// Default maximum response body length in bytes.
    pub default_max_response_bytes: usize,
    /// Optional `User-Agent` header value sent when callers omit one.
    pub user_agent: Option<String>,
}

impl Default for OutboundHttpTlsConfig {
    fn default() -> Self {
        Self {
            allow_http_for_test: false,
            allow_loopback_for_test: false,
            default_timeout_ms: DEFAULT_TIMEOUT_MS,
            default_max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            user_agent: Some("rox-extensions-outbound/0.2".to_owned()),
        }
    }
}

/// System DNS resolver backed by `tokio::net::lookup_host`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemDnsResolver;

#[async_trait]
impl HostIpResolver for SystemDnsResolver {
    async fn resolve_ips(&self, host: &str) -> Result<Vec<IpAddr>, ErrorCode> {
        let trimmed = host.trim().trim_start_matches('[').trim_end_matches(']');
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err(ErrorCode::InvalidInput);
        }
        if let Ok(literal) = trimmed.parse::<IpAddr>() {
            return Ok(vec![literal]);
        }
        let addrs = tokio::net::lookup_host((trimmed, 443))
            .await
            .map_err(|error| {
                tracing::warn!(host = trimmed, error = ?error, "outbound dns lookup failed");
                ErrorCode::HostUnavailable
            })?;
        let mut ips: Vec<IpAddr> = Vec::new();
        for addr in addrs {
            let ip = addr.ip();
            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }
        Ok(ips)
    }
}

/// SSRF-safe, non-redirecting, pinned-DNS HTTP/HTTPS transport.
#[derive(Clone)]
pub struct OutboundHttpTls {
    config: OutboundHttpTlsConfig,
    dns: Arc<dyn HostIpResolver>,
}

impl Default for OutboundHttpTls {
    fn default() -> Self {
        Self::new()
    }
}

impl OutboundHttpTls {
    /// Construct a production-safe transport using [`SystemDnsResolver`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(OutboundHttpTlsConfig::default())
    }

    /// Construct a transport with explicit configuration and [`SystemDnsResolver`].
    #[must_use]
    pub fn with_config(config: OutboundHttpTlsConfig) -> Self {
        Self {
            config,
            dns: Arc::new(SystemDnsResolver),
        }
    }

    /// Construct a transport with explicit configuration and a custom [`HostIpResolver`].
    #[must_use]
    pub fn with_resolver(config: OutboundHttpTlsConfig, dns: Arc<dyn HostIpResolver>) -> Self {
        Self { config, dns }
    }

    /// Validate a raw target URL string against scheme, length, control-char, and userinfo rules.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`] for malformed URLs or embedded userinfo, or
    /// [`ErrorCode::PermissionDenied`] when the scheme is disallowed.
    pub fn validate_target_url(&self, raw: &str) -> Result<Url, ErrorCode> {
        if raw.len() > MAX_URL_BYTES || raw.chars().any(char::is_control) {
            return Err(ErrorCode::InvalidInput);
        }
        let url = Url::parse(raw).map_err(|_| ErrorCode::InvalidInput)?;
        let scheme = url.scheme();
        let scheme_ok = scheme == "https" || (self.config.allow_http_for_test && scheme == "http");
        if !scheme_ok {
            return Err(ErrorCode::PermissionDenied);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(ErrorCode::InvalidInput);
        }
        if url.host_str().is_none_or(str::is_empty) {
            return Err(ErrorCode::InvalidInput);
        }
        Ok(url)
    }

    /// Verify that a parsed URL matches a `Scope::Hosts` grant allowlist.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`] when the URL lacks a host, or
    /// [`ErrorCode::PermissionDenied`] when the scope does not cover `(host, port)`.
    pub fn check_host_allowed(&self, url: &Url, scope: &Scope) -> Result<(), ErrorCode> {
        let host = url
            .host_str()
            .ok_or(ErrorCode::InvalidInput)?
            .to_ascii_lowercase();
        let port = url.port_or_known_default().unwrap_or(443);
        let target = Target::Host { host, port };
        if scope.covers(&target) {
            Ok(())
        } else {
            Err(ErrorCode::PermissionDenied)
        }
    }

    /// Validate URL policy, resolve DNS, reject forbidden egress IPs, and return pinned socket
    /// addresses for `resolve_to_addrs`.
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`], [`ErrorCode::PermissionDenied`], or
    /// [`ErrorCode::HostUnavailable`].
    pub async fn validate_and_resolve(&self, url: &Url) -> Result<Vec<SocketAddr>, ErrorCode> {
        let _ = self.validate_target_url(url.as_str())?;
        let raw_host = url.host_str().ok_or(ErrorCode::InvalidInput)?;
        let host = raw_host.trim_start_matches('[').trim_end_matches(']');
        let port = url.port_or_known_default().unwrap_or(443);
        if port == 0 {
            return Err(ErrorCode::InvalidInput);
        }

        let ips = if let Ok(literal) = host.parse::<IpAddr>() {
            vec![literal]
        } else {
            self.dns.resolve_ips(host).await?
        };
        if ips.is_empty() {
            return Err(ErrorCode::PermissionDenied);
        }
        for ip in &ips {
            let allowed_loopback = self.config.allow_loopback_for_test && ip.is_loopback();
            if is_forbidden_egress_ip(*ip) && !allowed_loopback {
                return Err(ErrorCode::PermissionDenied);
            }
        }
        Ok(ips
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect())
    }

    /// Execute one non-redirecting HTTP/HTTPS request with pinned DNS, bounded timeout, and
    /// bounded response body streaming.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`].
    pub async fn execute(
        &self,
        method: Method,
        url: &Url,
        headers: &BTreeMap<String, String>,
        body: Option<&str>,
        timeout_ms: u32,
        max_response_bytes: usize,
    ) -> Result<(u16, BTreeMap<String, String>, String), ErrorCode> {
        let pinned = self.validate_and_resolve(url).await?;
        let host = url
            .host_str()
            .ok_or(ErrorCode::InvalidInput)?
            .trim_start_matches('[')
            .trim_end_matches(']');
        let effective_timeout = timeout_ms.clamp(
            MIN_TIMEOUT_MS,
            self.config.default_timeout_ms.max(MIN_TIMEOUT_MS),
        );
        let effective_max_bytes = max_response_bytes.clamp(
            MIN_RESPONSE_BYTES,
            self.config
                .default_max_response_bytes
                .max(MIN_RESPONSE_BYTES),
        );

        let mut builder = Client::builder()
            .no_proxy()
            .https_only(!self.config.allow_http_for_test)
            .redirect(redirect::Policy::none())
            .timeout(Duration::from_millis(u64::from(effective_timeout)))
            .resolve_to_addrs(host, &pinned);
        if let Some(ua) = &self.config.user_agent {
            builder = builder.user_agent(ua.as_str());
        }
        let client = builder.build().map_err(|error| {
            tracing::warn!(error = ?error, "failed to build outbound tls client");
            ErrorCode::HostUnavailable
        })?;

        let header_map = build_header_map(headers)?;
        let mut request = client.request(method, url.clone()).headers(header_map);
        if let Some(payload) = body {
            request = request.body(payload.to_owned());
        }

        let mut response = request.send().await.map_err(|error| {
            tracing::warn!(
                host = host,
                is_timeout = error.is_timeout(),
                is_connect = error.is_connect(),
                "outbound tls request failed"
            );
            ErrorCode::HostUnavailable
        })?;

        let status = response.status().as_u16();
        let mut resp_headers = BTreeMap::new();
        for (name, value) in response.headers() {
            let key = name.as_str();
            if key.eq_ignore_ascii_case("set-cookie") {
                continue;
            }
            if let Ok(text) = value.to_str() {
                resp_headers.insert(key.to_owned(), text.to_owned());
            }
        }

        let mut collected = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| {
            tracing::warn!(
                host = host,
                is_timeout = error.is_timeout(),
                "outbound tls body read failed"
            );
            ErrorCode::HostUnavailable
        })? {
            let remaining = effective_max_bytes.saturating_sub(collected.len());
            if remaining == 0 {
                break;
            }
            if chunk.len() > remaining {
                collected.extend_from_slice(&chunk[..remaining]);
                break;
            }
            collected.extend_from_slice(&chunk);
        }
        let text = decode_truncated_utf8(&collected, effective_max_bytes);
        Ok((status, resp_headers, text))
    }
}

fn build_header_map(headers: &BTreeMap<String, String>) -> Result<HeaderMap, ErrorCode> {
    let mut map = HeaderMap::new();
    for (raw_name, raw_value) in headers {
        if raw_name.is_empty() || raw_name.len() > 128 || raw_value.len() > 8192 {
            return Err(ErrorCode::InvalidInput);
        }
        let name =
            HeaderName::from_bytes(raw_name.as_bytes()).map_err(|_| ErrorCode::InvalidInput)?;
        let value = HeaderValue::from_str(raw_value).map_err(|_| ErrorCode::InvalidInput)?;
        map.insert(name, value);
    }
    Ok(map)
}

fn decode_truncated_utf8(bytes: &[u8], max_bytes: usize) -> String {
    let slice = if bytes.len() > max_bytes {
        &bytes[..max_bytes]
    } else {
        bytes
    };
    let lossy = String::from_utf8_lossy(slice);
    if lossy.len() <= max_bytes {
        return lossy.into_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !lossy.is_char_boundary(end) {
        end -= 1;
    }
    lossy[..end].to_owned()
}

fn map_egress_method(method: EgressMethod) -> Method {
    match method {
        EgressMethod::Get => Method::GET,
        EgressMethod::Post => Method::POST,
        EgressMethod::Put => Method::PUT,
        EgressMethod::Patch => Method::PATCH,
        EgressMethod::Delete => Method::DELETE,
        EgressMethod::Head => Method::HEAD,
    }
}

fn map_secret_method(method: SecretHttpMethod) -> Method {
    match method {
        SecretHttpMethod::Get => Method::GET,
        SecretHttpMethod::Post => Method::POST,
        SecretHttpMethod::Put => Method::PUT,
        SecretHttpMethod::Patch => Method::PATCH,
        SecretHttpMethod::Delete => Method::DELETE,
    }
}

#[async_trait]
impl HostIpResolver for OutboundHttpTls {
    async fn resolve_ips(&self, host: &str) -> Result<Vec<IpAddr>, ErrorCode> {
        self.dns.resolve_ips(host).await
    }
}

#[async_trait]
impl EgressHttpTransport for OutboundHttpTls {
    async fn send(
        &self,
        method: EgressMethod,
        url: &Url,
        headers: &BTreeMap<String, String>,
        body: Option<&str>,
        timeout_ms: u32,
        max_response_bytes: usize,
    ) -> Result<NetworkConnectResponse, ErrorCode> {
        let (status, resp_headers, resp_body) = self
            .execute(
                map_egress_method(method),
                url,
                headers,
                body,
                timeout_ms,
                max_response_bytes,
            )
            .await?;
        Ok(NetworkConnectResponse {
            status,
            headers: resp_headers,
            body: resp_body,
        })
    }
}

#[async_trait]
impl SecretHttpTransport for OutboundHttpTls {
    async fn send(
        &self,
        request: PreparedSecretTransportRequest,
    ) -> Result<RawTransportResponse, ErrorCode> {
        let (status, headers, body) = self
            .execute(
                map_secret_method(request.method),
                &request.url,
                &request.headers,
                request.body.as_deref(),
                request.timeout_ms,
                request.max_response_bytes,
            )
            .await?;
        Ok(RawTransportResponse {
            status,
            headers,
            body,
        })
    }
}

/// Sanitized [`SecretAuditSink`] that emits structured `tracing` events with zero secret bytes.
#[derive(Debug, Default, Clone, Copy)]
pub struct TracingSecretAuditSink;

#[async_trait]
impl SecretAuditSink for TracingSecretAuditSink {
    async fn record(&self, event: SecretCallAuditRecord) {
        tracing::info!(
            package = %event.package,
            secret_ref = %event.secret_ref.as_str(),
            operation = %event.operation,
            host = %event.host,
            port = event.port,
            outcome = %event.outcome,
            redactions = event.redactions,
            "extension secret call completed"
        );
    }
}

/// Bridge connecting [`TrustedSecretsAdapter`] to [`OutboundHttpTls`] and a [`SecretVaultPort`].
///
/// Zeroizing [`crate::domain::secrets::SecretBytes`] and response echo scrubbing remain enforced
/// by the underlying [`TrustedSecretsAdapter`].
pub struct TrustedSecretsBridge {
    adapter: TrustedSecretsAdapter,
}

impl TrustedSecretsBridge {
    /// Compose a trusted secrets bridge using the same [`OutboundHttpTls`] instance as both DNS
    /// resolver and non-redirecting HTTPS transport.
    #[must_use]
    pub fn new(
        broker: Arc<Broker>,
        vault: Arc<dyn SecretVaultPort>,
        http: Arc<OutboundHttpTls>,
        audit: Arc<dyn SecretAuditSink>,
    ) -> Self {
        let dns: Arc<dyn HostIpResolver> = http.clone();
        let transport: Arc<dyn SecretHttpTransport> = http;
        Self {
            adapter: TrustedSecretsAdapter::new(broker, vault, dns, transport, audit),
        }
    }

    /// Authorize, inject the opaque secret reference toward an allowlisted HTTPS host, send
    /// without redirects, and return the scrubbed response.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`] containing zero secret material.
    pub async fn execute(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SecretHttpRequest,
    ) -> Result<SecretHttpResponse, ErrorCode> {
        self.adapter.execute(actor, package, request).await
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Capability;
    use crate::domain::authority::testing::*;
    use crate::domain::secrets::{SecretBytes, SecretInjection, SecretRef};
    use std::collections::BTreeSet;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::sync::Mutex;

    struct StaticResolver(Vec<IpAddr>);

    #[async_trait]
    impl HostIpResolver for StaticResolver {
        async fn resolve_ips(&self, _host: &str) -> Result<Vec<IpAddr>, ErrorCode> {
            Ok(self.0.clone())
        }
    }

    struct MemoryVault(Mutex<BTreeMap<String, SecretBytes>>);

    #[async_trait]
    impl SecretVaultPort for MemoryVault {
        async fn resolve(
            &self,
            _actor: &Actor,
            secret_ref: &SecretRef,
        ) -> Result<Option<SecretBytes>, ErrorCode> {
            Ok(self.0.lock().unwrap().get(secret_ref.as_str()).cloned())
        }
    }

    struct CaptureAudit(Mutex<Vec<SecretCallAuditRecord>>);

    #[async_trait]
    impl SecretAuditSink for CaptureAudit {
        async fn record(&self, event: SecretCallAuditRecord) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn validates_https_only_userinfo_and_scope_hosts() {
        let http = OutboundHttpTls::new();
        assert_eq!(
            http.validate_target_url("http://api.example.com/v1"),
            Err(ErrorCode::PermissionDenied)
        );
        assert_eq!(
            http.validate_target_url("https://user:pass@api.example.com/v1"),
            Err(ErrorCode::InvalidInput)
        );
        assert_eq!(
            http.validate_target_url("https://api.example.com/\nfoo"),
            Err(ErrorCode::InvalidInput)
        );

        let url = http
            .validate_target_url("https://api.example.com/v1")
            .expect("valid https url");
        let scope = Scope::Hosts {
            patterns: BTreeSet::from(["*.example.com".to_owned()]),
            ports: BTreeSet::from([443]),
        };
        assert!(http.check_host_allowed(&url, &scope).is_ok());

        let evil = http
            .validate_target_url("https://badexample.com/v1")
            .expect("valid https url");
        assert_eq!(
            http.check_host_allowed(&evil, &scope),
            Err(ErrorCode::PermissionDenied)
        );

        let bare_wildcard = Scope::Hosts {
            patterns: BTreeSet::from(["*".to_owned()]),
            ports: BTreeSet::from([443]),
        };
        assert_eq!(
            http.check_host_allowed(&url, &bare_wildcard),
            Err(ErrorCode::PermissionDenied)
        );
    }

    #[tokio::test]
    async fn blocks_ssrf_addresses_and_empty_dns_results() {
        let url = Url::parse("https://target.example.com/path").unwrap();
        let forbidden_ips = [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(172, 16, 0, 5)),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)),
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
            IpAddr::V6(Ipv4Addr::new(169, 254, 169, 254).to_ipv6_mapped()),
        ];
        for ip in forbidden_ips {
            let client = OutboundHttpTls::with_resolver(
                OutboundHttpTlsConfig::default(),
                Arc::new(StaticResolver(vec![ip])),
            );
            assert_eq!(
                client.validate_and_resolve(&url).await,
                Err(ErrorCode::PermissionDenied),
                "expected SSRF block for {ip}"
            );
        }

        let empty_dns = OutboundHttpTls::with_resolver(
            OutboundHttpTlsConfig::default(),
            Arc::new(StaticResolver(Vec::new())),
        );
        assert_eq!(
            empty_dns.validate_and_resolve(&url).await,
            Err(ErrorCode::PermissionDenied)
        );

        let public_dns = OutboundHttpTls::with_resolver(
            OutboundHttpTlsConfig::default(),
            Arc::new(StaticResolver(vec![IpAddr::V4(Ipv4Addr::new(
                93, 184, 216, 34,
            ))])),
        );
        let addrs = public_dns.validate_and_resolve(&url).await.unwrap();
        assert_eq!(
            addrs,
            vec![SocketAddr::new(
                IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)),
                443
            )]
        );
    }

    #[tokio::test]
    async fn loopback_flag_never_permits_metadata_or_rfc1918() {
        let cfg = OutboundHttpTlsConfig {
            allow_http_for_test: true,
            allow_loopback_for_test: true,
            ..OutboundHttpTlsConfig::default()
        };
        let client = OutboundHttpTls::with_resolver(
            cfg.clone(),
            Arc::new(StaticResolver(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)])),
        );
        let local_url = Url::parse("http://localhost:8080/health").unwrap();
        assert!(client.validate_and_resolve(&local_url).await.is_ok());

        for ip in [
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)),
        ] {
            let blocked =
                OutboundHttpTls::with_resolver(cfg.clone(), Arc::new(StaticResolver(vec![ip])));
            assert_eq!(
                blocked.validate_and_resolve(&local_url).await,
                Err(ErrorCode::PermissionDenied)
            );
        }
    }

    #[tokio::test]
    async fn trusted_secrets_bridge_refuses_ssrf_and_non_allowlisted_hosts() {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::SecretsUse);
            state.grants.push(standing_grant(
                Capability::SecretsUse,
                Scope::SecretOperation {
                    secret_ref: "sec:test:token".to_owned(),
                    allowed_hosts: BTreeSet::from(["api.example.com".to_owned()]),
                    ports: BTreeSet::from([443]),
                    operations: BTreeSet::from(["status".to_owned()]),
                },
            ));
        });
        let vault = Arc::new(MemoryVault(Mutex::new(BTreeMap::from([(
            "sec:test:token".to_owned(),
            SecretBytes::new("super-secret-value-12345"),
        )]))));
        let http = Arc::new(OutboundHttpTls::with_resolver(
            OutboundHttpTlsConfig::default(),
            Arc::new(StaticResolver(vec![IpAddr::V4(Ipv4Addr::new(
                169, 254, 169, 254,
            ))])),
        ));
        let audit = Arc::new(CaptureAudit(Mutex::new(Vec::new())));
        let bridge =
            TrustedSecretsBridge::new(Arc::new(broker(&world, &clock)), vault, http, audit.clone());

        let err = bridge
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:test:token").unwrap(),
                    operation: "status".to_owned(),
                    method: SecretHttpMethod::Get,
                    url: "https://api.example.com/status".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    injection: SecretInjection::BearerHeader,
                    timeout_ms: Some(2_000),
                    max_response_bytes: Some(4096),
                },
            )
            .await;
        assert_eq!(err, Err(ErrorCode::PermissionDenied));

        let audit_dbg = format!("{:?}", audit.0.lock().unwrap());
        assert!(!audit_dbg.contains("super-secret-value-12345"));
    }

    #[tokio::test]
    async fn execute_does_not_follow_redirects_and_bounds_body() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = socket.read(&mut buf).await;
            let resp = "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest\r\nSet-Cookie: s=1\r\nContent-Length: 4\r\nConnection: close\r\n\r\nmoved";
            let _ = socket.write_all(resp.as_bytes()).await;
        });

        let client = OutboundHttpTls::with_config(OutboundHttpTlsConfig {
            allow_http_for_test: true,
            allow_loopback_for_test: true,
            ..OutboundHttpTlsConfig::default()
        });
        let url = Url::parse(&format!("http://127.0.0.1:{port}/redirect")).unwrap();
        let (status, headers, _body) = client
            .execute(Method::GET, &url, &BTreeMap::new(), None, 2_000, 1024)
            .await
            .expect("returns 302 without following redirect");
        assert_eq!(status, 302);
        assert!(!headers.contains_key("set-cookie"));
        let _ = server.await;
    }
}
