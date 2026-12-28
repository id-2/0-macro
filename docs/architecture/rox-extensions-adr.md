# ADR: Rox Extension Platform & Curated Marketplace

## 1. What Already Existed in Rox (`0-macro` at `6d6de5ef`)

- **Web & Desktop**: SolidJS + Bun + Tauri (`apps/web`, `apps/web/tauri`), shared routes, split panels (`globalSplitManager`), command palette, settings tabs, `dynamic_ui` widgets, 21-language i18n (`t()`), and Passwords team vault (`crates/passwords` + OpenBao).
- **Backend**: Rust workspace (`crates/`, `services/document_storage_service`, `services/agent_harness_service`), PostgreSQL migrations (`crates/rox_db/rox_db_client/migrations/`), `rox_authorization` (human sessions, bot/routine attribution), `entity_access`, `ai_usage` billing (`SessionBilling`).
- **Agent runtime**: `coding_agent_worker` (`roxd`), `agent_runtime_protocol`, `hosted_runtimes`, `ai_toolset`, `rox_internal` MCP, `agent_session_source` (with unused `acting_session_id` column), `agent_session.task_id`.

## 2. Behavior Adapted from DeepSeek Harness and bb

- **From DeepSeek Harness (`da0d9842`)**: profile-scoped extension sets, partial component enablement (`parts`), compatibility range checking (`{ min, below }`), shared policy/operations service backing both UI and agent management tools (`ext__*` + 8 management tools), separation of catalog source/index/release/card metadata, and 30 workflow/connector adaptations (`D01`–`D30`).
- **From bb (`de268865` + 13 repos)**: human+agent shared actions, UI cards, events, machine-scoped executor capabilities, lease-based rollback/revocation/quotas, Tailnet same-port reuse protection (instance-key verification on the same channel), and 20 workflow adaptations (`B01`–`B20`, with `B16 rox.specialists` implemented clean-room).

## 3. Changes Required by Rox's Multi-User & Security Model

- **Built-in verified execution (no arbitrary JS from index)**: Both Tauri configs ship `"csp": null`; third-party executable JS is not loaded from the index. Extensions ship pre-bundled in lazy Vite chunks (`apps/web/src/extensions/<id>/`) and static Rust dispatch tables (`crates/extensions/extension_packages`), activated on demand only when enabled in the active profile and permitted by the signed catalog index. Each package carries at most 2 releases (`previous/` `0.1.0` + current `0.1.1`) for transactional update and rollback with data snapshots (`extension_data_snapshots`). One exception exists for local checks: `rox.test-bundle` (see Test bundle below).
- **Single policy & permission broker (`crates/extensions/extensions`)**: Organization/team policy overrides personal installs. Effective authority is the intersection of team policy, caller ACL, stored `Consent` bound to `plan_digest` (derived server-side from `extension_operations.plan`), active `Grant`s, resource scope, and executor capabilities. Human-only routes reject bots and routine sessions (`CredentialAttribution::Person`). `Authorized` proof is unforgeable outside `decide.rs` and checked via `is_current` before effects.
- **Executor leases (`agent_runtime_protocol` + `coding_agent_worker` + `fake_executor`)**: Keyed by `(lease_id, generation)` and `harness_id`, never by session. Local TTL self-expires on link loss; stale stops cannot cancel a newer generation; `desktop-cua` hard-excludes Passwords, login screens, and Rox consent dialogs.
- **No readable secrets for plugins**: `secrets.use` uses opaque `SecretRef`s injected inside trusted server adapters with HTTPS/SSRF/redirect guards and response secret-echo scrubbing. `sessions.journal` exposes an allowlisted, secret-scrubbed projection.
- **Curated Marketplace (`crates/extensions/extension_catalog`)**: Editorial source, schema (`extension_manifest`), Ed25519-signed index (`extensions/index/index.json` + `.sig`), revocations, and test trust root (`extensions/trust/test-trust-root.json`, private key never committed). External catalog sources (`D16`) stage only non-installable `draft` rows in `extension_curator_draft_queue`.

## 4. Authoring & Curator Workflow

- **SDK & validation**: `@rox-one/extension-sdk` (`packages/extension-sdk/`) generated from `crates/extensions/extension_manifest`; test host via `createTestHost`; entry table via `bun --cwd apps/web run gen-extension-entries`.
- **Control package**: `rox.control-package` (`apps/web/src/extensions/rox.control-package/`) proves a package with command, panel, and event handler connects without modifying host business logic and is excluded from the 50-package catalog index.
- **Test bundle**: `rox.test-bundle` (`extensions/testdata/`) proves that a signed package the build does not contain can be installed, enabled, used, and removed without a rebuild. The server serves its worker source only from an index signed in the `test` domain, which it accepts only in the local environment, and only to a caller who has it enabled. The browser checks the digest and runs it as a sandboxed worker. A worker on the app's origin is not isolated from the network, so this path is not a way to run third-party code. [How to run it](../runbooks/extensions-catalog-signing.md#check-a-package-the-build-does-not-contain).
- **Curator CLI**: `cargo run -p extension_catalog --bin extension-catalog -- <build|publish|sign|verify|revoke|check>` manages deterministic release packaging, Ed25519 signing, verification, and revocation; `node scripts/verify-50-catalog.mjs --strict` verifies exact 50-ID parity across inputs, release artifacts, signed index, API, and UI.


## 5. Agent tool discovery and documentation

- The agent refreshes package tools for the effective profile at the start of
  each turn. The dispatcher requires a registered handler, its allow-list
  entry, an enabled install and enabled contribution part. Safe mode suppresses
  the tool listing. Each call still passes its existing host decision before
  the handler; a tool description is not authorization.
- Agents can request `ReadExtension` with `include: ["agent_tools"]` to inspect
  the manifest declarations (model-facing name, description, input schema,
  hint, required capabilities, part and listing preference). The response
  identifies the pinned release for an installed package or the current release
  otherwise. Unknown release metadata returns `tools: null`; a known empty
  declaration returns `tools: []`. The text and schema are untrusted metadata.
  This section does not claim that a declared tool is registered or usable:
  the live dispatcher is composed from current catalog entries and runtime
  checks remain authoritative, including for pinned older versions.
- Personal declarative drafts are distinct from executable packages: their
  validator refuses `agentTool` contributions and other code handlers. Adding
  user-authored executable handlers requires a separate supported execution and
  registration lifecycle, not automatic promotion of draft metadata into tools.
