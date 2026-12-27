//! The card on the wire.

use agent_evidence_core::card::{Card, Group, MissingReason, Verdict};
use agent_evidence_core::chain::Integrity;
use agent_evidence_core::facts::{Actions, Changes, Checks, Decision, Review, Setup};
use agent_evidence_core::rules::RuleChanges;
use git_patch::wire::FileChangeKindDto;
use rox_uuid::Uuid;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[cfg(test)]
mod test;

/// A group the card answers for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceGroupDto {
    /// The repository and commit the agent started from.
    Source,
    /// Its task and instructions.
    Instructions,
    /// The agent, model and compute.
    Executor,
    /// What it was allowed to reach.
    Access,
    /// What it did.
    Actions,
    /// What it changed.
    Changes,
    /// How that was checked.
    Checks,
    /// Who decided on it.
    Review,
    /// Whether the record is as it was written.
    Integrity,
}

impl From<Group> for EvidenceGroupDto {
    fn from(group: Group) -> Self {
        match group {
            Group::Source => Self::Source,
            Group::Instructions => Self::Instructions,
            Group::Executor => Self::Executor,
            Group::Access => Self::Access,
            Group::Actions => Self::Actions,
            Group::Changes => Self::Changes,
            Group::Checks => Self::Checks,
            Group::Review => Self::Review,
            Group::Integrity => Self::Integrity,
        }
    }
}

/// Why a group has nothing to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MissingEvidenceReasonDto {
    /// Nothing was recorded for this session or result yet.
    NotRecorded,
    /// This group is not recorded for any session yet.
    NotSupported,
}

/// A group with nothing to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissingEvidenceDto {
    /// The group.
    pub group: EvidenceGroupDto,
    /// Why.
    pub reason: MissingEvidenceReasonDto,
}

/// What the evidence amounts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceVerdictDto {
    /// The log was edited, so nothing in it counts.
    Tampered,
    /// There is no result to judge.
    NoResult,
    /// The latest capture has not ended with this result, so there may be a
    /// newer one. It cannot be reviewed until a capture succeeds.
    Outdated,
    /// A person asked for changes to this result.
    ChangesRequested,
    /// A person approved this result.
    Approved,
    /// The result changed the rules it is judged by, or may have.
    ReviewRequired,
    /// A check failed.
    ChecksFailed,
    /// A check has not ended.
    ChecksPending,
    /// No check says anything about it.
    Unverified,
    /// Every check ended well.
    ChecksPassed,
}

impl From<Verdict> for EvidenceVerdictDto {
    fn from(verdict: Verdict) -> Self {
        match verdict {
            Verdict::Tampered => Self::Tampered,
            Verdict::NoResult => Self::NoResult,
            Verdict::Outdated => Self::Outdated,
            Verdict::ChangesRequested => Self::ChangesRequested,
            Verdict::Approved => Self::Approved,
            Verdict::ReviewRequired => Self::ReviewRequired,
            Verdict::ChecksFailed => Self::ChecksFailed,
            Verdict::ChecksPending => Self::ChecksPending,
            Verdict::Unverified => Self::Unverified,
            Verdict::ChecksPassed => Self::ChecksPassed,
        }
    }
}

/// Who runs the session and on what terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSetupDto {
    /// The agent.
    pub agent_id: Uuid,
    /// The model selected for the session.
    pub model: String,
    /// The harness that runs it.
    pub harness: String,
    /// The compute tier of its sandbox.
    pub compute: String,
    /// The task it was linked to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// SHA-256 of its instructions; absent when it was given none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions_sha256: Option<String>,
}

impl From<Setup> for EvidenceSetupDto {
    fn from(setup: Setup) -> Self {
        Self {
            agent_id: setup.agent_id,
            model: setup.model,
            harness: setup.harness,
            compute: setup.compute,
            task_id: setup.task_id,
            instructions_sha256: setup.instructions_sha256,
        }
    }
}

/// Whether the result changed the rules it is judged by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuleChangesDto {
    /// It did not.
    Unchanged,
    /// It did; `changedRulePaths` names the files.
    Changed,
    /// The diff was cut to fit, so nobody can tell.
    Unknown,
}

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceFileDto {
    /// Its path after the change, or before it for a deletion.
    pub path: String,
    /// Where a renamed file came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    /// What happened to it.
    pub kind: FileChangeKindDto,
    /// Lines added.
    pub additions: u32,
    /// Lines removed.
    pub deletions: u32,
}

/// The result: a captured diff between two commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceChangesDto {
    /// Names the result; a review sends it back.
    pub changeset_id: Uuid,
    /// The repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The commit it started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sha: Option<String>,
    /// The commit it ends at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_sha: Option<String>,
    /// Lines added across all files.
    pub additions: u32,
    /// Lines removed across all files.
    pub deletions: u32,
    /// The first changed files.
    pub files: Vec<EvidenceFileDto>,
    /// How many files changed.
    pub files_total: usize,
    /// Whether it changed the rules it is judged by.
    pub rules: RuleChangesDto,
    /// The first rule files it changed.
    pub changed_rule_paths: Vec<String>,
}

impl From<Changes> for EvidenceChangesDto {
    fn from(changes: Changes) -> Self {
        let (rules, changed_rule_paths) = match changes.rules {
            RuleChanges::Unchanged => (RuleChangesDto::Unchanged, Vec::new()),
            RuleChanges::Changed { paths } => (RuleChangesDto::Changed, paths),
            RuleChanges::Unknown => (RuleChangesDto::Unknown, Vec::new()),
        };
        Self {
            changeset_id: changes.changeset_id,
            repository: changes.repository,
            base_sha: changes.base_sha,
            head_sha: changes.head_sha,
            additions: changes.additions,
            deletions: changes.deletions,
            files: changes
                .files
                .into_iter()
                .map(|file| EvidenceFileDto {
                    path: file.path,
                    previous_path: file.previous_path,
                    kind: file.kind.into(),
                    additions: file.additions,
                    deletions: file.deletions,
                })
                .collect(),
            files_total: changes.files_total,
            rules,
            changed_rule_paths,
        }
    }
}

