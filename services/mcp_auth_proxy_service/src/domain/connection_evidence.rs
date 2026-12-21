//! Evidence of a completed grant or the first verified MCP request.

use std::{future::Future, pin::Pin};

use super::models::AccessToken;

/// A persistence operation for verified MCP connection evidence.
pub type RecordEvidence<'a> = Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send + 'a>>;

/// Records grants and authenticated requests without storing credentials.
pub trait McpConnectionEvidence: Send + Sync {
    /// Verify the upstream credential and note a successful broker exchange.
    fn grant<'a>(
        &'a self,
        upstream: &'a AccessToken,
        client_name: &'a str,
        renewed: bool,
    ) -> RecordEvidence<'a>;

    /// Note a request after the transport has authenticated the user.
    fn request<'a>(&'a self, user_id: &'a str, client_name: &'a str) -> RecordEvidence<'a>;
}
