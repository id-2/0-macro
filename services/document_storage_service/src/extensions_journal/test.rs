use rox_db_migrator::ROX_DB_MIGRATIONS;

use super::*;

pub(crate) const SESSION: Uuid = Uuid::from_u128(0x4a01);

fn log_id(index: usize) -> Uuid {
    Uuid::from_u128(0x5000_0000 + index as u128)
}

pub(crate) async fn insert_session(pool: &PgPool) {
    sqlx::raw_sql(
        r#"
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            VALUES ('00000000-0000-0000-0000-00000000a001', 'owner', 'journal-owner@example.com', 'stripe');
        INSERT INTO "User" (id, email, rox_user_id)
            VALUES ('macro|journal-owner@example.com', 'journal-owner@example.com', '00000000-0000-0000-0000-00000000a001');
        INSERT INTO bots (id, kind, name, handle, has_agent, owner_user_id)
            VALUES ('00000000-0000-0000-0000-00000000b001', 'owned', 'Bot', 'bot', true, 'macro|journal-owner@example.com');
        INSERT INTO agent_session (id, owner_id, bot_id, model, harness, workspace, for_warming)
            VALUES ('00000000-0000-0000-0000-000000004a01', 'macro|journal-owner@example.com',
                    '00000000-0000-0000-0000-00000000b001', 'test', 'in-memory', '', false);
        "#,
    )
    .execute(pool)
    .await
    .unwrap();
}

/// Every row has the same time, so only its id orders it.
pub(crate) async fn insert_log(pool: &PgPool, rows: Vec<(&str, Value)>) {
    let ids: Vec<Uuid> = (0..rows.len()).map(log_id).collect();
    let (directions, contents): (Vec<String>, Vec<Value>) = rows
        .into_iter()
        .map(|(direction, content)| (direction.to_owned(), content))
        .unzip();
    sqlx::query(
        "INSERT INTO agent_session_log (id, agent_session_id, direction, content, created_at)
         SELECT row.id, $2, row.direction, row.content, '2026-01-01T00:00:00Z'
         FROM UNNEST($1::uuid[], $3::text[], $4::jsonb[]) AS row(id, direction, content)",
    )
    .bind(&ids)
    .bind(SESSION)
    .bind(&directions)
    .bind(&contents)
    .execute(pool)
    .await
    .unwrap();
}

pub(crate) fn prompt(id: Value, text: &str) -> (&'static str, Value) {
    (
        "to_runtime",
        json!({
            "id": id,
            "method": "session/prompt",
            "params": { "prompt": [{ "type": "text", "text": text }] },
        }),
    )
}

fn update(update: Value) -> (&'static str, Value) {
    (
        "to_server",
        json!({ "method": "session/update", "params": { "update": update } }),
    )
}

pub(crate) fn message(text: &str) -> (&'static str, Value) {
    update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "text": text } }))
}

fn answer(id: Value) -> (&'static str, Value) {
    (
        "to_server",
        json!({ "id": id, "result": { "stopReason": "end_turn" } }),
    )
}

