//! The suggestion router over the Postgres-backed service.

mod support;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use rox_uuid::Uuid;
use model_user::UserContext;
use rootcause::Report;
use sqlx::PgPool;
use support::{OWNER, entity_suggestion, harness};
use tower::ServiceExt;
use {
    rox_authorization_core::models::InternalIdentityClaims,
    rox_authorization_core::models::RoxAuthorizationError,
    rox_authorization_core::models::ValidatedCredential,
    rox_authorization_core::ports::RoxAuthorizationService,
    rox_authorization_inbound::RoxAuthorizationState,
};
use {
    suggestions_inbound::router::SuggestionRouterState,
    suggestions_inbound::router::suggestion_router,
};

/// Every bearer token is the owner's own session.
#[derive(Clone)]
struct Owner;

impl RoxAuthorizationService for Owner {
    async fn authorize(&self, _: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Ok(UserContext {
            user_id: OWNER.to_owned(),
            fusion_user_id: "owner".to_owned(),
            ..Default::default()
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
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_person_themself_cannot_attach_a_draft(pool: PgPool) {
    let h = harness(pool, true).await;
    let session = h.session(OWNER, "suggestions").await;
    let suggestion = h
        .suggest(session, entity_suggestion("thread:reply"))
        .await
        .suggestion
        .unwrap();
    let app: Router = suggestion_router(SuggestionRouterState {
        service: Arc::new(h.service),
        authorization_state: RoxAuthorizationState::new(Arc::new(Owner)),
    });
    let response = app
        .oneshot(
            Request::put(format!("/suggestions/{}/draft", suggestion.id))
                .header("authorization", "Bearer owner")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "emailDraftId": Uuid::now_v7(),
                        "reason": "Drafted the reply",
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

/// The person's own session generates nothing, so it names no topics.
#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn the_person_themself_cannot_name_a_topic(pool: PgPool) {
    let h = harness(pool, true).await;
    h.session(OWNER, "suggestions").await;
    let app: Router = suggestion_router(SuggestionRouterState {
        service: Arc::new(h.service),
        authorization_state: RoxAuthorizationState::new(Arc::new(Owner)),
    });
    let response = app
        .oneshot(
            Request::put("/suggestions/topics")
                .header("authorization", "Bearer owner")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"key":"event:offsite","name":"Spring offsite"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
