use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::Request;
use rootcause::Report;
use rox_authorization_core::models::{
    BotActingUserClaims, BotAuthentication, BotScope, CredentialOrigin, InternalIdentityClaims,
    RoxAuthorizationError, ValidatedCredential,
};
use rox_db_migrator::ROX_DB_MIGRATIONS;
use serde_json::{Value, json};
use shared_types::user::UserContext;
use tower::ServiceExt;

use super::*;

const DOLLAR: i64 = 1_000_000;

/// The bearer is the user's name, whose credential is an API key when `key:`
/// comes before it.
#[derive(Clone)]
struct ByName;

impl RoxAuthorizationService for ByName {
    async fn authorize(&self, name: &str) -> Result<UserContext, Report<RoxAuthorizationError>> {
        Ok(UserContext {
            user_id: format!("macro|{name}@example.com"),
            ..Default::default()
        })
    }

    async fn authorize_identity(
        &self,
        bearer: &str,
    ) -> Result<ValidatedCredential, Report<RoxAuthorizationError>> {
        let key = bearer.strip_prefix("key:");
        let user = self.authorize(key.unwrap_or(bearer)).await?;
        let mut credential = ValidatedCredential::session(user);
        if key.is_some() {
            credential.origin = CredentialOrigin::UserApiKey;
        }
        Ok(credential)
    }

    async fn authorize_bot(
        &self,
        _: &str,
        _: BotScope,
        _: Option<BotActingUserClaims>,
    ) -> Result<BotAuthentication, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }

    async fn authorize_internal(
        &self,
        _: &str,
        _: InternalIdentityClaims,
    ) -> Result<Option<UserContext>, Report<RoxAuthorizationError>> {
        Err(Report::new(RoxAuthorizationError::InvalidCredentials))
    }
}

#[derive(Clone, FromRef)]
struct AppState {
    db: PgPool,
    authorization: RoxAuthorizationState<ByName>,
}

/// Two teams, `ours` and `theirs`, each with an admin and a member.
async fn app(pool: &PgPool) -> Router {
    sqlx::raw_sql(
        r#"
        CREATE TEMP TABLE person ON COMMIT DROP AS
            SELECT name, team, role, md5(name)::uuid AS account, 'macro|' || name || '@example.com' AS id
            FROM (VALUES ('admin', 'ours', 'admin'), ('member', 'ours', 'member'),
                         ('chief', 'theirs', 'admin'), ('outsider', 'theirs', 'member'))
                AS person (name, team, role);
        INSERT INTO rox_user (id, username, email, stripe_customer_id)
            SELECT account, name, name || '@example.com', name FROM person;
        INSERT INTO "User" (id, email, rox_user_id)
            SELECT id, name || '@example.com', account FROM person;
        INSERT INTO team (id, name, owner_id)
            SELECT md5(team)::uuid, team, id FROM person WHERE role = 'admin';
        INSERT INTO team_user (user_id, team_id, team_role)
            SELECT id, md5(team)::uuid, role::team_role FROM person;
        "#,
    )
    .execute(pool)
    .await
    .unwrap();
    router::<ByName, _>().with_state(AppState {
        db: pool.clone(),
        authorization: RoxAuthorizationState::new(Arc::new(ByName)),
    })
}

/// The status and body of the answer to `bearer`: a change to `size`, or a
/// read without one.
async fn send(app: &Router, bearer: &str, size: Option<Value>) -> (StatusCode, Value) {
    let method = if size.is_some() { "PUT" } else { "GET" };
    let request = Request::builder()
        .method(method)
        .uri("/team/bot-limits")
        .header("authorization", format!("Bearer {bearer}"))
        .header("content-type", "application/json")
        .body(size.map_or(Body::empty(), |size| Body::from(size.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn refused(answer: &(StatusCode, Value), status: StatusCode, code: &str) {
    assert_eq!((answer.0, &answer.1["code"]), (status, &json!(code)));
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn only_a_teams_admin_in_person_sets_its_limits(pool: PgPool) {
    let app = app(&pool).await;
    let ten = Some(json!({ "limitMicros": 10 * DOLLAR }));

    for size in [None, ten.clone()] {
        let answer = send(&app, "member", size).await;
        refused(&answer, StatusCode::FORBIDDEN, "not_team_admin");
    }
    let by_key = send(&app, "key:admin", ten.clone()).await;
    refused(&by_key, StatusCode::FORBIDDEN, "person_only");
    let (status, unchanged) = send(&app, "key:admin", None).await;
    assert_eq!(status, StatusCode::OK, "a program may read what holds");
    assert_eq!(unchanged.get("limitMicros"), None);

    let (status, set) = send(&app, "admin", ten).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(set["limitMicros"], json!(10 * DOLLAR));
    assert_eq!(send(&app, "admin", None).await.1, set);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn an_admin_reaches_only_their_own_team_and_not_above_the_platform(pool: PgPool) {
    let app = app(&pool).await;
    let for_member = |name: &str, dollars: i64| {
        Some(json!({
            "userId": format!("macro|{name}@example.com"),
            "limitMicros": dollars * DOLLAR,
        }))
    };

    let answer = send(&app, "admin", for_member("outsider", 1)).await;
    refused(&answer, StatusCode::NOT_FOUND, "not_in_team");

    let (_, before) = send(&app, "admin", None).await;
    let allowed = before["allowedMicros"].as_i64().unwrap();
    let above = allowed / DOLLAR + 1;
    for size in [
        for_member("member", above),
        Some(json!({ "limitMicros": above * DOLLAR })),
    ] {
        let answer = send(&app, "admin", size).await;
        refused(&answer, StatusCode::BAD_REQUEST, "limit_out_of_range");
        assert_eq!(answer.1["allowedMicros"], json!(allowed));
    }

    // Neither refusal, nor what one team sets, changes the other's.
    let (status, _) = send(&app, "admin", for_member("member", 5)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, theirs) = send(&app, "chief", None).await;
    let people: Vec<_> = theirs["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            (
                member["userId"].as_str().unwrap(),
                member.get("limitMicros"),
            )
        })
        .collect();
    assert_eq!(
        people,
        [
            ("macro|chief@example.com", None),
            ("macro|outsider@example.com", None)
        ]
    );
}

/// The app tells a member and a mistyped amount apart by these.
#[test]
fn each_refusal_has_its_status_and_code() {
    for (error, status, code, allowed) in [
        (
            TeamLimitError::NotAdmin,
            StatusCode::FORBIDDEN,
            TeamBotLimitErrorCode::NotTeamAdmin,
            None,
        ),
        (
            TeamLimitError::NotMember,
            StatusCode::NOT_FOUND,
            TeamBotLimitErrorCode::NotInTeam,
            None,
        ),
        (
            TeamLimitError::OutOfRange {
                allowed_micros: 50_000_000,
            },
            StatusCode::BAD_REQUEST,
            TeamBotLimitErrorCode::LimitOutOfRange,
            Some(50_000_000),
        ),
        (
            TeamLimitError::Store(sqlx::Error::PoolClosed),
            StatusCode::INTERNAL_SERVER_ERROR,
            TeamBotLimitErrorCode::Unavailable,
            None,
        ),
    ] {
        let Refusal(answered, body) = error.into();
        assert_eq!(
            (answered, body.code, body.allowed_micros),
            (status, code, allowed)
        );
    }
}
