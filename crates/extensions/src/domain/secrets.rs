//! Trusted server-side `secrets.use` opaque-reference adapter (v0.2).
//!
//! Security invariants:
//! - Plugins pass only an opaque [`SecretRef`] identifier, never raw secret bytes.
//! - The broker authorizes `(actor, package, Capability::SecretsUse, Target::SecretOp)`
//!   against a `Scope::SecretOperation` grant with an explicit host allowlist.
//! - Resolved [`SecretBytes`] never implements `Display`, `Serialize`, or secret-revealing `Debug`,
//!   and is injected strictly into the allowlisted HTTPS target host by the server adapter.
//! - Redirects are never followed automatically with injected credentials.
//! - Any upstream response body or header that echoes the raw secret (or its base64/URL-encoded form)
//!   is scrubbed before returning to the plugin, agent, logs, or events.
//! - Zero per-package hardcoding: works generically for any package (provider quotas, GitLab MRs, IM bots, etc.).

use crate::domain::authority::capability::{Capability, Target};
use crate::domain::authority::decide::{Broker, Decision};
use crate::domain::authority::ids::PackageId;
use crate::domain::authority::model::Actor;
use crate::domain::models::ErrorCode;
use async_trait::async_trait;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use url::Url;

/// Maximum outbound request body for a secret-injected call (2 MiB).
pub const MAX_SECRET_REQUEST_BYTES: usize = 2 * 1024 * 1024;
/// Maximum response body returned by a secret-injected call (4 MiB).
pub const MAX_SECRET_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
/// Maximum timeout in ms for a secret-injected call.
pub const MAX_SECRET_TIMEOUT_MS: u32 = 30_000;
/// Replacement token when an upstream echoes a secret back.
pub const SECRET_REDACTED_MARKER: &str = "[redacted:secret]";

/// Opaque reference to a server-stored secret binding. Never holds secret bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SecretRef(String);

impl SecretRef {
    /// Parse and validate an opaque secret reference (`^[a-z0-9][a-z0-9._:/-]{1,127}$`).
    ///
    /// # Errors
    ///
    /// Returns [`ErrorCode::InvalidInput`] if malformed.
    pub fn parse(value: &str) -> Result<Self, ErrorCode> {
        let len = value.len();
        if !(2..=128).contains(&len) {
            return Err(ErrorCode::InvalidInput);
        }
        let mut chars = value.chars();
        let first_ok = chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok = chars.all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | ':' | '/' | '-')
        });
        if first_ok && rest_ok && !value.contains("..") {
            Ok(Self(value.to_owned()))
        } else {
            Err(ErrorCode::InvalidInput)
        }
    }

    /// The opaque reference string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Server-only container for raw secret material. Intentionally has no `Display`, no `Serialize`,
/// and a redacted `Debug` implementation so secret bytes never leak into logs or error messages.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes(String);

impl SecretBytes {
    /// Wrap raw secret bytes inside a trusted vault adapter.
    #[must_use]
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBytes([redacted])")
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        // Best-effort overwrite in memory on drop.
        // SAFETY: replacing UTF-8 bytes with ASCII zeroes preserves valid UTF-8.
        unsafe {
            for b in self.0.as_bytes_mut() {
                std::ptr::write_volatile(b, 0);
            }
        }
        self.0.clear();
    }
}

/// How the trusted server adapter injects the resolved secret into the outbound request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SecretInjection {
    /// `Authorization: Bearer <secret>`
    BearerHeader,
    /// `<name>: <prefix><secret>` (header name validated against forbidden hop-by-hop/host headers).
    CustomHeader {
        /// Header name (e.g., `PRIVATE-TOKEN` or `x-api-key`).
        name: String,
        /// Optional prefix (e.g., `"Token "`).
        #[serde(default)]
        prefix: String,
    },
    /// `Authorization: Basic base64(<username>:<secret>)`
    BasicAuth {
        /// Non-secret username.
        username: String,
    },
    /// Signs the request body with `HMAC-SHA256(secret, body)` and sends hex digest in `<name>`.
    /// The raw secret is never even transmitted over the wire.
    HmacSha256Header {
        /// Target signature header name (e.g., `X-Hub-Signature-256`).
        name: String,
        /// Optional prefix (e.g., `"sha256="`).
        #[serde(default)]
        prefix: String,
    },
}

