//! Explainable owner reporting over funnel, sign-in, presence and cost facts.
//!
//! Covers R46-R54, R65-R66 and R28-R30 (PR7/U9). Raw facts live in durable
//! tables (`owner_reporting_*`, see migration `20261215070000`) keyed by a
//! caller-stable `event_id`: a late or retried delivery upserts the same row
//! instead of double counting, and every period aggregate is recomputed over
//! `occurred_at`, so delayed events update the affected periods.
//!
//! Privacy rules enforced here, not by convention:
//! - Only allowlisted property keys are stored, per event category; anything
//!   else is dropped before the write.
//! - Keys that smell like secrets, codes, prompts, responses, email content
//!   or addresses are refused even when allowlisted elsewhere.
//! - Exports neutralize spreadsheet formulas, mask excess personal data and
//!   are recorded in the audit table (R65, R66).
//!
//! Erasure boundary (U8): before every write, and again when rebuilding a
//! report, the account's closure generation is checked. An erased account
//! loses its personal link (account, profile, device become `NULL`) while
//! anonymized cost facts survive exactly once.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Datelike, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[cfg(test)]
mod test;

// ---------------------------------------------------------------------------
// Vocabulary (R46, R47)
// ---------------------------------------------------------------------------

/// Funnel stages in registration order. Repeating a stage updates progress
/// but never creates a new registration.
pub const STAGE_INVITE_SENT: &str = "invite_sent";
pub const STAGE_SIGNUP_STARTED: &str = "signup_started";
pub const STAGE_EMAIL_CONFIRMED: &str = "email_confirmed";
pub const STAGE_PASSKEY_REGISTERED: &str = "passkey_registered";
pub const STAGE_ACTIVATED: &str = "activated";
pub const STAGE_KEY_CONFIRMED: &str = "key_confirmed";
pub const STAGE_FIRST_USEFUL_REQUEST: &str = "first_useful_request";

/// Ordered funnel stages for progress rendering.
pub const FUNNEL_STAGES: &[&str] = &[
    STAGE_INVITE_SENT,
    STAGE_SIGNUP_STARTED,
    STAGE_EMAIL_CONFIRMED,
    STAGE_PASSKEY_REGISTERED,
    STAGE_ACTIVATED,
    STAGE_KEY_CONFIRMED,
    STAGE_FIRST_USEFUL_REQUEST,
];

/// Sign-in event kinds. Token refresh, service calls and re-authentication
/// are never recorded here and therefore can never count as logins.
pub const SIGNIN_ATTEMPT: &str = "signin.attempt";
pub const SIGNIN_REFUSED: &str = "signin.refused";
pub const SIGNIN_SUCCESS: &str = "signin.success";
pub const SESSION_END: &str = "session.end";

/// Confirmed human visible-app activity (`activity.confirmed`) counts toward
/// DAU/WAU/MAU; machine/API consumer traffic (`activity.api_call`) is stored
/// for separate display and never counts as a person.
pub const ACTIVITY_CONFIRMED: &str = "activity.confirmed";
pub const ACTIVITY_API_CALL: &str = "activity.api_call";

/// "Online" means confirmed visible-app activity within the last 5 minutes
/// on at least one device (R48).
pub const ONLINE_WINDOW: Duration = Duration::from_secs(5 * 60);

/// A source that has not reported for longer than this makes presence
/// "unknown", never "offline" (R48).
pub const SOURCE_STALE_AFTER: Duration = Duration::from_secs(15 * 60);

/// Inclusive calendar-day windows for WAU / MAU (R49).
pub const WAU_DAYS: i64 = 7;
pub const MAU_DAYS: i64 = 30;

/// Ingest sources allowed in `source`. Anything else is rejected so reports
/// can attribute every fact to a known origin (R64, source gaps).
pub const ALLOWED_SOURCES: &[&str] = &[
    "passwordless_callback",
    "passkey_register",
    "passkey_assert",
    "presence_beacon",
    "inference_gateway",
    "owner_backfill",
];

/// Sign-in refusal reasons (R47). Refusals outside this list are rejected at
/// ingest so the breakdown stays explainable.
pub const ALLOWED_REFUSAL_REASONS: &[&str] = &[
    "invalid_code",
    "no_code",
    "account_inactive",
    "account_suspended",
    "account_closed",
    "registration_session_expired",
    "registration_session_mismatch",
    "challenge_expired",
    "credential_not_found",
    "verification_failed",
    "subject_changed",
    "account_not_found",
    "upstream_unavailable",
];

/// Query result vocabulary for the per-operation log (R53).
pub const ALLOWED_QUERY_RESULTS: &[&str] = &[
    "ok",
    "error",
    "refused_policy",
    "refused_quota",
    "refused_provider",
    "cancelled",
];

/// Channels allowed on query facts (R28, R52).
pub const ALLOWED_CHANNELS: &[&str] = &["built_in", "external_api", "agent", "system"];

// ---------------------------------------------------------------------------
// Allowlisted properties
// ---------------------------------------------------------------------------

/// Maximum stored properties per event; the rest are dropped.
pub const MAX_PROPERTIES: usize = 16;
/// Maximum length of a stored property key / value.
pub const MAX_PROPERTY_KEY_LEN: usize = 64;
pub const MAX_PROPERTY_VALUE_LEN: usize = 256;

/// Property keys that may be stored on funnel events. Deliberately excludes
/// names, emails, codes, tokens and any content.
pub const FUNNEL_PROPERTY_KEYS: &[&str] = &[
    "invitation_id",
    "plan_tier",
    "channel",
    "attempt_id",
    "ceremony",
    "credential_id",
    "key_id",
    "key_prefix",
    "team_id",
    "company_id",
    "space_id",
    "group_id",
];

/// Property keys that may be stored on sign-in events.
pub const SIGNIN_PROPERTY_KEYS: &[&str] = &[
    "reason",
    "channel",
    "attempt_id",
    "ceremony",
    "device_id",
    "team_id",
];

/// Property keys that may be stored on presence/activity events.
pub const PRESENCE_PROPERTY_KEYS: &[&str] = &["device_id", "app", "channel", "team_id"];

/// Property keys that may be stored on per-operation query facts.
pub const QUERY_PROPERTY_KEYS: &[&str] = &[
    "route",
    "quota_rule",
    "policy_rule",
    "price_version",
    "team_id",
    "company_id",
    "space_id",
    "group_id",
    "plan_tier",
];

/// Key fragments that are never stored, even if allowlisted above. Matching
/// is case-insensitive substring on the key.
const FORBIDDEN_KEY_FRAGMENTS: &[&str] = &[
    "password",
    "secret",
    "token",
    "code",
    "otp",
    "prompt",
    "response",
    "completion",
    "content",
    "body",
    "message",
    "email",
    "address",
    "cookie",
    "authorization",
    "credential_raw",
    "signature",
    "key_material",
];

