use std::collections::HashMap;

use documents_core::document_object::{
    DocumentObject, DocumentObjectKind, DocumentObjectRegistry, NodeId,
};

use super::*;

/// An in-memory registry with the database's register-or-update semantics.
#[derive(Default)]
struct FakeDocumentObjects(Mutex<HashMap<Uuid, DocumentObject>>);

#[async_trait]
impl DocumentObjectRegistry for FakeDocumentObjects {
    async fn register(
        &self,
        document_id: &str,
        node_id: &NodeId,
        kind: DocumentObjectKind,
    ) -> Result<DocumentObject, DocumentError> {
        let mut objects = self.0.lock().unwrap();
        let object = match objects
            .values_mut()
            .find(|object| object.document_id == document_id && &object.node_id == node_id)
        {
            Some(object) => {
                object.kind = kind;
                object.clone()
            }
            None => {
                let object = DocumentObject {
                    id: Uuid::now_v7(),
                    document_id: document_id.to_owned(),
                    node_id: node_id.clone(),
                    kind,
                };
                objects.insert(object.id, object.clone());
                object
            }
        };
        Ok(object)
    }

    async fn get(&self, id: Uuid) -> Result<Option<DocumentObject>, DocumentError> {
        Ok(self.0.lock().unwrap().get(&id).cloned())
    }
}

fn objects_router() -> (Router, Arc<FakeDocumentService>, FakeEntityAccessService) {
    let (mut state, documents, access, _) = test_state(NonUserOwners::Disabled);
    state.document_objects = Arc::new(FakeDocumentObjects::default());
    (router_for(state), documents, access)
}

fn register_request(document_id: &str, node_id: &str, kind: &str) -> Request<Body> {
    with_jwt(Request::put(format!("/{document_id}/objects/{node_id}")))
        .header("content-type", "application/json")
        .body(Body::from(json!({ "kind": kind }).to_string()))
        .unwrap()
}

fn resolve_request(object_id: &str) -> Request<Body> {
    with_jwt(Request::get(format!("/objects/{object_id}")))
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn a_registered_block_keeps_its_id_and_resolves_to_its_document() {
    let (router, _, _) = objects_router();

    let (status, first) = send(
        &router,
        register_request("doc-1", "V1StGXR8_Z5", "paragraph"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, converted) = send(&router, register_request("doc-1", "V1StGXR8_Z5", "task")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(converted["objectId"], first["objectId"]);

    let object_id = first["objectId"].as_str().unwrap();
    assert_eq!(
        send(&router, resolve_request(object_id)).await,
        (
            StatusCode::OK,
            json!({
                "objectId": object_id,
                "documentId": "doc-1",
                "nodeId": "V1StGXR8_Z5",
                "kind": "task",
            })
        )
    );
}

#[tokio::test]
async fn a_permanent_link_shows_nothing_to_someone_who_cannot_view_the_document() {
    let (router, documents, access) = objects_router();
    let (_, object) = send(&router, register_request("doc-1", "block1", "quote")).await;

    *documents.document_owner.lock().unwrap() =
        Some(Owner::from_principal_str("macro|different-owner@example.com").unwrap());
    access.deny_document_access();
    let response = router
        .clone()
        .oneshot(resolve_request(object["objectId"].as_str().unwrap()))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8_lossy(&body);
    assert!(
        !body.contains("doc-1") && !body.contains("block1"),
        "{body}"
    );
    // Indistinguishable from a link that names no object.
    let missing = router
        .clone()
        .oneshot(resolve_request(&Uuid::now_v7().to_string()))
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(access.document_access_calls()[0].entity_id, "doc-1");
}

#[tokio::test]
async fn only_editors_register_blocks() {
    let (router, documents, access) = objects_router();
    *documents.document_owner.lock().unwrap() =
        Some(Owner::from_principal_str("macro|different-owner@example.com").unwrap());
    access.deny_document_access();

    assert_eq!(
        send_status(&router, register_request("doc-1", "block1", "paragraph")).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn unknown_objects_and_invalid_blocks_are_refused() {
    let (router, _, _) = objects_router();

    assert_eq!(
        send_status(&router, resolve_request(&Uuid::now_v7().to_string())).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send_status(
            &router,
            register_request("doc-1", "not%20a%20node", "paragraph")
        )
        .await,
        StatusCode::BAD_REQUEST
    );
    assert!(
        send_status(&router, register_request("doc-1", "block1", "contact"))
            .await
            .is_client_error()
    );
}
