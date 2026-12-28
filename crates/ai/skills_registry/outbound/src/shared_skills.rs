//! Skills offered to everyone that did not come with a release.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

/// The text and description of a system skill to store.
pub struct SharedSkill<'a> {
    /// Name the skill is called by, unique among system skills.
    pub slug: &'a str,
    /// Shown name.
    pub title: &'a str,
    /// What the skill does.
    pub description: &'a str,
    /// Lowercase tags.
    pub tags: &'a [String],
    /// Full text.
    pub markdown_body: &'a str,
    /// Frontmatter of the text.
    pub frontmatter: &'a Value,
    /// Digest of the text.
    pub sha256: &'a str,
    /// Author recorded on the revision.
    pub created_by: &'a str,
}

/// Adds a system skill with its first revision, or the next revision of
/// `existing`. Runs in the caller's transaction and returns the skill's id.
pub async fn write_shared_skill(
    conn: &mut PgConnection,
    existing: Option<Uuid>,
    skill: SharedSkill<'_>,
) -> Result<Uuid, sqlx::Error> {
    let skill_id = existing.unwrap_or_else(Uuid::now_v7);
    let revision_id = Uuid::now_v7();
    if existing.is_none() {
        sqlx::query!(
            "INSERT INTO skills (id, slug, scope_kind, title) VALUES ($1, $2, 'system', $3)",
            skill_id,
            skill.slug,
            skill.title,
        )
        .execute(&mut *conn)
        .await?;
    }
    sqlx::query!(
        "INSERT INTO skill_revisions
           (id, skill_id, revision_number, content_sha256, markdown_body, frontmatter_json,
            created_by)
         SELECT $1, $2, COALESCE(max(revision_number), 0) + 1, $3, $4, $5, $6
         FROM skill_revisions WHERE skill_id = $2",
        revision_id,
        skill_id,
        skill.sha256,
        skill.markdown_body,
        skill.frontmatter,
        skill.created_by,
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE skills SET latest_revision_id = $2, title = $3, description = $4, tags = $5,
                           updated_at = now()
         WHERE id = $1",
        skill_id,
        revision_id,
        skill.title,
        skill.description,
        skill.tags,
    )
    .execute(conn)
    .await?;
    Ok(skill_id)
}