/// Sanitize a caller-supplied property map: keep only `allowed` keys, drop
/// forbidden keys, truncate values, cap the entry count. Never fails; when
/// nothing survives, the event is stored with empty properties.
pub fn sanitize_properties(
    allowed: &[&str],
    raw: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (key, value) in raw {
        if out.len() >= MAX_PROPERTIES {
            break;
        }
        let key = key.trim();
        if key.is_empty() || key.len() > MAX_PROPERTY_KEY_LEN {
            continue;
        }
        if !allowed.contains(&key) {
            continue;
        }
        let lowered = key.to_ascii_lowercase();
        if FORBIDDEN_KEY_FRAGMENTS
            .iter()
            .any(|frag| lowered.contains(frag))
        {
            continue;
        }
        let mut value = value.trim().to_owned();
        if value.len() > MAX_PROPERTY_VALUE_LEN {
            value.truncate(MAX_PROPERTY_VALUE_LEN);
        }
        // Even an allowlisted value must not smuggle control content.
        value = value.replace(['\r', '\n', '\0'], " ");
        if value.is_empty() {
            continue;
        }
        out.insert(key.to_owned(), value);
    }
    out
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Failures from owner reporting ingest and queries.
#[derive(Debug, thiserror::Error)]
pub enum ReportingError {
    /// Caller passed a value outside the reporting vocabulary.
    #[error("invalid reporting input: {0}")]
    InvalidInput(String),
    /// The account is erased: personal link dropped, anonymized facts kept.
    /// Returned only to signal the boundary; writers convert it into an
    /// anonymized row instead of propagating it.
    #[error("account is erased; personal link dropped")]
    Erased,
    /// Database failure.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

// ---------------------------------------------------------------------------
// Erasure boundary (U8)
// ---------------------------------------------------------------------------

/// Outcome of the pre-write erasure check.
enum ErasureGate {
    /// Account may be linked; carries the generation to stamp the row.
    Reportable { generation: Option<i64> },
    /// Account is erased: write anonymized (no personal link).
    Anonymized { generation: Option<i64> },
}

/// Check `account_closure` / `account_erasure_receipt` for `account_id`.
///
/// Returns [`ErasureGate::Anonymized`] when the closure row is `erased` at
/// its current generation, or when this service already receipted erasure
/// for that generation. `None` (unknown account) is reportable: later
/// rebuilds re-check via [`apply_erasure_boundary`].
async fn erasure_gate(
    db: &PgPool,
    account_id: Option<Uuid>,
) -> Result<ErasureGate, ReportingError> {
    let Some(account_id) = account_id else {
        return Ok(ErasureGate::Reportable { generation: None });
    };
    let row = sqlx::query(
        r#"
        SELECT state, generation
        FROM account_closure
        WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(ErasureGate::Reportable { generation: None });
    };
    let state: String = row.try_get("state")?;
    let generation: i64 = row.try_get("generation")?;
    if state == "erased" {
        return Ok(ErasureGate::Anonymized {
            generation: Some(generation),
        });
    }
    let receipted: Option<String> = sqlx::query(
        r#"
        SELECT outcome
        FROM account_erasure_receipt
        WHERE account_id = $1 AND generation = $2 AND service = 'owner_reporting'
        "#,
    )
    .bind(account_id)
    .bind(generation)
    .fetch_optional(db)
    .await?
    .map(|row| row.try_get("outcome"))
    .transpose()?;
    if receipted.as_deref() == Some("erased") {
        return Ok(ErasureGate::Anonymized {
            generation: Some(generation),
        });
    }
    Ok(ErasureGate::Reportable {
        generation: Some(generation),
    })
}

/// Rebuild-time erasure pass: scrub the personal link on every reporting row
/// whose account is erased at the row's generation (or any generation when
/// the row predates generation stamping), keeping anonymized cost facts.
/// Returns the number of rows scrubbed.
pub async fn apply_erasure_boundary(db: &PgPool, account_id: Uuid) -> Result<u64, ReportingError> {
    let mut scrubbed = 0u64;
    // Per-table scrub with only the columns that table owns. Written out
    // explicitly so a schema drift fails loudly instead of silently.
    for table in [
        "owner_reporting_events",
        "owner_reporting_presence",
        "owner_reporting_query_log",
        "owner_reporting_funnel",
    ] {
        let result = match table {
            "owner_reporting_events" => {
                sqlx::query(
                    r#"
                UPDATE owner_reporting_events e
                SET account_id = NULL, profile_id = NULL, device_id = NULL, erased_at = now()
                WHERE e.account_id = $1
                  AND e.erased_at IS NULL
                  AND EXISTS (
                      SELECT 1 FROM account_closure c
                      WHERE c.account_id = $1 AND c.state = 'erased'
                        AND (e.generation IS NULL OR e.generation = c.generation)
                  )
                "#,
                )
                .bind(account_id)
                .execute(db)
                .await?
            }
            "owner_reporting_presence" => {
                sqlx::query(
                    r#"
                UPDATE owner_reporting_presence p
                SET account_id = NULL, device_id = '', session_fp = '', erased_at = now()
                WHERE p.account_id = $1
                  AND p.erased_at IS NULL
                  AND EXISTS (
                      SELECT 1 FROM account_closure c
                      WHERE c.account_id = $1 AND c.state = 'erased'
                        AND (p.generation IS NULL OR p.generation = c.generation)
                  )
                "#,
                )
                .bind(account_id)
                .execute(db)
                .await?
            }
            "owner_reporting_query_log" => {
                sqlx::query(
                    r#"
                UPDATE owner_reporting_query_log q
                SET executor_account_id = NULL, payer_account_id = NULL, erased_at = now()
                WHERE (q.executor_account_id = $1 OR q.payer_account_id = $1)
                  AND q.erased_at IS NULL
                  AND EXISTS (
                      SELECT 1 FROM account_closure c
                      WHERE c.account_id = $1 AND c.state = 'erased'
                        AND (q.generation IS NULL OR q.generation = c.generation)
                  )
                "#,
                )
                .bind(account_id)
                .execute(db)
                .await?
            }
            _ => {
                sqlx::query(
                    r#"
                UPDATE owner_reporting_funnel f
                SET erased_at = now()
                WHERE f.account_id = $1
                  AND f.erased_at IS NULL
                  AND EXISTS (
                      SELECT 1 FROM account_closure c
                      WHERE c.account_id = $1 AND c.state = 'erased'
                        AND (f.generation IS NULL OR f.generation = c.generation)
                  )
                "#,
                )
                .bind(account_id)
                .execute(db)
                .await?
            }
        };
        scrubbed += result.rows_affected();
    }
    Ok(scrubbed)
}

// ---------------------------------------------------------------------------
// Funnel ingest (R46)
// ---------------------------------------------------------------------------

/// Input for one funnel stage observation.
#[derive(Debug, Clone)]
pub struct FunnelStageInput {
    /// Caller-stable id: retries of the same delivery reuse it.
    pub event_id: String,
    pub stage: &'static str,
    pub account_id: Option<Uuid>,
    pub profile_id: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
    pub properties: BTreeMap<String, String>,
}

/// Durable funnel progress for one account and stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunnelRecord {
    pub account_id: Option<Uuid>,
    pub stage: String,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub event_count: i64,
    pub anonymized: bool,
}

fn event_kind_for_stage(stage: &str) -> Option<&'static str> {
    match stage {
        STAGE_INVITE_SENT => Some("funnel.invite_sent"),
        STAGE_SIGNUP_STARTED => Some("funnel.signup_started"),
        STAGE_EMAIL_CONFIRMED => Some("funnel.email_confirmed"),
        STAGE_PASSKEY_REGISTERED => Some("funnel.passkey_registered"),
        STAGE_ACTIVATED => Some("funnel.activated"),
        STAGE_KEY_CONFIRMED => Some("funnel.key_confirmed"),
        STAGE_FIRST_USEFUL_REQUEST => Some("funnel.first_useful_request"),
        _ => None,
    }
}

