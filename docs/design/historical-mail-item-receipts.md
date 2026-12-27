# Historical import item receipts

Status: implemented. The service stores a frozen entry per occurrence, serves
`GET /email/imports/{id}/items/{key}`, and returns an `ImportItemReceipt` from
`PUT /email/imports/{id}/items/{key}?receipt=item` without assembling the job
report. The browser and `tooling/mail_archive/rox_import.py` both opt in,
recover a lost reply with one item read, and read the complete job once when a
run ends.

The wire contract differs from the text below in one deliberate way: a PUT
without `?receipt=item` still returns the complete `ImportJob`, so clients
that predate compact receipts keep completing jobs. Remove that legacy body
only once no supported client depends on it. List pagination and the
message/thread ID constraint are independent changes and must not be
described as fixing upload complexity. The rest of this document is the
original rationale.

## Why this is a separate change

For a job with N occurrences and a manifest of M bytes, the successful upload
path currently reads and assembles the complete report several times:

1. `MailImportService::upload` calls `repository.get`, loading the complete
   manifest and every ledger item before finding one key.
2. `stage` calls `locked_job`, which selects the complete manifest. A terminal
   race additionally assembles the complete report.
3. `commit` calls `ImportRepository::get` again, finds one key, then calls
   `locked_job` and finally `assemble` after writing the occurrence.
4. The upload response serializes every manifest entry and receipt.

The normal path therefore performs three complete ledger assemblies and five
job reads that select the manifest. Over N uploads this is O(N²) ledger work
and O(N × M) manifest traffic/decoding, even before retries. The manifest cap is
2 MiB and the occurrence cap is 1,000; repeatedly returning a near-limit
manifest can approach 2 GiB of response metadata before receipt overhead.
These are code-derived bounds, not measured production traffic.

Both browser and CLI also reconcile an unsuccessful or lost upload response
with a complete job GET. If many occurrences fail, retaining that reconciliation
path preserves quadratic report work even after successful PUT replies shrink.

An API-only projection to one item is a legitimate bandwidth improvement. It
does **not** remove the internal complete reads or the failure-path cost. A
SQL expression selecting one element from `manifest.entries` reduces returned
columns but does not prove bounded physical JSONB detoasting/decompression.

## Intended contract

Keep complete job responses for create, get, and control. They are needed when
opening a job, confirming its immutable plan, reconciling the complete UI, and
producing a final report. Do not return a complete job after every occurrence.

Use one authoritative item response shape for both operations on an occurrence:

```text
PUT /email/imports/{id}/items/{key} -> ImportItemReceipt
GET /email/imports/{id}/items/{key} -> ImportItemReceipt

ImportItemReceipt {
    job_id,
    target_link_id,
    job_state,
    item: ImportItem,
    updated_at
}
```

`ImportItem` remains the existing entry, terminal/pending state, message ID,
thread ID, deletion marker, and bounded error code. Reusing that shape avoids
independent definitions of occurrence receipts. A whole-job count is deliberately
absent: deriving it by scanning all entries on each upload recreates the problem.
An internal upload context also carries the frozen fallback received timestamp.

The item GET uses the same personal-session-only authorization as every existing
import operation. It is a reconciliation/read capability, not an additional
permission granted to agents or program callers. Normal source-MIME reads remain
behind the existing message permission path.

## Storage prerequisite

Introduce a forward migration; do not modify the original historical-import
migration. Store immutable `entry` JSONB on each `email_import_items` row and the
frozen fallback received timestamp on `email_import_jobs`. Retain the existing
manifest for exact create-idempotency comparison and full reports initially.

New jobs must write the manifest, fallback, and occurrence entries atomically.
Existing rows require a measured backfill from the immutable manifest using the
stored ordinal. Validate the one-to-one mapping, key, size, and timestamp before
adding final constraints. If old writers are deployed, use an additive rollout
and bounded backfill before enforcing NOT NULL; establish actual deployment
state before selecting that path. Do not introduce an unmeasured whole-table
rewrite as a convenience. The final hot path must not silently fall back to
reading the complete manifest, or its complexity claim is false for old jobs.

