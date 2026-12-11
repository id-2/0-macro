//! Host port for `rox.session-search`.
//!
//! All session visibility decisions come from the host (`allowed_sessions`),
//! matching `crates/agent_session/src/domain/search.rs:42-43`. The extension
//! never queries raw tables or bypasses host entity access.

use crate::session_search::PackageError;
use crate::session_search::acl::AccessScope;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::future::Future;

/// Stored extension state entry with optimistic revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Active extension settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchConfig {
    pub max_search_results: usize,
    pub search_timeout_ms: u32,
    pub scope: AccessScope,
    pub highlight_context_lines: usize,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            max_search_results: 50,
            search_timeout_ms: 15_000,
            scope: AccessScope::SameProject,
            highlight_context_lines: 2,
        }
    }
}

/// One searchable message projected by the host (secrets already scrubbed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedMessage {
    pub message_id: String,
    pub seq: u64,
    pub role: String,
    pub text: String,
    pub created_at: String,
}

/// One searchable session snapshot returned only for allowlisted session ids.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedSession {
    pub session_id: String,
    pub title: String,
    pub project_id: Option<String>,
    pub updated_at: String,
    pub messages: Vec<IndexedMessage>,
}

/// Platform adapter port implemented by `extension_packages`.
pub trait Host {
    /// Whether the install currently holds `capability`.
    fn has_capability(&self, capability: &str) -> bool;

    /// Current validated settings of the install.
    fn config(&self) -> SearchConfig;

    /// Host-resolved set of session ids the caller is authorized to open.
    fn allowed_sessions(
        &self,
        caller_user_id: &str,
    ) -> impl Future<Output = Result<BTreeSet<String>, PackageError>>;

    /// Loads projected searchable sessions ONLY for the given allowlisted ids.
    fn load_indexed_sessions(
        &self,
        allowlist: &BTreeSet<String>,
    ) -> impl Future<Output = Result<Vec<IndexedSession>, PackageError>>;

    /// Reads one extension storage key.
    fn storage_get(&self, key: &str) -> impl Future<Output = Result<Option<Stored>, PackageError>>;

    /// Writes one extension storage key.
    fn storage_set(
        &self,
        key: &str,
        value: Value,
    ) -> impl Future<Output = Result<u64, PackageError>>;

    /// Deletes one extension storage key.
    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>>;

    /// Lists extension storage keys matching `prefix`.
    fn storage_list(
        &self,
        prefix: &str,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>>;
}
