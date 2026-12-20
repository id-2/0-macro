# Repository Audit, Subsystem Architecture Assessment, and Execution Plan (2026-12-20)

## Scope

This plan consolidates the repository audit across open pull requests, unpublished feature branches, active architecture plans, and four core product pillars:

1. **Extension System (Runtime Hot-Load and Hot-Unload)**
2. **Standalone `Skills` Service Extraction**
3. **Knowledge Base (DEVONthink Parity and Knowledge Intelligence `ASI-692`)**
4. **New-User Provisioning Across All 12 Product Services and Autonomous Execution Guardrails**

---

## 1. Pull Request Consolidation and Merge Order

### Active Pull Requests Ready for Review and Merge

| Order | Branch / PR | Purpose | Status |
| --- | --- | --- | --- |
| 1 | `#88` (`fix/pr-ci-startup`) | Restore `PR CI` startup, runner configuration, `sqlx` offline checks, `roxd` binary naming, and workspace formatting (supersedes closed `#85`) | Rebased / merged with `main` |
| 2 | `#87` (`fix/ast-grep-node-kinds`) | Restore Rust tree-sitter invocation node kinds in `ast-grep` rules | Ready |
| 3 | `#90` (`fix/ast-grep-findings`) | Resolve 34 error-level `ast-grep` findings and update rule test snapshots (stacked on `#87`) | Ready |
| 4 | `#91` (`fix/schedule-consent-sdk-release`) | Decouple routine sponsorship `compute_scope_digest` from `task.sdk` version bumps so SDK releases do not invalidate active paid routines | Ready |
| 5 | `#105` (`feat/bb-style-plugin-surfaces`) | Add SDK range admission, typed UI slots, exclusive slot fallback, content transforms, agent package tools, temporary enables, and per-user safe mode | Ready |
| 6 | `#106` (`feat/2026-12-16-0808-feat-rox-account-state-contract-plan-pr1`) | Persist `account_state_contract` schema, read model, lifecycle transitions, resource receipts, and resumable identity backfill (PR1 of Account State Contract) | Ready |
| 7 | `#107` (`chore/audit-and-roadmap-2026-12-20`) | Commit active architecture plans and unified audit roadmap | Ready |
| 8 | `#108` (`fix/asi-706-automation-worker-guard`) | Reject non-workspace stub paths, enforce brand/PII checks, and add `run-agent-worker.sh` (`ASI-706` / `#104`) | Ready (Wave 1 complete) |
| 9 | `#109` (`fix/asi-694-plugin-runtime-recovery`) | Recover suspended extensions on re-enable, broadcast live cross-tab updates, and filter `enabledParts` + `platforms` (`ASI-694` / `#92`) | Ready (Wave 1 complete) |
| 10 | `#110` (`fix/asi-704-onboarding-rox-inbox`) | Exclude native `ROX` mailbox from external multi-inbox limit and rebrand starter onboarding copy (`ASI-704` / `#102` slice 1; `provisioning.rs` stub replacement remains open in `#102`) | Ready (Wave 1 slice 1) |

### Closed Superseded or Invalid Pull Requests

- `#85` (`chore/ci-github-hosted-runners`): Superseded by `#88`.
- `#70` (`feature/asi-692-prd-rox-knowledge-intelligence-ingestion`): Disconnected 114-line standalone Python stub outside the Rust/SolidJS workspace; replaced by tracked Rust/SolidJS issues `#99`, `#100`, `#101`, and worker guardrail `#104`.

---

## 2. Subsystem Findings and Tracked Issue Backlog

### Pillar A: Extension System Runtime Load and Unload

`ExtensionHost` (`apps/web/src/lib/extension-host/primitives/host.ts`) already mounts first-party packages lazily via dynamic `import()`, isolates state inside a Solid `createRoot`, tracks subscriptions in a LIFO `DisposalScope` with `AbortController`, and tears down registrations without reloading the page. Four tracked issues close the remaining runtime parity gaps:

