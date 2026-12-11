---
name: feature-flags
description: Add, read, or remove a feature flag in the web app (`defineFlag`, PostHog, `ENABLE_*` env flags, `useFeatureFlag`, `isFeatureEnabled`, `ShowFeatureFlag`) or the Rust backend (`crates/platform/config/feature_flags`). Use when gating, rolling out, or killing a feature, or when asked to "flag it".
---

# Feature flags

Web registry: `apps/web/src/lib/core/constant/featureFlags.ts`. Backend: see
section 5. A flag is never an authorization check.

## 1. Remote or env-only?

| | Remote | Env-only |
|---|---|---|
| Can be switched off without a deploy | yes, by a PostHog answer of `false` for the key it reads | no |
| Discriminator | `key` present | no `key` |
| `env` | optional local override | optional override |
| `default` | omit so PostHog stays in control | omit, or `true` |
| Readers | `useFeatureFlag`, `ShowFeatureFlag`, `isFeatureEnabled` | `isFeatureEnabled` only |

Most product capabilities are **remote**, so PostHog can switch one off. Use
**env-only** when there is no PostHog flag and never will be (compile-time /
local switch).

Ask before assuming. If the user said "flag it" and did not mention PostHog,
prefer remote and confirm.

## 1a. Product capability or switch?

Every flag is one of two things, and the registry type makes you choose:

- **Product capability** (no `kind`): on for everyone by default, in every
  build. An env-only one resolves to `true`. A remote one reads `<key>-v2`,
  not `key` (`remoteReadKey` derives it; section 2), and is on unless PostHog
  answers `false` for that key. No PostHog project in the build, an
  unreachable PostHog, an unknown key, and flags still loading all count as no
  answer, and the capability stays on.
- **Switch** (`kind` set): off by default. Say what it switches in a comment
  above it; the registry test fails without one.

| `kind` | Use for |
|---|---|
| `variant` | An alternative UI or behaviour. The default one is a finished UI and stays in place |
| `transport` | An engine, protocol, sync format or provider choice that needs its other side live |
| `stop` | An emergency stop (`disable-*`): on means the capability is disabled |
| `diagnostic` | Developer diagnostics |
| `blocked` | A product capability held back by a named obstacle (state it in the comment) |

Do not use a switch to keep an unfinished capability dark "for now": finish
it, or mark it `blocked` with the obstacle. A capability is also `blocked`
when turning its flag on gives users nothing: its only reader is a staff or
debug control, or the backend keeps its side off (section 4).

`bun run flags:ledger` from `apps/web` prints every flag's class, and
`--base <ref>` shows what a branch turned on. Each row shows the key the flag
reads and the old key nothing reads any more (`archivable`). It exits 1 on a
product capability that is off, a remote product capability with a `default`
or one that reads a key PostHog held before the `-v2` rule
(`KEYS_AT_V2_BASE`, or a key of the `--base` registry), a switch without a
comment, and a flag no app source reads.
`scripts/feature-flag-ledger.test.ts` lists every switch by name, so adding
one is a reviewed decision.

## 2. Define it

Add one `defineFlag` next to its neighbors. Do not add `ENABLE_*_FLAG` /
`_OVERRIDE` / `ENABLE_*()` triples or a raw PostHog string at the call site.

- `key` (remote): kebab-case, named after the question (`enable-foo`,
  `disable-browser-turso-cache`). Export the object in matching camelCase
  (`enableFoo`). A product capability reads `<key>-v2` (`enable-foo-v2`),
  also when `key` already ends in a version (`enable-foo-v1` reads
  `enable-foo-v1-v2`); a switch reads `key` itself. The old keys may hold a
  partial rollout, which answers `false` to everyone outside it, and an
  explicit `false` wins over the fallback. No project defines a `-v2` key, so
  the capability is on; to switch it off, create `<key>-v2` and serve
  `false`. Write the stem in `key`, never `-v2` by hand: the registry derives
  it, and the ledger fails a product capability that reads an old key.
- `env`: the name after `VITE_`, e.g. `'ENABLE_FOO'` → `VITE_ENABLE_FOO`.
- `kind`: omit for a product capability; set it for a switch (section 1a).
- `default`: omit it on a product capability. On a remote flag any boolean
  `default` is a real override and **skips PostHog**, so `default: true` gives
  up the remote off switch. A switch may set one to be on somewhere:
  `DEV_MODE_ENV` (env-only) or `DEV_MODE_ENV || undefined` (remote) for dev,
  `LOCAL_ONLY || undefined` for local only (the Vite dev server and `just
  run_local --static-frontend` or `just stack` bundles).
- Never invert on the flag object. If the product question is "disable X",
  invert at the call site (`!isFeatureEnabled(disableX)`).
- Env-only exports that are used as `if (ENABLE_FOO)` must be the boolean:
  `defineFlag({ env }).enabled`. The object is always truthy.

```ts
/** Foo for tasks. */
export const enableFoo = defineFlag({
  key: 'enable-foo',
  env: 'ENABLE_FOO',
});

// Reads Foo from the new index. The index must be deployed first.
export const fooViaIndex = defineFlag({
  key: 'foo-via-index',
  env: 'FOO_VIA_INDEX',
  kind: 'transport',
});

// Shows Foo timings under each row.
export const ENABLE_FOO_TIMINGS = defineFlag({
  env: 'ENABLE_FOO_TIMINGS',
  default: DEV_MODE_ENV,
  kind: 'diagnostic',
}).enabled;
```