/// Allowed HTTP methods for secret-injected requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SecretHttpMethod {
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
}

/// Request from a package to invoke a secret-authenticated HTTP call via the trusted host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretHttpRequest {
    /// Opaque secret reference id.
    pub secret_ref: SecretRef,
    /// Logical operation name checked against `Scope::SecretOperation.operations`.
    pub operation: String,
    /// HTTP method.
    pub method: SecretHttpMethod,
    /// Target HTTPS URL. Host and port must be covered by the grant.
    pub url: String,
    /// Non-secret caller headers.
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Optional request body bytes (UTF-8).
    #[serde(default)]
    pub body: Option<String>,
    /// How the trusted server injects the credential.
    pub injection: SecretInjection,
    /// Timeout in ms (clamped to [`MAX_SECRET_TIMEOUT_MS`]).
    #[serde(default)]
    pub timeout_ms: Option<u32>,
    /// Maximum response bytes (clamped to [`MAX_SECRET_RESPONSE_BYTES`]).
    #[serde(default)]
    pub max_response_bytes: Option<usize>,
}

/// Sanitized response returned to the caller. Guaranteed free of raw/encoded secret bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretHttpResponse {
    /// Upstream HTTP status code.
    pub status: u16,
    /// Sanitized response headers (hop-by-hop, set-cookie, and secret echoes stripped/scrubbed).
    pub headers: BTreeMap<String, String>,
    /// Sanitized response body (truncated to cap and scrubbed of secret echoes).
    pub body: String,
    /// Number of secret echoes scrubbed from upstream headers/body.
    pub redactions: usize,
}

/// Wire request passed strictly inside the server boundary to the outbound transport.
#[derive(Clone)]
pub struct PreparedSecretTransportRequest {
    /// HTTP method.
    pub method: SecretHttpMethod,
    /// Validated HTTPS URL.
    pub url: Url,
    /// Headers including the server-injected credential.
    pub headers: BTreeMap<String, String>,
    /// Optional body.
    pub body: Option<String>,
    /// Timeout in ms.
    pub timeout_ms: u32,
    /// Max response bytes.
    pub max_response_bytes: usize,
}

impl fmt::Debug for PreparedSecretTransportRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedSecretTransportRequest")
            .field("method", &self.method)
            .field("host", &self.url.host_str())
            .field("header_count", &self.headers.len())
            .finish()
    }
}

/// Raw upstream response returned by the outbound transport before scrubbing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTransportResponse {
    /// Upstream HTTP status code.
    pub status: u16,
    /// Raw upstream headers.
    pub headers: BTreeMap<String, String>,
    /// Raw upstream body.
    pub body: String,
}

/// Server-only secret vault port. Resolves an opaque `SecretRef` owned by `(user, profile)` into [`SecretBytes`].
#[async_trait]
pub trait SecretVaultPort: Send + Sync {
    /// Resolve `secret_ref` for `actor` without disclosing its value to callers.
    async fn resolve(
        &self,
        actor: &Actor,
        secret_ref: &SecretRef,
    ) -> Result<Option<SecretBytes>, ErrorCode>;
}

/// DNS / IP resolver port used to enforce SSRF protection before connecting.
#[async_trait]
pub trait HostIpResolver: Send + Sync {
    /// Resolve host to its IP addresses.
    async fn resolve_ips(&self, host: &str) -> Result<Vec<IpAddr>, ErrorCode>;
}

/// Outbound HTTP transport port. Implementations MUST disable automatic redirects.
#[async_trait]
pub trait SecretHttpTransport: Send + Sync {
    /// Execute a single non-redirecting HTTPS request.
    async fn send(
        &self,
        request: PreparedSecretTransportRequest,
    ) -> Result<RawTransportResponse, ErrorCode>;
}

/// Structured audit/telemetry record for a secret-injected call. Contains ZERO secret material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretCallAuditRecord {
    /// Calling package.
    pub package: PackageId,
    /// Opaque reference id.
    pub secret_ref: SecretRef,
    /// Logical operation.
    pub operation: String,
    /// Target host (no query/userinfo).
    pub host: String,
    /// Port.
    pub port: u16,
    /// Result code or status.
    pub outcome: String,
    /// Count of scrubbed secret echoes in response.
    pub redactions: usize,
}

