# ai_admission

## What it is

AI billing: the admission port (`AiAdmissionService`) that gates user-owned AI
work, its public errors (`AiAdmissionError`, `DenyReason`) and their HTTP
contract. Split out of `ai_billing` so crates that only admit AI work, such
as `jev_classifier`, need not compile billing, teams and Stripe.

## Scope

- Owns: the port, `DisabledAiAdmissionService`, the error codes and messages,
  `RoutineConsentAdmission`, which asks `RoutineConsents` before billing when
  the request is a routine run's (its credential signs the run),
  and, with the default-on `http` feature, `IntoResponse` for
  `AiAdmissionError` (402 for denials, 503 when billing can't validate).
- Owns the daily limit on what a user's personal bots spend on background
  work: `bot_limit` (sizes, caps, arithmetic, the `BotLimitStore` port),
  `bot_runs` (admission of an agent session's work by its run) and, with the
  `postgres` feature, `pg_bot_limits` and `pg_team_limits` (what a team's
  admins set for it and its members).
- Not here: admitting a run under the limit and stopping automations →
  `scheduled_action_core::bot_limits`.
- Not here: the billing-backed implementation, `BillingAdmissionService` →
  `crates/billing/ai_billing`.

## Boundaries

- Depends on: `agent_attribution`, `ai_usage_core`, `rox_user_id`, `rox_uuid`.
- Used by: `ai_billing` (re-exports everything at its old paths), `jev_classifier`.
- Pure cores use `default-features = false`; they must not enable or forward
  `http`. HTTP adapters explicitly enable `http` because
  the workspace dependency disables inherited defaults. The error type and
  HTTP implementation stay in this crate.

## Gotchas

- The daily limit for bots holds whatever `ENABLE_AI_USAGE_ENFORCEMENT` and
  `ENABLE_AI_USAGE_BILLING` say, and refuses when it can't be read.
- What team admins set only lowers what the platform or the owner console set
  (`LimitSizes::resolve`). `authentication_service` serves it.
- `bot_runs::in_session` marks work with a task local, which a spawned task
  doesn't inherit: enter it again there.
- The routine run lives in task-local context, which a bare `tokio::spawn`
  loses: work that reaches `admit` from a spawned task needs
  `agent_attribution::context::capture`, or a routine spends without consent.
- Error codes and messages are a public API contract; the tests in
  `src/http/test.rs` pin them.

## Checks

- `cargo test -p ai_admission --no-default-features`: pure error and port contracts.
- `cargo test -p ai_admission --features postgres`: the stored limits too.
- `cargo test -p ai_admission`: legacy default HTTP status, body and trait contract.
- Check the package independently under both feature selections; workspace
  feature unification does not prove that HTTP is optional.
