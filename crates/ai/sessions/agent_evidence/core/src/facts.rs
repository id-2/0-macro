//! What the log may hold. Every field is named here and none takes free text,
//! so a prompt, a reply, an email body or a secret has nowhere to go. Check a
//! new field against "What is never recorded" in the design.

use agent_changes_core::model::{Changeset, FileChangeKind};
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::rules::{RuleChanges, rule_changes};

#[cfg(test)]
mod test;

/// Files listed per result. The rest are counted.
pub const MAX_FILES: usize = 100;

/// Who runs the session and on what terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// The agent.
    pub agent_id: Uuid,
    /// The model selected for the session.
    pub model: String,
    /// The harness that runs it.
    pub harness: String,
    /// The compute tier of its sandbox.
    pub compute: String,
    /// The task it was linked to.
    pub task_id: Option<String>,
    /// SHA-256 of its instructions; `None` when it was given none.
    pub instructions_sha256: Option<String>,
}

/// The hash instructions are recorded as.
#[must_use]
pub fn instructions_sha256(instructions: &str) -> String {
    hex::encode(Sha256::digest(instructions.as_bytes()))
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFact {
    /// Its path after the change, or before it for a deletion.
    pub path: String,
    /// Where a renamed file came from.
    pub previous_path: Option<String>,
    /// What happened to it.
    pub kind: FileChangeKind,
    /// Lines added.
    pub additions: u32,
    /// Lines removed.
    pub deletions: u32,
}

/// One result: a captured diff between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    /// The capture, which names the result.
    pub changeset_id: Uuid,
    /// The repository.
    pub repository: Option<String>,
    /// The commit it started from.
    pub base_sha: Option<String>,
    /// The commit it ends at.
    pub head_sha: Option<String>,
    /// Lines added across all files.
    pub additions: u32,
    /// Lines removed across all files.
    pub deletions: u32,
    /// The first [`MAX_FILES`] files.
    pub files: Vec<FileFact>,
    /// How many files changed.
    pub files_total: usize,
    /// Whether the result changed what it is judged by.
    pub rules: RuleChanges,
}

impl From<&Changeset> for Changes {
    fn from(changeset: &Changeset) -> Self {
        Self {
            changeset_id: changeset.id.as_uuid(),
            repository: changeset.range.repository.clone(),
            base_sha: changeset.range.base.sha.clone(),
            head_sha: changeset.range.head.sha.clone(),
            additions: changeset.additions,
            deletions: changeset.deletions,
            files: changeset
                .files
                .iter()
                .take(MAX_FILES)
                .map(|file| FileFact {
                    path: file.path.clone(),
                    previous_path: file.previous_path.clone(),
                    kind: file.kind,
                    additions: file.additions,
                    deletions: file.deletions,
                })
                .collect(),
            files_total: changeset.files.len(),
            rules: rule_changes(&changeset.files, changeset.truncated),
        }
    }
}

/// A kind of recorded workspace action and how often it happened.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActionCount {
    /// The SDK verb behind it, when one was signed.
    pub verb: Option<String>,
    /// The recorded action.
    pub action: String,
    /// What kind of entity it touched.
    pub entity_type: String,
    /// How often.
    pub count: i64,
}

/// What the agent did in the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actions {
    /// Counts by verb, action and entity type.
    pub counts: Vec<ActionCount>,
    /// The code invocations behind them (`agent_correlation_id`).
    pub invocations: Vec<Uuid>,
    /// The session did more than was read.
    pub truncated: bool,
}

/// One check run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CheckFact {
    /// Its name.
    pub name: String,
    /// GitHub's status, `completed` once it ended.
    pub status: String,
    /// GitHub's conclusion, once it ended.
    pub conclusion: Option<String>,
}

/// The check runs of one commit of one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checks {
    /// The repository they ran in, as the result names it.
    pub repository: String,
    /// The commit they ran on.
    pub head_sha: String,
    /// The runs, by name.
    pub runs: Vec<CheckFact>,
}

/// What a reviewer decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// The result is good.
    Approved,
    /// It needs work.
    ChangesRequested,
}

/// A person's decision on one result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    /// The result decided on.
    pub changeset_id: Uuid,
    /// Who decided.
    pub reviewer: String,
    /// What they decided.
    pub decision: Decision,
}

/// One entry of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fact {
    /// Who runs the session and on what terms.
    Setup(Setup),
    /// A captured result.
    Changes(Changes),
    /// What the agent did.
    Actions(Actions),
    /// How a commit was checked.
    Checks(Checks),
    /// A person's decision.
    Review(Review),
}

/// The kinds of [`Fact`], as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::Display, strum::EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum FactKind {
    /// [`Fact::Setup`].
    Setup,
    /// [`Fact::Changes`].
    Changes,
    /// [`Fact::Actions`].
    Actions,
    /// [`Fact::Checks`].
    Checks,
    /// [`Fact::Review`].
    Review,
}

impl Fact {
    /// The fact's kind.
    #[must_use]
    pub const fn kind(&self) -> FactKind {
        match self {
            Self::Setup(_) => FactKind::Setup,
            Self::Changes(_) => FactKind::Changes,
            Self::Actions(_) => FactKind::Actions,
            Self::Checks(_) => FactKind::Checks,
            Self::Review(_) => FactKind::Review,
        }
    }

    /// Whether this, coming later, takes the place of `known`. A review does
    /// so for its own result only: a session can return to an earlier result.
    #[must_use]
    pub fn replaces(&self, known: &Self) -> bool {
        match (self, known) {
            (Self::Review(new), Self::Review(known)) => new.changeset_id == known.changeset_id,
            _ => self.kind() == known.kind(),
        }
    }
}
