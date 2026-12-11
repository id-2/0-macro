# user_api_key

## What it is

Part of account security — creates, lists, and deletes a user's API keys.
Authenticating a request *with* a key lives in `rox_authorization`, not
here.

## Start here

- `src/domain/service.rs`: create/list/delete operations.
- `src/outbound/pg_user_api_keys_repo.rs`: the `"UserApiKey"` table repository
  (feature `postgres`); also exposes lookup-by-key for `rox_authorization`.
- `src/inbound/axum_router.rs` (feature `inbound`): HTTP routes.

These routes refuse an account manager's credential (`AccountHolderOrInternal`),
whose hash lives in `account_manager_grants` rather than `"UserApiKey"`.

## Scope

- Owns: the `"UserApiKey"` table's lifecycle.
- Not here: validating the `x-macro-user-api-key` header on an incoming
  request → `rox_authorization`.

## Boundaries

- Depends on: `macro_user_id`, `rox_authorization` (feature `inbound`).
- Used by: `services/document_storage_service`,
  `services/authentication_service` (agent setup).

## Gotchas

- `POST /user-api-keys` refuses an agent's program
  (`rox_authorization::is_program_run`, 403): the key would reach the
  model, and is a credential without the program's agent claims.
- Cross-domain key guard: `validate_app_api_key_not_inference_key` rejects
  OmniRoute model inference keys (`ROX_`, `sk-rox-`, `sk-or-`, `or-`, `or_`,
  `omni-`, `omni_`) before DB/cache lookup, and
  `validate_inference_bearer_not_app_api_key` rejects Rox app keys (`mak_`,
  `rox_app_`, `rox_app_`, `app_`) on the inference API boundary.

## Checks

- `cargo test -p user_api_key` (`SQLX_OFFLINE` unset).

## Related

- Rules: `.agents/rules/rust/security.md`
