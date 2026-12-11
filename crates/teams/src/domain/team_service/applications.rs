//! Team join applications (`team_join_applications`): apply, review, approve,
//! reject, and withdraw flows with strict single-pending uniqueness, admin
//! authorization inside the approval transaction, and zero billing on preview
//! or submission.

use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Utc};
use entity_access::domain::models::{AdminTeamRole, EntityAccessReceipt};
use macro_user_id::user_id::MacroUserIdStr;
use uuid::Uuid;

use crate::domain::model::TeamRole;

/// Maximum UTF-8 character length for an optional applicant note.
pub const MAX_APPLICATION_NOTE_CHARS: usize = 500;

/// Lifecycle state of a Team join application (`team_join_applications.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "axum", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TeamJoinApplicationStatus {
    /// Awaiting review by a team admin or owner.
    Pending,
    /// Approved by an admin or owner; membership was created.
    Approved,
    /// Rejected by an admin or owner.
    Rejected,
    /// Withdrawn by the applicant prior to review.
    Withdrawn,
    /// Expired without review.
    Expired,
}

impl TeamJoinApplicationStatus {
    /// Database text value matching the CHECK constraint in `team_join_applications`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Withdrawn => "withdrawn",
            Self::Expired => "expired",
        }
    }

    /// Parses a database or query string status value.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "approved" => Some(Self::Approved),
            "rejected" => Some(Self::Rejected),
            "withdrawn" => Some(Self::Withdrawn),
            "expired" => Some(Self::Expired),
            _ => None,
        }
    }
}

/// A persisted Team join application (`team_join_applications`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "axum", derive(utoipa::ToSchema))]
pub struct TeamJoinApplication {
    /// Application UUID.
    pub id: Uuid,
    /// Target team UUID.
    pub team_id: Uuid,
    /// Applicant immutable `accounts.id` UUID.
    pub account_id: Uuid,
    /// Current lifecycle state.
    pub status: TeamJoinApplicationStatus,
    /// Optional message from the applicant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Reviewer `accounts.id` UUID, if reviewed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed_by: Option<Uuid>,
    /// Review timestamp, if reviewed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed_at: Option<DateTime<Utc>>,
    /// Submission timestamp.
    pub created_at: DateTime<Utc>,
}

/// Result returned when an admin approves a pending Team join application.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "axum", derive(utoipa::ToSchema))]
pub struct ApproveApplicationResult {
    /// The approved application record.
    pub application: TeamJoinApplication,
    /// True when this approval created the team membership and counted one seat.
    pub membership_created: bool,
}

/// Errors returned by Team join application operations.
#[derive(Debug, thiserror::Error)]
pub enum TeamJoinApplicationError {
    /// The referenced team does not exist.
    #[error("team does not exist")]
    TeamNotFound,
    /// The referenced application does not exist.
    #[error("team join application does not exist")]
    ApplicationNotFound,
    /// The applicant already has a pending application for this team.
    #[error("a pending application already exists for this team")]
    AlreadyPending,
    /// The applicant is already a member of this team.
    #[error("account is already a member of this team")]
    AlreadyMember,
    /// The applicant already belongs to another team (single-team invariant).
    #[error("account is already a member of another team")]
    AlreadyInAnotherTeam,
    /// The application is no longer pending (e.g., already approved/rejected/withdrawn/expired).
    #[error("application is not pending (current status: {0:?})")]
    NotPending(TeamJoinApplicationStatus),
    /// The caller lacks permission to view, review, or withdraw this application.
    #[error("forbidden: {0}")]
    Forbidden(String),
    /// The applicant note exceeded limits or was invalid.
    #[error("invalid application note: {0}")]
    InvalidNote(String),
    /// Unexpected persistence error.
    #[error("storage error: {0}")]
    Storage(#[from] anyhow::Error),
}

/// Service port for Team join application workflows mounted in `teams_router`.
pub trait TeamJoinApplicationService: Clone + Send + Sync + 'static {
    /// Submits a pending application for `applicant_user_id` to join `team_id`.
    /// Never charges a seat or grants membership.
    fn submit_team_join_application(
        &self,
        applicant_user_id: &MacroUserIdStr<'_>,
        team_id: Uuid,
        note: Option<String>,
    ) -> impl Future<Output = Result<TeamJoinApplication, TeamJoinApplicationError>> + Send;

