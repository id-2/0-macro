# Knowledge Base Phase 1: Universal Inbox, Search, and Smart Groups

**Status:** Approved Phase 1 design on `feat/devonthink-parity-1`. Additive PostgreSQL migration, `model_file_type` `.eml` extension, `crates/documents/kb/{core,inbound,outbound}` hexagonal family (`kb_core`, `kb_inbound`, `kb_outbound`), `document_storage_service` `/kb/v1` routes, `packages/sdk` + `agent_tools` MCP surface, and SolidJS Knowledge Base workspace + `Cmd+K` search panel extension.

## Goal and scope

Knowledge Base (KB) Phase 1 brings high-density personal and team research management into Rox without introducing a parallel storage or permission silo. Every captured record, group, tag, `@link`, and saved search reuses existing Rox primitives (`"Document"`, `"Project"`, `properties` Tag Sets, `saved_view`, `comms_entity_mentions`, and `entity_access`).

### Clean-room boundary

This design is a clean-room implementation written from behavioral specifications for high-density document management inside Rox:

- No third-party binary assets, decompiled source, UI strings, icons, `.nib`/`.xib` layouts, help copy, global hotkey daemons, `ptrace` calls, `disable-library-validation` entitlements, or private operating-system APIs are used.
- Canonical item links use **`rox://kb/<document_id>` only**. Legacy or third-party URI schemes (`x-devonthink-item://`, `x-devonthink-compatible://`, `x-rox://`) are intentionally unsupported.

### Phase 1 scope

| Capability | Phase 1 behavior |
| --- | --- |
| Universal Inbox capture | Multi-file drag-and-drop (`pdf`, `md`, `png`, `eml`, `txt`), share/upload ingest, quick-capture Markdown note dialog, Web Clipper JSON payload stub, and Mail Forward `.eml`/JSON payload stub. Synchronous text extraction makes captured items visible in Inbox and searchable in `< 2s`. |
| Hierarchy & graph | `Databases > Groups > Tags > Records` mapped 1:1 onto `"Project"`, `properties` Tag Sets, and `"Document"` with zero duplicate entity tables. |
| Global search & Smart Groups | `Cmd+K` command palette extension (`top 25` ranked KB hits with `Open`, `Reveal in Group`, and `Copy Item Link`) plus live Smart Groups stored in `saved_view` (`config.kind = "kb_smart_group"`, default limit `25`). |
| Item viewer & inspector | File preview (`pdf`, `md`, `png`, `eml`, `txt`) paired with a condensed right-hand Inspector on desktop and a bottom `MobileDrawer` on phone viewports (`320-430px`): metadata, `rox://kb/<id>` link copy, tags, bidirectional `@links`, and ranked `See Also` suggestions. |
| SDK & MCP tools | First-class entity handles under `rox.kb` for Code Mode (`https://mcp-server.rox.one/mcp`) plus direct MCP tools `kb_search` (`kb.search`), `kb_get` (`kb.get`), `kb_create` (`kb.create`), `kb_tag` (`kb.tag`), and `kb_smartgroup_run` (`kb.smartgroup.run`). |
| Localization | Full English (`en`) and Russian (`ru`) translations from day 1, with zero hardcoded UI strings. |

### Non-goals for Phase 1

- Optical character recognition (OCR) on scanned PDFs or images
- On-device foundation model inference
- CloudKit or peer-to-peer sync outside Rox Postgres/S3
- AppleScript / OSA bridges
- Academic citation resolvers (EndNote, arXiv, Crossref)
- Full email client sync (Rox Mail remains separate; KB supports `.eml` file capture and mail-forward ingest stubs)
- Custom desktop theme forks outside the existing Rox `@ui` design system

## Reuse architecture (no second source of truth)

