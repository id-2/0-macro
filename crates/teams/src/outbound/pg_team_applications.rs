//! PostgreSQL adapter for Team join applications (`team_join_applications`).

use macro_user_id::user_id::MacroUserIdStr;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::team_service::applications::{
    ApproveApplicationResult, TeamJoinApplication, TeamJoinApplicationError,
    TeamJoinApplicationStatus, normalize_application_note,
};

/// PostgreSQL adapter for `team_join_applications` using runtime `sqlx::query`.
#[derive(Clone)]
pub struct PgTeamApplicationsRepo {
    pool: PgPool,
}

impl PgTeamApplicationsRepo {
    /// Creates a new PostgreSQL adapter for team join applications.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Resolves the immutable `accounts.id` linked to `user_id`, if present.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive account_user_links table"
    )]
    pub async fn resolve_account_id(
        pool: &PgPool,
        user_id: &MacroUserIdStr<'_>,
    ) -> Result<Option<Uuid>, TeamJoinApplicationError> {
        sqlx::query_scalar(
            r#"
            SELECT account_id
            FROM account_user_links
            WHERE user_profile_id = $1
            LIMIT 1
            "#,
        )
        .bind(user_id.as_ref())
        .fetch_optional(pool)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))
    }

    /// Submits a pending application in PostgreSQL. Enforces single-team
    /// membership and partial unique index `idx_team_join_applications_pending`.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_join_applications table"
    )]
    pub async fn submit_application(
        &self,
        applicant_user_id: &MacroUserIdStr<'_>,
        team_id: Uuid,
        note: Option<String>,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let note = normalize_application_note(note)?;
        let account_id = Self::resolve_account_id(&self.pool, applicant_user_id)
            .await?
            .ok_or_else(|| {
                TeamJoinApplicationError::Forbidden(
                    "caller has no linked immutable account".to_owned(),
                )
            })?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let team_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM team WHERE id = $1)")
                .bind(team_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
        if !team_exists {
            return Err(TeamJoinApplicationError::TeamNotFound);
        }

        let existing_team: Option<Uuid> =
            sqlx::query_scalar("SELECT team_id FROM team_user WHERE user_id = $1 LIMIT 1")
                .bind(applicant_user_id.as_ref())
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
        if let Some(current_team) = existing_team {
            if current_team == team_id {
                return Err(TeamJoinApplicationError::AlreadyMember);
            }
            return Err(TeamJoinApplicationError::AlreadyInAnotherTeam);
        }

        let id = Uuid::now_v7();
        let insert = sqlx::query(
            r#"
            INSERT INTO team_join_applications (id, team_id, account_id, status, note)
            VALUES ($1, $2, $3, 'pending', $4)
            RETURNING id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            "#,
        )
        .bind(id)
        .bind(team_id)
        .bind(account_id)
        .bind(note.as_deref())
        .fetch_one(&mut *tx)
        .await;

        let row = match insert {
            Ok(row) => row,
            Err(sqlx::Error::Database(db_err))
                if db_err.constraint() == Some("idx_team_join_applications_pending")
                    || db_err.is_unique_violation() =>
            {
                return Err(TeamJoinApplicationError::AlreadyPending);
            }
            Err(err) => return Err(TeamJoinApplicationError::Storage(err.into())),
        };

        tx.commit()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        decode_application_row(&row)
    }

    /// Lists applications for `team_id`, optionally filtered by status.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_join_applications table"
    )]
    pub async fn list_applications(
        &self,
        team_id: Uuid,
        status: Option<TeamJoinApplicationStatus>,
    ) -> Result<Vec<TeamJoinApplication>, TeamJoinApplicationError> {
        let rows = if let Some(status) = status {
            sqlx::query(
                r#"
                SELECT id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
                FROM team_join_applications
                WHERE team_id = $1 AND status = $2
                ORDER BY created_at DESC, id DESC
                "#,
            )
            .bind(team_id)
            .bind(status.as_str())
            .fetch_all(&self.pool)
            .await
        } else {
            sqlx::query(
                r#"
                SELECT id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
                FROM team_join_applications
                WHERE team_id = $1
                ORDER BY created_at DESC, id DESC
                "#,
            )
            .bind(team_id)
            .fetch_all(&self.pool)
            .await
        }
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        rows.iter().map(decode_application_row).collect()
    }

    /// Transactionally approves a pending application: locks the application row
    /// (`FOR UPDATE`), verifies the reviewer's admin/owner role on that team,
    /// ensures the applicant is not already on another team, creates the single
    /// `team_user` membership row and increments `team.seat_count` by 1.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_join_applications table"
    )]
    pub async fn approve_application(
        &self,
        expected_team_id: Uuid,
        reviewer_user_id: &MacroUserIdStr<'_>,
        application_id: Uuid,
    ) -> Result<ApproveApplicationResult, TeamJoinApplicationError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let app_row = sqlx::query(
            r#"
            SELECT id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            FROM team_join_applications
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?
        .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;

        let app = decode_application_row(&app_row)?;
        if app.team_id != expected_team_id {
            return Err(TeamJoinApplicationError::Forbidden(
                "application belongs to a different team".to_owned(),
            ));
        }

        let is_admin: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM team_user
                WHERE team_id = $1
                  AND user_id = $2
                  AND team_role::text IN ('admin', 'owner')
            )
            "#,
        )
        .bind(app.team_id)
        .bind(reviewer_user_id.as_ref())
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        if !is_admin {
            return Err(TeamJoinApplicationError::Forbidden(
                "only team admins or owners may approve applications".to_owned(),
            ));
        }

        if app.status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(app.status));
        }

        let reviewer_account_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT account_id FROM account_user_links WHERE user_profile_id = $1 LIMIT 1",
        )
        .bind(reviewer_user_id.as_ref())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let applicant_profile_id: Option<String> = sqlx::query_scalar(
            r#"
            SELECT user_profile_id
            FROM account_user_links
            WHERE account_id = $1
            ORDER BY is_primary DESC, created_at ASC
            LIMIT 1
            "#,
        )
        .bind(app.account_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let Some(profile_id) = applicant_profile_id.as_deref() else {
            let _ = tx.rollback().await;
            return Err(TeamJoinApplicationError::Storage(anyhow::anyhow!(
                "applicant account has no linked user profile; cannot create team membership"
            )));
        };

        let existing_team: Option<Uuid> = sqlx::query_scalar(
            "SELECT team_id FROM team_user WHERE user_id = $1 LIMIT 1 FOR UPDATE",
        )
        .bind(profile_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
        if let Some(current_team) = existing_team {
            if current_team == app.team_id {
                return Err(TeamJoinApplicationError::AlreadyMember);
            }
            return Err(TeamJoinApplicationError::AlreadyInAnotherTeam);
        }

        let insert_member = sqlx::query(
            r#"
            INSERT INTO team_user (team_id, user_id, team_role)
            VALUES ($1, $2, 'member')
            "#,
        )
        .bind(app.team_id)
        .bind(profile_id)
        .execute(&mut *tx)
        .await;

        match insert_member {
            Ok(_) => {
                sqlx::query("UPDATE team SET seat_count = seat_count + 1 WHERE id = $1")
                    .bind(app.team_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
            }
            Err(sqlx::Error::Database(db_err))
                if db_err.constraint() == Some("team_user_user_id_unique")
                    || db_err.is_unique_violation() =>
            {
                return Err(TeamJoinApplicationError::AlreadyInAnotherTeam);
            }
            Err(err) => return Err(TeamJoinApplicationError::Storage(err.into())),
        }

        let updated_row = sqlx::query(
            r#"
            UPDATE team_join_applications
            SET status = 'approved',
                reviewed_by = $2,
                reviewed_at = NOW()
            WHERE id = $1 AND status = 'pending'
            RETURNING id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            "#,
        )
        .bind(application_id)
        .bind(reviewer_account_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?
        .ok_or(TeamJoinApplicationError::NotPending(
            TeamJoinApplicationStatus::Approved,
        ))?;

        tx.commit()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let application = decode_application_row(&updated_row)?;
        Ok(ApproveApplicationResult {
            application,
            membership_created: true,
        })
    }

    /// Transactionally rejects a pending application after verifying admin rights.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_join_applications table"
    )]
    pub async fn reject_application(
        &self,
        expected_team_id: Uuid,
        reviewer_user_id: &MacroUserIdStr<'_>,
        application_id: Uuid,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let app_row = sqlx::query(
            r#"
            SELECT id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            FROM team_join_applications
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?
        .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;

        let app = decode_application_row(&app_row)?;
        if app.team_id != expected_team_id {
            return Err(TeamJoinApplicationError::Forbidden(
                "application belongs to a different team".to_owned(),
            ));
        }

        let is_admin: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM team_user
                WHERE team_id = $1
                  AND user_id = $2
                  AND team_role::text IN ('admin', 'owner')
            )
            "#,
        )
        .bind(app.team_id)
        .bind(reviewer_user_id.as_ref())
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
        if !is_admin {
            return Err(TeamJoinApplicationError::Forbidden(
                "only team admins or owners may reject applications".to_owned(),
            ));
        }
        if app.status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(app.status));
        }

        let reviewer_account_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT account_id FROM account_user_links WHERE user_profile_id = $1 LIMIT 1",
        )
        .bind(reviewer_user_id.as_ref())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let updated_row = sqlx::query(
            r#"
            UPDATE team_join_applications
            SET status = 'rejected',
                reviewed_by = $2,
                reviewed_at = NOW()
            WHERE id = $1 AND status = 'pending'
            RETURNING id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            "#,
        )
        .bind(application_id)
        .bind(reviewer_account_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        tx.commit()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        decode_application_row(&updated_row)
    }

    /// Transactionally withdraws a pending application owned by the caller.
    #[allow(
        clippy::disallowed_methods,
        reason = "runtime query for additive team_join_applications table"
    )]
    pub async fn withdraw_application(
        &self,
        applicant_user_id: &MacroUserIdStr<'_>,
        application_id: Uuid,
    ) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
        let account_id = Self::resolve_account_id(&self.pool, applicant_user_id)
            .await?
            .ok_or_else(|| {
                TeamJoinApplicationError::Forbidden(
                    "caller has no linked immutable account".to_owned(),
                )
            })?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        let app_row = sqlx::query(
            r#"
            SELECT id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            FROM team_join_applications
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?
        .ok_or(TeamJoinApplicationError::ApplicationNotFound)?;

        let app = decode_application_row(&app_row)?;
        if app.account_id != account_id {
            return Err(TeamJoinApplicationError::Forbidden(
                "only the applicant may withdraw their application".to_owned(),
            ));
        }
        if app.status != TeamJoinApplicationStatus::Pending {
            return Err(TeamJoinApplicationError::NotPending(app.status));
        }

        let updated_row = sqlx::query(
            r#"
            UPDATE team_join_applications
            SET status = 'withdrawn',
                reviewed_at = NOW()
            WHERE id = $1 AND status = 'pending'
            RETURNING id, team_id, account_id, status, note, reviewed_by, reviewed_at, created_at
            "#,
        )
        .bind(application_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        tx.commit()
            .await
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;

        decode_application_row(&updated_row)
    }
}

fn decode_application_row(
    row: &sqlx::postgres::PgRow,
) -> Result<TeamJoinApplication, TeamJoinApplicationError> {
    let status_str: String = row
        .try_get("status")
        .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?;
    let status = TeamJoinApplicationStatus::parse(&status_str).ok_or_else(|| {
        TeamJoinApplicationError::Storage(anyhow::anyhow!(
            "unknown team_join_applications status: {status_str}"
        ))
    })?;
    Ok(TeamJoinApplication {
        id: row
            .try_get("id")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        team_id: row
            .try_get("team_id")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        account_id: row
            .try_get("account_id")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        status,
        note: row
            .try_get("note")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        reviewed_by: row
            .try_get("reviewed_by")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        reviewed_at: row
            .try_get("reviewed_at")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| TeamJoinApplicationError::Storage(e.into()))?,
    })
}
