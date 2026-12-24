use rox_db_migrator::ROX_DB_MIGRATIONS;
use scheduled_action_core::waiting_runs::WaitsForOwner;
use serde_json::json;

use super::*;
use crate::browser_access::test::{OWNER, Rig, rig};

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::try_from(OWNER.to_owned()).unwrap()
}

/// Open `browser` for the rig's bot in agent session `session`.
async fn open(rig: &Rig, browser: &str, session: Uuid) -> PgBrowserSessions {
    let store = PgBrowserSessions::new(rig.pool.clone());
    let id = store
        .announce(NewBrowser {
            bot: rig.bot,
            owner: &owner(),
            agent_session: session,
            run: None,
            price_per_hour_micros: 90_000,
        })
        .await
        .unwrap()
        .unwrap();
    assert!(
        store
            .opened(id, browser, &json!({ "id": browser }))
            .await
            .unwrap()
    );
    store
}

/// Nobody has asked for anything but help in a browser.
struct NoActions;

#[async_trait]
impl OwnerAnswers for NoActions {
    async fn of_run(&self, _: Uuid, _: DateTime<Utc>) -> anyhow::Result<Vec<AskedAction>> {
        Ok(Vec::new())
    }

    async fn routine_edited(&self, _: &RoxUserIdStr<'static>) -> anyhow::Result<RoutineEdited> {
        unreachable!("no routine is edited")
    }
}

/// Two instances may write one record: the later one reads it again. Another
/// bot of the same owner finds no such browser.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_record_is_its_bots_and_only_written_over_what_was_read(pool: PgPool) {
    let rig = rig(pool).await;
    let store = open(&rig, "browser-1", Uuid::from_u128(1)).await;
    let read = store.record(rig.bot, "browser-1").await.unwrap().unwrap();

    // A field of a newer release is kept as it is.
    let newer = json!({ "id": "browser-1", "fieldOfTomorrow": [1] });
    let write = async |revision| {
        store
            .write_record(rig.bot, "browser-1", &newer, Some(revision))
            .await
            .unwrap()
    };
    assert!(write(read.revision).await);
    assert!(!write(read.revision).await);
    let stored = store.record(rig.bot, "browser-1").await.unwrap().unwrap();
    assert_eq!(stored.record, newer);

    assert!(
        store
            .record(rig.sibling, "browser-1")
            .await
            .unwrap()
            .is_none()
    );
    assert!(store.sessions(rig.sibling).await.unwrap().is_empty());
}

/// A run hears what became of its request, each kind of end in its way.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_run_reads_how_its_owners_turn_ended(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "example.com").await;
    let site = Site::parse("example.com").unwrap();
    for (number, end, answer) in [
        (1, RequestEnd::Completed, OwnerAnswer::Done),
        (2, RequestEnd::Cancelled, OwnerAnswer::Declined),
        (3, RequestEnd::Interrupted, OwnerAnswer::Declined),
        (4, RequestEnd::Expired, OwnerAnswer::NeverCame),
    ] {
        let run = Uuid::from_u128(number);
        let browser = format!("browser-{number}");
        let store = open(&rig, &browser, run).await;
        let answers = AnswersAndBrowsers {
            actions: Arc::new(NoActions),
            browsers: store.clone(),
        };
        let since = Utc::now() - TimeDelta::minutes(1);
        for _ in 0..2 {
            store
                .asked(rig.bot, &browser, &browser, &site)
                .await
                .unwrap();
        }
        let asked = answers.of_run(run, since).await.unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].answer, OwnerAnswer::AtBrowser);
        assert!(asked[0].expires_at > Utc::now() + TimeDelta::minutes(90));

        let waiting = store.waiting(rig.bot).await.unwrap();
        assert_eq!(waiting.len(), 1);
        assert!(store.end_request(rig.bot, &waiting[0], end).await.unwrap());
        // The other instance came second.
        assert!(!store.end_request(rig.bot, &waiting[0], end).await.unwrap());
        let ended = answers.of_run(run, since).await.unwrap();
        assert_eq!(ended[0].answer, answer, "{end:?}");
        // Told before, it is no news to the next turn.
        let later = Utc::now() + TimeDelta::minutes(1);
        assert!(answers.of_run(run, later).await.unwrap().is_empty());

        assert_eq!(
            store.needs_login(rig.bot, &site).await.unwrap(),
            end == RequestEnd::Expired
        );
        assert!(!store.needs_login(rig.sibling, &site).await.unwrap());
    }

    let store = PgBrowserSessions::new(rig.pool.clone());
    store.signed_in(rig.bot, &site).await.unwrap();
    assert!(!store.needs_login(rig.bot, &site).await.unwrap());
    // Conversations hear of what ended, except that nobody came.
    let told = store.take_ended(10).await.unwrap();
    assert_eq!(told.len(), 3);
    assert!(told.iter().all(|ended| ended.end != RequestEnd::Expired));
}

