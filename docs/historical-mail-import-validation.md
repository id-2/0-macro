# Historical mail import: database validation

Validated on 2026-12-14 using synthetic data and a separate, local PostgreSQL process. This review covers the historical-import repository, new original-source storage, cleanup reference guards, and compatibility of three ROX inbox catalog statements now supplied by the rebased main branch. It does not exercise a deployed email service or production mail.

## Review result

No remaining blocker was found within the measured SQL and migration scope after the cleanup and receipt-query fixes, followed by the revised owner-row lock. Committed objects leave the cleanup queue, receipt assembly uses a fenced primary-key lookup, and the owner lock remains a single indexed lookup while allowing concurrent foreign-key key-share locks. The supported conclusion is bounded local behavior suitable for PR review. Production-scale performance and the full workspace gates remain separate; the actual email-service build and application fixtures are recorded below.

The final receipt query has SHA-256 `acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96`. Its `LEFT JOIN LATERAL (... WHERE id = i.message_id OFFSET 0)` preserves the existing receipt and deletion-tombstone projection while preventing the optimizer from hashing every message. Under deliberately stale statistics, PostgreSQL estimated 10–20 ledger rows for an actual 20,000-row page; the final plan still used the ledger index and `email_messages_pkey`.

## Environment and evidence

PostgreSQL **14.25**, PGDG package `14.25-1.pgdg13+1`, ran on numeric loopback with synthetic credentials. Packages were verified through signed APT metadata and extracted into the validation workspace; no system service or hosted database was changed. This is the same PostgreSQL major version as the [production configuration](../infra/stacks/macrodb/Pulumi.prod.yaml), which specifies **14.22**, but not the exact same patch version. The measured fixture applied **1,192 baseline migrations** followed by the historical-import migration: **1,193 successful migrations**. After rebasing onto `facf0bd59bbb4b56bfa1be2309dd82aeb6d1c3cf`, the official SQLx CLI applied the two upstream calendar-provider migrations, bringing the fixture to **1,195 successful migrations** (1,194 on the new base plus this import migration). These additions change calendar provider constraints; all measured SQL literals remained unchanged. This was an application-compatibility check, not a new performance run or a native-ROX feature audit.

The [machine-readable plan evidence](historical-mail-import-plans.json) records every final SQL literal, source path, query hash, scenario, execution time, buffer counts, and plan-node row counts. It contains only synthetic fixture counts and SQL with bound parameters. It retains **296 measured executions of 25 data statements**: 22 belonging to this change and three unchanged upstream inbox-catalog statements, explicitly marked below. The local timeout and read-isolation utility statements have no data plans. Nineteen test-only macro literals are excluded from this performance table.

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
| Set read snapshot isolation | `536900a16f8e` | Utility statement; local PostgreSQL verified repeatable read and read-only settings | — | — | This PR |
| Lock destination link | `e3ddb81fc67d` | 1 link by primary key; 110,000-link follow-up fixture | 0.399 | 8 | This PR |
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
| Read original MIME source location | `90c2c4b29a80` | 1 message + 1 link + 0–1 source reference; 100,000-message follow-up | 0.287 | 11 | This PR |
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

## Follow-up transaction review

The owner-row lock now uses `FOR NO KEY UPDATE`. It still excludes inbox lifecycle updates but permits the `KEY SHARE` lock acquired by concurrent contact foreign-key checks. Contact projection uses the caller's transaction after the owner, job, and upload-reservation checks; a later failure rolls those address changes back with the message. Existing contact SQL, normalization, and deterministic ordering remain unchanged. The repository regressions cover rejected/failed projections and concurrent contact insertion; their runtime status is tracked separately from these SQL measurements.