| Linear | GitHub | Summary |
| --- | --- | --- |
| `ASI-694` | `#92` | Reset `'suspended'` crash-budget trap on disable/re-enable (`host.resume`), broadcast live `/extensions/effective` invalidation across tabs and agent turns, and enforce `enabled_parts` + `contribution.platforms` |
| `ASI-695` | `#93` | Commit production Ed25519 catalog trust root (`extensions/trust/roots.json`), add CI expiry guard for `revocations.json`, and copy `extensions/` into service Dockerfiles |
| `ASI-696` | `#94` | Mount remaining 6 `SlotId`s, wire `useContentTransform` and `sidebarGroupsFor`, connect `SERVER_ENTRIES` `ToolDispatcher` in `document_storage_service`, add `set_safe_mode` to `agent_link`, finish `HostData` `/calls`, and ship U10 `Plugin Guide` |
| `ASI-697` | `#95` | Execute external signed extension bundles dynamically at runtime inside an isolated worker sandbox without rebuilding `apps/web` |

### Pillar B: Standalone `Skills` Service Extraction

Skills are currently split across five incompatible mechanisms (`DocumentSubType::Skill` in `document_storage_service`, `SoupSkillLister` + `LexicalClient` HTML fetches in `agent_harness_service`, hardcoded Rust `system_skills`, `packages/teammate` TypeScript loaders, and extension `agentSkill` entries), with volatile RAM-only `SessionSkills` and zero visible starter skills for new users.

| Linear | GitHub | Summary |
| --- | --- | --- |
| `ASI-698` | `#96` | Extract hexagonal `crates/skills/{core,inbound,outbound}` domain with `skills`, immutable SHA-256 `skill_revisions`, `skill_installations`, and `skill_bindings` |
| `ASI-699` | `#97` | Expose `/skills/v1` API, `rox.skills` TypeScript SDK, MCP tools, durable session skill load/unload journal, and bindings to Custom Agents, Routines, Teammates, and Coding Harnesses |
| `ASI-700` | `#98` | Add `/app/skills` workspace UI, seed editable first-party starter skills for every new user, and support instant runtime toggle |

### Pillar C: Knowledge Base (DEVONthink Parity and `ASI-692`)

Phase 1 (`crates/documents/kb/*`, `apps/web/src/features/kb/*`) ships auto-provisioned Universal Inbox, personal/team databases and groups, tag sets, Postgres GIN FTS + trigram search, Smart Groups, `@links`, lexical `See Also`, `rox.kb` SDK, and 5 Rust MCP tools. Three issues complete file fidelity, semantic intelligence, and multi-source ingestion:

| Linear | GitHub | Summary |
| --- | --- | --- |
| `ASI-701` | `#99` | Persist deduplicated raw uploaded file blobs in S3 (`uploaded = true`, `contentLocation`), render native PDF/image/Markdown previews in `KbInspectorPane`, and populate 1536-dim embeddings for hybrid search and semantic `See Also` |
| `ASI-702` | `#100` | Add many-to-many `Replicants`, `Classify` auto-filing recommendations, event/scheduled `Smart Rules`, subgroup `+` UI, and database-wide tag discovery |
| `ASI-703` | `#101` | Add Tauri desktop local folder `Index` filesystem watcher, `rox://kb/<id>` OS deep-link routing, Web Clipper URL extraction, one-click save from Rox Mail, and native Rust multi-source connectors (`ASI-692` / `#69`) |

### Pillar D: New-User Provisioning Across All 12 Services and Autonomous Execution

