use super::super::test::{request, router};
use super::*;
use serde_json::{Value, json};
use utoipa::OpenApi;

#[tokio::test]
async fn flow_routes_check_access_before_reading_routine_data() {
    let app = router(true);
    let path = format!("/scheduled-actions/{}/flow", rox_uuid::generate_uuid_v7());
    for (method, url, body) in [
        ("GET", path.clone(), Value::Null),
        (
            "PUT",
            path.clone(),
            json!({"expectedRevision":1,"expectedLayoutRevision":0,"positions":[]}),
        ),
        (
            "PUT",
            format!("{path}/program"),
            json!({"expectedRevision":1,"expectedLayoutRevision":0,"nodeIds":[]}),
        ),
    ] {
        let (status, _) = request(&app, method, &url, "stranger", body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, _) = request(
        &app,
        "PUT",
        &format!("{path}/program"),
        "owner",
        json!({"expectedRevision":1,"expectedLayoutRevision":0,"nodeIds":[],"update":{}}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn stale_layout_reports_both_counters_and_no_program_data() {
    let error = FlowConflict {
        expected_revision: 1,
        actual_revision: 2,
        expected_layout_revision: 3,
        actual_layout_revision: 0,
    };
    let response = ScheduledActionApiError::Service(error.into()).into_response();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        json!({
            "expectedRevision":1,"actualRevision":2,"expectedLayoutRevision":3,"actualLayoutRevision":0
        })
    );
}

#[test]
fn flow_openapi_permits_only_a_permutation() {
    let doc = serde_json::to_value(crate::swagger::ApiDoc::openapi()).unwrap();
    let order = &doc["components"]["schemas"]["FlowOrder"];
    assert_eq!(order["additionalProperties"], false);
    assert!(order["properties"]["nodeIds"].is_object());
    assert!(order["properties"].get("task").is_none());
    let path = &doc["paths"]["/scheduled-actions/{id}/flow/program"];
    assert_eq!(path["put"]["operationId"], "reorder_scheduled_action_flow");
}
