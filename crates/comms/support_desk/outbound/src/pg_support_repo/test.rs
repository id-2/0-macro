use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_user_id::user_id::RoxUserIdStr;
use sqlx::PgPool;
use support_desk_core::{
    models::{SupportError, SupportSettings},
    ports::SupportRepo,
    service::{NoPresence, ProvisionOutcome, SupportDeskService},
};
use uuid::Uuid;

use super::PgSupportRepo;

const SUPPORT: &str = "macro|support@example.com";
const OPERATOR: &str = "macro|operator@example.com";
const ANNA: &str = "macro|anna@example.com";
const BORIS: &str = "macro|boris@example.com";
const VERA: &str = "macro|vera@example.com";

fn user(id: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(id.to_owned()).expect("valid user id")
}

fn desk(pool: &PgPool) -> SupportDeskService<PgSupportRepo, NoPresence> {
    let settings = SupportSettings::parse("support@example.com", "operator@example.com")
        .expect("valid settings");
    SupportDeskService::new(Some(settings), PgSupportRepo::new(pool.clone()), NoPresence)
}

async fn insert_user(pool: &PgPool, id: &str) {
    let rox_user_id = Uuid::now_v7();
    let email = id.trim_start_matches("macro|");
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)"#,
    )
    .bind(rox_user_id)
    .bind(email)
    .execute(pool)
    .await
    .expect("rox_user should insert");
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $2, $3)"#)
        .bind(id)
        .bind(email)
        .bind(rox_user_id)
        .execute(pool)
        .await
        .expect("user should insert");
}

async fn insert_team(pool: &PgPool, name: &str, members: &[&str]) -> Uuid {
    let team_id = Uuid::now_v7();
    sqlx::query("INSERT INTO team (id, name, owner_id) VALUES ($1, $2, $3)")
        .bind(team_id)
        .bind(name)
        .bind(members[0])
        .execute(pool)
        .await
        .expect("team should insert");
    for (index, member) in members.iter().enumerate() {
        join_team(
            pool,
            team_id,
            member,
            if index == 0 { "owner" } else { "member" },
        )
        .await;
    }
    team_id
}

async fn join_team(pool: &PgPool, team_id: Uuid, member: &str, role: &str) {
    sqlx::query(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, $3::team_role)",
    )
    .bind(member)
    .bind(team_id)
    .bind(role)
    .execute(pool)
    .await
    .expect("team_user should insert");
}

async fn insert_message(pool: &PgPool, channel_id: Uuid, sender: &str, content: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO comms_messages (id, parent_entity_type, parent_entity_id, sender_id, content) VALUES ($1, 'channel', $2, $3, $4)",
    )
    .bind(id)
    .bind(channel_id.to_string())
    .bind(sender)
    .bind(content)
    .execute(pool)
    .await
    .expect("message should insert");
    id
}

/// Two workspaces with the same name, so only their ids tell them apart.
async fn two_workspaces(pool: &PgPool) -> (Uuid, Uuid) {
    for id in [SUPPORT, OPERATOR, ANNA, BORIS, VERA] {
        insert_user(pool, id).await;
    }
    (
        insert_team(pool, "Studio", &[ANNA, BORIS]).await,
        insert_team(pool, "Studio", &[VERA]).await,
    )
}

async fn personal_channel_of(pool: &PgPool, person: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT channel_id FROM support_channel WHERE user_id = $1")
        .bind(person)
        .fetch_optional(pool)
        .await
        .expect("personal support channel")
}

async fn run(pool: &PgPool, sql: &str) {
    sqlx::raw_sql(sql).execute(pool).await.expect("fixture SQL");
}

