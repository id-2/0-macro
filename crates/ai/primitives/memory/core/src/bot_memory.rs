//! What a user's own agent remembers, kept as separate entries that no other
//! agent can read. The caller passes the agent the server authenticated, never
//! one a model or a request named.
use super::{models::*, ports::*, service::MemoryServiceImpl};
use bot_id::BotId;
use rox_user_id::user_id::RoxUserIdStr;
use rox_uuid::Uuid;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Storage of agents' entries. An agent has a memory only while it exists and
/// `owner` owns it; a team's agent and the built-in ones have none.
pub trait BotMemoryRepo: Send + Sync + 'static {
    /// The agent's entries, oldest first, or `None` when it has no memory.
    fn bot_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> impl Future<Output = Result<Option<Vec<BotMemoryEntry>>>> + Send;

    /// Save an entry. Saving content the agent already remembers returns the
    /// existing entry, so a retry adds nothing.
    fn add_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
        content: &str,
        source: Option<Uuid>,
    ) -> impl Future<Output = Result<BotMemoryEntry>> + Send;

    /// Replace one entry's content, of `bot` alone when given. A `None` source
    /// keeps the recorded one.
    fn replace_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
        content: &str,
        source: Option<Uuid>,
    ) -> impl Future<Output = Result<BotMemoryEntry>> + Send;

    /// Delete one entry, of `bot` alone when given.
    fn delete_bot_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
    ) -> impl Future<Output = Result<()>> + Send;

    /// Delete everything the agent remembers and return how many entries that
    /// was. Works after the agent itself is deleted, and is safe to repeat.
    fn delete_all_for_bot(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> impl Future<Output = Result<u64>> + Send;
}

/// Reads and reviewed edits of an agent's own memory.
pub trait BotMemoryService: Send + Sync + 'static {
    /// The agent's entries, oldest first, or `None` when it has no memory.
    fn bot_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> impl Future<Output = Result<Option<Vec<BotMemoryEntry>>>> + Send;

    /// Save what `bot` learned in the turn of the `source` session.
    fn remember(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: BotId,
        content: &str,
        source: Option<Uuid>,
    ) -> impl Future<Output = Result<BotMemoryEntry>> + Send;

    /// Replace one entry's content. An agent passes itself as `bot`, which
    /// keeps it to its own entries; the owner passes `None`.
    fn replace_entry(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: Option<BotId>,
        id: Uuid,
        content: &str,
        source: Option<Uuid>,
    ) -> impl Future<Output = Result<BotMemoryEntry>> + Send;

    /// Delete one entry, with `bot` as in [`Self::replace_entry`].
    fn delete_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
    ) -> impl Future<Output = Result<()>> + Send;
}

impl<R: ComposedMemoryRepo + BotMemoryRepo> BotMemoryService for MemoryServiceImpl<R> {
    #[tracing::instrument(skip_all, err)]
    async fn bot_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Option<Vec<BotMemoryEntry>>> {
        self.repo.bot_entries(owner, bot).await
    }

    #[tracing::instrument(skip_all, err)]
    async fn remember(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: BotId,
        content: &str,
        source: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        validate_line(content)?;
        self.judge
            .review(owner.clone(), MemoryKind::Bot, content)
            .await?;
        self.repo.add_bot_entry(&owner, bot, content, source).await
    }

    #[tracing::instrument(skip_all, err)]
    async fn replace_entry(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: Option<BotId>,
        id: Uuid,
        content: &str,
        source: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        validate_line(content)?;
        self.judge
            .review(owner.clone(), MemoryKind::Bot, content)
            .await?;
        self.repo
            .replace_bot_entry(&owner, bot, id, content, source)
            .await
    }

    #[tracing::instrument(skip_all, err)]
    async fn delete_entry(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: Option<BotId>,
        id: Uuid,
    ) -> Result<()> {
        self.repo.delete_bot_entry(owner, bot, id).await
    }
}

impl<R: ComposedMemoryRepo + BotMemoryRepo> MemoryServiceImpl<R> {
    /// The agent's memory as the one-based lines and revision its tools edit.
    #[tracing::instrument(skip_all, err)]
    pub async fn bot_document(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<ExplicitMemory> {
        Ok(document(&self.own_entries(owner, bot).await?))
    }

    /// Apply one line edit the agent made in the turn of the `source` session.
    /// New lines are always added at the end.
    #[tracing::instrument(skip_all, err)]
    pub async fn update_bot_document(
        &self,
        owner: RoxUserIdStr<'static>,
        bot: BotId,
        source: Option<Uuid>,
        revision: i64,
        edit: &MemoryEdit,
    ) -> Result<ExplicitMemory> {
        // The revision only has to catch a line that now means another entry:
        // from here on the edit names the entry by id.
        let entries = self.own_entries(&owner, bot).await?;
        let current = document(&entries);
        if current.revision != revision {
            return Err(MemoryError::Conflict);
        }
        edit.apply(&current.content)?;

        match edit {
            MemoryEdit::Insert { content, .. } => {
                self.remember(owner.clone(), bot, content, source).await?;
            }
            MemoryEdit::Replace { line, content } => {
                let id = entry_at(&entries, *line)?;
                self.replace_entry(owner.clone(), Some(bot), id, content, source)
                    .await?;
            }
            MemoryEdit::Delete { line } => {
                let id = entry_at(&entries, *line)?;
                self.delete_entry(&owner, Some(bot), id).await?;
            }
        }

        self.bot_document(&owner, bot).await
    }

    async fn own_entries(
        &self,
        owner: &RoxUserIdStr<'_>,
        bot: BotId,
    ) -> Result<Vec<BotMemoryEntry>> {
        self.repo
            .bot_entries(owner, bot)
            .await?
            .ok_or(MemoryError::NoBotMemory)
    }
}

fn entry_at(entries: &[BotMemoryEntry], line: usize) -> Result<Uuid> {
    line.checked_sub(1)
        .and_then(|index| entries.get(index))
        .map(|entry| entry.id)
        .ok_or(MemoryError::InvalidLine)
}

/// Entries carry no shared counter, so the revision is a digest of them all.
/// It is cut to 32 bits because models and JavaScript copy it back.
fn document(entries: &[BotMemoryEntry]) -> ExplicitMemory {
    let lines: Vec<_> = entries.iter().map(|e| e.content.as_str()).collect();
    let mut hasher = DefaultHasher::new();
    for entry in entries {
        (entry.id, &entry.content).hash(&mut hasher);
    }

    ExplicitMemory {
        content: lines.join("\n"),
        revision: i64::from(hasher.finish() as u32),
    }
}
