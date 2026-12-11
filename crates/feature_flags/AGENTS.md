# feature_flags

## What it is

Shared infrastructure for cross-feature rollout gating: async flag loading
for authenticated Rox users or explicit global service contexts; one load returns a stable
`FlagSnapshot`, read synchronously after.

## Start here

- `README.md`: the contract (load semantics, fallbacks, PostHog
  request/response rules, error behavior). Read it before `src/`; it is also
  the crate doc.
- `src/domain.rs`: the ports, `FlagSnapshot`, `ProductKey` with
  `product_key!`, and the product-capability reads `product_enabled_for`,
  `product_enabled_or_fallback` and `FlagSnapshot::product_enabled`.
- `src/outbound/posthog.rs`: the remote adapter, one `/flags` request per load.
- `src/outbound/posthog_local.rs`: evaluates named boolean flags in memory
  from polled definitions; fails closed on any condition it doesn't support.
- `src/outbound/fake.rs`: the in-memory adapter for tests.
- `src/rox_account.rs`: staged rollout flags (`RoxAccountFlags`), side-effect-free diagnostic dry-run guards, ordered rollout stage validation (`RolloutStage`), and rollback policy (`RollbackDecision` / `EffectiveSecurityPosture`) with unbreakable security invariants.

## Scope

- Owns: the `FeatureFlags` and `ServiceFeatureFlags` ports, `FlagSnapshot`/`FlagValue`, the two
  fallback reads (product capability: on without an answer; switch: off without
  an answer), the PostHog and fake adapters, and the `rox_account` staged rollout/rollback policy.
- Not here: which flag name gates which feature, and which kind of key it is.
  Both live at the call site, next to the key constant.

## Fallback rules

- A product capability key ends in `-v2` (`ProductKey::new`). It reads on when
  PostHog is unconfigured, unreachable, or has no rule for the user; it reads
  off only on an explicit `false`. Use `product_enabled_for` /
  `product_enabled_or_fallback`.
- A switch key has no `-v2` suffix. It fails closed (`is_enabled`). Keep
  switches for kill switches, safety gates, external-provider rollouts, and
  unverified paths.
- A flag is never authorization. Before a key reads as a product capability,
  name the identity, membership, grant, ownership or billing check that still
  guards the request. If the flag is the only gate, keep `is_enabled`.
- Never add a provider-wide `true`, a second registry or a config boolean that
  bypasses the provider.
- `FakeFeatureFlags` fails the load for a user that has no configured result.
  A product read turns that failure into on, so a test that needs "off" sets
  an explicit `FlagValue::Boolean(false)` under the read key (`KEY.into()`).

## Boundaries

- Depends on: `macro_user_id`, `macro_env` (the `environment` person property
  every load sends), `sha1` (rollout bucketing).
- Used by: `agent_harness_service` (agent modes, routine templates),
  `authentication_service` (`enable-outlook`, `enable-agent-teammates`),
  `document_storage_service` (programmatic calls, search term matching),
  `hosted_runtimes` (`ComputerRollout`, `enable-macro-computers`; a product
  capability, so only an explicit `false` on `enable-macro-computers-v2`
  disables it), `team_agents`, `agent_credentials` (agent
  accounts follow their creator's `enable-agent-teammates`), `email_focus_worker` (`enable-email-focus`, evaluated locally), and the `ai_tools`, `agent_harness`,
  `agent_inmem`, `call`, `memory` (`disable-memory-refresh`; a failed read keeps
  refresh running), and `scheduled_action` crates. Each composition root
  wires the PostHog adapter with its config's `environment`.

## Recipes

- Add an outbound adapter: `src/domain.rs` (port) → `src/outbound/<name>.rs`
  → `src/outbound.rs`.

## Checks

- `cargo test -p feature_flags`.

## Related

- Rules: `.agents/rules/rust/architecture.md`
