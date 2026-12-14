# Historical mail import: database validation

Validated on 2026-12-14 using synthetic data and a separate, local PostgreSQL process. This review covers the historical-import repository, new original-source storage, cleanup reference guards, and compatibility of three ROX inbox catalog statements now supplied by the rebased main branch. It does not exercise a deployed email service or production mail.

## Review result

No remaining blocker was found within the measured SQL and migration scope after two fixes: committed objects leave the cleanup queue, and import-receipt assembly uses a fenced primary-key lookup instead of a join that can scan the entire message table. The supported conclusion is bounded local behavior suitable for PR review. Production-scale performance and full application compilation remain separate gates.

The final receipt query has SHA-256 `acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96`. Its `LEFT JOIN LATERAL (... WHERE id = i.message_id OFFSET 0)` preserves the existing receipt and deletion-tombstone projection while preventing the optimizer from hashing every message. Under deliberately stale statistics, PostgreSQL estimated 10–20 ledger rows for an actual 20,000-row page; the final plan still used the ledger index and `email_messages_pkey`.

## Environment and evidence

PostgreSQL **14.25**, PGDG package `14.25-1.pgdg13+1`, ran on numeric loopback with synthetic credentials. Packages were verified through signed APT metadata and extracted into the validation workspace; no system service or hosted database was changed. This is the same PostgreSQL major version as the [production configuration](../infra/stacks/macrodb/Pulumi.prod.yaml), which specifies **14.22**, but not the exact same patch version. The measured fixture applied **1,192 baseline migrations** followed by the historical-import migration: **1,193 successful migrations**. After rebasing onto `facf0bd59bbb4b56bfa1be2309dd82aeb6d1c3cf`, the official SQLx CLI applied the two upstream calendar-provider migrations, bringing the fixture to **1,195 successful migrations** (1,194 on the new base plus this import migration). These additions change calendar provider constraints; all measured SQL literals remained unchanged. This was an application-compatibility check, not a new performance run or a native-ROX feature audit.

The [machine-readable plan evidence](historical-mail-import-plans.json) records every final SQL literal, source path, query hash, scenario, execution time, buffer counts, and plan-node row counts. It contains only synthetic fixture counts and SQL with bound parameters. It retains **296 measured executions of 25 data statements**: 22 belonging to this change and three unchanged upstream inbox-catalog statements, explicitly marked below. The local timeout utility statement has no data plan. Ten test-only macro literals are excluded from this performance table.

All statements were prepared and executed under both `force_custom_plan` and `force_generic_plan`, twice each, with fresh and stale statistics. Mutations ran in rolled-back transactions. Settings were `random_page_cost=1.1`, `work_mem=16MB`, `jit=off`, `shared_buffers=32MB`, and a 60-second measurement timeout. “First” means the first measured execution, not a controlled cold cache. Times reflect a constrained shared host and are not latency targets.

For the initial statement matrix, a one-row fixture was analyzed before loading the larger data; stale runs preceded a full `ANALYZE` and fresh runs on that same data. The final receipt-query retest used a separate full-schema stale database: one sentinel row per measured table was analyzed, then the measured rows were copied without another `ANALYZE`. That retest has one extra message and one extra ledger row. No catalog statistics were manually edited.

| Relation | Measured rows |
| --- | ---: |
| `email_import_jobs` | 1,100 |
| `email_import_items` | 200,000 |
| `email_messages` | 100,000 |
| `email_threads` | 100,000 |
| `email_message_source_blobs` | 99,999 |
| `email_attachment_blobs` | 100,000 |
| `email_draft_object_cleanup` | 1,026 |

The ledger contains 100,000 rows for one owner and 100,000 background rows. This is below the query-review guideline's ten-times background target; the message fixture is also far below the documented production tier of more than 100 million messages. A larger fixture load hit a 120-second seed timeout, so loading was capped and batched rather than treated as a successful scale test. Cleanup-queue and multi-inbox scale beyond the stated fixtures are unproven.

## Per-statement query review

Buffer accesses below are the maximum top-level shared hit-plus-read count across each statement's cases. They count repeated accesses, not distinct disk pages. The individual runs and full query hashes are in the JSON evidence. No final measured statement spilled temporary blocks to disk.

