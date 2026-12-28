use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use sqlx::PgPool;
use tracing::{Subscriber, span};
use uuid::Uuid;

use super::{PgKbRepo, explain_search_query};
use kb_core::{
    models::{
        CaptureSource, CreateKbDatabaseCommand, CreateKbGroupCommand, CreateKbRecordCommand,
        CreateKbSmartGroupCommand, CreateKbSmartRuleCommand, InboxState, KbError, KbSearchQuery,
        KbSmartGroupPredicate, KbSmartRuleAction, KbSmartRuleTrigger, KbSortDirection, KbSortField,
        TagScope, UpdateKbRecordCommand, UpdateKbRecordTagsCommand, UpdateKbSmartGroupCommand,
        UpdateKbSmartRuleCommand,
    },
    ports::{KbRepository as _, KbService},
    service::KbServiceImpl,
};

mod agent_levels;

const ALICE: &str = "macro|kb-alice@rox.one";
const BOB: &str = "macro|kb-bob@rox.one";
const CAROL: &str = "macro|kb-carol@rox.one";

async fn insert_user(pool: &PgPool, id: &str) {
    let rox_user_id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(rox_user_id)
    .bind(id)
    .execute(pool)
    .await
    .expect("rox_user should insert");

    sqlx::query(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(id)
    .bind(rox_user_id)
    .execute(pool)
    .await
    .expect("user should insert");
}

struct QueryCountSubscriber {
    count: Arc<AtomicUsize>,
    statements: Arc<std::sync::Mutex<Vec<String>>>,
}

struct StmtVisitor(String);

impl tracing::field::Visit for StmtVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "summary" || field.name() == "db.statement" {
            self.0.push_str(&format!("{}={:?} ", field.name(), value));
        }
    }
}

impl Subscriber for QueryCountSubscriber {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _span: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _span: &span::Id, _values: &span::Record<'_>) {}

    fn record_follows_from(&self, _span: &span::Id, _follows: &span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        if event.metadata().target() == "sqlx::query" {
            let mut visitor = StmtVisitor(String::new());
            event.record(&mut visitor);
            // Ignore SQLx internal custom-type OID lookups (`pg_catalog.pg_type` / `regtype`).
            if visitor.0.contains("regtype") || visitor.0.contains("pg_catalog.pg_type") {
                return;
            }
            self.statements.lock().unwrap().push(visitor.0);
            self.count.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn enter(&self, _span: &span::Id) {}

    fn exit(&self, _span: &span::Id) {}
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn five_file_capture_group_tag_smart_group_links_and_isolation(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    insert_user(&pool, CAROL).await;

    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));

    // 1. Bootstrap Alice's Inbox idempotently; only its creation reports it.
    let created = PgKbRepo::new(pool.clone())
        .ensure_default_inbox(ALICE)
        .await
        .expect("create inbox")
        .expect("the first call creates it");
    assert!(
        PgKbRepo::new(pool.clone())
            .ensure_default_inbox(ALICE)
            .await
            .expect("inbox exists")
            .is_none()
    );
    let boot1 = svc.bootstrap(ALICE).await.expect("bootstrap 1");
    let boot2 = svc.bootstrap(ALICE).await.expect("bootstrap 2");
    assert_eq!(boot1.default_database_id, boot2.default_database_id);
    assert_eq!(boot1.default_database_id, created.id);

    // 2. Capture 5 files (pdf, md, png, eml, txt) in < 2s and verify Inbox presence.
    let capture_start = Instant::now();
    let pdf_bytes = b"%PDF-1.4\nBT (HNSW Vector Index Architecture) Tj ET\n%%EOF";
    let pdf = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("vector-paper.pdf".into()),
                file_name: None,
                file_type: Some("pdf".into()),
                content: None,
                html: None,
                content_base64: Some(BASE64_STANDARD.encode(pdf_bytes)),
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::DragDrop),
                database_id: None,
                group_id: None,
                tags: vec![],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("pdf capture");