    /// Lists applications for the admin's team, optionally filtered by status.
    fn list_team_join_applications(
        &self,
        entity_access_receipt: EntityAccessReceipt<AdminTeamRole>,
        status: Option<TeamJoinApplicationStatus>,
    ) -> impl Future<Output = Result<Vec<TeamJoinApplication>, TeamJoinApplicationError>> + Send;

    /// Approves a pending application in a transaction, verifying admin rights
    /// and creating at most one membership.
    fn approve_team_join_application(
        &self,
        entity_access_receipt: EntityAccessReceipt<AdminTeamRole>,
        application_id: Uuid,
    ) -> impl Future<Output = Result<ApproveApplicationResult, TeamJoinApplicationError>> + Send;

    /// Rejects a pending application.
    fn reject_team_join_application(
        &self,
        entity_access_receipt: EntityAccessReceipt<AdminTeamRole>,
        application_id: Uuid,
    ) -> impl Future<Output = Result<TeamJoinApplication, TeamJoinApplicationError>> + Send;

    /// Withdraws a pending application submitted by `applicant_user_id`.
    fn withdraw_team_join_application(
        &self,
        applicant_user_id: &MacroUserIdStr<'_>,
        application_id: Uuid,
    ) -> impl Future<Output = Result<TeamJoinApplication, TeamJoinApplicationError>> + Send;
}

/// Validates and normalizes an optional application note.
pub fn normalize_application_note(
    note: Option<String>,
) -> Result<Option<String>, TeamJoinApplicationError> {
    let Some(raw) = note else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_APPLICATION_NOTE_CHARS {
        return Err(TeamJoinApplicationError::InvalidNote(format!(
            "note must be at most {MAX_APPLICATION_NOTE_CHARS} characters"
        )));
    }
    Ok(Some(trimmed.to_owned()))
}

struct InMemoryApplicationsState {
    /// Existing team IDs and their member roles (`team_id -> (account_id -> role)`).
    teams: HashMap<Uuid, HashMap<Uuid, TeamRole>>,
    /// Single-team membership index (`account_id -> team_id`).
    account_team: HashMap<Uuid, Uuid>,
    /// All applications keyed by application ID.
    applications: HashMap<Uuid, TeamJoinApplication>,
    /// Partial unique index mirror: `(team_id, account_id) -> pending application_id`.
    pending_index: HashMap<(Uuid, Uuid), Uuid>,
    /// Billed seat increments per team (must increment once per approved membership, never on submit/view).
    billed_seats: HashMap<Uuid, usize>,
    /// Quota/bonus grants emitted on membership creation (`(team_id, account_id)`).
    bonus_grants: Vec<(Uuid, Uuid)>,
}

/// Pure thread-safe in-memory engine for Team join applications, enforcing
/// single-pending uniqueness, transactional admin verification, single-team
/// invariants, and serialized concurrent approvals.
#[derive(Clone, Default)]
pub struct InMemoryTeamApplicationsEngine {
    state: Arc<Mutex<InMemoryApplicationsState>>,
}

impl Default for InMemoryApplicationsState {
    fn default() -> Self {
        Self {
            teams: HashMap::new(),
            account_team: HashMap::new(),
            applications: HashMap::new(),
            pending_index: HashMap::new(),
            billed_seats: HashMap::new(),
            bonus_grants: Vec::new(),
        }
    }
}

impl InMemoryTeamApplicationsEngine {
    /// Creates a new empty in-memory applications engine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a team with its owner account.
    pub fn register_team(&self, team_id: Uuid, owner_account_id: Uuid) {
        let mut state = self.state.lock().expect("applications lock poisoned");
        let members = state.teams.entry(team_id).or_default();
        members.insert(owner_account_id, TeamRole::Owner);
        state.account_team.insert(owner_account_id, team_id);
        state.billed_seats.entry(team_id).or_insert(0);
    }