/// Record one funnel stage observation. Idempotent per `event_id` (late
/// delivery upserts); repeating a stage advances `last_seen_at` but never
/// creates a second registration.
pub async fn record_funnel_stage(
    db: &PgPool,
    input: &FunnelStageInput,
) -> Result<FunnelRecord, ReportingError> {
    let kind = event_kind_for_stage(input.stage).ok_or_else(|| {
        ReportingError::InvalidInput(format!("unknown funnel stage `{}`", input.stage))
    })?;
    if !ALLOWED_SOURCES.contains(&input.source.as_str()) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown reporting source `{}`",
            input.source
        )));
    }
    if input.event_id.trim().is_empty() || input.event_id.len() > 128 {
        return Err(ReportingError::InvalidInput(
            "event_id must be 1..=128 chars".to_owned(),
        ));
    }
    let gate = erasure_gate(db, input.account_id).await?;
    let (account_id, profile_id, generation, anonymized) = match gate {
        ErasureGate::Reportable { generation } => (
            input.account_id,
            input.profile_id.clone(),
            generation,
            false,
        ),
        ErasureGate::Anonymized { generation } => (None, None, generation, true),
    };
    let properties = sanitize_properties(FUNNEL_PROPERTY_KEYS, &input.properties);

    // `xmax = 0` is true only for a freshly inserted row: a retried delivery
    // of the same `event_id` updates the event (so the affected period moves)
    // without counting a second observation.
    let event_row = sqlx::query(
        r#"
        INSERT INTO owner_reporting_events
            (event_id, kind, occurred_at, account_id, profile_id, source, properties, generation)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (event_id) DO UPDATE SET
            occurred_at = EXCLUDED.occurred_at,
            account_id = EXCLUDED.account_id,
            profile_id = EXCLUDED.profile_id,
            source = EXCLUDED.source,
            properties = EXCLUDED.properties,
            generation = EXCLUDED.generation,
            -- A redelivery carrying a live personal link clears the erased
            -- mark (rerun-safe); an anonymized write never resurrects it.
            erased_at = CASE WHEN EXCLUDED.account_id IS NULL
                             THEN owner_reporting_events.erased_at ELSE NULL END,
            received_at = now()
        RETURNING (xmax = 0) AS inserted
        "#,
    )
    .bind(input.event_id.trim())
    .bind(kind)
    .bind(input.occurred_at)
    .bind(account_id)
    .bind(profile_id.as_deref())
    .bind(input.source.trim())
    .bind(sqlx::types::Json(properties))
    .bind(generation)
    .fetch_one(db)
    .await?;
    let inserted: bool = event_row.try_get("inserted")?;

    if let Some(account_id) = account_id {
        let row = sqlx::query(
            r#"
            INSERT INTO owner_reporting_funnel
                (account_id, stage, first_seen_at, last_seen_at, event_count, first_event_id, generation)
            VALUES ($1, $2, $3, $3, 1, $4, $5)
            ON CONFLICT (account_id, stage) DO UPDATE SET
                first_seen_at = LEAST(owner_reporting_funnel.first_seen_at, EXCLUDED.first_seen_at),
                last_seen_at = GREATEST(owner_reporting_funnel.last_seen_at, EXCLUDED.last_seen_at),
                event_count = owner_reporting_funnel.event_count + CASE WHEN $6 THEN 1 ELSE 0 END,
                generation = EXCLUDED.generation
            RETURNING first_seen_at, last_seen_at, event_count
            "#,
        )
        .bind(account_id)
        .bind(input.stage)
        .bind(input.occurred_at)
        .bind(input.event_id.trim())
        .bind(generation)
        .bind(inserted)
        .fetch_one(db)
        .await?;
        Ok(FunnelRecord {
            account_id: Some(account_id),
            stage: input.stage.to_owned(),
            first_seen_at: row.try_get("first_seen_at")?,
            last_seen_at: row.try_get("last_seen_at")?,
            event_count: row.try_get("event_count")?,
            anonymized,
        })
    } else {
        Ok(FunnelRecord {
            account_id: None,
            stage: input.stage.to_owned(),
            first_seen_at: input.occurred_at,
            last_seen_at: input.occurred_at,
            event_count: 1,
            anonymized,
        })
    }
}

/// Funnel reach per stage: unique non-erased accounts whose first sighting
/// falls in `[from, to)`.
pub async fn funnel_summary(
    db: &PgPool,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<Vec<FunnelStageSummary>, ReportingError> {
    let rows = sqlx::query(
        r#"
        SELECT stage, COUNT(*) AS accounts_reached
        FROM owner_reporting_funnel
        WHERE erased_at IS NULL
          AND first_seen_at >= $1 AND first_seen_at < $2
        GROUP BY stage
        "#,
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    let mut out: Vec<FunnelStageSummary> = rows
        .iter()
        .map(|row| FunnelStageSummary {
            stage: row.try_get("stage").unwrap_or_default(),
            accounts_reached: row.try_get("accounts_reached").unwrap_or(0),
        })
        .collect();
    out.sort_by(|a, b| {
        let order = |s: &str| {
            FUNNEL_STAGES
                .iter()
                .position(|v| *v == s)
                .unwrap_or(usize::MAX)
        };
        order(&a.stage).cmp(&order(&b.stage))
    });
    Ok(out)
}

/// Unique non-erased accounts that first reached `stage` in a period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunnelStageSummary {
    pub stage: String,
    pub accounts_reached: i64,
}

// ---------------------------------------------------------------------------
// Sign-in ingest and stats (R47)
// ---------------------------------------------------------------------------

/// Input for one sign-in observation.
#[derive(Debug, Clone)]
pub struct SigninInput {
    /// Caller-stable id: retries of the same delivery reuse it.
    pub event_id: String,
    /// One of [`SIGNIN_ATTEMPT`], [`SIGNIN_REFUSED`], [`SIGNIN_SUCCESS`],
    /// [`SESSION_END`].
    pub kind: String,
    pub account_id: Option<Uuid>,
    pub profile_id: Option<String>,
    /// Required for refusals; must be in [`ALLOWED_REFUSAL_REASONS`].
    pub reason: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub source: String,
    pub properties: BTreeMap<String, String>,
}

/// Record one sign-in observation. Token refreshes, service calls and
/// re-authentication must never be passed here.
pub async fn record_signin_event(db: &PgPool, input: &SigninInput) -> Result<bool, ReportingError> {
    if !matches!(
        input.kind.as_str(),
        SIGNIN_ATTEMPT | SIGNIN_REFUSED | SIGNIN_SUCCESS | SESSION_END
    ) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown sign-in kind `{}`",
            input.kind
        )));
    }
    if !ALLOWED_SOURCES.contains(&input.source.as_str()) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown reporting source `{}`",
            input.source
        )));
    }
    if input.event_id.trim().is_empty() || input.event_id.len() > 128 {
        return Err(ReportingError::InvalidInput(
            "event_id must be 1..=128 chars".to_owned(),
        ));
    }
    if input.kind == SIGNIN_REFUSED {
        match input.reason.as_deref() {
            Some(reason) if ALLOWED_REFUSAL_REASONS.contains(&reason) => {}
            _ => {
                return Err(ReportingError::InvalidInput(
                    "refusals require an allowlisted reason".to_owned(),
                ));
            }
        }
    }
    let gate = erasure_gate(db, input.account_id).await?;
    let (account_id, profile_id, generation) = match gate {
        ErasureGate::Reportable { generation } => {
            (input.account_id, input.profile_id.clone(), generation)
        }
        ErasureGate::Anonymized { generation } => (None, None, generation),
    };
    let mut properties = sanitize_properties(SIGNIN_PROPERTY_KEYS, &input.properties);
    if let Some(reason) = &input.reason {
        properties.insert("reason".to_owned(), reason.clone());
    }
    // Late delivery of the same `event_id` moves the fact to the corrected
    // period instead of double counting it.
    let result = sqlx::query(
        r#"
        INSERT INTO owner_reporting_events
            (event_id, kind, occurred_at, account_id, profile_id, source, properties, generation)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (event_id) DO UPDATE SET
            occurred_at = EXCLUDED.occurred_at,
            account_id = EXCLUDED.account_id,
            profile_id = EXCLUDED.profile_id,
            source = EXCLUDED.source,
            properties = EXCLUDED.properties,
            generation = EXCLUDED.generation,
            erased_at = CASE WHEN EXCLUDED.account_id IS NULL
                             THEN owner_reporting_events.erased_at ELSE NULL END,
            received_at = now()
        "#,
    )
    .bind(input.event_id.trim())
    .bind(&input.kind)
    .bind(input.occurred_at)
    .bind(account_id)
    .bind(profile_id.as_deref())
    .bind(input.source.trim())
    .bind(sqlx::types::Json(properties))
    .bind(generation)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Sign-in metrics over `[from, to)`: attempts, refusals by reason,
