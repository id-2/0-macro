# Goal & Parallel Execution Plan: Full GetBB Plugin Parity in `0-macro` (Rox)

- **Baseline commit:** `origin/main` at `866b88ee61953866fe1c7d5ed1b898220f75b758` (extension/UI/SDK baseline identical to `cffe8ee3a9`)
- **Date:** 2026-12-21
- **Execution branch:** `feat/getbb-plugin-parity-goal`
- **Target runtime stack:** Rust hexagonal backend + PostgreSQL (`sqlx`) + OpenBao + SolidJS 1.9.7 + `@ui` design system + Tauri v2 + 10 Rust-to-WASM engines

---

## 1. Goal Contract & Definition of Done

Implement in `github.com/id-2/0-macro` maximum functional and visual parity for all **112 functional capabilities** represented across the **132 active GetBB plugins** (36 already in Rox native core, 28 matched by existing `rox.*` extensions requiring deepening, 48 missing capabilities consolidated cleanly without GetBB duplicates; 20 GetBB-internal or redundant duplicate plugins excluded), using exclusively `0-macro`'s own SolidJS 1.9.7 `@ui` kit, composite components, and Rust/WASM libraries.

### Mandatory Invariants
- Zero React libraries or React hooks; pure SolidJS 1.9.7.
- Zero raw `<button>`, `<input>`, `<select>` controls inside extensions; use `@ui` (`@rox-one/extension-sdk/ui`) and semantic CSS tokens only (`--color-*: initial`, no raw Tailwind palette colors, no `cursor-pointer`, no hoisted Tailwind class-string constants).
- Exact `en` and `ru` locale key parity via `t()` / `host.ui.t()`.
- Single `isTouchDevice()` switch per feature where desktop and mobile views diverge.
- Fail-closed authorization: 100% of `/calls` broker methods route through `Broker::decide` with `Scope`, `Validity`, team policy checks, and `extension_audit` logging.
- Zero unencrypted raw `TcpStream` HTTP clients for external APIs; use shared SSRF-safe TLS `reqwest` transport.
- Runtime `sqlx::query` / `sqlx::query_scalar::<_, T>` (keeping `SQLX_OFFLINE=true` clean without unregenerated `.sqlx` macros).
- `#![deny(missing_docs)]` satisfied across `crates/extensions/extensions`.

### Verification Gates (Definition of Done)
- `SQLX_OFFLINE=true cargo test -p extension_manifest -p extension_catalog -p extensions -p extension_packages -p agent_runtime_protocol_core -p roxd`
- `SQLX_OFFLINE=true cargo test -p document_storage_service --lib extensions`
- `bun test packages/extension-sdk`
- `bun run --cwd apps/web gen-extension-entries -- --check`
- `bun run --cwd apps/web check`
- `python3 checks/checks/python/extensions_catalog_trust.py`
- `just check`
- Playwright acceptance suite `just test-rox-ext-browser` (dynamic catalog count, desktop + mobile 390x844, light/dark themes, zero raw HTML controls).

---

## 2. Deep Code Audit Summary (`origin/main`)

| Metric | Measured State | Notes |
| --- | --- | --- |
| User-facing `rox.*` at production parity | `0 / 50` | 5 Partial, 16 Shallow-Stub, 29 Shell (`rox.control-package` is test fixture only) |
| Live `ext__*` server tools | `0 / 64` | 5 in `LIVE_SERVER_TOOLS`, 0 attached at runtime due to `catalog_loader.rs:379,532` path mismatch |
| Extensions importing `@ui` / `@components` / `@icon` | `0 / 51` | All render raw HTML; 0 use v2 contribution kinds (`slot`, `contentTransform`, `composerSource`, `styleSlot`, `sidebarGroup`, `agentSkill`, `agentInstructions`, `mcpServer`) |
| `2026-12-16` plugin surfaces plan | `14 / 26` landed | 3 Partial (U9, U11, U25), 9 not built (U12, U13, U14, U17, U18, U19, U20, U21, U26) |
| Production trust root & expiry | Healthy | Ed25519 key `fc75cdb1ba5f622c`; `index.json` expires `2027-12-16`, `revocations.json` expires `2027-06-14` |