    /// Adds an existing member or admin to a team (test setup helper).
    pub fn add_member(&self, team_id: Uuid, account_id: Uuid, role: TeamRole) {
        let mut state = self.state.lock().expect("applications lock poisoned");
        state
            .teams
            .entry(team_id)
            .or_default()
            .insert(account_id, role);
        state.account_team.insert(account_id, team_id);
    }

    /// Submits a pending application. Does not bill seats or create membership.
    pub fn submit_application(
        &self,
        team_id: Uuid,
        account_id: Uuid,
        note: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let note = normalize_application_note(note)?;
        let mut state = self.state.lock().expect("applications lock poisoned");
        if !state.teams.contains_key(&team_id) {
            return Err(TeamJoinApplicationError::TeamNotFound);
        }
        if let Some(&current_team) = state.account_team.get(&account_id) {
            if current_team == team_id {
                return Err(TeamJoinApplicationError::AlreadyMember);
            }
            return Err(TeamJoinApplicationError::AlreadyInAnotherTeam);
        }
        if state.pending_index.contains_key(&(team_id, account_id)) {
            return Err(TeamJoinApplicationError::AlreadyPending);
        }

        let id = Uuid::now_v7();
        let application = TeamJoinApplication {
            id,
            team_id,
            account_id,
            status: TeamJoinApplicationStatus::Pending,
            note,
            reviewed_by: None,
            reviewed_at: None,
            created_at: now,
        };
        state.applications.insert(id, application.clone());
        state.pending_index.insert((team_id, account_id), id);
        Ok(application)
    }

    /// Lists applications for `team_id` (admin or owner only). Never bills seats.
    pub fn list_applications(
        &self,
        team_id: Uuid,
        actor_account_id: Uuid,
        status_filter: Option<TeamJoinApplicationStatus>,
    ) -> Result<Vec<TeamJoinApplication>, TeamJoinApplicationError> {
        let state = self.state.lock().expect("applications lock poisoned");
        ensure_admin_locked(&state, team_id, actor_account_id)?;
        let mut result: Vec<TeamJoinApplication> = state
            .applications
            .values()
            .filter(|app| {
                app.team_id == team_id && status_filter.is_none_or(|wanted| app.status == wanted)
            })
            .cloned()
            .collect();
        result.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(result)
    }

    /// Atomically verifies admin permission and `Pending` status, rejects if
    /// the applicant has since joined another team, and creates at most one
    /// membership + seat/bonus charge across concurrent approvals.
    pub fn approve_application(
        &self,
        application_id: Uuid,
        reviewer_account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<ApproveApplicationResult, TeamJoinApplicationError> {
        let mut state = self.state.lock().expect("applications lock poisoned");
        let (team_id, applicant_id, status) = {
            let app = state
                .applications
                .get(&application_id)
                .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
            (app.team_id, app.account_id, app.status)
        };

        ensure_admin_locked(&state, team_id, reviewer_account_id)?;
        if status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(status));
        }

        if let Some(&current_team) = state.account_team.get(&applicant_id) {
            if current_team == team_id {
                return Err(TeamJoinApplicationError::AlreadyMember);
            }
            return Err(TeamJoinApplicationError::AlreadyInAnotherTeam);
        }

        state.pending_index.remove(&(team_id, applicant_id));
        let updated = {
            let app = state
                .applications
                .get_mut(&application_id)
                .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
            app.status = TeamJoinApplicationStatus::Approved;
            app.reviewed_by = Some(reviewer_account_id);
            app.reviewed_at = Some(now);
            app.clone()
        };

        state
            .teams
            .entry(team_id)
            .or_default()
            .insert(applicant_id, TeamRole::Member);
        state.account_team.insert(applicant_id, team_id);
        *state.billed_seats.entry(team_id).or_insert(0) += 1;
        state.bonus_grants.push((team_id, applicant_id));

