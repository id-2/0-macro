use std::time::Duration;

use fusionauth::error::{FusionAuthClientError, GenericErrorResponse, OAuth2TokenError};
use serde_json::json;
use upstream_error::UpstreamFailure;
use url::Url;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{FusionAuthOAuthProvider, grant_error};
use crate::domain::{
    models::UpstreamLogin,
    ports::{OAuthProvider, UpstreamGrantError},
};

fn client(server: &MockServer) -> fusionauth::FusionAuthClient {
    fusionauth::FusionAuthClient::new(
        "test-api-key".into(),
        "mcp-client".into(),
        "test-client-secret".into(),
        server.uri(),
        "https://rox.example/mcp/callback".into(),
        "test-google-client".into(),
        "test-google-secret".into(),
    )
}

async fn provider_search(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/api/identity-provider/search"))
        .and(query_param("name", "google_gmail"))
        .respond_with(response)
        .expect(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/identity-provider/search"))
        .and(query_param("name", "microsoft"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"total": 0, "identityProviders": []})),
        )
        // Not reached when the Google lookup fails first.
        .expect(0..=1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn absent_google_provider_allows_normal_login_and_sso_but_not_google() {
    let server = MockServer::start().await;
    provider_search(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({"total": 0, "identityProviders": []})),
    )
    .await;
    let provider = FusionAuthOAuthProvider::new(client(&server)).await.unwrap();

    let login = provider
        .construct_authorize_url("state", UpstreamLogin::LoginPage)
        .unwrap();
    let login = Url::parse(&login).unwrap();
    assert_eq!(login.path(), "/oauth2/authorize");
    assert!(!login.query_pairs().any(|(key, _)| key == "idp_hint"));

    let sso = provider
        .construct_authorize_url(
            "state",
            UpstreamLogin::Sso {
                idp_id: "company-provider",
                email: "member@example.test",
            },
        )
        .unwrap();
    assert!(
        Url::parse(&sso)
            .unwrap()
            .query_pairs()
            .any(|(key, value)| key == "idp_hint" && value == "company-provider")
    );

    assert!(
        provider
            .construct_authorize_url("state", UpstreamLogin::Google)
            .is_err(),
        "a Google request must never fall back to a different login"
    );
}

#[tokio::test]
async fn configured_google_provider_remains_the_google_redirect_target() {
    let server = MockServer::start().await;
    provider_search(
        &server,
        ResponseTemplate::new(200).set_body_json(json!({
            "total": 1,
            "identityProviders": [{"name": "google_gmail", "id": "configured-google"}]
        })),
    )
    .await;
    let provider = FusionAuthOAuthProvider::new(client(&server)).await.unwrap();
    let google = provider
        .construct_authorize_url("state", UpstreamLogin::Google)
        .unwrap();
    assert!(
        Url::parse(&google)
            .unwrap()
            .query_pairs()
            .any(|(key, value)| key == "idp_hint" && value == "configured-google")
    );
}

#[tokio::test]
async fn an_outage_is_not_mistaken_for_an_absent_google_provider() {
    let server = MockServer::start().await;
    provider_search(&server, ResponseTemplate::new(503)).await;
    let error = FusionAuthOAuthProvider::new(client(&server))
        .await
        .err()
        .expect("FusionAuth outages remain startup errors");
    assert!(matches!(
        error.downcast_ref::<FusionAuthClientError>(),
        Some(FusionAuthClientError::Upstream {
            failure: UpstreamFailure::Unavailable,
            ..
        })
    ));
}

fn refused(error: &str, reason: &str) -> FusionAuthClientError {
    FusionAuthClientError::OAuth2TokenRefused(OAuth2TokenError {
        error: error.to_owned(),
        error_reason: Some(reason.to_owned()),
        error_description: Some("The refresh_token is invalid.".to_owned()),
    })
}

#[test]
fn a_refresh_token_fusionauth_no_longer_holds_is_an_invalid_grant() {
    let error = grant_error(refused("invalid_grant", "refresh_token_not_found"));

    let UpstreamGrantError::InvalidGrant { detail } = error else {
        panic!("expected an invalid grant, got {error:?}");
    };
    assert_eq!(
        detail,
        "invalid_grant (refresh_token_not_found): The refresh_token is invalid."
    );
}

#[test]
fn a_rejected_client_credential_is_our_fault_and_keeps_its_detail() {
    let error = grant_error(refused("invalid_client", "invalid_client_authentication"));

    assert!(
        matches!(error, UpstreamGrantError::Failed(_)),
        "got {error:?}"
    );
    assert!(
        error
            .to_string()
            .contains("invalid_client (invalid_client_authentication)"),
        "the upstream reason must survive into logs: {error}"
    );
}

