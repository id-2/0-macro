# Document speed targets

Four p95 targets for documents, each with a repeatable measurement. They are
proposed targets, not promises, and no hardware or network profile is agreed yet.
No CI job runs these measurements, and a missed target does not fail them.

| What is timed | Target | Data | Measured by |
| --- | --- | --- | --- |
| Typing: key press to the frame that shows it | 50 ms | 1,000 blocks, 200 keys | `tests/functional/document-performance.spec.ts` |
| Remote edit: key press in one browser to its text in another | 500 ms | same run | same |
| View switch: press on a layout tab to the last frame it changes | 150 ms | 1,000 loaded blocks, 12 switches to each layout | `tests/functional/block-views-performance.spec.ts` |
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

2026-12-27, revision `c9033c601`, shared 4-CPU virtual machine, headless Chromium,
p95. The machine's own speed varied between runs, so repeated runs show a range:

| | Result | Target |
| --- | --- | --- |
| Typing, no added delay | 25 ms | met |
| Typing, 50 ms delay each way | 24 ms | met |
| Remote edit, no added delay | 117 ms | met |
| Remote edit, 50 ms delay each way | 292 ms | met |
| View switch, all layouts, two runs | 744 and 873 ms | **missed** |
| Query, two runs at `ad065bb79` | 19 and 11 ms | met |

The query ran without the ICU analysis plugin, with `asciifolding` in place of
`icu_folding`, on OpenSearch 3.5.0.

View switch by layout, 12 switches to each per run:

| Layout | Median, two runs | Slowest |
| --- | --- | --- |
| Mind map | 50 and 59 ms | 159 ms |
| Board | 70 and 80 ms | 113 ms |
| Table | 104 and 124 ms | 157 ms |
| Gallery | 157 and 198 ms | 274 ms |
| Outline | 374 and 545 ms | 656 ms |
| Lanes | 376 and 520 ms | 686 ms |
| Calendar | 417 and 561 ms | 842 ms |
| Kanban | 595 and 732 ms | 929 ms |
| Timeline | 655 and 742 ms | 1073 ms |

The last five draw every block at once, 10,000 to 17,500 elements, while table and
gallery draw 90 blocks and offer more. Kanban and timeline also format each
number or date without reusing a formatter, about 80 and 130 ms per switch in a
CPU profile.

## Limits

- The browser tests mount the editor and the views without the app around them,
  against a local worker. They leave out the storage service, sign-in and a real
  network.
- The network delay is added to every message each way. Loss, jitter and
  bandwidth are not simulated.
- The query is timed at the search client, without the service in front of it.
