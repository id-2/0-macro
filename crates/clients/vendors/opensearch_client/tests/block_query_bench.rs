//! Latency of a cross-document block query over 100,000 readable blocks.
//!
//! Seeds 1,000 readable documents (half owned by the viewer, half shared
//! with them by id) with 100 tagged blocks each, plus 200 documents of
//! another owner the viewer cannot read, then times the query a saved
//! "unfinished tasks" view runs: one tag, one field equal to a value, the first
//! 100 results. It fails when the 95th percentile exceeds 300 ms. It times the
//! index query only: `POST /search/blocks` also reads the caller's shared
//! documents and rechecks the returned ones, as a document search does.
//!
//! Needs an OpenSearch with the `blocks` alias of
//! `infra/stacks/opensearch/helpers/scripts/create_indices.ts` holding no
//! other blocks, at `SEARCH_TEST_OPENSEARCH_URL` (default
//! `http://localhost:9200`), so `cargo test` runs it only when asked
//! (`--test block_query_bench`, `test = false` in `Cargo.toml`). It removes
//! what it seeded.

use std::time::{Duration, Instant};

use anyhow::ensure;
use opensearch::{
    DeleteByQueryParts, OpenSearch,
    http::{
        Url,
        transport::{SingleNodeConnectionPool, TransportBuilder},
    },
    indices::IndicesRefreshParts,
};
use opensearch_client::{
    OpensearchClient,
    block::{
        BlockDocument, BlockFieldFilter, BlockFieldMatch, BlockSearchArgs, IndexedBlock,
        IndexedBlockField, MAX_BLOCK_RESULTS,
    },
};

const DEFAULT_OPENSEARCH_URL: &str = "http://localhost:9200";
const VIEWER: &str = "macro|block-bench-viewer@example.com";
const OTHER: &str = "macro|block-bench-other@example.com";
const ID_PREFIX: &str = "b10c0000-bench";
const READABLE_DOCUMENTS: usize = 1_000;
const HIDDEN_DOCUMENTS: usize = 200;
const BLOCKS_PER_DOCUMENT: usize = 100;
const WARMUP: usize = 20;
const RUNS: usize = 200;
const P95_BUDGET: Duration = Duration::from_millis(300);

fn document_id(n: usize) -> String {
    format!("{ID_PREFIX}-{n:06}")
}

/// Every third block is done; the rest are open tasks.
fn blocks(document: usize) -> Vec<IndexedBlock> {
    (0..BLOCKS_PER_DOCUMENT)
        .map(|n| IndexedBlock {
            node_id: format!("node-{n:03}"),
            kind: "listitem".to_owned(),
            text: format!("Task {n} of document {document}"),
            tags: vec!["Задача".to_owned()],
            fields: vec![
                IndexedBlockField {
                    name: "Состояние".to_owned(),
                    kind: "text".to_owned(),
                    value: if n % 3 == 0 {
                        "Готово"
                    } else {
                        "В работе"
                    }
                    .to_owned(),
                },
                IndexedBlockField {
                    name: "Оценка".to_owned(),
                    kind: "number".to_owned(),
                    value: (n % 8).to_string(),
                },
            ],
        })
        .collect()
}

async fn remove_seeded(raw: &OpenSearch) -> anyhow::Result<()> {
    // A seed that failed part way wrote blocks a delete sees only after a
    // refresh.
    refresh(raw).await?;
    let response = raw
        .delete_by_query(DeleteByQueryParts::Index(&["blocks"]))
        .refresh(true)
        // OpenSearch 3 answers with a header per scroll batch; 120 batches of
        // the default 1,000 overflow the HTTP client's header limit.
        .scroll_size(10_000)
        .body(serde_json::json!({ "query": { "prefix": { "entity_id": ID_PREFIX } } }))
        .send()
        .await?;
    let status = response.status_code();
    let body = response.text().await?;
    ensure!(status.is_success(), "removing seeded blocks failed: {body}");
    Ok(())
}

async fn refresh(raw: &OpenSearch) -> anyhow::Result<()> {
    let response = raw
        .indices()
        .refresh(IndicesRefreshParts::Index(&["blocks"]))
        .send()
        .await?;
    // Read the body even on success so the connection is reusable.
    let status = response.status_code();
    let body = response.text().await?;
    ensure!(
        status.is_success(),
        "refreshing the blocks index failed: {body}"
    );
    Ok(())
}

