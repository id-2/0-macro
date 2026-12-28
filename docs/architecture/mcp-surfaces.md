# MCP surfaces

Macro serves two MCP servers. Both run the same SDK as the signed-in user and
share one OAuth broker; they differ in how the SDK is exposed.

```
                        ┌──────────── mcp_auth_proxy (in agent_harness_service, McpPublicUrl) ───────────┐
MCP client ──OAuth────▶ │ /register /authorize /token   resource=…/mcp → which server the token is for   │
                        └──────┬──────────────────────────────────────────────┬──────────────────────────┘
                   FusionAuth token                                   Macro API token (kid=macro,
                               │                                        bot + agent_via=<client name>)
                               ▼                                              ▼
        McpPublicUrl/mcp: public MCP                     McpChatgptServiceUrl/mcp: services/mcp_chatgpt_service
        code mode: ExecuteCode,                          SDK-generated tools (packages/sdk-mcp):
        DescribeCodeTools, ReadCodeDocs                  <entity>_read | _write | _delete, `op` union
                               │                                              │
                               └────────────── Macro service APIs ◀───────────┘
```

## Public MCP (harness)

`services/agent_harness_service/src/public_mcp*`. Code mode: programs run the
SDK in Deno. The harness looks up the access token's OAuth client and labels
writes "via <client>". Its protected-resource metadata advertises
`McpPublicUrl/mcp`; a token request without a `resource`, or with any value
other than the ChatGPT server's, gets the FusionAuth token as before.

It also serves the MCP Events extension (`io.modelcontextprotocol/events`):
an agent subscribes to the events Macro webhooks deliver, by event name or in
plain words compiled into an exact filter that the agent reads and confirms
before anything is delivered, by webhook or by a held `events/stream`
request. Subscriptions, matching and webhook delivery live in
`crates/integrations/webhook` (README's "MCP Events subscriptions"); the
harness compiles filters, seals signing secrets and runs streams
(`public_mcp/events/`). ChatGPT is not offered it.

## ChatGPT MCP server (Worker)

ChatGPT's directory review requires each operation as its own tool, so this
server exposes the SDK as generated tools instead of code mode:

- `packages/sdk-mcp` reads the SDK's types and TSDoc hint tags (`@readonly`,
  `@write`, `@send`, `@destructive`) into one operation per public method, grouped per
  SDK entity and hint class, or one tool per operation (`TOOL_GROUPING`). The
  same reader writes the SDK kind table agent permissions are keyed on
  (`packages/sdk-mcp/AGENTS.md`).
- The Worker is a resource server only. Its metadata names the broker; the
  broker answers `resource=<McpChatgptServiceUrl>/mcp` with a Macro API token
  minted for the Macro bot with `agent_via` set to the client's name, so
  Macro's APIs attribute writes without the harness in the path. The Worker
  passes the bearer unchanged to `new Macro({ token })`.
- Results are the SDK method's JSON-safe return value plus the entity's web
  URL; SDK errors become `invalid`, `not_found`, `forbidden`, `conflict` or
  `rate_limited` tool errors.

## Adding to either surface

Add an SDK method (`add-sdk-endpoint` skill) with its hint tag. Code mode picks
it up from the SDK docs; the Worker picks it up from the generator, and the
tool snapshots in `packages/sdk-mcp` show the change.

The catalog projects each operation into a shared input field list for both
MCP tool groupings and the runtime validator. Receiver references, optional
parameters, rest arrays, and the synthetic iterable limit use the same
field definitions. `maxItems` is optional, accepts integers from 1 to 200,
and defaults to 50 at execution; the input schema, description, validator,
and reserved parameter names derive from that declaration. This shares the
input contract, not execution or authorization logic.

## Capability index

From `packages/sdk-mcp`, run `bun run capabilities > /tmp/capabilities.json` for a
read-only report over the current checkout. Use
`bun run capabilities Document.content` to get one operation and the source
of the SDK helpers it reaches. Keep source-bearing reports local. Unknown
names fail. Normal generation and the published tool surface stay unchanged.

