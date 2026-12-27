//! Which messages an import may take back.
use super::{ImportDestination, ImportError, import_destination, models::*};
use email_types::service::label::system_labels;
use std::collections::BTreeSet;
use uuid::Uuid;

/// Messages decided per transaction, so a rollback never holds the inbox lock
/// for a whole job.
pub const ROLLBACK_BATCH: i64 = 100;

/// Labels that repeat a message flag rather than file it somewhere.
const FLAG_LABELS: [&str; 3] = [
    system_labels::UNREAD,
    system_labels::STARRED,
    system_labels::IMPORTANT,
];

/// The current state of a message an import created.
#[derive(Debug, Clone, Default)]
pub struct ImportedMessageFacts {
    /// Provider label IDs, with changes still waiting to be applied.
    pub labels: Vec<String>,
    pub is_starred: bool,
    /// Something was built on the message: a reply, a draft, a forward, a
    /// filed project, a saved attachment, a share, a reminder or a mention, or a
    /// later import that adopted it.
    pub in_use: bool,
}

/// Reading a message is not a change. Moving, starring, filing or answering it
/// is, and the owner's work outlives the import that brought the message.
pub fn is_unchanged(entry: &ImportEntry, facts: &ImportedMessageFacts) -> bool {
    let imported: BTreeSet<&str> = entry
        .folders
        .iter()
        .filter_map(|folder| match import_destination(folder)? {
            ImportDestination::System(id) => Some(id),
            ImportDestination::User(name) => Some(name),
            ImportDestination::Archive => None,
        })
        .collect();
    let current: BTreeSet<&str> = facts
        .labels
        .iter()
        .map(String::as_str)
        .filter(|label| !FLAG_LABELS.contains(label))
        .collect();
    !facts.in_use && facts.is_starred == entry.is_starred && imported == current
}

/// Only a job that can no longer create messages can be rolled back.
pub fn require_finished(state: ImportState) -> Result<(), ImportError> {
    match state {
        ImportState::Completed | ImportState::Cancelled => Ok(()),
        ImportState::Planned | ImportState::Running | ImportState::Paused => Err(
            ImportError::Conflict("finish or cancel the import before rolling it back"),
        ),
    }
}

/// Identity of a deleted message, for readers that keep their own copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedMessage {
    pub message_id: Uuid,
    pub thread_id: Uuid,
    pub provider_message_id: String,
}

/// One committed step of a rollback.
#[derive(Debug, Clone, Default)]
pub struct RollbackBatch {
    pub target_link_id: Uuid,
    pub removed: Vec<RemovedMessage>,
    /// Where the next step resumes; `None` once every message is decided.
    pub next: Option<i32>,
}
