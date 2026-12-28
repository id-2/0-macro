# Repository definition index

Use the SDK graph store to find code, inspect changes across snapshots and
preview a replacement from the current working tree. All commands are local.
The store contains **source code**, including any uncommitted changes to
tracked files. Keep it private, outside the checkout, with trusted writers.
The CLI accepts an existing directory with no group or other permissions.

## Inspect a checkout

Run from the repository root with the SDK MCP workspace dependencies installed.
The shell example uses Bash, Bun, Git, just, jq and a `diff` supporting `-u -L`.
Verification also needs Python 3.

```bash
just -f tooling/definition_index/justfile verify
store=$(mktemp -d)
rox_index() { just -f tooling/definition_index/justfile index "$1" "$store" "${@:2}"; }
rox_index snapshot > "$store/before.json"
cat "$store/before.json"
before=$(jq -r .id "$store/before.json")
rox_index find "$before" 'function:RoutineBoard'
key='apps/web/src/features/routines/flow/routine-board.tsx#function:RoutineBoard'
rox_index show "$before" "$key" > "$store/item.json"
rox_index slice "$before" "$key" > "$store/context.json"
rox_index trace "$before" 'crates/rox_db/rox_db_client/migrations/20261228010653_scheduled_action_flow.sql#table:scheduled_action_flow'
```

Use `slice` to retrieve just the selected root and its reachable dependencies.
Both `slice` and `history` accept local keys or SDK operation names.
Inspect `issues`, `withoutDefinitions` and `unresolved` before interpreting a
trace. It walks from a dependency back to possible callers, including tests.
Every local definition is also an operation root, so chains can end at a helper.
Use `snapshot --path apps/web/` for a tracked path prefix. Keep the same scope
and options when comparing snapshots. Keep the reports alongside the store
since the graph records definitions and edges, while the reports record scan
issues and file counts.

## Preview a change

```bash
jq -r .source "$store/item.json" > "$store/replacement"
# Edit only the extracted declaration in $store/replacement.
expected=$(jq -r .hash "$store/item.json")
rox_index patch "$before" "$key" "$expected" < "$store/replacement" > "$store/review.patch"
git apply --check "$store/review.patch"
```

The CLI checks the supplied object hash and current source, re-extracts the
proposed declaration under the same key and checks the unified diff using
Git. It never applies the patch. Only tracked regular Rust and TypeScript
sources with simple paths outside migrations qualify. SQL is read-only.
Review the patch, run the relevant compiler and tests and use normal code
review. The span check cannot prove that the surrounding program is valid.

After an approved change lands in the working tree, record a child snapshot.

```bash
rox_index snapshot --previous "$before" > "$store/after.json"
after=$(jq -r .id "$store/after.json")
rox_index diff "$before" "$after"
rox_index history "$after" "$key"
```

Keys use path, kind and name. Moving lines preserves identity. Renaming or
moving a declaration to another file appears as removal and addition. The
object hash includes the extracted source, calls and boundaries. An unchanged
graph reuses its parent revision. A new scan reads the files again.

## Join client and server

Pass `--sdk REV` to snapshot with a revision from the SDK graph in the same
store. It supplies operations for direct `sdk.Document.content()` style calls
and replaces scanning `packages/sdk/`. To connect a client to a server handler
across a transport, verify the contract and supply `--bridges /absolute/file.json`.
Use each endpoint's `sourceHash` from `show`. For example, the disposable
verification fixture constructs this mapping with real hashes.

```json
[
  {
    "from": "amount.ts#function:value",
    "to": "read.rs#fn:impl Local::load",
    "fromHash": "<caller sourceHash>",
    "toHash": "<handler sourceHash>"
  }
]
```

Declared edges are marked in `boundaries`. Missing, duplicate or stale endpoints
fail the snapshot. Source hashes cover only extracted text. Recheck the contract
if routing, attributes or configuration change elsewhere.

## Coverage

- The TypeScript parser identifies named top-level functions, arrow and function
  bindings, class methods, named and default relative imports and JSX tags.
- Rust and SQL use lexical extraction. Rust identifies function bodies, local
  calls and candidate SQL references in strings. SQL indexes common `CREATE`
  statements and relation references. It does not replay migrations.
- Attributes, shadowing, nested declarations, module resolution, macros, member
  calls, dynamic SQL, aliases and generated code can yield false or missing
  links. Duplicate keys are skipped and reported. Unresolved references appear
  in `boundaries`. All traces are partial. Use them to guide inspection and
  test selection. Never infer authorization or skip required checks from them.