/// Audit sink for secret-injected outbound calls.
#[async_trait]
pub trait SecretAuditSink: Send + Sync {
    /// Record one sanitized audit event.
    async fn record(&self, event: SecretCallAuditRecord);
}

/// Trusted server adapter for `secrets.use`.
pub struct TrustedSecretsAdapter {
    broker: Arc<Broker>,
    vault: Arc<dyn SecretVaultPort>,
    dns: Arc<dyn HostIpResolver>,
    transport: Arc<dyn SecretHttpTransport>,
    audit: Arc<dyn SecretAuditSink>,
}

impl TrustedSecretsAdapter {
    /// Compose the trusted secrets adapter.
    #[must_use]
    pub fn new(
        broker: Arc<Broker>,
        vault: Arc<dyn SecretVaultPort>,
        dns: Arc<dyn HostIpResolver>,
        transport: Arc<dyn SecretHttpTransport>,
        audit: Arc<dyn SecretAuditSink>,
    ) -> Self {
        Self {
            broker,
            vault,
            dns,
            transport,
            audit,
        }
    }

    /// Authorize, resolve opaque `secretRef`, inject credential only toward the allowlisted HTTPS
    /// host, execute without redirects, and scrub any echoed secret bytes from response headers/body.
    ///
    /// # Errors
    ///
    /// Returns a closed [`ErrorCode`] (never containing secret material).
    pub async fn execute(
        &self,
        actor: &Actor,
        package: &PackageId,
        request: SecretHttpRequest,
    ) -> Result<SecretHttpResponse, ErrorCode> {
        let parsed_url = validate_secret_target_url(&request.url)?;
        let host = parsed_url
            .host_str()
            .ok_or(ErrorCode::InvalidInput)?
            .to_ascii_lowercase();
        let port = parsed_url.port_or_known_default().unwrap_or(443);

        if request.operation.is_empty()
            || request.operation.len() > 64
            || request.operation.chars().any(char::is_control)
        {
            return Err(ErrorCode::InvalidInput);
        }
        if let Some(body) = &request.body
            && body.len() > MAX_SECRET_REQUEST_BYTES
        {
            return Err(ErrorCode::QuotaExceeded);
        }

        // 1. Authorize via the single host permission broker.
        let target = Target::SecretOp {
            secret_ref: request.secret_ref.as_str().to_owned(),
            host: host.clone(),
            port,
            operation: request.operation.clone(),
        };
        let decision = self
            .broker
            .decide(actor, package, Capability::SecretsUse, &target)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?;
        let proof = match decision {
            Decision::Allow(proof) => proof,
            Decision::Deny(denial) => {
                self.audit
                    .record(SecretCallAuditRecord {
                        package: package.clone(),
                        secret_ref: request.secret_ref.clone(),
                        operation: request.operation.clone(),
                        host,
                        port,
                        outcome: denial.code.as_str().to_owned(),
                        redactions: 0,
                    })
                    .await;
                return Err(map_deny_code(denial.code));
            }
        };

        // 2. SSRF guard: resolve host and forbid private/loopback/link-local/metadata IPs.
        let ips = self.dns.resolve_ips(&host).await?;
        if ips.is_empty() || ips.iter().any(|ip| is_forbidden_egress_ip(*ip)) {
            self.audit
                .record(SecretCallAuditRecord {
                    package: package.clone(),
                    secret_ref: request.secret_ref.clone(),
                    operation: request.operation.clone(),
                    host,
                    port,
                    outcome: "permission_denied".to_owned(),
                    redactions: 0,
                })
                .await;
            return Err(ErrorCode::PermissionDenied);
        }

        // 3. Re-verify proof currency immediately before resolving secret.
        if !self
            .broker
            .is_current(&proof)
            .await
            .map_err(|_| ErrorCode::HostUnavailable)?
        {
            return Err(ErrorCode::PermissionRevoked);
        }

        // 4. Resolve opaque secretRef strictly inside server memory.
        let secret = self
            .vault
            .resolve(actor, &request.secret_ref)
            .await?
            .ok_or(ErrorCode::NotFound)?;

        // 5. Build outbound headers, validating header safety and injecting credential.
        let mut outbound_headers = BTreeMap::new();
        for (name, value) in &request.headers {
            if !is_safe_caller_header(name, value) {
                return Err(ErrorCode::InvalidInput);
            }
            outbound_headers.insert(name.clone(), value.clone());
        }
        inject_credential(
            &mut outbound_headers,
            &request.injection,
            &secret,
            request.body.as_deref().unwrap_or(""),
        )?;

        let timeout_ms = request
            .timeout_ms
            .unwrap_or(MAX_SECRET_TIMEOUT_MS)
            .clamp(100, MAX_SECRET_TIMEOUT_MS);
        let max_response_bytes = request
            .max_response_bytes
            .unwrap_or(MAX_SECRET_RESPONSE_BYTES)
            .clamp(1024, MAX_SECRET_RESPONSE_BYTES);

        // 6. Execute single non-redirecting HTTPS request.
        let raw_response = self
            .transport
            .send(PreparedSecretTransportRequest {
                method: request.method,
                url: parsed_url,
                headers: outbound_headers,
                body: request.body,
                timeout_ms,
                max_response_bytes,
            })
            .await?;

        // 7. Reject redirect credentials risk: never follow 3xx and strip Location secret tokens.
        // 8. Scrub any echoed secret bytes (raw, base64, URL-encoded) from response headers & body.
        let (clean_headers, clean_body, redactions) = scrub_response(
            raw_response.headers,
            &raw_response.body,
            &secret,
            max_response_bytes,
        );

        // Explicitly drop secret bytes before audit and return.
        drop(secret);

        self.audit
            .record(SecretCallAuditRecord {
                package: package.clone(),
                secret_ref: request.secret_ref,
                operation: request.operation,
                host,
                port,
                outcome: format!("http_{}", raw_response.status),
                redactions,
            })
            .await;

        Ok(SecretHttpResponse {
            status: raw_response.status,
            headers: clean_headers,
            body: clean_body,
            redactions,
        })
    }
}

