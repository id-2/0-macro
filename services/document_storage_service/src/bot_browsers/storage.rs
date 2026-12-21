//! Where the browser package keeps the records of one bot's browsers.

use bot_id::BotId;
use bots_outbound::browser_sessions::PgBrowserSessions;
use extension_packages::agent_browser::{BrowserStorage, PackageError, REVISION_CONFLICT, Stored};
use serde_json::Value;
use uuid::Uuid;

/// What the package puts before the id of a session.
const SESSIONS: &str = "sessions/";

/// The records of one bot. Another bot's session is not found here, which is
/// what keeps a request about it out.
#[derive(Clone)]
pub(super) struct BotBrowserStorage {
    pub(super) store: PgBrowserSessions,
    pub(super) bot: BotId,
    /// The announced browser that the next new session is.
    pub(super) announced: Option<Uuid>,
}

fn failed(report: rootcause::Report) -> PackageError {
    tracing::error!(error = ?report, "a bot's browser record could not be read or written");
    PackageError::new("host_unavailable", "the browser's record can't be reached")
}

fn no_session() -> PackageError {
    PackageError::new("not_found", "browser session not found")
}

fn session_id(key: &str) -> Result<&str, PackageError> {
    key.strip_prefix(SESSIONS).ok_or_else(no_session)
}

impl BrowserStorage for BotBrowserStorage {
    /// The bot's owner decides by its sites, not by grants of an extension.
    fn has_permission(&self, _: &str) -> bool {
        true
    }

    async fn storage_get(&self, key: &str) -> Result<Option<Stored>, PackageError> {
        let found = self
            .store
            .record(self.bot, session_id(key)?)
            .await
            .map_err(failed)?;
        Ok(found.map(|found| Stored {
            value: found.record,
            revision: found.revision.unsigned_abs(),
        }))
    }

    async fn storage_set(
        &self,
        key: &str,
        value: Value,
        if_revision: Option<u64>,
    ) -> Result<(), PackageError> {
        let session = session_id(key)?;
        if let (None, Some(announced)) = (if_revision, self.announced) {
            let opened = self
                .store
                .opened(announced, session, &value)
                .await
                .map_err(failed)?;
            return if opened { Ok(()) } else { Err(no_session()) };
        }

        let revision = if_revision
            .map(i64::try_from)
            .transpose()
            .map_err(|_| no_session())?;
        let written = self
            .store
            .write_record(self.bot, session, &value, revision)
            .await
            .map_err(failed)?;
        match (written, revision) {
            (true, _) => Ok(()),
            (false, Some(_)) => Err(PackageError::new(
                REVISION_CONFLICT,
                "the browser session changed meanwhile",
            )),
            (false, None) => Err(no_session()),
        }
    }

    /// A record goes with its row, once the browser is paid for.
    async fn storage_delete(&self, _: &str) -> Result<(), PackageError> {
        Err(PackageError::new(
            "invalid_input",
            "a bot's browser records are not deleted one by one",
        ))
    }

    async fn storage_list(&self, prefix: &str) -> Result<Vec<String>, PackageError> {
        let sessions = self.store.sessions(self.bot).await.map_err(failed)?;
        Ok(sessions
            .into_iter()
            .map(|id| format!("{SESSIONS}{id}"))
            .filter(|key| key.starts_with(prefix))
            .collect())
    }
}
