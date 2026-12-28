//! A refused request must read exactly like a request for an item that does
//! not exist: same status, same body, no value work and no audit entry.
use super::*;
use crate::test_support::fakes::{FakeAvailability, FakeRepository, NoSetup};
use passwords_core::ports::NoVaultChanges;
use passwords_outbound::openbao::UnavailableProvider;
use rox_user_id::{cowlike::CowLike, user_id::RoxUserIdStr};
use std::sync::atomic::Ordering;

/// The fixture authorization signs every `session` request in as this user.
const CALLER: &str = "macro|synthetic@example.test";
const CREATOR: &str = "macro|creator@example.com";
// `routes()` addresses this team and this item.
const TEAM: TeamId = TeamId(Uuid::from_u128(1));
const OTHER_TEAM: TeamId = TeamId(Uuid::from_u128(9));
const ITEM: ItemId = ItemId(Uuid::from_u128(2));

/// A committed item of `TEAM` created by `CREATOR`, at version 1.
fn record(grants: serde_json::Value) -> Record {
    let now = chrono::Utc::now();
    serde_json::from_value(serde_json::json!({
        "user_id": CREATOR, "grants": grants, "deleting": false, "revision": 1, "totp_key_id": null,
        "metadata": {"id": ITEM, "teamId": TEAM, "name": "Private credential", "kind": "login",
            "url": null, "folderId": null, "favorite": false, "version": 1, "hasTotp": false,
            "shared": false, "shareCount": 0, "createdAt": now, "updatedAt": now, "lastUsedAt": null}
    }))
    .unwrap()
}

fn values(password: &str) -> SecretValues {
    SecretValues {
        username: SecretString("private-account-marker".into()),
        password: SecretString(password.into()),
        notes: SecretString(String::new()),
        fields: vec![],
    }
}

fn creator() -> Actor {
    Actor {
        user_id: RoxUserIdStr::parse_from_str(CREATOR).unwrap().into_owned(),
    }
}

async fn send(
    app: &Router,
    token: Option<&str>,
    method: &str,
    path: &str,
    body: serde_json::Value,
) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("x-rox-passwords", "1")
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    assert_eq!(response.headers()[CACHE_CONTROL], "private, no-store");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 262144).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

/// The session caller's answer on every route of `ITEM`.
async fn item_answers(app: &Router) -> Vec<(String, StatusCode, String)> {
    let item = ITEM.0.to_string();
    let mut answers = Vec::new();
    for (method, path, body) in routes() {
        if !path.contains(&item) {
            continue;
        }
        let (status, body) = send(app, Some("session"), method, &path, body).await;
        answers.push((format!("{method} {path}"), status, body));
    }
    assert_eq!(answers.len(), 23);
    answers
}

