//! Persisted memory components and calendar periods.
use super::ports::{MemoryError, Result};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use rox_uuid::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, Display, EnumString};

/// Fixed calendar granularity, always in UTC, with Monday-start weeks.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    JsonSchema,
    utoipa::ToSchema,
    AsRefStr,
    Display,
    EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Granularity {
    Day,
    Week,
    Month,
    Summary,
}

/// What a piece of memory content is, which decides the privacy rules it must pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, AsRefStr, Display)]
#[strum(serialize_all = "snake_case")]
pub enum MemoryKind {
    /// Private explicit memory the user asked to save.
    Explicit,
    /// An entry an agent saved to its own memory.
    Bot,
    /// A generated activity report teammates can read.
    Activity,
    /// A generated professional profile teammates can read.
    Profile,
}

/// A privacy-reviewed activity report; period_end is inclusive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub granularity: Granularity,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub content: String,
}

/// One reviewed component of a day's generation, kept until the day commits.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Activity(Activity),
    Profile(String),
}

/// The reviewed pieces an earlier attempt at a day already produced.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StagedPieces {
    pub activity: Vec<Activity>,
    pub profile: Option<String>,
}

impl StagedPieces {
    pub fn is_empty(&self) -> bool {
        self.activity.is_empty() && self.profile.is_none()
    }

    pub fn activity(&self, granularity: Granularity) -> Option<&Activity> {
        self.activity.iter().find(|r| r.granularity == granularity)
    }
}

/// Activity reports for one user, ordered by period.
#[derive(Debug, Clone, Serialize, JsonSchema, utoipa::ToSchema)]
pub struct ActivityReports {
    pub reports: Vec<Activity>,
}

/// A private explicit memory document and its optimistic concurrency token.
#[derive(Debug, Clone, Default, Serialize, JsonSchema, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExplicitMemory {
    pub content: String,
    pub revision: i64,
}

/// The most one memory may hold, counting a line break per line.
pub const MAX_MEMORY_BYTES: usize = 32_000;

/// One thing an agent remembers.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BotMemoryEntry {
    /// The entry's id.
    pub id: Uuid,
    /// One line of text.
    pub content: String,
    /// The agent session whose turn wrote the content, when known.
    pub source_session_id: Option<Uuid>,
    /// When the agent first saved the entry.
    pub created_at: DateTime<Utc>,
    /// When the agent or its owner last changed it.
    pub updated_at: DateTime<Utc>,
}

/// One nonempty line of the user's general memory.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct GeneralMemoryEntry {
    /// Its one-based line, which edits address.
    pub line: usize,
    /// The line's text.
    pub content: String,
}

/// The user's general memory as entries, all at one revision.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct GeneralMemoryEntries {
    /// The revision an edit of any of these lines must carry.
    pub revision: i64,
    /// The nonempty lines in order.
    pub entries: Vec<GeneralMemoryEntry>,
}

impl From<ExplicitMemory> for GeneralMemoryEntries {
    fn from(memory: ExplicitMemory) -> Self {
        let entries = memory
            .content
            .lines()
            .enumerate()
            .filter(|(_, content)| !content.trim().is_empty())
            .map(|(index, content)| GeneralMemoryEntry {
                line: index + 1,
                content: content.to_owned(),
            })
            .collect();

        Self {
            revision: memory.revision,
            entries,
        }
    }
}

/// Memory content is one nonempty line.
pub fn validate_line(content: &str) -> Result<()> {
    if !valid_explicit_line(content) {
        return Err(MemoryError::InvalidContent);
    }
    Ok(())
}

pub const MAX_IMPORT_MEMORY_LINES: usize = 32;
pub const MAX_IMPORT_MEMORY_BODY_BYTES: usize = 128 * 1024;

pub(crate) fn valid_explicit_line(line: &str) -> bool {
    line.len() <= MAX_MEMORY_BYTES && !line.contains(['\n', '\r', '\0']) && !line.trim().is_empty()
}

/// A batch of private memory statements for an active agent onboarding run.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportExplicitMemoryRequest {
    pub run_id: Uuid,
    /// Between 1 and 32 one-line statements. Invalid entries are reported by index.
    #[schema(min_items = 1, max_items = 32)]
    pub lines: Vec<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ImportExplicitMemoryResponse {
    /// Results in the same order as the input, without echoing its contents.
    pub items: Vec<MemoryImportItem>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct MemoryImportItem {
    /// Zero-based input position.
    pub index: usize,
    pub status: MemoryImportStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<MemoryImportReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MemoryImportStatus {
    Added,
    Duplicate,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum MemoryImportReason {
    InvalidLine,
    Privacy,
    Capacity,
}

/// Durable counts from rolling back one run's memory, excluding lines the user deleted.
#[derive(Debug)]
pub struct MemoryRollbackCounts {
    pub removed: usize,
    pub preserved: usize,
}

/// An edit to one one-based line. A revision is required to prevent replay
/// or concurrent edits from inserting twice or deleting a different line.
#[derive(Debug, Clone, Deserialize, JsonSchema, utoipa::ToSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MemoryEdit {
    Insert { line: usize, content: String },
    Replace { line: usize, content: String },
    Delete { line: usize },
}

impl MemoryEdit {
    /// Apply an edit without truncation or silently accepting an invalid line.
    pub fn apply(&self, memory: &str) -> Result<String> {
        let mut lines: Vec<_> = memory.lines().collect();
        let (line, content, insert) = match self {
            Self::Insert { line, content } => (*line, Some(content), true),
            Self::Replace { line, content } => (*line, Some(content), false),
            Self::Delete { line } => (*line, None, false),
        };
        let index = line.checked_sub(1).ok_or(MemoryError::InvalidLine)?;
        if index > lines.len() || (!insert && index == lines.len()) {
            return Err(MemoryError::InvalidLine);
        }
        if let Some(content) = content {
            validate_line(content)?;
            if insert {
                lines.insert(index, content);
            } else {
                lines[index] = content;
            }
        } else {
            lines.remove(index);
        }
        let result = lines.join("\n");
        if result.len() > MAX_MEMORY_BYTES {
            return Err(MemoryError::InvalidContent);
        }
        Ok(result)
    }
}

/// Start of a calendar period containing date.
pub fn period_start(date: NaiveDate, granularity: Granularity) -> NaiveDate {
    match granularity {
        Granularity::Day | Granularity::Summary => date,
        Granularity::Week => {
            date - Duration::days(i64::from(date.weekday().num_days_from_monday()))
        }
        Granularity::Month => date - Duration::days(i64::from(date.day0())),
    }
}

/// Select whole weeks inside the month, and daily rows for partial weeks.
/// This never feeds activity from a neighbouring month or counts a day twice.
pub fn monthly_sources(rows: &[Activity], date: NaiveDate) -> Vec<Activity> {
    let start = period_start(date, Granularity::Month);
    let weeks: Vec<_> = rows
        .iter()
        .filter(|r| {
            r.granularity == Granularity::Week
                && r.period_start >= start
                && r.period_end <= date
                && r.period_end - r.period_start == Duration::days(6)
        })
        .cloned()
        .collect();
    let days = rows.iter().filter(|r| {
        r.granularity == Granularity::Day
            && r.period_start >= start
            && r.period_end <= date
            && !weeks
                .iter()
                .any(|w| r.period_start >= w.period_start && r.period_end <= w.period_end)
    });
    let mut sources = weeks.clone();
    sources.extend(days.cloned());
    sources.sort_by_key(|r| r.period_start);
    sources
}

#[cfg(test)]
mod test;
