# kb_capture

## What it is

Multi-source knowledge capture library providing the Web Clipper readable article extractor, deterministic external feed/social/paper connectors, in-place local folder indexing with incremental delta detection, and a native filesystem watcher (`watch` feature) that re-indexes changed files.

## Scope

- Owns: HTML readable article extraction with SSRF rejection, RSS/Atom/FxEmbed/YouTube/arXiv/Reddit/Telegram payload normalization into content-hash-deduplicated `CapturedKnowledgeItem` values, and in-place local directory scanning (`Added`/`Modified`/`Removed` deltas), and debounced native watcher batches (`watcher::watch_local_folder`).
- Not here: Knowledge Base Postgres persistence, Smart Groups, and `/kb/v1` REST/MCP endpoints -> `crates/documents/kb` (its `http_source_fetcher` adapter and `POST /kb/v1/capture` route call these connectors).

## Checks

- `cargo test -p kb_capture --all-features`
- `cargo check -p kb_capture --no-default-features`

## Gotchas

- `default-features = false` keeps `local_index` and `models` free of backend HTTP/HTML dependencies so `apps/web/tauri/src-tauri` can embed local folder indexing without pulling backend crates into Tauri lockfiles.
- All external HTTP capture URLs must pass `ssrf::validate_public_capture_url` and `PublicOnlyDnsResolver` on every redirect hop.

## Related

- Rules: `.agents/rules/rust/architecture.md` · `.agents/rules/rust/code.md`
