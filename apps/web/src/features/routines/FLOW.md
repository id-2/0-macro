# Routine canvas

Open an owned routine and select **Canvas**, or choose **Show on canvas** from a run with a recorded revision. The list still owns step contents, trigger and permissions. The canvas loads only on selection. It requires the two scheduled-action migrations and matching service routes. Deploy the database changes before the service, then release the web client. The product flag is `enable-routine-flow`. Its remote PostHog key is `enable-routine-flow-v2`. Build with `VITE_ENABLE_ROUTINE_FLOW=false` to hide the tab while keeping the list and history.

## Editing

- Drag a card to move it. Moving changes only the layout. Arrow keys select, Shift + arrows move, and Alt + up/down changes the order. The inspector returns focus to the corresponding root step.
- Pause before changing order. Connect an output to another card's input to move the latter after the former. Each change, including Undo or Redo, persists a permutation of the original IDs. Review the order before and after in the expandable summary. There is one linear chain, with no branch, extra edge or loop representation.
- The list's full update and activation requests include `expected_revision`. A stale write returns 409 and the draft remains visible until the owner reloads. Pause still works from a stale tab. Earlier clients can omit the parameter and do not receive this precondition.
- A failed save locks editing until refresh. Compare both revision pairs, reload and reapply deliberately. A missing response can also mean the server committed the write. Avoid repeating it blindly.
- An old run opens read-only. Earlier revisions without stored maps remain in History. Missing paths, nested steps and unsupported revisions stay unmapped. The board has no fallback pairing by label or array offset.

## Execution

**Check** reads the latest binding and verifies identity, kinds and both revision counters. **Simulate** previews the order locally. Neither calls tools, tests prompt semantics or creates a run. On saving a new order the service checks the stored program via the existing validation path, including code dependencies. Dynamic references and instructions in prose are outside static validation.

**Trial** requests a real dry run for one supported personal bot step. It can use model credits and perform reads. The server uses the existing draft policy and grants no activation consent. Code, child processes and multi-step programs cannot start from this control. External sends require a separate workflow. A failed response can be retried with the same request key while this panel remains open. Polling and Stop target the returned run ID. After reopening, review the latest receipt on the routine. Manual refresh after completion can follow a newer trial. Cost comes from run usage. Missing or partial usage is rechecked twice, after 1.5 and another 4.5 seconds. Missing cost stays unknown and partial prices are marked.

If a running trial has no recorded outcome after both its execution deadline and routine claim have elapsed, the server returns `claimExpired: true`. Canvas stops automatic polling and reports an unknown outcome. Refresh to check for a late result before starting another paid trial. No automatic restart, cancellation or rewrite of the run log occurs. A run waiting for its owner remains active.

## Storage and rollout

| Request under `/scheduled-actions/{id}` | Server contract |
| --- | --- |
| GET `flow?revision=N` | Resolve the exact map. Only the current map may be initialized. A missing historical map returns 404. |
| PUT `flow` | Validate positions against both counters and member IDs. Only the layout revision advances. |
| PUT `flow/program` | Accept both counters and a complete permutation. Rebuild from the stored task. Check enabled state under lock. |
| POST `trials` | Accept an expected program revision and UUID idempotency key. Persist run, claim and receipt atomically. |
| GET `trials?runId=UUID` | Resolve that trial for this routine, or the latest when the ID is omitted. |
| POST `trials/stop` | Address a single owned preview. Never stop a subsequent run by mistake. |

A list edit without node IDs retains exact unambiguous matches. Ambiguous steps get new identities. Deleting a routine cascades to its bindings. Deploy all writers before depending on complete version history. Older server processes cannot create maps for intermediate edits. In a rollback hide the tab first, drain active previews and keep the additive tables. Rolling back the web client does not revoke access to an API route.

## Local acceptance

Use the repository development shell, the normal web dependencies and Playwright Chromium. Run the database suite against a disposable local PostgreSQL instance with the repository's SQLx migrations. Keep real credentials and model endpoints out of fixtures.

```sh
cargo test -p extension_packages --lib graph_studio
cargo test -p scheduled_action_core -p scheduled_action_inbound -p scheduled_action_outbound --lib

cd apps/web
bun run test src/extensions/rox.graph-studio/graph-studio.test.tsx src/features/routines
bun run type-check
bun run type-check:functional
bunx playwright test --config tests/functional/playwright.config.ts routine-flow.spec.ts
```

| Area | Acceptance condition |
| --- | --- |
| A01 · Graph Studio | Invalid graphs cannot simulate. Repair preserves valid edges and never binds an orphan to a newly assigned ID. |
| A02 · Projection | Reload keeps node IDs. A mismatched revision or step path cannot display another step's result. |
| A03 · Writes | Stale layout, order, guarded list edits and activation conflict without overwriting newer data. Pause remains available. |
| A04 · Owner UI | The owner can open a step from Canvas and inspect the correct run from History. Historical maps are read-only. |
| A05 · Editing | Dragging changes layout only. Reordering, Undo and Redo persist the full sequence while paused. |
| A06 · Trial | Check and Simulate never dispatch. Lost responses replay a single receipt. Stop targets that run. Missing prices and missing outcomes stay unknown. |

The two-tab Playwright case intercepts scheduler traffic and exercises the real editor and query cache. It cannot establish service authorization or worker behavior. For end-to-end acceptance, repeat with an isolated owner and a second account against the migrated service. Verify denied access, one execution for concurrent duplicate starts, drafts without delivery, stop by run ID and history after reopening. Use a test provider with controlled usage and no external delivery.