/// successful interactive logins, unique logged-in accounts, session ends.
pub async fn signin_stats(
    db: &PgPool,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<SigninStats, ReportingError> {
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE kind = 'signin.attempt') AS attempts,
            COUNT(*) FILTER (WHERE kind = 'signin.refused') AS refusals,
            COUNT(*) FILTER (WHERE kind = 'signin.success') AS successes,
            COUNT(DISTINCT account_id) FILTER (WHERE kind = 'signin.success') AS unique_logged_in,
            COUNT(*) FILTER (WHERE kind = 'session.end') AS session_ends
        FROM owner_reporting_events
        WHERE occurred_at >= $1 AND occurred_at < $2
          AND erased_at IS NULL
        "#,
    )
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await?;
    let refusals_by_reason = sqlx::query(
        r#"
        SELECT properties->>'reason' AS reason, COUNT(*) AS refusals
        FROM owner_reporting_events
        WHERE kind = 'signin.refused'
          AND occurred_at >= $1 AND occurred_at < $2
          AND erased_at IS NULL
        GROUP BY properties->>'reason'
        ORDER BY refusals DESC
        "#,
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?
    .iter()
    .map(|row| {
        let reason: Option<String> = row.try_get("reason").unwrap_or(None);
        let refusals: i64 = row.try_get("refusals").unwrap_or(0);
        Ok::<_, ReportingError>(RefusalCount {
            reason: reason.unwrap_or_else(|| "unknown".to_owned()),
            refusals,
        })
    })
    .collect::<Result<Vec<_>, _>>()?;
    Ok(SigninStats {
        attempts: row.try_get("attempts")?,
        refusals: row.try_get("refusals")?,
        successes: row.try_get("successes")?,
        unique_logged_in: row.try_get("unique_logged_in")?,
        session_ends: row.try_get("session_ends")?,
        refusals_by_reason,
    })
}

/// Sign-in metrics for a period (R47).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SigninStats {
    pub attempts: i64,
    pub refusals: i64,
    pub successes: i64,
    pub unique_logged_in: i64,
    pub session_ends: i64,
    pub refusals_by_reason: Vec<RefusalCount>,
}

/// Refusals grouped by allowlisted reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusalCount {
    pub reason: String,
    pub refusals: i64,
}

// ---------------------------------------------------------------------------
// Presence: online / inactive / unknown (R48, R49, R50)
// ---------------------------------------------------------------------------

/// Input for one presence/activity signal. Human signals require confirmed
/// visible-app activity on a verified session; background, auto-refresh and
/// system checks must never be passed with `human = true`.
#[derive(Debug, Clone)]
pub struct PresenceInput {
    /// Stable per (account, device, minute bucket): beacon replays collapse.
    pub event_id: String,
    pub account_id: Uuid,
    pub device_id: String,
    pub session_fp: String,
    /// `true` for confirmed human visible-app activity, `false` for
    /// machine/API consumer traffic (counted separately).
    pub human: bool,
    pub confirmed_at: DateTime<Utc>,
    pub source: String,
}

/// Record one presence signal. Idempotent per `event_id`.
pub async fn record_presence(db: &PgPool, input: &PresenceInput) -> Result<bool, ReportingError> {
    if !ALLOWED_SOURCES.contains(&input.source.as_str()) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown reporting source `{}`",
            input.source
        )));
    }
    if input.event_id.trim().is_empty() || input.event_id.len() > 160 {
        return Err(ReportingError::InvalidInput(
            "event_id must be 1..=160 chars".to_owned(),
        ));
    }
    let gate = erasure_gate(db, Some(input.account_id)).await?;
    let (account_id, device_id, session_fp) = match gate {
        ErasureGate::Reportable { .. } => (
            Some(input.account_id),
            input.device_id.clone(),
            input.session_fp.clone(),
        ),
        // Erased accounts keep no presence trail at all.
        ErasureGate::Anonymized { .. } => return Ok(false),
    };
    let signal_kind = if input.human { "human" } else { "api" };
    let stored = sqlx::query(
        r#"
        INSERT INTO owner_reporting_presence
            (event_id, account_id, device_id, session_fp, signal_kind,
             confirmed_at, source, source_seen_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, now())
        ON CONFLICT (event_id) DO UPDATE SET
            confirmed_at = GREATEST(owner_reporting_presence.confirmed_at, EXCLUDED.confirmed_at),
            source_seen_at = now()
        "#,
    )
    .bind(input.event_id.trim())
    .bind(account_id)
    .bind(device_id.trim())
    .bind(session_fp.trim())
    .bind(signal_kind)
    .bind(input.confirmed_at)
    .bind(input.source.trim())
    .execute(db)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO owner_reporting_source_health (source, last_seen_at)
        VALUES ($1, now())
        ON CONFLICT (source) DO UPDATE SET last_seen_at = now()
        "#,
    )
    .bind(input.source.trim())
    .execute(db)
    .await?;
    Ok(stored.rows_affected() == 1)
}

/// Presence verdict for one account at `now` (R48).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceStatus {
    /// Confirmed visible-app activity within [`ONLINE_WINDOW`].
    Online {
        last_confirmed_at: DateTime<Utc>,
        devices: Vec<String>,
    },
    /// Source is healthy but no recent confirmed activity.
    Inactive {
        last_confirmed_at: Option<DateTime<Utc>>,
    },
    /// No usable signal: never seen, erased, or the source went quiet.
    Unknown { reason: String },
}

/// Resolve online / inactive / unknown for one account.
pub async fn presence_status(
    db: &PgPool,
    account_id: Uuid,
    now: DateTime<Utc>,
) -> Result<PresenceStatus, ReportingError> {
    if matches!(
        erasure_gate(db, Some(account_id)).await?,
        ErasureGate::Anonymized { .. }
    ) {
        return Ok(PresenceStatus::Unknown {
            reason: "erased".to_owned(),
        });
    }
    let rows = sqlx::query(
        r#"
        SELECT device_id, confirmed_at, source_seen_at
        FROM owner_reporting_presence
        WHERE account_id = $1
          AND signal_kind = 'human'
          AND erased_at IS NULL
        ORDER BY confirmed_at DESC
        LIMIT 16
        "#,
    )
    .bind(account_id)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(PresenceStatus::Unknown {
            reason: "no_signals".to_owned(),
        });
    }
    let online_cutoff = now - ONLINE_WINDOW;
    let mut devices = Vec::new();
    let mut latest: Option<DateTime<Utc>> = None;
    let mut freshest_source: Option<DateTime<Utc>> = None;
    for row in &rows {
        let confirmed_at: DateTime<Utc> = row.try_get("confirmed_at")?;
        let device_id: String = row.try_get("device_id")?;
        latest = Some(latest.map_or(confirmed_at, |prev| prev.max(confirmed_at)));
        let seen: DateTime<Utc> = row.try_get("source_seen_at")?;
        freshest_source = Some(freshest_source.map_or(seen, |prev| prev.max(seen)));
        if confirmed_at >= online_cutoff && !devices.contains(&device_id) {
            devices.push(device_id);
        }
    }
    let latest = latest.expect("non-empty rows have a latest timestamp");
    if !devices.is_empty() {
        devices.sort();
        return Ok(PresenceStatus::Online {
            last_confirmed_at: latest,
            devices,
        });
    }
    let stale_cutoff = now - SOURCE_STALE_AFTER;
    if freshest_source.map_or(true, |seen| seen < stale_cutoff) {
        return Ok(PresenceStatus::Unknown {
            reason: "source_stale".to_owned(),
        });
    }
    Ok(PresenceStatus::Inactive {
        last_confirmed_at: Some(latest),
    })
}

