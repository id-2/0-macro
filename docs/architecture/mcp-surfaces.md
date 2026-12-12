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

## ChatGPT MCP server (Worker)

ChatGPT's directory review requires each operation as its own tool, so this
server exposes the SDK as generated tools instead of code mode:

- `packages/sdk-mcp` reads the SDK's types and TSDoc hint tags (`@readonly`,
  `@write`, `@send`, `@destructive`) into one operation per public method, grouped per
  SDK entity and hint class, or one tool per operation (`TOOL_GROUPING`).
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
  requests a direct level. Omitting `accessLevel` revokes the direct grant.
  Inherited access can remain. The preview rejects `owner` and invalid
  shapes. Actual levels depend on the entity and the caller.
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

After a change, `--diff` compares a prior full report with the checkout by
name. It emits only changed rows, using a null before or after value for
additions or removals. Differences exit successfully. Malformed, scoped
or duplicate inputs fail. No workflow or runtime gate consumes the report.
