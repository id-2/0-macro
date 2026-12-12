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
use crate::domain::{
    models::{
        CaptureSource, CreateKbGroupCommand, CreateKbRecordCommand, CreateKbSmartGroupCommand,
        InboxState, KbError, KbSearchQuery, KbSmartGroupPredicate, KbSortField, SortDirection,
        TagScope, UpdateKbRecordCommand, UpdateKbRecordTagsCommand,
    },
    ports::KbService,
    service::KbServiceImpl,
};

const ALICE: &str = "macro|kb-alice@rox.one";
const BOB: &str = "macro|kb-bob@rox.one";
const CAROL: &str = "macro|kb-carol@rox.one";

async fn insert_user(pool: &PgPool, id: &str) {
    let macro_user_id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO rox_user (id, username, email, stripe_customer_id) VALUES ($1, $2, $2, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(macro_user_id)
    .bind(id)
    .execute(pool)
    .await
    .expect("rox_user should insert");

    sqlx::query(
        r#"INSERT INTO "User" (id, email, rox_user_id) VALUES ($1, $1, $2) ON CONFLICT DO NOTHING"#,
    )
    .bind(id)
    .bind(macro_user_id)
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

    let svc = KbServiceImpl::new(PgKbRepo::new(pool.clone()));

    // 1. Bootstrap Alice's Inbox idempotently.
    let boot1 = svc.bootstrap(ALICE).await.expect("bootstrap 1");
    let boot2 = svc.bootstrap(ALICE).await.expect("bootstrap 2");
    assert_eq!(boot1.default_database_id, boot2.default_database_id);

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
                sort_direction: SortDirection::Desc,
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
        .run_smart_group(ALICE, sg.id, Some(25), None)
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
    let svc = KbServiceImpl::new(repo.clone());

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
    let evidence_dir = "/Users/t/.aidevops/.agent-workspace/tmp/kb-phase1-evidence";
    let _ = fs::create_dir_all(evidence_dir);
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
    let _ = fs::write(format!("{evidence_dir}/benchmark-10k.txt"), &report);

    assert!(
        p95_ms < 400.0,
        "10k search p95 ({p95_ms:.2}ms) exceeded 400ms budget"
    );
}