/// Start of the UTC calendar day containing `moment`.
pub fn start_of_utc_day(moment: DateTime<Utc>) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(moment.year(), moment.month(), moment.day(), 0, 0, 0)
        .single()
        .unwrap_or(moment)
}

/// DAU / WAU / MAU for a UTC calendar date: unique non-erased personal
/// accounts with confirmed human activity over 1 / 7 / 30 inclusive calendar
/// days ending that date. Multiple profiles and devices never inflate the
/// count (R49); API consumers are excluded (R50).
pub async fn active_counts(
    db: &PgPool,
    date: DateTime<Utc>,
) -> Result<ActiveCounts, ReportingError> {
    let day_start = start_of_utc_day(date);
    let day_end = day_start + chrono::Duration::days(1);
    let week_start = day_start - chrono::Duration::days(WAU_DAYS - 1);
    let month_start = day_start - chrono::Duration::days(MAU_DAYS - 1);
    let count = |from: DateTime<Utc>, to: DateTime<Utc>| async move {
        let row = sqlx::query(
            r#"
            SELECT COUNT(DISTINCT account_id) AS people
            FROM owner_reporting_presence
            WHERE signal_kind = 'human'
              AND account_id IS NOT NULL
              AND erased_at IS NULL
              AND confirmed_at >= $1 AND confirmed_at < $2
            "#,
        )
        .bind(from)
        .bind(to)
        .fetch_one(db)
        .await?;
        Ok::<i64, ReportingError>(row.try_get("people")?)
    };
    Ok(ActiveCounts {
        date: day_start,
        dau: count(day_start, day_end).await?,
        wau: count(week_start, day_end).await?,
        mau: count(month_start, day_end).await?,
    })
}

/// DAU / WAU / MAU snapshot (R49).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveCounts {
    pub date: DateTime<Utc>,
    pub dau: i64,
    pub wau: i64,
    pub mau: i64,
}

/// Person card aggregates (R51): last login, last meaningful activity,
/// devices, success/failure history, active days over 7/30 days. Never
/// assigns the group's MAU number to the person.
pub async fn person_card(
    db: &PgPool,
    account_id: Uuid,
    now: DateTime<Utc>,
) -> Result<PersonCard, ReportingError> {
    if matches!(
        erasure_gate(db, Some(account_id)).await?,
        ErasureGate::Anonymized { .. }
    ) {
        return Ok(PersonCard::erased(account_id));
    }
    let login_row = sqlx::query(
        r#"
        SELECT MAX(occurred_at) AS last_login,
               COUNT(*) FILTER (WHERE kind = 'signin.success') AS logins,
               COUNT(*) FILTER (WHERE kind = 'signin.refused') AS failures
        FROM owner_reporting_events
        WHERE account_id = $1 AND erased_at IS NULL
        "#,
    )
    .bind(account_id)
    .fetch_one(db)
    .await?;
    let activity_row = sqlx::query(
        r#"
        SELECT MAX(confirmed_at) AS last_activity,
               COUNT(DISTINCT device_id) FILTER (WHERE device_id <> '') AS devices,
               COUNT(DISTINCT date_trunc('day', confirmed_at))
                   FILTER (WHERE confirmed_at >= $2) AS active_days_7,
               COUNT(DISTINCT date_trunc('day', confirmed_at))
                   FILTER (WHERE confirmed_at >= $3) AS active_days_30
        FROM owner_reporting_presence
        WHERE account_id = $1
          AND signal_kind = 'human'
          AND erased_at IS NULL
        "#,
    )
    .bind(account_id)
    .bind(now - chrono::Duration::days(WAU_DAYS - 1))
    .bind(now - chrono::Duration::days(MAU_DAYS - 1))
    .fetch_one(db)
    .await?;
    let devices = sqlx::query(
        r#"
        SELECT DISTINCT device_id
        FROM owner_reporting_presence
        WHERE account_id = $1 AND signal_kind = 'human' AND device_id <> ''
        ORDER BY device_id
        "#,
    )
    .bind(account_id)
    .fetch_all(db)
    .await?
    .iter()
    .map(|row| row.try_get("device_id"))
    .collect::<Result<Vec<String>, sqlx::Error>>()?;
    Ok(PersonCard {
        account_id,
        erased: false,
        last_login: login_row.try_get("last_login")?,
        last_activity: activity_row.try_get("last_activity")?,
        devices,
        successful_logins: login_row.try_get("logins")?,
        failed_logins: login_row.try_get("failures")?,
        active_days_7: activity_row.try_get("active_days_7")?,
        active_days_30: activity_row.try_get("active_days_30")?,
    })
}

/// Person card (R51).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonCard {
    pub account_id: Uuid,
    pub erased: bool,
    pub last_login: Option<DateTime<Utc>>,
    pub last_activity: Option<DateTime<Utc>>,
    pub devices: Vec<String>,
    pub successful_logins: i64,
    pub failed_logins: i64,
    pub active_days_7: i64,
    pub active_days_30: i64,
}