- `operations` connects each method to its grouped tool, differing hints,
  definition and statically reachable HTTP routes. Routes use service, verb
  and default path. The full report also includes `duplicateOperationIds`
  for OpenAPI operation IDs repeated within a single service.
  A client route absent from the specifications appears in `missingRoutes`.
- `definitions` uses snapshot-local file and offset keys relative to the SDK.
  SHA-256 covers declaration text including attached documentation. Identical
  text alone cannot identify a reusable compilation result.
- The graph follows resolved TypeScript calls, including calls inside inline
  callbacks and alternative branches. It does not evaluate arguments, lazy
  loaders, constructors, default parameters or dynamic dispatch. The
  `boundaries` list records calls outside the resolved graph, including
  standard library calls. An empty route list proves nothing about effects.
- The full report also includes `documentedHost`, which lists extension
  interface comments as documented capability requirements. Neither these
  declarations nor tool hints grant access. Check the actual broker and
  service before relying on a policy.

## Effect registry

From `packages/sdk-mcp`, inspect possible actions without invoking a tool,
loading credentials or changing the generated catalog.

```sh
bun run effects > /tmp/before.json
bun run effects --summary
bun run effects Document.delete
bun run effects Document.delete '{}'
bun run effects Document.delete '{"opts":{"permanent":true}}'
bun run effects Document.access.grant '{"accessLevel":"view"}'
bun run effects --diff /tmp/before.json
```

With a name alone, `operation.effects` includes every branch covered by
the rule. Passing a JSON object adds `selected`. Only supply the options
shown here. No identifiers or real request bodies are needed.

- For `Document.delete`, `{}` and `opts.permanent: false` select trash.
  Only `true` selects irreversible deletion. Both require owner access in
  the inspected handlers. Restore applies to soft deletion only.
- For the supported `*.access.grant` calls, `view`, `comment` or `edit`
  requests a direct level. Omitting `accessLevel` or passing `null` revokes
  the direct grant. Inherited access can remain. The preview rejects `owner`
  and invalid shapes. Actual levels depend on the entity and the caller.
- For `Document.content`, only a null text response triggers export and
  download via a signed URL. Options cannot select a response-dependent
  branch. `routeKeys` always covers the static graph across branches.

The full report lists every SDK operation. A `mapped` entry describes
reviewed possibilities, with selected document access requirements recorded
by hand. An `unmapped` entry has no rule. A `stale` entry has a changed
fingerprint or a route missing from the specifications. Both return
`effects: null`. Neither this report nor the SDK hint authorizes an action.

For a stale entry, inspect the scoped capability index and server handlers
before editing `scripts/effects.ts`. The fingerprint covers resolved SDK
declaration text (including comments), call edges, file names, boundary
names, client route keys and method hints. Offsets are excluded. Changes
outside this graph, including server-only changes and imported types, can
escape detection. Recheck document access against the document router and
storage service when those handlers change.

The separate `host` list compares extension documentation with the literal
`DATA_CAPABILITIES` tables in the web broker and test host. Differences
need inspection. For example, the session fork handler checks both reading
the source and starting a session. The tables list only the latter.
The task link test host accepts either `sessions.link` or `tasks.write`,
while the web broker checks `tasks.write`. Table comparison alone cannot
establish effective permissions.

### Effect descriptor ownership and coverage

| Surface | Authoritative source | What it describes |
| --- | --- | --- |
| Entity mutations | [Rust mutation traits](../../crates/entities/entity_mutation/core/src/capability.rs) and their domain implementations | Required access receipts and ordered consequences returned by an actual mutation. |
| Extension permissions | [Manifest capability vocabulary](../../crates/extensions/extension_manifest/src/capability.rs) and runtime host checks | Requested capabilities and the checks enforced by the host. A capability is not an exhaustive effect list. |
| SDK operations | SDK declarations and reviewed rules in `packages/sdk-mcp/scripts/effects.ts` | Possible effects, with fingerprint-based freshness for the inspected graph. |
| Extension host declarations | `HostData` docs and the web/test `DATA_CAPABILITIES` tables | Static declaration agreement, not runtime behavior. |