| KB concept | Reused Rox table / crate | Sidecar / extension | Why |
| --- | --- | --- | --- |
| Database | `public."Project"` (root folder) + `entity_access` | `public.kb_databases` (`root_project_id` 1:1 FK) | Team, channel, and personal sharing grants on `root_project_id` automatically govern the KB database via `entity_access`. |
| Group | `public."Project"` (`"parentId"` hierarchy) | `public.kb_group_meta` (`project_id` 1:1 FK) | Nested groups inherit `"Project"` permissions (`granted_from_project_id`) and folder filing invariants (`project_grants::refuse_filing`). |
| Record | `public."Document"` + S3 blob key | `public.kb_record_meta` (`document_id` 1:1 FK) | Records remain standard Rox documents: openable in Drive/Write, linkable via `@` mentions, and protected by `entity_access`. |
| Tag | `crates/databases/properties` (`property_definitions`, `property_options`, `entity_properties`) | None | Personal (`TagScope::User`) and team (`TagScope::Team`) Tag Sets already tag `"Document"` entities (`entity_type = 'DOCUMENT'::property_entity_type`). |
| Smart Group | `crates/databases/saved_views` (`public."saved_view"` + `saved_view_position`) | `config.kind = "kb_smart_group"` | Reuses personal/team view ownership, optimistic revisioning, and sidebar ordering without a separate `smart_groups` table. |
| `@link` graph | `public.comms_entity_mentions` | None | Stores source-to-target entity mentions across documents, tasks, channels, and notes; queried bidirectionally (`outbound` and `inbound`) with caller access filtering. |
| `.eml` files | `crates/types/models/model_file_type` + `packages/email-renderer` | `FileType::Eml` (`"eml"`, `"message/rfc822"`) | Enables `.eml` capture, MIME typing, RFC 5322 header/body extraction, and safe preview rendering. |

## Data model specification

All primary keys generated for new UUID columns use application-generated UUIDv7 (`Uuid::now_v7()`), never database-default `gen_random_uuid()`. User ownership columns use `user_id`.

### `public.kb_databases`

Represents a named Knowledge Base container anchored to a root `"Project"`. Each user has at most one active default Universal Inbox database (`is_default_inbox = true`), provisioned idempotently on first KB read or capture.

```sql
CREATE TABLE public.kb_databases (
    id UUID PRIMARY KEY,
    user_id TEXT NOT NULL,
    team_id TEXT NULL,
    root_project_id TEXT NOT NULL UNIQUE REFERENCES public."Project"("id") ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_default_inbox BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL
);

CREATE UNIQUE INDEX idx_kb_databases_user_default_inbox
    ON public.kb_databases (user_id)
    WHERE is_default_inbox = TRUE AND deleted_at IS NULL;

CREATE INDEX idx_kb_databases_user_id
    ON public.kb_databases (user_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_kb_databases_team_id
    ON public.kb_databases (team_id)
    WHERE team_id IS NOT NULL AND deleted_at IS NULL;
```

### `public.kb_group_meta`

1:1 metadata linking a `"Project"` folder into a `kb_databases` tree. Moving or nesting groups updates `"Project"."parentId"` within the database's `root_project_id` subtree.

```sql
CREATE TABLE public.kb_group_meta (
    project_id TEXT PRIMARY KEY REFERENCES public."Project"("id") ON DELETE CASCADE,
    kb_database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    is_inbox_group BOOLEAN NOT NULL DEFAULT FALSE,
    icon TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_kb_group_meta_database_id
    ON public.kb_group_meta (kb_database_id);
```

### `public.kb_record_meta`

1:1 metadata on `"Document"` storing capture provenance, inbox triage state, synchronous extracted plain text, a stored `TSVECTOR` for sub-50ms full-text search (title weighted `A`, source URL/headers weighted `B`, extracted text weighted `C`), and an optional `vector(1536)` embedding for hybrid similarity reranking and `See Also`.

Why synchronous `search_tsv` on `kb_record_meta` instead of relying solely on OpenSearch:
`search_processing_service` indexes into OpenSearch asynchronously via Kafka/SQS, and local lightweight dev runs often omit OpenSearch. Maintaining `search_tsv` synchronously inside the capture transaction guarantees `< 2s` Inbox searchability and Smart Group count accuracy while preserving compatibility with downstream OpenSearch indexing.