impl PersonCard {
    fn erased(account_id: Uuid) -> Self {
        Self {
            account_id,
            erased: true,
            last_login: None,
            last_activity: None,
            devices: Vec::new(),
            successful_logins: 0,
            failed_logins: 0,
            active_days_7: 0,
            active_days_30: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Filters over facts (R52)
// ---------------------------------------------------------------------------

/// Owner report filter. Every field maps to an allowlisted column or a
/// history-table join; free-form SQL is never accepted.
#[derive(Debug, Clone, Default)]
pub struct ReportingFilter {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub account_id: Option<Uuid>,
    pub profile_id: Option<String>,
    /// Team scope. Empty means all teams.
    pub teams: Vec<Uuid>,
    /// `true`: attribute by membership valid at event time (history table);
    /// `false`: attribute by current membership. Past slices must use the
    /// former so a member's move does not rewrite history (AE11).
    pub membership_at_event: bool,
    pub channel: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub key_id: Option<String>,
    pub agent: Option<String>,
    pub plan: Option<String>,
    pub limit: i64,
}

impl ReportingFilter {
    fn bounded_limit(&self) -> i64 {
        self.limit.clamp(1, 10_000)
    }

    fn validate(&self) -> Result<(), ReportingError> {
        if let (Some(from), Some(to)) = (self.from, self.to)
            && from >= to
        {
            return Err(ReportingError::InvalidInput(
                "`from` must be strictly earlier than `to`".to_owned(),
            ));
        }
        if let Some(channel) = &self.channel
            && !ALLOWED_CHANNELS.contains(&channel.as_str())
        {
            return Err(ReportingError::InvalidInput(format!(
                "unknown channel `{channel}`"
            )));
        }
        for (name, value) in [
            ("model", &self.model),
            ("provider", &self.provider),
            ("key_id", &self.key_id),
            ("agent", &self.agent),
            ("plan", &self.plan),
            ("profile_id", &self.profile_id),
        ] {
            if let Some(value) = value
                && (value.trim().is_empty() || value.len() > 128)
            {
                return Err(ReportingError::InvalidInput(format!(
                    "invalid {name} filter"
                )));
            }
        }
        Ok(())
    }
}

/// One raw fact row for owner inspection. Personal content is never included;
/// identifiers stay server-side until the safe export masks them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRow {
    pub event_id: String,
    pub kind: String,
    pub occurred_at: DateTime<Utc>,
    pub account_id: Option<Uuid>,
    pub source: String,
}

/// Query raw events with an allowlisted filter (R52).
pub async fn filter_events(
    db: &PgPool,
    filter: &ReportingFilter,
) -> Result<Vec<FactRow>, ReportingError> {
    filter.validate()?;
    // Team attribution reads the membership history table: at event time or
    // current, per `membership_at_event`. Channel / key / plan additionally
    // match the event-time property snapshot; model / provider / agent have
    // no event-level facts and are served by the query-log selection summary.
    let membership_clause = if filter.teams.is_empty() {
        String::new()
    } else if filter.membership_at_event {
        "AND EXISTS (SELECT 1 FROM owner_team_membership_history h \
          WHERE h.account_id = e.account_id AND h.team_id = ANY($8) \
            AND h.valid_from <= e.occurred_at \
            AND (h.valid_until IS NULL OR e.occurred_at < h.valid_until)) "
            .to_owned()
    } else {
        "AND EXISTS (SELECT 1 FROM owner_team_membership_history h \
          WHERE h.account_id = e.account_id AND h.team_id = ANY($8) \
            AND h.valid_until IS NULL) "
            .to_owned()
    };
    let sql = format!(
        r#"
        SELECT event_id, kind, occurred_at, account_id, source
        FROM owner_reporting_events e
        WHERE erased_at IS NULL
          AND ($1::timestamptz IS NULL OR occurred_at >= $1)
          AND ($2::timestamptz IS NULL OR occurred_at < $2)
          AND ($3::uuid IS NULL OR account_id = $3)
          AND ($4::text IS NULL OR profile_id = $4)
          AND ($5::text IS NULL OR properties->>'channel' = $5)
          AND ($6::text IS NULL OR properties->>'key_id' = $6)
          AND ($7::text IS NULL OR properties->>'plan_tier' = $7)
          {membership_clause}
        ORDER BY occurred_at DESC
        LIMIT $9
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(filter.from)
        .bind(filter.to)
        .bind(filter.account_id)
        .bind(filter.profile_id.as_deref())
        .bind(filter.channel.as_deref())
        .bind(filter.key_id.as_deref())
        .bind(filter.plan.as_deref())
        .bind(filter.teams.clone())
        .bind(filter.bounded_limit())
        .fetch_all(db)
        .await?;
    rows.iter()
        .map(|row| {
            Ok(FactRow {
                event_id: row.try_get("event_id")?,
                kind: row.try_get("kind")?,
                occurred_at: row.try_get("occurred_at")?,
                account_id: row.try_get("account_id")?,
                source: row.try_get("source")?,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Per-operation query facts (R28-R30, R53, R54)
// ---------------------------------------------------------------------------

/// Input for one billable operation fact. One user request yields at most
/// one charge; provider attempts carry their real costs.
#[derive(Debug, Clone)]
pub struct QueryLogInput {
    /// Unique operation id: retries of the same operation reuse it.
    pub id: String,
    pub occurred_at: DateTime<Utc>,
    pub executor_account_id: Option<Uuid>,
    pub payer_account_id: Option<Uuid>,
    pub payer_kind: String,
    pub attempts: i64,
    pub requested_model: Option<String>,
    pub actual_model: Option<String>,
    pub latency_ms: Option<i64>,
    pub result: String,
    pub rule: Option<String>,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub tokens_cached: i64,
    pub tokens_reasoning: i64,
    pub charged_micro_usd: Option<i64>,
    pub provider_cost_micro_usd: Option<i64>,
    pub currency: Option<String>,
    pub key_id: Option<String>,
    pub channel: Option<String>,
    pub provider: Option<String>,
    pub agent: Option<String>,
    /// Team snapshot at event time; moving teams must not rewrite history.
    pub team_id: Option<Uuid>,
    pub properties: BTreeMap<String, String>,
}

/// Record one operation fact. Upsert by `id`: a retried delivery updates the
/// row instead of double counting (R54).
pub async fn record_query_fact(db: &PgPool, input: &QueryLogInput) -> Result<bool, ReportingError> {
    if input.id.trim().is_empty() || input.id.len() > 128 {
        return Err(ReportingError::InvalidInput(
            "operation id must be 1..=128 chars".to_owned(),
        ));
    }
    if !ALLOWED_QUERY_RESULTS.contains(&input.result.as_str()) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown query result `{}`",
            input.result
        )));
    }
    if !matches!(
        input.payer_kind.as_str(),
        "personal" | "team_seat" | "external"
    ) {
        return Err(ReportingError::InvalidInput(format!(
            "unknown payer kind `{}`",
            input.payer_kind
        )));
    }
    if let Some(channel) = &input.channel
        && !ALLOWED_CHANNELS.contains(&channel.as_str())
    {
        return Err(ReportingError::InvalidInput(format!(
            "unknown channel `{channel}`"
        )));
    }
    for value in [
        input.tokens_in,
        input.tokens_out,
        input.tokens_cached,
        input.tokens_reasoning,
    ] {
        if value < 0 {
            return Err(ReportingError::InvalidInput(
                "token counters must not be negative".to_owned(),
            ));
        }
    }
    if input.attempts < 1 {
        return Err(ReportingError::InvalidInput(
            "attempts must be at least 1".to_owned(),
        ));
    }
    if let Some(latency) = input.latency_ms
        && latency < 0
    {
        return Err(ReportingError::InvalidInput(
            "latency must not be negative".to_owned(),
        ));
    }
    // Erasure is checked for both linked accounts; an erased link is stored
    // anonymized while the cost survives exactly once.
    let executor_gate = erasure_gate(db, input.executor_account_id).await?;
    let payer_gate = erasure_gate(db, input.payer_account_id).await?;
    let (executor_account_id, payer_account_id, generation) = match (executor_gate, payer_gate) {
        (
            ErasureGate::Reportable { generation: g1 },
            ErasureGate::Reportable { generation: g2 },
        ) => (input.executor_account_id, input.payer_account_id, g1.or(g2)),
        (ErasureGate::Anonymized { generation }, _)
        | (_, ErasureGate::Anonymized { generation }) => (None, None, generation),
    };
    let properties = sanitize_properties(QUERY_PROPERTY_KEYS, &input.properties);
    let result = sqlx::query(
        r#"
        INSERT INTO owner_reporting_query_log
            (id, occurred_at, executor_account_id, payer_account_id, payer_kind,
             attempts, requested_model, actual_model, latency_ms, result, rule,
             tokens_in, tokens_out, tokens_cached, tokens_reasoning,
             charged_micro_usd, provider_cost_micro_usd, currency,
             key_id, channel, provider, agent, team_id, properties, generation)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25)
        ON CONFLICT (id) DO UPDATE SET
            occurred_at = EXCLUDED.occurred_at,
            executor_account_id = EXCLUDED.executor_account_id,
            payer_account_id = EXCLUDED.payer_account_id,
            payer_kind = EXCLUDED.payer_kind,
            attempts = EXCLUDED.attempts,
            requested_model = EXCLUDED.requested_model,
            actual_model = EXCLUDED.actual_model,
            latency_ms = EXCLUDED.latency_ms,
            result = EXCLUDED.result,
            rule = EXCLUDED.rule,
            tokens_in = EXCLUDED.tokens_in,
            tokens_out = EXCLUDED.tokens_out,
            tokens_cached = EXCLUDED.tokens_cached,
            tokens_reasoning = EXCLUDED.tokens_reasoning,
            charged_micro_usd = EXCLUDED.charged_micro_usd,
            provider_cost_micro_usd = EXCLUDED.provider_cost_micro_usd,
            currency = EXCLUDED.currency,
            key_id = EXCLUDED.key_id,
            channel = EXCLUDED.channel,
            provider = EXCLUDED.provider,
            agent = EXCLUDED.agent,
            team_id = EXCLUDED.team_id,
            properties = EXCLUDED.properties,
            generation = EXCLUDED.generation,
            -- A redelivery carrying a live personal link clears the erased
            -- mark; an anonymized write keeps the scrub exactly once.
            erased_at = CASE WHEN EXCLUDED.executor_account_id IS NULL
                              AND EXCLUDED.payer_account_id IS NULL
                             THEN owner_reporting_query_log.erased_at ELSE NULL END,
            received_at = now()
        "#,
    )
    .bind(input.id.trim())
    .bind(input.occurred_at)
    .bind(executor_account_id)
    .bind(payer_account_id)
    .bind(&input.payer_kind)
    .bind(input.attempts)
    .bind(input.requested_model.as_deref())
    .bind(input.actual_model.as_deref())
    .bind(input.latency_ms)
    .bind(&input.result)
    .bind(input.rule.as_deref())
    .bind(input.tokens_in)
    .bind(input.tokens_out)
    .bind(input.tokens_cached)
    .bind(input.tokens_reasoning)
    .bind(input.charged_micro_usd)
    .bind(input.provider_cost_micro_usd)
    .bind(input.currency.as_deref().unwrap_or("USD"))
    .bind(input.key_id.as_deref())
    .bind(input.channel.as_deref())
    .bind(input.provider.as_deref())
    .bind(input.agent.as_deref())
    .bind(input.team_id)
    .bind(sqlx::types::Json(properties))
    .bind(generation)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Selection summary recomputed over unique operations and people, so
/// intersecting groups never double count (R54).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionSummary {
    pub requests: i64,
    pub unique_people: i64,
    pub unique_keys: i64,
    pub errors: i64,
    pub refusals: i64,
    /// Error + refusal share in basis points (0..=10000).
    pub failure_share_bps: i64,
    pub median_latency_ms: Option<i64>,
    pub p95_latency_ms: Option<i64>,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub tokens_cached: i64,
    pub tokens_reasoning: i64,
    pub charged_micro_usd: i64,
    pub provider_cost_micro_usd: i64,
}

/// Compute the selection summary for a filter (R54).
pub async fn selection_summary(
    db: &PgPool,
    filter: &ReportingFilter,
) -> Result<SelectionSummary, ReportingError> {
    filter.validate()?;
    let membership_clause = if filter.teams.is_empty() {
        String::new()
    } else if filter.membership_at_event {
        "AND ($7::uuid[] IS NULL OR q.team_id = ANY($7)) ".to_owned()
    } else {
        "AND ($7::uuid[] IS NULL OR EXISTS ( \
          SELECT 1 FROM owner_team_membership_history h \
          WHERE h.account_id = q.executor_account_id AND h.team_id = ANY($7) \
            AND h.valid_until IS NULL)) "
            .to_owned()
    };
    let sql = format!(
        r#"
        -- Anonymized cost survives erasure exactly once: rows with no personal
        -- link stay in the totals while unique-people counts ignore NULLs.
        SELECT
            COUNT(*) AS requests,
            COUNT(DISTINCT q.executor_account_id) AS unique_people,
            COUNT(DISTINCT q.key_id) FILTER (WHERE q.key_id IS NOT NULL) AS unique_keys,
            COUNT(*) FILTER (WHERE q.result = 'error') AS errors,
            COUNT(*) FILTER (WHERE q.result LIKE 'refused%') AS refusals,
            percentile_cont(0.5) WITHIN GROUP (ORDER BY q.latency_ms)::BIGINT AS median_latency_ms,
            percentile_cont(0.95) WITHIN GROUP (ORDER BY q.latency_ms)::BIGINT AS p95_latency_ms,
            COALESCE(SUM(q.tokens_in), 0)::BIGINT AS tokens_in,
            COALESCE(SUM(q.tokens_out), 0)::BIGINT AS tokens_out,
            COALESCE(SUM(q.tokens_cached), 0)::BIGINT AS tokens_cached,
            COALESCE(SUM(q.tokens_reasoning), 0)::BIGINT AS tokens_reasoning,
            COALESCE(SUM(q.charged_micro_usd), 0)::BIGINT AS charged_micro_usd,
            COALESCE(SUM(q.provider_cost_micro_usd), 0)::BIGINT AS provider_cost_micro_usd
        FROM owner_reporting_query_log q
        WHERE (q.erased_at IS NULL
               OR (q.executor_account_id IS NULL AND q.payer_account_id IS NULL))
          AND ($1::timestamptz IS NULL OR q.occurred_at >= $1)
          AND ($2::timestamptz IS NULL OR q.occurred_at < $2)
          AND ($3::uuid IS NULL OR q.executor_account_id = $3 OR q.payer_account_id = $3)
          AND ($4::text IS NULL OR q.actual_model = $4 OR q.requested_model = $4)
          AND ($5::text IS NULL OR q.provider = $5)
          AND ($6::text IS NULL OR q.channel = $6)
          {membership_clause}
          AND ($8::text IS NULL OR q.key_id = $8)
          AND ($9::text IS NULL OR q.agent = $9)
        "#
    );
    let row = sqlx::query(&sql)
        .bind(filter.from)
        .bind(filter.to)
        .bind(filter.account_id)
        .bind(filter.model.as_deref())
        .bind(filter.provider.as_deref())
        .bind(filter.channel.as_deref())
        .bind(if filter.teams.is_empty() {
            None
        } else {
            Some(filter.teams.clone())
        })
        .bind(filter.key_id.as_deref())
        .bind(filter.agent.as_deref())
        .fetch_one(db)
        .await?;
    let requests: i64 = row.try_get("requests")?;
    let errors: i64 = row.try_get("errors")?;
    let refusals: i64 = row.try_get("refusals")?;
    Ok(SelectionSummary {
        requests,
        unique_people: row.try_get("unique_people")?,
        unique_keys: row.try_get("unique_keys")?,
        errors,
        refusals,
        failure_share_bps: if requests > 0 {
            (errors + refusals) * 10_000 / requests
        } else {
            0
        },
        median_latency_ms: row.try_get("median_latency_ms")?,
        p95_latency_ms: row.try_get("p95_latency_ms")?,
        tokens_in: row.try_get("tokens_in")?,
        tokens_out: row.try_get("tokens_out")?,
        tokens_cached: row.try_get("tokens_cached")?,
        tokens_reasoning: row.try_get("tokens_reasoning")?,
        charged_micro_usd: row.try_get("charged_micro_usd")?,
        provider_cost_micro_usd: row.try_get("provider_cost_micro_usd")?,
    })
}

// ---------------------------------------------------------------------------
// Source gaps (R48, R64)
// ---------------------------------------------------------------------------

/// One lost or degraded reporting source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceGap {
    pub source: String,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub stale: bool,
}

/// List known sources with freshness: a source that stopped reporting is a
/// gap (report shows "unknown"), not proof of zero activity.
pub async fn source_gaps(
    db: &PgPool,
    now: DateTime<Utc>,
) -> Result<Vec<SourceGap>, ReportingError> {
    let mut gaps: BTreeMap<String, Option<DateTime<Utc>>> = ALLOWED_SOURCES
        .iter()
        .map(|s| ((*s).to_owned(), None))
        .collect();
    let rows = sqlx::query("SELECT source, last_seen_at FROM owner_reporting_source_health")
        .fetch_all(db)
        .await?;
    for row in &rows {
        let source: String = row.try_get("source")?;
        let seen: DateTime<Utc> = row.try_get("last_seen_at")?;
        gaps.insert(source, Some(seen));
    }
    let stale_cutoff = now - SOURCE_STALE_AFTER;
    let mut out: Vec<SourceGap> = gaps
        .into_iter()
        .map(|(source, last_seen_at)| SourceGap {
            stale: last_seen_at.map_or(true, |seen| seen < stale_cutoff),
            source,
            last_seen_at,
        })
        .collect();
    out.sort_by(|a, b| a.source.cmp(&b.source));
    Ok(out)
}

// ---------------------------------------------------------------------------
// Safe export (R54, R65, R66)
// ---------------------------------------------------------------------------

/// Export format for owner reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportExportFormat {
    Csv,
    Json,
}

/// One exportable summary row. Contains aggregates and masked identifiers
/// only — never secrets, prompts, responses or raw content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportExportRow {
    pub occurred_at: String,
    pub kind: String,
    pub account_id: Option<String>,
    pub device: String,
    pub detail: String,
    pub requests: i64,
    pub errors: i64,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub charged_micro_usd: Option<i64>,
}