/// Two turns, the second far longer than a page.
fn long_session() -> Vec<(&'static str, Value)> {
    let mut rows = vec![
        prompt(json!("first"), "first question"),
        update(json!({ "sessionUpdate": "plan", "entries": [{ "content": "Old step" }] })),
        message("first answer"),
        answer(json!("first")),
        prompt(json!(7), "second question"),
    ];
    rows.extend((0..600).map(|index| message(&format!("part {index}"))));
    rows.push(update(json!({
        "sessionUpdate": "plan",
        "entries": [{ "content": "New step", "status": "in_progress" }],
    })));
    rows.push(answer(json!(7)));
    rows
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_long_session_is_read_from_its_end(pool: PgPool) {
    insert_session(&pool).await;
    insert_log(&pool, long_session()).await;

    let journal = load_projected_journal(&pool, SESSION, JournalPage::newest(3))
        .await
        .unwrap();
    let read: Vec<_> = journal
        .iter()
        .map(|entry| (entry.turn, entry.kind, entry.text.as_deref()))
        .collect();
    assert_eq!(
        read,
        [
            (2, "agent_message", Some("part 598")),
            (2, "agent_message", Some("part 599")),
            (2, "lifecycle", None),
        ]
    );
    assert_eq!(journal[2].status.as_deref(), Some("completed"));
    assert_eq!(
        load_trace_journal(&pool, SESSION).await.unwrap().len(),
        MAX_PAGE_ENTRIES
    );

    let plan = load_session_plan(&pool, SESSION).await.unwrap();
    assert_eq!(plan["turn"], 2);
    assert_eq!(
        plan["entries"],
        json!([{ "key": "step-1", "title": "New step", "status": "in_progress" }])
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_reader_follows_the_journal_from_an_entry(pool: PgPool) {
    insert_session(&pool).await;
    insert_log(&pool, long_session()).await;

    let page = |after: Uuid| {
        JournalPage::from_options(Some(&json!({ "afterEntryId": after, "limit": 2 }))).unwrap()
    };
    let journal = load_projected_journal(&pool, SESSION, page(log_id(2)))
        .await
        .unwrap();
    let read: Vec<_> = journal
        .iter()
        .map(|entry| (entry.turn, entry.kind))
        .collect();
    assert_eq!(read, [(1, "lifecycle"), (2, "user_prompt")]);

    let missing = load_projected_journal(&pool, SESSION, page(Uuid::from_u128(1)))
        .await
        .unwrap_err();
    assert_eq!(missing.code, "not_found");
}

/// More rows without a journal entry than one step looks through.
fn progress() -> impl Iterator<Item = (&'static str, Value)> {
    let steps = usize::try_from(MAX_SCANNED_ROWS).unwrap() + 10;
    std::iter::repeat_with(|| {
        update(json!({ "sessionUpdate": "tool_call_update", "status": "in_progress" }))
    })
    .take(steps)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn progress_updates_do_not_end_the_journal(pool: PgPool) {
    insert_session(&pool).await;
    let mut rows = vec![prompt(json!(1), "question")];
    rows.extend(progress());
    rows.push(message("answer"));
    rows.extend(progress());
    insert_log(&pool, rows).await;

    let texts = |journal: Vec<ApiProjectedJournalEntry>| {
        journal
            .into_iter()
            .map(|entry| (entry.turn, entry.text.unwrap()))
            .collect::<Vec<_>>()
    };
    let after_prompt = json!({ "afterEntryId": log_id(0) });
    let page = JournalPage::from_options(Some(&after_prompt)).unwrap();
    let journal = load_projected_journal(&pool, SESSION, page).await.unwrap();
    let last = json!({ "afterEntryId": journal[0].entry_id.clone() });
    assert_eq!(texts(journal), [(1, "answer".to_owned())]);

    let page = JournalPage::from_options(Some(&last)).unwrap();
    let journal = load_projected_journal(&pool, SESSION, page).await.unwrap();
    assert_eq!(texts(journal), []);

    let journal = load_projected_journal(&pool, SESSION, JournalPage::default())
        .await
        .unwrap();
    assert_eq!(texts(journal), [(1, "answer".to_owned())]);
}

/// The answer to a request that is no prompt is not an entry, and does not
/// use up the page.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn other_answers_do_not_end_the_journal(pool: PgPool) {
    insert_session(&pool).await;
    insert_log(
        &pool,
        vec![
            prompt(json!(1), "question"),
            answer(json!("other")),
            message("answer"),
            answer(json!("other")),
        ],
    )
    .await;

    let after_prompt = json!({ "afterEntryId": log_id(0), "limit": 1 });
    for page in [
        JournalPage::from_options(Some(&after_prompt)).unwrap(),
        JournalPage::newest(1),
    ] {
        let journal = load_projected_journal(&pool, SESSION, page).await.unwrap();
        assert_eq!(journal.len(), 1);
        assert_eq!(journal[0].text.as_deref(), Some("answer"));
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_search_finds_recent_text_with_its_turn(pool: PgPool) {
    insert_session(&pool).await;
    insert_log(&pool, long_session()).await;

    let hit = find_in_journal(&pool, SESSION, "part 599")
        .await
        .unwrap()
        .unwrap();
    assert_eq!((hit.turn, hit.text.as_deref()), (2, Some("part 599")));
    let miss = find_in_journal(&pool, SESSION, "absent").await.unwrap();
    assert!(miss.is_none());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_trace_leaves_out_a_turn_cut_by_the_page(pool: PgPool) {
    insert_session(&pool).await;
    let mut rows = vec![prompt(json!(1), "first")];
    rows.extend((0..MAX_PAGE_ENTRIES).map(|index| message(&format!("part {index}"))));
    rows.push(prompt(json!(2), "second"));
    rows.push(message("answer"));
    insert_log(&pool, rows).await;

    let trace = load_trace_journal(&pool, SESSION).await.unwrap();
    let turns: Vec<_> = trace.iter().map(|entry| entry.turn).collect();
    assert_eq!(turns, [2, 2]);
}

#[test]
fn only_a_final_status_ends_a_tool_call() {
    let project = |update: Value| project_update(&update, 1).map(|entry| entry.status);
    let progress = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "a" });
    assert_eq!(project(progress), None);
    let running = json!({ "sessionUpdate": "tool_call_update", "status": "in_progress" });
    assert_eq!(project(running), None);
    let failed = json!({ "sessionUpdate": "tool_call_update", "status": "failed" });
    assert_eq!(project(failed), Some(Some("failed".to_owned())));
}

#[test]
fn journal_options_are_checked() {
    let limit = |options: Value| JournalPage::from_options(Some(&options)).map(|page| page.limit);
    assert_eq!(limit(json!({})).unwrap(), MAX_PAGE_ENTRIES);
    assert_eq!(limit(json!({ "limit": 0 })).unwrap(), 1);
    assert_eq!(limit(json!({ "limit": 9_000 })).unwrap(), MAX_PAGE_ENTRIES);
    assert_eq!(
        limit(json!({ "limit": "5" })).unwrap_err().code,
        "invalid_input"
    );
    let bad_entry = limit(json!({ "afterEntryId": "x" })).unwrap_err();
    assert_eq!(bad_entry.code, "invalid_input");
}
