use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn rollback_retries_expired_fences_and_leaves_verified_edits_intact(pool: sqlx::PgPool) {
    let owner = "macro|workspace@example.com";
    let run = Uuid::now_v7();
    let rox_user = Uuid::now_v7();
    sqlx::query("INSERT INTO rox_user(id,username,email,stripe_customer_id) VALUES($1,'workspace@example.com','workspace@example.com',$2)")
        .bind(rox_user).bind(format!("stripe_{rox_user}")).execute(&pool).await.unwrap();
    sqlx::query(
        r#"INSERT INTO "User"(id,email,rox_user_id) VALUES($1,'workspace@example.com',$2)"#,
    )
    .bind(owner)
    .bind(rox_user)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO byo_onboarding_run(id,user_id,client,capability,state) VALUES($1,$2,'claude','local','complete')")
        .bind(run).bind(owner).execute(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let ids: Vec<_> = (0..5).map(|_| Uuid::now_v7()).collect();
    for (n, id) in ids.iter().copied().enumerate() {
        let key = format!("task-{n}");
        sqlx::query(
            r#"INSERT INTO "Document"(id,name,"fileType",owner) VALUES($1,'Starter task','md',$2)"#,
        )
        .bind(id.to_string())
        .bind(owner)
        .execute(&mut *tx)
        .await
        .unwrap();
        if n == 4 {
            continue;
        } // never tracked by this run
        let now = chrono::Utc::now();
        let lease = match n {
            2 => Some(now - chrono::Duration::seconds(1)),
            3 => None, // sync confirmed a different revision
            _ => Some(now + chrono::Duration::seconds(45)),
        };
        let journal = Journal {
            id,
            phase: JournalPhase::Ready,
            fingerprint: Uuid::nil(),
            baseline: document_baseline(&mut tx, id, owner).await.unwrap(),
            sync_version: Some("1@1".to_owned()),
            fence_until: lease,
            sync_changed: n == 3,
            replacement: None,
        };
        sqlx::query("INSERT INTO byo_onboarding_item (run_id,kind,item_key,details) VALUES($1,'task',$2,$3)")
            .bind(run).bind(key).bind(sqlx::types::Json(journal)).execute(&mut *tx).await.unwrap();
    }
    sqlx::query(r#"UPDATE "Document" SET name='My edits' WHERE id=$1"#)
        .bind(ids[1].to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = pool.begin().await.unwrap();
    assert!(
        rollback(&mut tx, owner, run)
            .await
            .unwrap_err()
            .to_string()
            .contains("fence expired")
    );
    tx.rollback().await.unwrap();
    let trashed: i64 = sqlx::query_scalar(
        r#"SELECT count(*) FROM "Document" WHERE owner=$1 AND "deletedAt" IS NOT NULL"#,
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(trashed, 0);

    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE byo_onboarding_item SET details=jsonb_set(details,'{fenceUntil}',to_jsonb(clock_timestamp()+interval '45 seconds')) WHERE run_id=$1 AND item_key='task-2'")
        .bind(run).execute(&mut *tx).await.unwrap();
    let result = rollback(&mut tx, owner, run).await.unwrap();
    assert_eq!(result.preserved, 2);
    assert_eq!(result.trashed.len(), 2);
    tx.commit().await.unwrap();

    for (n, id) in ids.iter().enumerate() {
        let (name, trashed): (String, bool) =
            sqlx::query_as(r#"SELECT name,"deletedAt" IS NOT NULL FROM "Document" WHERE id=$1"#)
                .bind(id.to_string())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(trashed, matches!(n, 0 | 2));
        if n == 1 {
            assert_eq!(name, "My edits");
        }
    }
}

#[test]
fn workspace_rejects_duplicate_logical_items_before_writes() {
    let body = serde_json::json!({
        "runId": Uuid::nil(),
        "tasks": [{"key":"one", "title":"First"}, {"key":"one", "title":"Replacement"}]
    });
    assert!(
        serde_json::from_value::<ApplyAgentOnboardingWorkspaceRequest>(body)
            .unwrap()
            .into_items()
            .is_err()
    );
}

#[test]
fn overview_replay_uses_the_same_slot_after_content_changes() {
    let request = |markdown| {
        serde_json::from_value::<ApplyAgentOnboardingWorkspaceRequest>(serde_json::json!({
            "runId": Uuid::nil(), "overview":{"title":"Overview", "markdown":markdown}
        }))
        .unwrap()
        .into_items()
        .unwrap()
        .pop()
        .unwrap()
    };
    let first = request("Before");
    let second = request("After");
    assert_eq!(first.kind(), second.kind());
    assert_eq!(first.key(), second.key());
    assert_ne!(first.content(), second.content());
}

#[test]
fn onboarding_payload_cannot_request_team_sharing_or_a_preexisting_id() {
    let task = serde_json::json!({
        "runId": Uuid::nil(), "tasks":[{"key":"one", "title":"A", "shareWithTeam":true}]
    });
    let view = serde_json::json!({
        "runId": Uuid::nil(), "views":[{"key":"overview", "name":"A", "id":Uuid::nil(), "config":{"kind":"task","version":1}}]
    });
    assert!(serde_json::from_value::<ApplyAgentOnboardingWorkspaceRequest>(task).is_err());
    assert!(serde_json::from_value::<ApplyAgentOnboardingWorkspaceRequest>(view).is_err());
}