`--summary` projects the same complete registry into counts without exposing
operation names. SDK operations are partitioned into `mapped`, `unmapped`
and `stale`. Host methods are partitioned into `missing` (at least one of
the docs, broker or test declaration is absent), `different` (all three
exist but disagree, including compound requirements), and `matching`
(all three declarations agree). Missing takes precedence over disagreement.
Each partition sums to its own total. A matching host declaration is not a
verified effect rule or proof of authorization. Rust mutation outcomes are
not included in these counts; they need their own evidence. The summary is
not a full snapshot and cannot be used as a `--diff` baseline.

After a change, `--diff` compares a prior full report with the checkout by
name. It emits only changed rows, using a null before or after value for
additions or removals. Differences exit successfully. Malformed, scoped
or duplicate inputs fail. No workflow or runtime gate consumes the report.

## Review proposals

Run `bun run proposals` in `packages/sdk-mcp` for a JSON review queue.
Add a name such as `Document.delete` to inspect one method. The command
does not invoke tools or edit the registry.

- Follow the TypeScript call graph to generated client calls. Record
  direct enclosing conditions (if, ternary and short-circuit), source
  locations, SDK hints and activity verbs, and OpenAPI operation IDs.
  Early returns, calling contexts and dynamic dispatch can hide branches.
- Attach Rust source when the service, literal Utoipa method and path,
  and operation ID agree in the listed source roots. Ambiguous matches
  are skipped. The scanner reads common signatures without macro expansion.
  Empty access means unknown. Check routing, middleware and handler bodies.
- Preserve reviewed and stale entries. A response-shape discrepancy sends
  an existing mapping back to the review queue. Update the registry entry
  separately after inspecting the handler. Propose a service and activity
  only for a single compatible route without known ambiguity. Common
  library calls are treated heuristically. Inspect all boundaries. Rust
  evidence and analogues in `reuse` help review and cannot grant access.
- Group proposals by SDK fingerprint. Inspect the receiver, the inputs
  and the server for each name. Add explicit names in `scripts/effects.ts`
  and the corresponding typed decisions in `src/policy.ts`. Regenerate and
  compare the full effects report. For example, the shared permission
  lookup reports the caller's access. It never changes another grant.

## Shadow policy

The SDK tool generator checks reviewed effects against the current SDK
graph and embeds compact labels in the generated catalog. It reads SDK
specifications at build time. The Worker needs neither source files nor
a compiler to make a prediction. Neither tool listing exposes the labels.

From `packages/sdk-mcp`, these commands evaluate the policy offline.
They never invoke SDK methods or require access tokens.

```sh
bun run policy
bun run policy --summary
bun run policy Document.delete
bun run policy Document.delete '{}'
bun run policy Document.delete '{"opts":{"permanent":true}}'
bun run policy Document.access.grant '{"accessLevel":"view"}'
```

The first command lists predictions by operation, with no call arguments.
`--summary` prints only counts: operations by registry status (`mapped`,
`unmapped`, `stale`), by decision (`allow`, `confirm`, `deny`) and by
reason. Run it before switching a Worker environment to `enforce`; the
`unmapped` reason counts operations that would be denied for having no
rule.
A name alone covers all reviewed branches. An options object selects a
branch using the same strict option shapes as the effect registry. For
deletion, `{}` selects trash and `permanent: true` selects purge. Omit
identifiers and request bodies. An unsupported option on a mapped branch
fails the preview.

The initial policy in `packages/sdk-mcp/src/policy.ts` makes the following
hypothetical decisions. It has no information about the caller's rights.