The exact revised owner statement was measured 16 times in two separate disposable full-schema databases, each with **110,000 email links**: **10,000** belonging to the principal fixture owner and **100,000** background rows. The stale database was analyzed with one row before loading the rest. Both custom and generic prepared plans, present and absent IDs, and first/repeated executions used `email_links_pkey`, returning zero or one row without a sequential scan or temporary blocks. Both databases were dropped afterward. Maximum execution time was **0.399 ms**, planning time reached **5.469 ms**, and maximum top-level buffer accesses were **8**. These are local plan timings, not complete request latency or a concurrency benchmark. Forced plan modes do not establish when PostgreSQL would automatically switch plans. The 16 updated plans replace the earlier owner-lock measurements in the JSON, keeping its total at 296.

Job `get` and `list` now begin a `REPEATABLE READ, READ ONLY` transaction before their first data read, so the manifest, job state, and occurrence receipts share a snapshot. Live PostgreSQL accepted the exact utility statement and reported `repeatable read|on`. Repository tests use tracing checkpoints and watch channels to coordinate a concurrent completion without sleeps or polling. The targeted repository regressions subsequently passed against PostgreSQL, including that concurrent-snapshot scenario; their application results are recorded below.

## Follow-up source-read review

The full service compilation exposed SQLx nullability inference that depended on the selected plan: the stored source is optional, but unannotated columns behind its left join could be inferred as non-null. The query now explicitly aliases its key, hash and size with SQLx's nullable `?` markers. Its SQL hash is `90c2c4b29a807d71c3fcbb965fe19d5b7fffdb3cc7850936e6f052f97e97b66e`. Official metadata was produced by the actual production repository compilation; the old PR-only cache was removed after verifying that the old SQL no longer occurs in source. The existing repository regression now reads both an imported source and an ordinary provider message with no source reference. Its execution is recorded separately below.

The exact revised statement was measured **24 times** in sequential disposable copies of the full schema, each with **100,000 messages**, **100,000 threads**, **99,999 source references** and **1,001 links**. All fixture messages belong to one inbox. Cases with a blob, without a blob and without a message were run with fresh/stale statistics, custom/generic prepared plans and first/repeated execution. The stale statistics came from one row. Every final plan used indexed zero-or-one-row lookups without sequential scans or spills. Maximum execution time was **0.287 ms**, planning time **3.067 ms**, and top-level buffer accesses **11**. Both databases were dropped. These 24 plans replace only the old source-query runs; the other 272 are unchanged and the total remains 296. The aliases fix the Rust decoding contract; these timings do not establish a performance improvement or production-scale behavior.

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

The import API is limited to an authorized human owner. Existing message, attachment, and source readers still use normal inbox delegation and sharing rules; owner-only job creation does not make shared destination contents private. All Mail reads use the selected ROX link IDs without a provider or active-sync exclusion. The repository regression covers an inactive ROX link. It was not executed by the original database-only harness, but subsequently passed in the actual repository test run described below.

## SQLx cache and remaining gates

Official SQLx **0.8.6** generated the cache from the exact SQL against the live local schema, using the repository's vendored PostgreSQL driver. The scoped compiler used its locked validation-crate dependencies; it did not compile the complete application's Rust call sites. The final receipt query was separately compiled with the real receipt field types after its plan fix. Its generated metadata file has SHA-256 `7956e05341a88a436c80fc205fc9c2a3558685de38a866ee2d96ab50c9dcfbb2`.

The current accounting is **43 changed macro literals** (24 production, including two utility statements, and 19 test-only), plus **three unchanged upstream catalog literals**. All **27 production literals** match official SQLx cache entries. Tests compile against live PostgreSQL with `SQLX_OFFLINE` unset; they do not require committed metadata. A final scope audit removed **17 test-only cache additions** from this PR after checking every occurrence across tracked Rust and SQL sources. It preserved every pre-existing base cache and all 25 production additions. The other two production literals reuse byte-identical base metadata, including the read-isolation statement. This is source/cache and scoped SQLx verification, not compilation of all Rust repository call sites. The obsolete unfenced import-receipt cache was removed only after confirming that its SQL no longer occurs in Rust/SQL source and that the cache was introduced by this change. The obsolete `FOR UPDATE` owner-lock cache was also removed after checking source usage; no unrelated base cache was removed.