### Root Defects Confirmed in Code
1. **`catalog_loader.rs:379-416,585-597`:** `load_manifest_facts` looks for `extensions/<pkg>/rox-extension.json`, which exists only for `rox.team-tasks` and `rox.control-package` (49/50 live only in `apps/web/src/extensions/`). `current_tool_entries()`, `rail_panels`, `slot_claims`, and `agent_context` are empty for 49/50 packages. Also hardcodes `data_version: 1`, `default_settings: {}`, and `parts: BTreeSet::new()`.
2. **`featureFlags.ts:1330-1334`:** `enableExtensionSurfacesV2` is `kind: 'variant'` (`fallback: false`), disabling all 19 UI slots, 3 `contentTransform`s, 4 `composerSource`s, `styleSlot`, `sidebarGroup`, 4-panel rail cap, Plugin Guide, and `TemporaryBadge`.
3. **`extensions_runtime.rs:627-800`:** 16 of 17 `/calls` methods bypass `Broker::decide` via raw SQL `check_install_grant` (ignoring `Scope`, `Validity`, team policy, and `extension_audit`). 10 methods (`sessions.start/fork/submit`, `secrets.use`, `connections.call/manage`, `network.connect`, `dictation.transcribe`, `attachments.read`, `curator.proposeDraft`) return `409 capability_unavailable`.
4. **`extensions_dispatcher.rs:369-424` & `compose.rs:583-584`:** Only 5/64 tools are allowlisted in `LIVE_SERVER_TOOLS`, 42/47 Rust server modules are unwired, `Platform::leases()` hardcodes `NoExecutorChannel` disconnecting `roxd`, `ToolGate::evaluate` rejects `CapabilityStatus::Executor`, and `advisors` is hardcoded empty.
5. **Events, Cron & Agent Context:** Kafka lifecycle consumer (`extensions_runtime.rs:1615-1755`) hardcodes 4 packages (`activity_board` creates and drops `BoardEngine::default()`, `work_cost` hardcodes `edges: vec![]`, `agent_traces` `post_otlp` is a no-op). No `backgroundTask` scheduler exists. `object.opened` is never emitted on web. `agentInstructions` and `mcpServer` have zero consumers in `agent_harness_service`/`RigTurnEngine`, and `ExtensionPackageSkills` drops `when`-scoped skills.
6. **Raw HTML & Test-Prop Illusion:** 0/51 extensions use `@ui`. Seven or more views (`workspace-editor`, `session-search`, `gitlab-merge-requests`, `specialists`, `theme-check`, `conversation-groups`, `agent-terminals`) depend on test-only props that `ExtensionHost` never supplies.
7. **Non-TLS Clients, Stubs & Schema Drift:** `github_agent`, `external_taskboard`, and `gitlab_merge_requests` use raw unencrypted `TcpStream`. `RealRuntimeCliExecutor` and `RealDesktopCuaExecutor` always return errors. `russian-glossary` expects `originalText` while dispatcher reads `text`/`original`.
8. **Incomplete Mounts & SDK Gaps:** `entity-row-badge` mounted only on `task`, `document-preview` only on `UnknownFilePreview`, `task-card` only in Inbox, `sidebarGroup` only on `conversations`, `pane-inspector-section`/`side-panel` only on MD/File/Agent, `settings-section` only in Account tab, `composerSource` `plus`/`banner` only in Agent composer. `panel.view` is not rendered in `RenderedContribution`. `packages/extension-sdk/src/testing.ts:159-175` omits 3 kinds (`NaN` in `registrations()`).

### Extension Branch Hygiene
- `feat/asi-695-extension-trust-and-docker`, `feat/asi-697-external-plugin-worker-sandbox`, and `fix/asi-694-plugin-runtime-recovery` are already squash-merged into `origin/main` (PRs `#112`, `#113`, `#109`).
- `work/rox-20261221-extensions` is superseded by PRs `#147`, `#149`, `#150`, and `#158`.

---

## 3. Complete 132-Plugin GetBB to `0-macro` Parity Mapping

