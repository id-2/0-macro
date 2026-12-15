use super::*;
use axum::{body::Body, http::Request as HttpRequest};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use tower::ServiceExt;

const ORIGIN: &str = "https://app.example.com";
const RP: &str = "app.example.com";
const SESSION: &str = "/owner/session";
const PREVIEW: &str = "/owner/commands/preview";
const EXECUTE: &str = "/owner/commands/execute";
const CANARY: &str = "not-for-the-owner-log";

struct Person {
    account: Uuid,
    subject: Uuid,
    profile: String,
}

impl Person {
    fn new() -> Self {
        let subject = Uuid::now_v7();
        Self {
            account: Uuid::now_v7(),
            subject,
            profile: format!("macro|{subject}@example.com"),
        }
    }

    fn token(&self, extra: Value) -> String {
        let now = Utc::now().timestamp();
        let mut claims = json!({
            "exp": now + 600, "iat": now, "sub": self.subject, "tid":"tenant", "aud":"", "iss":"",
            "fusion_user_id":self.subject, "root_rox_id":self.subject, "rox_user_id":self.profile,
            "email":self.profile.strip_prefix("macro|").unwrap(), "jti":Uuid::now_v7(),
        });
        claims
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let mut header = Header::new(Algorithm::HS256);
        header.kid = Some("fusionauth-key".into());
        encode(&header, &claims, &EncodingKey::from_secret(b"")).unwrap()
    }

    async fn create(db: &PgPool) -> Self {
        let user = Self::new();
        let email = user.profile.strip_prefix("macro|").unwrap();
        sqlx::query!(
            "INSERT INTO rox_user (id,username,email,stripe_customer_id,signup_confirmed)
             VALUES ($1,$2,$2,$3,true)",
            user.subject,
            email,
            user.subject.to_string(),
        )
        .execute(db)
        .await
        .unwrap();
        sqlx::query!(
            r#"INSERT INTO "User" (id,email,rox_user_id) VALUES ($1,$2,$3)"#,
            user.profile,
            email,
            user.subject,
        )
        .execute(db)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO accounts(id,status) VALUES ($1,'active')",
            user.account
        )
        .execute(db)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
             VALUES ($1,$2,$3,true)",
            user.account,
            user.profile,
            user.subject,
        )
        .execute(db)
        .await
        .unwrap();
        user
    }
}

fn app(db: &PgPool, owner: Option<&str>, pin: Option<&str>) -> Router {
    let jwt = JwtValidationArgs::new_testing();
    let correlation = agent_correlation_inbound::CorrelationState::new(
        agent_correlation_outbound::PgCorrelationRepository(db.clone()),
        jwt.clone(),
    );
    let state = OwnerState::new(db.clone(), jwt, owner, pin, WebAuthnConfig::new(RP, ORIGIN));
    super::super::mount_at_root_and_prefix(router_with_state(state, correlation))
}

fn request(path: &str, token: &str, body: Option<(&Value, &str, &str)>) -> HttpRequest<Body> {
    let req = HttpRequest::builder()
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    match body {
        None => req.body(Body::empty()).unwrap(),
        Some((value, csrf, origin)) => req
            .method("POST")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ORIGIN, origin)
            .header(CSRF, csrf)
            .body(Body::from(value.to_string()))
            .unwrap(),
    }
}

async fn send(app: &Router, req: HttpRequest<Body>, status: StatusCode) -> Value {
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), status);
    assert!(
        response.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("no-store")
    );
    let bytes = axum::body::to_bytes(response.into_body(), 2_000_000)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains(CANARY));
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn absent_ambiguous_or_nil_binding_does_not_enable_owner_access() {
    let id = Uuid::now_v7();
    for input in [
        None,
        Some(""),
        Some("owner@example.com"),
        Some(&format!("{id},{id}")),
        Some(&Uuid::nil().to_string()),
    ] {
        assert!(configured_owner(input).is_none());
    }
    assert_eq!(configured_owner(Some(&id.to_string())), Some(id));
}

