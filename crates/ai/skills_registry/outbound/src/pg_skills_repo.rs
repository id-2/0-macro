//! PostgreSQL implementation of [`SkillsRegistryRepository`].
//!
//! Visibility follows the skill's scope: `system` and `extension` skills are
//! visible to everyone, `personal` skills to their owner, `team` skills to the
//! team's members. A caller's runtime toggle (`skill_installations`) is their
//! own row, else the most recent row of a team they belong to, else enabled.

#[cfg(test)]
mod test;

use chrono::Utc;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use skills_registry_core::{
    models::{
        ArchiveRegisteredSkillResponse, BoundSkill, LegacySkillDocument, ListRegisteredSkillsQuery,
        ListRegisteredSkillsResponse, ListSkillBindingsQuery, RegisteredSkillDetail,
        RegisteredSkillSummary, RoutableSkill, RuntimeSkillContent, SkillBindingRecord,
        SkillBindingTargetKind, SkillRegistryError, SkillRevisionRecord, SkillScopeKind,
        SkillSessionAction, SkillSessionJournalEntry, ToggleRegisteredSkillResponse,
    },
    ports::{
        NewRevisionBody, NewSkillRecord, SkillUpdatePlan, SkillsRegistryRepository,
        StoredBoundSkill, StoredRuntimeSkill, StoredSessionJournalRow,
    },
    starter_catalog::StarterSkillSeed,
};

/// PostgreSQL-backed standalone Skills repository.
#[derive(Clone)]
pub struct PgSkillsRegistryRepo {
    pool: PgPool,
}

impl PgSkillsRegistryRepo {
    /// Construct a new PostgreSQL Skills repository over `pool`.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn map_db_error(err: sqlx::Error) -> SkillRegistryError {
    if let sqlx::Error::Database(db_err) = &err
        && db_err.code().as_deref() == Some("23505")
    {
        return SkillRegistryError::Conflict(
            "a skill or binding with the same key already exists in this scope".to_string(),
        );
    }
    SkillRegistryError::Internal(err.into())
}

