use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::RoxGuestMail;

/// How long mail waits for its change to be stored. A change that isn't by
/// then failed, and its mail is dropped.
const WAIT: Duration = Duration::minutes(10);

/// One change to one stored event: its calendar, its provider identifier and
/// the update time it was given, `None` when it was removed.
type Change = (Uuid, String, Option<DateTime<Utc>>);

struct Waiting {
    since: DateTime<Utc>,
    mail: Vec<RoxGuestMail>,
}

/// Mail written for changes that aren't stored yet.
#[derive(Clone, Default)]
pub(in super::super) struct PendingGuestMail(Arc<Mutex<HashMap<Change, Waiting>>>);

impl PendingGuestMail {
    /// Keeps `mail` until its change is stored, in place of what an earlier
    /// attempt at the same change left.
    pub(in super::super) fn put(
        &self,
        calendar_id: Uuid,
        provider_event_id: &str,
        revision: Option<DateTime<Utc>>,
        mail: Vec<RoxGuestMail>,
        now: DateTime<Utc>,
    ) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.retain(|_, entry| now - entry.since < WAIT);
        waiting.insert(
            (calendar_id, provider_event_id.to_string(), revision),
            Waiting { since: now, mail },
        );
    }

    /// Takes out the mail of a change that is now stored.
    pub(in super::super) fn take(
        &self,
        calendar_id: Uuid,
        provider_event_id: &str,
        revision: Option<DateTime<Utc>>,
    ) -> Vec<RoxGuestMail> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(calendar_id, provider_event_id.to_string(), revision))
            .map(|entry| entry.mail)
            .unwrap_or_default()
    }
}