    let md = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("synthesis-notes.md".into()),
                file_name: None,
                file_type: Some("md".into()),
                content: Some(format!(
                    "Follow-up on {} and HNSW index benchmarks.",
                    pdf.uri
                )),
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::QuickCapture),
                database_id: None,
                group_id: None,
                tags: vec!["research".into()],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("md capture");

    let mut png_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13];
    png_bytes.extend_from_slice(b"IHDR");
    png_bytes.extend_from_slice(&800u32.to_be_bytes());
    png_bytes.extend_from_slice(&600u32.to_be_bytes());
    let _png = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("architecture-diagram.png".into()),
                file_name: None,
                file_type: Some("png".into()),
                content: Some("HNSW architecture diagram".into()),
                html: None,
                content_base64: Some(BASE64_STANDARD.encode(&png_bytes)),
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::DragDrop),
                database_id: None,
                group_id: None,
                tags: vec![],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("png capture");

    let eml = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("reviewer-thread.eml".into()),
                file_name: None,
                file_type: Some("eml".into()),
                content: None,
                html: None,
                content_base64: None,
                raw_eml: Some(
                    "From: lead@example.com\r\nTo: team@example.com\r\nSubject: HNSW Feedback\r\nContent-Type: text/plain\r\n\r\nLooks fast in local testing."
                        .into(),
                ),
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::MailForward),
                database_id: None,
                group_id: None,
                tags: vec![],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("eml capture");

    let _txt = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("scratchpad.txt".into()),
                file_name: None,
                file_type: Some("txt".into()),
                content: Some("Plain text notes about storage layouts.".into()),
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::Upload),
                database_id: None,
                group_id: None,
                tags: vec![],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("txt capture");

    assert!(capture_start.elapsed().as_secs_f64() < 2.0);
    let boot_after_5 = svc.bootstrap(ALICE).await.expect("bootstrap after 5");
    assert_eq!(boot_after_5.inbox_count, 5);

    // 3. Create Group + move PDF to Group + tag `research`.
    let group = svc
        .create_group(
            ALICE,
            CreateKbGroupCommand {
                database_id: boot1.default_database_id,
                parent_group_id: None,
                name: "Research Papers".into(),
                icon: None,
            },
        )
        .await
        .expect("create group");

    let moved_pdf = svc
        .update_record(
            ALICE,
            &pdf.id,
            UpdateKbRecordCommand {
                group_id: Some(group.project_id.clone()),
                ..Default::default()
            },
        )
        .await
        .expect("move pdf");
    assert_eq!(moved_pdf.inbox_state, InboxState::Filed);
    assert_eq!(
        moved_pdf.group_id.as_deref(),
        Some(group.project_id.as_str())
    );

    let pdf_tags = svc
        .update_record_tags(
            ALICE,
            &pdf.id,
            UpdateKbRecordTagsCommand {
                add: vec!["research".into()],
                remove: vec![],
                set_option_ids: None,
                scope: Some(TagScope::User),
            },
        )
        .await
        .expect("tag pdf");
    assert_eq!(pdf_tags.len(), 1);
    assert_eq!(pdf_tags[0].name, "research");

    // 4. FTS search finds content + filename with explicit rank.
    let fts_hits = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("HNSW".into()),
                ..Default::default()
            },
        )
        .await
        .expect("search HNSW");
    assert!(fts_hits.total_count >= 3);
    assert!(
        fts_hits
            .items
            .iter()
            .all(|item| item.rank > 0.0 && item.rank <= 1.0)
    );

    let filename_hits = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("scratchpad.txt".into()),
                ..Default::default()
            },
        )
        .await
        .expect("search filename");
    assert_eq!(filename_hits.items.len(), 1);
    assert_eq!(filename_hits.items[0].name, "scratchpad.txt");

    // 5. Smart Group `pdf + tag:research` live count updates on new ingest!
    let sg = svc
        .create_smart_group(
            ALICE,
            CreateKbSmartGroupCommand {
                name: "Research PDFs".into(),
                predicate: KbSmartGroupPredicate {
                    file_types: vec!["pdf".into()],
                    tag_names: vec!["research".into()],
                    ..Default::default()
                },
                sort: KbSortField::Rank,
                sort_direction: KbSortDirection::Desc,
                limit: Some(25),
                shared_team_id: None,
            },
        )
        .await
        .expect("create smart group");
    assert_eq!(sg.match_count, 1);

    let _pdf2 = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("second-paper.pdf".into()),
                file_name: None,
                file_type: Some("pdf".into()),
                content: Some("Second research PDF on HNSW quantization.".into()),
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::Upload),
                database_id: None,
                group_id: None,
                tags: vec!["research".into()],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("second pdf");

    let boot_live = svc.bootstrap(ALICE).await.expect("bootstrap live count");
    let sg_live = boot_live
        .smart_groups
        .iter()
        .find(|s| s.id == sg.id)
        .expect("smart group present");
    assert_eq!(sg_live.match_count, 2);

    let sg_run = svc
        .run_smart_group(ALICE, sg.id, None, None)
        .await
        .expect("run smart group");
    assert_eq!(sg_run.total_count, 2);

    // 6. Bidirectional @links + See Also rank ordering + EML headers + URI checks.
    let pdf_detail = svc
        .get_record(ALICE, &pdf.uri)
        .await
        .expect("get pdf detail by rox://kb/<id>");
    assert_eq!(pdf_detail.uri, format!("rox://kb/{}", pdf.id));
    assert!(
        pdf_detail
            .inbound_links
            .iter()
            .any(|l| l.entity_id == md.id),
        "md should appear as inbound backlink on pdf"
    );
    assert!(
        !pdf_detail.see_also.is_empty(),
        "see_also should suggest related HNSW/research records"
    );
    for pair in pdf_detail.see_also.windows(2) {
        assert!(pair[0].rank >= pair[1].rank);
    }

    let md_detail = svc.get_record(ALICE, &md.id).await.expect("get md detail");
    assert!(
        md_detail
            .outbound_links
            .iter()
            .any(|l| l.entity_id == pdf.id),
        "pdf should appear as outbound link on md"
    );

    let eml_detail = svc.get_record(ALICE, &eml.id).await.expect("get eml");
    assert_eq!(
        eml_detail
            .eml_headers
            .as_ref()
            .and_then(|h| h.subject.as_deref()),
        Some("HNSW Feedback")
    );

    // 7. Negative cross-workspace test: Bob cannot read, search, tag, or run Alice's KB items.
    assert!(matches!(
        svc.get_record(BOB, &pdf.id).await.expect_err("bob denied"),
        KbError::NotFound
    ));
    assert_eq!(
        svc.search(
            BOB,
            KbSearchQuery {
                query: Some("HNSW".into()),
                ..Default::default()
            }
        )
        .await
        .expect("bob search")
        .total_count,
        0
    );
    assert!(matches!(
        svc.update_record_tags(
            BOB,
            &pdf.id,
            UpdateKbRecordTagsCommand {
                add: vec!["leak".into()],
                ..Default::default()
            }
        )
        .await
        .expect_err("bob tag denied"),
        KbError::NotFound
    ));
    assert!(matches!(
        svc.run_smart_group(BOB, sg.id, Some(25), None)
            .await
            .expect_err("bob smart group denied"),
        KbError::NotFound
    ));

    // 8. Positive channel-member share test: create a channel, add Carol as active participant,
    // share the group Project with that channel, and verify Carol sees Alice's PDF.
    let channel_id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO comms_channels (id, name, channel_type, owner_id) VALUES ($1, 'kb-shared', 'private'::comms_channel_type, $2)"#,
    )
    .bind(channel_id)
    .bind(ALICE)
    .execute(&pool)
    .await
    .expect("channel insert");

    sqlx::query(
        r#"INSERT INTO comms_channel_participants (channel_id, role, user_id) VALUES ($1, 'member'::comms_participant_role, $2)"#,
    )
    .bind(channel_id)
    .bind(CAROL)
    .execute(&pool)
    .await
    .expect("channel participant insert");

    let group_uuid = Uuid::parse_str(&group.project_id).expect("group uuid");
    sqlx::query(
        r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level) VALUES ($1, 'project', $2, 'channel'::entity_access_source_type, 'view'::"AccessLevel")"#,
    )
    .bind(group_uuid)
    .bind(channel_id.to_string())
    .execute(&pool)
    .await
    .expect("channel entity_access insert");

    let carol_detail = svc
        .get_record(CAROL, &pdf.id)
        .await
        .expect("carol sees channel-shared group record");
    assert_eq!(carol_detail.id, pdf.id);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn benchmark_10k_records_single_sql_query_and_sub_400ms_p95(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let repo = PgKbRepo::new(pool.clone());
    let svc = KbServiceImpl::in_memory(repo.clone());

    let boot = svc.bootstrap(ALICE).await.expect("bootstrap");
    let db_row: String =
        sqlx::query_scalar(r#"SELECT root_project_id FROM kb_databases WHERE id = $1"#)
            .bind(boot.default_database_id)
            .fetch_one(&pool)
            .await
            .expect("root project id");

    // Seed 10,000 records in batches of 1,000 using UNNEST for fast test setup.
    let seed_start = Instant::now();
    for batch in 0..10 {
        let mut ids = Vec::with_capacity(1000);
        let mut names = Vec::with_capacity(1000);
        let mut texts = Vec::with_capacity(1000);
        let mut ftypes = Vec::with_capacity(1000);
        for i in 0..1000 {
            let idx = batch * 1000 + i;
            ids.push(Uuid::now_v7().to_string());
            let topic = match idx % 5 {
                0 => "vector index architecture benchmark",
                1 => "distributed consensus raft log",
                2 => "rfc5322 email MIME parser",
                3 => "postgres gin full text search",
                _ => "solidjs reactive signal graph",
            };
            names.push(format!("kb-record-{idx:05}.md"));
            texts.push(format!(
                "Document {idx} covering {topic} and clean-room notes."
            ));
            ftypes.push(if idx % 4 == 0 { "pdf" } else { "md" }.to_string());
        }

        sqlx::query(
            r#"
            INSERT INTO "Document" (id, name, owner, "fileType", "projectId", uploaded, "contentState", "contentLocation")
            SELECT u.id, u.name, $5, u.ft, $6, TRUE, 'ready', 'object_storage'
            FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[]) AS u(id, name, txt, ft)
            "#,
        )
        .bind(&ids)
        .bind(&names)
        .bind(&texts)
        .bind(&ftypes)
        .bind(ALICE)
        .bind(&db_row)
        .execute(&pool)
        .await
        .expect("bulk insert Document");

        sqlx::query(
            r#"
            INSERT INTO kb_record_meta (document_id, kb_database_id, title_snapshot, inbox_state, capture_source, byte_size, extracted_text)
            SELECT u.id, $4, u.name, 'inbox', 'seed', length(u.txt)::bigint, u.txt
            FROM UNNEST($1::text[], $2::text[], $3::text[]) AS u(id, name, txt)
            "#,
        )
        .bind(&ids)
        .bind(&names)
        .bind(&texts)
        .bind(boot.default_database_id)
        .execute(&pool)
        .await
        .expect("bulk insert kb_record_meta");
    }
    let seed_elapsed = seed_start.elapsed();

    sqlx::query("ANALYZE public.\"Document\"")
        .execute(&pool)
        .await
        .expect("analyze Document");
    sqlx::query("ANALYZE public.kb_record_meta")
        .execute(&pool)
        .await
        .expect("analyze kb_record_meta");

    // Warm up connection-level custom type OID cache (e.g. pgvector) once.
    let _ = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("vector index".into()),
                limit: Some(25),
                ..Default::default()
            },
        )
        .await
        .expect("warmup 10k search");

    // Verify single SQL query (zero N+1) using tracing query counter.
    let query_counter = Arc::new(AtomicUsize::new(0));
    let statements = Arc::new(std::sync::Mutex::new(Vec::new()));
    let subscriber = QueryCountSubscriber {
        count: query_counter.clone(),
        statements: statements.clone(),
    };
    let dispatch = tracing::Dispatch::new(subscriber);
    let _guard = tracing::dispatcher::set_default(&dispatch);
    // Tests on other threads register callsites while no subscriber is set there,
    // which can cache `sqlx::query` as never-enabled; recompute it for this one.
    tracing::callsite::rebuild_interest_cache();

    let first_res = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("vector index".into()),
                limit: Some(25),
                ..Default::default()
            },
        )
        .await
        .expect("10k search");
    let count_for_one_search = query_counter.load(Ordering::SeqCst);
    let captured = statements.lock().unwrap().join("\n");
    assert_eq!(
        count_for_one_search, 1,
        "POST /kb/v1/search must execute exactly 1 SQL query (0 N+1), saw {count_for_one_search}:\n{captured}"
    );
    assert_eq!(first_res.total_count, 2000);
    assert_eq!(first_res.items.len(), 25);

    // Run 25 timed queries for p50 / p95 measurement.
    let mut latencies_ms = Vec::with_capacity(25);
    for _ in 0..25 {
        let t0 = Instant::now();
        let res = svc
            .search(
                ALICE,
                KbSearchQuery {
                    query: Some("vector index".into()),
                    limit: Some(25),
                    ..Default::default()
                },
            )
            .await
            .expect("timed 10k search");
        assert_eq!(res.items.len(), 25);
        latencies_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    latencies_ms.sort_by(|a, b| a.total_cmp(b));
    let p50_ms = latencies_ms[latencies_ms.len() / 2];
    let p95_idx = ((latencies_ms.len() as f64) * 0.95).ceil() as usize - 1;
    let p95_ms = latencies_ms[p95_idx.min(latencies_ms.len() - 1)];

    let explain_lines = explain_search_query(&pool, ALICE, "vector index")
        .await
        .expect("explain query");
    let report = format!(
        "KB Phase 1 10,000-record Search Benchmark\n\
         Seeded records: 10000 in {:.2}ms\n\
         SQL queries per search(): {} (0 N+1 verified)\n\
         Matched total_count: {}\n\
         p50 latency: {:.2}ms\n\
         p95 latency: {:.2}ms (target < 400.00ms)\n\n\
         EXPLAIN (ANALYZE, BUFFERS):\n{}\n",
        seed_elapsed.as_secs_f64() * 1000.0,
        count_for_one_search,
        first_res.total_count,
        p50_ms,
        p95_ms,
        explain_lines.join("\n")
    );
    if let Ok(evidence_dir) = std::env::var("KB_EVIDENCE_DIR") {
        let _ = fs::create_dir_all(&evidence_dir);
        let _ = fs::write(format!("{evidence_dir}/benchmark-10k.txt"), &report);
    }

    assert!(
        p95_ms < 400.0,
        "10k search p95 ({p95_ms:.2}ms) exceeded 400ms budget"
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn security_acl_tags_smart_groups_and_unfiled_custom_db_invariants(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));

    let boot = svc.bootstrap(ALICE).await.expect("bootstrap alice");
    svc.bootstrap(BOB).await.expect("bootstrap bob");

    // Create custom database (#21) and private group (#71)
    let custom_db = svc
        .create_database(
            ALICE,
            CreateKbDatabaseCommand {
                name: "Projects KB".into(),
                description: String::new(),
                team_id: None,
            },
        )
        .await
        .expect("create custom db");
    let custom_group = svc
        .create_group(
            ALICE,
            CreateKbGroupCommand {
                database_id: custom_db.id,
                parent_group_id: None,
                name: "Secret Project Group".into(),
                icon: None,
            },
        )
        .await
        .expect("create custom group");

    // Unfiled record in custom DB must report group_id == None (#21)
    let unfiled = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: None,
                title: Some("unfiled-custom.md".into()),
                file_name: None,
                file_type: Some("md".into()),
                content: Some("Hello <world>".into()),
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::QuickCapture),
                database_id: Some(custom_db.id),
                group_id: None,
                tags: vec!["ops".into()],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect("capture in custom db");
    assert_eq!(unfiled.group_id, None);
    let unfiled_detail = svc
        .get_record(ALICE, &unfiled.id)
        .await
        .expect("get unfiled custom");
    assert_eq!(unfiled_detail.group_id, None);

    // Non-document comms_entity_mentions must NOT leak into inbound_links (#1)
    sqlx::query(
        r#"
        INSERT INTO comms_entity_mentions (id, entity_type, entity_id, source_entity_type, source_entity_id, user_id)
        VALUES ($1, 'document', $2, 'message', 'secret-dm-msg-1', $3)
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(&unfiled.id)
    .bind(BOB)
    .execute(&pool)
    .await
    .expect("insert non-doc mention");
    let after_mention = svc
        .get_record(ALICE, &unfiled.id)
        .await
        .expect("get after mention");
    assert!(
        after_mention.inbound_links.is_empty(),
        "private message mentions must not leak"
    );

    // Move unfiled into Secret Project Group and share ONLY the document with Bob (Edit) (#71, #2)
    svc.update_record(
        ALICE,
        &unfiled.id,
        UpdateKbRecordCommand {
            group_id: Some(custom_group.project_id.clone()),
            ..Default::default()
        },
    )
    .await
    .expect("owner moves record");

    let doc_uuid = Uuid::parse_str(&unfiled.id).expect("doc uuid");
    sqlx::query(
        r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level) VALUES ($1, 'document', $2, 'user'::entity_access_source_type, 'edit'::"AccessLevel")"#,
    )
    .bind(doc_uuid)
    .bind(BOB)
    .execute(&pool)
    .await
    .expect("grant bob edit on document");

    // Bob does not have access to Secret Project Group -> group_id/name must be None (#71)
    let bob_view = svc.get_record(BOB, &unfiled.id).await.expect("bob view");
    assert_eq!(bob_view.group_id, None);
    assert_eq!(bob_view.group_name, None);

    // Bob (Edit, non-owner) CANNOT move Alice's document into Bob's inbox (#2)
    let move_err = svc
        .update_record(
            BOB,
            &unfiled.id,
            UpdateKbRecordCommand {
                clear_group: true,
                ..Default::default()
            },
        )
        .await
        .expect_err("non-owner move must be denied");
    assert!(matches!(move_err, KbError::Unauthorized));

    // Bob CAN update Markdown content cleanly preserving <angle brackets> (#68)
    let edited = svc
        .update_record(
            BOB,
            &unfiled.id,
            UpdateKbRecordCommand {
                content: Some("Keep <tag-like> text verbatim".into()),
                ..Default::default()
            },
        )
        .await
        .expect("bob edit content");
    assert_eq!(edited.extracted_text, "Keep <tag-like> text verbatim");

    // Wrapping an already-captured document into another KB database must return Conflict (#96)
    let wrap_conflict = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                document_id: Some(unfiled.id.clone()),
                title: None,
                file_name: None,
                file_type: None,
                content: None,
                html: None,
                content_base64: None,
                raw_eml: None,
                subject: None,
                from: None,
                to: None,
                source_url: None,
                capture_source: Some(CaptureSource::Share),
                database_id: Some(boot.default_database_id),
                group_id: None,
                tags: vec![],
                embedding: None,
                source_object_id: None,
            },
        )
        .await
        .expect_err("cross-database wrap must conflict");
    assert!(matches!(wrap_conflict, KbError::Conflict(_)));

    // Personal tags are private per user (#75) + concurrent tag adds do not lose updates (#25)
    let (res_a, res_b) = tokio::join!(
        svc.update_record_tags(
            ALICE,
            &unfiled.id,
            UpdateKbRecordTagsCommand {
                add: vec!["alpha".into()],
                ..Default::default()
            }
        ),
        svc.update_record_tags(
            ALICE,
            &unfiled.id,
            UpdateKbRecordTagsCommand {
                add: vec!["beta".into()],
                ..Default::default()
            }
        )
    );
    res_a.expect("tag alpha");
    res_b.expect("tag beta");
    svc.update_record_tags(
        BOB,
        &unfiled.id,
        UpdateKbRecordTagsCommand {
            add: vec!["bob-private".into()],
            ..Default::default()
        },
    )
    .await
    .expect("bob personal tag");

    let alice_tags = svc
        .get_record(ALICE, &unfiled.id)
        .await
        .expect("alice tags")
        .tags;
    let alice_names: Vec<&str> = alice_tags.iter().map(|t| t.name.as_str()).collect();
    assert!(alice_names.contains(&"alpha") && alice_names.contains(&"beta"));
    assert!(
        !alice_names.contains(&"bob-private"),
        "bob personal tag must not leak to alice"
    );

    // Inline `tag:` query works in live Postgres (#23)
    let tag_hits = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("tag:alpha".into()),
                ..Default::default()
            },
        )
        .await
        .expect("tag:alpha live search");
    assert_eq!(tag_hits.items.len(), 1);

    // Smart Group saved limit honored (#63) + revision conflict checked (#59)
    svc.create_record(
        ALICE,
        CreateKbRecordCommand {
            document_id: None,
            title: Some("second-alpha.md".into()),
            file_name: None,
            file_type: Some("md".into()),
            content: Some("Second doc".into()),
            html: None,
            content_base64: None,
            raw_eml: None,
            subject: None,
            from: None,
            to: None,
            source_url: None,
            capture_source: Some(CaptureSource::QuickCapture),
            database_id: Some(boot.default_database_id),
            group_id: None,
            tags: vec!["alpha".into()],
            embedding: None,
            source_object_id: None,
        },
    )
    .await
    .expect("second alpha");

    let sg = svc
        .create_smart_group(
            ALICE,
            CreateKbSmartGroupCommand {
                name: "Limit One".into(),
                predicate: KbSmartGroupPredicate {
                    tag_names: vec!["alpha".into()],
                    ..Default::default()
                },
                sort: KbSortField::Rank,
                sort_direction: KbSortDirection::Desc,
                limit: Some(1),
                shared_team_id: None,
            },
        )
        .await
        .expect("create limit-1 smart group");

    let sg_run = svc
        .run_smart_group(ALICE, sg.id, None, None)
        .await
        .expect("run smart group without explicit limit");
    assert_eq!(
        sg_run.items.len(),
        1,
        "saved Smart Group limit=1 must be honored"
    );

    let rev_err = svc
        .update_smart_group(
            ALICE,
            sg.id,
            UpdateKbSmartGroupCommand {
                name: Some("Stale Update".into()),
                revision: Some(99),
                ..Default::default()
            },
        )
        .await
        .expect_err("stale revision must fail");
    assert!(matches!(rev_err, KbError::Conflict(_)));

    // Delete Smart Group security, NotFound, concurrent Conflict, and success paths
    let missing_del = svc.delete_smart_group(ALICE, Uuid::now_v7()).await;
    assert!(matches!(missing_del, Err(KbError::NotFound)));

    let other_owner_del = svc.delete_smart_group(BOB, sg.id).await;
    assert!(matches!(other_owner_del, Err(KbError::NotFound)));

    let sg_bumped = svc
        .update_smart_group(
            ALICE,
            sg.id,
            UpdateKbSmartGroupCommand {
                name: Some("Updated SG Before Delete".into()),
                revision: Some(sg.revision),
                ..Default::default()
            },
        )
        .await
        .expect("bump smart group revision");

    let storage = saved_views_outbound::PgViewStorage::new(pool.clone());
    let del_conflict =
        super::smart_groups::delete_smart_group_at_revision(&storage, sg.id, ALICE, sg.revision)
            .await;
    assert!(matches!(del_conflict, Err(KbError::Conflict(_))));
    assert!(sg_bumped.revision > sg.revision);

    svc.delete_smart_group(ALICE, sg.id)
        .await
        .expect("owner deletes smart group");
    let deleted_again = svc.delete_smart_group(ALICE, sg.id).await;
    assert!(matches!(deleted_again, Err(KbError::NotFound)));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn scheduled_smart_rules_are_claimed_once_per_interval(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let repo = PgKbRepo::new(pool.clone());
    let svc = KbServiceImpl::in_memory(repo.clone());
    let boot = svc.bootstrap(ALICE).await.expect("bootstrap");

    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id: boot.default_database_id,
                name: "Hourly tagging".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Scheduled,
                schedule_interval_minutes: Some(60),
                filter_query: String::new(),
                actions: vec![KbSmartRuleAction::AddTags {
                    tags: vec!["swept".into()],
                }],
            },
        )
        .await
        .expect("create scheduled rule");
    assert!(rule.next_run_at.is_some());
    assert!(
        repo.claim_due_scheduled_smart_rules(10)
            .await
            .unwrap()
            .is_empty(),
        "a rule is not due before its first interval passes"
    );

    sqlx::query(
        "UPDATE kb_smart_rules SET next_run_at = NOW() - INTERVAL '1 minute' WHERE id = $1",
    )
    .bind(rule.id)
    .execute(&pool)
    .await
    .unwrap();
    let claimed = repo.claim_due_scheduled_smart_rules(10).await.unwrap();
    assert_eq!(claimed, vec![(rule.id, ALICE.to_string())]);
    assert!(
        repo.claim_due_scheduled_smart_rules(10)
            .await
            .unwrap()
            .is_empty()
    );

    let (next_run_at, last_run_at): (
        chrono::DateTime<chrono::Utc>,
        Option<chrono::DateTime<chrono::Utc>>,
    ) = sqlx::query_as("SELECT next_run_at, last_run_at FROM kb_smart_rules WHERE id = $1")
        .bind(rule.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(last_run_at.is_some());
    assert!(next_run_at > chrono::Utc::now() + chrono::Duration::minutes(59));

    let manual = svc
        .update_smart_rule(
            ALICE,
            rule.id,
            UpdateKbSmartRuleCommand {
                trigger_kind: Some(KbSmartRuleTrigger::Manual),
                ..Default::default()
            },
        )
        .await
        .expect("switch to manual");
    assert_eq!(manual.schedule_interval_minutes, None);
    assert_eq!(manual.next_run_at, None);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn run_routine_actions_persist_and_start_once_per_matching_import(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let runner = kb_core::ports::InMemoryKbRoutineRunner::default();
    let svc = KbServiceImpl::with_adapters(
        PgKbRepo::new(pool.clone()),
        kb_core::ports::InMemoryKbBlobStore::new(),
        kb_core::ports::NoopKbEmbedder,
        runner.clone(),
    );
    let boot = svc.bootstrap(ALICE).await.expect("bootstrap");
    let routine_id = Uuid::now_v7();
    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id: boot.default_database_id,
                name: "Start invoice routine".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::OnImport,
                schedule_interval_minutes: None,
                filter_query: "invoice".into(),
                actions: vec![KbSmartRuleAction::RunRoutine { routine_id }],
            },
        )
        .await
        .expect("create routine rule");
    let listed = svc
        .list_smart_rules(ALICE, boot.default_database_id)
        .await
        .expect("list rules");
    assert_eq!(listed[0].id, rule.id);
    assert_eq!(
        listed[0].actions,
        vec![KbSmartRuleAction::RunRoutine { routine_id }]
    );

    for (title, content) in [
        ("invoice-march.md", "invoice for march"),
        ("recipe.md", "pancakes"),
    ] {
        svc.create_record(
            ALICE,
            CreateKbRecordCommand {
                database_id: Some(boot.default_database_id),
                title: Some(title.into()),
                file_type: Some("md".into()),
                content: Some(content.into()),
                ..Default::default()
            },
        )
        .await
        .expect("create record");
    }
    assert_eq!(runner.started(), vec![(ALICE.to_string(), routine_id)]);

    let run = svc
        .run_smart_rule(ALICE, rule.id)
        .await
        .expect("manual run");
    assert_eq!(run.matched_count, 1);
    assert_eq!(run.started_routine_ids, vec![routine_id]);
    assert_eq!(runner.started().len(), 2);
}