fn map_deny_code(code: crate::domain::authority::decide::DenyCode) -> ErrorCode {
    use crate::domain::authority::decide::DenyCode;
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

/// Enforce HTTPS-only, no embedded userinfo, no control characters.
pub(crate) fn validate_secret_target_url(raw: &str) -> Result<Url, ErrorCode> {
    if raw.len() > 4096 || raw.chars().any(char::is_control) {
        return Err(ErrorCode::InvalidInput);
    }
    let url = Url::parse(raw).map_err(|_| ErrorCode::InvalidInput)?;
    if url.scheme() != "https" {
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

/// Returns true for private, loopback, link-local, multicast, unspecified, or cloud metadata IPs.
#[must_use]
pub fn is_forbidden_egress_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_unspecified()
                || v4.is_multicast()
                // CGNAT 100.64.0.0/10
                || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 64)
                // Benchmarking 198.18.0.0/15
                || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_forbidden_egress_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                // Unique local fc00::/7
                || (seg0 & 0xfe00) == 0xfc00
                // Link-local fe80::/10
                || (seg0 & 0xffc0) == 0xfe80
        }
    }
}

fn is_valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_forbidden_header_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "host"
            | "authorization"
            | "proxy-authorization"
            | "cookie"
            | "set-cookie"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "upgrade"
            | "x-forwarded-for"
            | "x-forwarded-host"
    )
}

fn is_safe_caller_header(name: &str, value: &str) -> bool {
    is_valid_header_name(name)
        && !is_forbidden_header_name(name)
        && value.len() <= 4096
        && !value.chars().any(char::is_control)
}