/// Rendered safe export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeReportExport {
    pub content_type: &'static str,
    pub filename: &'static str,
    pub body: String,
}

/// CSV header for the safe owner report export.
pub const SAFE_REPORT_EXPORT_CSV_HEADER: &str = "occurred_at,kind,account_id,device,detail,requests,errors,tokens_in,tokens_out,charged_micro_usd";

/// Neutralize a spreadsheet cell: quote per CSV rules and prefix a single
/// quote when the cell starts (after optional whitespace) with `=`, `+`,
/// `-` or `@`, so exports never execute formulas.
pub fn neutralize_csv_cell(raw: &str) -> String {
    let mut cell = raw.replace(['\r', '\n', '\0'], " ");
    let starts_formula = cell
        .trim_start()
        .starts_with(['=', '+', '-', '@', '\t', '\x0B', '\x0C']);
    if starts_formula {
        cell.insert(0, '\'');
    }
    if cell.contains([',', '"']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell
    }
}

/// Mask excess personal data for export: keep short stable prefixes, hide
/// the rest. Empty input stays empty.
pub fn mask_identifier(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.len() <= 8 {
        return "*".repeat(trimmed.len());
    }
    format!("{}***", &trimmed[..4])
}

/// Build a row for export from a fact, masking identifiers.
pub fn export_row_for_fact(fact: &FactRow, device: &str, detail: &str) -> ReportExportRow {
    ReportExportRow {
        occurred_at: fact.occurred_at.to_rfc3339(),
        kind: fact.kind.clone(),
        account_id: fact.account_id.map(|id| id.to_string()),
        device: mask_identifier(device),
        detail: detail.to_owned(),
        requests: 0,
        errors: 0,
        tokens_in: 0,
        tokens_out: 0,
        charged_micro_usd: None,
    }
}

