use super::*;

const AGENT: &str = "macro|kb-helper@agents.macro.invalid";

async fn capture(svc: &impl KbService, title: &str, content: &str) -> String {
    svc.create_record(
        ALICE,
        CreateKbRecordCommand {
            document_id: None,
            title: Some(title.into()),
            file_name: None,
            file_type: Some("md".into()),
            content: Some(content.into()),
            html: None,
            content_base64: None,
            raw_eml: None,
            subject: None,
            from: None,
            to: None,
            source_url: None,
            database_id: None,
            group_id: None,
            capture_source: None,
            source_object_id: None,
            tags: vec![],
            embedding: None,
        },
    )
    .await
    .unwrap()
    .id
}

async fn found(svc: &impl KbService, user: &str) -> Vec<String> {
    let query = KbSearchQuery {
        query: Some("quarterly".into()),
        ..KbSearchQuery::default()
    };
    let mut ids: Vec<String> = svc
        .search(user, query)
        .await
        .unwrap()
        .items
        .into_iter()
        .map(|record| record.id)
        .collect();
    ids.sort_unstable();
    ids
}

/// A record its owner keeps from an agent is neither found nor read by it,
/// and is not named by a record that links to it.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_withheld_record_stays_out_of_the_agents_reads(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, AGENT).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));
    svc.bootstrap(ALICE).await.unwrap();
    let kept = capture(&svc, "kept.md", "quarterly figures").await;
    let open = capture(&svc, "open.md", &format!("quarterly plan rox://kb/{kept}")).await;
    sqlx::query(
        r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
           SELECT id::uuid, 'document', $1, 'user', 'view' FROM unnest($2::text[]) AS shared(id)"#,
    )
    .bind(AGENT)
    .bind([kept.clone(), open.clone()])
    .execute(&pool)
    .await
    .unwrap();

    let mut both = vec![kept.clone(), open.clone()];
    both.sort_unstable();
    assert_eq!(found(&svc, AGENT).await, both);
    let linked = |record: kb_core::models::KbRecordDetail| -> Vec<String> {
        let links = record.outbound_links.into_iter().map(|link| link.entity_id);
        links
            .chain(record.see_also.into_iter().map(|item| item.id))
            .collect()
    };
    assert!(linked(svc.get_record(AGENT, &open).await.unwrap()).contains(&kept));

    sqlx::query(
        r#"INSERT INTO agent_object_access_grants
               (id, agent_user_id, user_id, object_kind, object_id, level, external_model)
           VALUES ($1, $2, $3, 'document', $4, 'discover', true)"#,
    )
    .bind(Uuid::now_v7())
    .bind(AGENT)
    .bind(ALICE)
    .bind(&kept)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(found(&svc, AGENT).await, [open.clone()]);
    for id in [kept.clone(), kept.to_uppercase()] {
        assert!(matches!(
            svc.get_record(AGENT, &id).await,
            Err(KbError::NotFound)
        ));
        assert!(matches!(
            svc.get_record_blob(AGENT, &id).await,
            Err(KbError::NotFound)
        ));
    }
    assert!(!linked(svc.get_record(AGENT, &open).await.unwrap()).contains(&kept));
    assert_eq!(found(&svc, ALICE).await, both);
}
