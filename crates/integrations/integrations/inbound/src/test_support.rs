//! What the inbound tests share: users, an authorization service that takes
//! a user's name as their token, and the services over a fake.

use integration_catalog::fake::FakeConnectors;
use model_user::UserContext;
use rootcause::Report;
use rox_user_id::cowlike::CowLike as _;
use rox_user_id::user_id::RoxUserIdStr;
use std::sync::Arc;
use {
    rox_authorization_core::models::AccountManagerCredential,
    rox_authorization_core::models::AuthorizedUserApiKey,
    rox_authorization_core::models::InternalIdentityClaims,
    rox_authorization_core::models::RoxAuthorizationError,
    rox_authorization_core::models::ValidatedCredential,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationState,
};

type Connectors =
    integrations_core::service::Connectors<integrations_core::mcp_runtime::RmcpRuntime>;

/// The user a token of `name` signs in as.
pub(crate) fn user(name: &str) -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str(&user_id(name))
        .unwrap()
        .into_owned()
}

/// `name`'s user id: `macro|<name>` when `name` is an email, otherwise
/// `macro|<name>@example.com`.
fn user_id(name: &str) -> String {
    if name.contains('@') {
        format!("macro|{name}")
    } else {
        format!("macro|{name}@example.com")
    }
}

/// The internal key [`NameIsToken`] admits, acting for no one.
pub(crate) const INTERNAL_KEY: &str = "internal-key";

/// Signs a bearer token `<name>` in as [`user`]`(name)`; refuses `invalid`.
/// Admits [`INTERNAL_KEY`] as an internal service.
#[derive(Clone)]
pub(crate) struct NameIsToken;

impl RoxAuthorizationService for NameIsToken {
    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        if jwt == "invalid" {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }
        Ok(UserContext {
            user_id: user_id(jwt),
            fusion_user_id: Default::default(),
            permissions: None,
            organization_id: None,
        })
    }

    async fn authorize_internal(
        &self,
        key: &str,
        _claims: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        if key == INTERNAL_KEY {
            return Ok(None);
        }
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }

    /// `mak_<name>` is `name`'s own API key; [`MANAGER_KEY`] an account
    /// manager's key for `owner`'s account.
    async fn authorize_user_api_key(
        &self,
        api_key: &str,
    ) -> Result<AuthorizedUserApiKey, Report<RoxAuthorizationError>> {
        if api_key == MANAGER_KEY {
            return Ok(AuthorizedUserApiKey {
                user_context: self.authorize("owner").await?,
                account_manager: Some(AccountManagerCredential {
                    grant_id: Default::default(),
                    manager_user_id: user("agent"),
                    via: rox_authorization_core::models::AccountManagerVia::LegacyKey,
                    scopes: rox_authorization_core::models::ScopeSet::ALL,
                }),
            });
        }
        let name = api_key
            .strip_prefix("mak_")
            .ok_or_else(|| Report::new(RoxAuthorizationError::InvalidCredentials))?;
        Ok(AuthorizedUserApiKey {
            user_context: self.authorize(name).await?,
            account_manager: None,
        })
    }
}

/// An account manager's key for `owner`'s account.
pub(crate) const MANAGER_KEY: &str = "mak_manager";

/// The authorization state over [`NameIsToken`].
pub(crate) fn authorization() -> RoxAuthorizationState<NameIsToken> {
    RoxAuthorizationState::new(Arc::new(NameIsToken))
}

/// The connectors service over `fake`, twice: it is also the catalog.
pub(crate) fn services(fake: &FakeConnectors) -> (Connectors, Connectors) {
    let connectors = fake.build();
    (connectors.clone(), connectors)
}