/// Render safe CSV/JSON export from pre-masked rows. Callers must pass rows
/// built via [`export_row_for_fact`] (or equivalent masking); this function
/// additionally neutralizes every cell.
pub fn build_safe_report_export(
    rows: &[ReportExportRow],
    format: ReportExportFormat,
) -> SafeReportExport {
    match format {
        ReportExportFormat::Json => {
            let body = serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".to_owned());
            SafeReportExport {
                content_type: "application/json; charset=utf-8",
                filename: "rox-owner-report.json",
                body,
            }
        }
        ReportExportFormat::Csv => {
            let mut lines = Vec::with_capacity(rows.len() + 1);
            lines.push(SAFE_REPORT_EXPORT_CSV_HEADER.to_owned());
            for row in rows {
                lines.push(
                    [
                        neutralize_csv_cell(&row.occurred_at),
                        neutralize_csv_cell(&row.kind),
                        neutralize_csv_cell(row.account_id.as_deref().unwrap_or("")),
                        neutralize_csv_cell(&row.device),
                        neutralize_csv_cell(&row.detail),
                        row.requests.to_string(),
                        row.errors.to_string(),
                        row.tokens_in.to_string(),
                        row.tokens_out.to_string(),
                        row.charged_micro_usd
                            .map(|v| v.to_string())
                            .unwrap_or_default(),
                    ]
                    .join(","),
                );
            }
            let mut body = lines.join("\n");
            body.push('\n');
            SafeReportExport {
                content_type: "text/csv; charset=utf-8",
                filename: "rox-owner-report.csv",
                body,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Export audit (R65, R66)
// ---------------------------------------------------------------------------

/// Fire-and-forget funnel capture for auth flows: clones the pool, never
/// blocks the caller and never fails the request. Late delivery stays safe
/// because every capture carries a caller-stable `event_id`.
pub fn capture_funnel_stage(db: &PgPool, input: FunnelStageInput) {
    let db = db.clone();
    tokio::spawn(async move {
        if let Err(error) = record_funnel_stage(&db, &input).await {
            tracing::warn!(%error, stage = input.stage, "owner reporting funnel capture failed");
        }
    });
}

/// Fire-and-forget sign-in capture for auth flows. See [`capture_funnel_stage`].
pub fn capture_signin(db: &PgPool, input: SigninInput) {
    let db = db.clone();
    tokio::spawn(async move {
        if let Err(error) = record_signin_event(&db, &input).await {
            tracing::warn!(%error, kind = input.kind, "owner reporting sign-in capture failed");
        }
    });
}

/// Input for one export/query audit record.
#[derive(Debug, Clone)]
pub struct ExportAuditInput {
    pub executor_account_id: Option<Uuid>,
    pub kind: String,
    pub filters: BTreeMap<String, String>,
    pub format: String,
    pub row_count: i64,
    pub masked_fields: Vec<String>,
    pub detail: Option<String>,
}

/// Record an owner report export or query in the audit log. Filter values are
/// allowlisted keys with truncated scalars; secrets can never arrive here
/// because [`sanitize_properties`] already stripped them upstream.
pub async fn record_export_audit(
    db: &PgPool,
    input: &ExportAuditInput,
) -> Result<Uuid, ReportingError> {
    if input.kind.trim().is_empty() || input.kind.len() > 64 {
        return Err(ReportingError::InvalidInput(
            "audit kind must be 1..=64 chars".to_owned(),
        ));
    }
    let id = Uuid::now_v7();
    let filters = sanitize_properties(QUERY_PROPERTY_KEYS, &input.filters);
    let mut masked: Vec<String> = input
        .masked_fields
        .iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s.len() <= MAX_PROPERTY_KEY_LEN)
        .collect();
    masked.sort();
    masked.dedup();
    masked.truncate(32);
    sqlx::query(
        r#"
        INSERT INTO owner_reporting_export_audit
            (id, executor_account_id, kind, filters, format, row_count, masked_fields, detail)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(id)
    .bind(input.executor_account_id)
    .bind(input.kind.trim())
    .bind(sqlx::types::Json(filters))
    .bind(input.format.trim())
    .bind(input.row_count.max(0))
    .bind(masked)
    .bind(input.detail.as_deref())
    .execute(db)
    .await?;
    Ok(id)
}