Verified totals: **36** (A) + **28** (B) + **48** (C) + **20** (D) = **132 / 132** active GetBB plugins.

### (A) Covered by `0-macro` Native Core (36)
`app-preview`, `auto-compact`, `auto-hide-panel`, `automation-palette`, `automations`, `bb--composer`, `bb--git`, `bb--github-pr-status`, `bb--harness`, `bb--mcp`, `bb--mcp-gateway`, `bb--skills`, `canvas`, `change-gate`, `chime`, `concurrency-limit`, `custom-instructions`, `drafts`, `email`, `env-catalog`, `environment-personal-workspace`, `environment-project-checkout`, `feed`, `i18n`, `inbox`, `meetings`, `navigation`, `pdf-preview`, `plugin-api-docs`, `provider-acp`, `pulse`, `push-notifications`, `screen-sharing`, `secrets`, `thread-list`, `workflows`.

Core parity polish items (Lane W1-10): local port list/kill UI in `app-preview`, agent drawing/inspection tools for `canvas` (`@rox-one/graphics`), optional external meeting join-bot hook in `meetings`, optional alert relay (Telegram/webhook) in `notifications`.

### (B) Existing `rox.*` Extensions to Deepen (28)
| GetBB Plugin ID | Existing `rox.*` Extension | Target Depth Upgrade |
| --- | --- | --- |
| `agent-traces` | `rox.agent-traces` | Waterfall Gantt (`QueryChart`/SVG), real OTLP HTTP, multi-session overview |
| `agents` | `rox.specialists` | Live `team_agents`/`bots`, persona builder, memory editor, prompt injection |
| `ai-usage` | `rox.provider-limits` | Real quota collectors, `Gauge`/`ProgressRing`, status-bar pill |
| `approval-reviewer` | `rox.agent.action-review` | Live `beforeToolCallAdvisor`, `approval-detail` diff card |
| `ask-user-question` | `rox.interactive-answers` | Attach `present` tool, interactive form/choice widgets via `dynamic_ui` |
| `bb--provider-usage` | `rox.provider-limits` | Unified with `ai-usage` + native `ai_usage` |
| `beautiful-chat` | `rox.chat-styling` | Migrate to `styleSlot` with live `--rox-chat-*` CSS tokens and preview |
| `browser-automation` | `rox.agent-browser` | Real CDP/Playwright via `roxd`, live preview stream, `@e1` refs, human takeover |
| `bulk-reply` | `rox.conversation-groups` | Multi-thread bulk reply composer fan-out |
| `burn` | `rox.work-cost` | Real child-session edges, budget alerts, header/composer chip, spend charts |
| `environment-git-worktree` | `rox.git-worktrees` | Wire `worktree.rs` to `roxd`, warm worktree pool, management panel |
| `focus-board` | `rox.activity-board` | Persistent `BoardEngine`, native `Kanban`, PR/CI/task chips |
| `folio-bb` | `rox.conversation-groups` | Wire `sidebarGroup` + live `sessions.list` + drag-and-drop |
| `genui` | `rox.interactive-answers` | Expand `dynamic_ui` from 4 to 25+ `@ui` widgets and reactive `$state` |
| `github` | `rox.github-agent` | TLS HTTP + OAuth, `DiffView` with line-range attach to agent |
| `github-board` | `rox.external-taskboard` | TLS HTTP, interactive `Kanban` drag-and-drop, issue drawer |
| `inline-vis` | `rox.interactive-answers` | Declarative `dynamic_ui` + `::directive{}` renderers (no unsafe raw HTML) |
| `linear` | `rox.ext.linear` | Full 11-tool suite (cycles, views, comments, state changes, thread binding) |
| `memory` | `rox.project-memory` | Postgres/KB FTS+vector search, turn-start catalog injection, CRUD UI |
| `monaco-editor` | `rox.workspace-editor` | Replace `<textarea>` with `CodeMirror 6` + `FileTree` + regex search/Go-to-File + `roxd` |
| `provider-claude-code` | `rox.subagent-claude-code` | Real `claude` CLI stream via `roxd` + approval cards |
| `provider-codex` | `rox.subagent-codex` | Real `codex app-server` stream via `roxd` + approval cards |
| `provider-retry` | `rox.agent.session-resume` | Live `session.turn-interrupted`, exponential backoff, quota awareness |
| `side-chat` | `rox.side-chat` | Live `sessions.fork`/`submit` + embedded transcript/composer split |
| `simple-notes` | `rox.shared-notes` | `LexicalMarkdown` + `DiffView` proposal review with working Accept/Reject |
| `tasks` | `rox.team-tasks` | Fix `sessions.start`, detach (`null`), `taskId` filter, preset editor on `@ui` |
| `theme-preview` | `rox.theme-check` | Live active theme tokens, real color swatches, `@ui` showcase, token editor |
| `work-map` | `rox.agent-graph` | Interactive canvas graph via `@rox-one/graphics` + editable project areas |