| Statement | SQL SHA-256 prefix | Observed access or input bound | Maximum ms | Maximum buffer accesses | Scope |
| --- | --- | --- | ---: | ---: | --- |
| Set local transaction timeout | `f01332ffd295` | Utility statement; no data read; accepted by live SQLx | — | — | This PR |
| Lock destination link | `48789f9f64f3` | 1 link by primary key | 5.433 | 7 | This PR |
| Locate owned job | `f8a39a51f2c5` | 1 job by primary key + owner | 2.267 | 8 | This PR |
| Lock owned job | `37bc65c16cc5` | 1 job by primary key + owner | 0.889 | 6 | This PR |
| Read one item state | `c1279a6b0675` | At most 1,000 items in one job under stale stats | 51.684 | 247 | This PR |
| Assemble receipts and tombstones | `acbe35351da9` | 20,000 receipts + at most 1 message lookup each | 551.543 | 80,490 | This PR |
| Create immutable job | `c090dcae47de` | 1 insert/conflict key | 6.706 | 32 | This PR |
| Lock conflicting job ID | `0db0e3de371d` | 1 job by primary key | 0.388 | 4 | This PR |
| Insert manifest items | `43c24192abc6` | 1,000 input items | 162.007 | 8,896 | This PR |
| List owned jobs | `461198acbd3d` | 20 job rows; owner-page index | 2.855 | 65 | This PR |
| Get owned job | `a5ff1efedd67` | 1 job + 1 destination link | 0.535 | 8 | This PR |
| Control job state | `5691cbf6da4d` | 1 job by primary key | 4.003 | 34 | This PR |
| Register upload cleanup reservations | `4d0ad6e25688` | 1,025 supplied object keys | 41.294 | 8,646 | This PR |
| Lock safe upload reservations | `260192f1a1ff` | 1,025 supplied keys; queue fixture 1,026 rows | 38.210 | 3,264 | This PR |
| Save original MIME reference | `ce9f4b6701e8` | 1 message-source reference | 93.028 | 79 | This PR |
| Save attachment references | `2acc7a92b49e` | 1,024 attachment references | 137.349 | 8,572 | This PR |
| Remove committed reservations | `34d2b1aef905` | 1,025 supplied keys; queue fixture 1,026 rows | 5.142 | 3,264 | This PR |
| Record imported receipt | `43095b0634b9` | At most 1,000 candidates in one job under stale stats | 3.780 | 284 | This PR |
| Complete or continue job after import | `6db059d33f47` | At most 1,000 items in one job | 19.067 | 53 | This PR |
| Record terminal or retryable failure | `f7056d5e2906` | At most 1,000 candidates in one job under stale stats | 24.480 | 284 | This PR |
| Complete or continue job after failure | `502b92fa79f4` | At most 1,000 items in one job | 4.500 | 55 | This PR |
| Read original MIME source location | `02810d4604d4` | 1 message + 1 link + 0–1 source reference | 3.415 | 12 | This PR |
| Claim unreferenced cleanup object | `4ae1ee5ba99e` | 1 due candidate; source/attachment key index probes | 4.309 | 22 | This PR |
| Read owned/delegated inbox catalog | `54b02859109f` | Owned/delegated link scope; 1 matching fixture link | 21.487 | 22 | Upstream; unchanged |
| Read REST inbox catalog | `c367b6b701ff` | Owned/delegated link scope; 1 matching fixture link | 1.698 | 25 | Upstream; unchanged |
| Read enriched inbox details | `b42174b6959f` | Owned/delegated link scope; 1 matching fixture link | 1.463 | 25 | Upstream; unchanged |

The point-item queries sometimes chose the job/ordinal index and filtered up to 999 other items when statistics were stale. Their work remains confined to one job: the database enforces unique ordinals in the range 1–1,000. Completion checks have that same parent bound. This is not a claim that every item query always uses the composite primary key.

The maximum receipt page is deliberately **20 jobs × 1,000 items = 20,000 receipts**. It therefore performs up to 20,000 message primary-key probes; those loops scale with the explicit page bound, not total mailbox size. Missing job IDs returned zero rows without a global scan. The final 20,000-row cases were:

| Statistics / prepared plan | First ms | Repeated ms | First shared hit/read | Repeated shared hit/read |
| --- | ---: | ---: | ---: | ---: |
| Fresh / custom | 551.543 | 153.549 | 79,180 / 1,310 | 80,490 / 0 |
| Fresh / generic | 187.024 | 122.662 | 80,490 / 0 | 80,490 / 0 |
| Stale / custom | 484.898 | 122.089 | 79,724 / 766 | 80,400 / 90 |
| Stale / generic | 107.826 | 211.472 | 80,490 / 0 | 80,490 / 0 |

The repaired query passed all 16 final variants, including missing IDs, with no sequential scan of the message or ledger tables. The earlier unfenced query had scanned all 100,000 messages in both fresh prepared-plan modes; those obsolete runs are excluded from the final JSON.

## Migration review

Migration: [20261211050002_historical_mail_imports.sql](../crates/rox_db/rox_db_client/migrations/20261211050002_historical_mail_imports.sql).