```sql
CREATE TABLE public.kb_record_meta (
    document_id TEXT PRIMARY KEY REFERENCES public."Document"("id") ON DELETE CASCADE,
    kb_database_id UUID NOT NULL REFERENCES public.kb_databases(id) ON DELETE CASCADE,
    title_snapshot TEXT NOT NULL DEFAULT '',
    inbox_state TEXT NOT NULL DEFAULT 'inbox'
        CHECK (inbox_state IN ('inbox', 'filed', 'archived')),
    capture_source TEXT NOT NULL DEFAULT 'upload'
        CHECK (capture_source IN ('upload', 'drag_drop', 'quick_capture', 'web_clipper', 'mail_forward', 'share', 'mcp', 'seed')),
    source_url TEXT NULL,
    source_meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    byte_size BIGINT NOT NULL DEFAULT 0,
    content_sha256 TEXT NULL,
    extracted_text TEXT NOT NULL DEFAULT '',
    search_tsv TSVECTOR GENERATED ALWAYS AS (
        setweight(to_tsvector('simple', coalesce(title_snapshot, '')), 'A') ||
        setweight(to_tsvector('simple', coalesce(source_url, '')), 'B') ||
        setweight(to_tsvector('english', left(coalesce(extracted_text, ''), 262144)), 'C')
    ) STORED,
    embedding vector(1536) NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_kb_record_meta_db_state_updated
    ON public.kb_record_meta (kb_database_id, inbox_state, updated_at DESC);

CREATE INDEX idx_kb_record_meta_search_tsv
    ON public.kb_record_meta USING GIN (search_tsv);

CREATE INDEX idx_kb_record_meta_embedding_hnsw
    ON public.kb_record_meta USING hnsw (embedding vector_cosine_ops)
    WHERE embedding IS NOT NULL;
```

Note on `title_snapshot`: PostgreSQL generated columns cannot reference another table (`"Document"."name"`). Every KB record create or rename updates `"Document"."name"` and `kb_record_meta.title_snapshot` in the same transaction so `search_tsv` indexes both filename/title (`simple` dictionary for exact token/extension recall in any language, including English and Russian) and body text in a single GIN scan.

## Search, Smart Groups, and explicit `rank` score

### Explicit `rank` column (clean-room stimulation-score equivalent)

Every search hit, Smart Group execution row, and `See Also` recommendation returns an explicit floating-point `rank` field (`0.0 <= rank <= 1.0`, sorted descending by default when a query or reference record is present).

Rather than an opaque neural activation number, `rank` is a deterministic, explainable relevance score computed in SQL:

1. **Query search (`kb.search` and text-bearing Smart Groups):**
   - `lexical_norm = ts_rank_cd(rm.search_tsv, query, 32)` (`32` normalizes `rank / (rank + 1)` into `[0, 1)`), boosted by `+0.25` (clamped to `1.0`) when `"Document"."name"` matches case-insensitive prefix/substring.
   - `vector_sim = GREATEST(0.0, 1.0 - (rm.embedding <=> query_embedding))` when both `rm.embedding` and `query_embedding` are present; otherwise `0.0`.
   - Combined score:
     - With query embedding: `rank = ROUND((0.65 * lexical_norm + 0.35 * vector_sim)::numeric, 4)`
     - Without query embedding: `rank = ROUND(lexical_norm::numeric, 4)`
2. **Filter-only Smart Groups (no text query):**
   - Matching records receive `rank = 1.0` when sorted by `updated_at` / `created_at` / `name`, or recency-decayed `1.0 / (1.0 + age_days / 30.0)` when `sort = "rank"`.