### (C) Missing Capabilities to Build as Clean Native Extensions (48)
- **Local Data & DB Viewers (4):** `sqlite-viewer`, `parquet-viewer`, `jsonl-viewer`, `postgres-viewer` (using `document-preview` + `database_sql_wasm` + `@tanstack/solid-table` + `CodeMirror` SQL + `@rox-one/graphics`).
- **Document & Spec Review (2):** `doc-review`, `openspec-review` (using `docx_engine`, `pptx_engine`, `@rox-one/spreadsheet`, `pdfjs-dist`, `CommentThread`).
- **Visual Feedback & Media (4):** `agentation`, `agent-annotations`, `references`, `animation` (using `app-overlay`, `browser-toolbar-action`, `Lightbox`, `animejs`, `::scene{}`).
- **Apple, Mobile & Desktop (5):** `xcode`, `ios-simulator`, `android-emulator`, `keep-awake`, `directory-finder` (`roxd` host runner + Tauri plugins).
- **CI, Fleet & Multi-Repo Git (6):** `github-actions`, `beacon`, `machines-glance` (unified with `beacon`), `branch-graph`, `workspaces`, `shared-worktree` (`ViewShell`, `QueryChart`, `@rox-one/graphics`, `roxd` telemetry, Loro/git patch).
- **Orchestration & Research (8):** `graph-studio`, `factory`, `bb-autoresearch`, `advisor`, `forage`, `dream`, `evolve`, `harness` (`@rox-one/graphics`, `routines`, `Kanban`, KB/memory, `::forage-cite{}`).
- **Composer & Productivity (8):** `bb--prompt-library`, `promptsmith`, `scheduled-send`, `agent-calendar`, `agent-checklists`, `automation-groups`, `thread-status-badges`, `artifacts` (`composerSource`, `ai_editing_service`, `agent_trigger_service`, `@fullcalendar`, `session-row-status`).
- **Additional Providers & Sandboxes (4):** `antigravity-plus`, `freehand`, `provider-pi`, `environment-modal-sandbox` (`roxd` ACP bridge, BYO onboarding, `hosted_runtimes`).
- **Themes, Fonts, Icons & Skill Packs (7):** `liquid-glass`, `ocean-dark`, `agent-icons`, `fonts`, `css-snippets`, `matt-pocock-skills-for-bb`, `pstack` (U20 `theme` kind with WCAG >= 4.5:1, `styleSlot`, `@rox-one/entity-icons`, U25 `agentSkill` / `skills_registry`).

### (D) Excluded GetBB-Internal / Duplicate Plugins (20)
- **GetBB-internal (7):** `bb-account`, `bb-ai`, `bb-guide`, `bb-ui-reference`, `bb--github-star`, `connect`, `default-full-access`.
- **GetBB SDK dev tools (2):** `plugin-api-tester`, `plugin-workshop` (replaced by `rox.control-package`, `createTestHost`, U21 generator).
- **Redundant duplicates inside GetBB (11):** `a2ui`, `a2ui-renderer`, `acp-profile-icons`, `agentation-mentions`, `antigravity-usage`, `codemirror`, `fontsize`, `global-instructions`, `model-favicons`, `traces`, `visual-workflows`.

---

