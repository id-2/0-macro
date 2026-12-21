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