Completion currently checks `NOT EXISTS (... state = 'pending')`. The existing
job/key index can scan many non-pending entries on each completion check. Measure
this at all-pending, mixed, one-last-pending, and no-pending states. A partial
index on `(job_id) WHERE state = 'pending'` is the small targeted remedy if the
plans confirm the expected scan; create it in its own concurrent index migration
according to repository rules. Its write cost belongs in the review.

The independent paired-ID constraint remains a separate forward migration.

## Backend changes

| File | Proposed change |
| --- | --- |
| `crates/email/email/core/src/mail_import/models.rs` | Add the shared item receipt and internal bounded upload-context types. Keep the full job schema. |
| `crates/email/email/core/src/mail_import.rs` | Add an owner-scoped `get_item` repository port; make upload preflight use it; return item receipts from stage, commit, and upload; preserve byte verification before a terminal replay. |
| `crates/email/email/outbound/src/email_pg_repo/mail_import.rs` | Add a primary-key-scoped item read. Separate thin job locking from full-report rows. Remove full `get` calls and `assemble` from stage/commit/upload paths. Keep final state and receipt from the same transaction. |
| `crates/rox_db/rox_db_client/migrations/` | New additive normalization/backfill/constraint migrations and, if required by plans, a separate concurrent pending index. No historical migration edits. |
| `services/email_service/src/api/email/imports.rs` | Add GET to the existing item route; change PUT success DTO; apply the existing session guard before interpreting paths/bodies; document response/error contracts. |
| `.sqlx/` | Regenerate only changed production SQL metadata using the actual local schema and official tooling. No test-query metadata. |

Lock order stays link then job, with the existing cleanup-reservation fencing.
Under those locks, commit reads and validates the single normalized entry and
prepared message/blob identities, checks the terminal ledger before running-state
requirements, and writes at most one occurrence. A terminal race returns the
existing item receipt. A paused/cancelled/completed job cannot acquire a new
pending commit. Terminal retries still verify exact size/digest first; neither
matching Message-ID nor equal bytes replace the immutable occurrence key.

The item read must repeat job owner, current target owner, provider and removal
checks. Keep deletion detection as a fenced message primary-key probe; avoid a
join plan that hashes the whole message table. The result must contain a coherent
job state and item outcome; use one SQL statement or a repeatable-read snapshot.

## Browser integration

The query-layer placement refactor changes the ownership of these edits: API and
cache orchestration now belong in `queries/mail-import-source.ts`; the root
adapter is composition only.

| File | Proposed change |
| --- | --- |
| `apps/web/src/lib/service-clients/service-email/client.ts` | Type PUT with the generated receipt and add authenticated `getMailImportItem`; preserve `personalSession: true`. |
| `apps/web/src/features/mail-import/core/mail-import.ts` | Add the small UI projection and a pure receipt-application function. Validate job, target, key, digest, size, and immutable entry agreement before applying it. |
| `apps/web/src/features/mail-import/context/contracts.ts` | Return a receipt from `upload`, add item reconciliation, and retain full-job `get`. |
| `apps/web/src/features/mail-import/queries/mail-import-source.ts` | Map generated item DTOs, update only matching known cache entries, and preserve cancellation and current-account checks before cache writes. |
| `apps/web/src/features/mail-import/primitives/import-flow.ts` | Merge successful item receipts into the currently opened immutable job; on ambiguous upload outcome read that item without retrying bytes. Fetch the full job once at a terminal boundary or explicit refresh. |
| `apps/web/src/features/mail-import/queries/mail-import-history.ts` | Preserve page/cursor metadata when updating a known history. Do not construct a complete history from one receipt. |

The remaining locally known items are not a fresh global snapshot when another
device writes concurrently. A server terminal state must stop uploads and trigger
one full-job refresh before declaring the final result. Explicit refresh remains
available. Do not infer receipt ordering solely from `updated_at`: it uses a
transaction timestamp, not an established monotonic revision. Keep the current
abort/account/disposed-flow guards for late responses.

## CLI integration and release boundary

`tooling/mail_archive/rox_import.py` in the companion CLI change currently assigns
every PUT response to `job` and passes it to `receipt(job, manifest)`. A compact
response would break that consumer immediately.

