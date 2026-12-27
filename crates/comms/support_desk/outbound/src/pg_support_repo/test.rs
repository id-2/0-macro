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
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2)"#,
    )
    .bind(rox_user_id)
    .bind(id)
    .execute(pool)
    .await
    .expect("rox_user should insert");
    sqlx::query(r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2)"#)
        .bind(id)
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
    assert_eq!(listed[0].team_id, team_id);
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
            created: 0,
            joined: 1,
            renamed: 1
        }
    );
    // Same conversation under the new name.
    assert_eq!(channel_of(&pool, team_id).await, channel_id);
    let listed = desk.list(&user(OPERATOR)).await.expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].team_name, "Atelier");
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
async fn nothing_is_created_without_the_support_account(pool: PgPool) {
    insert_user(&pool, ANNA).await;
    insert_team(&pool, "Studio", &[ANNA]).await;

    assert!(desk(&pool).provision().await.is_err());
    let channels: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM support_channel")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(channels, 0);
}
