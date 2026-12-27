use std::sync::Mutex;

use axum::{body::Body, http::Request};
use bots_core::browser_access::{
    RoxHosts,
    models::{AddedSite, CurrentAccess, SealedLogin, Site},
    ports::NewLogin,
};
use chrono::{DateTime, TimeDelta, Utc};
use rootcause::Report;
use rox_authorization_core::models::{
    CredentialOrigin, InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
    ValidatedIdentity,
};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

use super::*;

const OWNER: &str = "macro|owner@example.com";
pub(crate) const BOT: Uuid = Uuid::from_u128(1);

/// Tokens: `person` is the owner's session; `agent` is signed for an agent;
/// `key` is a token of theirs that names no program; `stranger` is somebody.
#[derive(Clone)]
pub(crate) struct Accounts;

impl RoxAuthorizationService for Accounts {
    async fn authorize(
        &self,
        _: &str,
    ) -> Result<model_user::UserContext, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }

    async fn authorize_identity(
        &self,
        token: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        Ok(ValidatedCredential {
            origin: match token {
                "person" | "stranger" => CredentialOrigin::Session,
                _ => CredentialOrigin::RoxApiJwt,
            },
            identity: ValidatedIdentity {
                agent_id: (token == "agent").then(|| BotId::new_from_uuid(BOT)),
                agent_via: None,
                routine_id: None,
                artifact_id: None,
                user_id: match token {
                    "stranger" => "macro|stranger@example.com".to_owned(),
                    _ => OWNER.to_owned(),
                },
                fusion_user_id: "00000000-0000-4000-8000-000000000001".to_owned(),
                organization_id: None,
                permissions: None,
            },
        })
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<model_user::UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

/// One bot, whose list is kept and which is signed in to `example.com`.
#[derive(Default)]
pub(crate) struct OneBot(Mutex<Vec<Site>>);

impl BrowserAccessRepo for OneBot {
    async fn access(&self, bot: BotId) -> Result<Option<CurrentAccess>, Report> {
        Ok((bot.as_uuid() == BOT).then(|| CurrentAccess {
            user_id: RoxUserIdStr::try_from_email("owner@example.com").unwrap(),
            paused: false,
            sites: self.0.lock().unwrap().clone(),
            revision: 0,
        }))
    }
    async fn sites(&self, _: BotId) -> Result<Vec<BotSite>, Report> {
        let sites = self.0.lock().unwrap().clone();
        Ok(sites
            .into_iter()
            .map(|site| BotSite {
                site,
                added_at: DateTime::UNIX_EPOCH,
            })
            .collect())
    }
    async fn add_site(
        &self,
        _: BotId,
        site: &Site,
        _: &RoxUserIdStr<'static>,
        _: u16,
    ) -> Result<AddedSite, Report> {
        self.0.lock().unwrap().push(site.clone());
        Ok(AddedSite::Listed(BotSite {
            site: site.clone(),
            added_at: DateTime::UNIX_EPOCH,
        }))
    }
    async fn remove_site(&self, _: BotId, _: &Site) -> Result<bool, Report> {
        Ok(true)
    }
    async fn logins(&self, _: BotId, _: DateTime<Utc>) -> Result<Vec<BotLogin>, Report> {
        Ok(vec![BotLogin {
            site: Site::parse("example.com").unwrap(),
            saved_at: DateTime::UNIX_EPOCH,
            expires_at: DateTime::UNIX_EPOCH + TimeDelta::days(1),
        }])
    }
    async fn revoke_login(&self, _: BotId, site: &Site) -> Result<bool, Report> {
        Ok(site.as_str() == "example.com")
    }
    async fn save_login(&self, _: BotId, _: &NewLogin) -> Result<bool, Report> {
        Err(rootcause::report!("no route saves a login").into_dynamic())
    }
    async fn sealed_logins(
        &self,
        _: BotId,
        _: DateTime<Utc>,
    ) -> Result<Vec<(Site, SealedLogin)>, Report> {
        Err(rootcause::report!("no route reads a login").into_dynamic())
    }
    async fn record_presence(&self, _: BotId, _: &str, _: DateTime<Utc>) -> Result<(), Report> {
        Ok(())
    }
    async fn last_presence(&self, _: BotId, _: &str) -> Result<Option<DateTime<Utc>>, Report> {
        Ok(None)
    }
    async fn delete_all_for_bot(&self, _: BotId) -> Result<(), Report> {
        Ok(())
    }
}

async fn send(token: &str, code: bool, method: &str, path: &str) -> (StatusCode, Value) {
    let app: Router = browser_access_router(BrowserAccessRouterState::new(
        Arc::new(BrowserAccess::new(
            OneBot::default(),
            RoxHosts::new(["rox.example".to_owned()]),
        )),
        RoxAuthorizationState::new(Arc::new(Accounts)),
    ));
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/bots/{BOT}/browser/{path}"))
        .header("authorization", format!("Bearer {token}"));
    if code {
        request = request.header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1");
    }
    let response = app
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test]
async fn only_the_owners_own_session_adds_a_site_or_watches() {
    for (path, done) in [
        ("sites/example.com", StatusCode::OK),
        ("sessions/browser-1/presence", StatusCode::NO_CONTENT),
    ] {
        for (token, code, expected) in [
            ("person", false, done),
            ("person", true, StatusCode::FORBIDDEN),
            ("agent", false, StatusCode::FORBIDDEN),
            ("key", false, StatusCode::FORBIDDEN),
            ("stranger", false, StatusCode::NOT_FOUND),
        ] {
            assert_eq!(
                send(token, code, "PUT", path).await.0,
                expected,
                "{path} as {token}, code {code}"
            );
        }
    }
}

#[tokio::test]
async fn a_program_reads_the_lists_and_narrows_them() {
    for (method, path, expected) in [
        ("GET", "sites", StatusCode::OK),
        ("GET", "logins", StatusCode::OK),
        ("DELETE", "sites/example.com", StatusCode::NO_CONTENT),
        ("DELETE", "logins/example.com", StatusCode::NO_CONTENT),
        ("DELETE", "logins/example.org", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(
            send("agent", true, method, path).await.0,
            expected,
            "{method} {path}"
        );
        assert_eq!(
            send("stranger", false, method, path).await.0,
            StatusCode::NOT_FOUND,
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn rox_and_what_is_no_website_are_not_added() {
    for site in ["rox.example", "app.rox.example", "localhost", "127.0.0.1"] {
        let (status, _) = send("person", false, "PUT", &format!("sites/{site}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{site}");
    }
}

#[tokio::test]
async fn a_listed_login_says_where_and_until_when_and_nothing_else() {
    let (_, body) = send("person", false, "GET", "logins").await;
    assert_eq!(
        body,
        serde_json::json!([{
            "site": "example.com",
            "savedAt": "1970-01-01T00:00:00Z",
            "expiresAt": "1970-01-02T00:00:00Z",
        }])
    );
}