#[test]
fn direct_session_is_signed_unexpired_and_unambiguous() {
    let user = Person::new();
    let jwt = JwtValidationArgs::new_testing();
    let token = user.token(json!({}));
    let verify = |req: HttpRequest<Body>| direct_session(&mut req.into_parts().0, &jwt).is_ok();
    assert!(verify(request(SESSION, &token, None)));
    assert!(verify(
        HttpRequest::get(SESSION)
            .header(header::COOKIE, format!("__Host-rox-access-token={token}"))
            .body(Body::empty())
            .unwrap()
    ));
    for extra in [
        json!({"exp":Utc::now().timestamp()-1}),
        json!({"sub":Uuid::now_v7()}),
        json!({"root_rox_id":Uuid::now_v7()}),
        json!({"agent_id":Uuid::now_v7()}),
        json!({"routine_id":Uuid::now_v7()}),
        json!({"artifact_id":Uuid::now_v7()}),
        json!({"act":{"sub":Uuid::now_v7()}}),
    ] {
        assert!(!verify(request(SESSION, &user.token(extra), None)));
    }
    assert!(!verify(request(SESSION, &format!("{token}x"), None)));
    assert!(!verify(request(
        &format!("{SESSION}?macro-api-token={token}"),
        &token,
        None
    )));
    for (header, value) in [
        ("x-macro-code-execution", "1"),
        ("x-rox-team-delegation", "true"),
        ("x-rox-team-owner-view", "true"),
        ("x-rox-target-account-id", "x"),
        ("x-rox-acting-as-account-id", "x"),
        ("x-macro-user-api-key", "x"),
        ("x-internal-auth-key", "x"),
        ("x-macro-bot-token", "x"),
        ("x-macro-harness-token", "x"),
        ("cookie", "__Host-rox-access-token=second"),
    ] {
        let mut req = request(SESSION, &token, None);
        req.headers_mut().insert(header, value.parse().unwrap());
        assert!(!verify(req), "{header}");
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn only_configured_active_human_can_read_or_start_an_action(db: PgPool) {
    let owner = Person::create(&db).await;
    let staff = Person::create(&db).await;
    let admin = Person::create(&db).await;
    let member = Person::create(&db).await;
    sqlx::query!(
        "INSERT INTO staff_roles(account_id,role) VALUES ($1,'admin')",
        staff.account,
    )
    .execute(&db)
    .await
    .unwrap();
    let team = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team (id,name,owner_id,slug) VALUES ($1,'Test team',$2,'OWNER_TEST')",
        team,
        staff.profile,
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'admin'),($3,$2,'member')",
        admin.profile,
        team,
        member.profile,
    )
    .execute(&db)
    .await
    .unwrap();
    let token = owner.token(json!({}));
    let pin = enroll(
        &db,
        owner.account,
        owner.subject,
        &SigningKey::from_slice(&[7; 32]).unwrap(),
    )
    .await;
    let routes = app(&db, Some(&owner.account.to_string()), Some(&pin));
    send(&routes, request(SESSION, &token, None), StatusCode::OK).await;
    send(
        &app(&db, None, Some(&pin)),
        request(SESSION, &token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    let export_path = format!("/auth/owner/exports/{}", Uuid::now_v7());
    for user in [&staff, &admin, &member] {
        let other = user.token(json!({}));
        for path in [SESSION, "/owner/audit", &export_path] {
            let body = send(&routes, request(path, &other, None), StatusCode::FORBIDDEN).await;
            assert!(body.get("events").is_none());
        }
        send(
            &routes,
            request(
                PREVIEW,
                &other,
                Some((&json!({"reason":CANARY}), CANARY, ORIGIN)),
            ),
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    let mut program = request(SESSION, &token, None);
    program
        .headers_mut()
        .insert("x-macro-code-execution", "1".parse().unwrap());
    send(&routes, program, StatusCode::FORBIDDEN).await;
    let spoof = member.token(json!({"rox_user_id":owner.profile}));
    send(
        &routes,
        request(SESSION, &spoof, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    let audit = send(
        &routes,
        request("/owner/audit", &token, None),
        StatusCode::OK,
    )
    .await;
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["actor_account_id"] == json!(admin.account)
                && e["action"] == "download"
                && e["outcome"] == "forbidden")
    );
    assert!(!audit.to_string().contains("@example.com"));
    assert!(!audit.to_string().contains(&token));
    sqlx::query!(
        r#"UPDATE "User" SET "isAgent"=true WHERE id=$1"#,
        owner.profile
    )
    .execute(&db)
    .await
    .unwrap();
    send(
        &routes,
        request(SESSION, &token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    sqlx::query!(
        r#"UPDATE "User" SET "isAgent"=false WHERE id=$1"#,
        owner.profile
    )
    .execute(&db)
    .await
    .unwrap();
    for status in ["pending", "closed", "suspended"] {
        sqlx::query!(
            "UPDATE accounts SET status=$1 WHERE id=$2",
            status,
            owner.account
        )
        .execute(&db)
        .await
        .unwrap();
        send(
            &routes,
            request(SESSION, &token, None),
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    sqlx::query!(
        "UPDATE accounts SET status='active' WHERE id=$1",
        owner.account
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query!(
        "DELETE FROM account_user_links WHERE account_id=$1",
        owner.account
    )
    .execute(&db)
    .await
    .unwrap();
    send(
        &routes,
        request(SESSION, &token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM account_user_links WHERE account_id=$1"#,
            owner.account,
        )
        .fetch_one(&db)
        .await
        .unwrap(),
        0
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn attribution_rejections_and_handler_decisions_are_audited_once_on_both_mounts(db: PgPool) {
    let c = Client::new(&db).await;
    for prefix in ["", "/auth"] {
        let path = format!("{prefix}{SESSION}");
        let mut conflict = request(&path, &c.token, None);
        conflict
            .headers_mut()
            .insert("x-macro-user-api-key", HeaderValue::from_static(CANARY));
        send(&c.routes, conflict, StatusCode::BAD_REQUEST).await;

        let mut delegated = request(&path, &c.token, None);
        delegated
            .headers_mut()
            .insert("x-rox-team-delegation", HeaderValue::from_static("true"));
        send(&c.routes, delegated, StatusCode::FORBIDDEN).await;
        send(&c.routes, request(&path, &c.token, None), StatusCode::OK).await;
    }
    let events = sqlx::query_scalar!(
        r#"SELECT to_jsonb(e) AS "event!" FROM owner_audit_events e ORDER BY event_id"#,
    )
    .fetch_all(&db)
    .await
    .unwrap();
    // Client::new opened one session before the two sets of requests.
    let expected = [
        "allowed",
        "attribution_rejected",
        "forbidden",
        "allowed",
        "attribution_rejected",
        "forbidden",
        "allowed",
    ];
    assert_eq!(events.len(), expected.len() * 2);
    for (pair, outcome) in events.chunks_exact(2).zip(expected) {
        assert_eq!(pair[0]["request_id"], pair[1]["request_id"]);
        assert_eq!(pair[0]["phase"], "attempt");
        assert_eq!(pair[0]["outcome"], "started");
        assert_eq!(pair[1]["phase"], "result");
        assert_eq!(pair[1]["outcome"], outcome);
        for event in pair {
            assert_eq!(event["operation"], "session");
            if outcome == "attribution_rejected" {
                assert!(event["actor_account_id"].is_null());
            }
            let record = event.to_string();
            assert!(!record.contains(CANARY));
            assert!(!record.contains(&c.token));
        }
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn anonymous_and_attribution_denials_share_a_bound_without_silencing_sessions(db: PgPool) {
    let c = Client::new(&db).await;
    let other = Person::create(&db).await;
    let anonymous = || {
        HttpRequest::builder()
            .uri("/owner/audit")
            .body(Body::empty())
            .unwrap()
    };
    let conflict = || {
        let mut req = request("/auth/owner/session", CANARY, None);
        req.headers_mut()
            .insert("x-macro-user-api-key", HeaderValue::from_static(CANARY));
        req
    };

    let mut expected = vec!["started", "allowed"]; // Client::new
    for i in 0..ANONYMOUS_AUDIT_LIMIT + 2 {
        let outcome = if i % 2 == 0 {
            send(&c.routes, anonymous(), StatusCode::UNAUTHORIZED).await;
            "unauthorized"
        } else {
            send(&c.routes, conflict(), StatusCode::BAD_REQUEST).await;
            "attribution_rejected"
        };
        if i < ANONYMOUS_AUDIT_LIMIT {
            expected.extend(["started", outcome]);
        }
    }
    send(
        &c.routes,
        request(SESSION, &other.token(json!({})), None),
        StatusCode::FORBIDDEN,
    )
    .await;
    send(&c.routes, request(SESSION, &c.token, None), StatusCode::OK).await;
    expected.extend(["started", "forbidden", "started", "allowed"]);
    let outcomes = sqlx::query_scalar!("SELECT outcome FROM owner_audit_events ORDER BY event_id")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(outcomes, expected);

    // Over-budget rejections must not need a database connection at all.
    db.close().await;
    send(&c.routes, anonymous(), StatusCode::UNAUTHORIZED).await;
    send(&c.routes, conflict(), StatusCode::BAD_REQUEST).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn audit_pagination_waits_for_pending_events_and_excludes_newer_writes(db: PgPool) {
    use tokio::time::{Duration, sleep, timeout};

    let c = Client::new(&db).await;
    let mut writer = db.begin().await.unwrap();
    assert!(Event::lock_journal(&mut writer).await.is_ok());
    let pending = Event::new(Endpoint::Session, None, None);
    assert!(
        pending
            .record(&mut writer, "attempt", "started")
            .await
            .is_ok()
    );
    assert!(
        pending
            .record(&mut writer, "result", "unauthorized")
            .await
            .is_ok()
    );
    let expected =
        sqlx::query_scalar!("SELECT event_id FROM owner_audit_events ORDER BY event_id DESC")
            .fetch_all(&mut *writer)
            .await
            .unwrap();

    let first = send(
        &c.routes,
        request("/owner/audit?limit=2", &c.token, None),
        StatusCode::OK,
    );
    tokio::pin!(first);
    // Release the writer only once PostgreSQL sees the reader blocked on it.
    let reader_blocked = async {
        while !sqlx::query_scalar!(
            r#"SELECT EXISTS (
                SELECT 1 FROM pg_locks
                WHERE NOT granted AND pg_backend_pid() = ANY(pg_blocking_pids(pid))
            ) AS "blocked!""#,
        )
        .fetch_one(&mut *writer)
        .await
        .unwrap()
        {
            sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _ = &mut first => panic!("audit cursor advanced past an uncommitted event"),
        result = timeout(Duration::from_secs(5), reader_blocked) => result.expect("reader did not wait for the writer"),
    }
    // A queued reader cannot pin an account the current writer still needs.
    let target = sqlx::query_scalar!(
        "SELECT id FROM accounts WHERE id=$1 FOR UPDATE NOWAIT",
        c.owner.account
    )
    .fetch_one(&mut *writer)
    .await
    .expect("journal waiter locked its account first");
    assert_eq!(target, c.owner.account);
    writer.commit().await.unwrap();
    let first = first.await;
    assert_eq!(first["next_before"], expected[1]);

    send(&c.routes, request(SESSION, &c.token, None), StatusCode::OK).await;
    let path = format!(
        "/auth/owner/audit?limit=2&before_id={}",
        first["next_before"]
    );
    let second = send(&c.routes, request(&path, &c.token, None), StatusCode::OK).await;
    assert_eq!(second["next_before"], Value::Null);
    for (page, ids) in [(&first, &expected[..2]), (&second, &expected[2..])] {
        let events = page["events"].as_array().unwrap();
        assert_eq!(events.len(), ids.len());
        for (event, &id) in events.iter().zip(ids) {
            assert_eq!(event["event_id"], id);
        }
    }
}

async fn enroll(db: &PgPool, account: Uuid, credential: Uuid, key: &SigningKey) -> String {
    // ES256 COSE_Key with the uncompressed affine X/Y coordinates.
    let point = key.verifying_key().to_encoded_point(false);
    let mut cose = vec![0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 32];
    cose.extend_from_slice(point.x().unwrap());
    cose.extend([0x22, 0x58, 32]);
    cose.extend_from_slice(point.y().unwrap());
    let pin = URL_SAFE_NO_PAD.encode(Sha256::digest(&cose));
    sqlx::query!(
        "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose)
         VALUES ($1,$2,$3,$4)",
        Uuid::now_v7(),
        account,
        credential.as_bytes().as_slice(),
        cose.as_slice(),
    )
    .execute(db)
    .await
    .unwrap();
    pin
}

struct Client {
    routes: Router,
    owner: Person,
    token: String,
    csrf: String,
    key: SigningKey,
}

impl Client {
    async fn new(db: &PgPool) -> Self {
        let owner = Person::create(db).await;
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let pin = enroll(db, owner.account, owner.subject, &key).await;
        let routes = app(db, Some(&owner.account.to_string()), Some(&pin));
        let token = owner.token(json!({}));
        let session = send(&routes, request(SESSION, &token, None), StatusCode::OK).await;
        let csrf = session["csrf_token"].as_str().unwrap().to_owned();
        Self {
            routes,
            owner,
            token,
            csrf,
            key,
        }
    }

    fn post(&self, path: &str, value: &Value) -> HttpRequest<Body> {
        request(path, &self.token, Some((value, &self.csrf, ORIGIN)))
    }

    async fn confirm(&self, command: &Value, uv: bool) -> Value {
        let preview = send(&self.routes, self.post(PREVIEW, command), StatusCode::OK).await;
        assert_eq!(preview["user_verification"], "required");
        assert_eq!(preview["rp_id"], RP);
        assert_ne!(preview["before"], preview["after"]);
        Self::sign(command, &preview, self.owner.subject, &self.key, uv)
    }

    fn sign(
        command: &Value,
        preview: &Value,
        credential: Uuid,
        key: &SigningKey,
        uv: bool,
    ) -> Value {
        let client=json!({"type":"webauthn.get","challenge":preview["challenge"],"origin":ORIGIN,"crossOrigin":false}).to_string();
        let mut data = Sha256::digest(RP.as_bytes()).to_vec();
        data.push(if uv { 5 } else { 1 });
        data.extend(0_u32.to_be_bytes());
        let mut payload = data.clone();
        payload.extend(Sha256::digest(client.as_bytes()));
        let signature: Signature = key.sign(&payload);
        json!({"command":command,"version":preview["version"],"preview_id":preview["preview_id"],"assertion":{
            "credential_id":URL_SAFE_NO_PAD.encode(credential.as_bytes()),"authenticator_data":URL_SAFE_NO_PAD.encode(data),
            "client_data_json":URL_SAFE_NO_PAD.encode(client),"signature":URL_SAFE_NO_PAD.encode(signature.to_der().as_bytes()),
        }})
    }
}

async fn command_count(db: &PgPool) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM owner_commands"#)
        .fetch_one(db)
        .await
        .unwrap()
}

async fn outbox_count(db: &PgPool) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM owner_command_outbox"#)
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn directory_queries_are_owner_only_and_do_not_log_search_terms(db: PgPool) {
    let c = Client::new(&db).await;
    let query = json!({"domain":"directory","query":{"view":"accounts","search":CANARY}});
    let path = "/owner/read";
    send(
        &c.routes,
        request(path, &c.token, Some((&query, "", ORIGIN))),
        StatusCode::FORBIDDEN,
    )
    .await;
    let other = Person::create(&db).await;
    let token = other.token(json!({}));
    send(
        &c.routes,
        request(path, &token, Some((&query, &c.csrf, ORIGIN))),
        StatusCode::FORBIDDEN,
    )
    .await;
    send(&c.routes, c.post(path, &query), StatusCode::OK).await;
    let audit = send(
        &c.routes,
        request("/owner/audit?action=directory", &c.token, None),
        StatusCode::OK,
    )
    .await;
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["outcome"] == "allowed")
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn signed_invitation_replays_only_its_receipt_and_rejects_an_altered_preview(db: PgPool) {
    let c = Client::new(&db).await;
    let invitation = Uuid::now_v7();
    let team = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team(id,name,owner_id,slug) VALUES ($1,'Studio',$2,'STUDIO')",
        team,
        c.owner.profile
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'owner')",
        c.owner.profile,
        team
    )
    .execute(&db)
    .await
    .unwrap();
    let command = json!({
        "command_id":Uuid::now_v7(),"reason":"account_management",
        "action":{"kind":"change","domain":"directory","input":{
            "action":"invite","invitation_id":invitation,"email":"invited@example.com",
            "display_name":"New member","plan_tier":"premium","team_id":team,
            "ends_at":Utc::now()+chrono::Duration::days(7)
        }}
    });
    let signed = c.confirm(&command, true).await;
    let mut altered = signed.clone();
    altered["command"]["action"]["input"]["plan_tier"] = json!("business");
    send(&c.routes, c.post(EXECUTE, &altered), StatusCode::CONFLICT).await;
    let member = Person::create(&db).await;
    sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'member')",
        member.profile,
        team
    )
    .execute(&db)
    .await
    .unwrap();
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::CONFLICT).await;
    assert_eq!(command_count(&db).await, 0);
    let fresh = c.confirm(&command, true).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &fresh), StatusCode::OK).await;
    assert_eq!(receipt["target_id"], json!(invitation));
    assert!(!receipt.to_string().contains("invited@example.com"));
    assert_eq!(
        send(&c.routes, c.post(EXECUTE, &fresh), StatusCode::OK).await,
        receipt
    );
    assert_eq!(command_count(&db).await, 1);
    assert_eq!(outbox_count(&db).await, 0);
    let audit = send(
        &c.routes,
        request("/owner/audit?action=directory", &c.token, None),
        StatusCode::OK,
    )
    .await;
    assert!(!audit.to_string().contains("invited@example.com"));
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["outcome"] == "applied" && e["before"] != e["after"])
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn confirmed_invite_cannot_turn_into_an_account_lookup_after_authorization(db: PgPool) {
    let c = Client::new(&db).await;
    let invitation = Uuid::now_v7();
    let command = json!({
        "command_id":Uuid::now_v7(),"reason":"account_management",
        "action":{"kind":"change","domain":"directory","input":{
            "action":"invite","invitation_id":invitation,"email":"late@example.com",
            "display_name":"Late arrival","plan_tier":"premium",
            "ends_at":Utc::now()+chrono::Duration::days(1)
        }}
    });
    let signed = c.confirm(&command, true).await;
    // Make the address resolve between the signed impact check and the write.
    sqlx::raw_sql(
        r#"CREATE FUNCTION resolve_address() RETURNS trigger LANGUAGE plpgsql AS $$
           BEGIN
             UPDATE "User" SET email='late@example.com' WHERE id=(
               SELECT user_profile_id FROM account_user_links WHERE account_id=NEW.actor_account_id
             );
             RETURN NEW;
           END $$;
           CREATE TRIGGER resolve_address AFTER INSERT ON owner_commands
           FOR EACH ROW EXECUTE FUNCTION resolve_address();"#,
    )
    .execute(&db)
    .await
    .unwrap();
    let receipt = send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
    assert_eq!(receipt["target_id"], json!(invitation));
    assert_eq!(receipt["result"], json!({"invitation_id":invitation}));
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT invitation_id FROM owner_invitations WHERE invitation_id=$1",
            invitation
        )
        .fetch_one(&db)
        .await
        .unwrap(),
        invitation
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn published_limits_match_signed_preview_without_merging_channels(db: PgPool) {
    let c = Client::new(&db).await;
    let change = |input: Value| {
        json!({
            "command_id":Uuid::now_v7(),"reason":"policy_change",
            "action":{"kind":"change","domain":"policy","input":input}
        })
    };
    let draft = change(json!({
        "action":"draft","expected_version":0,"expected_revision":0,
        "policy":{"time_zone":"UTC","models":[{"id":"public","family":"f","routes":[
            {"channel":"internal","path":"/v1/chat/completions","provider":"p","actual_model":"m","price_micro_usd":0,"status":"available"},
            {"channel":"external","path":"/v1/chat/completions","provider":"p","actual_model":"m","price_micro_usd":0,"status":"available"}
        ]}],"rules":[
            {"id":"base","level":"base","subject":"unsubscribed","access":"free"},
            {"id":"model","level":"base","subject":"unsubscribed","model":"public","limits":[{"period":"day","metric":"requests","value":100}]},
            {"id":"chat","level":"base","subject":"unsubscribed","family":"f","channel":"internal","priority":1,"limits":[{"period":"day","metric":"requests","value":200}]}
        ]}
    }));
    let query = |channel: &str| {
        json!({"domain":"policy","query":{"request":{
            "account_id":c.owner.account,"model":"public","channel":channel,
            "usage":[{"scope":"channel","period":"day","metric":"requests","spent":0,"held":0}]
        }}})
    };
    let proof = c.confirm(&draft, true).await;
    let execution = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK);
    // The second request may wait on the journal but must see the first receipt.
    let replay = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK);
    let (first, second) = tokio::join!(execution, replay);
    assert_eq!(first, second);
    assert_eq!(command_count(&db).await, 1);
    let draft = send(
        &c.routes,
        c.post("/owner/read", &query("internal")),
        StatusCode::OK,
    )
    .await;
    let publish = change(json!({"action":"publish","expected_version":0,"expected_revision":1}));
    let proof = c.confirm(&publish, true).await;
    send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
    for (channel, limit, rule) in [("internal", 200, "chat"), ("external", 100, "model")] {
        let response = send(
            &c.routes,
            c.post("/owner/read", &query(channel)),
            StatusCode::OK,
        )
        .await;
        let settings = &response["request"]["published"]["settings"];
        assert_eq!(settings["allowedModels"], json!(["m"]));
        assert_eq!(settings["limits"][0]["id"], channel);
        assert_eq!(settings["limits"][0]["value"], limit);
        assert_eq!(settings["limits"][0]["ruleId"], rule);
        if channel == "internal" {
            assert_eq!(settings, &draft["request"]["draft"]["settings"]);
        }
    }
}

fn export() -> Value {
    json!({"command_id":Uuid::now_v7(),"reason":"security_review","action":{"kind":"issue_audit_export", "filter":{ "action":"session" }}})
}

fn revoke(id: &Value) -> Value {
    json!({"command_id":Uuid::now_v7(),"reason":"incident_response","action":{"kind":"revoke_export","export_id":id}})
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn enrolling_a_login_passkey_does_not_grant_owner_command_authority(db: PgPool) {
    let c = Client::new(&db).await;
    let new_id = Uuid::now_v7();
    let new_key = SigningKey::from_slice(&[8; 32]).unwrap();
    enroll(&db, c.owner.account, new_id, &new_key).await;
    let cmd = export();
    let preview = send(&c.routes, c.post(PREVIEW, &cmd), StatusCode::OK).await;
    assert_eq!(
        preview["allow_credentials"],
        json!([URL_SAFE_NO_PAD.encode(c.owner.subject.as_bytes())])
    );
    let untrusted = Client::sign(&cmd, &preview, new_id, &new_key, true);
    send(
        &c.routes,
        c.post(EXECUTE, &untrusted),
        StatusCode::FORBIDDEN,
    )
    .await;
    let trusted = Client::sign(&cmd, &preview, c.owner.subject, &c.key, true);
    let wrong_pin = URL_SAFE_NO_PAD.encode([9_u8; 32]);
    for pin in [None, Some(""), Some("malformed"), Some(wrong_pin.as_str())] {
        let routes = app(&db, Some(&c.owner.account.to_string()), pin);
        send(&routes, c.post(PREVIEW, &cmd), StatusCode::FORBIDDEN).await;
        send(&routes, c.post(EXECUTE, &trusted), StatusCode::FORBIDDEN).await;
    }
    assert_eq!(command_count(&db).await, 0);
    send(&c.routes, c.post(EXECUTE, &trusted), StatusCode::OK).await;
    send(
        &c.routes,
        c.post(EXECUTE, &untrusted),
        StatusCode::FORBIDDEN,
    )
    .await;

    // Keep the ordinary login passkey active while revoking just the trusted one.
    sqlx::query!(
        "UPDATE webauthn_credentials SET revoked_at=clock_timestamp() WHERE credential_id=$1",
        c.owner.subject.as_bytes().as_slice(),
    )
    .execute(&db)
    .await
    .unwrap();
    send(&c.routes, c.post(PREVIEW, &export()), StatusCode::FORBIDDEN).await;
    send(&c.routes, c.post(EXECUTE, &trusted), StatusCode::FORBIDDEN).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn execute_checks_origin_and_csrf_before_consuming_a_valid_confirmation(db: PgPool) {
    let c = Client::new(&db).await;
    let signed = c.confirm(&export(), true).await;
    for missing in ["origin", CSRF] {
        let mut req = c.post(EXECUTE, &signed);
        req.headers_mut().remove(missing);
        send(&c.routes, req, StatusCode::FORBIDDEN).await;
    }
    let wrong_csrf = URL_SAFE_NO_PAD.encode([0_u8; 32]);
    for (csrf, origin) in [
        (wrong_csrf.as_str(), ORIGIN),
        (c.csrf.as_str(), "https://evil.example.com"),
    ] {
        send(
            &c.routes,
            request(EXECUTE, &c.token, Some((&signed, csrf, origin))),
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    assert_eq!(command_count(&db).await, 0);
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn origin_csrf_and_fresh_verified_passkey_bind_the_specific_preview(db: PgPool) {
    let c = Client::new(&db).await;
    let cmd = export();
    let other = c.owner.token(json!({}));
    for (token, csrf, origin) in [
        (&c.token, CANARY, ORIGIN),
        (&other, &c.csrf, ORIGIN),
        (&c.token, &c.csrf, "https://evil.example.com"),
    ] {
        send(
            &c.routes,
            request(PREVIEW, token, Some((&cmd, csrf, origin))),
            StatusCode::FORBIDDEN,
        )
        .await;
    }
    for missing in ["origin", CSRF] {
        let mut req = c.post(PREVIEW, &cmd);
        req.headers_mut().remove(missing);
        send(&c.routes, req, StatusCode::FORBIDDEN).await;
    }
    let mut bad = cmd.clone();
    bad["reason"] = json!(CANARY);
    send(&c.routes, c.post(PREVIEW, &bad), StatusCode::BAD_REQUEST).await;
    let missing_uv = c.confirm(&cmd, false).await;
    send(
        &c.routes,
        c.post(EXECUTE, &missing_uv),
        StatusCode::FORBIDDEN,
    )
    .await;
    let signed = c.confirm(&cmd, true).await;
    let other_session = send(&c.routes, request(SESSION, &other, None), StatusCode::OK).await;
    send(
        &c.routes,
        request(
            EXECUTE,
            &other,
            Some((
                &signed,
                other_session["csrf_token"].as_str().unwrap(),
                ORIGIN,
            )),
        ),
        StatusCode::FORBIDDEN,
    )
    .await;
    for (field, value) in [
        ("/command/reason", json!("incident_response")),
        ("/command/command_id", json!(Uuid::now_v7())),
        ("/command/action/filter/action", json!("download")),
        ("/version", json!(42)),
    ] {
        let mut changed = signed.clone();
        *changed.pointer_mut(field).unwrap() = value;
        send(&c.routes, c.post(EXECUTE, &changed), StatusCode::CONFLICT).await;
    }
    let mut invalid_signature = signed.clone();
    invalid_signature["assertion"]["signature"] = json!(CANARY);
    send(
        &c.routes,
        c.post(EXECUTE, &invalid_signature),
        StatusCode::FORBIDDEN,
    )
    .await;
    sqlx::query!(
        "UPDATE owner_command_previews SET expires_at=clock_timestamp()-interval '1 second'",
    )
    .execute(&db)
    .await
    .unwrap();
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::FORBIDDEN).await;
    assert_eq!(command_count(&db).await, 0);
    assert!(
        !sqlx::query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM owner_audit_events e WHERE to_jsonb(e)::text LIKE $1) AS "leaked!""#,
            format!("%{CANARY}%"),
        )
        .fetch_one(&db)
        .await
        .unwrap()
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn concurrent_execution_and_replay_do_not_issue_twice_or_grant_stale_export(db: PgPool) {
    let c = Client::new(&db).await;
    let issue = export();
    let signed = c.confirm(&issue, true).await;
    let (a, b) = tokio::join!(
        send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK),
        send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK)
    );
    assert_eq!(a, b);
    let id = &issue["command_id"];
    assert_eq!(a["target_id"], *id);
    assert_eq!(outbox_count(&db).await, 1);
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM owner_audit_events
               WHERE replay_of IS NOT NULL AND phase='result'"#
        )
        .fetch_one(&db)
        .await
        .unwrap(),
        1
    );
    let mut changed = signed.clone();
    changed["command"]["reason"] = json!("incident_response");
    send(&c.routes, c.post(EXECUTE, &changed), StatusCode::CONFLICT).await;
    let path = format!("/owner/exports/{}", id.as_str().unwrap());
    let download = send(&c.routes, request(&path, &c.token, None), StatusCode::OK).await;
    let events = download["events"].as_array().unwrap();
    assert!(!events.is_empty());
    assert!(events.iter().all(|event| event["action"] == "session"
        && event.get("actor_account_id").is_none()
        && event.get("target_id").is_none()));
    assert!(!download.to_string().contains(&c.owner.account.to_string()));
    send(
        &c.routes,
        request(&path, &c.owner.token(json!({})), None),
        StatusCode::FORBIDDEN,
    )
    .await;
    send(
        &app(&db, None, None),
        request(&path, &c.token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    let first = c.confirm(&revoke(id), true).await;
    let stale = c.confirm(&revoke(id), true).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &first), StatusCode::OK).await;
    assert_eq!(receipt["generation"], 2);
    send(&c.routes, c.post(EXECUTE, &stale), StatusCode::CONFLICT).await;
    send(
        &c.routes,
        request(&path, &c.token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(
        send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await,
        a
    );
    send(
        &c.routes,
        request(&path, &c.token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(command_count(&db).await, 2);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn export_pins_reviewed_rows_and_checks_the_live_grant_on_every_download(db: PgPool) {
    let c = Client::new(&db).await;
    let mut command = export();
    command["action"]["filter"]["limit"] = json!(1);
    let signed = c.confirm(&command, true).await;
    // This session read is newer than the approved page and must not replace it.
    send(&c.routes, request(SESSION, &c.token, None), StatusCode::OK).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
    let path = format!(
        "/auth/owner/exports/{}",
        receipt["target_id"].as_str().unwrap()
    );
    let delivered = || {
        sqlx::query_scalar!(
            r#"SELECT delivered_at IS NOT NULL AS "delivered!" FROM owner_command_outbox"#
        )
        .fetch_one(&db)
    };
    let mut head = request(&path, &c.token, None);
    *head.method_mut() = axum::http::Method::HEAD;
    let response = c.routes.clone().oneshot(head).await.unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(response.headers()[header::ALLOW], "GET");
    assert!(!delivered().await.unwrap());
    let page = send(&c.routes, request(&path, &c.token, None), StatusCode::OK).await;
    assert!(delivered().await.unwrap());
    let latest = send(
        &c.routes,
        request("/owner/audit?action=session&limit=1", &c.token, None),
        StatusCode::OK,
    )
    .await;
    assert_eq!(page["events"].as_array().unwrap().len(), 1);
    assert_eq!(page["events"][0]["event_id"], page["next_before"]);
    assert_ne!(page["next_before"], latest["next_before"]);
    let interval = format!(
        "/owner/audit?until={}",
        page["events"][0]["occurred_at"]
            .as_str()
            .unwrap()
            .replace('+', "%2B")
    );
    let earlier = send(
        &c.routes,
        request(&interval, &c.token, None),
        StatusCode::OK,
    )
    .await;
    assert!(
        earlier["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["event_id"] != page["next_before"])
    );
    sqlx::query!(
        "UPDATE accounts SET status='suspended' WHERE id=$1",
        c.owner.account
    )
    .execute(&db)
    .await
    .unwrap();
    send(
        &c.routes,
        request(&path, &c.token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    sqlx::query!(
        "UPDATE accounts SET status='active' WHERE id=$1",
        c.owner.account
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query!(
        "UPDATE owner_command_outbox SET expires_at=clock_timestamp()-interval '1 second'"
    )
    .execute(&db)
    .await
    .unwrap();
    send(
        &c.routes,
        request(&path, &c.token, None),
        StatusCode::FORBIDDEN,
    )
    .await;
    let expired = c.owner.token(json!({"exp":Utc::now().timestamp()-1}));
    send(
        &c.routes,
        request(&path, &expired, None),
        StatusCode::UNAUTHORIZED,
    )
    .await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn signed_challenge_cannot_be_moved_between_previews_or_used_after_key_revocation(
    db: PgPool,
) {
    let c = Client::new(&db).await;
    let command = export();
    let signed = c.confirm(&command, true).await;
    let mut second = c.confirm(&command, true).await;
    second["assertion"] = signed["assertion"].clone();
    send(&c.routes, c.post(EXECUTE, &second), StatusCode::FORBIDDEN).await;
    sqlx::query!(
        "UPDATE webauthn_credentials SET revoked_at=clock_timestamp() WHERE account_id=$1",
        c.owner.account,
    )
    .execute(&db)
    .await
    .unwrap();
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::FORBIDDEN).await;
    assert_eq!(command_count(&db).await, 0);
    assert_eq!(outbox_count(&db).await, 0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn racing_attempts_cannot_remove_the_platform_owner(db: PgPool) {
    let c = Client::new(&db).await;
    let cmd = || json!({"command_id":Uuid::now_v7(),"reason":"incident_response","action":{"kind":"revoke_owner","account_id":c.owner.account}});
    let (a, b) = tokio::join!(
        send(&c.routes, c.post(PREVIEW, &cmd()), StatusCode::FORBIDDEN),
        send(&c.routes, c.post(PREVIEW, &cmd()), StatusCode::FORBIDDEN)
    );
    assert_eq!(a["code"], "last_owner");
    assert_eq!(b, a);
    send(&c.routes, request(SESSION, &c.token, None), StatusCode::OK).await;
    assert_eq!(
        sqlx::query_scalar!(r#"SELECT count(*) AS "count!" FROM owner_command_previews"#)
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
    assert_eq!(command_count(&db).await, 0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn failed_result_audit_rolls_back_command_delivery_and_passkey_consumption(db: PgPool) {
    let c = Client::new(&db).await;
    let signed = c.confirm(&export(), true).await;
    // Inject a write failure only in this test database.
    sqlx::raw_sql(
        "ALTER TABLE owner_audit_events ADD CONSTRAINT reject_execute_result
         CHECK (NOT (phase='result' AND action='issue_audit_export' AND outcome='applied')) NOT VALID",
    )
    .execute(&db)
    .await
    .unwrap();
    send(
        &c.routes,
        c.post(EXECUTE, &signed),
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    assert_eq!(outbox_count(&db).await, 0);
    assert_eq!(command_count(&db).await, 0);
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM webauthn_credentials WHERE last_used_at IS NOT NULL"#
        )
        .fetch_one(&db)
        .await
        .unwrap(),
        0
    );
    sqlx::raw_sql("ALTER TABLE owner_audit_events DROP CONSTRAINT reject_execute_result")
        .execute(&db)
        .await
        .unwrap();
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
    for result in [
        sqlx::query!("DELETE FROM owner_audit_events")
            .execute(&db)
            .await,
        sqlx::query!("UPDATE owner_audit_events SET outcome='changed'")
            .execute(&db)
            .await,
        sqlx::query!("TRUNCATE owner_audit_events")
            .execute(&db)
            .await,
    ] {
        let err = result.unwrap_err();
        assert_eq!(
            err.as_database_error().unwrap().code().as_deref(),
            Some("42501")
        );
    }
}