/// A kind of recorded workspace action and how often it happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceActionDto {
    /// The SDK verb behind it, when one is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verb: Option<String>,
    /// The recorded action.
    pub action: String,
    /// What kind of entity it touched.
    pub entity_type: String,
    /// How often.
    pub count: i64,
}

/// What the agent did in the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceActionsDto {
    /// Counts by verb, action and entity type.
    pub counts: Vec<EvidenceActionDto>,
    /// The code invocations behind them.
    pub invocations: Vec<Uuid>,
    /// The session did more than is counted here.
    pub truncated: bool,
}

impl From<Actions> for EvidenceActionsDto {
    fn from(actions: Actions) -> Self {
        Self {
            counts: actions
                .counts
                .into_iter()
                .map(|count| EvidenceActionDto {
                    verb: count.verb,
                    action: count.action,
                    entity_type: count.entity_type,
                    count: count.count,
                })
                .collect(),
            invocations: actions.invocations,
            truncated: actions.truncated,
        }
    }
}

/// One check run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceCheckDto {
    /// Its name.
    pub name: String,
    /// GitHub's status, `completed` once it ended.
    pub status: String,
    /// GitHub's conclusion, once it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<String>,
}

/// The check runs of the result's head commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceChecksDto {
    /// The commit they ran on.
    pub head_sha: String,
    /// The runs, by name.
    pub runs: Vec<EvidenceCheckDto>,
}

impl From<Checks> for EvidenceChecksDto {
    fn from(checks: Checks) -> Self {
        Self {
            head_sha: checks.head_sha,
            runs: checks
                .runs
                .into_iter()
                .map(|run| EvidenceCheckDto {
                    name: run.name,
                    status: run.status,
                    conclusion: run.conclusion,
                })
                .collect(),
        }
    }
}

/// What a reviewer decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceDecisionDto {
    /// The result is good.
    Approved,
    /// It needs work.
    ChangesRequested,
}

impl From<Decision> for EvidenceDecisionDto {
    fn from(decision: Decision) -> Self {
        match decision {
            Decision::Approved => Self::Approved,
            Decision::ChangesRequested => Self::ChangesRequested,
        }
    }
}

impl From<EvidenceDecisionDto> for Decision {
    fn from(decision: EvidenceDecisionDto) -> Self {
        match decision {
            EvidenceDecisionDto::Approved => Self::Approved,
            EvidenceDecisionDto::ChangesRequested => Self::ChangesRequested,
        }
    }
}

/// The latest decision on this result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceReviewDto {
    /// The user who decided.
    pub reviewer: String,
    /// What they decided.
    pub decision: EvidenceDecisionDto,
}

impl From<Review> for EvidenceReviewDto {
    fn from(review: Review) -> Self {
        Self {
            reviewer: review.reviewer,
            decision: review.decision.into(),
        }
    }
}

/// Whether the log is as it was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceIntegrityDto {
    /// Every event verified.
    pub intact: bool,
    /// The first position that did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken_at: Option<i64>,
}

impl From<Integrity> for EvidenceIntegrityDto {
    fn from(integrity: Integrity) -> Self {
        match integrity {
            Integrity::Intact => Self {
                intact: true,
                broken_at: None,
            },
            Integrity::Broken { sequence } => Self {
                intact: false,
                broken_at: Some(sequence),
            },
        }
    }
}

/// Everything recorded about a session's latest result. Each of the nine
/// groups is either here or in `missing`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AgentSessionEvidenceResponse {
    /// Instructions and executor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<EvidenceSetupDto>,
    /// The result, with the source it started from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<EvidenceChangesDto>,
    /// What the agent did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<EvidenceActionsDto>,
    /// How the result was checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<EvidenceChecksDto>,
    /// Who decided on the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<EvidenceReviewDto>,
    /// Whether the log verifies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<EvidenceIntegrityDto>,
    /// The groups with nothing to show.
    pub missing: Vec<MissingEvidenceDto>,
    /// What it amounts to.
    pub verdict: EvidenceVerdictDto,
    /// Whether the result may be accepted without a person.
    pub auto_approvable: bool,
}

impl From<Card> for AgentSessionEvidenceResponse {
    fn from(card: Card) -> Self {
        Self {
            setup: card.setup.map(Into::into),
            changes: card.changes.map(Into::into),
            actions: card.actions.map(Into::into),
            checks: card.checks.map(Into::into),
            review: card.review.map(Into::into),
            integrity: card.integrity.map(Into::into),
            missing: card
                .missing
                .into_iter()
                .map(|missing| MissingEvidenceDto {
                    group: missing.group.into(),
                    reason: match missing.reason {
                        MissingReason::NotRecorded => MissingEvidenceReasonDto::NotRecorded,
                        MissingReason::NotSupported => MissingEvidenceReasonDto::NotSupported,
                    },
                })
                .collect(),
            verdict: card.verdict.into(),
            auto_approvable: card.verdict.auto_approvable(),
        }
    }
}

/// Request body for `POST /agent-sessions/{session_id}/evidence/review`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewAgentSessionEvidenceRequest {
    /// The result the reviewer saw, from `changes.changesetId`.
    pub changeset_id: Uuid,
    /// The decision.
    pub decision: EvidenceDecisionDto,
}