| Decision | Rule |
| --- | --- |
| `allow` | Every possible effect is on the allow list, including soft deletion, restoration and reading direct grants. |
| `confirm` | At least one reviewed effect needs confirmation, including permanent deletion, sharing, sending and downloading. |
| `deny` | The operation has no rule, its review is stale or the input has no supported branch. |

For `Document.content`, a download depends on the server response. The
policy keeps both possibilities and reports `confirm` with reason
`conditional` before the response arrives. This does not prove a download
occurred. Static operation counts say nothing about call frequency.

### Worker profiles

`EFFECT_POLICY_MODE` defaults to `off`; the dev Worker runs `shadow` and prod
`off` (`services/mcp_chatgpt_service/wrangler.jsonc`). For local observation
use `--var EFFECT_POLICY_MODE:shadow` on the Worker development command.
Shadow mode runs the normal call even if the prediction is deny. It
never asks for approval. In both tool groupings the SDK checks validated
inputs before constructing handles. An observer receives a separate copy.

Set the **secret** `EFFECT_POLICY_PROFILES` to a JSON array. This example
is a template. Replace the placeholder locally, never commit a value.

```json
[{
  "bearerHash": "<base64 of SHA-256 of the exact UTF-8 bearer without its prefix>",
  "operations": ["Document.permission", "Document.delete"],
  "effects": ["access.readPermission", "document.trash"]
}]
```

With this profile, a matching caller can check permission and move a
document to trash subject to server checks. Purge is denied. Omit
`effects` to apply only the operation list and reviewed decisions. Empty
lists grant nothing. Bearer rotation requires a new hash. Shared credentials
share a profile. Assign separate credentials to independently scoped agents.

- `shadow` without profiles evaluates the registry alone. With profiles
  it also predicts profile denials.
- `enforce` requires a nonempty profile array. Invalid profiles and duplicate
  digests fail configuration. Missing profiles, unlisted methods, unreviewed
  and stale rules, unsupported confirmations and the separate `people_read`
  tool are blocked. Discovery still lists the same tools. A trusted caller
  of `runOperation` can also supply a `PolicyControl` directly.
- Inspect `mcp.policy.mode`, `version`, `decision`, `reason`, `profiles`
  and `effects`
  under `mcp.policy` on sampled `mcp_chatgpt.tool_call` spans. Compare with
  `mcp.operation` and `mcp.outcome`. Policy fields omit arguments, identities
  and results. Child spans named `mcp_chatgpt.approval` record the phase
  and outcome without including service errors or receipt data. A shadow
  denial can coincide with service success.
- The restrictions apply at this Worker and SDK entry point. Direct API
  callers still need server-side enforcement. A policy allow does not
  establish server permissions.

### Shadow measurement and rollout

Each tool call in `shadow` exports one span with the decision, the outcome
and `mcp.policy.profiles`: `none`, or a 12-character digest naming the
profile revision (approval keys excluded). In Datadog, this query selects
one environment's shadow calls (`env` is the Worker's `ENVIRONMENT`,
`development` or `production`):

```text
service:mcp-chatgpt-worker env:development resource_name:mcp_chatgpt.tool_call @mcp.policy.mode:shadow
```

Group it by `@mcp.policy.decision`, `@mcp.outcome` and `@mcp.operation` for
decision × outcome counts. Setup tools and `people_read` have no
`mcp.operation`; group them by `@mcp.tool`.

`bun run shadow-report <dev|prod> [--since <ISO>] [--until <ISO>]` in
`services/mcp_chatgpt_service` runs the query over the last 14 days by
default and prints JSON: counts by decision and outcome, and per operation
the calls, calls that would otherwise succeed and false blocks. It needs
`DD_API_KEY` and `DD_APP_KEY`, and fails on a search page that is not
complete. A false block is a shadow `deny` or `confirm` on a call whose
`mcp.outcome` is `ok` or missing: enforce would have refused a call that
succeeded. The rate is over calls with `ok`, plus blocked calls without an
outcome. A call without an outcome is `unmeasured`: it counts toward
neither the call minimum nor the window. The report holds operation names
and counts only.