fn percentile(sorted: &[Duration], p: usize) -> Duration {
    sorted[(sorted.len() * p).div_ceil(100).saturating_sub(1)]
}

#[tokio::test]
async fn first_hundred_unfinished_tasks_of_100k_readable_blocks_within_300ms_p95()
-> anyhow::Result<()> {
    #[expect(
        clippy::disallowed_methods,
        reason = "test support: where the test cluster answers comes from the process environment"
    )]
    let url = std::env::var("SEARCH_TEST_OPENSEARCH_URL")
        .unwrap_or_else(|_| DEFAULT_OPENSEARCH_URL.to_string());
    let client = OpensearchClient::new(url.clone(), String::new(), String::new())?;
    let raw = OpenSearch::new(
        TransportBuilder::new(SingleNodeConnectionPool::new(Url::parse(&url)?))
            .disable_proxy()
            .build()?,
    );
    remove_seeded(&raw).await?;

    // The query a saved view of unfinished tasks sends: the tag and a field
    // that must equal a value (`blockQueryRequest` in the web app).
    let args = BlockSearchArgs {
        user_id: VIEWER.to_owned(),
        document_ids: (READABLE_DOCUMENTS / 2..READABLE_DOCUMENTS)
            .map(document_id)
            .collect(),
        ids_only: false,
        tags: vec!["Задача".to_owned()],
        fields: vec![BlockFieldFilter {
            name: "Состояние".to_owned(),
            matches: BlockFieldMatch::AnyOf(vec!["В работе".to_owned()]),
            or_derived: false,
        }],
        text: None,
        size: MAX_BLOCK_RESULTS,
        after: None,
    };
    // Everything that writes runs inside the cleanup's scope.
    let result = async {
        let seeded = Instant::now();
        for n in 0..READABLE_DOCUMENTS + HIDDEN_DOCUMENTS {
            let id = document_id(n);
            let owner = if n < READABLE_DOCUMENTS / 2 {
                VIEWER
            } else {
                OTHER
            };
            let name = format!("Plan {n}");
            let document = BlockDocument {
                document_id: &id,
                owner_id: owner,
                document_name: &name,
                updated_at_millis: 1_763_000_000_000 + i64::try_from(n)?,
            };
            client.replace_document_blocks(document, &blocks(n)).await?;
        }
        refresh(&raw).await?;
        eprintln!(
            "seeded {} blocks in {:.1?}",
            (READABLE_DOCUMENTS + HIDDEN_DOCUMENTS) * BLOCKS_PER_DOCUMENT,
            seeded.elapsed()
        );

        let first = client.search_blocks(&args).await?;
        let open_per_document = BLOCKS_PER_DOCUMENT - BLOCKS_PER_DOCUMENT.div_ceil(3);
        let readable_open = READABLE_DOCUMENTS * open_per_document;
        ensure!(
            first.total == u64::try_from(readable_open)?,
            "expected {readable_open} readable unfinished tasks, got {}",
            first.total
        );
        ensure!(first.hits.len() == MAX_BLOCK_RESULTS, "expected a full first page");
        let hidden = document_id(READABLE_DOCUMENTS);
        ensure!(
            first.hits.iter().all(|hit| hit.document_id < hidden),
            "a block of an unreadable document was returned"
        );
        for _ in 0..WARMUP {
            client.search_blocks(&args).await?;
        }
        let mut timings = Vec::with_capacity(RUNS);
        for _ in 0..RUNS {
            let started = Instant::now();
            client.search_blocks(&args).await?;
            timings.push(started.elapsed());
        }
        timings.sort();
        let p95 = percentile(&timings, 95);
        eprintln!(
            "block query over {} readable blocks, {RUNS} runs: p50 {:.1?}, p95 {p95:.1?}, p99 {:.1?}, max {:.1?}",
            READABLE_DOCUMENTS * BLOCKS_PER_DOCUMENT,
            percentile(&timings, 50),
            percentile(&timings, 99),
            timings[RUNS - 1],
        );
        ensure!(p95 <= P95_BUDGET, "p95 {p95:?} exceeds {P95_BUDGET:?}");
        Ok(())
    }
    .await;
    let removed = remove_seeded(&raw).await;
    result.and(removed)
}
