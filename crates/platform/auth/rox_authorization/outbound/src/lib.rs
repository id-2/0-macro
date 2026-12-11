#![deny(missing_docs)]
//! Part of `rox_authorization`: the outbound adapters behind the core's ports: storage, queues and external clients.
//!
//! Outbound authorization adapters.

/// JWT validation backed by the shared `rox_auth` implementation.
pub mod rox_auth;
/// JWT validation adapter for internal-only services.
pub mod noop;
/// PostgreSQL facts for bot authorization.
#[cfg(feature = "postgres")]
pub mod pg_bot_authorization;
/// PostgreSQL facts for harness authorization.
#[cfg(feature = "postgres")]
pub mod pg_harness_authorization;
/// PostgreSQL facts for user API key authorization.
#[cfg(feature = "postgres")]
pub mod pg_user_api_key_authorization;

/// JWT validator backed by the shared `rox_auth` implementation.
pub use rox_auth::RoxAuthJwtValidator;
/// JWT validator for services that only support internal authorization.
pub use noop::NoopMacroAuthJwtValidator;
/// PostgreSQL bot authorization repository and concrete authorizer.
#[cfg(feature = "postgres")]
pub use pg_bot_authorization::{PgBotAuthorizationRepo, PgBotAuthorizer};
/// PostgreSQL harness authorization repository and concrete authorizer.
#[cfg(feature = "postgres")]
pub use pg_harness_authorization::{PgHarnessAuthorizationRepo, PgHarnessAuthorizer};
/// PostgreSQL user API key authorization repository and concrete authorizer.
#[cfg(feature = "postgres")]
pub use pg_user_api_key_authorization::{PgUserApiKeyAuthorizationRepo, PgUserApiKeyAuthorizer};