The PostHog MCP (in the repo's MCP config) can look up existing flags and
their rollout. Don't create or change a PostHog flag without asking which
project and rollout the user wants, and never change a production rollout
without explicit permission.

## 3. Read it

```ts
const foo = useFeatureFlag(enableFoo); // component: foo().enabled
<ShowFeatureFlag flag={enableFoo}>{...}</ShowFeatureFlag>
isFeatureEnabled(enableFoo)            // queries, helpers, env-only
```

A thin `useXFlag` wrapper around `useFeatureFlag(flag)` is fine when several
call sites share the same read. Compose flags in the wrapper (a sub-feature that
requires its parent feature), not on the flag object.

`useFeatureFlag` / `ShowFeatureFlag` take a `RemoteFlag`. Passing an env-only
flag is a type error.

## 4. Get the rollout right

These are the mistakes past flagged launches had to fix:

- **Loading is not off.** Until PostHog answers, a flag reads as its
  no-answer value (on for a product capability, off for a switch) and
  `useFeatureFlag` returns `{ loading: true }`. A cold deep link must wait for
  `loading` to clear rather than act on that value (see the Activity route's
  `flagsLoaded` gate), or the page flashes or degrades. A build with no PostHog
  project never loads: `loading` is `false` from the start there. A PostHog
  project with no flags still answers, because `PosthogProvider` asks for the
  flags itself.
- **Headless browsers get no flags.** PostHog answers a `HeadlessChrome`
  user agent with an empty flag list (not an error), so a Playwright or QA
  rig sees every switch off. Give the browser context a normal Chrome
  `userAgent` before checking flagged UI.
- **A flag is not access control.** Every product capability is on for every
  user, so the service behind it must authorize each request on its own.
- **Read reactively** (FE-52): call `isFeatureEnabled` / `useFeatureFlag` inside
  a reactive scope, never snapshot it at mount or module load.
- **Gate every entry point**: routes, deep links, previews, copy-link,
  notifications, command menu, mobile surfaces, and agent/MCP tools that
  expose the feature, not just the main button.
- **Off keeps today's behavior.** A flagged change must leave the off path
  exactly as it was.
- **Keep the off switch.** A remote flag with `default: true` can no longer be
  turned off from PostHog; omit `default` so an answer of `false` still wins.
- **Turn the server on with the web.** When the backend checks the same key
  (the server applies the same `-v2` rule to its product keys),
  its fallback for a failed or missing answer must match the web's (section 5),
  or the UI shows a capability the service refuses. Give both sides the same
  class: if the backend keeps its key or config switch off, the web flag is
  `blocked` with that obstacle in its comment.

Dev and prod share one PostHog project and the same user IDs. To roll out to
dev only, target the person property `environment = dev`; a release
condition on user IDs alone also matches in prod. Web (`analytics.ts`) and
backend (`crates/platform/config/feature_flags`) both send `prod`, `dev`, or `local` (local
stacks); a web build in any other mode sends `unknown`. Put the condition in
the same release-condition set as the user IDs, as a person property: cohort
and group conditions ignore this override.

## 5. Backend

- **Per-user remote flags** use `crates/platform/config/feature_flags` (read its `README.md`):
  construct `PostHogFeatureFlags` once at the composition root, load one
  `FlagSnapshot` per authenticated user id, and read it synchronously. A failed
  load returns `Err`; the caller decides the fallback, explicitly. Wire the adapter and its config at the consuming service composition root.
- **A flag checked per event or per row** (thousands of loads an hour) uses
  `PostHogLocalFeatureFlags` instead: it polls the named flags' definitions
  with a project secret key (a second Doppler key) and evaluates them in
  memory. Keep such a flag's conditions to what it supports (person `email`,
  `distinct_id` or `environment`, a rollout percentage); anything else fails
  every load.
- **Every backend rollout or feature gate**, per user or for everyone, is a
  `crates/platform/config/feature_flags` flag, never a `RoxConfig`/Doppler boolean.
  `RoxConfig` holds real environment configuration (endpoints, credentials,
  capacities), not switches that turn features on. Remove the gate once its
  rollout is done.
- Keep the backend and web flag keys identical when both gate one feature;
  both read `<key>-v2` for a product capability and `key` for a switch.

## 6. Remove it

When a capability no longer needs an off switch, delete the `defineFlag`, every
reader, and the off path in the same change, and say which PostHog flag can be
archived (the ledger marks it `archivable`, as it does the old key of every
product capability). The ledger reports a removed flag as `gate removed`. A definition
left behind after its last reader went gates nothing: the ledger fails on it,
which also catches a merge that brings a deleted flag back.

## Don't

- Migrate existing FLAG / OVERRIDE / string `useFeatureFlag` call sites unless
  you are already changing that flag or were asked to.
- Invent a second helper (`resolveFeatureFlag` for new flags, a global
  `flags.foo` map, `.use()` / `.Show()` on the object).