Split validation into a complete-job validator and a per-occurrence validator.
Validate the complete manifest once after create/get/control; validate and merge
one receipt per upload or item reconciliation. Do not keep calling a full-manifest
validator inside the per-item loop, which is also quadratic client work today.
Retain exact source-MIME verification and deleted-after-import reporting. Refresh
the complete job once for the final report, not after every successful upload.

Update `tooling/mail_archive/TRANSFER.md` and its existing executable examples in
the same companion change. Keep stable plan IDs and digest/size checks, and leave
JMAP and IMAP source-provider behavior unchanged.

Before changing the wire shape, establish whether the current endpoint has
deployed consumers. If the entire feature remains unreleased, update both PRs
atomically as a coordinated feature boundary; do not add permanent legacy format
support. If a deployed boundary exists, use an explicitly versioned rollout and
document how those clients move. Do not merge a service change whose supported
CLI still expects full PUT reports.

## Generated contracts

Generate from the real Rust `ApiDoc` via the existing email OpenAPI binary and
`apps/web/scripts/generate-api-schema.ts email-service`. That updates:

- `apps/web/src/lib/service-clients/service-email/openapi.json`
- `apps/web/src/lib/service-clients/service-email/generated/`

Then use the existing SDK `sync-specs` and `generate` workflows for:

- `packages/sdk/specs/email.json`
- `packages/sdk/generated/email/`

Keep all historical import methods excluded from program SDK coverage in
`packages/sdk/src/coverage/skipped.ts`; add the new item-read operation there.
Do not hand-edit generated files or create a public agent wrapper around these
personal-session operations.

## Evidence required before completion

Extend existing test files; do not add a parallel test tree.

| Existing file / harness | Required regression |
| --- | --- |
| `crates/email/email/core/src/mailbox/test.rs` historical-import module | Upload reads only a requested item; matching terminal replay avoids parser/storage; changed bytes still fail; blocking permit remains held across cancellation. |
| `crates/email/email/outbound/src/email_pg_repo/test/all_mail.rs` historical-import module | Normalized/backfilled entry fidelity; owner isolation; one occurrence commit; terminal replay after pause/cancel/deletion; coherent item state; contact/blob rollback and existing lock order. |
| `services/email_service/src/api/test.rs` | New item GET session/program restrictions, bounded malformed-path responses, and actual compact DTO contract. |
| Existing actual HTTP backend acceptance harness | PUT receipt, dropped PUT reply then GET item, invalid MIME item outcome, exact source bytes, duplicate-byte occurrences, pause/cancel races, and deleted tombstones. |
| `apps/web/src/features/import-jobs/core/import-job.test.ts` | Receipt application rejects another job/key/manifest; it cannot mutate another occurrence. |
| `apps/web/src/features/import-jobs/primitives/import-jobs.test.ts` | No full GET after each successful upload; item GET after a lost reply; one terminal full refresh; late-account/abort results cannot update cache; unknown history stays incomplete. |
| `apps/web/tests/functional/settings-navigation.spec.ts` and fixture | Sequential uploads, one lost reply, resumed subset, terminal refresh, and browser reload at existing desktop/touch sizes using the actual generated shape. |
| `tooling/mail_archive/TRANSFER.md` | Compact success, lost response, malformed/mismatched receipt, terminal replay, and exact source verification in existing doctests. |

Measure exact changed SQL with fresh/stale statistics and custom/generic plans.
Use a 1,000-occurrence job plus realistic owner/background data. Confirm each
upload-path read touches one job and one ledger item, the tombstone check uses the
message primary key, and completion does not scan prior terminal occurrences.
Measure migration/backfill locks and write volume separately. Retain the existing
statement and lock timeouts.

Instrument or trace a maximum-size synthetic import to confirm the hot path no
longer calls complete-report assembly, and compare total response bytes for
increasing occurrence counts using synthetic manifests. Claim linear-sized
transfer and bounded per-occurrence repository work only after that evidence.
At most one initial/full control report and one terminal full report remain per
uninterrupted run; user-requested refreshes are explicit additional reads.

Update `crates/email/email/core/src/mail_import/README.md`,
`docs/agent-guide/email.md`, and `docs/historical-mail-import-validation.md` with
the actual final contract, exact measured scope, and any remaining blocked gates.