#[test]
fn an_outage_is_unavailable() {
    let error = grant_error(FusionAuthClientError::Upstream {
        service: fusionauth::error::SERVICE_NAME,
        failure: UpstreamFailure::Unavailable,
    });

    assert!(
        matches!(error, UpstreamGrantError::Unavailable { retry_after: None }),
        "got {error:?}"
    );
}

#[test]
fn throttling_is_unavailable_and_keeps_retry_after() {
    let error = grant_error(FusionAuthClientError::Upstream {
        service: fusionauth::error::SERVICE_NAME,
        failure: UpstreamFailure::RateLimited {
            retry_after: Some(Duration::from_secs(7)),
        },
    });

    assert!(
        matches!(
            error,
            UpstreamGrantError::Unavailable {
                retry_after: Some(retry_after)
            } if retry_after == Duration::from_secs(7)
        ),
        "got {error:?}"
    );
}

#[test]
fn an_unusable_answer_is_a_failure() {
    for error in [
        FusionAuthClientError::Upstream {
            service: fusionauth::error::SERVICE_NAME,
            failure: UpstreamFailure::InvalidResponse,
        },
        FusionAuthClientError::Generic(GenericErrorResponse {
            message: "<html>bad</html>".to_owned(),
        }),
    ] {
        let error = grant_error(error);
        assert!(
            matches!(error, UpstreamGrantError::Failed(_)),
            "got {error:?}"
        );
    }
}

#[test]
fn a_missing_microsoft_provider_is_not_offered() {
    let found = super::optional_idp(Ok("idp-1".to_owned())).expect("found");
    assert_eq!(found.as_deref(), Some("idp-1"));

    let missing = super::optional_idp(Err(FusionAuthClientError::NoIdentityProviderFound))
        .expect("a missing provider is an answer");
    assert_eq!(missing, None);
}

#[test]
fn an_outage_looking_up_microsoft_fails_startup() {
    let outage = super::optional_idp(Err(FusionAuthClientError::Upstream {
        service: fusionauth::error::SERVICE_NAME,
        failure: UpstreamFailure::Unavailable,
    }));

    assert!(outage.is_err(), "got {outage:?}");
}

fn provider(microsoft_idp_id: Option<&str>) -> super::FusionAuthOAuthProvider {
    let client = fusionauth::FusionAuthClient::new(
        "api-key".to_owned(),
        "macro-app".to_owned(),
        "client-secret".to_owned(),
        "https://auth.example".to_owned(),
        "https://mcp.example/oauth/callback".to_owned(),
        "google-client".to_owned(),
        "google-secret".to_owned(),
    );
    super::FusionAuthOAuthProvider {
        client: std::sync::Arc::new(client),
        google_idp_id: Some("google-idp".to_owned()),
        microsoft_idp_id: microsoft_idp_id.map(str::to_owned),
    }
}

fn query(url: &str) -> std::collections::HashMap<String, String> {
    url::Url::parse(url)
        .expect("an authorize URL")
        .query_pairs()
        .into_owned()
        .collect()
}

#[test]
fn microsoft_goes_to_its_provider_and_asks_which_account() {
    use crate::domain::{models::UpstreamLogin, ports::OAuthProvider};

    let provider = provider(Some("microsoft-idp"));
    assert!(provider.offers_microsoft());
    let url = provider
        .construct_authorize_url("session-1", UpstreamLogin::Microsoft)
        .expect("an authorize URL");
    let query = query(&url);

    assert!(
        url.starts_with("https://auth.example/oauth2/authorize?"),
        "{url}"
    );
    assert_eq!(query["idp_hint"], "microsoft-idp");
    assert_eq!(query["prompt"], "select_account");
    assert_eq!(query["client_id"], "macro-app");
    assert_eq!(query["state"], "\"session-1\"");

    let google = self::query(
        &provider
            .construct_authorize_url("session-1", UpstreamLogin::Google)
            .expect("an authorize URL"),
    );
    assert_eq!(google["idp_hint"], "google-idp");
    assert!(
        !google.contains_key("prompt"),
        "Google's sign-in is unchanged"
    );
}

#[test]
fn without_a_microsoft_provider_nothing_is_offered() {
    use crate::domain::ports::OAuthProvider;

    assert!(!provider(None).offers_microsoft());
}
