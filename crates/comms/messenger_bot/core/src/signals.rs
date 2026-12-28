//! Postgres `NOTIFY` channel that wakes the workers.

/// `<chat_id>`: a send was recorded or an attachment waits for its download.
/// Payload: `external_chat_outbound::signals::Signal`.
pub const WORK: &str = "messenger_bot_work";