fn inject_credential(
    headers: &mut BTreeMap<String, String>,
    injection: &SecretInjection,
    secret: &SecretBytes,
    body: &str,
) -> Result<(), ErrorCode> {
    match injection {
        SecretInjection::BearerHeader => {
            headers.insert(
                "Authorization".to_owned(),
                format!("Bearer {}", secret.expose()),
            );
            Ok(())
        }
        SecretInjection::CustomHeader { name, prefix } => {
            if !is_valid_header_name(name)
                || is_forbidden_header_name(name)
                || prefix.len() > 64
                || prefix.chars().any(char::is_control)
            {
                return Err(ErrorCode::InvalidInput);
            }
            headers.insert(name.clone(), format!("{prefix}{}", secret.expose()));
            Ok(())
        }
        SecretInjection::BasicAuth { username } => {
            if username.is_empty()
                || username.len() > 128
                || username.contains(':')
                || username.chars().any(char::is_control)
            {
                return Err(ErrorCode::InvalidInput);
            }
            let encoded = base64::engine::general_purpose::STANDARD
                .encode(format!("{username}:{}", secret.expose()));
            headers.insert("Authorization".to_owned(), format!("Basic {encoded}"));
            Ok(())
        }
        SecretInjection::HmacSha256Header { name, prefix } => {
            if !is_valid_header_name(name)
                || is_forbidden_header_name(name)
                || prefix.len() > 64
                || prefix.chars().any(char::is_control)
            {
                return Err(ErrorCode::InvalidInput);
            }
            type HmacSha256 = Hmac<Sha256>;
            let mut mac = HmacSha256::new_from_slice(secret.expose().as_bytes())
                .map_err(|_| ErrorCode::HostUnavailable)?;
            mac.update(body.as_bytes());
            let sig = hex::encode(mac.finalize().into_bytes());
            headers.insert(name.clone(), format!("{prefix}{sig}"));
            Ok(())
        }
    }
}

fn scrub_response(
    headers: BTreeMap<String, String>,
    body: &str,
    secret: &SecretBytes,
    max_body_bytes: usize,
) -> (BTreeMap<String, String>, String, usize) {
    let raw = secret.expose();
    let mut needles: Vec<String> = Vec::new();
    if raw.len() >= 4 {
        needles.push(raw.to_owned());
        needles.push(base64::engine::general_purpose::STANDARD.encode(raw));
        needles.push(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw));
        needles.push(percent_encode_basic(raw));
    }

    let mut total_redactions = 0usize;
    let mut clean_headers = BTreeMap::new();
    for (name, value) in headers {
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "set-cookie" | "authorization" | "proxy-authenticate" | "www-authenticate"
        ) {
            continue;
        }
        let (scrubbed, count) = scrub_needles(&value, &needles);
        total_redactions += count;
        clean_headers.insert(name, scrubbed);
    }

    let truncated = if body.len() > max_body_bytes {
        let mut end = max_body_bytes;
        while !body.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        &body[..end]
    } else {
        body
    };
    let (clean_body, body_count) = scrub_needles(truncated, &needles);
    total_redactions += body_count;
    (clean_headers, clean_body, total_redactions)
}

fn scrub_needles(input: &str, needles: &[String]) -> (String, usize) {
    let mut current = input.to_owned();
    let mut count = 0usize;
    for needle in needles {
        if needle.is_empty() {
            continue;
        }
        let matches = current.matches(needle.as_str()).count();
        if matches > 0 {
            current = current.replace(needle.as_str(), SECRET_REDACTED_MARKER);
            count += matches;
        }
    }
    (current, count)
}