3. **`See Also` (`kb.get` inspector suggestions for record $R$, top 10):**
   - Candidate pool: accessible non-deleted KB records (`document_id <> R.id`) sharing tokens (`rm.search_tsv @@ plainto_tsquery(...)` from $R$'s title/top terms), tags, `@link` neighbors (`comms_entity_mentions`), or HNSW vector proximity.
   - `rank = clamp(0.0, 1.0, 0.50 * lexical_or_vector_sim + 0.30 * shared_tag_jaccard + 0.20 * graph_link_overlap)`.

### Smart Group predicate schema (`saved_view.config`)

Smart Groups are persisted as `saved_view` rows with `config`:

```json
{
  "kind": "kb_smart_group",
  "version": 1,
  "predicate": {
    "query": "vector index",
    "databaseId": null,
    "groupId": null,
    "inboxState": null,
    "fileTypes": ["pdf"],
    "tagNames": ["research"],
    "tagOptionIds": []
  },
  "sort": "rank",
  "sortDirection": "desc",
  "limit": 25
}
```

- Default `limit` is `25` (`1..=100` clamped).
- Tag matching supports both stable `tagOptionIds` (UUIDs from `property_options`) and case-insensitive `tagNames` (e.g., `tag:research`) resolved inside SQL against the caller's accessible personal and team Tag Sets so unresolved frontend tag caches never silently broaden results.
- Sidebar live counts execute a single batched SQL aggregation over the caller's Smart Group definitions, avoiding N+1 count requests.

## Canonical links and `@link` graph mapping

### `rox://kb/<document_id>`

- Every KB record exposes `uri: "rox://kb/<document_id>"` where `<document_id>` is `"Document"."id"`.
- No `x-devonthink*` or `x-rox://` aliases are emitted or accepted.
- **Resolution paths:**
  1. **Web router & `Cmd+K`:** Entering `rox://kb/<id>` in `Cmd+K` or navigating to `/kb?record=<id>` opens the Knowledge Base workspace, reveals the record's parent Group in the sidebar, selects the record, and focuses the viewer/inspector.
  2. **Desktop / Tauri deep links:** `rox` is registered alongside `macro` in `apps/web/tauri/desktop-cef/tauri.conf.json` (`plugins.deep-link.desktop.schemes`), routing `rox://kb/<id>` directly to `/kb?record=<id>`.
  3. **In-document `@links`:** Inside Markdown notes and Rox comments/chats, `@` mentions continue to use Rox's native `<m-document-mention id="<document_id>">` node, which indexes into `public.comms_entity_mentions`. Consequently, linking a KB record in a Task, Channel message, or another KB note immediately surfaces as an **Inbound Link** (`Backlinks`) in the KB Inspector, and mentions inside a KB Markdown note surface as **Outbound Links**.

## Authorization and multi-tenant isolation

Every read and mutation enforces multi-tenant and channel/team/user permissions in the database query and domain service:

1. **Caller identity:** Extracted via `RoxAuthorizationExtractor` (JWT, API key, or MCP session token); never read from request bodies or query parameters.
2. **Record visibility predicate (enforced inside SQL CTEs so pagination and counts never leak unauthorized rows):**
   A caller $U$ can view a KB record $D$ (`"Document"."deletedAt" IS NULL`) if and only if:
   - `"Document"."owner" = U`, OR
   - `public.entity_access` grants view/edit/owner access (`source_id = U`, `source_type = 'user'`) on `(entity_type = 'document', entity_id::text = D.id)`, OR
   - `public.entity_access` grants access to a `Team` (`source_type = 'team'`) in which $U$ is a member (`public.team_user`), OR
   - `public.entity_access` grants access to a `Channel` (`source_type = 'channel'`) in which $U$ is an active participant (`public.comms_channel_participants` with `left_at IS NULL`), OR
   - $D$'s `"projectId"` (Group or Database root project) is owned by $U$ (`"Project"."userId" = U`) or grants view/edit/owner access to $U$ in `entity_access` (`entity_type = 'project'`, directly, via Team, or via Channel).
3. **Negative-access contract:** Queries for another workspace's record ID, group ID, database ID, or Smart Group ID return `404 Not Found` (identical to non-existent IDs) so cross-workspace probing reveals zero existence metadata.
4. **Mutations (`create`, `move`, `tag`, `smartgroup`):**
   - Capturing into a target `database_id` or `group_id` verifies `edit` access on the target `"Project"`.
   - Moving a record from Inbox to a Group verifies `edit` access on both the record and destination `"Project"` (enforcing `project_grants` filing checks).
   - Structured `tracing::info!` audit events record `(action, record_id, database_id, capture_source)` without logging user PII, secret payloads, or raw document bodies.

## API and MCP contract

### REST endpoints (`/kb/v1`, mounted on `document_storage_service`)

| Method & Path | Purpose | Auth & Pagination |
| --- | --- | --- |
| `GET /kb/v1/bootstrap` | Idempotently provisions caller's default Inbox KB database and returns accessible databases, group trees, Smart Groups with live counts, and Inbox count. | Viewer access; single-call workspace bootstrap. |
| `POST /kb/v1/databases` | Create an additional personal or team-shared KB database (creates root `"Project"` + `kb_databases` + `entity_access`). | Authenticated user; team membership verified when `teamId` is set. |
| `POST /kb/v1/groups` | Create a nested Group (`"Project"` + `kb_group_meta`) under a KB database or parent Group. | Edit access on parent `"Project"`. |
| `POST /kb/v1/records` | Universal Inbox capture: quick-capture Markdown, Web Clipper payload (`title`, `url`, `content`/`html`, `tags`), Mail Forward payload (`rawEml` or `subject`/`from`/`text`), or uploaded file registration (`fileName`, `fileType`, `contentBase64` or `documentId`). | Edit access on target database/group (defaults to caller's personal Inbox). |
| `GET /kb/v1/records/{id}` | Full record detail + metadata + tags + inbound/outbound `@links` + top-10 ranked `See Also` + `uri: "rox://kb/<id>"` + preview text/headers. | View access on record; `404` otherwise. |
| `PATCH /kb/v1/records/{id}` | Move record to a Group (`groupId`), change `inboxState` (`inbox` / `filed` / `archived`), rename, or update Markdown text. | Edit access on record and destination Group. |
| `POST /kb/v1/records/{id}/tags` | Add/remove/set tags on a record by tag names (auto-creating options in caller's personal/team Tag Set) or option IDs. | Edit access on record. |
| `POST /kb/v1/search` | Full-text + metadata + optional `pgvector` hybrid search with explicit `rank` column. | Keyset/offset cursor pagination (`limit` default `25`, max `100`). |
| `POST /kb/v1/smart-groups` | Create a KB Smart Group in `saved_view` (`config.kind = "kb_smart_group"`). | Personal or verified team share. |
| `PATCH /kb/v1/smart-groups/{id}` | Update Smart Group name or predicate/sort/limit. | Owner only (`404` if missing/not owned, `409` on concurrent revision conflict). |
| `DELETE /kb/v1/smart-groups/{id}` | Delete a Smart Group. | Owner only (`404` if missing/not owned, `409` on concurrent revision conflict). |
| `POST /kb/v1/smart-groups/{id}/run` | Execute a saved Smart Group returning `items` with `rank`, `totalCount`, and `nextCursor`. | View access on Smart Group + per-record `entity_access` filtering; default `limit = 25`. |

### SDK (`packages/sdk` `rox.kb`) and MCP tools (`https://mcp-server.rox.one/mcp`)

Public MCP (`services/agent_harness_service/src/public_mcp.rs`) serves two client modes:

1. **Code Mode (Claude / Codex):** Exposes `rox.kb` on the TypeScript SDK (`KbNamespace`, `KbDatabase`, `KbGroup`, `KbRecord`, `KbSmartGroup`). Following `.agents/rules/sdk.md`, entity methods accept and return entity handles (`KbGroup`, `KbRecord`, `KbSmartGroup`), while only `static byId(client, id)` accepts raw ID strings.
2. **Standard MCP Toolset (`crates/ai/primitives/agent_tools` `AiHost::Mcp` and `packages/sdk-mcp`):** Model providers require MCP wire tool names matching `^[a-zA-Z0-9_-]{1,128}$` (dots are rejected by OpenAI/Anthropic wire validators; see `crates/mcp_toolset/src/mangle.rs`). Each tool therefore registers its wire name alongside its canonical dotted `title`:

| Canonical spec name (`title`) | MCP wire `name` | Input summary | Output summary |
| --- | --- | --- | --- |
| `kb.search` | `kb_search` | `{ query?, database_id?, group_id?, inbox_state?, file_types?, tags?, sort?, limit? (default 25), cursor? }` | `{ items: [{ id, uri, name, file_type, rank, snippet, tags, group_id, updated_at }], total_count, next_cursor }` |
| `kb.get` | `kb_get` | `{ id }` (accepts `<id>` or `rox://kb/<id>`) | `{ id, uri, name, file_type, inbox_state, capture_source, source_url, byte_size, extracted_text, tags, inbound_links, outbound_links, see_also }` |
| `kb.create` | `kb_create` | `{ title, content?, file_type? ("md"\|"txt"\|"eml"\|"pdf"\|"png"), content_base64?, source_url?, capture_source?, database_id?, group_id?, tags? }` | `{ id, uri, name, file_type, inbox_state, database_id, group_id }` |
| `kb.tag` | `kb_tag` | `{ id, add?: string[], remove?: string[], scope?: "user"\|"team" }` | `{ id, uri, tags: [{ option_id, name, color }] }` |
| `kb.smartgroup.run` | `kb_smartgroup_run` | `{ id, limit? (defaults to the Smart Group's stored limit, 25 by default), cursor? }` | `{ smart_group: { id, name }, items: [...], total_count, next_cursor }` |

## Frontend UX flow (`apps/web`)

1. **Condensed 3-pane Knowledge Base view (`/kb` and sidebar navigation):**
   - **Left sidebar (`240px` desktop static pane; `MobileDrawer` on `320-430px` phone widths):** Universal Inbox row with live unfiled badge, **Databases > Groups** hierarchy with create actions, **Smart Groups** section with live match counts (`+` create, edit, delete), and **Tags** filter list.
   - **Center record list:** Condensed rows showing file-type icon, title, file-type badge, explicit `rank` badge (when sorted by rank), snippet, group/Inbox label, tag chips, and localized timestamp (`formatLocale()`). Includes search input and sort controls (`updated_at`, `created_at`, `name`, `rank` with direction toggle).
   - **Right preview & inspector pane (full width with mobile back button on phone widths):**
     - **Header & filing bar:** `rox://kb/<id>` one-click Copy Item Link button and Inbox/Group filing actions.
     - **Inspector tabs (`Preview`, `Tags`, `Metadata`, `Links`, `See Also`):**
       - `Preview`: Markdown/plain-text view, PDF/HTML extracted text & metadata preview, and `.eml` structured RFC 5322 header + body preview.
       - `Tags`: Scope selector (`user` / `team`) + tag chip add/remove editor.
       - `Metadata`: capture source, source URL, localized byte size, SHA-256 prefix, and created/updated timestamps.
       - `Links`: Bidirectional `@links` split into `Referenced by` (inbound) and `References` (outbound).
       - `See Also`: Top 10 related records with explicit `rank` score and one-click `Open`.
2. **Universal Capture Bar & Dropzone:**
   - Dragging or picking files onto the KB workspace ingests `pdf`, `md`, `png`, `eml`, `html`, and `txt` directly into Inbox (`< 2s` UI capture roundtrip with query invalidation, including Smart Group counts).
   - Header actions (`HeaderActionGroup` + `Dialog`) provide **Upload files** and **Note / URL** capture (`title`, `sourceUrl`, `content`, `tags`), alongside **New Database**, **New Group**, and **New / Edit Smart Group** dialogs.
3. **`Cmd+K` Global Search Panel Extension (`apps/web/src/features/command`):**
   - Typing a query in `Cmd+K` queries `/kb/v1/search` (`limit: 25`, debounced) alongside command items and renders ranked KB results with **Open** (or open in new split), **Reveal in Group**, and **Copy Item Link** (`rox://kb/<id>`). Pasting `rox://kb/<id>` into `Cmd+K` jumps straight to that record, while legacy `x-devonthink*` / `x-rox://` schemes are rejected.

## Performance invariants (`10,000` records local benchmark)

- **Zero N+1 queries:** `POST /kb/v1/search` and `POST /kb/v1/smart-groups/{id}/run` fetch matching records, their aggregated tag array, group name, and `rank` in **one** SQL query (verified by test query-counter assertions).
- **Sub-400ms p95 latency:** `idx_kb_record_meta_search_tsv` (GIN) + `idx_kb_record_meta_db_state_updated` (B-tree) keep 10k-record warm/cold local `p95` well below `400ms` (target `< 50ms`).