Final receipt cache: [query-acbe3535….json](../.sqlx/query-acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96.json).

These SQL plan and cache checks do not replace the repository's normal `just prepare_db`, full repository integration tests, or one connected browser→HTTP→S3→PostgreSQL stack. The application results below separately record the actual email-service build and the UI and authenticated HTTP fixtures. No real provider account, production mail, hosted database, merge, or deployment was involved. Before deployment, run the complete application and database gates and measure the retained statement bounds on a representative larger database, including cleanup backlog and many delegated inboxes.

## Application acceptance and remaining limits

The follow-up web core/controller suite passes **31 of 31 tests**, including rejected-upload reconciliation, partial file hashing, frozen destination retries, and history-cache races. The changed web files pass scoped Biome checks. Orval **7.21.0** and the repository-patched Hey API generator **0.99.0** regenerated the email contracts from Rust/Utoipa schemas; SDK endpoint coverage passes. Only the three import schemas changed semantically: entry count and byte bounds now appear in the contract. A current semantic check with TypeScript **6.0.3** passes for the domain, controller, generated DTOs and cache helper. It does not cover the complete application UI graph.

The actual browser bundle also exposed a production discovery bug in the UI gallery: its coverage glob created executable imports for unit tests and documentation pages even though `coverageRows` excluded those names later. Excluding them in the source glob removes the test-runner dependency from this import path. The same exclusions apply to the component-source lookup, which already skipped those files at runtime. All **67** component entries and the separate documentation-page/source registries are preserved; the fixture does not substitute or remove product modules.

The production fixture bundle and all **7 settings-navigation browser scenarios** pass in Chromium, without retries. The five navigation scenarios and the import workflows at **390 px** and **1,280 px** use the actual settings shell, import panel and controller. The import scenarios verify no upload before approval, an immutable plan after a failed create response, matching retries, recovery after a partial failure, rejection of wrong replacement bytes, continuation with a renamed matching file, the message-opening route, no horizontal overflow, and no page errors. Tests set the real persisted interface-language preference explicitly; browser locale alone does not override the product's default language. Captures show the rendered plan and completed state at both widths.

The actual `email_service` binary builds successfully from the repository with Rust **1.94.0** and `cargo build --locked --offline -p email_service --bin email_service`. All default features are preserved. This is the unoptimized development profile with debug information disabled, incremental compilation disabled and one Cargo build job; SQLx is live against the local PostgreSQL schema with `SQLX_OFFLINE` unset. The verified binary SHA-256 is `481dab7bef27e7955a4f0f0d67e802a121750c2f14a25c57b7d28189e11ae3df`. Resource recovery changed only local dependency-cache placement, not product source, feature selection or code-generation settings.

An authenticated scenario against that actual process passes **55 checked HTTP calls** and records **18 requests from the Rust AWS SDK** to a loopback Moto S3-compatible fixture. Of four manifest occurrences, three valid messages import and one deliberately invalid header receives its expected permanent failure. All three saved originals are compared byte-for-byte, and the normal All Mail/message APIs expose the expected IDs, subject and parsed text while keeping the historical rows out of Inbox. The scenario checks owner/stranger and program-session restrictions, historical dates and flags, pause/resume, process restart, repeat uploads, cancelled uploads, bounded JSON extractor errors, and rejection of same-length source corruption.

Each attachment is checked by ID, filename, length and bytes. The existing download flow reads the immutable blob and writes a per-attachment temporary cache object; the proof verifies the exact canonical SDK GET, exact cache SDK PUT and expected returned URL key for each request. It does not equate the temporary URL key with the immutable source key. Physical message deletion is performed directly in the disposable database, then an HTTP retry must preserve its deletion tombstone and leave the original/attachment keys queued for cleanup. This does not exercise the UI deletion command or execute the production garbage collector.

