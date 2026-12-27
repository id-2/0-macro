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
| View switch before `c0a8f6e5d`, two runs | 645 and 672 ms | **missed** |
| View switch at `c0a8f6e5d`, four runs | 110 to 118 ms | met |
| Query at `ad065bb79`, two runs | 19 and 11 ms | met |

The machine's own speed varies, so compare runs made close together. The query
ran on OpenSearch 3.5.0 without the ICU analysis plugin, with `asciifolding` in place
of `icu_folding`.

View switch by layout, 12 switches to each, in the 645 ms run and the third of the four:

| Layout | Median before | Median now | Slowest before | Slowest now |
| --- | --- | --- | --- | --- |
| Outline | 378 ms | 27 ms | 450 ms | 39 ms |
| Timeline | 612 ms | 28 ms | 674 ms | 39 ms |
| Board | 65 ms | 45 ms | 102 ms | 71 ms |
| Mind map | 47 ms | 48 ms | 81 ms | 71 ms |
| Table | 104 ms | 50 ms | 184 ms | 73 ms |
| Kanban | 610 ms | 62 ms | 954 ms | 82 ms |
| Lanes | 368 ms | 73 ms | 635 ms | 113 ms |
| Gallery | 154 ms | 83 ms | 242 ms | 159 ms |
| Calendar | 399 ms | 99 ms | 457 ms | 146 ms |

What counts is how many rows a layout builds, and how many the one before it has to
remove. Outline, lanes, kanban and timeline open with about a screenful per column and
grow while scrolling (`GrowingRows.tsx`). A calendar day shows five blocks, and table and
gallery show 60, until more are asked for.

## Limits

- The browser tests mount the editor and the views without the app around them,
  against a local worker. They leave out the storage service, sign-in and a real
  network.
- A remote edit is timed with the clocks of two pages on one machine.
- The network delay is added to every message each way. Loss, jitter and
  bandwidth are not simulated.
- The query is timed at the search client, without the service in front of it.
- A view that was scrolled far has drawn more rows, so leaving it takes longer than
  measured here. The browser's own find sees only the rows drawn so far, while the
  view's search covers every block. Jumping to the end of a long outline or timeline
  takes several steps, because each jump reaches the end of what is drawn.