/// Gives `user` edit access to the project behind a database, as sharing it does.
async fn share_database(pool: &PgPool, database_id: Uuid, user: &str) {
    sqlx::query(
        r#"
        INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
        SELECT root_project_id::uuid, 'project', $2, 'user'::entity_access_source_type, 'edit'::"AccessLevel"
        FROM kb_databases WHERE id = $1
        "#,
    )
    .bind(database_id)
    .bind(user)
    .execute(pool)
    .await
    .expect("share database");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_rules_creator_decides_what_starts_their_routines(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let runner = kb_core::ports::InMemoryKbRoutineRunner::default();
    let svc = KbServiceImpl::with_adapters(
        PgKbRepo::new(pool.clone()),
        kb_core::ports::InMemoryKbBlobStore::new(),
        kb_core::ports::NoopKbEmbedder,
        runner.clone(),
    );
    let database_id = svc
        .bootstrap(ALICE)
        .await
        .expect("bootstrap")
        .default_database_id;
    share_database(&pool, database_id, BOB).await;
    let routine_id = Uuid::now_v7();
    let run_routine = vec![KbSmartRuleAction::RunRoutine { routine_id }];
    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id,
                name: "Tag".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::OnImport,
                schedule_interval_minutes: None,
                filter_query: "invoice".into(),
                actions: vec![KbSmartRuleAction::AddTags {
                    tags: vec!["invoice".into()],
                }],
            },
        )
        .await
        .expect("create rule");

    let added = UpdateKbSmartRuleCommand {
        actions: Some(run_routine.clone()),
        ..Default::default()
    };
    let refused = svc.update_smart_rule(BOB, rule.id, added.clone()).await;
    assert!(matches!(refused, Err(KbError::Unauthorized)));
    svc.update_smart_rule(ALICE, rule.id, added)
        .await
        .expect("the creator adds a routine");

    let refused = svc
        .update_smart_rule(
            BOB,
            rule.id,
            UpdateKbSmartRuleCommand {
                filter_query: Some(String::new()),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(refused, Err(KbError::Unauthorized)));
    // Renaming the rule and switching it off redirect nothing.
    svc.update_smart_rule(
        BOB,
        rule.id,
        UpdateKbSmartRuleCommand {
            name: Some("Invoices".into()),
            enabled: Some(false),
            ..Default::default()
        },
    )
    .await
    .expect("an editor renames and switches off");
    let switch_on = UpdateKbSmartRuleCommand {
        enabled: Some(true),
        ..Default::default()
    };
    let refused = svc.update_smart_rule(BOB, rule.id, switch_on.clone()).await;
    assert!(matches!(refused, Err(KbError::Unauthorized)));
    svc.update_smart_rule(ALICE, rule.id, switch_on)
        .await
        .expect("the creator switches it on");

    // Bob's own rule stops starting his routine once he can't edit the database.
    let bobs = svc
        .create_smart_rule(
            BOB,
            CreateKbSmartRuleCommand {
                database_id,
                name: "Bob".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Manual,
                schedule_interval_minutes: None,
                filter_query: "invoice".into(),
                actions: run_routine,
            },
        )
        .await
        .expect("create rule");
    sqlx::query("DELETE FROM entity_access WHERE source_id = $1")
        .bind(BOB)
        .execute(&pool)
        .await
        .expect("unshare");
    svc.create_record(
        ALICE,
        CreateKbRecordCommand {
            database_id: Some(database_id),
            title: Some("invoice.md".into()),
            file_type: Some("md".into()),
            content: Some("invoice".into()),
            ..Default::default()
        },
    )
    .await
    .expect("create record");
    assert_eq!(runner.started(), vec![(ALICE.to_string(), routine_id)]);
    let run = svc
        .run_smart_rule(ALICE, bobs.id)
        .await
        .expect("manual run");
    assert_eq!(run.failed_routine_ids, vec![routine_id]);
    assert_eq!(runner.started().len(), 1);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn nearer_records_of_other_people_do_not_hide_the_callers(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));
    let mut near = vec![0.0_f32; 1536];
    near[0] = 1.0;
    let mut close = near.clone();
    close[1] = 0.5;
    let mine = svc
        .create_record(
            ALICE,
            CreateKbRecordCommand {
                title: Some("mine.md".into()),
                file_type: Some("md".into()),
                content: Some("quarterly plan".into()),
                embedding: Some(close),
                ..Default::default()
            },
        )
        .await
        .expect("create record");
    let theirs = svc
        .create_record(
            BOB,
            CreateKbRecordCommand {
                title: Some("theirs.md".into()),
                file_type: Some("md".into()),
                content: Some("other text".into()),
                embedding: Some(near.clone()),
                ..Default::default()
            },
        )
        .await
        .expect("create record");
    // More of Bob's records than the semantic half of a search reads.
    sqlx::query(
        r#"
        WITH copies AS (
            INSERT INTO "Document" (id, name, owner, "fileType", "projectId", uploaded)
            SELECT gen_random_uuid()::text, d.name, d.owner, d."fileType", d."projectId", d.uploaded
            FROM "Document" d, generate_series(1, 300)
            WHERE d.id = $1
            RETURNING id
        )
        INSERT INTO kb_record_meta (document_id, kb_database_id, extracted_text, embedding)
        SELECT c.id, rm.kb_database_id, rm.extracted_text, rm.embedding
        FROM copies c, kb_record_meta rm
        WHERE rm.document_id = $1
        "#,
    )
    .bind(&theirs.id)
    .execute(&pool)
    .await
    .expect("copy records");

    let found = svc
        .search(
            ALICE,
            KbSearchQuery {
                query: Some("roadmap".into()),
                query_embedding: Some(near),
                ..Default::default()
            },
        )
        .await
        .expect("search");
    assert_eq!(
        found.items.iter().map(|item| &item.id).collect::<Vec<_>>(),
        [&mine.id]
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn search_tells_quote_cards_from_other_records(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));
    let mut embedding = vec![0.0_f32; 1536];
    embedding[0] = 1.0;

    let record = |title: &str, source_object_id| CreateKbRecordCommand {
        title: Some(title.into()),
        file_type: Some("md".into()),
        content: Some("the roadmap".into()),
        embedding: Some(embedding.clone()),
        source_object_id,
        ..Default::default()
    };
    let note = svc
        .create_record(ALICE, record("note.md", None))
        .await
        .expect("note");
    let object = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO document_object (id, document_id, node_id, kind) VALUES ($1, $2, 'block1', 'paragraph')",
    )
    .bind(object)
    .bind(&note.id)
    .execute(&pool)
    .await
    .expect("object should insert");
    let quote = svc
        .create_record(ALICE, record("quote.md", Some(object)))
        .await
        .expect("quote");

    // Every shape of the search: listed, by text, by meaning, and by both.
    for (text, by_meaning) in [
        (None, false),
        (Some("roadmap"), false),
        (None, true),
        (Some("roadmap"), true),
    ] {
        let search = async |quotes| {
            let found = svc
                .search(
                    ALICE,
                    KbSearchQuery {
                        query: text.map(str::to_string),
                        query_embedding: by_meaning.then(|| embedding.clone()),
                        quotes,
                        ..Default::default()
                    },
                )
                .await
                .expect("search");
            let mut ids: Vec<_> = found.items.into_iter().map(|item| item.id).collect();
            ids.sort();
            assert_eq!(found.total_count, ids.len() as i64);
            ids
        };
        let mut both = vec![note.id.clone(), quote.id.clone()];
        both.sort();
        assert_eq!(search(None).await, both, "{text:?} {by_meaning}");
        assert_eq!(
            search(Some(true)).await,
            [quote.id.clone()],
            "{text:?} {by_meaning}"
        );
        assert_eq!(
            search(Some(false)).await,
            [note.id.clone()],
            "{text:?} {by_meaning}"
        );
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn quote_record_links_its_source_block_only_for_readers_of_the_source(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));

    let source = Uuid::now_v7();
    let card = Uuid::now_v7();
    for (id, owner) in [(source, ALICE), (card, BOB)] {
        sqlx::query(
            r#"INSERT INTO "Document" (id, name, owner, "fileType", uploaded, "contentState", "contentLocation")
               VALUES ($1, 'doc', $2, 'md', TRUE, 'ready', 'sync_service')"#,
        )
        .bind(id.to_string())
        .bind(owner)
        .execute(&pool)
        .await
        .expect("document should insert");
    }
    let object = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO document_object (id, document_id, node_id, kind) VALUES ($1, $2, 'block1', 'paragraph')",
    )
    .bind(object)
    .bind(source.to_string())
    .execute(&pool)
    .await
    .expect("object should insert");
    let quote = || CreateKbRecordCommand {
        document_id: Some(card.to_string()),
        content: Some("the quoted sentence".into()),
        source_object_id: Some(object),
        ..Default::default()
    };

    // Bob cannot quote a block he cannot view, and nothing is captured.
    assert!(matches!(
        svc.create_record(BOB, quote()).await,
        Err(KbError::NotFound)
    ));
    assert!(matches!(
        svc.get_record(BOB, &card.to_string()).await,
        Err(KbError::NotFound)
    ));

    sqlx::query(
        r#"INSERT INTO entity_access (entity_id, entity_type, source_id, source_type, access_level)
           VALUES ($1, 'document', $2, 'user', 'view')"#,
    )
    .bind(source)
    .bind(BOB)
    .execute(&pool)
    .await
    .expect("grant should insert");
    svc.create_record(BOB, quote()).await.expect("quote");
    let detail = svc
        .get_record(BOB, &card.to_string())
        .await
        .expect("detail");
    assert_eq!(detail.source_object_id, Some(object));
    assert_eq!(detail.extracted_text, "the quoted sentence");
    // Capturing a live document leaves its content where it is.
    let location: Option<String> =
        sqlx::query_scalar(r#"SELECT "contentLocation"::text FROM "Document" WHERE id = $1"#)
            .bind(card.to_string())
            .fetch_one(&pool)
            .await
            .expect("location");
    assert_eq!(location.as_deref(), Some("sync_service"));

    // Losing the source hides the link; the card stays.
    sqlx::query("DELETE FROM entity_access WHERE entity_id = $1")
        .bind(source)
        .execute(&pool)
        .await
        .expect("revoke");
    let detail = svc
        .get_record(BOB, &card.to_string())
        .await
        .expect("detail");
    assert_eq!(detail.source_object_id, None);

    sqlx::query("DELETE FROM document_object WHERE id = $1")
        .bind(object)
        .execute(&pool)
        .await
        .expect("the source block can still be deleted");
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_rules_creator_decides_what_a_scheduled_rule_does_as_them(pool: PgPool) {
    insert_user(&pool, ALICE).await;
    insert_user(&pool, BOB).await;
    let svc = KbServiceImpl::in_memory(PgKbRepo::new(pool.clone()));
    let database_id = svc
        .bootstrap(ALICE)
        .await
        .expect("bootstrap")
        .default_database_id;
    share_database(&pool, database_id, BOB).await;
    let tag = |name: &str| {
        vec![KbSmartRuleAction::AddTags {
            tags: vec![name.into()],
        }]
    };
    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id,
                name: "Tag".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Scheduled,
                schedule_interval_minutes: Some(60),
                filter_query: "invoice".into(),
                actions: tag("invoice"),
            },
        )
        .await
        .expect("create rule");

    for redirect in [
        UpdateKbSmartRuleCommand {
            filter_query: Some(String::new()),
            ..Default::default()
        },
        UpdateKbSmartRuleCommand {
            actions: Some(tag("everything")),
            ..Default::default()
        },
        UpdateKbSmartRuleCommand {
            schedule_interval_minutes: Some(15),
            ..Default::default()
        },
    ] {
        let refused = svc.update_smart_rule(BOB, rule.id, redirect.clone()).await;
        assert!(
            matches!(refused, Err(KbError::Unauthorized)),
            "{redirect:?}"
        );
    }
    svc.update_smart_rule(
        BOB,
        rule.id,
        UpdateKbSmartRuleCommand {
            enabled: Some(false),
            ..Default::default()
        },
    )
    .await
    .expect("an editor switches it off");
    svc.update_smart_rule(
        ALICE,
        rule.id,
        UpdateKbSmartRuleCommand {
            enabled: Some(true),
            actions: Some(tag("paid")),
            ..Default::default()
        },
    )
    .await
    .expect("the creator changes it");
}