SHA-256: `7550846eab7a12bc9e65515dcb7a2992497d39d2d671329d32670db28641e0e4`.

| Migration statement | Lock or work assessment | Review |
| --- | --- | --- |
| `SET LOCAL lock_timeout` | Bounds DDL lock waiting to one second | Explicit bound |
| `SET LOCAL statement_timeout` | Bounds migration statements to 15 seconds | Explicit bound |
| Create `email_import_jobs` | New empty table; FK briefly requires `ShareRowExclusiveLock` on existing `email_links` | No existing-row rewrite |
| Create owner/page index | Indexes only the new empty jobs table | Supports owner/date pagination |
| Create target-link index | Indexes only the new empty jobs table | Supports FK deletion scope |
| Create `email_import_items` | New empty child table; job/key primary key and unique ordinal bounded to 1–1,000 | Receipt IDs deliberately survive message deletion |
| Create `email_message_source_blobs` | New empty table; FK briefly requires `ShareRowExclusiveLock` on existing `email_messages` | No existing-row rewrite; source bytes capped at 32 MiB |
| Create source-object index | Indexes only the new empty source table | Supports cleanup reference lookup |
| Create deletion-queue function | New function; inserts distinct raw/attachment keys, at most 1,025 per deleted source | Preserves existing cleanup leases |
| Create source deletion trigger | Trigger belongs only to the new source table | No trigger added to existing message tables |
| Comment jobs table | Metadata on a new table | Describes frozen owner-scoped manifests |
| Comment items table | Metadata on a new table | Describes immutable per-occurrence receipts |
| Comment source table | Metadata on a new table | Describes normal message authorization and deferred cleanup |

The migration is additive, but not lock-free: new foreign keys briefly lock the referenced existing tables. Lock capture during local application confirmed that profile. The timeout bounds apply to the migration transaction. No baseline migration was modified.

## Persistence, cleanup, and authorization checks

A direct PostgreSQL transaction saved one source and two attachment references, then removed their staging reservations: **zero** cleanup rows remained. Deleting the message cascaded the references and enqueued **three** unique object keys. Another transaction saved two attachment records sharing the same decoded-object key; deletion produced **two** cleanup rows total, one original plus one shared attachment object. Repeated attachment keys therefore do not violate attachment-reference uniqueness or double-enqueue cleanup.

The final receipt projection was compared in both directions against the original projection after an actual message deletion: zero differing rows, 20,000 total receipts, and exactly one deletion tombstone. Fixture mutations were rolled back.

Repository review confirmed the link→job lock order, owner/provider/removal checks, immutable imported/failed receipts, and fresh upload-attempt object namespaces. Commit requires every cleanup reservation to exist, remain in the future, and have no lease. Source and attachment references, reservation removal, and the imported receipt commit together. A later source deletion queues its exact original and attachment keys again.

The import API is limited to an authorized human owner. Existing message, attachment, and source readers still use normal inbox delegation and sharing rules; owner-only job creation does not make shared destination contents private. All Mail reads use the selected ROX link IDs without a provider or active-sync exclusion. The repository regression covers an inactive ROX link, but that full repository Rust test was not executed by this database-only harness.

## SQLx cache and remaining gates

Official SQLx **0.8.6** generated the cache from the exact SQL against the live local schema, using the repository's vendored PostgreSQL driver. The scoped compiler used its locked validation-crate dependencies; it did not compile the complete application's Rust call sites. The final receipt query was separately compiled with the real receipt field types after its plan fix. Its generated metadata file has SHA-256 `7956e05341a88a436c80fc205fc9c2a3558685de38a866ee2d96ab50c9dcfbb2`.

The final rebased accounting is **33 changed macro literals** (23 production, including the timeout utility, and 10 test-only), plus **three unchanged upstream catalog literals**. All **36** current source literals exactly match their official cache entries. There are **35 new cache files relative to the rebased main** and **1 pre-existing file**, all pre-existing files byte-identical. The obsolete unfenced import-receipt cache was removed only after confirming that its SQL no longer occurs in Rust/SQL source and that the cache was introduced by this change. No unrelated base cache was removed.

Final receipt cache: [query-acbe3535….json](../.sqlx/query-acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96.json).

These checks do not replace the repository's normal `just prepare_db`, complete Rust application build, full repository integration tests, or a running browser→HTTP→S3→PostgreSQL stack. The local proof used native PostgreSQL and scoped SQLx macros; no real provider account, production mail, hosted database, merge, or deployment was involved. Before deployment, run the full application and database gates and measure the retained statement bounds on a representative larger database, including cleanup backlog and many delegated inboxes.
