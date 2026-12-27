//! Presence from the connection gateway's last-online records.

use chrono::{DateTime, Utc};
use last_online_tracker_core::ports::LastOnlineRepo;
use rox_user_id::user_id::RoxUserIdStr;
use std::collections::HashMap;
use support_desk_core::ports::PresenceReader;

/// Reads last-online records when a store is configured.
pub struct LastOnlinePresence<R>(pub Option<R>);

impl<R: LastOnlineRepo> PresenceReader for LastOnlinePresence<R> {
    #[tracing::instrument(err, skip_all, fields(users = users.len()))]
    async fn last_online(
        &self,
        users: &[RoxUserIdStr<'static>],
    ) -> anyhow::Result<Option<HashMap<String, DateTime<Utc>>>> {
        let Some(repo) = &self.0 else {
            return Ok(None);
        };
        let mut seen = HashMap::with_capacity(users.len());
        for user in users {
            if let Some(at) = repo
                .get_last_online(user.clone())
                .await
                .map_err(|error| anyhow::anyhow!("{error:?}"))?
            {
                seen.insert(user.to_string(), at);
            }
        }
        Ok(Some(seen))
    }
}