An environment may switch to `enforce` only when its report meets the gate
(`gate.met`, exit status 0): at most 1% false blocks, at least 7 days
between the first and last measured call, at least 500 measured calls,
the last call less than a day old, and every call decided by the profiles
enforce will use. Pass that `EFFECT_POLICY_PROFILES` value in the
report's environment; the report prints only its digest (`revision`).
A matched span that cannot be read as a shadow call, such as one with an
outcome the Worker never writes, fails the gate.
Without profiles, shadow cannot predict profile denials; after a profile
change, or a deploy that changes the effect rules
(`packages/sdk-mcp/src/policy.ts`, the effect registry), start a new window
with `--since`. Below 500 calls, extend the window. Enforce then changes
only `EFFECT_POLICY_MODE` and keeps the measured profiles and rules. Record
the report on the change that enables enforce.

The report is evidence for review, not proof:

- Span search returns indexed spans only. Datadog's default retention keeps
  a sample, so index every span of this query with a retention filter (see
  `infra/stacks/monitoring/monitors/agent-model-call-traces.ts`) before the
  window starts, and compare the count with the Worker's request count.
  A request whose incoming trace context is unsampled exports no span.
- Spans reach Datadog through the public OTLP route of the analytics proxy,
  which does not authenticate the sender.
- Setup tools record `allow` when the caller's profile lists them, as
  enforce runs them; `people_read` always records `deny`.

1. dev `shadow` with the profiles planned for enforce, measure, then dev
   `enforce`. Check that an unlisted method is blocked and a purge needs
   one-use confirmation.
2. prod `shadow` with its profiles, measure, then prod `enforce`.

Each step is a separate change to `EFFECT_POLICY_MODE`. Setting `off`
restores the previous behaviour: no decision is computed or recorded.

### One-use confirmation

For an agent with a dedicated API key, the host can also allow
`document.purge` and configure `approval` on its profile. Supply `channel`
as a UUID and `key` as base64 of at least 32 independent random bytes.
Use a channel appropriate for displaying the document UUID. The responsible
human must be reachable there. Only enable this for clients that retain MCP
metadata. Do not supply signing keys or approval receipts as model inputs.

1. A permanent `Document.delete` with an exact document UUID asks the
   approval service for a card. The call returns a forbidden result with
   `_meta["rox/approval"]` and a `confirmation_required` trace outcome.
   No deletion runs. Repeating the original request can reuse an open card.
2. After approval, the client retries the same call with the receipt at
   `params._meta["rox/approval"]`. The Worker verifies an HMAC binding the
   request ID, deployment, bearer digest, profile permissions, channel,
   reviewed implementation and target. A bare request ID is insufficient.
3. The service checks the agent, danger, expiry and status and atomically
   spends the approval before dispatch. Only one concurrent retry can win.
   A failed deletion still consumes the approval. Other confirmation paths
   remain blocked until they have a reviewed question and input binding.

### Extension profiles

Pass a trusted `packagePolicy` resolver to `ExtensionHostProvider` or
`createExtensionHost`. It receives `{ profileId, packageId, installId }`
and returns the current set of permitted rights on each check. Bind a
stable resolver to a live policy source when creating the host. Missing
entries and resolver failures deny calls. Omitting the resolver preserves
the current host behavior. With a policy, reinstalling even the same
version tears down the old activation before using the new install ID.

The profile can only narrow existing declarations and grants. With a
profile, session fork needs start and read, task linking needs both
`tasks.write` and `sessions.link`, and opening beside needs `ui.split`.
Local rights `storage.read`, `storage.write` and `settings.write` are
separate from manifest capabilities. This covers broker calls and card
answers. It provides neither sandboxing nor server-side authorization.

### Generate a permission profile