/// A service, a rule that tags invoices, and 601 records of which only the ones
/// numbered above 598 are invoices: past the 500 a run once stopped at.
async fn tag_rule_over_601_records(
    pool: &PgPool,
) -> (
    KbServiceImpl<
        PgKbRepo,
        kb_core::ports::InMemoryKbBlobStore,
        kb_core::ports::NoopKbEmbedder,
        kb_core::ports::InMemoryKbRoutineRunner,
    >,
    kb_core::models::KbSmartRule,
) {
    insert_user(pool, ALICE).await;
    let svc = KbServiceImpl::with_adapters(
        PgKbRepo::new(pool.clone()),
        kb_core::ports::InMemoryKbBlobStore::new(),
        kb_core::ports::NoopKbEmbedder,
        kb_core::ports::InMemoryKbRoutineRunner::default(),
    );
    let boot = svc.bootstrap(ALICE).await.expect("bootstrap");
    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id: boot.default_database_id,
                name: "Tag invoices".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Manual,
                schedule_interval_minutes: None,
                filter_query: "invoice".into(),
                actions: vec![KbSmartRuleAction::AddTags {
                    tags: vec!["paid".into()],
                }],
            },
        )
        .await
        .expect("create rule");
    sqlx::query(
        r#"
        WITH docs AS (
            INSERT INTO "Document" (id, name, owner, "fileType")
            SELECT gen_random_uuid()::text, 'note ' || n, $1, 'md'
            FROM generate_series(1, 601) n
            RETURNING id, name
        )
        INSERT INTO kb_record_meta (document_id, kb_database_id, extracted_text, created_at)
        SELECT id, $2,
               CASE WHEN split_part(name, ' ', 2)::int > 598 THEN 'invoice' ELSE 'other' END,
               NOW() + make_interval(secs => split_part(name, ' ', 2)::int)
        FROM docs
        "#,
    )
    .bind(ALICE)
    .bind(boot.default_database_id)
    .execute(pool)
    .await
    .expect("insert records");
    (svc, rule)
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_rule_run_reaches_every_record_of_a_large_database(pool: PgPool) {
    let (svc, rule) = tag_rule_over_601_records(&pool).await;

    let run = svc.run_smart_rule(ALICE, rule.id).await.expect("first run");
    assert_eq!(run.matched_count, 3);
    assert_eq!(run.modified_record_ids.len(), 3);

    // The tags of the first run are seen, so a second one changes nothing.
    let again = svc
        .run_smart_rule(ALICE, rule.id)
        .await
        .expect("second run");
    assert_eq!(again.matched_count, 3);
    assert!(again.modified_record_ids.is_empty());
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_record_that_fails_does_not_keep_later_ones_from_a_rule(pool: PgPool) {
    let (svc, rule) = tag_rule_over_601_records(&pool).await;
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION refuse_note_599() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF EXISTS (SELECT 1 FROM "Document" WHERE id = NEW.entity_id AND name = 'note 599') THEN
                RAISE EXCEPTION 'refused';
            END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER refuse_note_599 BEFORE INSERT OR UPDATE ON entity_properties
            FOR EACH ROW EXECUTE FUNCTION refuse_note_599();
        "#,
    )
    .execute(&pool)
    .await
    .expect("make one record fail");

    svc.run_smart_rule(ALICE, rule.id)
        .await
        .expect_err("the failure is reported");

    let tagged: Vec<String> = sqlx::query_scalar(
        r#"SELECT d.name FROM entity_properties ep JOIN "Document" d ON d.id = ep.entity_id ORDER BY d.name"#,
    )
    .fetch_all(&pool)
    .await
    .expect("tagged records");
    assert_eq!(tagged, ["note 600", "note 601"]);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_rule_edited_during_its_run_changes_nothing_more(pool: PgPool) {
    let (svc, rule) = tag_rule_over_601_records(&pool).await;
    let mut run = svc.run_smart_rule(ALICE, rule.id).await.expect("run");
    let record = run.modified_record_ids.clone();
    let root: String = sqlx::query_scalar("SELECT root_project_id FROM kb_databases WHERE id = $1")
        .bind(rule.database_id)
        .fetch_one(&pool)
        .await
        .expect("root folder");
    let repo = PgKbRepo::new(pool.clone());
    repo.apply_smart_rule_batch(ALICE, &root, &record, &mut run)
        .await
        .map(|applied| assert!(applied))
        .expect("the rule is unchanged");

    svc.update_smart_rule(
        ALICE,
        rule.id,
        UpdateKbSmartRuleCommand {
            name: Some("Tag receipts".into()),
            ..Default::default()
        },
    )
    .await
    .expect("edit rule");

    let stopped = repo
        .apply_smart_rule_batch(ALICE, &root, &record, &mut run)
        .await;
    assert!(!stopped.expect("the batch reads the rule"));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn a_failing_record_does_not_cost_the_moved_ones_their_routine(pool: PgPool) {
    let (_, tag_rule) = tag_rule_over_601_records(&pool).await;
    let runner = kb_core::ports::InMemoryKbRoutineRunner::default();
    let svc = KbServiceImpl::with_adapters(
        PgKbRepo::new(pool.clone()),
        kb_core::ports::InMemoryKbBlobStore::new(),
        kb_core::ports::NoopKbEmbedder,
        runner.clone(),
    );
    let group = svc
        .create_group(
            ALICE,
            CreateKbGroupCommand {
                database_id: tag_rule.database_id,
                parent_group_id: None,
                name: "Invoices".into(),
                icon: None,
            },
        )
        .await
        .expect("create group");
    let routine_id = Uuid::now_v7();
    let rule = svc
        .create_smart_rule(
            ALICE,
            CreateKbSmartRuleCommand {
                database_id: tag_rule.database_id,
                name: "File invoices".into(),
                enabled: true,
                trigger_kind: KbSmartRuleTrigger::Manual,
                schedule_interval_minutes: None,
                filter_query: "invoice state:inbox".into(),
                actions: vec![
                    KbSmartRuleAction::MoveToGroup {
                        group_id: group.project_id,
                    },
                    KbSmartRuleAction::RunRoutine { routine_id },
                ],
            },
        )
        .await
        .expect("create rule");
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION refuse_note_599() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.name = 'note 599' THEN RAISE EXCEPTION 'refused'; END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER refuse_note_599 BEFORE UPDATE ON "Document"
            FOR EACH ROW EXECUTE FUNCTION refuse_note_599();
        "#,
    )
    .execute(&pool)
    .await
    .expect("make one record fail");

    svc.run_smart_rule(ALICE, rule.id)
        .await
        .expect_err("the failure is reported");

    assert_eq!(runner.started(), vec![(ALICE.to_string(), routine_id)]);
}
