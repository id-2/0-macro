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
    app_with_core(db, owner, pin, Err(AccountQuotasReadError::NotConfigured))
}

fn app_with_core(
    db: &PgPool,
    owner: Option<&str>,
    pin: Option<&str>,
    core: Result<Arc<OmniRouteCoreClient>, AccountQuotasReadError>,
) -> Router {
    let jwt = JwtValidationArgs::new_testing();
    let correlation = agent_correlation_inbound::CorrelationState::new(
        agent_correlation_outbound::PgCorrelationRepository(db.clone()),
        jwt.clone(),
    );
    let mut state = OwnerState::new(db.clone(), jwt, owner, pin, WebAuthnConfig::new(RP, ORIGIN));
    state.account_quotas_core = core;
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
        assert!(parse_account(input).is_none());
    }
    assert_eq!(parse_account(Some(&id.to_string())), Some(id));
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
        Self::with_core(db, Err(AccountQuotasReadError::NotConfigured)).await
    }

    async fn with_core(
        db: &PgPool,
        core: Result<Arc<OmniRouteCoreClient>, AccountQuotasReadError>,
    ) -> Self {
        let owner = Person::create(db).await;
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let pin = enroll(db, owner.account, owner.subject, &key).await;
        let routes = app_with_core(db, Some(&owner.account.to_string()), Some(&pin), core);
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

fn supply_change(input: Value) -> Value {
    json!({"command_id":Uuid::now_v7(),"reason":"incident_response","action":{
        "kind":"change","domain":"supply","input":input
    }})
}

fn allocation_change(input: Value) -> Value {
    json!({"command_id":Uuid::now_v7(),"reason":"incident_response","action":{
        "kind":"change","domain":"allocations","input":input
    }})
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_pause_keeps_inherited_and_explicit_pool_limits(db: PgPool) {
    let c = Client::new(&db).await;
    let inherited = Person::create(&db).await;
    let explicit = Person::create(&db).await;
    let pool_id = "pool_claude_max";
    let tier = "starter";

    sqlx::query(
        "INSERT INTO owner_pool_allocation_presets(tier,pool_id,limit_amount) VALUES ($1,$2,40)
         ON CONFLICT (tier,pool_id) DO UPDATE SET limit_amount=EXCLUDED.limit_amount",
    )
    .bind(tier)
    .bind(pool_id)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO owner_account_pool_allocations(account_id,pool_id,mode,limit_amount)
         VALUES ($1,$2,'pooled_cap',7)",
    )
    .bind(explicit.account)
    .bind(pool_id)
    .execute(&db)
    .await
    .unwrap();

    for (account_id, limit) in [(inherited.account, 40), (explicit.account, 7)] {
        for ai_paused in [true, false] {
            let command = allocation_change(json!({
                "action":"set_ai_pause","account_id":account_id,"pool_id":pool_id,"ai_paused":ai_paused
            }));
            let signed = c.confirm(&command, true).await;
            send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
            let snapshot: Value =
                sqlx::query_scalar("SELECT owner_supply_allocation_payload($1,$2,1,$3)")
                    .bind(account_id)
                    .bind(pool_id)
                    .bind(tier)
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(snapshot["mode"], "pooled_cap");
            assert_eq!(snapshot["limitAmount"].as_f64(), Some(f64::from(limit)));
            assert_eq!(snapshot["aiPaused"], ai_paused);
        }
    }
}

fn without_assertion(command: &Value, preview: &Value) -> Value {
    json!({"command":command,"version":preview["version"],"preview_id":preview["preview_id"]})
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_supply_preview_redacts_raw_credentials_but_rejects_substitution(db: PgPool) {
    const SECRET: &str = "oauth:private-canary";
    let c = Client::new(&db).await;
    let source_id = Uuid::now_v7();
    let cmd = supply_change(json!({
        "action":"upsert_source","source_id":source_id,"pool_id":"pool_paid_api",
        "provider":"openai_api","source_kind":"api_key","display_name":"Test source",
        "secret_input":SECRET,"hard_cap_amount":20.0
    }));
    let preview = send(&c.routes, c.post(PREVIEW, &cmd), StatusCode::OK).await;
    assert!(!preview.to_string().contains(SECRET));
    assert!(
        preview["command"]["action"]["input"]
            .get("secret_input")
            .is_none()
    );
    assert_eq!(preview["after"]["source_id"], json!(source_id));
    let proof = Client::sign(&cmd, &preview, c.owner.subject, &c.key, true);
    let mut changed = proof.clone();
    changed["command"]["action"]["input"]["secret_input"] = json!("oauth:wrong-canary");
    send(&c.routes, c.post(EXECUTE, &changed), StatusCode::CONFLICT).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
    assert!(!receipt.to_string().contains(SECRET));
    let stored: String = sqlx::query_scalar(
        "SELECT concat_ws(' ', (SELECT to_jsonb(s)::text FROM owner_upstream_sources s WHERE source_id=$1),
            (SELECT jsonb_agg(e)::text FROM owner_audit_events e WHERE command_id=$2),
            (SELECT jsonb_agg(o)::text FROM owner_command_outbox o),
            (SELECT result::text FROM owner_change_receipts WHERE command_id=$2))",
    )
    .bind(source_id)
    .bind(serde_json::from_value::<Uuid>(cmd["command_id"].clone()).unwrap())
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(!stored.contains(SECRET));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_source_binding_requires_explicit_id_and_survives_metadata_edit(db: PgPool) {
    let c = Client::new(&db).await;
    let source_id = Uuid::now_v7();
    let catalog = json!({
        "action":"upsert_source","pool_id":"pool_paid_api","provider":"openai_api",
        "source_kind":"api_key","display_name":"Test source binding","hard_cap_amount":20.0
    });
    let draft = c.confirm(&supply_change(catalog.clone()), true).await;
    let draft_receipt = send(&c.routes, c.post(EXECUTE, &draft), StatusCode::OK).await;
    assert_eq!(draft_receipt["result"]["route_provider"], Value::Null);

    let mut binding = catalog.clone();
    binding["route_provider"] = json!("test-paid");
    binding["max_request_micro_usd"] = json!(2500);
    let no_id = supply_change(binding.clone());
    send(&c.routes, c.post(PREVIEW, &no_id), StatusCode::BAD_REQUEST).await;
    binding["source_id"] = json!(source_id);
    let mut missing_maximum = binding.clone();
    missing_maximum
        .as_object_mut()
        .unwrap()
        .remove("max_request_micro_usd");
    send(
        &c.routes,
        c.post(PREVIEW, &supply_change(missing_maximum)),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let mut invalid_route = binding.clone();
    invalid_route["route_provider"] = json!("https://example.com");
    send(
        &c.routes,
        c.post(PREVIEW, &supply_change(invalid_route)),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let mut invalid_maximum = binding.clone();
    invalid_maximum["max_request_micro_usd"] = json!(9007199254740992_i64);
    send(
        &c.routes,
        c.post(PREVIEW, &supply_change(invalid_maximum)),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let mut credential_input = binding.clone();
    credential_input["secret_input"] = json!(CANARY);
    send(
        &c.routes,
        c.post(PREVIEW, &supply_change(credential_input)),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let signed = c.confirm(&supply_change(binding), true).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
    assert_eq!(receipt["result"]["route_provider"], "test-paid");
    assert_eq!(receipt["result"]["max_request_micro_usd"], 2500);

    let mut metadata = catalog;
    metadata["source_id"] = json!(source_id);
    metadata["priority"] = json!(5);
    let metadata = supply_change(metadata);
    let preview = send(&c.routes, c.post(PREVIEW, &metadata), StatusCode::OK).await;
    assert_eq!(preview["before"]["priority"], 100);
    assert_eq!(preview["after"]["priority"], 5);
    for side in ["before", "after"] {
        assert_eq!(preview[side]["route_provider"], "test-paid");
        assert_eq!(preview[side]["max_request_micro_usd"], 2500);
    }
    let proof = Client::sign(&metadata, &preview, c.owner.subject, &c.key, true);
    send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
    let read = json!({"domain":"supply","query":{"view":"sources"}});
    let inventory = send(&c.routes, c.post("/owner/read", &read), StatusCode::OK).await;
    let id = json!(source_id);
    let bound = inventory["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["source_id"] == id)
        .unwrap();
    assert_eq!(bound["route_provider"], "test-paid");
    assert_eq!(bound["max_request_micro_usd"], 2500);
    assert_eq!(bound["zero_provider_tariff"], false);
    assert_eq!(bound["priority"], 5);

    let mut free = json!({
        "action":"upsert_source","source_id":Uuid::now_v7(),"pool_id":"pool_free_models",
        "provider":"openrouter_free","route_provider":"test-free","source_kind":"free_upstream",
        "display_name":"Test free source","hard_cap_amount":20.0
    });
    send(
        &c.routes,
        c.post(PREVIEW, &supply_change(free.clone())),
        StatusCode::BAD_REQUEST,
    )
    .await;
    free["zero_provider_tariff"] = json!(true);
    let proof = c.confirm(&supply_change(free), true).await;
    let receipt = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
    assert_eq!(receipt["result"]["zero_provider_tariff"], true);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_cannot_reinterpret_an_existing_pool_identity(db: PgPool) {
    let c = Client::new(&db).await;
    let existing = json!({
        "action":"upsert_pool","pool_id":"pool_paid_api","name":"Paid API",
        "pool_role":"primary","pool_kind":"api_key","unit":"usd","window_kind":"30d"
    });
    for (field, value) in [
        ("unit", "ru"),
        ("window_kind", "24h"),
        ("pool_kind", "subscription"),
        ("pool_role", "fallback_free"),
    ] {
        let mut changed = existing.clone();
        changed[field] = json!(value);
        send(
            &c.routes,
            c.post(PREVIEW, &supply_change(changed)),
            StatusCode::CONFLICT,
        )
        .await;
    }
    let signed = c.confirm(&supply_change(existing), true).await;
    send(&c.routes, c.post(EXECUTE, &signed), StatusCode::OK).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_boost_and_cooldown_apply_the_reviewed_duration_once(db: PgPool) {
    let c = Client::new(&db).await;
    let source_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO owner_upstream_sources (source_id,pool_id,provider,source_kind,display_name,secret_hint)
         VALUES ($1,'pool_paid_api','openai_api','api_key','Test source','unset')",
    )
    .bind(source_id)
    .execute(&db)
    .await
    .unwrap();
    let boost = allocation_change(json!({
        "action":"grant_boost","account_id":c.owner.account,"pool_id":"pool_paid_api",
        "ttl_hours":2,"extra_amount":10.0
    }));
    let cooldown = supply_change(json!({
        "action":"set_source_status","source_id":source_id,"status":"cooldown","cooldown_minutes":37
    }));
    let boost_preview = send(&c.routes, c.post(PREVIEW, &boost), StatusCode::OK).await;
    let cooldown_preview = send(&c.routes, c.post(PREVIEW, &cooldown), StatusCode::OK).await;
    assert_eq!(boost_preview["after"]["ttl_hours"], 2);
    assert_eq!(cooldown_preview["after"]["cooldown_minutes"], 37);
    let execute_not_before: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&db)
        .await
        .unwrap();
    for (command, preview) in [(&boost, &boost_preview), (&cooldown, &cooldown_preview)] {
        let proof = Client::sign(command, preview, c.owner.subject, &c.key, true);
        let applied = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
        let replay = send(&c.routes, c.post(EXECUTE, &proof), StatusCode::OK).await;
        assert_eq!(replay, applied);
    }
    let boost_expiry: DateTime<Utc> =
        sqlx::query_scalar("SELECT expires_at FROM owner_account_quota_boosts WHERE account_id=$1")
            .bind(c.owner.account)
            .fetch_one(&db)
            .await
            .unwrap();
    let cooldown_expiry: DateTime<Utc> =
        sqlx::query_scalar("SELECT cooldown_until FROM owner_upstream_sources WHERE source_id=$1")
            .bind(source_id)
            .fetch_one(&db)
            .await
            .unwrap();
    let execute_not_after: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&db)
        .await
        .unwrap();
    for (expiry, duration) in [
        (boost_expiry, chrono::Duration::hours(2)),
        (cooldown_expiry, chrono::Duration::minutes(37)),
    ] {
        assert!((execute_not_before..=execute_not_after).contains(&(expiry - duration)));
    }
    assert_eq!(command_count(&db).await, 2);

    let mut next_boost = boost;
    next_boost["command_id"] = json!(Uuid::now_v7());
    let active = send(&c.routes, c.post(PREVIEW, &next_boost), StatusCode::OK).await;
    assert_eq!(active["before"]["active_boost"], 10.0);
    sqlx::query(
        "UPDATE owner_account_quota_boosts SET expires_at=clock_timestamp()-interval '1 second'
         WHERE account_id=$1",
    )
    .bind(c.owner.account)
    .execute(&db)
    .await
    .unwrap();
    let expired = send(&c.routes, c.post(PREVIEW, &next_boost), StatusCode::OK).await;
    assert_eq!(expired["before"]["active_boost"], 0.0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_sudo_is_bound_to_the_session_and_live_pinned_key_and_never_authorizes_critical(
    db: PgPool,
) {
    let c = Client::new(&db).await;
    let routine = || {
        allocation_change(json!({
            "action":"set_allocation","account_id":c.owner.account,
            "pool_id":"pool_paid_api","limit_amount":20.0
        }))
    };
    let before = routine();
    let preview = send(&c.routes, c.post(PREVIEW, &before), StatusCode::OK).await;
    assert_eq!(preview["requires_assertion"], true);
    send(
        &c.routes,
        c.post(EXECUTE, &without_assertion(&before, &preview)),
        StatusCode::FORBIDDEN,
    )
    .await;

    let other_token = c.owner.token(json!({}));
    let other_session = send(
        &c.routes,
        request(SESSION, &other_token, None),
        StatusCode::OK,
    )
    .await;
    let sudo = send(
        &c.routes,
        c.post("/auth/owner/sudo/preview", &json!({})),
        StatusCode::OK,
    )
    .await;
    let signed = Client::sign(&json!(null), &sudo, c.owner.subject, &c.key, true);
    let activate = json!({"preview_id":sudo["preview_id"],"assertion":signed["assertion"]});
    send(
        &c.routes,
        request(
            "/auth/owner/sudo/activate",
            &other_token,
            Some((
                &activate,
                other_session["csrf_token"].as_str().unwrap(),
                ORIGIN,
            )),
        ),
        StatusCode::FORBIDDEN,
    )
    .await;
    let granted = send(
        &c.routes,
        c.post("/auth/owner/sudo/activate", &activate),
        StatusCode::OK,
    )
    .await;
    let session = send(&c.routes, request(SESSION, &c.token, None), StatusCode::OK).await;
    assert_eq!(session["sudo_expires_at"], granted["expires_at"]);
    send(
        &c.routes,
        c.post("/auth/owner/sudo/activate", &activate),
        StatusCode::FORBIDDEN,
    )
    .await;
    let critical = supply_change(json!({
        "action":"upsert_source","pool_id":"pool_paid_api","provider":"openai_api",
        "source_kind":"api_key","display_name":"Critical source","hard_cap_amount":20.0
    }));
    let preview = send(&c.routes, c.post(PREVIEW, &critical), StatusCode::OK).await;
    assert_eq!(preview["requires_assertion"], true);
    send(
        &c.routes,
        c.post(EXECUTE, &without_assertion(&critical, &preview)),
        StatusCode::FORBIDDEN,
    )
    .await;
    let fresh = Client::sign(&critical, &preview, c.owner.subject, &c.key, true);
    send(&c.routes, c.post(EXECUTE, &fresh), StatusCode::OK).await;

    // A fresh routine preview in another access token cannot spend this sudo.
    let foreign = routine();
    let foreign_csrf = other_session["csrf_token"].as_str().unwrap();
    let foreign_preview = send(
        &c.routes,
        request(
            PREVIEW,
            &other_token,
            Some((&foreign, foreign_csrf, ORIGIN)),
        ),
        StatusCode::OK,
    )
    .await;
    assert_eq!(foreign_preview["requires_assertion"], true);
    send(
        &c.routes,
        request(
            EXECUTE,
            &other_token,
            Some((
                &without_assertion(&foreign, &foreign_preview),
                foreign_csrf,
                ORIGIN,
            )),
        ),
        StatusCode::FORBIDDEN,
    )
    .await;

    let check_routine = async |command: Value| {
        let preview = send(&c.routes, c.post(PREVIEW, &command), StatusCode::OK).await;
        assert_eq!(preview["requires_assertion"], false);
        without_assertion(&command, &preview)
    };
    let applied = check_routine(routine()).await;
    send(&c.routes, c.post(EXECUTE, &applied), StatusCode::OK).await;
    let revoked = check_routine(routine()).await;

    let validity: (i64, bool) = sqlx::query_as(
        "SELECT EXTRACT(EPOCH FROM (expires_at-granted_at))::bigint,
                expires_at <= to_timestamp($2::bigint)
         FROM owner_sudo_sessions WHERE owner_account_id=$1",
    )
    .bind(c.owner.account)
    .bind(
        serde_json::from_slice::<Value>(
            &URL_SAFE_NO_PAD
                .decode(c.token.split('.').nth(1).unwrap())
                .unwrap(),
        )
        .unwrap()["exp"]
            .as_i64()
            .unwrap(),
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!((1..=900).contains(&validity.0) && validity.1);
    sqlx::query(
        "UPDATE owner_sudo_sessions SET granted_at=clock_timestamp()-interval '2 seconds',
             expires_at=clock_timestamp()-interval '1 second' WHERE owner_account_id=$1",
    )
    .bind(c.owner.account)
    .execute(&db)
    .await
    .unwrap();
    send(&c.routes, c.post(EXECUTE, &revoked), StatusCode::FORBIDDEN).await;

    let sudo = send(
        &c.routes,
        c.post("/auth/owner/sudo/preview", &json!({})),
        StatusCode::OK,
    )
    .await;
    let signed = Client::sign(&json!(null), &sudo, c.owner.subject, &c.key, true);
    let activate = json!({"preview_id":sudo["preview_id"],"assertion":signed["assertion"]});
    send(
        &c.routes,
        c.post("/auth/owner/sudo/activate", &activate),
        StatusCode::OK,
    )
    .await;
    sqlx::query("UPDATE webauthn_credentials SET revoked_at=clock_timestamp() WHERE account_id=$1")
        .bind(c.owner.account)
        .execute(&db)
        .await
        .unwrap();
    send(&c.routes, c.post(EXECUTE, &revoked), StatusCode::FORBIDDEN).await;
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

const CORE_TOKEN: &str = "owner-quota-core-token";

fn core_at(
    server: &wiremock::MockServer,
) -> Result<Arc<OmniRouteCoreClient>, AccountQuotasReadError> {
    let config = crate::service::inference_keys::OmniRouteCoreConfig::new(server.uri(), CORE_TOKEN);
    Ok(Arc::new(OmniRouteCoreClient::new(config).unwrap()))
}

fn account_requests_path(account: Uuid) -> String {
    format!("/rox/owner/supply/accounts/{account}/requests")
}

fn account_quotas_read(account_id: &str) -> Value {
    json!({"domain":"allocations","query":{"view":"account_quotas","account_id":account_id}})
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_reads_live_account_quotas_only_after_an_audited_valid_target(db: PgPool) {
    use wiremock::matchers::{header, method, path};
    let path_read = "/owner/read";
    let target = Person::create(&db).await;
    let server = wiremock::MockServer::start().await;
    // Exactly one Core call: denied, malformed and unknown targets never reach Core.
    wiremock::Mock::given(method("GET"))
        .and(path(format!("/rox/accounts/{}/quotas", target.account)))
        .and(header("authorization", format!("Bearer {CORE_TOKEN}")))
        .respond_with(wiremock::ResponseTemplate::new(200).set_body_json(json!({
            "aiPaused":false,"freeFallbackEnabled":true,"anyFallbackActive":false,
            "freeFallbackModels":["internal/model-id"],
            "pools":[{"familyLabel":"Семейство Claude","unit":"usd","windowKind":"5h",
                "limitAmount":2500001,"usedAmount":2000000,"remainingAmount":500001,
                "resetAt":null,"fallbackActive":false,"sourceId":"upstream-only"}]
        })))
        .expect(1)
        .mount(&server)
        .await;
    // Core may send more rows and more fields than the console is allowed to show.
    let mut core_requests: Vec<Value> = (0..21)
        .map(|second| {
            json!({"at":format!("2026-12-21T10:00:{second:02}Z"),"modelRequested":"claude-large",
                "modelServed":"claude-large","servedPoolId":"pool-claude","fallbackReason":null,
                "state":"served"})
        })
        .collect();
    core_requests[0] = json!({"at":"2026-12-21T10:00:00Z","modelRequested":"claude-large",
        "modelServed":"free-small","servedPoolId":"pool-free",
        "fallbackReason":"quota_exhausted","state":"fallback",
        "requestId":"req-upstream-only","apiKeyId":"key-upstream-only",
        "accountId":target.account,"inputTokens":1234,"outputTokens":99,"prompt":CANARY});
    wiremock::Mock::given(method("GET"))
        .and(path(account_requests_path(target.account)))
        .and(header("authorization", format!("Bearer {CORE_TOKEN}")))
        .respond_with(
            wiremock::ResponseTemplate::new(200).set_body_json(json!({"requests":core_requests})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let c = Client::with_core(&db, core_at(&server)).await;
    let query = account_quotas_read(&target.account.to_string());

    let stranger = Person::create(&db).await.token(json!({}));
    send(
        &c.routes,
        request(path_read, &stranger, Some((&query, &c.csrf, ORIGIN))),
        StatusCode::FORBIDDEN,
    )
    .await;
    send(
        &c.routes,
        request(path_read, &c.token, Some((&query, "", ORIGIN))),
        StatusCode::FORBIDDEN,
    )
    .await;
    for (bad, status) in [
        (account_quotas_read("not-a-uuid"), StatusCode::BAD_REQUEST),
        (
            account_quotas_read(&Uuid::nil().to_string()),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"domain":"allocations","query":{"view":"account_quotas"}}),
            StatusCode::BAD_REQUEST,
        ),
        (
            account_quotas_read(&Uuid::now_v7().to_string()),
            StatusCode::NOT_FOUND,
        ),
    ] {
        send(&c.routes, c.post(path_read, &bad), status).await;
    }

    let live = send(&c.routes, c.post(path_read, &query), StatusCode::OK).await;
    assert_eq!(live["account_id"], json!(target.account));
    assert_eq!(live["quota_state"], "live");
    // Same projection and units as the cabinet: microUSD becomes dollars,
    // upstream-only fields and fallback model ids are dropped.
    assert_eq!(
        live["quotas"],
        json!({
            "aiPaused":false,"freeFallbackEnabled":true,"freeFallbackModels":[],
            "anyFallbackActive":false,
            "pools":[{"familyLabel":"Семейство Claude","unit":"usd","windowKind":"5h",
                "limitAmount":2.500001,"usedAmount":2.0,"remainingAmount":0.500001,
                "resetAt":null,"fallbackActive":false}]
        })
    );

    assert_eq!(live["request_trace_state"], "live");
    let traces = live["request_traces"].as_array().unwrap();
    assert_eq!(traces.len(), 20);
    // Exactly the six contract fields: no ids, token counts or payload.
    assert_eq!(
        traces[0],
        json!({"at":"2026-12-21T10:00:00Z","modelRequested":"claude-large",
            "modelServed":"free-small","servedPoolId":"pool-free",
            "fallbackReason":"quota_exhausted","state":"fallback"})
    );
    assert_eq!(traces[19]["at"], "2026-12-21T10:00:19Z");
    let wire = live.to_string();
    for leaked in ["upstream-only", "Tokens", "prompt", CANARY, CORE_TOKEN] {
        assert!(
            !wire.contains(leaked),
            "{leaked} leaked into the owner read"
        );
    }

    let audit = send(
        &c.routes,
        request("/owner/audit?action=allocations", &c.token, None),
        StatusCode::OK,
    )
    .await;
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| { e["outcome"] == "allowed" && e["target_id"] == json!(target.account) })
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_account_quotas_are_unavailable_not_local_amounts_when_core_fails(db: PgPool) {
    let target = Person::create(&db).await;
    sqlx::query(
        "INSERT INTO owner_account_pool_allocations(account_id,pool_id,mode,limit_amount)
         SELECT $1, pool_id, 'pooled_cap', 77 FROM owner_capacity_pools LIMIT 1",
    )
    .bind(target.account)
    .execute(&db)
    .await
    .unwrap();
    let query = account_quotas_read(&target.account.to_string());
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::any())
        .respond_with(wiremock::ResponseTemplate::new(503))
        .mount(&server)
        .await;
    for (core, state) in [
        (core_at(&server), "unavailable"),
        (Err(AccountQuotasReadError::Unavailable), "unavailable"),
        (Err(AccountQuotasReadError::NotConfigured), "not_configured"),
    ] {
        let c = Client::with_core(&db, core).await;
        let read = send(&c.routes, c.post("/owner/read", &query), StatusCode::OK).await;
        assert_eq!(read["quota_state"], state);
        assert_eq!(read["quotas"], Value::Null);
        assert_eq!(read["request_trace_state"], state);
        assert_eq!(read["request_traces"], Value::Null);
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_account_quotas_and_request_traces_fail_independently(db: PgPool) {
    use wiremock::matchers::{method, path};
    let target = Person::create(&db).await;
    let query = account_quotas_read(&target.account.to_string());
    let quotas_path = format!("/rox/accounts/{}/quotas", target.account);
    let quotas = json!({"aiPaused":false,"freeFallbackEnabled":false,"anyFallbackActive":false,
        "pools":[]});
    let trace = |reason: String| {
        json!({"requests":[{"at":"2026-12-21T10:00:00Z","modelRequested":"claude-large",
            "modelServed":null,"servedPoolId":null,"fallbackReason":reason,"state":"rejected"}]})
    };
    let ok = |body: Value| wiremock::ResponseTemplate::new(200).set_body_json(body);
    let down = || wiremock::ResponseTemplate::new(503);
    for (quota_response, trace_response, quota_state, trace_state) in [
        // The trace endpoint is absent or broken: quotas still arrive.
        (ok(quotas.clone()), down(), "live", "unavailable"),
        (
            ok(quotas.clone()),
            wiremock::ResponseTemplate::new(404),
            "live",
            "unavailable",
        ),
        (
            ok(quotas.clone()),
            ok(json!({"items":[]})),
            "live",
            "unavailable",
        ),
        // An oversized or multi-line "reason" could carry a payload: show nothing.
        (
            ok(quotas.clone()),
            ok(trace("x".repeat(257))),
            "live",
            "unavailable",
        ),
        (
            ok(quotas.clone()),
            ok(trace("line\nbreak".to_owned())),
            "live",
            "unavailable",
        ),
        // Quotas are down: the trace still arrives.
        (
            down(),
            ok(trace("no_capacity".to_owned())),
            "unavailable",
            "live",
        ),
        // No requests yet is a live, empty trace, not an outage.
        (
            ok(quotas.clone()),
            ok(json!({"requests":[]})),
            "live",
            "live",
        ),
    ] {
        let server = wiremock::MockServer::start().await;
        wiremock::Mock::given(method("GET"))
            .and(path(quotas_path.clone()))
            .respond_with(quota_response)
            .mount(&server)
            .await;
        wiremock::Mock::given(method("GET"))
            .and(path(account_requests_path(target.account)))
            .respond_with(trace_response)
            .mount(&server)
            .await;
        let c = Client::with_core(&db, core_at(&server)).await;
        let read = send(&c.routes, c.post("/owner/read", &query), StatusCode::OK).await;
        assert_eq!(read["quota_state"], quota_state);
        assert_eq!(read["quotas"].is_null(), quota_state != "live");
        assert_eq!(read["request_trace_state"], trace_state);
        assert_eq!(read["request_traces"].is_array(), trace_state == "live");
    }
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

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn an_unconfirmed_address_does_not_open_the_owner_console(db: PgPool) {
    let person = Person::create(&db).await;
    let mut state = OwnerState::new(
        db.clone(),
        JwtValidationArgs::new_testing(),
        None,
        None,
        WebAuthnConfig::new(RP, ORIGIN),
    );
    state.admins.emails = vec![person.profile.strip_prefix("macro|").unwrap().to_owned()];
    let mut conn = db.acquire().await.unwrap();
    assert!(
        state
            .admins
            .admits(&mut conn, person.account)
            .await
            .expect("admission lookup")
    );

    sqlx::query("UPDATE rox_user SET signup_confirmed = false WHERE id = $1")
        .bind(person.subject)
        .execute(&db)
        .await
        .unwrap();
    assert!(
        !state
            .admins
            .admits(&mut conn, person.account)
            .await
            .expect("admission lookup")
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn claiming_a_granted_address_later_does_not_open_the_owner_console(db: PgPool) {
    let person = Person::create(&db).await;
    let mut state = OwnerState::new(
        db.clone(),
        JwtValidationArgs::new_testing(),
        None,
        None,
        WebAuthnConfig::new(RP, ORIGIN),
    );
    state.admins.grants = true;
    let mut conn = db.acquire().await.unwrap();
    sqlx::query("INSERT INTO owner_platform_admins (email) VALUES ('ada.example@rox.one')")
        .execute(&mut *conn)
        .await
        .unwrap();
    let handle = rox_user_id::handle::MailboxHandle::parse("ada.example").unwrap();
    rox_db_client::user::handles::claim_handle_for_account_in_tx(
        &mut conn,
        person.account,
        &handle,
        None,
    )
    .await
    .unwrap();
    assert!(
        !state
            .admins
            .admits(&mut conn, person.account)
            .await
            .expect("admission lookup")
    );

    sqlx::query(
        "UPDATE owner_platform_admins SET account_id = $1 WHERE email = 'ada.example@rox.one'",
    )
    .bind(person.account)
    .execute(&mut *conn)
    .await
    .unwrap();
    assert!(
        state
            .admins
            .admits(&mut conn, person.account)
            .await
            .expect("admission lookup")
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_summary_page_scans_without_holding_the_journal_lock(db: PgPool) {
    let c = Client::new(&db).await;
    // Model usage cannot be read until this lock goes.
    let mut blocker = db.begin().await.unwrap();
    sqlx::query("LOCK TABLE ai_usage IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *blocker)
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION journal_written() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN PERFORM pg_notify('journal', ''); RETURN NULL; END $$;
         CREATE TRIGGER journal_written AFTER INSERT ON owner_audit_events
         FOR EACH ROW WHEN (NEW.action = 'overview') EXECUTE FUNCTION journal_written()",
    )
    .execute(&db)
    .await
    .unwrap();
    let mut journal = sqlx::postgres::PgListener::connect_with(&db).await.unwrap();
    journal.listen("journal").await.unwrap();
    let query = json!({"domain":"overview","query":{"window_hours":24}});
    let page = send(&c.routes, c.post("/owner/read", &query), StatusCode::OK);
    let closure = async {
        // Delivered when the transaction that wrote the journal entry commits.
        journal.recv().await.unwrap();
        let mut other = db.begin().await.unwrap();
        let free: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
            .bind(ADMIN_LOCK)
            .fetch_one(&mut *other)
            .await
            .unwrap();
        blocker.rollback().await.unwrap();
        free
    };

    let (page, free) = tokio::join!(page, closure);

    assert!(free);
    // Measured, so the page was still waiting when the lock was tried.
    assert_eq!(page["models"].get("unknown"), None);

    let invalid = json!({"domain":"overview","query":{"window_hours":0}});
    send(
        &c.routes,
        c.post("/owner/read", &invalid),
        StatusCode::BAD_REQUEST,
    )
    .await;
}