From `packages/sdk-mcp`, select exact SDK operations and extension
`Host.data` methods in one local request. Either list can be omitted.

```sh
bun run profile '{"sdk":[{"name":"Document.permission"},{"name":"Document.delete","options":{}}],"host":["sessions.fork","sessions.setTask"]}'
```

The output is a review candidate. It never installs a profile.

- `worker` contains the names and effects for a trusted Worker profile.
  This example permits the trash branch only. Supply the bearer hash
  separately in private host configuration. Avoid putting identifiers,
  bodies, bearer values or keys on the command line. Permanent deletion
  sets `requiresApproval` and still requires a configured approval service.
  Unknown, stale and ambiguous requests and unsupported confirmations fail
  the whole command. Recheck the evidence after SDK or server changes.
- `extension` contains the requested methods and the union of required
  capabilities. The command reads the documented requirements and both
  dispatch tables. It accounts for the extra checks on fork and setTask
  and stops on unrecognized differences. It only covers `Host.data`.
- In this example, four capabilities would cover eight other data
  methods including `tasks.update`. These appear in `additionalMethods`
  for review. To restrict access to the two requested methods, return
  the reviewed `extension` object from the trusted `packagePolicy` lookup
  for that installation. Returning a set of capabilities alone retains
  the broader legacy behavior. The object checks method and rights from
  one lookup. Method profiles deny standalone card answers, local
  storage, settings and UI splits. The manifest, installation grants and server checks
  still apply. Neither SDK effects nor extension rights authorize an
  OpenAPI adapter.

## Definition store

Run the following from `packages/sdk-mcp`. The store includes source code,
comments, tests and generated JavaScript. Use a private directory outside
the checkout. Share it only between trusted processes on a filesystem
that supports atomic hard links. No command uploads or runs stored code.

```sh
store=$(mktemp -d)
rev=$(bun run graph snapshot "$store" | jq -r .id)
bun run graph get "$store" "$rev" Document.delete
bun run graph history "$store" "$rev" Document.delete
bun run graph stats "$store" "$rev"
bun run graph check "$store" "$rev" Document.delete
bun run graph build "$store"
bun run graph verify "$store" "$rev"
bun run graph test "$store" "$rev" Document.content
```

A snapshot stores two maps. A public operation points to a stable lexical
name (file, enclosing declarations and function). Each lexical name points
to a SHA-256 object with source, form, direct edges, routes and unresolved
calls. Independent line shifts leave names intact. Source edits including
comments change the hash. Ambiguous labels abort indexing. Shared helpers
and cycles appear once in a slice. A shared helper edit changes the helper
object. Use `diff` to detect indirect effects on unchanged callers.

`get` returns that slice, the parent history and SDK test files with a
statically resolved direct call to any included definition. A helper test
can appear even when no test exercises the root. Only SDK `src` and
`tests` files ending in `.test.ts` are indexed. Mocks, dynamic calls,
imports, types and fixtures may be missing. A slice is context for an
agent. Build and execute tests in a complete checkout.

### Changes and checks

Use `bun run graph snapshot "$store" "$rev"` after a change. Save the
returned ID as the next revision. Repeating a snapshot with an identical
parent reuses that revision. Two worktrees can start at the same revision.

```sh
bun run graph diff "$store" "$rev" "$left"
bun run graph stats "$store" "$left" "$rev"
bun run graph merge "$store" "$rev" "$left" "$right"
```

Supply a common ancestor as the first revision for merging. The command
merges operations and definitions by key. Independent changes and identical
edits are accepted. Divergence, edit versus deletion and dangling targets
produce conflicts and a nonzero exit. The result is a two-parent snapshot.
No Git files are rewritten. Even a conflict-free graph can have incompatible
types and behavior. Check coordinated changes in the actual source tree.

