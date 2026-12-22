//! A service's storage and a browser runtime, together what the package runs on.

use super::port::{
    BrowserActionOutcome, BrowserActionRequest, BrowserHost, BrowserRuntime, BrowserStorage,
    LiveScreenLink, LoginState, OpenSession, OpenedSession, PackageError, PreviewFrame, ScreenMode,
    Stored,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A [`BrowserHost`] of the storage of one owner of sessions and the runtime
/// they all share.
#[derive(Clone, Debug)]
pub struct HostedBrowser<S, R> {
    /// Where the records of this owner's sessions are.
    pub storage: S,
    /// The runtime; one for the whole process.
    pub runtime: Arc<R>,
}

/// Seconds since 1970 by this machine's clock.
pub(super) fn unix_secs() -> u64 {
    unix_time().as_secs()
}

pub(super) fn unix_time() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

impl<S: BrowserStorage, R: BrowserRuntime> BrowserHost for HostedBrowser<S, R> {
    fn now_secs(&self) -> u64 {
        unix_secs()
    }

    async fn pause(&self, time: Duration) {
        tokio::time::sleep(time).await;
    }
}

impl<S: BrowserStorage, R: BrowserRuntime> BrowserStorage for HostedBrowser<S, R> {
    fn has_permission(&self, capability: &str) -> bool {
        self.storage.has_permission(capability)
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        self.storage.storage_get(key).await
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<(), PackageError> {
        self.storage.storage_set(key, value, if_revision).await
    }

    async fn storage_delete(&self, key: &str) -> Result<(), PackageError> {
        self.storage.storage_delete(key).await
    }

    async fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError> {
        self.storage.storage_list(prefix).await
    }
}

impl<S: BrowserStorage, R: BrowserRuntime> BrowserRuntime for HostedBrowser<S, R> {
    async fn open_session(&self, request: OpenSession<'_>) -> Result<OpenedSession, PackageError> {
        self.runtime.open_session(request).await
    }

    async fn act(
        &self,
        browser_session_id: &str,
        request: &BrowserActionRequest,
        may_act: impl Future<Output = Result<(), PackageError>> + Send,
    ) -> Result<BrowserActionOutcome, PackageError> {
        self.runtime.act(browser_session_id, request, may_act).await
    }

    async fn current_url(&self, browser_session_id: &str) -> Result<String, PackageError> {
        self.runtime.current_url(browser_session_id).await
    }

    async fn tab_mark(&self, browser_session_id: &str) -> Result<String, PackageError> {
        self.runtime.tab_mark(browser_session_id).await
    }

    async fn capture_preview(
        &self,
        browser_session_id: &str,
    ) -> Result<PreviewFrame, PackageError> {
        self.runtime.capture_preview(browser_session_id).await
    }

    async fn owner_idle_secs(&self, browser_session_id: &str) -> Result<u64, PackageError> {
        self.runtime.owner_idle_secs(browser_session_id).await
    }

    async fn live_screen(
        &self,
        browser_session_id: &str,
        mode: ScreenMode,
    ) -> Result<LiveScreenLink, PackageError> {
        self.runtime.live_screen(browser_session_id, mode).await
    }

    async fn export_login(
        &self,
        browser_session_id: &str,
        site: &str,
    ) -> Result<LoginState, PackageError> {
        self.runtime.export_login(browser_session_id, site).await
    }

    async fn keep_alive(&self, browser_session_id: &str) -> Result<(), PackageError> {
        self.runtime.keep_alive(browser_session_id).await
    }

    async fn close_session(
        &self,
        browser_session_id: &str,
        capture_dir: &str,
    ) -> Result<(), PackageError> {
        self.runtime
            .close_session(browser_session_id, capture_dir)
            .await
    }
}
