//! Which language an owner is written to in.

pub use ai_toolset::action_policy::Wording;

/// The language `user` chose, or else their team did.
pub async fn wording_of(
    executor: impl sqlx::PgExecutor<'_>,
    user: &str,
) -> Result<Wording, sqlx::Error> {
    let language = sqlx::query_scalar!(
        r#"
        SELECT COALESCE(person.language, (
            SELECT team.language FROM team_user AS member
            JOIN team ON team.id = member.team_id
            WHERE member.user_id = person.id AND team.language IS NOT NULL
            LIMIT 1
        )) AS language
        FROM "User" AS person WHERE person.id = $1
        "#,
        user,
    )
    .fetch_optional(executor)
    .await?;
    Ok(Wording::of(language.flatten().as_deref()))
}
