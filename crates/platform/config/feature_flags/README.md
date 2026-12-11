# Feature flags

Await one load for the authenticated Rox user ID, then read the stable snapshot
synchronously. Consumers depend on `FeatureFlags`; composition roots select an
outbound adapter. A variant counts as enabled. A failed load returns `Err`; the
read site states the fallback (see "Fallbacks").

Tests enable the `test-utils` feature on `feature_flags_core` to use the in-memory loader.

```rust
use feature_flags_core::{FeatureFlags, FlagSnapshot, FlagValue};
use feature_flags_core::fake::FakeFeatureFlags;
use macro_user_id::user_id::RoxUserIdStr;

# async fn example() -> Result<(), rootcause::Report> {
let user_id = RoxUserIdStr::parse_from_str("macro|person@example.com")?;
let mut feature_flags = FakeFeatureFlags::default();
feature_flags.set(user_id.clone(), Ok(FlagSnapshot::new([
    ("agent-code-mode".into(), FlagValue::Boolean(true)),
    ("layout".into(), FlagValue::Variant("compact".into())),
])));
let flags = feature_flags.load(&user_id).await?;
assert!(flags.is_enabled("agent-code-mode"));
assert_eq!(flags.variant("layout"), Some("compact"));
assert_eq!(flags.get("missing"), None);
# Ok(())
# }
```

Pass the authenticated user identifier used by frontend PostHog identification.
Do not substitute an email address, derive a new ID, or share one user's snapshot
with another. Snapshots have no automatic refresh; a new load creates a new one.
No flag is an authorization grant by itself.

## Fallbacks

A key resolves to the provider's explicit answer, else its fallback. "No
answer" covers three cases: no provider composed, a failed load, and a key the
provider does not know. The read site picks the fallback by the kind of key:

| Kind of key | Read with | No answer | Explicit `false` | Explicit `true` |
|---|---|---|---|---|
| Product capability (`enable-agent-teammates`) | `product_enabled_for(flags, user, KEY)` with a `ProductKey` | on | off | on |
| Switch: transport, emergency stop, diagnostics, variant, blocked capability (`macro-connect`, `disable-memory-refresh`, `enable-suggestions`) | `snapshot.is_enabled(KEY)` with a `&str` | off | off | on |

A product capability's key is a `ProductKey`, declared once with
`product_key!("<legacy key>")`. Product reads consult only its read key, the
legacy key plus `-v2` (`PRODUCT_KEY_SUFFIX`); `product_key!` derives it at
compile time, so no call site writes a `-v2` string. The legacy key's remote
definitions may still target a cohort, and older builds keep reading it, so a
product read never consults it: an explicit `false` there no longer turns the
capability off. The provider defines no read key until an operator creates
one, so the capability resolves to its fallback, on; to stop it remotely,
create the read key with `false`. Switches, blocked capabilities and
`enable-agent-vault` keep their `&str` keys and their names.

`product_enabled_for` takes `Option<&Flags>`, so a composition without a
provider reads product capabilities as on. It logs a failed load with the key
and returns `true`. A caller that keeps the snapshot, caches the answer or
reads two keys from one load uses the parts:
`FlagSnapshot::product_enabled(KEY)` for a successful load and
`product_enabled_or_fallback(load, KEY)` for a `Result`. A test builds a
snapshot entry for the read key with `KEY.into()` or `KEY.read_key()`.

```rust
use feature_flags::{FlagSnapshot, FlagValue, ProductKey, product_enabled_for, product_key};
use feature_flags::outbound::fake::FakeFeatureFlags;
use macro_user_id::user_id::RoxUserIdStr;

const EXAMPLE: ProductKey = product_key!("enable-example");
assert_eq!(EXAMPLE.read_key(), "enable-example-v2");

# async fn example() -> Result<(), rootcause::Report> {
let user_id = RoxUserIdStr::parse_from_str("macro|person@example.com")?;
// No provider composed: the product capability is on.
assert!(product_enabled_for(None::<&FakeFeatureFlags>, &user_id, EXAMPLE).await);

let mut feature_flags = FakeFeatureFlags::default();
// A failed load: on.
feature_flags.set(user_id.clone(), Err("provider unavailable".to_owned()));
assert!(product_enabled_for(Some(&feature_flags), &user_id, EXAMPLE).await);
// A missing read key: on, even when the legacy key answers `false`.
feature_flags.set(user_id.clone(), Ok(FlagSnapshot::new([
    (EXAMPLE.legacy_key().to_owned(), FlagValue::Boolean(false)),
])));
assert!(product_enabled_for(Some(&feature_flags), &user_id, EXAMPLE).await);
// An explicit `false` on the read key is the remote prohibition: off.
feature_flags.set(user_id.clone(), Ok(FlagSnapshot::new([
    (EXAMPLE.into(), FlagValue::Boolean(false)),
])));
assert!(!product_enabled_for(Some(&feature_flags), &user_id, EXAMPLE).await);
# Ok(())
# }
# tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(example()).unwrap();
```

A product capability that fails open keeps its real preconditions. The flag
never replaces identity, team membership, grants, ownership, billing state or a
configured external provider. A capability whose only gate is the flag (it
would spend money, send mail or start background work for every user) reads
`is_enabled` and stays off until the provider answers `true`; record the
missing precondition at the constant. `PostHogLocalFeatureFlags` consumers use
`is_enabled` for the same reason.

A switch keeps today's behavior. An emergency stop (`disable-*`) reads
`is_enabled`, so a missing key or a failed load leaves the capability running.

## Global service evaluation

