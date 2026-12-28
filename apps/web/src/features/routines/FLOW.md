# Routine canvas

Open an owned routine and select **Canvas**, or choose **Show on canvas** from a run with a recorded revision. The list still owns step contents, trigger and permissions. The canvas loads only on selection. It requires the two scheduled-action migrations and matching service routes. Deploy the database changes before the service, then release the web client. The product flag is `enable-routine-flow`. Build with `VITE_ENABLE_ROUTINE_FLOW=false` to hide the tab while keeping the list and history.

## Editing

- Drag a card to move it. Moving changes only the layout. Arrow keys select, Shift + arrows move, and Alt + up/down changes the order. The inspector returns focus to the corresponding root step.
- Pause before changing order. Connect an output to another card's input to move the latter after the former. Each change, including Undo or Redo, persists a permutation of the original IDs. Review the order before and after in the expandable summary. There is one linear chain, with no branch, extra edge or loop representation.
- A failed save locks editing until refresh. Compare both revision pairs, reload and reapply deliberately. A missing response can also mean the server committed the write. Avoid repeating it blindly.
- An old run opens read-only. Earlier revisions without stored maps remain in History. Missing paths, nested steps and unsupported revisions stay unmapped. The board has no fallback pairing by label or array offset.

## Execution

**Check** reads the latest binding and verifies identity, kinds and both revision counters. **Simulate** previews the order locally. Neither calls tools, tests prompt semantics or creates a run. On saving a new order the service checks the stored program via the existing validation path, including code dependencies. Dynamic references and instructions in prose are outside static validation.

**Trial** requests a real dry run for one supported personal bot step. It can use model credits and perform reads. The server uses the existing draft policy and grants no activation consent. Code, child processes and multi-step programs cannot start from this control. External sends require a separate workflow. A failed response can be retried with the same request key while this panel remains open. Polling and Stop target the returned run ID. After reopening, review the latest receipt on the routine. Cost comes from run usage. Missing cost stays unknown and partial prices are marked.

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
