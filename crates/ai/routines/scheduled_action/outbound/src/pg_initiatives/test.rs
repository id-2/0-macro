use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;
use crate::pg_bot_routines::test::insert_agent;
use crate::pg_scheduled_action_repo::test::{
    USER_A, USER_B, give_account, insert_user, set_account_status,
};

fn user(id: &'static str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(id).unwrap()
}

fn day(day: &str) -> NaiveDate {
    day.parse().unwrap()
}

/// A personal bot of `USER_A`, and an agent of theirs that isn't one.
async fn agents(pool: &PgPool) -> (BotId, BotId) {
    insert_user(pool, USER_A).await;
    insert_user(pool, USER_B).await;
    let bot = insert_agent(pool, USER_A, "ada", "in_memory").await;
    sqlx::query!(
        "UPDATE bots SET personal = TRUE WHERE id = $1",
        bot.as_uuid()
    )
    .execute(pool)
    .await
    .unwrap();
    let agent = insert_agent(pool, USER_A, "coder", "in_memory").await;
    (bot, agent)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn it_is_off_until_the_owner_turns_it_on(pool: PgPool) {
    let (bot, agent) = agents(&pool).await;
    let store = PgInitiatives::new(pool.clone());
    assert_eq!(
        store.get(&user(USER_A), bot).await.unwrap(),
        Some(Initiative::default())
    );
    assert!(store.enabled().await.unwrap().is_empty());
    assert!(!store.is_on(bot).await.unwrap());

    for (owner, id) in [(USER_B, bot), (USER_A, agent)] {
        assert_eq!(store.get(&user(owner), id).await.unwrap(), None);
        let set = store.set_enabled(&user(owner), id, true).await.unwrap();
        assert_eq!(set, None);
    }

    let on = store.set_enabled(&user(USER_A), bot, true).await.unwrap();
    assert!(on.unwrap().enabled);
    let enabled = store.enabled().await.unwrap();
    assert_eq!(enabled.len(), 1);
    assert_eq!(enabled[0].bot_id, bot);
    assert_eq!(enabled[0].owner, user(USER_A));

    let off = store.set_enabled(&user(USER_A), bot, false).await.unwrap();
    assert!(!off.unwrap().enabled);
    assert!(!store.is_on(bot).await.unwrap());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_day_is_taken_once_and_what_was_proposed_is_kept(pool: PgPool) {
    let (bot, _) = agents(&pool).await;
    let store = PgInitiatives::new(pool.clone());
    assert!(!store.take_day(bot, day("2026-09-22")).await.unwrap());
    store.set_enabled(&user(USER_A), bot, true).await.unwrap();
    assert!(store.take_day(bot, day("2026-09-22")).await.unwrap());
    assert!(!store.take_day(bot, day("2026-09-22")).await.unwrap());
    assert!(store.take_day(bot, day("2026-09-23")).await.unwrap());

    let at = "2026-09-23T13:00:00Z".parse().unwrap();
    store.proposed(bot, "Answer Bea", at).await.unwrap();
    let kept = store.enabled().await.unwrap().remove(0);
    assert_eq!(kept.last_day, Some(day("2026-09-23")));
    assert_eq!(kept.last_proposal.as_deref(), Some("Answer Bea"));
    let view = store.get(&user(USER_A), bot).await.unwrap().unwrap();
    assert_eq!(view.last_proposed_at, Some(at));
    assert_eq!(
        store.last_proposal(bot).await.unwrap().as_deref(),
        Some("Answer Bea")
    );

    store.delete_for_bot(bot).await.unwrap();
    assert_eq!(store.last_proposal(bot).await.unwrap(), None);
    assert!(!store.is_on(bot).await.unwrap());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_paused_or_deleted_bot_does_not_look(pool: PgPool) {
    let (bot, _) = agents(&pool).await;
    let store = PgInitiatives::new(pool.clone());
    store.set_enabled(&user(USER_A), bot, true).await.unwrap();
    for change in [
        "UPDATE bots SET paused_at = now(), paused_by = 'owner'",
        "UPDATE bots SET paused_at = NULL, paused_by = NULL, deleted_at = now()",
    ] {
        sqlx::query(change).execute(&pool).await.unwrap();
        assert!(store.enabled().await.unwrap().is_empty(), "{change}");
        assert!(!store.is_on(bot).await.unwrap(), "{change}");
        assert!(!store.take_day(bot, day("2026-09-22")).await.unwrap());
    }
    assert_eq!(store.get(&user(USER_A), bot).await.unwrap(), None);
}

/// Closing an account leaves its bots in place, so the closure itself has to
/// stop what they do on their own.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_closed_accounts_bot_does_not_look(pool: PgPool) {
    let (bot, _) = agents(&pool).await;
    let other = insert_agent(&pool, USER_B, "bea", "in_memory").await;
    sqlx::query!(
        "UPDATE bots SET personal = TRUE WHERE id = $1",
        other.as_uuid()
    )
    .execute(&pool)
    .await
    .unwrap();
    let account = give_account(&pool, USER_A, "active").await;
    give_account(&pool, USER_B, "active").await;
    let store = PgInitiatives::new(pool.clone());
    store.set_enabled(&user(USER_A), bot, true).await.unwrap();
    store.set_enabled(&user(USER_B), other, true).await.unwrap();
    assert_eq!(store.enabled().await.unwrap().len(), 2);

    set_account_status(&pool, account, "closed").await;

    let looking: Vec<_> = store
        .enabled()
        .await
        .unwrap()
        .into_iter()
        .map(|bot| bot.bot_id)
        .collect();
    assert_eq!(looking, [other]);
    // The round may have read it just before the closure.
    assert!(!store.is_on(bot).await.unwrap());
    assert!(!store.take_day(bot, day("2026-09-22")).await.unwrap());
    assert!(store.is_on(other).await.unwrap());
    assert!(store.take_day(other, day("2026-09-22")).await.unwrap());

    set_account_status(&pool, account, "active").await;
    assert!(store.is_on(bot).await.unwrap());
    assert!(store.take_day(bot, day("2026-09-22")).await.unwrap());
}
