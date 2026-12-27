# Historical mail import: database validation

Updated on 2026-12-15 (UTC+03:00) using synthetic data and a separate, local PostgreSQL process. This review covers the historical-import repository, new original-source storage, cleanup reference guards, paginated history, and compatibility of three ROX inbox catalog statements supplied by the rebased main branch. It does not exercise a deployed email service or production mail.

Later runs, each with its own revision, results and limits:
[catch-up and rollback queries](#catch-up-and-rollback-queries),
[connected browser import](#connected-browser-import) and
[archive delivery to a mail server](#archive-delivery-to-a-mail-server).
Where an earlier section says that no connected run exists, the second one is it.

## Review result

No remaining blocker was found within the measured SQL and migration scope after the cleanup and receipt-query fixes, followed by the revised owner-row lock. Committed objects leave the cleanup queue, receipt assembly uses a fenced primary-key lookup, and the owner lock remains a single indexed lookup while allowing concurrent foreign-key key-share locks. The supported conclusion is bounded local behavior suitable for PR review. Production-scale performance and the full workspace gates remain separate; the actual email-service build and application fixtures are recorded below.

The final receipt query has SHA-256 `acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96`. Its `LEFT JOIN LATERAL (... WHERE id = i.message_id OFFSET 0)` preserves the existing receipt and deletion-tombstone projection while preventing the optimizer from hashing every message. Under deliberately stale statistics, PostgreSQL estimated 10–20 ledger rows for an actual 20,000-row page; the final plan still used the ledger index and `email_messages_pkey`.

## Environment and evidence

PostgreSQL **14.25**, PGDG package `14.25-1.pgdg13+1`, ran on numeric loopback with synthetic credentials. Packages were verified through signed APT metadata and extracted into the validation workspace; no system service or hosted database was changed. This is the same PostgreSQL major version as the [production configuration](../infra/stacks/roxdb/Pulumi.prod.yaml), which specifies **14.22**, but not the exact same patch version. The measured fixture applied **1,192 baseline migrations** followed by the historical-import migration: **1,193 successful migrations**. After rebasing onto `facf0bd59bbb4b56bfa1be2309dd82aeb6d1c3cf`, the official SQLx CLI applied the two upstream calendar-provider migrations, bringing the fixture to **1,195 successful migrations** (1,194 on the new base plus this import migration). These additions change calendar provider constraints; all measured SQL literals remained unchanged. This was an application-compatibility check, not a new performance run or a native-ROX feature audit.

The [machine-readable plan evidence](historical-mail-import-plans.json) records every final SQL literal, source path, query hash, scenario, execution time, buffer counts, and plan-node row counts. It contains only synthetic fixture counts and SQL with bound parameters. It retains **352 measured executions of 25 data statements**: 22 belonging to this change and three unchanged upstream inbox-catalog statements, explicitly marked below. The local timeout and read-isolation utility statements have no data plans. Test-only macro literals are excluded from this performance table.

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
| List owned jobs | `679e9354926e` | 21 raw owner rows and inbox PK probes; at most 20 visible jobs | 0.646 | 116 | This PR |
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

The exact revised owner statement was measured 16 times in two separate disposable full-schema databases, each with **110,000 email links**: **10,000** belonging to the principal fixture owner and **100,000** background rows. The stale database was analyzed with one row before loading the rest. Both custom and generic prepared plans, present and absent IDs, and first/repeated executions used `email_links_pkey`, returning zero or one row without a sequential scan or temporary blocks. Both databases were dropped afterward. Maximum execution time was **0.399 ms**, planning time reached **5.469 ms**, and maximum top-level buffer accesses were **8**. These are local plan timings, not complete request latency or a concurrency benchmark. Forced plan modes do not establish when PostgreSQL would automatically switch plans. These 16 updated plans replaced the earlier owner-lock measurements in the previous 296-run checkpoint and remain unchanged in the current 352-run evidence.

Job `get` and `list` now begin a `REPEATABLE READ, READ ONLY` transaction before their first data read, so the manifest, job state, and occurrence receipts share a snapshot. Live PostgreSQL accepted the exact utility statement and reported `repeatable read|on`. Repository tests use tracing checkpoints and watch channels to coordinate a concurrent completion without sleeps or polling. The targeted repository regressions subsequently passed against PostgreSQL, including that concurrent-snapshot scenario; their application results are recorded below.

## Follow-up source-read review

The full service compilation exposed SQLx nullability inference that depended on the selected plan: the stored source is optional, but unannotated columns behind its left join could be inferred as non-null. The query now explicitly aliases its key, hash and size with SQLx's nullable `?` markers. Its SQL hash is `90c2c4b29a807d71c3fcbb965fe19d5b7fffdb3cc7850936e6f052f97e97b66e`. Official metadata was produced by the actual production repository compilation; the old PR-only cache was removed after verifying that the old SQL no longer occurs in source. The existing repository regression now reads both an imported source and an ordinary provider message with no source reference. Its execution is recorded separately below.

The exact revised statement was measured **24 times** in sequential disposable copies of the full schema, each with **100,000 messages**, **100,000 threads**, **99,999 source references** and **1,001 links**. All fixture messages belong to one inbox. Cases with a blob, without a blob and without a message were run with fresh/stale statistics, custom/generic prepared plans and first/repeated execution. The stale statistics came from one row. Every final plan used indexed zero-or-one-row lookups without sequential scans or spills. Maximum execution time was **0.287 ms**, planning time **3.067 ms**, and top-level buffer accesses **11**. Both databases were dropped. These 24 plans replaced only the old source-query runs in the previous 296-run checkpoint and remain unchanged in the current 352-run evidence. The aliases fix the Rust decoding contract; these timings do not establish a performance improvement or production-scale behavior.

## History continuation review

History uses the existing `(owner_id, created_at DESC, id DESC)` index and a
strict tuple cursor. A materialized page limits the owner scan to 21 rows
before current inbox eligibility is checked through fenced primary-key probes.
The extra row determines continuation; only the first 20 raw rows can load
receipts. A page containing only unavailable inboxes returns no jobs but may
still provide a cursor. Its boundary contains only the owner's job ID and date,
does not grant access, and remains usable after the anchor row is deleted.

The exact statement `679e9354926eff8e607b8f13df1d1e4dac82ca5fbf2e3b9058d1eb6b45e8caa9`
passed **72 executions** across separate fresh/stale full-schema databases,
custom/generic plans, and first/repeated runs. Each database contained
**1,100,101 jobs**: 100,000 for the main owner, 1,000,000 background jobs and
101 tied-timestamp jobs for another owner; there were **100,003 inbox links**.
Cases covered eligible, unavailable and mixed pages, a deep continuation, tied
timestamps, the final short page, exhausted history and an absent owner. Every
plan read at most 21 jobs and performed at most 21 inbox primary-key probes,
with no sequential scan, filter-discarded table rows or temporary blocks.
Maximum execution time was **0.646 ms**, with **116** top-level buffer accesses.
Minimal synthetic manifest objects keep this a query-work bound, not a maximum
report-width or end-to-end latency benchmark. Both databases and their temporary
tablespace were removed. These 72 runs replace the former 16 list plans; the
other 280 runs are unchanged, giving the current total of 352.

## Migration review

Migration: [20261211050002_historical_mail_imports.sql](../crates/rox_db/rox_db_client/migrations/20261211050002_historical_mail_imports.sql).

Forward migrations
[pair receipt IDs](../crates/rox_db/rox_db_client/migrations/20261212190023_pair_email_import_receipt_ids.sql)
and [validate receipt IDs](../crates/rox_db/rox_db_client/migrations/20261212190024_validate_email_import_receipt_ids.sql)
require message/thread IDs to be both present or both absent. The original
state check alone admitted half-pairs on pending and failed rows. Existing
writers already set complete pairs atomically; the new check adds no foreign
key and preserves deletion tombstones.

The first file adds `CHECK ... NOT VALID` with a 1-second lock timeout. Its
measured `ACCESS EXCLUSIVE` lock performs no historical scan. The separate
validation file holds `SHARE UPDATE EXCLUSIVE`, allowing ordinary reads and
writes during its scan. On a disposable exact-ledger schema with 100,000 seeded
receipts, all 12 state/ID combinations behaved as required. Validation also
rejected a deliberately seeded old half-pair before the fixture repaired that
row; neither migration silently rewrites invalid data. The reviewed files were
then applied through SQLx to the owned full-schema fixture, increasing its
successful migration count from 1,195 to **1,197**, with matching SHA-384
checksums. No hosted database was changed.

Original migration SHA-256: `7550846eab7a12bc9e65515dcb7a2992497d39d2d671329d32670db28641e0e4`.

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
| Add paired-ID check, `NOT VALID` | Brief `AccessExclusiveLock`; no historical scan | Rejects new half-pairs; one-second lock timeout |
| Validate paired-ID check | Separate `ShareUpdateExclusiveLock`; scans existing ledger | 100,000-row fixture; deliberate legacy violation rejected; 15-second statement timeout |

The migration is additive, but not lock-free: new foreign keys briefly lock the referenced existing tables. Lock capture during local application confirmed that profile. The timeout bounds apply to the migration transaction. No baseline migration was modified.

## Persistence, cleanup, and authorization checks

A direct PostgreSQL transaction saved one source and two attachment references, then removed their staging reservations: **zero** cleanup rows remained. Deleting the message cascaded the references and enqueued **three** unique object keys. Another transaction saved two attachment records sharing the same decoded-object key; deletion produced **two** cleanup rows total, one original plus one shared attachment object. Repeated attachment keys therefore do not violate attachment-reference uniqueness or double-enqueue cleanup.

The final receipt projection was compared in both directions against the original projection after an actual message deletion: zero differing rows, 20,000 total receipts, and exactly one deletion tombstone. Fixture mutations were rolled back.

Repository review confirmed the link→job lock order, owner/provider/removal checks, immutable imported/failed receipts, and fresh upload-attempt object namespaces. Commit requires every cleanup reservation to exist, remain in the future, and have no lease. Source and attachment references, reservation removal, and the imported receipt commit together. A later source deletion queues its exact original and attachment keys again.

The import API is limited to an authorized human owner. Existing message, attachment, and source readers still use normal inbox delegation and sharing rules; owner-only job creation does not make shared destination contents private. All Mail reads use the selected ROX link IDs without a provider or active-sync exclusion. The repository regression covers an inactive ROX link. It was not executed by the original database-only harness, but subsequently passed in the actual repository test run described below.

## SQLx cache and remaining gates

Official SQLx **0.8.6** generated the cache from the exact SQL against the live local schema, using the repository's vendored PostgreSQL driver. The scoped compiler used its locked validation-crate dependencies; it did not compile the complete application's Rust call sites. The final receipt query was separately compiled with the real receipt field types after its plan fix. Its generated metadata file has SHA-256 `7956e05341a88a436c80fc205fc9c2a3558685de38a866ee2d96ab50c9dcfbb2`.

The current accounting is **48 changed macro literals** (24 production, including two utility statements, and 24 test-only), plus **three unchanged upstream catalog literals**. All **27 production literals** match official SQLx cache entries. Tests compile against live PostgreSQL with both SQLx offline variables unset; they do not require committed metadata. A previous scope audit removed **17 test-only cache additions** after checking every occurrence across tracked Rust and SQL sources. The current branch adds 25 production cache entries relative to its base, without modifying or deleting any base cache. The other two production literals reuse byte-identical base metadata, including the read-isolation statement. The obsolete unfenced receipt, stronger owner-lock and unpaginated list caches were removed only after confirming that their SQL no longer occurs in source and that those caches were introduced by this PR.

The new list-query metadata was emitted by the actual full-default-feature `email_service` production compilation against the 1,197-migration local schema, not by the earlier scoped compiler. Its file SHA-256 is `af664733d3f3a3f3ee6e5417531886e72aadb41c20ca11736768c86e6852bae1`. The production service and OpenAPI exporter both built from the frozen current Rust sources; this still does not establish a green full-workspace gate.

Final receipt cache: [query-acbe3535….json](../.sqlx/query-acbe35351da93c4714ca573525128a22f3a85ce6e47e48d6050aa82217031c96.json).

These SQL plan and cache checks do not replace the repository's normal `just prepare_db`, full repository integration tests, or one connected browser→HTTP→S3→PostgreSQL stack. The application results below separately record the actual email-service build and the UI and authenticated HTTP fixtures. No real provider account, production mail, hosted database, merge, or deployment was involved. Before deployment, run the complete application and database gates and measure the retained statement bounds on a representative larger database, including cleanup backlog and many delegated inboxes.

## Application acceptance and remaining limits

### Current continuation and invariant changes

The current production `email_service` and its OpenAPI exporter build with Rust **1.94.0**, all default features, locked offline Cargo dependencies and live SQLx against the **1,197-migration** local schema. No product sources changed during compilation. The service binary SHA-256 is `4325f255fc08d3c4cf341d320ea96d1039542c688ea98ca2c7974ed42626cb24`; the exporter's is `aad83974c6a484f434cbe32f786ba8ef1f9544fc0e67f80e3c70222c1e863759`. The actual exporter produced the current API document; a synthetic substitute exporter was not used.

An authenticated scenario against this production binary passes **60 checked HTTP calls**: 32 successful responses, 11 expected malformed-request rejections, two unauthenticated rejections, 13 forbidden responses and two not-found responses. It exercises 21 jobs with identical timestamps, repeat cursors, foreign-owner and forged-cursor isolation, a completely unavailable first page followed by an accessible older job, a deleted anchor and the exact 20-row final-page boundary. Malformed, duplicate, unknown and oversized cursor inputs return bounded JSON errors. A program session is rejected before malformed cursor handling; disabling the optional program header does not bypass the guard. This scenario performs no MIME uploads or external/AWS requests. Its 60 calls extend history and authorization evidence; they do not rerun the earlier 55-call MIME/storage scenario below.

The current `email_core` test binary passes **nine selected tests**: six historical-import tests, including cursor precision, and three message-source tests. The actual commands select `email_core --lib --features mailbox,test-utils`, first with the `historical_import` filter and then `message_source`, against live PostgreSQL with both SQLx offline variables unset. The test binary SHA-256 is `81d181daefb1d6b4d4bb56a9cfbe1b91b88317df05e9ac3d3c09362640a49ef2`. Selecting this package independently preserves both core features, but removes five transitive feature unions supplied by the combined core/outbound command. It is a real core test run, not evidence that the combined repository or service test binaries passed.

The current web domain/controller/query suite passes **34 of 34 tests** in its two existing test files. New coverage checks empty-page continuation, failed-page retry, offline/reconnect behavior, stale-account page responses, fresh GET reconciliation and write-cache ordering. Mutations do not automatically replay after reconnection; their file variables and timers are released after settlement. The phase trace is restored before transport runs. The regression also checks TanStack's actual cancel-and-revert behavior: an older fetch may settle with its previous cached data, but its late response must not overwrite the newer job. No application modules are substituted to make these tests pass.

Orval **7.21.0** and the repository-patched Hey API generator **0.99.0** regenerated the current email clients from the actual Rust export. The web and SDK specifications are byte-identical after the normal JSON formatting step. There are no added or removed paths among the 78 exported paths; `GET /email/imports` gains the cursor parameter and `ListImportsResponse` gains the optional nullable `next_cursor`. Other exporter-derived differences are existing source descriptions, tag labels and provider-enum ordering. Generated files were not edited by hand.

The current scoped TypeScript **6.0.3** check passes with zero diagnostics through the real aliases, dependency types and generated contracts; no substitute declarations are supplied. Its reachable graph is wider than the previous domain-only checkpoint. It still is not the full application typecheck. The SDK endpoint coverage check also passes, preserving the exclusion of personal-session import operations from program-facing wrappers.

The current production fixture bundle builds from the real application components, aliases, worker code and static assets. All **9 settings-navigation browser scenarios** pass in Chromium with one worker, zero retries and no skipped or unexpected results. The two new scenarios at **390 px** and **1,280 px** load a recent page, continue through an empty page, receive a deliberate 503, retry successfully and open an older paused import. They reselect its matching original without writing before confirmation and check horizontal overflow and page errors. The previous navigation and complete import scenarios also run in this current suite. This browser fixture uses a controlled HTTP boundary; the new production write adapter is separately exercised by the dependency-injected unit test with a real QueryClient. Neither fixture is a connected browser-to-authenticated-Rust acceptance run.

### Preserved full-import checkpoint

The earlier checkpoint at `93b0f8cb7eb99e41791b809d8fe9ae6ef950b177` passed **31 web core/controller tests** and **seven browser scenarios**. Those receipts are retained separately from the current continuation checks. They cover rejected-upload reconciliation, partial file hashing, frozen destination retries and history-cache races. Orval **7.21.0** and repository-patched Hey API **0.99.0** generated the entry-count and byte-bound contracts at that checkpoint. TypeScript **6.0.3** passed for its domain, controller, generated DTOs and cache helper; that scope did not cover the complete application UI graph.

The actual browser bundle also exposed a production discovery bug in the UI gallery: its coverage glob created executable imports for unit tests and documentation pages even though `coverageRows` excluded those names later. Excluding them in the source glob removes the test-runner dependency from this import path. The same exclusions apply to the component-source lookup, which already skipped those files at runtime. All **67** component entries and the separate documentation-page/source registries are preserved; the fixture does not substitute or remove product modules.

That production fixture bundle and its **7 settings-navigation browser scenarios** passed in Chromium without retries. The five navigation scenarios and the import workflows at **390 px** and **1,280 px** used the actual settings shell, import panel and controller. The import scenarios verified no upload before approval, an immutable plan after a failed create response, matching retries, recovery after a partial failure, rejection of wrong replacement bytes, continuation with a renamed matching file, the message-opening route, no horizontal overflow, and no page errors. Tests set the real persisted interface-language preference explicitly; browser locale alone does not override the product's default language. Captures show the rendered plan and completed state at both widths.

The earlier actual `email_service` binary built from the repository with Rust **1.94.0** and `cargo build --locked --offline -p email_service --bin email_service`. All default features were preserved. Both production builds use the unoptimized development profile with debug information disabled, incremental compilation disabled and one Cargo build job; SQLx is live against the local PostgreSQL schema with `SQLX_OFFLINE` unset. That earlier binary SHA-256 is `481dab7bef27e7955a4f0f0d67e802a121750c2f14a25c57b7d28189e11ae3df`. Resource recovery changed only local dependency-cache placement, not product source, feature selection or code-generation settings.

An authenticated scenario against that earlier actual process passed **55 checked HTTP calls** and recorded **18 requests from the Rust AWS SDK** to a loopback Moto S3-compatible fixture. Of four manifest occurrences, three valid messages imported and one deliberately invalid header received its expected permanent failure. All three saved originals were compared byte-for-byte, and the normal All Mail/message APIs exposed the expected IDs, subject and parsed text while keeping the historical rows out of Inbox. The scenario checked owner/stranger and program-session restrictions, historical dates and flags, pause/resume, process restart, repeat uploads, cancelled uploads, bounded JSON extractor errors, and rejection of same-length source corruption.

Each attachment is checked by ID, filename, length and bytes. The existing download flow reads the immutable blob and writes a per-attachment temporary cache object; the proof verifies the exact canonical SDK GET, exact cache SDK PUT and expected returned URL key for each request. It does not equate the temporary URL key with the immutable source key. Physical message deletion is performed directly in the disposable database, then an HTTP retry must preserve its deletion tombstone and leave the original/attachment keys queued for cleanup. This does not exercise the UI deletion command or execute the production garbage collector.

The actual `email_core` and `email_outbound` historical-import suites pass **6 tests each** with the `mailbox` features enabled, using the repository's existing tests and live PostgreSQL with both SQLx offline variables unset. The core tests cover immutable manifests, byte/count bounds, timestamp precision, terminal states and blocking-worker cancellation without blocking the async executor. PostgreSQL tests cover contact rollback and concurrent foreign-key insertion, one-snapshot reports during another writer's commit, owner checks, retry/failure accounting, source-reference cleanup protection, ordinary reads and deletion tombstones. The imported-source and absent-provider-source assertions both execute in the passing repository test. All **12 tests** pass with no ignored or failed selected tests; unrelated package tests were filtered out.

Three additional actual `email_core` message-source tests pass: unauthorized readers never reach the provider, authorized readers download the named original, and unsafe download filenames are sanitized. The selected outbound message-source filter contains no tests, so it adds no passing-test count. The total executed targeted Rust result is **15 passed**.

### Service and PostgreSQL import tests

Earlier attempts to compile the `email_service` and `email_outbound` test binaries ended with `SIGKILL` on a machine with about 5 GiB available, so these tests did not run there. On a 64 GiB machine at commit `550aacac9d5c6addbf1bc395492f3460e99e6da9`, with the full default features plus `email_core/test-utils` and live PostgreSQL holding every repository migration (SQLx offline variables unset), all of them pass:

- `historical_import` in `email_service`: **6 passed** (the personal non-program session requirement, the bounded JSON extractor failures, the keyed item OpenAPI contract and three MIME import tests).
- `outbound::email_api::imap::mime::test` without `historical_import`: **5 passed**, including the archive part limit leaving existing IMAP parsing unchanged.
- `message_source`: **2 passed**.
- `historical_import` in `email_outbound` with `mailbox`: **7 passed**: the six PostgreSQL `all_mail::historical_import` tests and `label_gains::historical_imports_gain_nothing`.

The service selection now counts 13 tests, one more than the 12 listed earlier, because the keyed item OpenAPI test was added since.

### Unfinished gates and application limits

The browser fixture uses actual components with a controlled HTTP boundary; it is separate from the authenticated service scenario. Moto does not establish production AWS durability. The attachment evidence covers stored bytes and URL/key mapping, not a real CDN GET or validation of its signature. Kafka publication is not instrumented, so this is not a complete egress audit. The last inspected PR CI and CI Gate Label Check workflows were manually disabled; local checks do not constitute a CI gate. The full workspace Rust, web and SDK gates were not run successfully. The current repository Python checks report unchanged baseline failures in `native_build_inputs.py` and `web_browser_test_layout.py`; their reported inputs and checker scripts are byte-identical to the tested base. A further link-check failure is caused by 23 targets omitted from the sparse checkout; all 23 are present in the base and current Git trees.

The full programmatic rebrand dry run is also non-green for pre-follow-up inputs: two JWT-field files unchanged from the PR base, the existing infrastructure-path link in this document and a proposed purge of the existing `postmortems/2026` directory. The latter two already occur at the previous `2dfd95b9` local checkpoint. No purge, rename or rebrand mutation was applied. The normal brand guard reports the old JWT-field hits; the official exporter-derived tag labels do not add a detected failure.

Four review threads waited on the service tests: the personal session carrying an agent ID, the exact 1,024/1,025 MIME boundary, and two reports about preserving the existing live-IMAP parsing policy. The tests covering them now pass (above). The compact-receipt scaling follow-up below remains open. A passing hosted CI run of these tests is still absent. The continuation, paired-ID invariant and query-layer changes have their own evidence and must not be used to infer that other gates passed.

To repeat the three service filters, configure the repository's isolated local PostgreSQL fixture and run the following from the repository root. Use the same local database environment as the other SQLx tests; both SQLx offline variables must remain unset. The offline Cargo option assumes locked dependencies are already available locally.

```sh
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils historical_import -- --test-threads=1
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils outbound::email_api::imap::mime::test -- --test-threads=1 --skip historical_import
env -u SQLX_OFFLINE -u SQLX_OFFLINE_DIR RUSTUP_TOOLCHAIN=1.94.0 CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -p email_service --lib --features email_core/test-utils message_source -- --test-threads=1
```

`PR CI` also runs these tests on the pull request head: a change under `services/email_service/**` or `crates/email/**` starts `Mail tests` (`mail_tests.yml`), which runs the nextest suite against PostgreSQL on `email_service`, `email_outbound` and the other packages the change affects, and `CI gate` waits for it.

Uploads that send `?receipt=item` return one `ImportItemReceipt` instead of the entire bounded job report, and `GET /email/imports/{id}/items/{key}` recovers one occurrence after a lost reply. The browser panel and the CLI both opt in; each reads the complete job once when a run ends. A PUT without the opt-in still returns the full report so older clients complete their jobs; with it, response size no longer grows with the number of occurrences. The [item receipt design](design/historical-mail-item-receipts.md) records the contract. The CLI response-size measurements at 10, 100 and 1,000 occurrences are reproducible with `tooling/mail_archive/benchmark_receipts.py` (see `tooling/mail_archive/TRANSFER.md`). The browser path is covered by the import-jobs unit tests and the settings-navigation functional fixture against the generated wire shape; it has not been measured against a deployed service.

The current history API and settings panel provide bounded continuation to older jobs, including through pages whose inboxes have become unavailable. The new forward migrations enforce paired receipt IDs without changing the previously applied migration. Query factories and write/cache orchestration belong to the feature's `queries/` layer; the root adapter supplies production dependencies.

The generated low-level wire SDK includes the documented import operations. Automatic program-facing wrappers exclude the five personal-session operations, and the server authorization gate applies regardless of the client used. Neither generated method availability nor owner-only import creation grants an agent access to shared or private message contents.

## Catch-up and rollback queries

Measured on 2026-12-24 at `d01bdafba` on PostgreSQL **16.16**; production runs
major version 14, so plans can differ there. The scratch database held 1.1
million messages, threads and import items, 300,000 rows in each table a kept
message is recognized by, and one inbox with 100,000 imported items in 100 jobs.
Each statement ran twice under custom and generic plans. All ran with fresh
statistics; the statements marked † also ran with statistics taken from one row.
No plan scanned a table sequentially.

| Statement | SQLx hash | Bound | Maximum ms | Maximum buffers |
| --- | --- | --- | ---: | ---: |
| Lock owned job | `ce65a8401827` | 1 job | 0.09 | 4 |
| Read one occurrence | `f85e32cebe49` | 1 item | 0.21 | 14 |
| Assemble receipts | `635129c85515` | 20 jobs of 1,000 items | 106 | 81,495 |
| Get owned job | `53ddf9abe0f7` | 1 job | 0.10 | 5 |
| List owned jobs | `7786ff317f3d` | 21 jobs | 0.21 | 68 |
| Items without an outcome | `c258c79b12c5` | 1,000 items | 1.10 | 211 |
| Facts that decide a rollback † | `e92d97bb507a` | 100 messages | 19 | 15,903 |
| Facts that decide a rollback † | `e92d97bb507a` | 1,000 messages | 150 | 159,003 |
| Lock threads | `aadb68236342` | 100 threads | 0.98 | 436 |
| Lock messages | `35ae078e0d53` | 100 messages | 0.66 | 453 |
| Delete messages | `54a9c2aba7a8` | 100 messages | 67 | 3,374 |
| Delete empty threads | `efbb5fd12c08` | 100 threads | 1.89 | 736 |
| Record outcomes | `31e5e04bf191` | 100 items | 3.41 | 2,584 |
| Finish rollback | `bb5c81024562` | 1 job | 0.25 | 35 |
| Recognize one delivered message † | `3f28f20f7839` | 1 item | 0.55 | 56 |
| Recognize delivered messages † | `3f28f20f7839` | 1,000 items | 33 | 42,497 |
| Recognize after a folder reset † | `dc5abfab26c1` | 100,000 earlier items | 709 | 41,812 |

- "Recognize delivered messages" was changed after the other runs, when review
  found it reading the job's 1,000 pending rows for each key. It now seeks each
  key. For its stale runs the statistics of the two import tables were removed
  and their size set to one row, on the same data.
- Three small statements were not measured: the insert of a job, the lookup of a
  job by its ID on creation, and the list of a job's pending keys. The first two
  use the primary key; the third reads at most 1,000 rows of one job.
- "Recognize after a folder reset" reads the inbox's whole import history and
  spilled about 40 MB to disk. It runs once per plan, only when a source folder
  was renumbered.
- The first forms of the two "Recognize" statements and of the rollback facts took
  26 to 48 seconds or timed out on this data. They were rewritten to look up each
  key by index before these runs.

## Connected browser import

Run on 2026-12-25. The product code is `d01bdafba`, built as a debug
`email_service` (SHA-256 `4de88c61c8e2`…) and as the settings fixture. The
script is
[`verify_browser_import.py`](../tooling/mail_archive/verify_browser_import.py) at
`df3c21f63`; its [README section](../tooling/mail_archive/README.md#reproduce-the-connected-browser-verification)
has the commands. All scenarios and the 10-message size passed again on `fbae3cc85`, which
changes one query; the figures below are from the first run. Chromium talks to the service through one proxy on the page's
origin. PostgreSQL 16.16, Redis and object storage (moto) are local.

| Expected | Observed |
| --- | --- |
| Nothing is written before confirmation | 0 messages after files are chosen |
| Originals and attachments keep their bytes | 4 of 4 messages, with attachments up to 3 MiB, have equal SHA-256 in the service's download and in storage |
| A lost upload reply creates no duplicate | 4 messages after the first reply was dropped |
| A deleted message stays deleted | Uploading it again answers `deleted`; the count does not change |
| Rollback removes only unchanged messages, once | 2 removed, 1 starred message kept and listed; a second rollback removes nothing |
| Pause stops writes | 5 imported when paused; a further upload gets 409 |
| Resume works without the first tab | A new tab continues from the saved plan and the same files |
| Cancellation is final and keeps what was imported | 11 kept, 49 never imported; restarting gets 409 |
| Others are denied | Another user gets 404 for the job and 403 for the message; signed out gets 401; a program with the owner's session gets 403 |

Work for messages of about 6 KB each. HTTP bytes are bodies as the service sent
and received them, compressed where it compresses. Database figures come from
`pg_stat_statements`.

| Messages | Plan s | Import s | Requests | Bytes sent | Bytes received | Statements | Rows | Database ms | Buffers |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 0.16 | 1.40 | 14 | 63,041 | 11,874 | 462 | 372 | 21 | 2,767 |
| 100 | 0.23 | 9.10 | 104 | 629,531 | 65,539 | 4,430 | 3,612 | 184 | 27,506 |
| 1,000 | 1.49 | 95.28 | 1,003 | 6,301,631 | 599,874 | 44,143 | 36,024 | 2,211 | 330,864 |

Requests, bytes and statements grow in proportion to the messages: one upload and
about 44 statements each.

Limits:

- Times are from a debug build on a shared machine, one run per size.
- The page is the settings fixture: the real panel, flow and history, with its own
  small HTTP adapter and a token added by the browser. Sign-in and the
  application's adapter are not covered.
- moto does not establish S3 durability or access policy. There was no Kafka
  broker, so search indexing and removal from search were not observed.
- The message was deleted by a direct row deletion, and starred by a direct
  update; the interface was not used for either.

## Archive delivery to a mail server

Run on 2026-12-24 at `d01bdafba` with
`python3 tooling/mail_archive/verify_stalwart.py --binary <stalwart>`; see
[Reproduce the real-server verification](../tooling/mail_archive/TRANSFER.md#reproduce-the-real-server-verification).
The server is Stalwart **1.3.0** from its official container image (binary
SHA-256 `86f9162d7db004034813e12370f6b5d129275aabda62b12c7e952597b8909c0a`). The run
took 6.4 seconds and ended with `ok: true`; all 12 checks passed.

- The mailbox returned each original byte for byte, including one with an
  attachment larger than 2 MiB.
- After an accepted import whose response was discarded, the delivery stopped
  with one message in the mailbox. Resuming found it and left exactly three, and
  so did another run after a server restart.
- Two identical files and a third message sharing their Message-ID stayed three
  messages.
- A changed flag failed verification, and a message deleted at the destination
  was not recreated.
- A second account on the server could not read the delivered message.
- The delivery job is a local journal, so file permissions protect it: it is
  created with mode `0600`, and the tool refuses to open one that other users can
  read (`file_not_private`, checked separately).

Limits: synthetic mail, loopback, a fresh account and one server version. Nothing
was sent to a provider and no mailbox was migrated.
