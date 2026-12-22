use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;

/// Every owner reads this language, and every bot is Max.
pub(in crate::scheduling) struct Reading(pub(in crate::scheduling) Wording);

#[async_trait::async_trait]
impl Readers for Reading {
    async fn wording(&self, _: &RoxUserIdStr<'static>) -> Wording {
        self.0
    }

    async fn bot(&self, bot: BotId) -> Option<PingAgent> {
        Some(PingAgent {
            id: bot.as_uuid(),
            name: "Max".to_owned(),
            avatar_url: None,
        })
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_owner_reads_their_own_language_or_their_teams(pool: PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            SELECT ('00000000-0000-0000-0000-00000000000' || n)::uuid, 'u' || n,
                   'u' || n || '@example.com', 's' || n
            FROM generate_series(1, 3) AS n;
        INSERT INTO "User" (id, email, rox_user_id, language)
            SELECT 'macro|u' || n || '@example.com', 'u' || n || '@example.com',
                   ('00000000-0000-0000-0000-00000000000' || n)::uuid,
                   CASE n WHEN 1 THEN 'ru' WHEN 2 THEN 'de' END
            FROM generate_series(1, 3) AS n;
        INSERT INTO team (id, name, owner_id, language)
            VALUES ('00000000-0000-0000-0000-0000000000aa', 'Team', 'macro|u3@example.com', 'ru');
        INSERT INTO team_user (user_id, team_id, team_role)
            SELECT 'macro|u' || n || '@example.com', '00000000-0000-0000-0000-0000000000aa', 'member'
            FROM generate_series(2, 3) AS n;
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let readers = PgReaders(pool);
    for (user, wording) in [
        ("macro|u1@example.com", Wording::Russian),
        // Their own choice, though there is no text in it, not their team's.
        ("macro|u2@example.com", Wording::English),
        ("macro|u3@example.com", Wording::Russian),
        ("macro|nobody@example.com", Wording::English),
    ] {
        let owner = RoxUserIdStr::parse_from_str(user).unwrap();
        assert_eq!(readers.wording(&owner).await, wording, "{user}");
    }
}