The actual `email_core` and `email_outbound` historical-import suites pass **6 tests each** with the `mailbox` features enabled, using the repository's existing tests and live PostgreSQL with both SQLx offline variables unset. The core tests cover immutable manifests, byte/count bounds, timestamp precision, terminal states and blocking-worker cancellation without blocking the async executor. PostgreSQL tests cover contact rollback and concurrent foreign-key insertion, one-snapshot reports during another writer's commit, owner checks, retry/failure accounting, source-reference cleanup protection, ordinary reads and deletion tombstones. The imported-source and absent-provider-source assertions both execute in the passing repository test. All **12 tests** pass with no ignored or failed selected tests; unrelated package tests were filtered out.

Three additional actual `email_core` message-source tests pass: unauthorized readers never reach the provider, authorized readers download the named original, and unsafe download filenames are sanitized. The selected outbound message-source filter contains no tests, so it adds no passing-test count. The total executed targeted Rust result is **15 passed**.

The actual `email_service` lib-test compilation ends with `SIGKILL` before any service tests execute. The service-only command preserves its full default features and the exact previously resolved dependency feature graph by enabling the existing `email_core/test-utils` feature. Its **12 selected tests remain unexecuted**: five historical-import tests, five remaining MIME tests, and two message-source tests. They are not counted as passes. No Rust diagnostic or test assertion failure preceded the termination; direct kernel OOM evidence is unavailable. Reversible dependency-archive changes allowed the real core and PostgreSQL tests to complete, but did not make this service test binary fit the available environment. Production service compilation and its authenticated HTTP proof remain separate successful results.

The browser fixture uses actual components with a controlled HTTP boundary; it is separate from the authenticated service scenario. Moto does not establish production AWS durability. The attachment evidence covers stored bytes and URL/key mapping, not a real CDN GET or validation of its signature. Kafka publication is not instrumented, so this is not a complete egress audit. The repository's PR CI and CI Gate Label Check workflows are manually disabled; local checks do not constitute a CI gate. The full workspace Rust, web and SDK gates were not run successfully. Earlier repository-wide checks also report unchanged baseline failures in `native_build_inputs.py` and `web_browser_test_layout.py`; their reported inputs and checker scripts are byte-identical to the tested base.

The source and runtime evidence supports 32 of the original 40 review threads after publication. Four additional threads remain unclosed pending the service tests: the personal session carrying an agent ID, the exact 1,024/1,025 MIME boundary, and two reports about preserving the existing live-IMAP parsing policy. The four separate design and scaling follow-ups below also remain open. These are distinct from a successful hosted CI gate, which is still absent.

To repeat the three missing service filters, configure the repository's isolated local PostgreSQL fixture and run the following from the repository root. Use the same local database environment as the other SQLx tests; both SQLx offline variables must remain unset. The offline Cargo option assumes locked dependencies are already available locally.

```sh
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils historical_import -- --test-threads=1
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils outbound::email_api::imap::mime::test -- --test-threads=1 --skip historical_import
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils message_source -- --test-threads=1
```

Every upload currently returns the entire bounded job report. For n entries this causes quadratic metadata transfer and repeated report assembly; repeating a near-2-MiB manifest across 1,000 uploads can approach 2 GiB of response metadata before transport compression. Compact per-item receipts need a coordinated API/client change. The settings history also exposes only the latest 20 jobs; an older unfinished job remains addressable by explicit job ID through the API and CLI, but the UI does not discover it after it leaves that list. Pagination or unfinished-job discovery remains separate work.

Two additional review notes remain open. The ledger's database check permits a non-imported row with only one of its message/thread IDs set; current application writers set both or neither, but a stricter database invariant requires a new forward migration. The frontend adapter still constructs query and mutation orchestration; moving those factories into the query layer is an architectural follow-up. Neither note is represented as resolved by these checks.

The generated low-level wire SDK includes the documented import operations. Automatic program-facing wrappers exclude the five personal-session operations, and the server authorization gate applies regardless of the client used. Neither generated method availability nor owner-only import creation grants an agent access to shared or private message contents.