/// Nobody looks after the browser any more, so its request stays open for ever
/// and its run must not.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_request_nobody_settles_is_one_nobody_came_for(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "example.com").await;
    let site = Site::parse("example.com").unwrap();
    let run = Uuid::from_u128(1);
    let store = open(&rig, "browser-1", run).await;
    store
        .asked(rig.bot, "browser-1", "request-1", &site)
        .await
        .unwrap();
    let asked_at = async |minutes: i64| {
        let now = Utc::now() + TimeDelta::minutes(minutes);
        store.asked_by_run(run, Utc::now(), now).await.unwrap()
    };
    assert_eq!(asked_at(94).await[0].answer, OwnerAnswer::AtBrowser);
    let given_up = asked_at(96).await;
    assert_eq!(given_up[0].answer, OwnerAnswer::NeverCame);
    // It is nothing to wait for.
    assert_eq!(WaitsForOwner::of(&given_up), None);
}

/// A run waits for its owner to watch as it waits for their help, and one wait
/// is one request.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn waiting_to_be_watched_is_a_request_of_its_own(pool: PgPool) {
    let rig = rig(pool).await;
    rig.add(rig.bot, "sberbank.ru").await;
    let site = Site::parse("sberbank.ru").unwrap();
    let run = Uuid::from_u128(1);
    let store = open(&rig, "browser-1", run).await;
    for _ in 0..2 {
        store
            .waits_to_be_watched(rig.bot, "browser-1", &site)
            .await
            .unwrap();
    }
    let waiting = store.waiting(rig.bot).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].is_to_watch());
    let now = Utc::now();
    let asked = store.asked_by_run(run, now, now).await.unwrap();
    assert_eq!(asked[0].answer, OwnerAnswer::AtBrowser);

    let end = RequestEnd::Completed;
    assert!(store.end_request(rig.bot, &waiting[0], end).await.unwrap());
    assert!(store.take_ended(10).await.unwrap()[0].is_to_watch());
    // They may leave and be waited for again.
    store
        .waits_to_be_watched(rig.bot, "browser-1", &site)
        .await
        .unwrap();
    assert_eq!(store.waiting(rig.bot).await.unwrap().len(), 1);
}

/// What never opened frees what was set aside for it, at once or once whoever
/// was opening it is gone.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_open_and_recent_browsers_are_kept(pool: PgPool) {
    let rig = rig(pool).await;
    let store = open(&rig, "browser-1", Uuid::from_u128(1)).await;
    let owner = owner();
    let unopened = NewBrowser {
        bot: rig.bot,
        owner: &owner,
        agent_session: Uuid::from_u128(2),
        run: None,
        price_per_hour_micros: 90_000,
    };
    let left = async || {
        sqlx::query_scalar!(r#"SELECT count(*) AS "left!" FROM bot_browser_sessions"#)
            .fetch_one(&rig.pool)
            .await
            .unwrap()
    };
    let refused = store.announce(unopened).await.unwrap().unwrap();
    // One agent session has one at a time.
    assert_eq!(store.announce(unopened).await.unwrap(), None);
    store.forget_unopened(refused).await.unwrap();
    assert_eq!(left().await, 1);

    store.announce(unopened).await.unwrap().unwrap();
    store.sweep(Utc::now()).await.unwrap();
    assert_eq!(left().await, 2);
    store.sweep(Utc::now() + TimeDelta::hours(1)).await.unwrap();
    assert_eq!(left().await, 1);

    assert_eq!(store.bots_with_browsers().await.unwrap(), [rig.bot]);
    store.finish(rig.bot, "browser-1").await.unwrap();
    assert!(store.bots_with_browsers().await.unwrap().is_empty());
    store.sweep(Utc::now() + TimeDelta::days(2)).await.unwrap();
    assert_eq!(left().await, 0);
}