| Service | Out-of-the-Box New-User State on `main` | Tracked Completion Work |
| --- | --- | --- |
| **1. Mail** | Native `<handle>@rox.one` mailbox auto-provisioned + lazy self-heal + `.eml` import | `#102` (`ASI-704`): Exclude native `ROX` mailbox from `accessible_inboxes >= 1` so free users can link their first Gmail/Outlook without hitting `402 MULTI_INBOX` |
| **2. Calendar** | Native `CalendarProvider::Rox` personal calendar + sharing + `/book/:profile/:slug` scheduling | Enable external provider sync/reminders flags per deployment config |
| **3. Passwords** | OpenBao KV v2 + TOTP + KMS ES256 + 1Password/Bitwarden import, but requires a Team (`noTeam` block) | `#103` (`ASI-705`): Personal password vault mode for solo users + agent vault policy |
| **4. Contacts** | Turso personal contact graph auto-hydrates from interactions + team CRM Contacts | `#103` (`ASI-705`): Standalone `/app/contacts` personal address-book screen |
| **5. Chats / Messenger** | Channels, DMs, and auto-created Team channel work immediately | `#102` (`ASI-704`): Replace `DefaultIdempotentProvisioner` stub so `"Rox Support"` welcome channel is provisioned |
| **6. Agents** | Built-in chat and code-mode on free model + custom agent builder (`/app/agents`) + BYOK | `#103` (`ASI-705`): Unified Account State activation + built-in AI entitlement enforcement |
| **7. Storage** | `/app/drive` editors + Notion/Google importers work; DB creates 1 TB `storage_accounts` on passkey signup | `#102` (`ASI-704`): Provision personal/team folders and starter docs; `#103` (`ASI-705`): Wire RX-09 1 TB `StorageQuotaEngine` into `GET /auth/user/quota` |
| **8. CRM** | Custom pipelines on `databases_core` + CSV/HubSpot import once user creates/joins a Team | `#103` (`ASI-705`): Seed default Deals pipeline on team creation |
| **9. Tasks** | `/app/tasks` (List, Kanban, Gantt, Projects, Time Tracking, Linear/Jira import) works immediately | `#102` (`ASI-704`): Restore the 3 starter onboarding tasks dropped by `StarterContent` stub |
| **10. Automations** | `/app/routines` (AI drafter, 15 templates, Deno TS SDK steps, Cron/event triggers, 10 free active routines) | `#91`: Merge SDK-version-independent sponsorship scope digest |
| **11. Skills** | Fragmented across 5 internal subsystems; 0 visible starter skills | `#96`, `#97`, `#98` (`ASI-698`..`ASI-700`): Extract standalone `/skills/v1` service and `/app/skills` |
| **12. Calls** | Audio/HD video calls, screen share, instant `/meet/new` guest links + guest chat via LiveKit | Configure Egress/Transcriber env vars for recording and live captions |

Plus `#104` (`ASI-706`): Harden `tooling/rox-automation` (`hooks.rox.one`) with repository root path validation and a multi-turn worktree CLI runner script.

---

## 3. Sequenced Execution Waves

- **Wave 0 (Immediate Unblock):** Merge `#88` -> `#87` -> `#90` -> `#91`, plus `feat/bb-style-plugin-surfaces` and `feat/2026-12-16-0808-feat-rox-account-state-contract-plan-pr1`.
- **Wave 1 (Parallel Autonomous Implementation):**
  - `ASI-694` (`#92`): Extension crash-budget recovery on re-enable, cross-tab `BroadcastChannel` live invalidation, and `enabled_parts` / `platforms` filtering.
  - `ASI-704` (`#102`): Free-tier native `@rox.one` multi-inbox exclusion and rebranded Rox starter content/tasks/welcome copy.
  - `ASI-706` (`#104`): `tooling/rox-automation` workspace root path guard and multi-turn worktree worker wrapper.
- **Wave 2 (Core Domain Foundations):**
  - `ASI-695` (`#93`) & `ASI-696` (`#94`): Production extension catalog trust root, Docker bundling, remaining UI slots, DSS `ToolDispatcher`, and `Plugin Guide` (U10).
  - `ASI-698` (`#96`) & `ASI-699` (`#97`): Standalone `crates/skills` domain, `/skills/v1` API/SDK/MCP, and durable session load/unload journal.
  - `ASI-701` (`#99`): KB deduplicated S3 raw file persistence, PDF/image preview, and 1536-dim hybrid embeddings.
- **Wave 3 (User Experience and Account State Convergence):**
  - `ASI-700` (`#98`): `/app/skills` UI and seeded starter catalog.
  - `ASI-705` (`#103`): Account State Contract units U3-U13 (SSO+Passkey convergence), personal password vault, `/app/contacts`, starter CRM Deals pipeline, and 1 TB storage quota endpoint.
  - `ASI-702` (`#100`): KB `Replicants`, `Classify`, and `Smart Rules`.
- **Wave 4 (Desktop Watchers, External Sandbox, and Multi-Source Connectors):**
  - `ASI-697` (`#95`): Isolated runtime external plugin bundle sandbox.
  - `ASI-703` (`#101`): Tauri local folder `Index` watcher, `rox://kb/<id>` OS deep-links, Web Clipper, and native Rust multi-source capture (`ASI-692`).