#[tokio::test]
async fn a_member_of_another_team_cannot_tell_an_item_from_a_missing_one() {
    let (app, repository, provider) = vault_app(true);
    repository
        .memberships
        .lock()
        .unwrap()
        .insert(CALLER.into(), vec![OTHER_TEAM]);
    let missing = item_answers(&app).await;
    for (route, status, body) in &missing {
        let expected = if route.starts_with("HEAD") {
            ""
        } else {
            r#"{"code":"not_found"}"#
        };
        assert_eq!(
            (*status, body.as_str()),
            (StatusCode::NOT_FOUND, expected),
            "{route}"
        );
    }

    // The item exists and its own team shares it with every member.
    let team_grant =
        serde_json::json!([{"kind":"team","id":TEAM.0.to_string(),"permission":"edit"}]);
    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(team_grant));
    provider.stored.lock().unwrap().insert(
        ITEM.0,
        (1, Uuid::now_v7(), values("private-password-marker")),
    );
    assert_eq!(item_answers(&app).await, missing);

    for (method, path, body) in [
        (
            "GET",
            format!("/teams/{}/items", TEAM.0),
            serde_json::json!({}),
        ),
        (
            "POST",
            format!("/teams/{}/items/match", TEAM.0),
            serde_json::json!({"names":["private credential"]}),
        ),
        (
            "GET",
            format!("/teams/{}/folders", TEAM.0),
            serde_json::json!({}),
        ),
    ] {
        let answer = send(&app, Some("session"), method, &path, body).await;
        assert_eq!(
            answer,
            (StatusCode::NOT_FOUND, r#"{"code":"not_found"}"#.to_owned())
        );
    }
    // The caller's own team list never names the other team.
    assert_eq!(
        send(
            &app,
            Some("session"),
            "GET",
            "/teams",
            serde_json::json!({})
        )
        .await,
        (StatusCode::OK, format!(r#"["{}"]"#, OTHER_TEAM.0))
    );
    assert_eq!(repository.lock_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    assert!(repository.audits.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_member_without_a_grant_cannot_tell_a_private_item_from_a_missing_one() {
    let (app, repository, provider) = vault_app(true);
    repository
        .memberships
        .lock()
        .unwrap()
        .insert(CALLER.into(), vec![TEAM]);
    let missing = item_answers(&app).await;
    for (route, status, body) in &missing {
        let expected = if route == &format!("DELETE /teams/{}/items/{}", TEAM.0, ITEM.0) {
            // Deleting a missing item is an idempotent success.
            (StatusCode::NO_CONTENT, "")
        } else if route.starts_with("HEAD") {
            (StatusCode::NOT_FOUND, "")
        } else {
            (StatusCode::NOT_FOUND, r#"{"code":"not_found"}"#)
        };
        assert_eq!((*status, body.as_str()), expected, "{route}");
    }

    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(serde_json::json!([])));
    provider.stored.lock().unwrap().insert(
        ITEM.0,
        (1, Uuid::now_v7(), values("private-password-marker")),
    );
    assert_eq!(item_answers(&app).await, missing);

    // The list and the import duplicate check come filtered from the service.
    for (method, path, body) in [
        (
            "GET",
            format!("/teams/{}/items", TEAM.0),
            serde_json::json!({}),
        ),
        (
            "POST",
            format!("/teams/{}/items/match", TEAM.0),
            serde_json::json!({"names":["private credential"]}),
        ),
    ] {
        let answer = send(&app, Some("session"), method, &path, body).await;
        assert_eq!(answer, (StatusCode::OK, "[]".to_owned()), "{method} {path}");
    }

    // Nothing was read, deleted, changed or audited on the hidden item.
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    assert!(repository.audits.lock().unwrap().is_empty());
    let stored = repository.records.lock().unwrap()[&ITEM.0].clone();
    assert!(!stored.deleting);
    assert_eq!(stored.revision, 1);
    assert_eq!(stored.metadata.name, "Private credential");
    assert!(provider.stored.lock().unwrap().contains_key(&ITEM.0));
}

#[tokio::test]
async fn a_revoked_grant_answers_like_a_missing_item_and_returns_no_values() {
    let (app, repository, provider) = vault_app(true);
    for user in [CALLER, CREATOR] {
        repository
            .memberships
            .lock()
            .unwrap()
            .insert(user.into(), vec![TEAM]);
    }
    let missing = item_answers(&app).await;

    let view_grant = serde_json::json!([{"kind":"user","id":CALLER,"permission":"view"}]);
    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(view_grant));
    provider.stored.lock().unwrap().insert(
        ITEM.0,
        (1, Uuid::now_v7(), values("private-password-marker")),
    );
    let reveal = format!("/teams/{}/items/{}/reveal", TEAM.0, ITEM.0);
    let (status, body) = send(
        &app,
        Some("session"),
        "POST",
        &reveal,
        serde_json::json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("private-password-marker"));

    let creator_service = PasswordService {
        setup: Arc::new(NoSetup),
        changes: Arc::new(NoVaultChanges),
        repository: repository.clone(),
        provider: provider.clone(),
        availability: Arc::new(FakeAvailability),
    };
    creator_service
        .share(&creator(), TEAM, ITEM, vec![])
        .await
        .unwrap();
    let provider_calls = provider.calls.load(Ordering::SeqCst);
    let audits = repository.audits.lock().unwrap().len();

    let revoked = item_answers(&app).await;
    assert_eq!(revoked, missing);
    for (route, _, body) in &revoked {
        assert!(!body.contains("private-password-marker"), "{route}");
        assert!(!body.contains("private-account-marker"), "{route}");
    }
    assert_eq!(provider.calls.load(Ordering::SeqCst), provider_calls);
    assert_eq!(repository.audits.lock().unwrap().len(), audits);
    assert!(!repository.records.lock().unwrap()[&ITEM.0].deleting);
}

#[tokio::test]
async fn a_stale_version_is_refused_and_changes_nothing() {
    let (app, repository, provider) = vault_app(true);
    for user in [CALLER, CREATOR] {
        repository
            .memberships
            .lock()
            .unwrap()
            .insert(user.into(), vec![TEAM]);
    }
    let team_grant =
        serde_json::json!([{"kind":"team","id":TEAM.0.to_string(),"permission":"edit"}]);
    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(team_grant));
    provider
        .stored
        .lock()
        .unwrap()
        .insert(ITEM.0, (1, Uuid::now_v7(), values("first-password")));

    // Another member saves first: the item moves to version 2.
    let creator_service = PasswordService {
        setup: Arc::new(NoSetup),
        changes: Arc::new(NoVaultChanges),
        repository: repository.clone(),
        provider: provider.clone(),
        availability: Arc::new(FakeAvailability),
    };
    creator_service
        .update(
            &creator(),
            TEAM,
            ITEM,
            WriteItem {
                private: false,
                operation_id: Uuid::now_v7(),
                name: "Renamed by creator".into(),
                kind: ItemKind::Login,
                url: None,
                folder_id: None,
                favorite: false,
                expected_version: Some(1),
                values: values("creator-password"),
            },
        )
        .await
        .unwrap();

    let item = format!("/teams/{}/items/{}", TEAM.0, ITEM.0);
    let stale_save = serde_json::json!({
        "operationId": Uuid::now_v7(), "name": "Stale save", "kind": "login", "url": null,
        "folderId": null, "favorite": false, "expectedVersion": 1,
        "values": {"username": "stale-account", "password": "stale-password", "notes": "", "fields": []}
    });
    let stale_patch = serde_json::json!({
        "name": "Stale patch", "kind": "login", "url": null, "folderId": null,
        "favorite": true, "expectedVersion": 1
    });
    for (method, body) in [("PUT", stale_save), ("PATCH", stale_patch)] {
        let answer = send(&app, Some("session"), method, &item, body).await;
        assert_eq!(
            answer,
            (
                StatusCode::CONFLICT,
                r#"{"code":"version_conflict"}"#.to_owned()
            ),
            "{method}"
        );
    }

    let stored = repository.records.lock().unwrap()[&ITEM.0].clone();
    assert_eq!(stored.metadata.name, "Renamed by creator");
    assert_eq!(stored.metadata.version, 2);
    assert!(!stored.metadata.favorite);
    let provider_values = provider.stored.lock().unwrap()[&ITEM.0].clone();
    assert_eq!(provider_values.0, 2);
    assert_eq!(provider_values.2.password.0, "creator-password");
}

// The vault has no separate re-authentication step. Disclosure needs a live
// browser session: any other credential of the same user, an expired session
// and a missing one are refused before any value is read.
#[tokio::test]
async fn disclosure_needs_a_live_session_credential() {
    let (app, repository, provider) = vault_app(true);
    repository
        .memberships
        .lock()
        .unwrap()
        .insert(CALLER.into(), vec![TEAM]);
    let view_grant = serde_json::json!([{"kind":"user","id":CALLER,"permission":"view"}]);
    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(view_grant));
    provider.stored.lock().unwrap().insert(
        ITEM.0,
        (1, Uuid::now_v7(), values("private-password-marker")),
    );

    let item = format!("/teams/{}/items/{}", TEAM.0, ITEM.0);
    for (token, expected) in [
        (Some("api"), StatusCode::FORBIDDEN),
        (Some("key"), StatusCode::FORBIDDEN),
        (Some("agent"), StatusCode::FORBIDDEN),
        (Some("internal"), StatusCode::FORBIDDEN),
        (Some("invalid"), StatusCode::UNAUTHORIZED),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        for (method, action) in [
            ("POST", "reveal"),
            ("POST", "copy"),
            ("POST", "username/copy"),
            ("GET", "username"),
            ("GET", "history"),
        ] {
            let path = format!("{item}/{action}");
            let (status, body) = send(&app, token, method, &path, serde_json::json!({})).await;
            assert_eq!(status, expected, "{token:?}: {method} {path}");
            assert!(!body.contains("private-password-marker"));
            assert!(!body.contains("private-account-marker"));
        }
    }
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    assert_eq!(repository.calls.load(Ordering::SeqCst), 0);

    let reveal = format!("{item}/reveal");
    let (status, body) = send(
        &app,
        Some("session"),
        "POST",
        &reveal,
        serde_json::json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("private-password-marker"));
}

#[tokio::test]
async fn a_failing_provider_answers_vault_unavailable_without_content_or_audit() {
    let repository = Arc::new(FakeRepository::new());
    repository
        .memberships
        .lock()
        .unwrap()
        .insert(CALLER.into(), vec![TEAM]);
    let team_grant =
        serde_json::json!([{"kind":"team","id":TEAM.0.to_string(),"permission":"edit"}]);
    repository
        .records
        .lock()
        .unwrap()
        .insert(ITEM.0, record(team_grant));
    // Provider configuration is present; every provider call fails.
    let app: Router = router(PasswordRouterState {
        authorization: RoxAuthorizationState::new(Arc::new(Authorization)),
        service: Arc::new(PasswordService {
            setup: Arc::new(NoSetup),
            changes: Arc::new(NoVaultChanges),
            repository: repository.clone(),
            provider: Arc::new(UnavailableProvider),
            availability: Arc::new(Enabled),
        }),
    });

    // Metadata needs no provider and still lists the item.
    let list = format!("/teams/{}/items", TEAM.0);
    let (status, body) = send(&app, Some("session"), "GET", &list, serde_json::json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Private credential"));

    let item = format!("/teams/{}/items/{}", TEAM.0, ITEM.0);
    let save = serde_json::json!({
        "operationId": Uuid::now_v7(), "name": "Edited", "kind": "login", "url": null,
        "folderId": null, "favorite": false, "expectedVersion": 1,
        "values": {"username": "account", "password": "replacement", "notes": "", "fields": []}
    });
    for (method, path, body) in [
        ("POST", format!("{item}/reveal"), serde_json::json!({})),
        ("POST", format!("{item}/copy"), serde_json::json!({})),
        ("GET", format!("{item}/username"), serde_json::json!({})),
        (
            "POST",
            format!("{item}/username/copy"),
            serde_json::json!({}),
        ),
        ("GET", format!("{item}/history"), serde_json::json!({})),
        ("PUT", item.clone(), save),
    ] {
        let answer = send(&app, Some("session"), method, &path, body).await;
        assert_eq!(
            answer,
            (
                StatusCode::SERVICE_UNAVAILABLE,
                r#"{"code":"vault_unavailable"}"#.to_owned()
            ),
            "{method} {path}"
        );
    }
    assert!(repository.audits.lock().unwrap().is_empty());
    let stored = repository.records.lock().unwrap()[&ITEM.0].clone();
    assert_eq!(stored.metadata.name, "Private credential");
    assert_eq!(stored.metadata.version, 1);
}

// The client chooses an item's id, so a create can name an id that is already
// taken. Every taken id answers the same `version_conflict`, whoever holds it:
// the answer never says the id belongs to somebody else's item, and `forbidden`
// is never the answer to an id the caller cannot see.
#[tokio::test]
async fn a_create_on_a_taken_id_answers_one_conflict_whoever_holds_the_id() {
    let (app, repository, provider) = vault_app(true);
    for user in [CALLER, CREATOR] {
        repository
            .memberships
            .lock()
            .unwrap()
            .insert(user.into(), vec![TEAM]);
    }
    let now = chrono::Utc::now();
    let taken = |id: Uuid, owner: &str, grants: serde_json::Value, deleting: bool| -> Record {
        serde_json::from_value(serde_json::json!({
            "user_id": owner, "grants": grants, "deleting": deleting, "revision": 1, "totp_key_id": null,
            "metadata": {"id": id, "teamId": TEAM, "name": "Taken", "kind": "login",
                "url": null, "folderId": null, "favorite": false, "version": 1, "hasTotp": false,
                "shared": false, "shareCount": 0, "createdAt": now, "updatedAt": now, "lastUsedAt": null}
        }))
        .unwrap()
    };
    let team_grant =
        serde_json::json!([{"kind":"team","id":TEAM.0.to_string(),"permission":"edit"}]);
    // Another member's private item, another member's shared item, and the
    // caller's own retired item.
    let hidden = Uuid::now_v7();
    let shared = Uuid::now_v7();
    let own_retired = Uuid::now_v7();
    {
        let mut records = repository.records.lock().unwrap();
        records.insert(hidden, taken(hidden, CREATOR, serde_json::json!([]), false));
        records.insert(shared, taken(shared, CREATOR, team_grant, false));
        records.insert(
            own_retired,
            taken(own_retired, CALLER, serde_json::json!([]), true),
        );
    }

    let items = format!("/teams/{}/items", TEAM.0);
    for (case, id) in [
        ("hidden", hidden),
        ("shared", shared),
        ("own retired", own_retired),
    ] {
        let create = serde_json::json!({
            "operationId": id, "name": "Probe", "kind": "login", "url": null, "folderId": null,
            "favorite": false, "expectedVersion": null,
            "values": {"username": "probe-account", "password": "probe-password", "notes": "", "fields": []}
        });
        let answer = send(&app, Some("session"), "POST", &items, create).await;
        assert_eq!(
            answer,
            (
                StatusCode::CONFLICT,
                r#"{"code":"version_conflict"}"#.to_owned()
            ),
            "{case}"
        );
    }

    // Nothing was staged, written, audited or sent to the provider.
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    assert!(repository.audits.lock().unwrap().is_empty());
    assert!(repository.staged.lock().unwrap().is_empty());
    let records = repository.records.lock().unwrap();
    assert_eq!(records.len(), 3);
    for id in [hidden, shared, own_retired] {
        assert_eq!(records[&id].metadata.name, "Taken");
        assert_eq!(records[&id].revision, 1);
    }
}

// An account without a team learns "no team" from the team list whether or
// not secret storage is configured, and no vault data exists for it.
#[tokio::test]
async fn the_team_list_answers_without_secret_storage_and_creates_nothing() {
    for configured in [true, false] {
        let (app, repository, provider) = vault_app(configured);
        assert_eq!(
            send(
                &app,
                Some("session"),
                "GET",
                "/teams",
                serde_json::json!({})
            )
            .await,
            (StatusCode::OK, "[]".to_owned()),
            "configured: {configured}"
        );
        // A member's list names the team in both cases.
        repository
            .memberships
            .lock()
            .unwrap()
            .insert(CALLER.into(), vec![TEAM]);
        assert_eq!(
            send(
                &app,
                Some("session"),
                "GET",
                "/teams",
                serde_json::json!({})
            )
            .await,
            (StatusCode::OK, format!(r#"["{}"]"#, TEAM.0)),
            "configured: {configured}"
        );
        // An agent account in a session is refused whatever the storage state.
        repository
            .agents
            .lock()
            .unwrap()
            .insert("macro|agent@example.test".into());
        assert_eq!(
            send(
                &app,
                Some("agent-session"),
                "GET",
                "/teams",
                serde_json::json!({})
            )
            .await,
            (StatusCode::FORBIDDEN, r#"{"code":"forbidden"}"#.to_owned()),
            "configured: {configured}"
        );
        assert_eq!(repository.lock_calls.load(Ordering::SeqCst), 0);
        assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
        assert!(repository.records.lock().unwrap().is_empty());
        assert!(repository.staged.lock().unwrap().is_empty());
        assert!(repository.folders.lock().unwrap().is_empty());
    }
}
