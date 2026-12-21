use super::*;
use scheduled_action_core::service::test::service_with_sponsorship;

#[tokio::test]
async fn sponsorship_endpoints_require_responsible_owner_in_direct_session_and_expose_openapi() {
    let schema = serde_json::to_value(crate::swagger::ApiDoc::openapi()).unwrap();
    assert!(!schema["paths"]["/scheduled-actions/{id}/sponsorship"]["get"].is_null());
    assert!(!schema["paths"]["/scheduled-actions/{id}/sponsorship/confirm"]["post"].is_null());
    assert!(!schema["paths"]["/scheduled-actions/{id}/sponsorship/revoke"]["post"].is_null());
    assert!(!schema["components"]["schemas"]["SponsorshipView"].is_null());

    let (svc, _) = service_with_sponsorship(true);
    let app = router_with(svc.clone(), FakeEntityAccessService::owner_only());
    let (status, created) =
        request(&app, "POST", "/scheduled-actions", "owner", cron_action()).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_str().unwrap();
    assert_eq!(created["enabled"], json!(false));

    let view_url = format!("/scheduled-actions/{id}/sponsorship");
    let confirm_url = format!("/scheduled-actions/{id}/sponsorship/confirm");
    let revoke_url = format!("/scheduled-actions/{id}/sponsorship/revoke");

    // Agent/routine tokens and code-execution/internal callers cannot view, confirm, or revoke.
    for token in ["agent", "routine"] {
        assert_eq!(
            request(&app, "GET", &view_url, token, Value::Null).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            request(
                &app,
                "POST",
                &confirm_url,
                token,
                json!({"ceilingMicroUsd": 1_000_000})
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            request(&app, "POST", &revoke_url, token, Value::Null)
                .await
                .0,
            StatusCode::FORBIDDEN
        );
    }

    let code_exec = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(&confirm_url)
                .header(header::AUTHORIZATION, "Bearer owner")
                .header(rox_authorization_inbound::CODE_EXECUTION_HEADER, "1")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"ceilingMicroUsd":1000000}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(code_exec.status(), StatusCode::FORBIDDEN);

    let (status, body) = request(&app, "GET", &view_url, "owner", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], json!("unconfirmed"));
    assert_eq!(body["pauseReason"], json!("missing_consent"));

    let (status, _) = request(
        &app,
        "POST",
        &confirm_url,
        "owner",
        json!({"ceilingMicroUsd": 0}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, confirmed) = request(
        &app,
        "POST",
        &confirm_url,
        "owner",
        json!({"ceilingMicroUsd": 5_000_000}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(confirmed["status"], json!("confirmed"));
    assert_eq!(confirmed["termsVersion"], json!(1));

    // The owner's API key pays for an ordinary routine as they do.
    let (status, _) = request(&app, "GET", &view_url, "key", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let (status, confirmed) = request(
        &app,
        "POST",
        &confirm_url,
        "key",
        json!({"ceilingMicroUsd": 6_000_000}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(confirmed["termsVersion"], json!(2));

    let (status, revoked) = request(&app, "POST", &revoke_url, "owner", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(revoked["status"], json!("revoked"));
    assert_eq!(revoked["pauseReason"], json!("consent_revoked"));
}
