# Document speed targets

Four p95 targets for documents, each with a repeatable measurement. They are
proposed targets, not promises, and no hardware or network profile is agreed yet.
No CI job runs these measurements. The browser tests only record, while the query
test fails above its target.

| What is timed | Target | Data | Measured by |
| --- | --- | --- | --- |
| Typing: key press to the frame that shows it | 50 ms | 1,000 blocks, 200 keys | `apps/web/tests/functional/document-performance.spec.ts` |
| Remote edit: key press in one browser to the frame that shows it in another | 500 ms | same run | same |
| View switch: press on a layout tab to the last frame it changes | 150 ms | 1,000 loaded blocks, 12 switches to each layout | `apps/web/tests/functional/block-views-performance.spec.ts` |
| Query: first 100 results | 300 ms | 100,000 readable blocks, 200 runs | `crates/clients/vendors/opensearch_client/tests/block_query_bench.rs` |

## Run

Run one at a time on an idle machine, more than once. Each browser test prints a `PERF` line and
attaches the same JSON to its report.

```bash
cd services/sync_service && just worker-build
cd ../../apps/web
ROX_DOCUMENT_PERF=1 ROX_SYNC_WORKER_E2E=1 FUNCTIONAL_TEST_PORT=3191 \
  bunx playwright test --config tests/functional/playwright.config.ts performance --workers 1
```

[Two browsers on one document](../../../services/sync_service/README.md#two-browsers-on-one-document)
explains the worker and the port. The query needs a local OpenSearch with the
`blocks` index:

```bash
SEARCH_TEST_OPENSEARCH_URL=http://localhost:9200 \
  cargo test -p opensearch_client --test block_query_bench -- --nocapture
```

## Results

2026-12-27, revision `8b6cecde6`, shared 4-CPU virtual machine, headless
Chromium, p95:

| | Result | Target |
| --- | --- | --- |
| Typing, no added delay, two runs | 24 and 16 ms | met |
| Typing, 50 ms delay each way, two runs | 23 and 22 ms | met |
| Remote edit, no added delay, two runs | 115 and 98 ms | met |
| Remote edit, 50 ms delay each way, two runs | 334 and 332 ms | met |
| View switch, all layouts | 672 ms | **missed** |
| Query at `ad065bb79`, two runs | 19 and 11 ms | met |

The machine's own speed varies: earlier runs of the view switch gave 538 to
873 ms. The query ran on OpenSearch 3.5.0 without the ICU analysis plugin, with
`asciifolding` in place of `icu_folding`.

View switch by layout, 12 switches to each:

| Layout | Median | Slowest |
| --- | --- | --- |
| Board | 66 ms | 107 ms |
| Mind map | 69 ms | 135 ms |
| Table | 95 ms | 116 ms |
| Gallery | 154 ms | 209 ms |
| Outline | 374 ms | 594 ms |
| Lanes | 394 ms | 672 ms |
| Calendar | 408 ms | 769 ms |
| Kanban | 589 ms | 1045 ms |
| Timeline | 607 ms | 1089 ms |

The slow five build 10,000 to 17,500 elements per switch. Outline, lanes, calendar
and timeline draw all 1,000 blocks, each with its own buttons. Kanban draws 450
cards, up to 90 in a column. Table and gallery draw 90 blocks, and the mind map
draws all 1,000 as plain nodes. Kanban and timeline also format each number or date
without reusing a formatter, about 80 and 130 ms per switch in a CPU profile.

## Limits

- The browser tests mount the editor and the views without the app around them,
  against a local worker. They leave out the storage service, sign-in and a real
  network.
- A remote edit is timed with the clocks of two pages on one machine.
- The network delay is added to every message each way. Loss, jitter and
  bandwidth are not simulated.
- The query is timed at the search client, without the service in front of it.