## 4. 4-Wave / 29-Lane Parallel Architecture

### Wave 0: Platform Foundation (7 Parallel Lanes, Disjoint File Ownership)
| Lane | Primary Scope | Owned Paths |
| --- | --- | --- |
| **W0-A** | Catalog loader manifest sync, dynamic `LIVE_SERVER_TOOLS` registry, `russian-glossary` schema fix, `entries.generated.rs` fixes | `catalog_loader.rs`, `extensions_dispatcher.rs` (registry + glossary), `entries.generated.rs`, `sync-extension-manifests.mjs`, `extensions/*/rox-extension.json`, `catalog-50-matrix.spec.ts`, `server.rs` (`extensions_wiring_test`) |
| **W0-B** | Route all `/calls` through `Broker::decide`, `sessions.list(taskId)`, `sessions.setTask(null)`, missing broker methods, SSRF-safe TLS client + `TrustedSecretsAdapter` | `extensions_runtime.rs` (lines 1-900), `extensions_broker_calls.rs`, `extensions_host_calls.rs`, `outbound/http_tls.rs`, `broker.ts` |
| **W0-C** | U12 event dispatcher + `backgroundTask` scheduler + `BeforeToolCallAdvisorRegistry`, U25 `agentInstructions`/`mcpServer`/`when`-skills, web `object.opened` | `migrations/20261221210000_extension_events_and_tasks.sql`, `extensions_events_scheduler.rs`, `compose/tool_gate.rs`, `tool_context.rs`, `rig_engine.rs`, `agent_harness_service/src/lib.rs`, `extension-host.tsx` |
| **W0-D** | `Platform` injectable `ExecutorChannel` + `ResourceObserver`, `runtime_gateway`/`runtime_registry` correlation map, real OS backends in `roxd` | `compose.rs`, `compose/executor_gateway.rs`, `agent_runtime_protocol/core/src/connection.rs`, `runtime_registry.rs`, `runtime_gateway.rs`, `roxd/src/executor/*` |
| **W0-E** | Governance units U9 (manual/Tauri safe mode), U13 (`check_set` dep graph), U14 (holder UI), U17 (rich diagnostics), U18 (`panel.view` + drafts), U19 (packs), U20 (theme service), U26 (per-contribution toggles) | `migrations/20261221211000_extension_governance_v2.sql`, `domain/{safe_mode,slot_holders,service,models,dependencies,drafts,packs,theme,contribution_toggles}.rs`, `inbound/{http,agent_tools}/*`, `compose/http.rs`, `features/extensions/*` (except `plugin-guide.tsx`), `rendered-contribution.tsx`, `locales/{en,ru}/extensions.ts`, `apps/web/tauri/src-tauri/*` |
| **W0-F** | Enable `enableExtensionSurfacesV2` by default, promote `MessagesRead`/`SecretsUse` to `Enforced`, add `ContributionKind::Theme` + 8 BB-parity `SlotId`s + `fileOpener`, `defineSlot`, complete all 7 missing v2 mounts + 8 new mounts | `extension_manifest/src/{surface,contribution,capability,catalog,validate}.rs`, `featureFlags.ts`, `lib/extension-host/primitives/{slots,sidebar-groups,composer-sources,style-slots,registration,custom-slots}.ts`, `lib/extension-host/views/*`, `plugin-guide.tsx`, host mount files |
| **W0-G** | `@rox-one/extension-sdk/ui` SolidJS hooks & UI kit facade, `ui-kit-bridge.ts`, 25+ `SandboxUiNode` types, fix `testing.ts` `KINDS` `NaN` bug + `runConformanceSuite`, U21 `new-extension.ts` + `hmr.ts` | `packages/extension-sdk/package.json`, `packages/extension-sdk/src/ui/*`, `packages/extension-sdk/src/sandbox/*`, `packages/extension-sdk/src/testing.ts`, `lib/extension-host/ui-kit-bridge.ts`, `lib/extension-host/sandbox/declarative-view.tsx`, `apps/web/scripts/new-extension.ts`, `lib/extension-host/primitives/hmr.ts` |

