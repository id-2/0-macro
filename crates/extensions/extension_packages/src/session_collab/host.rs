//! Host port for `rox.agent.session-collab`.

use crate::session_collab::PackageError;
use crate::session_collab::policy::AccessTier;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;

/// Stored extension state entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub value: Value,
    pub revision: u64,
}

/// Active extension settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollabConfig {
    pub default_tier: AccessTier,
    pub allow_fork_by_default: bool,
    pub share_ttl_hours: u32,
    pub max_active_shares: usize,
}

impl Default for CollabConfig {
    fn default() -> Self {
        Self {
            default_tier: AccessTier::View,
            allow_fork_by_default: false,
            share_ttl_hours: 0,
            max_active_shares: 20,
        }
    }
}

/// Session snapshot returned by the host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub session_id: String,
    pub owner_user_id: String,
    pub title: String,
    pub finished_messages: Vec<String>,
}

/// Platform adapter port implemented by `extension_packages`.
pub trait Host {
    fn has_capability(&self, capability: &str) -> bool;
    fn config(&self) -> CollabConfig;
    /// Current UNIX epoch seconds from the host clock.
    fn now_epoch_secs(&self) -> u64;

    /// Fetches session metadata and finished history from the host.
    fn get_session(
        &self,
        session_id: &str,
    ) -> impl Future<Output = Result<SessionRecord, PackageError>>;

    /// Opens a live viewer stream subscription for `(session_id, viewer_user_id)`.
    fn open_viewer_stream(
        &self,
        session_id: &str,
        viewer_user_id: &str,
    ) -> impl Future<Output = Result<String, PackageError>>;

    /// Immediately closes all active viewer subscriptions for `(session_id, viewer_user_id)`.
    fn close_viewer_streams(
        &self,
        session_id: &str,
        viewer_user_id: &str,
    ) -> impl Future<Output = Result<usize, PackageError>>;

    /// Submits a limited-write prompt into `session_id` on behalf of `actor_user_id`
    /// (Rox holds tool calls from non-owners for owner approval).
    fn submit_prompt(
        &self,
        session_id: &str,
        actor_user_id: &str,
        prompt: &str,
    ) -> impl Future<Output = Result<String, PackageError>>;

    /// Creates a new owned copy of `finished_messages` for `actor_user_id`.
    fn create_forked_session(
        &self,
        actor_user_id: &str,
        source_session_id: &str,
        title: &str,
        finished_messages: Vec<String>,
    ) -> impl Future<Output = Result<SessionRecord, PackageError>>;

    fn storage_get(&self, key: &str) -> impl Future<Output = Result<Option<Stored>, PackageError>>;
    fn storage_set(
        &self,
        key: &str,
        value: Value,
    ) -> impl Future<Output = Result<u64, PackageError>>;
    fn storage_delete(&self, key: &str) -> impl Future<Output = Result<(), PackageError>>;
    fn storage_list(
        &self,
        prefix: &str,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<String>, PackageError>>;
}
