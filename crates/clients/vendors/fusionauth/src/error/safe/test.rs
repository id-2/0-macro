use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use serde_json::json;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{error_codes, is_oauth_code};
use crate::error::FusionAuthClientError;
use crate::google::oauth::{
    decode_google_id_token, exchange_code_for_tokens, refresh_google_token,
};
use crate::identity_provider::{IdentityProviderLink, LinkUserRequest};
use crate::microsoft::oauth::fetch_microsoft_signing_keys;
use crate::{FusionAuthClient, UnauthedClient};

/// Made up for this test. Every body below carries it, as FusionAuth's own
/// answers carry a real one.
const TOKEN: &str = "made-up-Token-9f3c1d7a";
const EMAIL: &str = "person@example.com";

fn client(base_url: String) -> FusionAuthClient {
    FusionAuthClient::new(
        "api-key".into(),
        "application-id".into(),
        "client-secret".into(),
        base_url,
        "http://localhost:28011/oauth/redirect".into(),
        "google-client-id".into(),
        "google-client-secret".into(),
    )
}

#[derive(Clone, Default)]
struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for CapturedLogs {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log buffer").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Everything an error can put in front of a reader.
fn texts(error: &FusionAuthClientError) -> String {
    format!(
        "{error} {error:?} {}",
        serde_json::to_string(error).expect("the error serializes")
    )
}

/// The errors of every call that reads tokens, against a provider that answers
/// each of them with `response`.
async fn failures(response: ResponseTemplate) -> Vec<(&'static str, String)> {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(response)
        .mount(&server)
        .await;
    let client = client(server.uri());
    let google = UnauthedClient::new();
    let google_url = format!("{}/token", server.uri());
    let mut failures = Vec::new();
    let mut note = |call, error: Option<FusionAuthClientError>| {
        failures.push((call, error.as_ref().map(texts).unwrap_or_default()));
    };
    note(
        "passwordless",
        client.complete_passwordless_login("code").await.err(),
    );
    note(
        "password",
        client.password_login("login", "password").await.err(),
    );
    note("refresh", client.refresh_token("access", "old").await.err());
    note(
        "refresh grant",
        client.complete_refresh_token_grant("old").await.err(),
    );
    note("links", client.get_links("user", None).await.err());
    note(
        "user by email",
        client.get_user_id_by_email("login").await.err(),
    );
    let link = LinkUserRequest {
        identity_provider_link: IdentityProviderLink {
            display_name: Cow::Borrowed("name"),
            identity_provider_id: Cow::Borrowed("provider"),
            identity_provider_user_id: Cow::Borrowed("1"),
            user_id: Cow::Borrowed("user"),
            token: Cow::Borrowed(TOKEN),
        },
    };
    note("link", client.link_user(link).await.err());
    note(
        "google refresh",
        refresh_google_token(&google, &google_url, "id", "secret", "old")
            .await
            .err(),
    );
    note(
        "google exchange",
        exchange_code_for_tokens(&google, &google_url, "id", "secret", "uri", "code")
            .await
            .err(),
    );
    failures
}

#[tokio::test]
async fn no_answer_reaches_logs_or_errors_with_its_token() {
    let session = json!({
        "token": TOKEN,
        "refreshToken": TOKEN,
        "user": { "id": "user-id", "email": EMAIL },
    });
    let refusal = json!({
        "error": TOKEN,
        "error_reason": TOKEN,
        "error_description": format!("{TOKEN} of {EMAIL}"),
        "fieldErrors": {
            "user.email": [{
                "code": "[duplicate]user.email",
                "message": format!("{EMAIL} is taken, {TOKEN}"),
            }, { "code": format!("[invalid]{TOKEN}") }],
        },
        "generalErrors": [{ "code": TOKEN, "message": TOKEN }],
    });
    let oauth_refusal = json!({
        "error": "invalid_grant",
        "error_reason": TOKEN,
        "error_description": format!("{TOKEN} of {EMAIL}"),
    });
    let already_linked = json!({
        "fieldErrors": {
            "user": [{ "code": "[alreadyLinked]user", "message": format!("{TOKEN} of {EMAIL}") }],
        },
    });
    // Strings where another type belongs: the parser's message quotes them.
    let misshapen = json!({
        "token": "a",
        "refreshToken": "b",
        "access_token": "a",
        "refresh_token": "b",
        "expires_in": TOKEN,
        "user": TOKEN,
        "identityProviderLinks": TOKEN,
    });
    let not_an_object = json!(TOKEN);
    let answers = || {
        [
            (202, &session),
            (203, &session),
            (212, &session),
            (242, &session),
            (400, &refusal),
            (401, &refusal),
            (503, &session),
            (400, &oauth_refusal),
            (400, &already_linked),
            (200, &misshapen),
            (200, &not_an_object),
        ]
        .map(|(status, body)| ResponseTemplate::new(status).set_body_json(body))
    };

    let logs = CapturedLogs::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    // As in `oauth/test.rs`: hit the callsites, then recompute them here.
    for answer in answers() {
        failures(answer).await;
    }
    tracing::callsite::rebuild_interest_cache();

    let mut errors = Vec::new();
    for answer in answers() {
        errors.extend(failures(answer).await);
    }

    for (call, text) in &errors {
        assert!(!text.contains(TOKEN), "{call} kept the token: {text}");
        assert!(!text.contains(EMAIL), "{call} kept the email: {text}");
    }
    let logs = String::from_utf8(logs.0.lock().expect("log buffer").clone()).expect("utf-8 logs");
    let leaked = logs
        .lines()
        .find(|line| line.contains(TOKEN) || line.contains(EMAIL));
    assert_eq!(leaked, None);

    // What a reader needs is still there.
    assert!(logs.contains("203"), "{logs}");
    assert!(logs.contains("[duplicate]user.email"), "{logs}");
    assert!(
        errors
            .iter()
            .any(|(call, text)| *call == "passwordless" && text.contains("[duplicate]user.email")),
        "{errors:?}"
    );
}

#[tokio::test]
async fn a_failed_request_does_not_log_the_address_it_asked_about() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a free port");
    let address = listener.local_addr().expect("an address");
    drop(listener);

    let error = reqwest::Client::new()
        .get(format!("http://{address}/api/user?email={EMAIL}"))
        .send()
        .await
        .expect_err("nothing listens there");
    let reason = super::request_failure(&error);

    assert!(reason.starts_with("could not connect"), "{reason}");
    assert!(reason.contains("refused"), "{reason}");
    assert!(!reason.contains(EMAIL), "{reason}");
}

