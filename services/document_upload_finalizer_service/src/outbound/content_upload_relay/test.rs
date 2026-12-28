use std::time::Duration;

use document_storage_service_client::DocumentStorageServiceClient;
use model_owner::Owner;
use serde_json::json;
use shared_types::document::DocumentBasic;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

use super::ContentUploadRelay;

const DOCUMENT_ID: &str = "01a0914f-1fde-7873-80ba-6eef315d3b50";

fn relay(server: &MockServer) -> ContentUploadRelay {
    ContentUploadRelay::new(DocumentStorageServiceClient::new(
        "internal-key".into(),
        server.uri(),
    ))
}

fn key(name: &str) -> String {
    format!("macro|owner@example.com/{DOCUMENT_ID}/{name}")
}

async fn document_is(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/internal/documents/{DOCUMENT_ID}/basic")))
        .respond_with(response)
        .mount(server)
        .await;
}

fn pdf() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(DocumentBasic {
        document_id: DOCUMENT_ID.to_string(),
        document_name: "Report".to_string(),
        owner: Owner::from_principal_str("macro|owner@example.com").unwrap(),
        file_type: Some("pdf".to_string()),
        sub_type: None,
        branched_from_id: None,
        branched_from_version_id: None,
        document_family_id: None,
        project_id: None,
        deleted_at: None,
    })
}

fn publishes(version: &str, answer: u16, times: u64) -> Mock {
    Mock::given(method("POST"))
        .and(path(format!(
            "/internal/documents/{DOCUMENT_ID}/content-uploaded"
        )))
        .and(body_json(
            json!({"file_type": "pdf", "document_version_id": version}),
        ))
        .respond_with(ResponseTemplate::new(answer))
        .expect(times)
}

#[tokio::test]
async fn an_uploaded_version_is_relayed_with_its_type_and_version() {
    let server = MockServer::start().await;
    document_is(&server, pdf()).await;
    publishes("789", 200, 1).mount(&server).await;

    relay(&server).relay(&key("789")).await.unwrap();
}

#[tokio::test]
async fn objects_without_document_content_are_not_relayed() {
    let server = MockServer::start().await;

    for key in [key("original.docx"), key("upgraded.docx"), "?".to_owned()] {
        relay(&server).relay(&key).await.unwrap();
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_document_deleted_meanwhile_does_not_hold_the_queue() {
    let server = MockServer::start().await;
    document_is(&server, ResponseTemplate::new(404)).await;

    relay(&server).relay(&key("789")).await.unwrap();
}

#[tokio::test]
async fn a_refused_relay_fails_so_the_message_is_delivered_again() {
    let server = MockServer::start().await;
    document_is(&server, pdf()).await;
    publishes("789", 503, 1).mount(&server).await;

    assert!(relay(&server).relay(&key("789")).await.is_err());
}

#[tokio::test]
async fn a_relay_without_an_answer_gives_up() {
    let server = MockServer::start().await;
    document_is(&server, pdf().set_delay(Duration::from_secs(60))).await;
    let mut relay = relay(&server);
    relay.timeout = Duration::from_millis(100);

    assert!(relay.relay(&key("789")).await.is_err());
}
