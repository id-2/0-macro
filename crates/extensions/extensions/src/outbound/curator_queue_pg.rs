//! Postgres-backed [`CuratorDraftQueueStore`] over `extension_curator_draft_queue` (v0.2, D16).
//!
//! Security invariants enforced at both the application and SQL schema layers:
//! - Every row is inserted with `state = 'draft'` and `installable = FALSE` (matching the database
//!   constraint `CHECK (installable = FALSE)` and `CHECK (state IN ('draft', 'dismissed'))`).
//! - There is NO publish or install transition here; this adapter never touches
//!   `extension_installs`, `extension_profiles`, or the main catalog.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use extension_catalog::digest::{ContentHash, Sha256Hex};
use extension_catalog::queue::{CuratorDraftCandidate, CuratorDraftState};
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::curator_queue::{CuratorDraftQueueStore, CuratorDraftRecord};
use crate::domain::models::ErrorCode;

/// Postgres implementation of [`CuratorDraftQueueStore`] backed by `extension_curator_draft_queue`.
#[derive(Clone)]
pub struct PgCuratorDraftQueueStore {
    pool: PgPool,
}

impl PgCuratorDraftQueueStore {
    /// Build the store on the host Postgres pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

struct DraftRow {
    draft_id: Uuid,
    source_catalog_id: String,
    source_url: String,
    source_sequence: i64,
    index_sha256: String,
    package_id: String,
    version: String,
    content_hash: String,
    permissions: serde_json::Value,
    state: String,
    installable: bool,
    proposed_by: String,
    proposed_at: DateTime<Utc>,
    dismiss_reason: Option<String>,
}

impl TryFrom<DraftRow> for CuratorDraftRecord {
    type Error = ErrorCode;

    fn try_from(row: DraftRow) -> Result<Self, Self::Error> {
        if row.installable {
            // Structural invariant violation: curator drafts can never be installable.
            return Err(ErrorCode::HostUnavailable);
        }
        let state = match row.state.as_str() {
            "draft" => CuratorDraftState::Draft,
            "dismissed" => CuratorDraftState::Dismissed,
            _ => return Err(ErrorCode::HostUnavailable),
        };
        let source_sequence =
            u64::try_from(row.source_sequence).map_err(|_| ErrorCode::HostUnavailable)?;
        let index_sha256 =
            Sha256Hex::try_from(row.index_sha256).map_err(|_| ErrorCode::HostUnavailable)?;
        let content_hash =
            ContentHash::try_from(row.content_hash).map_err(|_| ErrorCode::HostUnavailable)?;
        let permissions: Vec<String> =
            serde_json::from_value(row.permissions).map_err(|_| ErrorCode::HostUnavailable)?;

        Ok(Self {
            draft_id: row.draft_id,
            proposed_by: row.proposed_by,
            candidate: CuratorDraftCandidate {
                source_catalog_id: row.source_catalog_id,
                source_url: row.source_url,
                source_sequence,
                index_sha256,
                package_id: row.package_id,
                version: row.version,
                content_hash,
                permissions,
                state,
                installable: false,
                proposed_at: row.proposed_at,
            },
            dismiss_reason: row.dismiss_reason,
        })
    }
}

fn storage_err(error: sqlx::Error) -> ErrorCode {
    tracing::warn!(?error, "extension curator draft queue query failed");
    ErrorCode::HostUnavailable
}

fn state_str(state: CuratorDraftState) -> &'static str {
    match state {
        CuratorDraftState::Draft => "draft",
        CuratorDraftState::Dismissed => "dismissed",
    }
}