async fn channel_of(pool: &PgPool, team_id: Uuid) -> Uuid {
    sqlx::query_scalar("SELECT channel_id FROM support_channel WHERE team_id = $1")
        .bind(team_id)
        .fetch_one(pool)
        .await
        .expect("team should have a support channel")
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn every_workspace_gets_one_channel_with_its_people_and_support(pool: PgPool) {
    let (first, second) = two_workspaces(&pool).await;
    let desk = desk(&pool);

    let outcome = desk.provision().await.expect("first round");
    assert_eq!(outcome.created, 2);
    assert_eq!(
        desk.provision().await.expect("second round"),
        ProvisionOutcome::default()
    );

    let (first, second) = (
        channel_of(&pool, first).await,
        channel_of(&pool, second).await,
    );
    assert_ne!(first, second);
    let repo = PgSupportRepo::new(pool.clone());
    let mut people = repo.participants(first).await.expect("participants");
    people.sort_by_key(ToString::to_string);
    assert_eq!(people, [user(ANNA), user(BORIS), user(SUPPORT)]);
    let name: String = sqlx::query_scalar("SELECT name FROM comms_channels WHERE id = $1")
        .bind(first)
        .fetch_one(&pool)
        .await
        .expect("channel name");
    assert_eq!(name, "Служба поддержки x Studio");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn rights_stop_at_the_channel_in_both_directions(pool: PgPool) {
    let (first, second) = two_workspaces(&pool).await;
    let desk = desk(&pool);
    desk.provision().await.expect("provision");
    let (first, second) = (
        channel_of(&pool, first).await,
        channel_of(&pool, second).await,
    );
    let now = chrono::Utc::now();

    // A member sees the people of their own channel and of no other.
    assert_eq!(
        desk.participants(&user(ANNA), first, now)
            .await
            .expect("own channel")
            .len(),
        3
    );
    assert!(matches!(
        desk.participants(&user(ANNA), second, now).await,
        Err(SupportError::NotFound)
    ));
    // A member is not an operator, not even in their own channel.
    assert!(matches!(
        desk.list(&user(ANNA)).await,
        Err(SupportError::NotFound)
    ));
    assert!(matches!(
        desk.open(&user(ANNA), first).await,
        Err(SupportError::NotFound)
    ));

    // An operator opens support channels and no other channel.
    assert_eq!(desk.list(&user(OPERATOR)).await.expect("operator").len(), 2);
    desk.open(&user(OPERATOR), second)
        .await
        .expect("support channel");
    let private = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO comms_channels (id, name, owner_id, channel_type) VALUES ($1, 'Private', $2, 'private')",
    )
    .bind(private)
    .bind(ANNA)
    .execute(&pool)
    .await
    .expect("private channel");
    assert!(matches!(
        desk.open(&user(OPERATOR), private).await,
        Err(SupportError::NotFound)
    ));

    // Support joins the channel only: no workspace, and the operator neither.
    let memberships: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM team_user WHERE user_id IN ($1, $2)")
            .bind(SUPPORT)
            .bind(OPERATOR)
            .fetch_one(&pool)
            .await
            .expect("memberships");
    assert_eq!(memberships, 0);
    let seats: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM comms_channel_participants WHERE user_id = $1")
            .bind(OPERATOR)
            .fetch_one(&pool)
            .await
            .expect("seats");
    assert_eq!(seats, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn unread_counts_what_members_wrote_since_the_operator_read(pool: PgPool) {
    let (team_id, _) = two_workspaces(&pool).await;
    let desk = desk(&pool);
    desk.provision().await.expect("provision");
    let channel_id = channel_of(&pool, team_id).await;
    insert_message(&pool, channel_id, ANNA, "How do I invite someone?").await;
    let reply = insert_message(&pool, channel_id, SUPPORT, "In Settings.").await;

    let listed = desk.list(&user(OPERATOR)).await.expect("list");
    // The channel with the latest message comes first.
    assert_eq!(listed[0].channel_id, channel_id);
    assert_eq!(listed[0].team_id, Some(team_id));
    assert_eq!(listed[0].unread_count, 1);
    assert_eq!(listed[0].member_count, 2);
    assert_eq!(
        listed[0].last_message.as_ref().map(|m| m.content.as_str()),
        Some("In Settings.")
    );
    assert_eq!(listed[1].unread_count, 0);

    let channel = desk.open(&user(OPERATOR), channel_id).await.expect("open");
    desk.record_reply(&channel, reply).await.expect("author");
    desk.mark_read(&channel).await.expect("read");
    let listed = desk.list(&user(OPERATOR)).await.expect("list");
    assert_eq!(listed[0].unread_count, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn membership_and_name_follow_the_workspace(pool: PgPool) {
    let (team_id, archived) = two_workspaces(&pool).await;
    let desk = desk(&pool);
    desk.provision().await.expect("provision");
    let channel_id = channel_of(&pool, team_id).await;

    sqlx::query("UPDATE team SET name = 'Atelier' WHERE id = $1")
        .bind(team_id)
        .execute(&pool)
        .await
        .expect("rename");
    sqlx::query("UPDATE team SET archived_at = now() WHERE id = $1")
        .bind(archived)
        .execute(&pool)
        .await
        .expect("archive");
    insert_user(&pool, "macro|gleb@example.com").await;
    join_team(&pool, team_id, "macro|gleb@example.com", "member").await;

    let outcome = desk.provision().await.expect("next round");
    assert_eq!(
        outcome,
        ProvisionOutcome {
            created: 1,
            joined: 1,
            renamed: 1
        }
    );
    // Same conversation under the new name.
    assert_eq!(channel_of(&pool, team_id).await, channel_id);
    // The archived workspace's member is on their own now.
    let mut names: Vec<_> = desk
        .list(&user(OPERATOR))
        .await
        .expect("list")
        .into_iter()
        .map(|channel| channel.team_name)
        .collect();
    names.sort();
    assert_eq!(names, ["Atelier", "vera"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_restored_workspace_gets_its_seats_back(pool: PgPool) {
    let (team_id, _) = two_workspaces(&pool).await;
    let desk = desk(&pool);
    desk.provision().await.expect("provision");
    let channel_id = channel_of(&pool, team_id).await;
    let repo = PgSupportRepo::new(pool.clone());
    // Archiving closes every seat; a former member's stays closed.
    sqlx::query("UPDATE comms_channel_participants SET left_at = now() WHERE channel_id = $1")
        .bind(channel_id)
        .execute(&pool)
        .await
        .expect("close seats");
    sqlx::query("DELETE FROM team_user WHERE user_id = $1")
        .bind(BORIS)
        .execute(&pool)
        .await
        .expect("leave the team");
    assert!(
        repo.participants(channel_id)
            .await
            .expect("empty")
            .is_empty()
    );

    assert_eq!(desk.provision().await.expect("next round").joined, 2);
    let mut people = repo.participants(channel_id).await.expect("participants");
    people.sort_by_key(ToString::to_string);
    assert_eq!(people, [user(ANNA), user(SUPPORT)]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_support_account_is_made_once_and_cannot_sign_in(pool: PgPool) {
    insert_user(&pool, ANNA).await;
    insert_team(&pool, "Studio", &[ANNA]).await;

    // Two instances start their first round together.
    let (one, two) = (desk(&pool), desk(&pool));
    let (one, two) = tokio::join!(one.provision(), two.provision());
    assert_eq!(one.expect("one").created + two.expect("two").created, 1);

    let (name, email, verified, agent): (String, String, bool, bool) = sqlx::query_as(
        r#"
        SELECT i.first_name, v.email, v.is_verified, u."isAgent"
        FROM "User" u
        JOIN rox_user_info i ON i.rox_user_id = u.rox_user_id
        JOIN rox_user_email_verification v ON v.rox_user_id = u.rox_user_id
        WHERE u.id = $1
        "#,
    )
    .bind(SUPPORT)
    .fetch_one(&pool)
    .await
    .expect("one support account");
    assert_eq!(name, "Служба поддержки Rox");
    assert_eq!(
        (email.as_str(), verified, agent),
        ("support@example.com", true, false)
    );
    let accounts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM account_user_links")
        .fetch_one(&pool)
        .await
        .expect("accounts");
    assert_eq!(accounts, 0);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_person_without_a_workspace_gets_their_own_channel(pool: PgPool) {
    for id in [ANNA, BORIS, VERA] {
        insert_user(&pool, id).await;
    }
    run(
        &pool,
        "UPDATE rox_user SET username = 'boris.k', mailbox_handle_claimed_at = now()
         WHERE email = 'boris@example.com'",
    )
    .await;
    insert_team(&pool, "Studio", &[VERA]).await;
    let desk = desk(&pool);

    assert_eq!(desk.provision().await.expect("first round").created, 3);
    assert_eq!(
        desk.provision().await.expect("second round"),
        ProvisionOutcome::default()
    );

    assert_eq!(personal_channel_of(&pool, VERA).await, None);
    let channel_id = personal_channel_of(&pool, BORIS).await.expect("channel");
    let repo = PgSupportRepo::new(pool.clone());
    let mut people = repo.participants(channel_id).await.expect("participants");
    people.sort_by_key(ToString::to_string);
    assert_eq!(people, [user(BORIS), user(SUPPORT)]);
    let (name, kind): (String, String) =
        sqlx::query_as("SELECT name, channel_type::text FROM comms_channels WHERE id = $1")
            .bind(channel_id)
            .fetch_one(&pool)
            .await
            .expect("channel");
    assert_eq!(
        (name.as_str(), kind.as_str()),
        ("Служба поддержки x boris.k", "private")
    );

    // What they write reaches the operator, and nobody else can open it.
    insert_message(&pool, channel_id, BORIS, "Hello").await;
    let listed = desk.list(&user(OPERATOR)).await.expect("list");
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].channel_id, channel_id);
    assert_eq!(listed[0].team_id, None);
    assert_eq!(listed[0].team_handle, "boris.k");
    assert_eq!((listed[0].member_count, listed[0].unread_count), (1, 1));
    desk.open(&user(OPERATOR), channel_id).await.expect("open");
    assert!(matches!(
        desk.participants(&user(ANNA), channel_id, chrono::Utc::now())
            .await,
        Err(SupportError::NotFound)
    ));

    // Leaving does not cut a person off from support.
    run(
        &pool,
        "UPDATE comms_channel_participants SET left_at = now()",
    )
    .await;
    desk.provision().await.expect("next round");
    assert_eq!(
        repo.participants(channel_id)
            .await
            .expect("participants")
            .len(),
        2
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_workspace_channel_comes_first_for_someone_who_joins_later(pool: PgPool) {
    insert_user(&pool, ANNA).await;
    insert_user(&pool, BORIS).await;
    let desk = desk(&pool);
    desk.provision().await.expect("on their own");
    let repo = PgSupportRepo::new(pool.clone());
    let own = personal_channel_of(&pool, BORIS).await;
    assert_eq!(
        repo.channel_of_member(&user(BORIS)).await.expect("own"),
        own
    );

    let team_id = insert_team(&pool, "Studio", &[ANNA, BORIS]).await;
    desk.provision().await.expect("in a workspace");
    let shared = channel_of(&pool, team_id).await;
    assert_eq!(
        repo.channel_of_member(&user(BORIS)).await.expect("shared"),
        Some(shared)
    );
    // The earlier conversation stays.
    assert_eq!(personal_channel_of(&pool, BORIS).await, own);
    assert!(
        repo.is_support_channel(own.expect("channel"))
            .await
            .expect("still support")
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn accounts_that_are_not_people_get_no_channel(pool: PgPool) {
    for name in [
        "operator",
        "agent",
        "mailbox",
        "unfinished",
        "closed",
        "disabled",
        "linked",
        "real",
    ] {
        insert_user(&pool, &format!("macro|{name}@example.com")).await;
    }
    run(
        &pool,
        r#"
        UPDATE "User" SET "isAgent" = TRUE WHERE email = 'agent@example.com';
        INSERT INTO promoted_shared_mailboxes (rox_id) VALUES ('macro|mailbox@example.com');
        UPDATE rox_user SET signup_confirmed = FALSE WHERE email = 'unfinished@example.com';
        INSERT INTO enterprise_member_state (rox_user_id, disabled_at)
        VALUES ('macro|disabled@example.com', now());
        INSERT INTO accounts (id, status) VALUES
            ('00000000-0000-0000-0000-000000000001', 'closed'),
            ('00000000-0000-0000-0000-000000000002', 'active');
        INSERT INTO account_user_links (account_id, user_profile_id, is_primary) VALUES
            ('00000000-0000-0000-0000-000000000001', 'macro|closed@example.com', TRUE),
            ('00000000-0000-0000-0000-000000000002', 'macro|real@example.com', TRUE),
            ('00000000-0000-0000-0000-000000000002', 'macro|linked@example.com', FALSE);
        "#,
    )
    .await;

    assert_eq!(desk(&pool).provision().await.expect("round").created, 1);
    assert!(
        personal_channel_of(&pool, "macro|real@example.com")
            .await
            .is_some()
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_closed_account_keeps_its_seat_closed(pool: PgPool) {
    insert_user(&pool, ANNA).await;
    let desk = desk(&pool);
    desk.provision().await.expect("provision");
    run(
        &pool,
        "INSERT INTO accounts (id, status) VALUES ('00000000-0000-0000-0000-000000000001', 'closed');
         INSERT INTO account_user_links (account_id, user_profile_id, is_primary)
         VALUES ('00000000-0000-0000-0000-000000000001', 'macro|anna@example.com', TRUE);
         UPDATE comms_channel_participants SET left_at = now()
         WHERE user_id = 'macro|anna@example.com';",
    )
    .await;

    assert_eq!(desk.provision().await.expect("next round").joined, 0);
}