Use `ServiceFeatureFlags::load_service(ServiceContext::new("service-name"))` for
an explicit global rollout. Service contexts never fabricate Rox user IDs.
The strict transport and snapshot validation are shared with authenticated-user
loads. Consumers use one stable service context across human routes, background
jobs and lifecycle calls. Consumers may require a separate authenticated-user
load of the same key for actor cohorts; configure the service context explicitly
alongside those actors rather than using an owner identity for background work.
`FakeFeatureFlags::set_service` configures service results independently of users.

`polling::run` refreshes a composition-owned `DefaultOffFlag` every 60 seconds,
starting with an immediate read. It disables the switch before the first load
and on missing or failed evaluations; cancellation interrupts an in-flight read.
The consuming service owns the key, stable context and synchronous setter.

## PostHog adapter

Construct once at the service composition root and clone to share its HTTP pool:

```rust
use feature_flags_outbound::posthog::PostHogFeatureFlags;
use rox_env::Environment;
use std::time::Duration;

# fn example() -> Result<(), rootcause::Report> {
let feature_flags = PostHogFeatureFlags::new(
    "https://us.i.posthog.com", // Use the project's regional ingestion origin.
    "injected-project-token".to_owned(),
    Duration::from_secs(3),
    Environment::Develop, // The service config's `environment`.
)?;
# Ok(())
# }
```

The constructor rejects blank keys, zero timeouts, and hosts with credentials,
paths, queries, or fragments. There is no silently disabled configuration. HTTP
is accepted for local tests/self-hosting; production should use HTTPS. No
configuration is loaded from the environment by this crate.

Each load makes one POST to `/flags/?v=2` with the project token and exact Rox
user ID. `evaluation_runtime: "server"` requests server/all-runtime flags;
`geoip_disable: true` prevents targeting by the backend's IP. Person targeting
uses PostHog's stored properties plus one override, `environment` (`prod`,
`dev`, or `local`), from the environment passed at construction; nothing
request-supplied can set it. Group targeting and other property overrides are
not supported.

Reads do not emit `$feature_flag_called` events, so this adapter alone does not
provide experiment exposure tracking.

Dev and prod share one PostHog project and the same Rox user IDs, so a flag
targeted only at user IDs turns on in both. Target dev-only rollouts with
`environment = dev`. The web client sends the same property: `prod`, `dev`,
or `local` for local stack bundles.

The response must contain a `flags` map and explicit boolean
`errorsWhileComputingFlags`. Computation errors, any nonempty `quotaLimited`
array, provider error fields, and per-flag `failed: true` reject the entire load.
Malformed JSON/types, mismatched flag keys, and non-success HTTP statuses also
fail. A healthy empty map succeeds. Disabled flags remain boolean `false` even
if the provider includes a variant. Error reports omit response bodies and
request URLs; the adapter logs neither credentials nor user details.

The configured timeout bounds the load, including response-body reading.
Redirects and retries are disabled. This adapter has no cache, polling, local
evaluation (see below), legacy-response fallback, or hidden per-key request. Callers resolve a
failed load at the read site: `product_enabled_or_fallback` for a product
capability, `is_enabled` on a successful load only for a switch (see "Fallbacks").

Direct HTTP is intentional: the released `posthog-rs` 0.27.0 snapshot API keeps
computation-error/quota indicators private and may return partial evaluations as
`Ok`. It cannot preserve this crate's strict load-failure contract. This adapter
only maps remote results; PostHog still owns targeting and evaluation.

## Local evaluation adapter

`PostHogLocalFeatureFlags` evaluates named flags in memory, for a service that
checks a flag too often to pay for a remote load each time (the email focus
worker checks an owner per email event). It polls
`GET /flags/definitions?token=<project key>` with a project secret key
(`Authorization: Bearer`) at most every 5 minutes, sending the last `ETag` so an
unchanged poll is a `304`; a failed poll is retried after 30 seconds. A `401`
or `402` (revoked key, quota) drops the definitions at once. Each poll is a
`feature_flags.definitions_poll` span, and a named flag absent from the
definitions is logged.

```rust
use feature_flags_outbound::posthog_local::PostHogLocalFeatureFlags;
use rox_env::Environment;
use std::time::Duration;

# fn example() -> Result<(), rootcause::Report> {
let feature_flags = PostHogLocalFeatureFlags::new(
    "https://us.i.posthog.com",
    "injected-project-token",
    "injected-secret-key".to_owned(),
    &["enable-email-focus"],
    Duration::from_secs(10), // Bounds each poll.
    Environment::Develop,
)?;
# Ok(())
# }
```

A load evaluates only the named flags, with the person properties
`distinct_id` (the exact Macro user ID), `email` (the address in that ID, which
the web client also identifies with) and `environment`. It supports boolean
flags whose conditions compare those properties with `exact`, `is_not`,
`icontains`, `not_icontains`, `is_set` or `is_not_set`, plus a rollout
percentage, bucketed with PostHog's SHA-1 hash of `<flag key>.<distinct id>`
(checked against posthog-python's consistency vector).

It fails closed: a load fails when no poll has succeeded in the last hour, or
when a named flag uses anything else (variants, cohorts, groups, flag
dependencies, holdouts, early access, experience continuity, device bucketing,
another person property, another operator, boolean-like `exact` values, or any
set field it doesn't know, such as `early_exit`) and no
supported condition matched. A condition that matches decides even beside one
it can't evaluate, as in PostHog's SDKs. Inactive flags read `false`; deleted or
unknown flags are missing.

Wire references:

- [Official flags API](https://posthog.com/docs/api/flags)
- [Request runtime and GeoIP fields](https://github.com/PostHog/posthog/blob/master/rust/feature-flags/src/flags/flag_request.rs)
- [Official response types, including per-flag failures](https://github.com/PostHog/posthog/blob/master/rust/feature-flags/src/api/types.rs)
