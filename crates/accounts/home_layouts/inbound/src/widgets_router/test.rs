use std::sync::Mutex;

use axum::body::{Body, to_bytes};
use axum::http::Request;
use home_layouts_core::models::HomeLayoutError;
use model_user::UserContext;
use rootcause::Report;
use rox_authorization_core::models::{
    InternalIdentityClaims, RoxAuthorizationError, ValidatedCredential,
};
use rox_user_id::user_id::RoxUserIdStr;
use serde_json::{Value, json};
use tower::ServiceExt as _;

use super::*;

const USER_ID: &str = "macro|first@example.com";

/// Admits the one token `valid`, as the user above.
#[derive(Clone)]
struct FakeAuthorization;

impl RoxAuthorizationService for FakeAuthorization {
    async fn authorize(&self, jwt: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        if jwt != "valid" {
            return Err(Report::new(RoxAuthorizationError::InvalidCredentials));
        }
        Ok(UserContext {
            user_id: USER_ID.to_owned(),
            fusion_user_id: "fusion-first".to_owned(),
            permissions: None,
            organization_id: None,
        })
    }

    async fn authorize_identity(
        &self,
        jwt: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        self.authorize(jwt).await.map(ValidatedCredential::session)
    }

    async fn authorize_internal(
        &self,
        _provided_key: &str,
        _claims: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

/// Validates as the real service does and notes whose call each was.
#[derive(Default)]
struct FakeService {
    callers: Mutex<Vec<String>>,
}

impl FakeService {
    fn note(&self, user_id: &RoxUserIdStr<'_>) {
        self.callers
            .lock()
            .unwrap()
            .push(user_id.as_ref().to_string());
    }
}

impl HomeWidgetsService for FakeService {
    async fn read(&self, user_id: &RoxUserIdStr<'_>) -> Result<HomeWidgets, HomeLayoutError> {
        self.note(user_id);
        Ok(HomeWidgets::default())
    }

    async fn change(
        &self,
        user_id: &RoxUserIdStr<'_>,
        patch: HomeWidgetSettingsPatch,
    ) -> Result<HomeWidgetSettings, HomeLayoutError> {
        patch.validate()?;
        self.note(user_id);
        Ok(HomeWidgetSettings::default())
    }

    async fn record(
        &self,
        user_id: &RoxUserIdStr<'_>,
        report: HomeSurfaceReport,
    ) -> Result<(), HomeLayoutError> {
        report.validate()?;
        self.note(user_id);
        Ok(())
    }
}

async fn call(
    service: &Arc<FakeService>,
    token: Option<&str>,
    method: &str,
    path: &str,
    body: Value,
) -> (StatusCode, Value) {
    let router: Router = home_widgets_router(HomeWidgetsRouterState::new(
        service.clone(),
        RoxAuthorizationState::new(Arc::new(FakeAuthorization)),
    ));
    let mut request = Request::builder()
        .uri(path)
        .method(method)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let request = request.body(Body::from(body.to_string())).unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn a_person_reads_and_changes_their_own_settings() {
    let service = Arc::new(FakeService::default());

    let (status, body) = call(&service, Some("valid"), "GET", "/home-widgets", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["settings"]["mail"]["needsReply"], true);
    assert_eq!(body["settings"]["tracking"]["actions"], false);

    let patch = json!({"mail": {"rows": 3}});
    let (status, _) = call(&service, Some("valid"), "PATCH", "/home-widgets", patch).await;
    assert_eq!(status, StatusCode::OK);

    let report = json!({"surface": "browser", "widgets": [{"id": "mail-assistant"}]});
    let path = "/home-widgets/report";
    let (status, _) = call(&service, Some("valid"), "POST", path, report).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    assert_eq!(*service.callers.lock().unwrap(), [USER_ID; 3]);
}

#[tokio::test]
async fn nobody_else_gets_in_and_a_bad_value_is_refused() {
    let service = Arc::new(FakeService::default());

    for token in [None, Some("other")] {
        let (status, _) = call(&service, token, "GET", "/home-widgets", json!({})).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let patch = json!({"mail": {"rows": 11}});
    let (status, _) = call(&service, Some("valid"), "PATCH", "/home-widgets", patch).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    assert!(service.callers.lock().unwrap().is_empty());
}
