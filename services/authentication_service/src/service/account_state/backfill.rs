//! Repeatable, paginated, resumable identity backfill into the account-state
//! contract.
//!
//! The pass walks every `"User"` profile in id order. Humans get an immutable
//! account linked by profile id; agents get their own immutable account linked
//! to a resolved payer account. Ambiguous or unresolved identities are recorded
//! as findings and never guessed by email or display name. Existing
//! active/pending accounts missing a Passkey or required provisioning are
//! classified into persisted activation checkpoints without changing status.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{AccountKind, AccountStateError, ensure_contract_in_tx};

pub const BACKFILL_PAGE_SIZE_DEFAULT: i64 = 200;
pub const BACKFILL_PAGE_SIZE_MAX: i64 = 1000;

/// Whether the pass only reports planned work or applies it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackfillMode {
    DryRun,
    Apply,
}

impl BackfillMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry_run",
            Self::Apply => "apply",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "dry_run" => Some(Self::DryRun),
            "apply" => Some(Self::Apply),
            _ => None,
        }
    }
}

/// Options for one backfill invocation.
#[derive(Clone, Debug)]
pub struct BackfillOptions {
    pub mode: BackfillMode,
    pub page_size: i64,
    pub resume_run_id: Option<Uuid>,
}

impl BackfillOptions {
    pub fn apply() -> Self {
        Self {
            mode: BackfillMode::Apply,
            page_size: BACKFILL_PAGE_SIZE_DEFAULT,
            resume_run_id: None,
        }
    }

    pub fn dry_run() -> Self {
        Self {
            mode: BackfillMode::DryRun,
            page_size: BACKFILL_PAGE_SIZE_DEFAULT,
            resume_run_id: None,
        }
    }
}

/// Operator-visible summary of a backfill run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillReport {
    pub run_id: Uuid,
    pub mode: BackfillMode,
    pub status: String,
    pub scanned: i64,
    pub linked: i64,
    pub created_accounts: i64,
    pub agent_accounts: i64,
    pub classified: i64,
    pub unresolved: i64,
}

struct ProfileRow {
    id: String,
    is_agent: bool,
    rox_user_id: Option<Uuid>,
}

#[derive(Default)]
struct ProfileDelta {
    linked: i64,
    created_accounts: i64,
    agent_accounts: i64,
    classified: i64,
    unresolved: i64,
}

/// Reads the startup backfill mode from the environment. `off` or an absent
/// value disables the one-shot entry.
pub fn options_from_env() -> Result<Option<BackfillOptions>, AccountStateError> {
    let mode_raw = std::env::var("ROX_ACCOUNT_STATE_BACKFILL_MODE")
        .ok()
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if mode_raw.is_empty() || mode_raw == "off" {
        return Ok(None);
    }
    let mode = BackfillMode::parse(&mode_raw).ok_or_else(|| {
        AccountStateError::Invalid(format!(
            "unrecognized ROX_ACCOUNT_STATE_BACKFILL_MODE: {mode_raw}"
        ))
    })?;
    let resume_run_id = match std::env::var("ROX_ACCOUNT_STATE_BACKFILL_RUN_ID")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(Uuid::parse_str(&raw).map_err(|_| {
            AccountStateError::Invalid("ROX_ACCOUNT_STATE_BACKFILL_RUN_ID is not a UUID".to_owned())
        })?),
        None => None,
    };
    let page_size = match std::env::var("ROX_ACCOUNT_STATE_BACKFILL_PAGE_SIZE")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    {
        Some(raw) => raw.parse::<i64>().map_err(|_| {
            AccountStateError::Invalid(
                "ROX_ACCOUNT_STATE_BACKFILL_PAGE_SIZE is not an integer".to_owned(),
            )
        })?,
        None => BACKFILL_PAGE_SIZE_DEFAULT,
    };
    Ok(Some(BackfillOptions {
        mode,
        page_size,
        resume_run_id,
    }))
}

