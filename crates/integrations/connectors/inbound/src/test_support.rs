//! What the inbound tests share: users, an authorization service that takes
//! a user's name as their token, and a two-app catalog directory.

use connectors_core::discovery::{AppDirectory, AppTool, Catalog, CatalogApp, CatalogPage};
use connectors_core::models::ConnectorId;
use connectors_outbound::fake::FakeConnectors;
use rox_user_id::cowlike::CowLike as _;
use rox_user_id::user_id::RoxUserIdStr;
use model_user::UserContext;
use rootcause::Report;
use std::sync::Arc;
use {
    rox_authorization_core::models::InternalIdentityClaims,
    rox_authorization_core::models::RoxAuthorizationError,
    rox_authorization_core::models::ValidatedCredential,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationState,
};

type Connectors =
    connectors_core::service::Connectors<connectors_outbound::mcp_runtime::RmcpRuntime>;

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
}

/// The authorization state over [`NameIsToken`].
pub(crate) fn authorization() -> RoxAuthorizationState<NameIsToken> {
    RoxAuthorizationState::new(Arc::new(NameIsToken))
}

/// A directory of `linear` and `notion`, each advertising one tool.
pub(crate) struct TwoApps;

fn entry(slug: &str, name: &str) -> CatalogApp {
    CatalogApp {
        id: ConnectorId::parse(slug).unwrap(),
        name: name.to_owned(),
        description: Some(format!("{name} from the directory")),
        icon_url: None,
        categories: vec!["Productivity".to_owned()],
    }
}

#[async_trait::async_trait]
impl AppDirectory for TwoApps {
    async fn search(
        &self,
        _user: &RoxUserIdStr<'static>,
        _search: Option<&str>,
        _cursor: Option<&str>,
        _limit: u32,
    ) -> Result<CatalogPage, Report> {
        Ok(CatalogPage {
            apps: vec![entry("linear", "Linear"), entry("notion", "Notion")],
            next_cursor: Some("page-2".to_owned()),
        })
    }

    async fn retrieve(
        &self,
        _user: &RoxUserIdStr<'static>,
        app: &ConnectorId,
    ) -> Result<Option<CatalogApp>, Report> {
        Ok(match app.as_str() {
            "linear" => Some(entry("linear", "Linear")),
            "notion" => Some(entry("notion", "Notion")),
            _ => None,
        })
    }

    async fn tools(
        &self,
        _user: &RoxUserIdStr<'static>,
        app: &ConnectorId,
    ) -> Result<Vec<AppTool>, Report> {
        Ok(vec![AppTool {
            name: format!("{app}_search"),
            description: format!("Search {app}"),
        }])
    }
}

/// The services and the catalog over `fake`.
pub(crate) fn services(fake: &FakeConnectors) -> (Connectors, Catalog<Connectors>) {
    let connectors = fake.build();
    let catalog = Catalog::new(Arc::new(TwoApps), connectors.clone());
    (connectors, catalog)
}