#[test]
fn a_google_id_token_that_cannot_be_read_is_not_quoted() {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

    let payload = URL_SAFE_NO_PAD.encode(json!({ "sub": [EMAIL], "email": EMAIL }).to_string());
    let not_text = URL_SAFE_NO_PAD.encode([0xff, 0xfe, b'x']);
    for token in [
        format!("header.{payload}.signature"),
        format!("header.{not_text}.signature"),
        "header.%%%.signature".to_owned(),
    ] {
        let error = decode_google_id_token(&token).expect_err("not a Google user");
        assert!(!format!("{error:?}").contains(EMAIL), "{error:?}");
    }
}

#[test]
fn only_codes_with_a_known_shape_are_kept() {
    assert_eq!(
        error_codes(
            r#"{"fieldErrors":{"userId":[{"code":"[invalid]userId"}]},"generalErrors":[{"code":"[LoginPreventedException]"}]}"#
        ),
        "[invalid]userId [LoginPreventedException]"
    );
    assert_eq!(
        error_codes(r#"{"error":"invalid_request","error_reason":"auth_code_not_found"}"#),
        "invalid_request auth_code_not_found"
    );
    assert_eq!(
        error_codes(r#"{"error":"invalid_grant","error_subtype":"invalid_rapt"}"#),
        "invalid_grant invalid_rapt"
    );
    for nothing in [
        "",
        "<html>",
        "[]",
        r#"{"error":{"message":"text"}}"#,
        r#"{"error":"Text with spaces"}"#,
        r#"{"generalErrors":[{"code":"[invalid]a@b"},{"code":"[]"},{"code":"plain"}]}"#,
    ] {
        assert_eq!(error_codes(nothing), "", "{nothing}");
    }
    assert!(!is_oauth_code(&"a".repeat(200)));
}

#[tokio::test]
async fn a_malformed_microsoft_key_set_is_not_quoted() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(TOKEN)))
        .mount(&server)
        .await;

    let Err(error) =
        fetch_microsoft_signing_keys(&UnauthedClient::new(), &server.uri(), "tenant").await
    else {
        panic!("a malformed answer is an error");
    };

    let error = format!("{error:?}");
    assert!(error.contains("failed to parse Microsoft"), "{error}");
    assert!(!error.contains(TOKEN), "{error}");
}
