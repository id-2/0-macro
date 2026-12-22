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

    async fn relocate(
        &self,
        from_document_id: &str,
        node_id: &NodeId,
        to_document_id: &str,
        to_node_id: &NodeId,
    ) -> Result<Option<DocumentObject>, DocumentError> {
        let mut objects = self.0.lock().unwrap();
        let Some(id) = objects
            .values()
            .find(|object| object.document_id == from_document_id && &object.node_id == node_id)
            .map(|object| object.id)
        else {
            return Ok(None);
        };
        objects.retain(|other, object| {
            *other == id || object.document_id != to_document_id || &object.node_id != to_node_id
        });
        let object = objects.get_mut(&id).unwrap();
        object.document_id = to_document_id.to_owned();
        object.node_id = to_node_id.clone();
        Ok(Some(object.clone()))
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

fn move_request(document_id: &str, node_id: &str, to: &str) -> Request<Body> {
    with_jwt(Request::post(format!(
        "/{document_id}/objects/{node_id}/move"
    )))
    .header("content-type", "application/json")
    .body(Body::from(
        json!({ "toDocumentId": to, "toNodeId": node_id }).to_string(),
    ))
    .unwrap()
}

#[tokio::test]
async fn a_moved_block_keeps_its_permanent_link_and_replaces_a_deleted_one() {
    let (router, _, _) = objects_router();
    let (_, moving) = send(&router, register_request("doc-1", "block1", "task")).await;
    // A block deleted from doc-2 had been registered under the same node id.
    let (_, stale) = send(&router, register_request("doc-2", "block1", "quote")).await;

    let (status, moved) = send(&router, move_request("doc-1", "block1", "doc-2")).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["object"]["objectId"], moving["objectId"]);
    let (status, resolved) = send(
        &router,
        resolve_request(moving["objectId"].as_str().unwrap()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(resolved["documentId"], "doc-2");
    assert_eq!(resolved["kind"], "task");
    assert_eq!(
        send_status(
            &router,
            resolve_request(stale["objectId"].as_str().unwrap())
        )
        .await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn moving_an_unregistered_block_moves_nothing() {
    let (router, _, _) = objects_router();

    assert_eq!(
        send(&router, move_request("doc-1", "block1", "doc-2")).await,
        (StatusCode::OK, json!({ "object": null }))
    );
}

#[tokio::test]
async fn a_block_moves_only_into_a_document_the_caller_can_edit() {
    let (router, _, access) = objects_router();
    let (_, object) = send(&router, register_request("doc-1", "block1", "paragraph")).await;
    access.deny_document_access();

    assert_eq!(
        send_status(&router, move_request("doc-1", "block1", "doc-2")).await,
        StatusCode::NOT_FOUND
    );
    let (_, resolved) = send(
        &router,
        resolve_request(object["objectId"].as_str().unwrap()),
    )
    .await;
    assert_eq!(resolved["documentId"], "doc-1");
}

#[tokio::test]
async fn nothing_moves_into_a_deleted_document() {
    let (router, documents, _) = objects_router();
    let (_, object) = send(&router, register_request("doc-1", "block1", "paragraph")).await;
    *documents.deleted_document.lock().unwrap() = Some("doc-2".to_owned());

    assert_eq!(
        send_status(&router, move_request("doc-1", "block1", "doc-2")).await,
        StatusCode::NOT_FOUND
    );
    let (_, resolved) = send(
        &router,
        resolve_request(object["objectId"].as_str().unwrap()),
    )
    .await;
    assert_eq!(resolved["documentId"], "doc-1");
}

#[tokio::test]
async fn a_block_that_took_a_new_id_in_its_new_document_keeps_its_object() {
    let (router, _, _) = objects_router();
    let (_, object) = send(&router, register_request("doc-1", "block1", "paragraph")).await;
    let request = with_jwt(Request::post("/doc-1/objects/block1/move"))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "toDocumentId": "doc-2", "toNodeId": "block2" }).to_string(),
        ))
        .unwrap();

    let (status, moved) = send(&router, request).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["object"]["objectId"], object["objectId"]);
    assert_eq!(moved["object"]["nodeId"], "block2");
    let (_, again) = send(&router, register_request("doc-2", "block2", "paragraph")).await;
    assert_eq!(again["objectId"], object["objectId"]);
}