#[async_trait]
impl CuratorDraftQueueStore for PgCuratorDraftQueueStore {
    async fn insert_drafts(
        &self,
        records: Vec<CuratorDraftRecord>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
        let mut tx = self.pool.begin().await.map_err(storage_err)?;
        sqlx::query!("SET LOCAL statement_timeout = '5s'")
            .execute(&mut *tx)
            .await
            .map_err(storage_err)?;

        let mut stored = Vec::with_capacity(records.len());
        for record in records {
            let candidate = &record.candidate;
            let source_sequence =
                i64::try_from(candidate.source_sequence).map_err(|_| ErrorCode::InvalidInput)?;
            let permissions = serde_json::to_value(&candidate.permissions)
                .map_err(|_| ErrorCode::InvalidInput)?;
            let content_hash = candidate.content_hash.to_string();

            // Always write `state = 'draft'` and `installable = FALSE` explicitly so the
            // database CHECK (installable = FALSE) constraint is upheld unconditionally.
            let inserted = sqlx::query_as!(
                DraftRow,
                r#"INSERT INTO extension_curator_draft_queue (
                       draft_id, source_catalog_id, source_url, source_sequence, index_sha256,
                       package_id, version, content_hash, permissions, state, installable,
                       proposed_by, proposed_at, dismiss_reason
                   )
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'draft', FALSE, $10, $11, NULL)
                   ON CONFLICT (source_catalog_id, package_id, version, content_hash)
                       WHERE state = 'draft'
                   DO NOTHING
                   RETURNING draft_id, source_catalog_id, source_url, source_sequence,
                             index_sha256, package_id, version, content_hash, permissions,
                             state, installable, proposed_by, proposed_at, dismiss_reason"#,
                record.draft_id,
                candidate.source_catalog_id,
                candidate.source_url,
                source_sequence,
                candidate.index_sha256.as_str(),
                candidate.package_id,
                candidate.version,
                content_hash,
                permissions,
                record.proposed_by,
                candidate.proposed_at,
            )
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage_err)?;

            let row = match inserted {
                Some(row) => row,
                None => sqlx::query_as!(
                    DraftRow,
                    r#"SELECT draft_id, source_catalog_id, source_url, source_sequence,
                              index_sha256, package_id, version, content_hash, permissions,
                              state, installable, proposed_by, proposed_at, dismiss_reason
                       FROM extension_curator_draft_queue
                       WHERE source_catalog_id = $1
                         AND package_id = $2
                         AND version = $3
                         AND content_hash = $4
                         AND state = 'draft'"#,
                    candidate.source_catalog_id,
                    candidate.package_id,
                    candidate.version,
                    content_hash,
                )
                .fetch_one(&mut *tx)
                .await
                .map_err(storage_err)?,
            };

            stored.push(CuratorDraftRecord::try_from(row)?);
        }

        tx.commit().await.map_err(storage_err)?;
        Ok(stored)
    }

    async fn list_drafts(
        &self,
        state: Option<CuratorDraftState>,
    ) -> Result<Vec<CuratorDraftRecord>, ErrorCode> {
        let state_filter = state.map(state_str);
        let rows = sqlx::query_as!(
            DraftRow,
            r#"SELECT draft_id, source_catalog_id, source_url, source_sequence,
                      index_sha256, package_id, version, content_hash, permissions,
                      state, installable, proposed_by, proposed_at, dismiss_reason
               FROM extension_curator_draft_queue
               WHERE ($1::text IS NULL OR state = $1)
               ORDER BY proposed_at DESC, draft_id DESC"#,
            state_filter
        )
        .fetch_all(&self.pool)
        .await
        .map_err(storage_err)?;

        rows.into_iter().map(CuratorDraftRecord::try_from).collect()
    }

    async fn dismiss_draft(
        &self,
        draft_id: Uuid,
        reason: String,
    ) -> Result<Option<CuratorDraftRecord>, ErrorCode> {
        let row = sqlx::query_as!(
            DraftRow,
            r#"UPDATE extension_curator_draft_queue
               SET state = 'dismissed', dismiss_reason = $2
               WHERE draft_id = $1
               RETURNING draft_id, source_catalog_id, source_url, source_sequence,
                         index_sha256, package_id, version, content_hash, permissions,
                         state, installable, proposed_by, proposed_at, dismiss_reason"#,
            draft_id,
            reason
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_err)?;

        row.map(CuratorDraftRecord::try_from).transpose()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use chrono::TimeZone;
    use rox_db_migrator::ROX_DB_MIGRATIONS;

    fn sample_record(package_id: &str, version: &str) -> CuratorDraftRecord {
        CuratorDraftRecord {
            draft_id: Uuid::now_v7(),
            proposed_by: "macro|curator@example.com".to_owned(),
            candidate: CuratorDraftCandidate {
                source_catalog_id: "community-ext".to_owned(),
                source_url: "https://community.example.com/index.json".to_owned(),
                source_sequence: 1,
                index_sha256: Sha256Hex::digest(b"index-body"),
                package_id: package_id.to_owned(),
                version: version.to_owned(),
                content_hash: ContentHash::try_from(
                    "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                        .to_owned(),
                )
                .unwrap(),
                permissions: vec!["tasks.read".to_owned()],
                state: CuratorDraftState::Draft,
                installable: false,
                proposed_at: Utc.with_ymd_and_hms(2026, 12, 11, 12, 0, 0).unwrap(),
            },
            dismiss_reason: None,
        }
    }

    #[sqlx::test(migrations = "../../rox_db/rox_db_client/migrations")]
    async fn persists_deduplicates_lists_dismisses_and_enforces_non_installable_check(
        pool: PgPool,
    ) {
        let _ = &ROX_DB_MIGRATIONS;
        let store = PgCuratorDraftQueueStore::new(pool.clone());

        let first = sample_record("acme.widget", "1.0.0");
        let inserted = store.insert_drafts(vec![first.clone()]).await.unwrap();
        assert_eq!(inserted.len(), 1);
        assert_eq!(inserted[0].draft_id, first.draft_id);
        assert_eq!(inserted[0].candidate.state, CuratorDraftState::Draft);
        assert!(!inserted[0].candidate.installable);

        // Re-submitting the same (source_catalog_id, package_id, version, content_hash) while
        // in `draft` state is idempotent and returns the existing row.
        let duplicate = sample_record("acme.widget", "1.0.0");
        let deduped = store.insert_drafts(vec![duplicate]).await.unwrap();
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].draft_id, first.draft_id);

        // Database CHECK (installable = FALSE) refuses any attempt to flip installable = TRUE.
        let flip_res = sqlx::query!(
            r#"UPDATE extension_curator_draft_queue SET installable = TRUE WHERE draft_id = $1"#,
            first.draft_id
        )
        .execute(&pool)
        .await;
        assert!(
            flip_res.is_err(),
            "SQL CHECK (installable = FALSE) must forbid marking a draft installable"
        );

        let drafts = store
            .list_drafts(Some(CuratorDraftState::Draft))
            .await
            .unwrap();
        assert_eq!(drafts.len(), 1);

        let dismissed = store
            .dismiss_draft(first.draft_id, "Needs security review".to_owned())
            .await
            .unwrap()
            .expect("draft exists");
        assert_eq!(dismissed.candidate.state, CuratorDraftState::Dismissed);
        assert_eq!(
            dismissed.dismiss_reason.as_deref(),
            Some("Needs security review")
        );

        assert!(
            store
                .list_drafts(Some(CuratorDraftState::Draft))
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store
                .list_drafts(Some(CuratorDraftState::Dismissed))
                .await
                .unwrap()
                .len(),
            1
        );
    }
}