/// Escape `%`, `_` and `\` so a search term matches literally inside `LIKE`.
fn like_pattern(term: &str) -> String {
    let mut escaped = String::with_capacity(term.len() + 2);
    escaped.push('%');
    for c in term.to_lowercase().chars() {
        if matches!(c, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped.push('%');
    escaped
}

async fn fetch_skill_detail_tx(
    tx: &mut Transaction<'_, Postgres>,
    user_id: &str,
    skill_id: Uuid,
) -> Result<Option<RegisteredSkillDetail>, SkillRegistryError> {
    let Some(row) = sqlx::query!(
        r#"
        WITH caller_teams AS (
            SELECT team_id FROM team_user WHERE user_id = $1
        )
        SELECT
            s.id,
            s.slug,
            s.scope_kind,
            s.owner_user_id,
            s.owner_team_id,
            s.extension_package_id,
            s.forked_from_skill_id,
            s.title,
            s.description,
            s.tags,
            r.id AS latest_revision_id,
            r.revision_number AS latest_revision_number,
            r.content_sha256 AS latest_content_sha256,
            r.markdown_body AS latest_markdown_body,
            r.frontmatter_json AS latest_frontmatter_json,
            COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE) AS "effective_enabled!",
            COALESCE(ui.pinned_revision_id, ti.pinned_revision_id) AS effective_pinned_revision_id,
            (
                SELECT COUNT(*) FROM skill_bindings sb
                WHERE sb.skill_id = s.id AND sb.created_by = $1
            ) AS "active_bindings_count!",
            s.created_at,
            s.updated_at,
            s.archived_at
        FROM skills s
        JOIN skill_revisions r ON r.id = s.latest_revision_id
        LEFT JOIN owner_global_defaults d
            ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
        LEFT JOIN skill_installations ui
            ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
        LEFT JOIN LATERAL (
            SELECT si.enabled, si.pinned_revision_id
            FROM skill_installations si
            WHERE si.skill_id = s.id
              AND si.installer_kind = 'team'
              AND si.team_id IN (SELECT team_id FROM caller_teams)
            ORDER BY si.updated_at DESC
            LIMIT 1
        ) ti ON TRUE
        WHERE s.id = $2
          AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
          AND (
              s.scope_kind IN ('system', 'extension')
              OR (s.scope_kind = 'personal' AND s.owner_user_id = $1)
              OR (s.scope_kind = 'team' AND s.owner_team_id IN (SELECT team_id FROM caller_teams))
          )
        "#,
        user_id,
        skill_id,
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_db_error)?
    else {
        return Ok(None);
    };

    let revisions = sqlx::query_as!(
        SkillRevisionRecord,
        r#"
        SELECT id, skill_id, revision_number, content_sha256, markdown_body,
               frontmatter_json, created_by, created_at
        FROM skill_revisions
        WHERE skill_id = $1
        ORDER BY revision_number DESC
        "#,
        skill_id,
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;

    // Only the caller's own bindings: another user's agents and routines are theirs.
    let binding_rows = sqlx::query!(
        r#"
        SELECT
            b.id,
            b.target_kind,
            b.target_id,
            b.skill_id,
            s.slug AS skill_slug,
            s.title AS skill_title,
            b.pinned_revision_id,
            r.revision_number AS pinned_revision_number,
            b.pinned_sha256,
            b.created_by,
            b.created_at
        FROM skill_bindings b
        JOIN skills s ON s.id = b.skill_id
        JOIN skill_revisions r ON r.id = b.pinned_revision_id
        WHERE b.skill_id = $1 AND b.created_by = $2
        ORDER BY b.created_at DESC
        "#,
        skill_id,
        user_id,
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_error)?;

    let mut bindings = Vec::with_capacity(binding_rows.len());
    for b in binding_rows {
        bindings.push(SkillBindingRecord {
            id: b.id,
            target_kind: SkillBindingTargetKind::parse_db(&b.target_kind)?,
            target_id: b.target_id,
            skill_id: b.skill_id,
            skill_slug: b.skill_slug,
            skill_title: b.skill_title,
            pinned_revision_id: b.pinned_revision_id,
            pinned_revision_number: b.pinned_revision_number,
            pinned_sha256: b.pinned_sha256,
            created_by: b.created_by,
            created_at: b.created_at,
        });
    }

    Ok(Some(RegisteredSkillDetail {
        id: row.id,
        slug: row.slug,
        scope_kind: SkillScopeKind::parse_db(&row.scope_kind)?,
        owner_user_id: row.owner_user_id,
        owner_team_id: row.owner_team_id,
        extension_package_id: row.extension_package_id,
        forked_from_skill_id: row.forked_from_skill_id,
        title: row.title,
        description: row.description,
        tags: row.tags,
        latest_revision_id: row.latest_revision_id,
        latest_revision_number: row.latest_revision_number,
        latest_content_sha256: row.latest_content_sha256,
        latest_markdown_body: row.latest_markdown_body,
        latest_frontmatter_json: row.latest_frontmatter_json,
        enabled: row.effective_enabled,
        pinned_revision_id: row.effective_pinned_revision_id,
        active_bindings_count: row.active_bindings_count,
        revisions,
        bindings,
        created_at: row.created_at,
        updated_at: row.updated_at,
        archived_at: row.archived_at,
    }))
}

impl SkillsRegistryRepository for PgSkillsRegistryRepo {
    async fn ensure_starter_skills(
        &self,
        seeds: &[StarterSkillSeed],
    ) -> Result<(), SkillRegistryError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        for seed in seeds {
            sqlx::query!(
                r#"
                INSERT INTO skills (
                    id, slug, scope_kind, title, description, tags, created_at, updated_at
                )
                VALUES ($1, $2, 'system', $3, $4, $5, $6, $6)
                ON CONFLICT (id) DO NOTHING
                "#,
                seed.skill_id,
                seed.slug,
                seed.title,
                seed.description,
                &seed.tags,
                seed.seeded_at,
            )
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

            // A shipped body that differs from the latest revision is appended
            // as the next immutable revision; an unchanged one adds nothing.
            sqlx::query!(
                r#"
                INSERT INTO skill_revisions (
                    id, skill_id, revision_number, content_sha256, markdown_body,
                    frontmatter_json, created_by, created_at
                )
                SELECT $1, $2, COALESCE(MAX(r.revision_number), 0) + 1, $3, $4, $5, 'system', now()
                FROM skill_revisions r
                WHERE r.skill_id = $2
                HAVING NOT EXISTS (
                    SELECT 1
                    FROM skills s
                    JOIN skill_revisions latest ON latest.id = s.latest_revision_id
                    WHERE s.id = $2 AND latest.content_sha256 = $3
                )
                ON CONFLICT (id) DO NOTHING
                "#,
                seed.revision_id,
                seed.skill_id,
                seed.content_sha256,
                seed.markdown_body,
                seed.frontmatter_json,
            )
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

            sqlx::query!(
                r#"
                UPDATE skills
                SET latest_revision_id = $1,
                    title = $3,
                    description = $4,
                    tags = $5,
                    updated_at = now()
                WHERE id = $2
                  AND latest_revision_id IS DISTINCT FROM $1
                  AND EXISTS (SELECT 1 FROM skill_revisions WHERE id = $1 AND skill_id = $2)
                "#,
                seed.revision_id,
                seed.skill_id,
                seed.title,
                seed.description,
                &seed.tags,
            )
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;
        }
        tx.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    async fn is_team_member(
        &self,
        user_id: &str,
        team_id: Uuid,
    ) -> Result<bool, SkillRegistryError> {
        sqlx::query_scalar!(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM team_user WHERE user_id = $1 AND team_id = $2
            ) AS "member!"
            "#,
            user_id,
            team_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)
    }

    async fn list_skills(
        &self,
        user_id: &str,
        query: &ListRegisteredSkillsQuery,
    ) -> Result<ListRegisteredSkillsResponse, SkillRegistryError> {
        let scope_filter = query.scope_kind.map(SkillScopeKind::as_str);
        let search_pattern = query.query.as_deref().map(like_pattern);
        let rows = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT
                s.id,
                s.slug,
                s.scope_kind,
                s.owner_user_id,
                s.owner_team_id,
                s.extension_package_id,
                s.forked_from_skill_id,
                s.title,
                s.description,
                s.tags,
                r.id AS latest_revision_id,
                r.revision_number AS latest_revision_number,
                r.content_sha256 AS latest_content_sha256,
                COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE) AS "effective_enabled!",
                COALESCE(ui.pinned_revision_id, ti.pinned_revision_id) AS effective_pinned_revision_id,
                (
                    SELECT COUNT(*) FROM skill_bindings sb
                    WHERE sb.skill_id = s.id AND sb.created_by = $1
                ) AS "active_bindings_count!",
                s.created_at,
                s.updated_at,
                s.archived_at
            FROM skills s
            JOIN skill_revisions r ON r.id = s.latest_revision_id
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            LEFT JOIN skill_installations ui
                ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
            LEFT JOIN LATERAL (
                SELECT si.enabled, si.pinned_revision_id
                FROM skill_installations si
                WHERE si.skill_id = s.id
                  AND si.installer_kind = 'team'
                  AND si.team_id IN (SELECT team_id FROM caller_teams)
                ORDER BY si.updated_at DESC
                LIMIT 1
            ) ti ON TRUE
            WHERE (
                s.scope_kind IN ('system', 'extension')
                OR (s.scope_kind = 'personal' AND s.owner_user_id = $1)
                OR (s.scope_kind = 'team' AND s.owner_team_id IN (SELECT team_id FROM caller_teams))
            )
              AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
              AND ($2::boolean OR s.archived_at IS NULL)
              AND ($3::text IS NULL OR s.scope_kind = $3)
              AND ($4::uuid IS NULL OR s.owner_team_id = $4)
              AND ($5::text IS NULL OR $5 = ANY(s.tags))
              AND (
                  $6::text IS NULL
                  OR lower(s.title) LIKE $6
                  OR lower(s.slug) LIKE $6
                  OR lower(s.description) LIKE $6
                  OR EXISTS (SELECT 1 FROM unnest(s.tags) AS t WHERE lower(t) LIKE $6)
              )
              AND (NOT $7::boolean OR COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE))
            ORDER BY
                CASE s.scope_kind
                    WHEN 'personal' THEN 0
                    WHEN 'team' THEN 1
                    WHEN 'extension' THEN 2
                    ELSE 3
                END ASC,
                s.updated_at DESC,
                s.slug ASC
            LIMIT 500
            "#,
            user_id,
            query.include_archived.unwrap_or(false),
            scope_filter,
            query.team_id,
            query.tag.as_deref(),
            search_pattern.as_deref(),
            query.enabled_only.unwrap_or(false),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(RegisteredSkillSummary {
                id: row.id,
                slug: row.slug,
                scope_kind: SkillScopeKind::parse_db(&row.scope_kind)?,
                owner_user_id: row.owner_user_id,
                owner_team_id: row.owner_team_id,
                extension_package_id: row.extension_package_id,
                forked_from_skill_id: row.forked_from_skill_id,
                title: row.title,
                description: row.description,
                tags: row.tags,
                latest_revision_id: row.latest_revision_id,
                latest_revision_number: row.latest_revision_number,
                latest_content_sha256: row.latest_content_sha256,
                enabled: row.effective_enabled,
                pinned_revision_id: row.effective_pinned_revision_id,
                active_bindings_count: row.active_bindings_count,
                created_at: row.created_at,
                updated_at: row.updated_at,
                archived_at: row.archived_at,
            });
        }
        Ok(ListRegisteredSkillsResponse { items })
    }

    async fn get_skill_detail(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<Option<RegisteredSkillDetail>, SkillRegistryError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let detail = fetch_skill_detail_tx(&mut tx, user_id, skill_id).await?;
        tx.commit().await.map_err(map_db_error)?;
        Ok(detail)
    }

    async fn resolve_accessible_skill_by_slug(
        &self,
        user_id: &str,
        slug: &str,
    ) -> Result<Option<Uuid>, SkillRegistryError> {
        sqlx::query_scalar!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT s.id
            FROM skills s
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            WHERE s.slug = $2
              AND s.archived_at IS NULL
              AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
              AND (
                  s.scope_kind IN ('system', 'extension')
                  OR (s.scope_kind = 'personal' AND s.owner_user_id = $1)
                  OR (s.scope_kind = 'team' AND s.owner_team_id IN (SELECT team_id FROM caller_teams))
              )
            ORDER BY
                CASE s.scope_kind
                    WHEN 'personal' THEN 0
                    WHEN 'team' THEN 1
                    WHEN 'extension' THEN 2
                    ELSE 3
                END ASC,
                s.updated_at DESC
            LIMIT 1
            "#,
            user_id,
            slug,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)
    }

    async fn insert_skill(
        &self,
        record: &NewSkillRecord,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let now = Utc::now();

        sqlx::query!(
            r#"
            INSERT INTO skills (
                id, slug, scope_kind, owner_user_id, owner_team_id, forked_from_skill_id,
                title, description, tags, latest_revision_id, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)
            "#,
            record.skill_id,
            record.slug,
            record.scope_kind.as_str(),
            record.owner_user_id.as_deref(),
            record.owner_team_id,
            record.forked_from_skill_id,
            record.title,
            record.description,
            &record.tags,
            record.revision_id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        sqlx::query!(
            r#"
            INSERT INTO skill_revisions (
                id, skill_id, revision_number, content_sha256, markdown_body,
                frontmatter_json, created_by, created_at
            )
            VALUES ($1, $2, 1, $3, $4, $5, $6, $7)
            "#,
            record.revision_id,
            record.skill_id,
            record.content_sha256,
            record.markdown_body,
            record.frontmatter_json,
            record.created_by,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let detail = fetch_skill_detail_tx(&mut tx, &record.created_by, record.skill_id)
            .await?
            .ok_or_else(|| {
                SkillRegistryError::Internal(anyhow::anyhow!("failed to read newly inserted skill"))
            })?;
        tx.commit().await.map_err(map_db_error)?;
        Ok(detail)
    }

    async fn update_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
        plan: &SkillUpdatePlan,
    ) -> Result<RegisteredSkillDetail, SkillRegistryError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        let now = Utc::now();

        // Lock the skill so concurrent edits number their revisions in turn.
        sqlx::query_scalar!("SELECT id FROM skills WHERE id = $1 FOR UPDATE", skill_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(map_db_error)?
            .ok_or(SkillRegistryError::NotFound)?;

        let new_revision_id = if let Some(rev) = &plan.new_revision {
            match &rev.body {
                NewRevisionBody::Replaced {
                    markdown_body,
                    content_sha256,
                } => {
                    sqlx::query!(
                        r#"
                INSERT INTO skill_revisions (
                    id, skill_id, revision_number, content_sha256, markdown_body,
                    frontmatter_json, created_by, created_at
                )
                SELECT $1, $2, COALESCE(MAX(revision_number), 0) + 1, $3, $4, $5, $6, $7
                FROM skill_revisions
                WHERE skill_id = $2
                "#,
                        rev.revision_id,
                        skill_id,
                        content_sha256,
                        markdown_body,
                        rev.frontmatter_json,
                        rev.created_by,
                        now,
                    )
                    .execute(&mut *tx)
                    .await
                }
                // A separate statement after the lock, so it sees an edit that
                // committed while this one waited.
                NewRevisionBody::Latest => {
                    sqlx::query!(
                        r#"
                        INSERT INTO skill_revisions (
                            id, skill_id, revision_number, content_sha256, markdown_body,
                            frontmatter_json, created_by, created_at
                        )
                        SELECT $1, latest.skill_id, latest.revision_number + 1,
                               latest.content_sha256, latest.markdown_body, $3, $4, $5
                        FROM skill_revisions latest
                        WHERE latest.skill_id = $2
                        ORDER BY latest.revision_number DESC
                        LIMIT 1
                        "#,
                        rev.revision_id,
                        skill_id,
                        rev.frontmatter_json,
                        rev.created_by,
                        now,
                    )
                    .execute(&mut *tx)
                    .await
                }
            }
            .map_err(map_db_error)?;
            Some(rev.revision_id)
        } else {
            None
        };

        sqlx::query!(
            r#"
            UPDATE skills
            SET
                slug = COALESCE($2, slug),
                title = COALESCE($3, title),
                description = COALESCE($4, description),
                tags = COALESCE($5, tags),
                latest_revision_id = COALESCE($6, latest_revision_id),
                updated_at = $7
            WHERE id = $1
            "#,
            skill_id,
            plan.slug.as_deref(),
            plan.title.as_deref(),
            plan.description.as_deref(),
            plan.tags.as_deref(),
            new_revision_id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        let detail = fetch_skill_detail_tx(&mut tx, user_id, skill_id)
            .await?
            .ok_or(SkillRegistryError::NotFound)?;
        tx.commit().await.map_err(map_db_error)?;
        Ok(detail)
    }

    async fn archive_skill(
        &self,
        _user_id: &str,
        skill_id: Uuid,
    ) -> Result<ArchiveRegisteredSkillResponse, SkillRegistryError> {
        let now = Utc::now();
        let res = sqlx::query!(
            "UPDATE skills SET archived_at = $2, updated_at = $2 WHERE id = $1",
            skill_id,
            now,
        )
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        if res.rows_affected() == 0 {
            return Err(SkillRegistryError::NotFound);
        }
        Ok(ArchiveRegisteredSkillResponse {
            skill_id,
            archived_at: now,
        })
    }

    async fn upsert_installation_toggle(
        &self,
        user_id: &str,
        skill_id: Uuid,
        team_id: Option<Uuid>,
        enabled: bool,
        pinned_revision_id: Option<Uuid>,
    ) -> Result<ToggleRegisteredSkillResponse, SkillRegistryError> {
        let now = Utc::now();
        let id = Uuid::now_v7();
        let pinned = if let Some(team_id) = team_id {
            sqlx::query_scalar!(
                r#"
                INSERT INTO skill_installations (
                    id, skill_id, installer_kind, team_id, enabled, pinned_revision_id, updated_at
                )
                VALUES ($1, $2, 'team', $3, $4, $5, $6)
                ON CONFLICT (team_id, skill_id) WHERE installer_kind = 'team'
                DO UPDATE SET
                    enabled = EXCLUDED.enabled,
                    pinned_revision_id = COALESCE(EXCLUDED.pinned_revision_id, skill_installations.pinned_revision_id),
                    updated_at = EXCLUDED.updated_at
                RETURNING pinned_revision_id
                "#,
                id,
                skill_id,
                team_id,
                enabled,
                pinned_revision_id,
                now,
            )
            .fetch_one(&self.pool)
            .await
        } else {
            sqlx::query_scalar!(
                r#"
                INSERT INTO skill_installations (
                    id, skill_id, installer_kind, user_id, enabled, pinned_revision_id, updated_at
                )
                VALUES ($1, $2, 'user', $3, $4, $5, $6)
                ON CONFLICT (user_id, skill_id) WHERE installer_kind = 'user'
                DO UPDATE SET
                    enabled = EXCLUDED.enabled,
                    pinned_revision_id = COALESCE(EXCLUDED.pinned_revision_id, skill_installations.pinned_revision_id),
                    updated_at = EXCLUDED.updated_at
                RETURNING pinned_revision_id
                "#,
                id,
                skill_id,
                user_id,
                enabled,
                pinned_revision_id,
                now,
            )
            .fetch_one(&self.pool)
            .await
        }
        .map_err(map_db_error)?;

        Ok(ToggleRegisteredSkillResponse {
            skill_id,
            enabled,
            pinned_revision_id: pinned,
            updated_at: now,
        })
    }

    async fn get_skill_revision(
        &self,
        skill_id: Uuid,
        revision_id: Uuid,
    ) -> Result<Option<SkillRevisionRecord>, SkillRegistryError> {
        sqlx::query_as!(
            SkillRevisionRecord,
            r#"
            SELECT id, skill_id, revision_number, content_sha256, markdown_body,
                   frontmatter_json, created_by, created_at
            FROM skill_revisions
            WHERE id = $2 AND skill_id = $1
            "#,
            skill_id,
            revision_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)
    }

    async fn list_bindings(
        &self,
        user_id: &str,
        query: &ListSkillBindingsQuery,
    ) -> Result<Vec<SkillBindingRecord>, SkillRegistryError> {
        let target_kind_filter = query.target_kind.map(SkillBindingTargetKind::as_str);
        // Bindings the caller made, and every binding on a target they manage.
        let rows = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT
                b.id,
                b.target_kind,
                b.target_id,
                b.skill_id,
                s.slug AS skill_slug,
                s.title AS skill_title,
                b.pinned_revision_id,
                r.revision_number AS pinned_revision_number,
                b.pinned_sha256,
                b.created_by,
                b.created_at
            FROM skill_bindings b
            JOIN skills s ON s.id = b.skill_id
            JOIN skill_revisions r ON r.id = b.pinned_revision_id
            WHERE ($2::text IS NULL OR b.target_kind = $2)
              AND ($3::text IS NULL OR b.target_id = $3)
              AND ($4::uuid IS NULL OR b.skill_id = $4)
              AND (
                  b.created_by = $1
                  OR (
                      b.target_kind = 'routine'
                      AND EXISTS (
                          SELECT 1 FROM scheduled_action sa
                          WHERE sa.id = b.target_id::uuid AND sa.owner = $1
                      )
                  )
                  OR (
                      b.target_kind IN ('agent', 'teammate')
                      AND EXISTS (
                          SELECT 1 FROM bots bt
                          WHERE bt.id = b.target_id::uuid
                            AND bt.deleted_at IS NULL
                            AND (
                                bt.owner_user_id = $1
                                OR bt.team_id IN (SELECT team_id FROM caller_teams)
                            )
                      )
                  )
              )
            ORDER BY b.created_at DESC
            LIMIT 500
            "#,
            user_id,
            target_kind_filter,
            query.target_id.as_deref(),
            query.skill_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let mut items = Vec::with_capacity(rows.len());
        for b in rows {
            items.push(SkillBindingRecord {
                id: b.id,
                target_kind: SkillBindingTargetKind::parse_db(&b.target_kind)?,
                target_id: b.target_id,
                skill_id: b.skill_id,
                skill_slug: b.skill_slug,
                skill_title: b.skill_title,
                pinned_revision_id: b.pinned_revision_id,
                pinned_revision_number: b.pinned_revision_number,
                pinned_sha256: b.pinned_sha256,
                created_by: b.created_by,
                created_at: b.created_at,
            });
        }
        Ok(items)
    }

    async fn upsert_binding(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
        skill_id: Uuid,
        pinned_revision_id: Uuid,
        pinned_sha256: &str,
    ) -> Result<SkillBindingRecord, SkillRegistryError> {
        let b = sqlx::query!(
            r#"
            WITH upserted AS (
                INSERT INTO skill_bindings (
                    id, target_kind, target_id, skill_id, pinned_revision_id, pinned_sha256,
                    created_by, created_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, now())
                ON CONFLICT (target_kind, target_id, skill_id)
                DO UPDATE SET
                    pinned_revision_id = EXCLUDED.pinned_revision_id,
                    pinned_sha256 = EXCLUDED.pinned_sha256,
                    created_by = EXCLUDED.created_by,
                    created_at = EXCLUDED.created_at
                RETURNING id, target_kind, target_id, skill_id, pinned_revision_id,
                          pinned_sha256, created_by, created_at
            )
            SELECT
                u.id AS "id!",
                u.target_kind AS "target_kind!",
                u.target_id AS "target_id!",
                u.skill_id AS "skill_id!",
                s.slug AS skill_slug,
                s.title AS skill_title,
                u.pinned_revision_id AS "pinned_revision_id!",
                r.revision_number AS pinned_revision_number,
                u.pinned_sha256 AS "pinned_sha256!",
                u.created_by AS "created_by!",
                u.created_at AS "created_at!"
            FROM upserted u
            JOIN skills s ON s.id = u.skill_id
            JOIN skill_revisions r ON r.id = u.pinned_revision_id
            "#,
            Uuid::now_v7(),
            target_kind.as_str(),
            target_id,
            skill_id,
            pinned_revision_id,
            pinned_sha256,
            user_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(SkillBindingRecord {
            id: b.id,
            target_kind: SkillBindingTargetKind::parse_db(&b.target_kind)?,
            target_id: b.target_id,
            skill_id: b.skill_id,
            skill_slug: b.skill_slug,
            skill_title: b.skill_title,
            pinned_revision_id: b.pinned_revision_id,
            pinned_revision_number: b.pinned_revision_number,
            pinned_sha256: b.pinned_sha256,
            created_by: b.created_by,
            created_at: b.created_at,
        })
    }

    async fn delete_binding(
        &self,
        user_id: &str,
        binding_id: Uuid,
    ) -> Result<bool, SkillRegistryError> {
        let res = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            DELETE FROM skill_bindings b
            WHERE b.id = $2
              AND (
                  b.created_by = $1
                  OR (
                      b.target_kind = 'routine'
                      AND EXISTS (
                          SELECT 1 FROM scheduled_action sa
                          WHERE sa.id = b.target_id::uuid AND sa.owner = $1
                      )
                  )
                  OR (
                      b.target_kind IN ('agent', 'teammate')
                      AND EXISTS (
                          SELECT 1 FROM bots bt
                          WHERE bt.id = b.target_id::uuid
                            AND (
                                bt.owner_user_id = $1
                                OR bt.team_id IN (SELECT team_id FROM caller_teams)
                            )
                      )
                  )
              )
            "#,
            user_id,
            binding_id,
        )
        .execute(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(res.rows_affected() > 0)
    }

    async fn append_session_journal(
        &self,
        user_id: &str,
        session_id: &str,
        skill_id: Uuid,
        revision_id: Uuid,
        action: SkillSessionAction,
        request_index: Option<i32>,
    ) -> Result<SkillSessionJournalEntry, SkillRegistryError> {
        let id = Uuid::now_v7();
        let created_at = sqlx::query_scalar!(
            r#"
            INSERT INTO skill_session_journal (
                id, session_id, user_id, skill_id, revision_id, action, request_index, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, clock_timestamp())
            RETURNING created_at
            "#,
            id,
            session_id,
            user_id,
            skill_id,
            revision_id,
            action.as_str(),
            request_index,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(SkillSessionJournalEntry {
            id,
            session_id: session_id.to_string(),
            skill_id,
            revision_id,
            action,
            request_index,
            created_at,
        })
    }

    async fn list_unimported_legacy_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<LegacySkillDocument>, SkillRegistryError> {
        let rows = sqlx::query!(
            r#"
            SELECT d.id AS "id!", d.name AS "name!", sd.description AS "description?"
            FROM "Document" d
            JOIN document_sub_type st ON st.document_id = d.id AND st.sub_type = 'skill'
            LEFT JOIN skill_description sd ON sd.document_id = d.id
            WHERE d.owner = $1
              AND d."deletedAt" IS NULL
              AND d."fileType" = 'md'
              AND NOT EXISTS (SELECT 1 FROM skills s WHERE s.id::text = d.id)
            ORDER BY d."updatedAt" DESC
            LIMIT $2
            "#,
            user_id,
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                Some(LegacySkillDocument {
                    document_id: Uuid::parse_str(&row.id).ok()?,
                    title: row.name,
                    description: row.description.unwrap_or_default(),
                })
            })
            .collect())
    }

    async fn list_session_journal_rows(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<Vec<StoredSessionJournalRow>, SkillRegistryError> {
        let rows = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT
                j.id,
                j.session_id,
                j.skill_id,
                j.revision_id,
                j.action,
                j.request_index,
                j.created_at,
                s.slug,
                s.title,
                s.description,
                s.scope_kind,
                s.archived_at,
                r.revision_number,
                r.content_sha256,
                r.markdown_body,
                COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
                    AND COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE)
                    AS "runtime_enabled!",
                (
                    s.scope_kind = 'team'
                    AND NOT EXISTS (SELECT 1 FROM caller_teams ct WHERE ct.team_id = s.owner_team_id)
                ) AS "left_owning_team!"
            FROM skill_session_journal j
            JOIN skills s ON s.id = j.skill_id
            JOIN skill_revisions r ON r.id = j.revision_id
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            LEFT JOIN skill_installations ui
                ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
            LEFT JOIN LATERAL (
                SELECT si.enabled
                FROM skill_installations si
                WHERE si.skill_id = s.id
                  AND si.installer_kind = 'team'
                  AND si.team_id IN (SELECT team_id FROM caller_teams)
                ORDER BY si.updated_at DESC
                LIMIT 1
            ) ti ON TRUE
            WHERE j.session_id = $2
              AND j.user_id = $1
            ORDER BY j.created_at ASC, j.id ASC
            LIMIT 2000
            "#,
            user_id,
            session_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(StoredSessionJournalRow {
                entry: SkillSessionJournalEntry {
                    id: row.id,
                    session_id: row.session_id,
                    skill_id: row.skill_id,
                    revision_id: row.revision_id,
                    action: SkillSessionAction::parse_db(&row.action)?,
                    request_index: row.request_index,
                    created_at: row.created_at,
                },
                slug: row.slug,
                title: row.title,
                description: row.description,
                scope_kind: SkillScopeKind::parse_db(&row.scope_kind)?,
                revision_number: row.revision_number,
                content_sha256: row.content_sha256,
                markdown_body: row.markdown_body,
                runtime_enabled: row.runtime_enabled,
                is_unavailable: row.archived_at.is_some() || row.left_owning_team,
            });
        }
        Ok(out)
    }

    async fn list_routable_skills(
        &self,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<RoutableSkill>, SkillRegistryError> {
        let rows = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT s.id, s.slug, s.title, s.description, s.updated_at
            FROM skills s
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            LEFT JOIN skill_installations ui
                ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
            LEFT JOIN LATERAL (
                SELECT si.enabled
                FROM skill_installations si
                WHERE si.skill_id = s.id
                  AND si.installer_kind = 'team'
                  AND si.team_id IN (SELECT team_id FROM caller_teams)
                ORDER BY si.updated_at DESC
                LIMIT 1
            ) ti ON TRUE
            WHERE s.archived_at IS NULL
              AND s.latest_revision_id IS NOT NULL
              AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
              AND (
                  s.scope_kind IN ('system', 'extension')
                  OR (s.scope_kind = 'personal' AND s.owner_user_id = $1)
                  OR (s.scope_kind = 'team' AND s.owner_team_id IN (SELECT team_id FROM caller_teams))
              )
              AND COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE)
            ORDER BY s.updated_at DESC, s.id ASC
            LIMIT $2
            "#,
            user_id,
            limit,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(rows
            .into_iter()
            .map(|row| RoutableSkill {
                id: row.id,
                slug: row.slug,
                title: row.title,
                description: row.description,
                updated_at: row.updated_at,
            })
            .collect())
    }

    async fn get_runtime_skill(
        &self,
        user_id: &str,
        skill_id: Uuid,
    ) -> Result<Option<StoredRuntimeSkill>, SkillRegistryError> {
        let row = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT s.id, s.slug, s.title, r.id AS revision_id, r.markdown_body, r.content_sha256
            FROM skills s
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            LEFT JOIN skill_installations ui
                ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
            LEFT JOIN LATERAL (
                SELECT si.pinned_revision_id
                FROM skill_installations si
                WHERE si.skill_id = s.id
                  AND si.installer_kind = 'team'
                  AND si.team_id IN (SELECT team_id FROM caller_teams)
                ORDER BY si.updated_at DESC
                LIMIT 1
            ) ti ON TRUE
            JOIN skill_revisions r
                ON r.id = COALESCE(ui.pinned_revision_id, ti.pinned_revision_id, s.latest_revision_id)
               AND r.skill_id = s.id
            WHERE s.id = $2
              AND s.archived_at IS NULL
              AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
              AND (
                  s.scope_kind IN ('system', 'extension')
                  OR (s.scope_kind = 'personal' AND s.owner_user_id = $1)
                  OR (s.scope_kind = 'team' AND s.owner_team_id IN (SELECT team_id FROM caller_teams))
              )
            "#,
            user_id,
            skill_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(row.map(|row| StoredRuntimeSkill {
            content: RuntimeSkillContent {
                skill_id: row.id,
                slug: row.slug,
                title: row.title,
                revision_id: row.revision_id,
                markdown_body: row.markdown_body,
            },
            content_sha256: row.content_sha256,
        }))
    }

    async fn list_bound_skills(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> Result<Vec<StoredBoundSkill>, SkillRegistryError> {
        let rows = sqlx::query!(
            r#"
            WITH caller_teams AS (
                SELECT team_id FROM team_user WHERE user_id = $1
            )
            SELECT
                s.id,
                s.slug,
                s.title,
                r.id AS revision_id,
                b.pinned_sha256,
                r.markdown_body,
                r.content_sha256
            FROM skill_bindings b
            JOIN skills s ON s.id = b.skill_id
            JOIN skill_revisions r ON r.id = b.pinned_revision_id
            LEFT JOIN owner_global_defaults d
                ON d.area = 'skills' AND s.scope_kind IN ('system', 'extension')
            LEFT JOIN skill_installations ui
                ON ui.skill_id = s.id AND ui.installer_kind = 'user' AND ui.user_id = $1
            LEFT JOIN LATERAL (
                SELECT si.enabled
                FROM skill_installations si
                WHERE si.skill_id = s.id
                  AND si.installer_kind = 'team'
                  AND si.team_id IN (SELECT team_id FROM caller_teams)
                ORDER BY si.updated_at DESC
                LIMIT 1
            ) ti ON TRUE
            WHERE b.target_kind = $2
              AND b.target_id = $3
              AND s.archived_at IS NULL
              AND (s.scope_kind <> 'team' OR s.owner_team_id IN (SELECT team_id FROM caller_teams))
              AND COALESCE(NOT d.value -> 'unavailable' ? s.id::text, TRUE)
              AND COALESCE(ui.enabled, ti.enabled, NOT d.value -> 'off' ? s.id::text, TRUE)
            ORDER BY b.created_at ASC
            LIMIT 64
            "#,
            user_id,
            target_kind.as_str(),
            target_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(rows
            .into_iter()
            .map(|row| StoredBoundSkill {
                skill: BoundSkill {
                    skill_id: row.id,
                    slug: row.slug,
                    title: row.title,
                    revision_id: row.revision_id,
                    pinned_sha256: row.pinned_sha256,
                    markdown_body: row.markdown_body,
                },
                content_sha256: row.content_sha256,
            })
            .collect())
    }

    async fn can_manage_binding_target(
        &self,
        user_id: &str,
        target_kind: SkillBindingTargetKind,
        target_id: &str,
    ) -> Result<bool, SkillRegistryError> {
        let Ok(target_id) = Uuid::parse_str(target_id) else {
            return Ok(false);
        };
        match target_kind {
            SkillBindingTargetKind::Routine => sqlx::query_scalar!(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM scheduled_action WHERE id = $2 AND owner = $1
                ) AS "allowed!"
                "#,
                user_id,
                target_id,
            )
            .fetch_one(&self.pool)
            .await
            .map_err(map_db_error),
            SkillBindingTargetKind::Agent | SkillBindingTargetKind::Teammate => {
                sqlx::query_scalar!(
                    r#"
                    SELECT EXISTS (
                        SELECT 1 FROM bots bt
                        WHERE bt.id = $2
                          AND bt.deleted_at IS NULL
                          AND (
                              bt.owner_user_id = $1
                              OR bt.team_id IN (SELECT team_id FROM team_user WHERE user_id = $1)
                          )
                    ) AS "allowed!"
                    "#,
                    user_id,
                    target_id,
                )
                .fetch_one(&self.pool)
                .await
                .map_err(map_db_error)
            }
        }
    }
}
