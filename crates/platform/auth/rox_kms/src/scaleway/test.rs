use p256::SecretKey;
use p256::pkcs8::{EncodePublicKey, LineEnding};
use serde_json::{Value, json};
use wiremock::matchers::{any, body_json, header, method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use super::*;
use crate::purpose::{ContextKey, Purpose};
use crate::types::SchemeVersion;

const KEY: &str = "11111111-2222-3333-4444-555555555555";
const ROOT: &str = "/key-manager/v1alpha1/regions/fr-par/keys/11111111-2222-3333-4444-555555555555";

const PURPOSE: Purpose = Purpose::new("probe");
const OWNER: ContextKey = ContextKey::new("owner-id");

fn context(owner: &str) -> EncryptionContext {
    EncryptionContext::new(PURPOSE, SchemeVersion::new(1), &[(OWNER, owner)]).unwrap()
}

fn key() -> KmsKeyId {
    KmsKeyId::new(KEY.to_owned()).unwrap()
}

fn client(server: &MockServer) -> ScalewayKms {
    ScalewayKms::at(&server.uri(), ScalewayRegion::FrPar, "test-token").unwrap()
}

/// Seals by echoing the request, and opens only under the same associated data.
struct Vault;

impl Respond for Vault {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        if request.url.path().ends_with("/encrypt") {
            return ResponseTemplate::new(200).set_body_json(json!({
                "key_id": KEY,
                "ciphertext": STANDARD.encode(&request.body),
            }));
        }
        let sealed = decode(body["ciphertext"].as_str().unwrap()).unwrap();
        let sealed: Value = serde_json::from_slice(&sealed).unwrap();
        if sealed["associated_data"] != body["associated_data"] {
            return ResponseTemplate::new(400);
        }
        ResponseTemplate::new(200).set_body_json(json!({ "plaintext": sealed["plaintext"] }))
    }
}

async fn vault() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(Vault)
        .mount(&server)
        .await;
    server
}

#[test]
fn associated_data_is_the_whole_context_and_never_changes() {
    let expected: &[u8] = b"rox-kms-context-v1\
        \x00\x00\x00\x05probe\x00\x00\x00\x02\x00\x01\
        \x00\x00\x00\x18macro:encryption-version\x00\x00\x00\x011\
        \x00\x00\x00\x0emacro:owner-id\x00\x00\x00\x01a\
        \x00\x00\x00\x0dmacro:purpose\x00\x00\x00\x05probe";

    assert_eq!(associated_data(&context("a")), expected);
}

#[test]
fn unmigrated_context_binds_its_kms_map_not_its_own_associated_data() {
    let unmigrated = |owner: &str| {
        EncryptionContext::unmigrated(
            PURPOSE,
            SchemeVersion::new(1),
            [("owner".to_owned(), owner.to_owned())].into(),
            Some(b"fixed".to_vec()),
        )
        .unwrap()
    };

    assert_ne!(
        associated_data(&unmigrated("a")),
        associated_data(&unmigrated("b"))
    );
}

#[test]
fn purpose_is_bound_when_an_unmigrated_map_names_none() {
    let unmigrated = |purpose: &'static str| {
        EncryptionContext::unmigrated(
            Purpose::new(purpose),
            SchemeVersion::new(1),
            [("owner".to_owned(), "a".to_owned())].into(),
            None,
        )
        .unwrap()
    };

    assert_ne!(
        associated_data(&unmigrated("one")),
        associated_data(&unmigrated("two"))
    );
}

#[tokio::test]
async fn encrypt_sends_the_token_and_context_and_records_the_region() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(format!("{ROOT}/encrypt")))
        .and(header("x-auth-token", "test-token"))
        .and(body_json(json!({
            "plaintext": STANDARD.encode(b"secret"),
            "associated_data": STANDARD.encode(associated_data(&context("a"))),
        })))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "key_id": KEY, "ciphertext": "c2VhbGVk" })),
        )
        .expect(1)
        .mount(&server)
        .await;

    let (ciphertext, recorded) = client(&server)
        .encrypt(&key(), &context("a"), &Plaintext::new(b"secret".to_vec()))
        .await
        .unwrap();

    assert_eq!(ciphertext.as_bytes(), b"sealed");
    assert_eq!(recorded.as_str(), format!("scw:fr-par:{KEY}"));
}

#[tokio::test]
async fn an_empty_ciphertext_is_never_returned_for_storage() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "key_id": KEY, "ciphertext": "" })),
        )
        .mount(&server)
        .await;

    let result = client(&server)
        .generate_data_key(&key(), &context("a"))
        .await;

    assert!(result.is_err());
}

#[tokio::test]
async fn decrypt_accepts_the_recorded_id_and_refuses_another_owner() {
    let server = vault().await;
    let kms = client(&server);
    let (ciphertext, recorded) = kms
        .encrypt(&key(), &context("a"), &Plaintext::new(b"secret".to_vec()))
        .await
        .unwrap();
    let recorded = KmsKeyId::from(recorded);

    let opened = kms
        .decrypt(&recorded, &ciphertext, &context("a"))
        .await
        .unwrap();
    let refused = kms
        .decrypt(&recorded, &ciphertext, &context("b"))
        .await
        .unwrap_err();

    assert_eq!(opened.expose(), b"secret");
    assert!(!refused.is_retryable());
    assert!(!refused.is_invalid_ciphertext());
}