        Ok(ApproveApplicationResult {
            application: updated,
            membership_created: true,
        })
    }

    /// Rejects a pending application (admin or owner only). Never bills seats.
    pub fn reject_application(
        &self,
        application_id: Uuid,
        reviewer_account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let mut state = self.state.lock().expect("applications lock poisoned");
        let (team_id, applicant_id, status) = {
            let app = state
                .applications
                .get(&application_id)
                .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
            (app.team_id, app.account_id, app.status)
        };

        ensure_admin_locked(&state, team_id, reviewer_account_id)?;
        if status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(status));
        }

        state.pending_index.remove(&(team_id, applicant_id));
        let app = state
            .applications
            .get_mut(&application_id)
            .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
        app.status = TeamJoinApplicationStatus::Rejected;
        app.reviewed_by = Some(reviewer_account_id);
        app.reviewed_at = Some(now);
        Ok(app.clone())
    }

    /// Withdraws a pending application (applicant only).
    pub fn withdraw_application(
        &self,
        application_id: Uuid,
        applicant_account_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let mut state = self.state.lock().expect("applications lock poisoned");
        let (team_id, owner_id, status) = {
            let app = state
                .applications
                .get(&application_id)
                .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
            (app.team_id, app.account_id, app.status)
        };

        if owner_id != applicant_account_id {
            return Err(TeamJoinApplicationError::Forbidden(
                "only the applicant may withdraw their application".to_owned(),
            ));
        }
        if status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(status));
        }

        state.pending_index.remove(&(team_id, owner_id));
        let app = state
            .applications
            .get_mut(&application_id)
            .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;
        app.status = TeamJoinApplicationStatus::Withdrawn;
        app.reviewed_at = Some(now);
        Ok(app.clone())
    }

    /// Expires pending applications created at or before `cutoff`.
    pub fn expire_pending_before(&self, cutoff: DateTime<Utc>, now: DateTime<Utc>) -> usize {
        let mut state = self.state.lock().expect("applications lock poisoned");
        let to_expire: Vec<(Uuid, Uuid, Uuid)> = state
            .applications
            .values()
            .filter(|app| {
                app.status == TeamJoinApplicationStatus::Pending && app.created_at <= cutoff
            })
            .map(|app| (app.id, app.team_id, app.account_id))
            .collect();
        for (id, team_id, account_id) in &to_expire {
            state.pending_index.remove(&(*team_id, *account_id));
            if let Some(app) = state.applications.get_mut(id) {
                app.status = TeamJoinApplicationStatus::Expired;
                app.reviewed_at = Some(now);
            }
        }
        to_expire.len()
    }

    /// Returns the billed seat count recorded for `team_id`.
    pub fn billed_seat_count(&self, team_id: Uuid) -> usize {
        let state = self.state.lock().expect("applications lock poisoned");
        state.billed_seats.get(&team_id).copied().unwrap_or(0)
    }

    /// Returns how many times `(team_id, account_id)` received a membership bonus/quota grant.
    pub fn bonus_grant_count(&self, team_id: Uuid, account_id: Uuid) -> usize {
        let state = self.state.lock().expect("applications lock poisoned");
        state
            .bonus_grants
            .iter()
            .filter(|&&(t, a)| t == team_id && a == account_id)
            .count()
    }

    /// Returns the team an account currently belongs to, if any.
    pub fn account_team(&self, account_id: Uuid) -> Option<Uuid> {
        let state = self.state.lock().expect("applications lock poisoned");
        state.account_team.get(&account_id).copied()
    }

    /// Returns total member count for `team_id`.
    pub fn team_member_count(&self, team_id: Uuid) -> usize {
        let state = self.state.lock().expect("applications lock poisoned");
        state.teams.get(&team_id).map_or(0, HashMap::len)
    }
}

fn ensure_admin_locked(
    state: &InMemoryApplicationsState,
    team_id: Uuid,
    actor_account_id: Uuid,
) -> Result<(), TeamJoinApplicationError> {
    let members = state
        .teams
        .get(&team_id)
        .ok_or(TeamJoinApplicationError::TeamNotFound)?;
    match members.get(&actor_account_id) {
        Some(TeamRole::Admin | TeamRole::Owner) => Ok(()),
        _ => Err(TeamJoinApplicationError::Forbidden(
            "only team admins or owners may manage join applications".to_owned(),
        )),
    }
}
