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

## Give a worker the local map

With the SDK dependencies available, run this on a clean trusted checkout.
Build outside the repository once per Git tree and pass the absolute context
directory to the automation service when starting it.

```bash
store=$(mktemp -d)
just tooling/definition_index/prepare "$store" > "$store/report.json"
export ROX_DEFINITION_CONTEXT="$store/contexts"
echo 'Check RoutineBoard' | just tooling/definition_index/context "$store"
just tooling/definition_index/worker-check
```

When the Genome tooling is present, add `--genome` to prepare. This attaches
the reviewed contract nodes, for example `extension:rox.factory@0.1.0/board`.
The report gives the raw snapshot in `id` and the worker revision in
`contextRevision`. For history pass the previous raw ID to `--previous`.
Use `--bridges /absolute/path.json` to include reviewed transport edges.
Keep one source of trusted writes per store. A failed build leaves the
previous lookup table available. Missing files and parse errors stop publication.
Duplicate declarations remain excluded and appear in the report.

For automatic refresh, keep one trusted builder on a dedicated clean checkout.
Run `just tooling/definition_index/prepare "$store" --watch 60` there, adding
`--genome` if present. It writes a JSON line after each complete build and
polls the local Git tree every minute. It never fetches or switches branches.
Use the existing repository updater to advance the checkout. Each changed
tree triggers a full scan and links the last raw revision as its parent.
Monitor storage, as past revisions and lookup tables are retained. Restart
after changing tooling or external bridge files. Build errors stop the loop
except during local Git changes. This command installs no service.

With the environment variable set, both WorktreeWorker paths attach matching
metadata to newly dispatched tasks. The worker reads an immutable SQLite table
for the current Git tree. It needs Python and Git, no Bun or graph traversal.
The table contains identifiers and relationships without source bodies. Both
the graph and the table are private. Use only with workers allowed to see this
repository. The environment variable is removed from the external agent command.

Use an exact definition key in backticks, a tracked path, or a unique symbol
name (quote short plain names). The reader considers the first 12,000 characters
and at most 128 distinct tokens. It selects up to five roots and both incoming
and outgoing neighbors. Packets have at most 20 entries and 4,096 JSON bytes.
A row with `calls: 0` calls row zero, while `calledBy: 0` is called by row zero.
Each row records one relationship to a root, not the complete edge set.
Unmatched tasks, absent tables and dirty tracked files keep the original
prompt. Existing file snippets for whole-file edits remain in place.
The optional map adds context and does not guarantee lower token usage.

## Coverage

- TypeScript uses per-file compiler bindings, tracked tsconfig aliases,
  imported names, namespace calls, re-exports and JSX. Literal cases in
  supported test suites are read-only nodes keyed by ordinal within the file.
  Reordering cases may change those keys. This is not full project type checking.
- Rust uses lexical extraction, conventional crate module paths, grouped
  imports, aliases, selected method calls and static SQLx query file references.
  SQL indexes common DDL, conditional declarations in DO blocks, query files
  and candidate relation references. It does not replay migrations.
- Attributes, conditional compilation, nested declarations, module resolution,
  dynamic SQL, macro expansions and generated code can yield false or missing
  links. Duplicate keys are skipped and reported. Unresolved references appear
  in `boundaries`. Use partial traces for inspection and test selection.
  Never infer authorization or skip required checks from them.