#[tokio::test]
async fn data_key_is_wrapped_under_the_context_and_usable() {
    let server = vault().await;
    let kms = client(&server);

    let first = kms.generate_data_key(&key(), &context("a")).await.unwrap();
    let second = kms.generate_data_key(&key(), &context("a")).await.unwrap();

    let wrapped = kms
        .decrypt(&key(), &first.ciphertext, &context("a"))
        .await
        .unwrap();
    let other = kms
        .decrypt(&key(), &second.ciphertext, &context("a"))
        .await
        .unwrap();
    assert_ne!(wrapped.expose(), other.expose());
    let sealed = first.plaintext.seal(b"aad", b"value").unwrap();
    let reopened = DataKey::from_bytes(wrapped.expose()).unwrap();
    let value = reopened
        .open(b"aad", &sealed.nonce, &sealed.ciphertext)
        .unwrap();
    assert_eq!(value.expose(), b"value");
}

#[tokio::test]
async fn throttling_and_outages_are_retried_then_reported_retryable() {
    for status in [408, 429, 503] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status))
            .expect(3)
            .mount(&server)
            .await;

        let error = client(&server)
            .encrypt(&key(), &context("a"), &Plaintext::new(b"x".to_vec()))
            .await
            .unwrap_err();

        assert!(error.is_retryable(), "{status}");
    }
}

#[tokio::test]
async fn a_retry_that_succeeds_is_a_success() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(Vault)
        .mount(&server)
        .await;

    client(&server)
        .encrypt(&key(), &context("a"), &Plaintext::new(b"x".to_vec()))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_long_retry_after_is_not_waited_out() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "30"))
        .expect(1)
        .mount(&server)
        .await;

    let error = client(&server)
        .encrypt(&key(), &context("a"), &Plaintext::new(b"x".to_vec()))
        .await
        .unwrap_err();

    assert!(error.is_retryable());
}

#[tokio::test]
async fn refusals_are_not_retried_and_redirects_are_not_followed() {
    for status in [302, 400, 403, 404] {
        let server = MockServer::start().await;
        Mock::given(path("/elsewhere"))
            .and(any())
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status).insert_header("location", "/elsewhere"))
            .expect(1)
            .mount(&server)
            .await;

        let error = client(&server)
            .encrypt(&key(), &context("a"), &Plaintext::new(b"x".to_vec()))
            .await
            .unwrap_err();

        assert!(!error.is_retryable(), "{status}");
    }
}

#[tokio::test]
async fn an_id_that_is_not_a_key_of_this_region_is_never_sent() {
    let server = MockServer::start().await;
    let kms = client(&server);

    for id in [
        "alias/probe",
        "../../../secrets",
        "11111111-2222-3333-4444-55555555555/",
        "scw:nl-ams:11111111-2222-3333-4444-555555555555",
        "arn:aws:kms:eu-west-1:1:key/11111111-2222-3333-4444-555555555555",
    ] {
        let id = KmsKeyId::new(id.to_owned()).unwrap();
        let result = kms
            .encrypt(&id, &context("a"), &Plaintext::new(b"x".to_vec()))
            .await;
        assert!(result.is_err(), "{id}");
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn signing_returns_der_and_rejects_other_shapes() {
    let digest = [7_u8; 32];
    for (signature, accepted) in [
        (vec![0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x02], true),
        (vec![0x30, 0x02, 0x01, 0x00], false),
        // Zero, padded and negative scalars.
        (vec![0x30, 0x06, 0x02, 0x01, 0x00, 0x02, 0x01, 0x02], false),
        (
            vec![0x30, 0x07, 0x02, 0x02, 0x00, 0x01, 0x02, 0x01, 0x02],
            false,
        ),
        (vec![0x30, 0x06, 0x02, 0x01, 0x80, 0x02, 0x01, 0x02], false),
        (vec![0x30; 64], false),
        (vec![0x01; 64], false),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(format!("{ROOT}/sign")))
            .and(body_json(json!({ "digest": STANDARD.encode(digest) })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "signature": STANDARD.encode(&signature),
            })))
            .mount(&server)
            .await;

        let result = client(&server).sign_digest(&key(), &digest).await;

        assert_eq!(result.ok(), accepted.then_some(signature));
    }
}

#[tokio::test]
async fn public_key_turns_a_p256_pem_into_der_and_refuses_anything_else() {
    let public = SecretKey::from_slice(&[1; 32]).unwrap().public_key();
    let pem = public.to_public_key_pem(LineEnding::LF).unwrap();
    let not_a_key = "-----BEGIN PUBLIC KEY-----\nZGVy\n-----END PUBLIC KEY-----\n";
    for (pem, accepted) in [(pem.as_str(), true), (not_a_key, false)] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!("{ROOT}/public-key")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "pem": pem })))
            .mount(&server)
            .await;

        let result = client(&server).public_key(&key()).await;

        let expected = public.to_public_key_der().unwrap().into_vec();
        assert_eq!(result.ok(), accepted.then(|| (expected, KEY.to_owned())));
    }
}

#[test]
fn a_plain_http_api_url_is_refused() {
    assert!(matches!(
        ScalewayKms::secure("http://stand-in.test", ScalewayRegion::FrPar, "test-token"),
        Err(ScalewayConfigError::InsecureApiUrl)
    ));
    assert!(ScalewayKms::new(ScalewayRegion::FrPar, "test-token").is_ok());
}

#[test]
fn a_blank_secret_or_unknown_region_fails_to_build() {
    assert!(matches!(
        ScalewayKms::new(ScalewayRegion::FrPar, "  "),
        Err(ScalewayConfigError::MalformedSecretKey)
    ));
    assert!(matches!(
        "eu-west-1".parse::<ScalewayRegion>(),
        Err(ScalewayConfigError::UnknownRegion)
    ));
}