| Command | Scope |
| --- | --- |
| `stats` | Measure definition-object references, distinct objects, and UTF-8 payload bytes for a revision. With an optional previous revision, measure shared and exclusive objects by content hash. No source, operation names, or new object records are emitted. |
| `diff` | Traverse reverse references in both versions, including cycles. List affected operation names, including aliases whose targets changed. |
| `verify` | Snapshot the current checkout relative to the supplied revision and run TypeScript semantic diagnostics on files containing affected definitions, callers and linked tests. Exit nonzero on diagnostics. |
| `check` | Check isolated snippet syntax, optionally just a named closure. Methods and expressions get temporary wrappers. This never resolves imported types. |
| `build` | Read inputs from the SDK's `tsconfig.build.json`, including generated modules and its exclusions. Skip test and declaration files, then transpile in isolated ES2022 mode. Return module names, output sizes and cache keys. No linking or packaging. |

### Trace API and SDK impact

```sh
bun run graph trace "$store" "$rev" route 'storage GET /documents/{document_id}/text-content'
bun run graph trace "$store" "$rev" operation Document.content
```

The `trace` query starts at an exact stored route key (service, HTTP verb,
path), a public operation name, or a lexical `definition` label. It follows
reverse resolved call edges to SDK callers and linked test files. Each
operation and test includes one shortest chain from its root to a matched
definition, with deterministic tie breaking. Aliases and cycles are handled;
identical routes in different definitions are separate matches. Boundary
labels identify affected definitions with recorded calls outside the graph.

The report is read-only and contains labels, not stored source or argument
values. `not-indexed` exits nonzero and does not mean a route or operation
has no callers. A `matched` report is also partial: linked tests are
candidates, not proof of coverage or a complete test selection. This is the
stored SDK-to-API relationship, not a Rust backend or extension dependency
graph. Server-only changes, types, dynamic calls and unindexed test suites
can be missed. Do not skip full checks on the basis of this report.

Snapshot collection still constructs the compiler program. Changes outside
resolved function calls can escape impact analysis. Keep the full project
type checks and tests. The isolated emit cache uses the compiler version,
options, filename and source bytes. Every hit checks the stored output
checksum. Integrity hashes detect damage but cannot authenticate writers.
Concurrent first misses may compute the same output before publication.
Store retention and access controls belong to the host.

The `stats` byte totals are definition payload bytes, not filesystem
allocation, cache size, or overhead of revision records. `referenceBytes`
counts each lexical definition reference; `uniqueBytes` counts its content
hash only once. `onlyCurrent` and `onlyPrevious` are relative to the chosen
snapshots; they do not imply new writes or deletions in the backing store.
The report verifies each referenced definition object before counting it.

### Compare measured implementations

Run `graph test` in each **trusted checkout**, with the corresponding
snapshot ID. This explicitly runs Bun tests from the local checkout.
Inspect the tests and their environment before running. The command
re-indexes the SDK, rejects a mismatched graph or changed test source
and records a successful run only when each selected file reports tests
without failures, skips or pending cases. Keep the checkout stable during
the run. The graph identifies the resolved function closure. Changes to
module constants, imported types, toolchain configuration or external
services can escape detection. Use a fresh store across environment
changes. A success record is historical evidence and can outlive a
subsequent failure.

Give `bun run graph rank "$store" costs.json` measurements from the same
trusted workload and environment. For example, replace both placeholders
in this illustrative file with actual snapshot IDs.

```json
{
  "operation": "Document.content",
  "workload": "fixed input, same machine and runtime, mocked transport",
  "unit": "microseconds per call",
  "cases": [
    {"revision": "<first>", "samples": [23, 25, 20]},
    {"revision": "<second>", "samples": [22, 21, 24]}
  ]
}
```

Ranking requires distinct implementations, matching linked test sources,
a direct test link and a local success record for each revision. Lower
median cost ranks first. The caller supplies the samples. The command
cannot verify workload equivalence or statistical significance, prove
coverage, or deploy a winner. Test duration is excluded.

## OpenAPI adapters