fn percent_encode_basic(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::authority::capability::Scope;
    use crate::domain::authority::testing::*;
    use std::collections::BTreeSet;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::sync::Mutex;

    struct FakeVault(Mutex<BTreeMap<String, SecretBytes>>);
    #[async_trait]
    impl SecretVaultPort for FakeVault {
        async fn resolve(
            &self,
            _actor: &Actor,
            secret_ref: &SecretRef,
        ) -> Result<Option<SecretBytes>, ErrorCode> {
            Ok(self.0.lock().unwrap().get(secret_ref.as_str()).cloned())
        }
    }

    struct FakeDns(Vec<IpAddr>);
    #[async_trait]
    impl HostIpResolver for FakeDns {
        async fn resolve_ips(&self, _host: &str) -> Result<Vec<IpAddr>, ErrorCode> {
            Ok(self.0.clone())
        }
    }

    struct CaptureTransport {
        seen_headers: Mutex<Vec<BTreeMap<String, String>>>,
        response: Mutex<RawTransportResponse>,
    }

    #[async_trait]
    impl SecretHttpTransport for CaptureTransport {
        async fn send(
            &self,
            request: PreparedSecretTransportRequest,
        ) -> Result<RawTransportResponse, ErrorCode> {
            self.seen_headers.lock().unwrap().push(request.headers);
            Ok(self.response.lock().unwrap().clone())
        }
    }

    struct CaptureAudit(Mutex<Vec<SecretCallAuditRecord>>);
    #[async_trait]
    impl SecretAuditSink for CaptureAudit {
        async fn record(&self, event: SecretCallAuditRecord) {
            self.0.lock().unwrap().push(event);
        }
    }

    fn setup_adapter(
        secret_value: &str,
        ips: Vec<IpAddr>,
        upstream_response: RawTransportResponse,
    ) -> (
        TrustedSecretsAdapter,
        Arc<CaptureTransport>,
        Arc<CaptureAudit>,
        Arc<World>,
    ) {
        let world = base_world();
        let clock = Arc::new(FakeClock::new());
        world.with(|state| {
            state.available.insert(Capability::SecretsUse);
            state.grants.push(standing_grant(
                Capability::SecretsUse,
                Scope::SecretOperation {
                    secret_ref: "sec:gitlab:mr-token".to_owned(),
                    allowed_hosts: BTreeSet::from(["gitlab.example.com".to_owned()]),
                    ports: BTreeSet::from([443]),
                    operations: BTreeSet::from(["mr-list".to_owned()]),
                },
            ));
        });
        let vault = Arc::new(FakeVault(Mutex::new(BTreeMap::from([(
            "sec:gitlab:mr-token".to_owned(),
            SecretBytes::new(secret_value),
        )]))));
        let dns = Arc::new(FakeDns(ips));
        let transport = Arc::new(CaptureTransport {
            seen_headers: Mutex::new(Vec::new()),
            response: Mutex::new(upstream_response),
        });
        let audit = Arc::new(CaptureAudit(Mutex::new(Vec::new())));
        let adapter = TrustedSecretsAdapter::new(
            Arc::new(broker(&world, &clock)),
            vault,
            dns,
            transport.clone(),
            audit.clone(),
        );
        (adapter, transport, audit, world)
    }

    #[tokio::test]
    async fn injects_secret_to_allowlisted_host_and_scrubs_echoed_secret_everywhere() {
        let raw_secret = "glpat-TOPSECRET-9876543210-TOKEN";
        let b64_secret = base64::engine::general_purpose::STANDARD.encode(raw_secret);
        let (adapter, transport, audit, _world) = setup_adapter(
            raw_secret,
            vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))],
            RawTransportResponse {
                status: 200,
                headers: BTreeMap::from([
                    ("x-echo".to_owned(), format!("seen:{raw_secret}")),
                    ("set-cookie".to_owned(), "sid=abc".to_owned()),
                    ("content-type".to_owned(), "application/json".to_owned()),
                ]),
                body: format!(
                    r#"{{"items":[1,2],"leaked":"{raw_secret}","encoded":"{b64_secret}"}}"#
                ),
            },
        );

        let resp = adapter
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:gitlab:mr-token").unwrap(),
                    operation: "mr-list".to_owned(),
                    method: SecretHttpMethod::Get,
                    url: "https://gitlab.example.com/api/v4/merge_requests".to_owned(),
                    headers: BTreeMap::from([("Accept".to_owned(), "application/json".to_owned())]),
                    body: None,
                    injection: SecretInjection::BearerHeader,
                    timeout_ms: Some(5_000),
                    max_response_bytes: None,
                },
            )
            .await
            .expect("allowlisted host succeeds");

        // Upstream received the injected Authorization header.
        let sent = &transport.seen_headers.lock().unwrap()[0];
        assert_eq!(
            sent.get("Authorization").map(String::as_str),
            Some("Bearer glpat-TOPSECRET-9876543210-TOKEN")
        );

        // Plugin response NEVER contains raw or base64-encoded secret bytes.
        assert!(!resp.body.contains(raw_secret));
        assert!(!resp.body.contains(&b64_secret));
        assert!(!resp.headers.get("x-echo").unwrap().contains(raw_secret));
        assert!(!resp.headers.contains_key("set-cookie"));
        assert_eq!(resp.redactions, 3);

        // Audit records NEVER contain secret bytes.
        let audit_dbg = format!("{:?}", audit.0.lock().unwrap());
        assert!(!audit_dbg.contains(raw_secret));
        assert!(!audit_dbg.contains(&b64_secret));

        // Debug of SecretBytes never reveals secret material.
        assert_eq!(
            format!("{:?}", SecretBytes::new(raw_secret)),
            "SecretBytes([redacted])"
        );
    }

    #[tokio::test]
    async fn non_allowlisted_host_and_ssrf_and_http_are_refused_without_touching_transport() {
        let raw_secret = "sk-live-secret-never-sent";
        let (adapter, transport, _audit, _world) = setup_adapter(
            raw_secret,
            vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))],
            RawTransportResponse {
                status: 200,
                headers: BTreeMap::new(),
                body: "ok".to_owned(),
            },
        );

        // 1. Evil host refused before transport.
        let evil = adapter
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:gitlab:mr-token").unwrap(),
                    operation: "mr-list".to_owned(),
                    method: SecretHttpMethod::Get,
                    url: "https://evil.example.com/steal".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    injection: SecretInjection::BearerHeader,
                    timeout_ms: None,
                    max_response_bytes: None,
                },
            )
            .await;
        assert_eq!(evil, Err(ErrorCode::PermissionDenied));

        // 2. Cleartext HTTP refused.
        let cleartext = adapter
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:gitlab:mr-token").unwrap(),
                    operation: "mr-list".to_owned(),
                    method: SecretHttpMethod::Get,
                    url: "http://gitlab.example.com/api/v4/merge_requests".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    injection: SecretInjection::BearerHeader,
                    timeout_ms: None,
                    max_response_bytes: None,
                },
            )
            .await;
        assert_eq!(cleartext, Err(ErrorCode::PermissionDenied));
        assert!(transport.seen_headers.lock().unwrap().is_empty());

        // 3. SSRF metadata IP (169.254.169.254) and IPv6 loopback (::1) refused.
        let (ssrf_adapter, ssrf_transport, _, _) = setup_adapter(
            raw_secret,
            vec![IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254))],
            RawTransportResponse {
                status: 200,
                headers: BTreeMap::new(),
                body: "metadata".to_owned(),
            },
        );
        let ssrf = ssrf_adapter
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:gitlab:mr-token").unwrap(),
                    operation: "mr-list".to_owned(),
                    method: SecretHttpMethod::Get,
                    url: "https://gitlab.example.com/latest/meta-data".to_owned(),
                    headers: BTreeMap::new(),
                    body: None,
                    injection: SecretInjection::BearerHeader,
                    timeout_ms: None,
                    max_response_bytes: None,
                },
            )
            .await;
        assert_eq!(ssrf, Err(ErrorCode::PermissionDenied));
        assert!(ssrf_transport.seen_headers.lock().unwrap().is_empty());
        assert!(is_forbidden_egress_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    }

    #[tokio::test]
    async fn hmac_signing_injects_signature_without_sending_raw_secret() {
        let raw_secret = "webhook-hmac-signing-key-42";
        let (adapter, transport, _audit, _world) = setup_adapter(
            raw_secret,
            vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))],
            RawTransportResponse {
                status: 200,
                headers: BTreeMap::new(),
                body: "accepted".to_owned(),
            },
        );

        let resp = adapter
            .execute(
                &ann_person(),
                &package(),
                SecretHttpRequest {
                    secret_ref: SecretRef::parse("sec:gitlab:mr-token").unwrap(),
                    operation: "mr-list".to_owned(),
                    method: SecretHttpMethod::Post,
                    url: "https://gitlab.example.com/hook".to_owned(),
                    headers: BTreeMap::new(),
                    body: Some(r#"{"event":"ping"}"#.to_owned()),
                    injection: SecretInjection::HmacSha256Header {
                        name: "X-Signature-256".to_owned(),
                        prefix: "sha256=".to_owned(),
                    },
                    timeout_ms: None,
                    max_response_bytes: None,
                },
            )
            .await
            .expect("hmac request succeeds");
        assert_eq!(resp.status, 200);
        let sent = &transport.seen_headers.lock().unwrap()[0];
        let sig = sent
            .get("X-Signature-256")
            .expect("signature header present");
        assert!(sig.starts_with("sha256="));
        assert!(!sig.contains(raw_secret));
    }
}
