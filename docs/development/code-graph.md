# Code graph

`cargo x code-graph` builds one graph of the repository from committed files and
answers four questions: what a change reaches, which tests to run for it, where
open branches meet, and what a new extension permission opens. Every edge names
the file and line it comes from and how sure it is; what cannot be read is
listed, not hidden.

It is a reader. It runs no code of the repository, calls no service and opens no
database. `overlap` merges branches in git's object store; no branch or file
changes. Nothing may use the graph to grant access or to skip a required check.

## Questions

| Command | Answer |
| --- | --- |
| `cargo x code-graph impact` | Tests, routes, SDK methods, commands, effects and unknown areas a change reaches |
| `cargo x code-graph tests` | The tests to run, as commands, with the chain that led to each package and what may be missed |
| `cargo x code-graph overlap A B …` | Conflicts, shared functions, tables, migrations and permissions, and code of one branch that uses what another changes |
| `cargo x code-graph permissions` | New extension capabilities: what each opens, why it is asked for, which code uses it (`--locale ru` for Russian) |
| `cargo x code-graph explain NODE` | Every edge of one node; part of an id lists the matches |
| `cargo x code-graph path FROM TO` | The surest chain between two nodes |
| `cargo x code-graph recall` | Whether the graph finds the tests a finished change edited itself |
| `cargo x code-graph coverage` | What was read, how edges were found, what is not seen |
| `cargo x code-graph build --out DIR` | The whole graph as sorted JSON lines and a manifest |

A change is `--base` (default `origin/main`, from the merge base) to `--head`
(default `HEAD`). Uncommitted edits are not read. `--json` gives the same answer
as data. A question about a change takes about a minute and 2 GB of memory.

```
cargo x code-graph tests --base origin/main
cargo x code-graph overlap origin/feat/a origin/feat/b
cargo x code-graph permissions --base <commit>^ --head <commit>
```

## Nodes and edges

| Source | Gives |
| --- | --- |
| Rust and TypeScript syntax (tree-sitter) | functions, types, tests, calls, name uses, logs, SQL text, addresses |
| `Cargo.toml`, `package.json`, `tsconfig.json` | package dependencies, aliases, test scripts |
| `packages/sdk/specs/*.json`, `#[utoipa::path]` | routes, and the handler behind each |
| Migrations | tables and views, and the files that make or change them |
| `extensions/*/rox-extension.json`, `extensions/locales/` | extensions, contributions, capabilities, reasons |
| Notification, topic and agent tool registries | notifications, event topics, agent tools |
| `src/rules.toml` of the crate | effects no declaration names |

Each edge has an **origin**: `declared` (a manifest, specification or attribute
says so), `syntax` (read from code) or `rule` (matched by a pattern); and a
**confidence**: `resolved` (the names lead to exactly this target), `inferred`
(the only target that fits) or `ambiguous` (one of several, at most one is
right). A chain is as sure as its weakest edge, and the surest chain is shown.

## Effects

`sends_data`, `paid_llm`, `deletes` and `schema_change` are marked on the
function that causes them. Deletion and schema change come from SQL; the rest
come from rules, so they are `inferred`. The report keeps effects a change
**adds** apart from effects that existing code it reaches already had.

To teach the graph a new client, provider or queue, add a rule to
`tooling/xtask/crates/xtask_code_graph/src/rules.toml`.

## How far to trust the tests

- **Run these**: a chain of resolved or inferred edges leads from the test to
  the change, and the test's package depends on the changed package.
- **Maybe**: only an ambiguous chain does. Counted by package, not listed.
- **Remote**: the test reaches the change only through an HTTP request, so it
  runs against a fake server unless it is an end-to-end test.
- **Whole package**: a manifest, snapshot, fixture or unread file changed.
- **No package**: the root manifest, vendored or generated code changed. The
  graph cannot say what to run, so it names the file.

Read the **Unknown** sections of the same answer too. They list what the change
touches and the graph could not follow, such as a changed import, an unresolved
name, or a method with an everyday name (`get`, `remove`), whose callers are
found only where the receiver's type is written.

The answer errs towards more. A new interface text changes the message
catalogue, which every view reads through `t`, so it reaches most web tests.

The selection orders work before a push. It does not replace
`cargo x nextest-filter`, `vitest --changed` or PR CI, which select by package
and stay the ones that decide.

## How far to trust an overlap

Branches are compared on the graph of the base. A call that a branch adds has no
edge there, so it is matched by name and listed apart as "may use". A name that
more than four items share is left out, and an everyday name counts only with
its type (`NoteService::new`); the answer says how many calls that skips. A table that one branch alters is
reported against code of the other that reads it, whichever column changed.

## What it does not see

`coverage` prints the current list and counts. The main areas: calls observed in
a running system, GraphQL operations to resolvers, code that macros and derives
make, Rust and TypeScript types beyond written ones, routes and SQL put together
at run time, the page a browser test opens, and languages other than Rust and
TypeScript. An unknown area a change touches is printed in its report.

## Reproducing a graph

Facts of a file depend only on its path and content; there is no cache on disk
and no time in the output. The manifest holds the commit, the hash of the rules
and the hash of the graph, so two builds of one commit are equal byte for byte.
There is nothing to refresh: every question reads the revision it is asked about.

## Next to the SDK graph

`packages/sdk-mcp` has its own graph of the TypeScript SDK: operations, effects
and proposals, with the TypeScript compiler (`bun run graph`, `capabilities`,
`effects`; see [MCP surfaces](../architecture/mcp-surfaces.md)). That one is the
authority on SDK operations. This one covers the backend, the app, tests and
extensions, and joins the SDK only by the routes its methods request.