```sh
bun run adapters --summary
bun run adapters --summary storage=../sdk/specs/storage.json
bun run adapters notes=/path/to/notes.openapi.json
bun run adapters --benchmark
bun run integrations
```

The default input is the SDK's service list. Each explicit input is a
trusted service name and local OpenAPI 3.0 or 3.1 JSON file. The generator
emits descriptors and rejected routes with reasons. The benchmark generates
1,000 synthetic services with 50 simple GET methods apiece. It measures
local generation only. It does not contact providers.

- Supported inputs include required path parameters, scalar query fields,
  repeated query values and closed JSON request objects with nested arrays.
  Local component references may follow aliases. JSON bodies also support
  `oneOf`, `anyOf`, object and scalar `allOf`, primitive enums and OpenAPI 3.1
  `const`. Unconstrained properties, including schemas with only annotations,
  accept any JSON value. OpenAPI 3.0 uses `nullable`; 3.1 uses `null` types or
  unions. Constraint siblings of a 3.1 schema reference retain the target's checks.
  Unknown keywords and unsupported dialect combinations reject that route.
  Traversal is limited to 512 source nodes and depth 16; composition has
  additional limits of 64 alternatives, 2,048 expansions and 4,096 output
  values per schema. Unhandled formats, headers, credential fields,
  recursive references, typed maps, `uniqueItems`, patterns, free-form objects and uploads can
  require a custom adapter. The planner checks string lengths in Unicode
  code points and rejects path arguments that match a more specific route,
  even if that sibling has no generated adapter.
- `integrations` joins the route plans and rejections to SDK operations by
  service, HTTP verb and path. A single route can serve many operations.
  The digest pins the complete generated descriptor, including input
  schema and reserved path combinations. Capture it during review.
  Never populate the trusted pin set
  automatically from the latest generated catalog.
- `adapterTools(adapters, pins)` in `scripts/adapter-tools.ts` provides
  `list()` for MCP-compatible tool descriptions and `plan(name, input)`
  for validated relative requests. Revoked pins disappear on the next
  lookup. Recreate the host after adding pins. Names alone grant nothing.
  The planner never selects a host, consumes credentials or sends traffic.
  The trusted host must authorize each plan, supply transport and validate
  provider responses. No generated adapter is registered in the Worker.

Composition preserves two checks: the source contract and the closed input
boundary. An `allOf` may combine named fields from open objects, but it cannot
extend a source object that explicitly forbids additional properties. A
`oneOf` counts matches against the original branches before applying closure.
For example, `oneOf(integer, number)` rejects `2` because both branches match,
while accepting `2.5`. Closing branches first could incorrectly turn an
ambiguous object into a valid one. The planner validates each conjunction
independently and forwards the validated payload without filling defaults.
The runtime's string-format checks can be stricter than the specification.
Formatted `oneOf` branches must be provably disjoint by JSON kind or a required
literal discriminator; unresolved overlaps reject the route as
`unsupported-formatted-union`. This also applies to formats nested in fields.

An input-schema change changes the descriptor digest even when the tool name
stays the same. Existing pins do not authorize the changed descriptor or newly
generated routes. Review them before adding their digests to host configuration.

For example, a reviewed `GET /notes/{id}` with an optional integer
`limit` accepts `{"path":{"id":"a b"},"query":{"limit":3}}` and plans
`/notes/a%20b?limit=3`. The model cannot substitute a host or headers.

### Read review limits

Read hints can still expose sensitive data. Pending prompts, contact lists,
phone numbers, historical values, invitations, read receipts, attachment
links and routine history require confirmation in the registry. The Worker
keeps those paths closed without dedicated confirmation support.
`Document.shortId` stays unreviewed because the API declares a string and
the handler returns a JSON object. The `response-shape` signal only compares
simple literal declarations and named JSON return types. Custom serialization
can make this inconclusive. `documents.byTeamSlug` validates the nested
document identifier at runtime despite a generic generated response type.