/// Spawns the one-shot startup backfill when the environment enables it.
/// Pair the returned handle with [`CancellationToken`] shutdown if the caller
/// needs cancellation; completing the pass is the normal outcome.
pub fn spawn_startup_backfill(
    db: PgPool,
    shutdown: CancellationToken,
) -> Option<tokio::task::JoinHandle<()>> {
    let options = match options_from_env() {
        Ok(Some(options)) => options,
        Ok(None) => return None,
        Err(error) => {
            tracing::error!(%error, "account-state backfill configuration is invalid");
            return None;
        }
    };
    Some(tokio::spawn(async move {
        let result = tokio::select! {
            () = shutdown.cancelled() => {
                tracing::info!("account-state backfill cancelled before completion");
                return;
            }
            result = run_backfill(&db, options) => result,
        };
        match result {
            Ok(report) => tracing::info!(
                run_id = %report.run_id,
                mode = report.mode.as_str(),
                scanned = report.scanned,
                linked = report.linked,
                created_accounts = report.created_accounts,
                agent_accounts = report.agent_accounts,
                classified = report.classified,
                unresolved = report.unresolved,
                "account-state backfill completed"
            ),
            Err(error) => tracing::error!(%error, "account-state backfill failed"),
        }
    }))
}

/// Runs (or resumes) one backfill pass.
pub async fn run_backfill(
    db: &PgPool,
    options: BackfillOptions,
) -> Result<BackfillReport, AccountStateError> {
    if !(1..=BACKFILL_PAGE_SIZE_MAX).contains(&options.page_size) {
        return Err(AccountStateError::Invalid(format!(
            "backfill page size must be between 1 and {BACKFILL_PAGE_SIZE_MAX}"
        )));
    }

    let (run_id, mode) = match options.resume_run_id {
        Some(run_id) => {
            let row = sqlx::query(
                r#"
                SELECT mode, status
                FROM account_state_backfill_runs
                WHERE id = $1
                "#,
            )
            .bind(run_id)
            .fetch_optional(db)
            .await?
            .ok_or_else(|| AccountStateError::Invalid("backfill run not found".to_owned()))?;
            let stored_mode: String = row.try_get("mode")?;
            let mode = BackfillMode::parse(&stored_mode).ok_or_else(|| {
                AccountStateError::Invalid("unrecognized stored backfill mode".to_owned())
            })?;
            if mode != options.mode {
                return Err(AccountStateError::Invalid(
                    "resumed backfill mode does not match the stored run".to_owned(),
                ));
            }
            let status: String = row.try_get("status")?;
            if status == "completed" {
                return Err(AccountStateError::Invalid(
                    "completed backfill run cannot be resumed".to_owned(),
                ));
            }
            sqlx::query(
                r#"
                UPDATE account_state_backfill_runs
                SET status = 'running', error = NULL, updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(run_id)
            .execute(db)
            .await?;
            (run_id, mode)
        }
        None => {
            let run_id = Uuid::now_v7();
            sqlx::query(
                r#"
                INSERT INTO account_state_backfill_runs (id, mode, status)
                VALUES ($1, $2, 'running')
                "#,
            )
            .bind(run_id)
            .bind(options.mode.as_str())
            .execute(db)
            .await?;
            (run_id, options.mode)
        }
    };

    let result = run_backfill_loop(db, run_id, mode, options.page_size).await;
    match result {
        Ok(()) => {
            sqlx::query(
                r#"
                UPDATE account_state_backfill_runs
                SET status = 'completed', completed_at = NOW(), updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(run_id)
            .execute(db)
            .await?;
            load_report(db, run_id).await
        }
        Err(error) => {
            let _ = sqlx::query(
                r#"
                UPDATE account_state_backfill_runs
                SET status = 'failed', error = $2, updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(run_id)
            .bind(error.to_string())
            .execute(db)
            .await;
            Err(error)
        }
    }
}

async fn run_backfill_loop(
    db: &PgPool,
    run_id: Uuid,
    mode: BackfillMode,
    page_size: i64,
) -> Result<(), AccountStateError> {
    let cursor_row = sqlx::query("SELECT cursor FROM account_state_backfill_runs WHERE id = $1")
        .bind(run_id)
        .fetch_one(db)
        .await?;
    let mut cursor: Option<String> = cursor_row.try_get("cursor")?;

    loop {
        let rows = sqlx::query(
            r#"
            SELECT u.id, u."isAgent" AS is_agent, u.rox_user_id
            FROM "User" u
            WHERE ($1::text IS NULL OR u.id > $1)
            ORDER BY u.id ASC
            LIMIT $2
            "#,
        )
        .bind(cursor.as_deref())
        .bind(page_size)
        .fetch_all(db)
        .await?;

        if rows.is_empty() {
            break;
        }

        for row in rows {
            let profile = ProfileRow {
                id: row.try_get("id")?,
                is_agent: row.try_get("is_agent")?,
                rox_user_id: row.try_get("rox_user_id")?,
            };
            let mut tx = db.begin().await?;
            let delta = process_profile(&mut *tx, run_id, &profile, mode).await?;
            sqlx::query(
                r#"
                UPDATE account_state_backfill_runs
                SET cursor = $2,
                    scanned_count = scanned_count + 1,
                    linked_count = linked_count + $3,
                    created_account_count = created_account_count + $4,
                    agent_account_count = agent_account_count + $5,
                    classified_count = classified_count + $6,
                    unresolved_count = unresolved_count + $7,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(run_id)
            .bind(&profile.id)
            .bind(delta.linked)
            .bind(delta.created_accounts)
            .bind(delta.agent_accounts)
            .bind(delta.classified)
            .bind(delta.unresolved)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            cursor = Some(profile.id);
        }
    }

    Ok(())
}

async fn process_profile(
    conn: &mut PgConnection,
    run_id: Uuid,
    profile: &ProfileRow,
    mode: BackfillMode,
) -> Result<ProfileDelta, AccountStateError> {
    let mut delta = ProfileDelta::default();
    let linked_accounts = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT DISTINCT account_id
        FROM account_user_links
        WHERE user_profile_id = $1
           OR ($2::uuid IS NOT NULL AND rox_user_id = $2)
        ORDER BY account_id
        "#,
    )
    .bind(&profile.id)
    .bind(profile.rox_user_id)
    .fetch_all(&mut *conn)
    .await?;

    if linked_accounts.len() > 1 {
        record_finding(
            conn,
            run_id,
            "profile",
            &profile.id,
            "ambiguous_account_link",
            json!({ "account_ids": linked_accounts }),
        )
        .await?;
        delta.unresolved = 1;
        return Ok(delta);
    }

    if let [account_id] = linked_accounts.as_slice() {
        let account_id = *account_id;
        delta.linked = 1;
        if mode == BackfillMode::Apply {
            ensure_contract_in_tx(
                conn,
                account_id,
                if profile.is_agent {
                    AccountKind::Agent
                } else {
                    AccountKind::Human
                },
            )
            .await?;
        }
        if profile.is_agent {
            let payer = resolve_agent_payer(conn, &profile.id).await?;
            match payer {
                Some((payer_account_id, team_id)) => {
                    if mode == BackfillMode::Apply {
                        sqlx::query(
                            r#"
                            INSERT INTO account_payer_links (account_id, payer_account_id, team_id)
                            VALUES ($1, $2, $3)
                            ON CONFLICT (account_id) DO NOTHING
                            "#,
                        )
                        .bind(account_id)
                        .bind(payer_account_id)
                        .bind(team_id)
                        .execute(&mut *conn)
                        .await?;
                    }
                }
                None => {
                    record_finding(
                        conn,
                        run_id,
                        "agent",
                        &profile.id,
                        "unresolved_agent_payer",
                        json!({ "account_id": account_id }),
                    )
                    .await?;
                    delta.unresolved += 1;
                }
            }
        }
        if classify_existing_account(conn, run_id, account_id, profile.is_agent, mode).await? {
            delta.classified = 1;
        }
        return Ok(delta);
    }

    if profile.is_agent {
        let Some((payer_account_id, team_id)) = resolve_agent_payer(conn, &profile.id).await?
        else {
            record_finding(
                conn,
                run_id,
                "agent",
                &profile.id,
                "unresolved_agent_payer",
                json!({ "rox_user_id": profile.rox_user_id }),
            )
            .await?;
            delta.unresolved = 1;
            return Ok(delta);
        };

        let payer_status: String = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
            .bind(payer_account_id)
            .fetch_one(&mut *conn)
            .await?;

        if mode == BackfillMode::DryRun {
            delta.created_accounts = 1;
            delta.agent_accounts = 1;
            delta.linked = 1;
            delta.classified = 1;
            record_finding(
                conn,
                run_id,
                "agent",
                &profile.id,
                "would_create_agent_account",
                json!({
                    "payer_account_id": payer_account_id,
                    "team_id": team_id,
                    "status": payer_status
                }),
            )
            .await?;
            return Ok(delta);
        }

        let account_id = Uuid::now_v7();
        let activated = payer_status == "active";
        sqlx::query(
            r#"
            INSERT INTO accounts (id, status, plan_tier, activated_at)
            VALUES ($1, $2, 'rox_pilot', CASE WHEN $3 THEN NOW() ELSE NULL END)
            "#,
        )
        .bind(account_id)
        .bind(&payer_status)
        .bind(activated)
        .execute(&mut *conn)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
            VALUES (
                $1,
                CASE
                    WHEN $2::uuid IS NULL THEN NULL
                    WHEN EXISTS (SELECT 1 FROM account_user_links WHERE rox_user_id = $2)
                    THEN NULL
                    ELSE $2
                END,
                $3,
                TRUE
            )
            ON CONFLICT (account_id, user_profile_id) DO NOTHING
            "#,
        )
        .bind(account_id)
        .bind(profile.rox_user_id)
        .bind(&profile.id)
        .execute(&mut *conn)
        .await?;
        ensure_contract_in_tx(conn, account_id, AccountKind::Agent).await?;
        sqlx::query(
            r#"
            INSERT INTO account_payer_links (account_id, payer_account_id, team_id)
            VALUES ($1, $2, $3)
            ON CONFLICT (account_id) DO NOTHING
            "#,
        )
        .bind(account_id)
        .bind(payer_account_id)
        .bind(team_id)
        .execute(&mut *conn)
        .await?;

        delta.created_accounts = 1;
        delta.agent_accounts = 1;
        delta.linked = 1;
        if classify_existing_account(conn, run_id, account_id, true, mode).await? {
            delta.classified = 1;
        }
        return Ok(delta);
    }

    // Human profile with no account link yet.
    if mode == BackfillMode::DryRun {
        delta.created_accounts = 1;
        delta.linked = 1;
        delta.classified = 1;
        record_finding(
            conn,
            run_id,
            "profile",
            &profile.id,
            "would_create_human_account",
            json!({ "rox_user_id": profile.rox_user_id }),
        )
        .await?;
        return Ok(delta);
    }

    let account_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO accounts (id, status, plan_tier)
        VALUES ($1, 'pending', 'rox_pilot')
        "#,
    )
    .bind(account_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary)
        VALUES (
            $1,
            CASE
                WHEN $2::uuid IS NULL THEN NULL
                WHEN EXISTS (SELECT 1 FROM account_user_links WHERE rox_user_id = $2)
                THEN NULL
                ELSE $2
            END,
            $3,
            TRUE
        )
        ON CONFLICT (account_id, user_profile_id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .bind(profile.rox_user_id)
    .bind(&profile.id)
    .execute(&mut *conn)
    .await?;
    ensure_contract_in_tx(conn, account_id, AccountKind::Human).await?;
    delta.created_accounts = 1;
    delta.linked = 1;
    if classify_existing_account(conn, run_id, account_id, false, mode).await? {
        delta.classified = 1;
    }
    Ok(delta)
}

async fn resolve_agent_payer(
    conn: &mut PgConnection,
    profile_id: &str,
) -> Result<Option<(Uuid, Option<Uuid>)>, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT ta.team_id, ta.created_by, t.owner_id
        FROM team_agents ta
        LEFT JOIN team t ON t.id = ta.team_id
        WHERE ta.user_id = $1
        "#,
    )
    .bind(profile_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let team_id: Uuid = row.try_get("team_id")?;
    let created_by: Option<String> = row.try_get("created_by")?;
    let owner_id: Option<String> = row.try_get("owner_id")?;

    let mut candidates = Vec::new();
    if let Some(created_by) = created_by {
        candidates.push(created_by);
    }
    if let Some(owner_id) = owner_id
        && !candidates.iter().any(|candidate| candidate == &owner_id)
    {
        candidates.push(owner_id);
    }

    for candidate in candidates {
        let accounts = sqlx::query_scalar::<_, Uuid>(
            r#"
            SELECT DISTINCT account_id
            FROM account_user_links
            WHERE user_profile_id = $1
            ORDER BY account_id
            "#,
        )
        .bind(&candidate)
        .fetch_all(&mut *conn)
        .await?;
        match accounts.as_slice() {
            [payer_account_id] => return Ok(Some((*payer_account_id, Some(team_id)))),
            [] => continue,
            _ => return Ok(None),
        }
    }
    Ok(None)
}

async fn classify_existing_account(
    conn: &mut PgConnection,
    run_id: Uuid,
    account_id: Uuid,
    is_agent: bool,
    mode: BackfillMode,
) -> Result<bool, AccountStateError> {
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
        .bind(account_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(status) = status else {
        return Ok(false);
    };
    if !matches!(status.as_str(), "pending" | "active") {
        return Ok(false);
    }

    let mut findings = Vec::new();

    if !is_agent {
        let passkey_count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)::bigint
            FROM webauthn_credentials
            WHERE account_id = $1
              AND revoked_at IS NULL
            "#,
        )
        .bind(account_id)
        .fetch_one(&mut *conn)
        .await?;
        if passkey_count == 0 {
            findings.push("missing_passkey");
        }
    }

    let missing_provisioning = sqlx::query(
        r#"
        SELECT d.resource_kind, d.slot
        FROM account_desired_resources d
        WHERE d.account_id = $1
          AND d.required
          AND NOT EXISTS (
              SELECT 1
              FROM provisioning_operations op
              WHERE op.owner_kind = 'account'
                AND op.owner_id = $1
                AND op.resource_kind = d.resource_kind
                AND op.slot = d.slot
          )
        ORDER BY d.resource_kind, d.slot
        "#,
    )
    .bind(account_id)
    .fetch_all(&mut *conn)
    .await?;
    let missing_resources: Vec<Value> = missing_provisioning
        .into_iter()
        .map(|row| {
            Ok::<_, sqlx::Error>(json!({
                "resource_kind": row.try_get::<String, _>("resource_kind")?,
                "slot": row.try_get::<String, _>("slot")?,
            }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !missing_resources.is_empty() {
        findings.push("missing_provisioning");
    }

    if findings.is_empty() {
        return Ok(false);
    }

    for finding in &findings {
        record_finding(
            conn,
            run_id,
            if is_agent { "agent" } else { "profile" },
            &account_id.to_string(),
            finding,
            json!({
                "account_id": account_id,
                "status": status,
                "missing_resources": missing_resources,
            }),
        )
        .await?;
    }

    if mode == BackfillMode::Apply {
        if findings.contains(&"missing_passkey") {
            upsert_checkpoint(
                conn,
                account_id,
                "passkey",
                "passkey enrollment is required before activation completes",
                "enroll a passkey to finish activation",
            )
            .await?;
        } else if findings.contains(&"missing_provisioning") {
            upsert_checkpoint(
                conn,
                account_id,
                "provisioning",
                "required account resources have not been provisioned",
                "retry provisioning or complete activation",
            )
            .await?;
        }
    }

    Ok(true)
}

async fn upsert_checkpoint(
    conn: &mut PgConnection,
    account_id: Uuid,
    step: &str,
    reason: &str,
    next_action: &str,
) -> Result<(), AccountStateError> {
    sqlx::query(
        r#"
        INSERT INTO account_activation_checkpoints (
            account_id, state, step, reason, next_action, source
        )
        VALUES ($1, 'required', $2, $3, $4, 'identity_backfill')
        ON CONFLICT (account_id) DO NOTHING
        "#,
    )
    .bind(account_id)
    .bind(step)
    .bind(reason)
    .bind(next_action)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn record_finding(
    conn: &mut PgConnection,
    run_id: Uuid,
    subject_kind: &str,
    subject_id: &str,
    finding: &str,
    detail: Value,
) -> Result<(), AccountStateError> {
    sqlx::query(
        r#"
        INSERT INTO account_state_backfill_findings (
            run_id, subject_kind, subject_id, finding, detail
        )
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(run_id)
    .bind(subject_kind)
    .bind(subject_id)
    .bind(finding)
    .bind(detail)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn load_report(db: &PgPool, run_id: Uuid) -> Result<BackfillReport, AccountStateError> {
    let row = sqlx::query(
        r#"
        SELECT mode, status, scanned_count, linked_count, created_account_count,
               agent_account_count, classified_count, unresolved_count
        FROM account_state_backfill_runs
        WHERE id = $1
        "#,
    )
    .bind(run_id)
    .fetch_one(db)
    .await?;
    let mode_raw: String = row.try_get("mode")?;
    let mode = BackfillMode::parse(&mode_raw).ok_or_else(|| {
        AccountStateError::Invalid("unrecognized stored backfill mode".to_owned())
    })?;
    Ok(BackfillReport {
        run_id,
        mode,
        status: row.try_get("status")?,
        scanned: row.try_get("scanned_count")?,
        linked: row.try_get("linked_count")?,
        created_accounts: row.try_get("created_account_count")?,
        agent_accounts: row.try_get("agent_account_count")?,
        classified: row.try_get("classified_count")?,
        unresolved: row.try_get("unresolved_count")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn insert_rox_user(conn: &mut PgConnection, email: &str) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO rox_user (id, username, stripe_customer_id, email, has_trialed)
            VALUES ($1, $2, $3, $4, FALSE)
            "#,
        )
        .bind(id)
        .bind(email)
        .bind(format!("cus_{}", &id.simple().to_string()[..12]))
        .bind(email)
        .execute(&mut *conn)
        .await
        .unwrap();
        id
    }

    async fn insert_profile(
        conn: &mut PgConnection,
        email: &str,
        rox_user_id: Option<Uuid>,
        is_agent: bool,
    ) -> String {
        let id = format!("macro|{email}");
        sqlx::query(
            r#"
            INSERT INTO "User" (id, email, rox_user_id, "isAgent")
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(&id)
        .bind(email)
        .bind(rox_user_id)
        .bind(is_agent)
        .execute(&mut *conn)
        .await
        .unwrap();
        id
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn human_profile_gets_one_account_and_rerun_is_idempotent(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let rox_user_id = insert_rox_user(&mut conn, "human@example.test").await;
        let profile_id =
            insert_profile(&mut conn, "human@example.test", Some(rox_user_id), false).await;
        drop(conn);

        let first = run_backfill(&pool, BackfillOptions::apply()).await.unwrap();
        assert_eq!(first.created_accounts, 1);
        assert_eq!(first.linked, 1);
        assert_eq!(first.unresolved, 0);

        let account_id: Uuid = sqlx::query_scalar(
            "SELECT account_id FROM account_user_links WHERE user_profile_id = $1",
        )
        .bind(&profile_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let account_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM account_user_links WHERE user_profile_id = $1",
        )
        .bind(&profile_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(account_count, 1);
        let desired_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM account_desired_resources WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(desired_count, 6);

        let second = run_backfill(&pool, BackfillOptions::apply()).await.unwrap();
        assert_eq!(second.created_accounts, 0);
        assert_eq!(second.linked, 1);
        let total_accounts: i64 = sqlx::query_scalar("SELECT COUNT(*)::bigint FROM accounts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(total_accounts, 1);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn agent_gets_account_linked_to_payer(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let owner_rox = insert_rox_user(&mut conn, "owner@example.test").await;
        let owner_profile =
            insert_profile(&mut conn, "owner@example.test", Some(owner_rox), false).await;
        let owner_account = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier, activated_at) VALUES ($1, 'active', 'rox_pilot', NOW())",
        )
        .bind(owner_account)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(owner_account)
        .bind(owner_rox)
        .bind(&owner_profile)
        .execute(&mut *conn)
        .await
        .unwrap();

        let agent_rox = insert_rox_user(&mut conn, "agent@agents.macro.invalid").await;
        let agent_profile = insert_profile(
            &mut conn,
            "agent@agents.macro.invalid",
            Some(agent_rox),
            true,
        )
        .await;
        let team_id = Uuid::now_v7();
        sqlx::query("INSERT INTO team (id, name, owner_id) VALUES ($1, 'Team', $2)")
            .bind(team_id)
            .bind(&owner_profile)
            .execute(&mut *conn)
            .await
            .unwrap();
        sqlx::query(
            r#"
            INSERT INTO team_agents (user_id, team_id, created_by, persona_seed)
            VALUES ($1, $2, $3, '{}'::jsonb)
            "#,
        )
        .bind(&agent_profile)
        .bind(team_id)
        .bind(&owner_profile)
        .execute(&mut *conn)
        .await
        .unwrap();
        drop(conn);

        let report = run_backfill(&pool, BackfillOptions::apply()).await.unwrap();
        assert_eq!(report.agent_accounts, 1);
        assert_eq!(report.unresolved, 0);

        let agent_account: Uuid = sqlx::query_scalar(
            "SELECT account_id FROM account_user_links WHERE user_profile_id = $1",
        )
        .bind(&agent_profile)
        .fetch_one(&pool)
        .await
        .unwrap();
        let payer: Uuid = sqlx::query_scalar(
            "SELECT payer_account_id FROM account_payer_links WHERE account_id = $1",
        )
        .bind(agent_account)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(payer, owner_account);
        let status: String = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
            .bind(agent_account)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "active");
        let kinds: Vec<String> = sqlx::query_scalar(
            "SELECT resource_kind FROM account_desired_resources WHERE account_id = $1 ORDER BY resource_kind",
        )
        .bind(agent_account)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(kinds, vec!["application_key", "inference_key", "quota"]);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn ambiguous_identity_is_reported_not_guessed(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let rox_a = insert_rox_user(&mut conn, "a@example.test").await;
        let rox_b = insert_rox_user(&mut conn, "b@example.test").await;
        let profile = insert_profile(&mut conn, "chosen@example.test", Some(rox_a), false).await;
        let account_a = Uuid::now_v7();
        let account_b = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_a)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_b)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, 'macro|other@example.test', TRUE)",
        )
        .bind(account_a)
        .bind(rox_a)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(account_b)
        .bind(rox_b)
        .bind(&profile)
        .execute(&mut *conn)
        .await
        .unwrap();
        drop(conn);

        let report = run_backfill(&pool, BackfillOptions::apply()).await.unwrap();
        assert_eq!(report.unresolved, 1);
        let finding: String = sqlx::query_scalar(
            "SELECT finding FROM account_state_backfill_findings WHERE subject_id = $1 LIMIT 1",
        )
        .bind(&profile)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(finding, "ambiguous_account_link");
        let links: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM account_user_links WHERE user_profile_id = $1",
        )
        .bind(&profile)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(links, 1);
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn existing_account_without_passkey_or_provisioning_is_classified(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let rox_id = insert_rox_user(&mut conn, "sso@example.test").await;
        let profile_id = insert_profile(&mut conn, "sso@example.test", Some(rox_id), false).await;
        let account_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO accounts (id, status, plan_tier) VALUES ($1, 'pending', 'rox_pilot')",
        )
        .bind(account_id)
        .execute(&mut *conn)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO account_user_links (account_id, rox_user_id, user_profile_id, is_primary) VALUES ($1, $2, $3, TRUE)",
        )
        .bind(account_id)
        .bind(rox_id)
        .bind(&profile_id)
        .execute(&mut *conn)
        .await
        .unwrap();
        drop(conn);

        let report = run_backfill(&pool, BackfillOptions::apply()).await.unwrap();
        assert_eq!(report.classified, 1);

        let (state, step): (String, String) = sqlx::query_as(
            "SELECT state, step FROM account_activation_checkpoints WHERE account_id = $1",
        )
        .bind(account_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(state, "required");
        assert_eq!(step, "passkey");
        let status: String = sqlx::query_scalar("SELECT status FROM accounts WHERE id = $1")
            .bind(account_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "pending");
        let findings: Vec<String> = sqlx::query_scalar(
            "SELECT finding FROM account_state_backfill_findings WHERE subject_id = $1 ORDER BY finding",
        )
        .bind(account_id.to_string())
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(findings.contains(&"missing_passkey".to_owned()));
        assert!(findings.contains(&"missing_provisioning".to_owned()));
    }

    #[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
    async fn interrupted_run_resumes_from_cursor(pool: PgPool) {
        let mut conn = pool.acquire().await.unwrap();
        let rox_a = insert_rox_user(&mut conn, "a2@example.test").await;
        let rox_b = insert_rox_user(&mut conn, "b2@example.test").await;
        let profile_a = insert_profile(&mut conn, "a2@example.test", Some(rox_a), false).await;
        insert_profile(&mut conn, "b2@example.test", Some(rox_b), false).await;
        let run_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO account_state_backfill_runs (
                id, mode, status, cursor, scanned_count, linked_count
            )
            VALUES ($1, 'apply', 'running', $2, 1, 0)
            "#,
        )
        .bind(run_id)
        .bind(&profile_a)
        .execute(&mut *conn)
        .await
        .unwrap();
        drop(conn);

        let report = run_backfill(
            &pool,
            BackfillOptions {
                mode: BackfillMode::Apply,
                page_size: 10,
                resume_run_id: Some(run_id),
            },
        )
        .await
        .unwrap();
        assert_eq!(report.status, "completed");
        assert_eq!(report.scanned, 2);
        assert_eq!(report.created_accounts, 1);
    }
}