### Wave 1: Deepening 28 Existing `rox.*` & 4 Core Parity Items (10 Parallel Lanes)
- **W1-1:** `rox.agent-traces`, `rox.work-cost`, `rox.provider-limits`, `rox.agent-session-inspector`
- **W1-2:** `rox.interactive-answers` + `crates/ai/sessions/dynamic_ui` + `features/dynamic-ui`
- **W1-3:** `rox.activity-board`, `rox.team-tasks`, `rox.agent-graph`
- **W1-4:** `rox.github-agent`, `rox.ext.linear`, `rox.external-taskboard`
- **W1-5:** `rox.git-worktrees`, `rox.workspace-editor`, `rox.agent-terminals`
- **W1-6:** `rox.agent-browser`, `rox.computer-control`
- **W1-7:** `rox.chat-styling`, `rox.conversation-groups`, `rox.side-chat`
- **W1-8:** `rox.project-memory`, `rox.shared-notes`, `rox.specialists`
- **W1-9:** `rox.agent.action-review`, `rox.agent.session-resume`, `rox.subagent-claude-code`, `rox.subagent-codex`, `rox.theme-check`
- **W1-10:** Native Core parity (`agent_preview` ports UI, `block-canvas` agent tools, `meetings` join-bot hook, `notifications` alert relay)

### Wave 2: 48 Missing Capabilities (9 Parallel Lanes)
- **W2-1:** `rox.sqlite-viewer`, `rox.parquet-viewer`, `rox.jsonl-viewer`, `rox.postgres-viewer`
- **W2-2:** `rox.doc-review`, `rox.openspec-review`
- **W2-3:** `rox.agentation`, `rox.agent-annotations`, `rox.references`, `rox.animation`
- **W2-4:** `rox.xcode`, `rox.ios-simulator`, `rox.android-emulator`, `rox.keep-awake`, `rox.directory-finder`
- **W2-5:** `rox.github-actions`, `rox.machines-glance`, `rox.branch-graph`, `rox.workspaces`, `rox.shared-worktree`
- **W2-6:** `rox.graph-studio`, `rox.factory`, `rox.autoresearch`, `rox.advisor`, `rox.forage`, `rox.dream`, `rox.evolve`, `rox.harness`
- **W2-7:** `rox.prompt-library`, `rox.promptsmith`, `rox.scheduled-send`, `rox.agent-calendar`, `rox.agent-checklists`, `rox.automation-groups`, `rox.thread-status-badges`, `rox.artifacts`
- **W2-8:** `rox.provider-antigravity`, `rox.provider-freehand`, `rox.provider-pi`, `rox.environment-modal-sandbox`
- **W2-9:** `rox.theme-liquid-glass`, `rox.theme-ocean-dark`, `rox.agent-icons`, `rox.fonts`, `rox.css-snippets`, `rox.skills-matt-pocock`, `rox.skills-pstack`

### Wave 3: Catalog Signing, E2E & Verification (3 Parallel Lanes)
- **W3-A:** Generate `extensions/catalog/listings/*.json`, re-sign Ed25519 `index.json` / `revocations.json`, run `gen-extension-entries`, `gen-extension-sdk-types`, verify `en`/`ru` locale parity.
- **W3-B:** Dynamic Playwright matrix in `apps/web/tests/rox-ext/` covering every catalog package on desktop + 390x844 mobile + light/dark themes, verifying zero raw HTML controls.
- **W3-C:** Full CI checks (`just check`, `bun run --cwd apps/web check`, `cargo test`), secret-leak check, bundle/startup budget check, Safe Mode and temporary-enable crash drills.

### Dependency DAG
- `W0-A..W0-G` run in parallel; all converge into Wave 0 integration glue and verification.
- `W1-1..W1-10` depend on Wave 0 (`W0-A`, `W0-B`, `W0-C`, `W0-D`, `W0-F`, `W0-G`).
- `W2-1..W2-9` depend on Wave 0 (`W0-C`, `W0-D`, `W0-E`, `W0-F`, `W0-G`).
- `W3-A` follows Waves 1 and 2; `W3-B` follows `W3-A`; `W3-C` follows `W3-B`.
