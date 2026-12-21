//! Trusted server-side opaque secret vault (`secrets.use`).
//!
//! Packages hold only an opaque [`SecretRef`] handle and NEVER receive or log the
//! plaintext secret. The vault injects credentials strictly inside trusted outbound
//! HTTP calls whose target host matches the handle's bound host.

use super::{ExecutorError, ExecutorErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Opaque reference to a secret stored in the host credential store.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SecretRef(String);

impl SecretRef {
    pub fn new(id: impl Into<String>) -> Result<Self, ExecutorError> {
        let id = id.into();
        if !id.starts_with("sec_") || id.len() < 8 || id.len() > 128 {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "secret reference must use opaque sec_<id> format",
            ));
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stored secret record (private to the trusted vault, never serialized to packages).
#[derive(Clone)]
struct StoredSecret {
    profile_id: String,
    allowed_host: String,
    header_name: String,
    plaintext_value: String,
}

/// Outbound HTTP request assembled inside the trusted vault with injected auth header.
#[derive(Debug, Clone)]
pub struct AuthenticatedHttpRequest<'a> {
    pub logical_host: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub auth_header_name: &'a str,
    pub auth_header_value: &'a str,
    pub body: Option<&'a str>,
    pub max_response_bytes: usize,
    pub timeout_ms: u64,
}

/// Response returned to the package after the vault executes an authenticated HTTP call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultHttpResponse {
    pub status: u16,
    pub body: String,
}

/// Pluggable HTTP transport executed strictly by [`OpaqueSecretVault`].
pub trait VaultHttpTransport {
    fn send(&self, req: AuthenticatedHttpRequest<'_>) -> Result<VaultHttpResponse, ExecutorError>;
}

/// Real HTTP/1.1 over TCP transport for production and live loopback servers.
#[derive(Debug, Clone)]
pub struct TcpHttpTransport {
    pub connect_addr: String,
}

impl VaultHttpTransport for TcpHttpTransport {
    fn send(&self, req: AuthenticatedHttpRequest<'_>) -> Result<VaultHttpResponse, ExecutorError> {
        let mut stream = TcpStream::connect(&self.connect_addr).map_err(|_| {
            ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                format!("host {} did not answer", req.logical_host),
            )
        })?;
        let timeout = Duration::from_millis(req.timeout_ms.max(100));
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let payload = req.body.unwrap_or("");
        let request = if req.body.is_some() {
            format!(
                "{} {} HTTP/1.1\r\nHost: {}\r\n{}: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                req.method,
                req.path,
                req.logical_host,
                req.auth_header_name,
                req.auth_header_value,
                payload.len()
            )
        } else {
            format!(
                "{} {} HTTP/1.1\r\nHost: {}\r\n{}: {}\r\nConnection: close\r\n\r\n",
                req.method, req.path, req.logical_host, req.auth_header_name, req.auth_header_value
            )
        };

        stream.write_all(request.as_bytes()).map_err(|_| {
            ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                format!("failed to send request to {}", req.logical_host),
            )
        })?;

        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if raw.len() + n > req.max_response_bytes + 8192 {
                        return Err(ExecutorError::new(
                            ExecutorErrorCode::TooLarge,
                            "upstream response exceeded maxOutputBytes",
                        ));
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                Err(_) => {
                    return Err(ExecutorError::new(
                        ExecutorErrorCode::Unavailable,
                        format!("failed reading response from {}", req.logical_host),
                    ));
                }
            }
        }

        let text = String::from_utf8(raw).map_err(|_| {
            ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                "upstream returned non-UTF-8 response",
            )
        })?;
        let Some((head, resp_body)) = text.split_once("\r\n\r\n") else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Unavailable,
                "malformed HTTP response",
            ));
        };
        let status = head
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok())
            .ok_or_else(|| {
                ExecutorError::new(ExecutorErrorCode::Unavailable, "missing HTTP status code")
            })?;
        Ok(VaultHttpResponse {
            status,
            body: resp_body.to_owned(),
        })
    }
}

/// Trusted host-side vault that resolves opaque [`SecretRef`] handles only on outbound
/// HTTP requests to the bound host.
#[derive(Default)]
pub struct OpaqueSecretVault {
    entries: BTreeMap<String, StoredSecret>,
    requests_sent: usize,
}

impl OpaqueSecretVault {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn requests_sent(&self) -> usize {
        self.requests_sent
    }

    /// Registers a secret inside the host vault and returns an opaque handle.
    pub fn store_secret(
        &mut self,
        ref_id: &str,
        profile_id: &str,
        allowed_host: &str,
        header_name: &str,
        plaintext_value: &str,
    ) -> Result<SecretRef, ExecutorError> {
        let handle = SecretRef::new(ref_id)?;
        self.entries.insert(
            handle.0.clone(),
            StoredSecret {
                profile_id: profile_id.to_owned(),
                allowed_host: allowed_host.to_ascii_lowercase(),
                header_name: header_name.to_owned(),
                plaintext_value: plaintext_value.to_owned(),
            },
        );
        Ok(handle)
    }

    /// Removes a stored secret when the user explicitly disconnects the account.
    pub fn disconnect(&mut self, handle: &SecretRef) -> bool {
        self.entries.remove(&handle.0).is_some()
    }

    pub fn has_secret(&self, profile_id: &str, handle: &SecretRef) -> bool {
        self.entries
            .get(&handle.0)
            .is_some_and(|entry| entry.profile_id == profile_id)
    }

    /// Executes an authenticated request through `transport` after enforcing `network.connect`,
    /// `secrets.use`, profile ownership, and exact bound host matching. Never leaks secrets.
    #[allow(clippy::too_many_arguments)]
    pub fn execute_http(
        &mut self,
        transport: &dyn VaultHttpTransport,
        profile_id: &str,
        handle: &SecretRef,
        has_secrets_use: bool,
        has_network_connect: bool,
        logical_host: &str,
        method: &str,
        path: &str,
        body: Option<&str>,
        max_response_bytes: usize,
        timeout_ms: u64,
    ) -> Result<VaultHttpResponse, ExecutorError> {
        if !has_network_connect {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionRevoked,
                "network.connect permission is required",
            ));
        }
        if !has_secrets_use {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "secrets.use permission is required",
            ));
        }
        let Some(secret) = self.entries.get(&handle.0).cloned() else {
            return Err(ExecutorError::new(
                ExecutorErrorCode::Unauthenticated,
                "no connected credential for this host",
            ));
        };
        if secret.profile_id != profile_id {
            return Err(ExecutorError::new(
                ExecutorErrorCode::NotFound,
                "credential handle not found in this profile",
            ));
        }
        if secret.allowed_host != logical_host.to_ascii_lowercase() {
            return Err(ExecutorError::new(
                ExecutorErrorCode::PermissionDenied,
                "secret handle is not scoped to the requested host",
            ));
        }
        if path.contains('\r') || path.contains('\n') || !path.starts_with('/') {
            return Err(ExecutorError::new(
                ExecutorErrorCode::InvalidInput,
                "invalid HTTP request path",
            ));
        }

        self.requests_sent += 1;
        transport.send(AuthenticatedHttpRequest {
            logical_host,
            method,
            path,
            auth_header_name: &secret.header_name,
            auth_header_value: &secret.plaintext_value,
            body,
            max_response_bytes,
            timeout_ms,
        })
    }
}
