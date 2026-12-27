use super::*;
use chrono::Duration;
use sqlx::PgPool;

async fn account(conn: &mut PgConnection, email: &str) -> Uuid {
    let id = Uuid::now_v7();
    let subject = Uuid::now_v7();
    let profile = format!("macro|{email}");
    sqlx::query!(
        "INSERT INTO accounts(id,status,activated_at) VALUES ($1,'active',now())",
        id
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO rox_user(id,username,email,stripe_customer_id,signup_confirmed)
         VALUES ($1,$2,$2,$3,true)",
        subject,
        email,
        format!("cus_{subject}")
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User"(id,email,rox_user_id,name) VALUES ($1,$2,$3,'Directory person')"#,
        profile,
        email,
        subject
    )
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
         VALUES ($1,$2,$3,true)",
        id,
        profile,
        subject
    )
    .execute(conn)
    .await
    .unwrap();
    id
}

fn invite(email: &str) -> Value {
    json!({"action":"invite", "invitation_id":Uuid::now_v7(), "email":email,
           "display_name":"<Directory & Co>", "plan_tier":"business",
           "ends_at":Utc::now() + Duration::days(30)})
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn preview_is_pure_and_duplicate_invites_do_not_provision_people(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let first = invite("New+one@Example.org");
    let change = preview(&mut tx, &first).await.unwrap();
    assert_eq!(preview(&mut tx, &first).await.unwrap().after, change.after);
    assert!(!change.after.to_string().contains("example.org"));
    assert_eq!(
        read(&mut tx, json!({"view":"invitations"})).await.unwrap()["items"],
        json!([])
    );
    let receipt = execute(&mut tx, owner, Uuid::now_v7(), &first)
        .await
        .unwrap();
    assert_eq!(receipt["invitation_id"], first["invitation_id"]);
    assert!(!receipt.to_string().contains("Directory"));
    let again = invite("new+one@example.org");
    assert_eq!(
        execute(&mut tx, owner, Uuid::now_v7(), &again)
            .await
            .unwrap(),
        receipt
    );
    let resend = json!({"action":"resend", "invitation_id":first["invitation_id"]});
    let cancel = json!({"action":"cancel", "invitation_id":first["invitation_id"]});
    let before = preview(&mut tx, &cancel).await.unwrap().before;
    execute(&mut tx, owner, Uuid::now_v7(), &resend)
        .await
        .unwrap();
    assert_ne!(preview(&mut tx, &cancel).await.unwrap().before, before);
    execute(&mut tx, owner, Uuid::now_v7(), &cancel)
        .await
        .unwrap();
    assert!(matches!(
        preview(&mut tx, &resend).await,
        Err(ChangeError::Conflict)
    ));
    assert!(delivery::claim(&mut tx).await.unwrap().is_none());
    let counts = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM accounts) AS "accounts!",
                  (SELECT count(*) FROM "User") AS "profiles!",
                  (SELECT count(*) FROM provisioning_operations) AS "resources!""#
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        (counts.accounts, counts.profiles, counts.resources),
        (1, 1, 0)
    );
    let existing = invite("OWNER@example.org");
    assert_eq!(
        execute(&mut tx, owner, Uuid::now_v7(), &existing)
            .await
            .unwrap(),
        json!({"account_id":owner})
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn late_delivery_receipt_cannot_complete_a_resend_or_reopen_a_cancellation(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let first = invite("recipient@example.org");
    execute(&mut tx, owner, Uuid::now_v7(), &first)
        .await
        .unwrap();
    let stale = delivery::claim(&mut tx).await.unwrap().unwrap();
    let resend = json!({"action":"resend","invitation_id":first["invitation_id"]});
    assert!(matches!(
        preview(&mut tx, &resend).await,
        Err(ChangeError::Conflict)
    ));
    delivery::finish(&mut tx, &stale, false).await.unwrap();
    execute(&mut tx, owner, Uuid::now_v7(), &resend)
        .await
        .unwrap();
    let current = delivery::claim(&mut tx).await.unwrap().unwrap();
    delivery::finish(&mut tx, &stale, true).await.unwrap();
    let page = read(&mut tx, json!({"view":"invitations"})).await.unwrap();
    assert_eq!(page["items"][0]["delivery_state"], "sending");
    assert!(page["items"][0]["sent_at"].is_null());
    let cancel = json!({"action":"cancel","invitation_id":first["invitation_id"]});
    execute(&mut tx, owner, Uuid::now_v7(), &cancel)
        .await
        .unwrap();
    delivery::finish(&mut tx, &current, true).await.unwrap();
    let page = read(&mut tx, json!({"view":"invitations"})).await.unwrap();
    assert_eq!(page["items"][0]["state"], "cancelled");
    assert!(page["items"][0]["sent_at"].is_null());
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn only_verified_registration_can_claim_a_delivered_external_invitation(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let email = "person@example.org";
    let command = invite(email);
    for bad in [
        json!({"email":"person@RoX.One"}),
        json!({"email":"a@b.c\r\nBcc: x@y.z"}),
        json!({"display_name":" "}),
        json!({"plan_tier":"custom"}),
        json!({"ends_at":"2000-01-01T00:00:00Z"}),
        json!({"role":"owner"}),
    ] {
        let mut input = command.clone();
        input
            .as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        assert!(matches!(
            preview(&mut tx, &input).await,
            Err(ChangeError::Invalid)
        ));
    }
    let mut invalid_team = command.clone();
    invalid_team["team_id"] = json!(Uuid::now_v7());
    assert!(matches!(
        preview(&mut tx, &invalid_team).await,
        Err(ChangeError::Missing | ChangeError::Conflict)
    ));
    execute(&mut tx, owner, Uuid::now_v7(), &command)
        .await
        .unwrap();
    let mail = delivery::claim(&mut tx).await.unwrap().unwrap();
    assert_eq!(mail.email, email);
    assert!(mail.html().contains("&lt;Directory &amp; Co&gt;"));
    assert!(!mail.html().contains(email));
    assert!(delivery::claim(&mut tx).await.unwrap().is_none());
    delivery::finish(&mut tx, &mail, true).await.unwrap();
    let subject = account(&mut tx, email).await;
    accept_invitation(&mut tx, subject, email).await.unwrap();
    assert_eq!(
        card(&mut tx, subject).await["entitlement"]["plan_tier"],
        "rox_pilot"
    );
    sqlx::query!(
        "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
         VALUES ($1,$2,$3,$3,0)",
        Uuid::now_v7(),
        subject,
        subject.as_bytes().as_slice()
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    accept_invitation(&mut tx, owner, email).await.unwrap();
    accept_invitation(&mut tx, subject, "person+wrong@example.org")
        .await
        .unwrap();
    assert_eq!(
        card(&mut tx, subject).await["entitlement"]["plan_tier"],
        "rox_pilot"
    );
    accept_invitation(&mut tx, subject, email).await.unwrap();
    accept_invitation(&mut tx, subject, email).await.unwrap();
    let details = card(&mut tx, subject).await;
    assert_eq!(details["entitlement"]["plan_tier"], "business");
    assert_eq!(details["display_name"], "<Directory & Co>");
    assert_eq!(details["assignments"].as_array().unwrap().len(), 1);
    assert_eq!(
        card(&mut tx, owner).await["entitlement"]["plan_tier"],
        "rox_pilot"
    );
    assert!(matches!(
        preview(
            &mut tx,
            &json!({"action":"cancel", "invitation_id":command["invitation_id"]})
        )
        .await,
        Err(ChangeError::Conflict)
    ));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn verified_signup_survives_unknown_delivery_and_late_ack(db: PgPool) {
    let owner = account(&mut *db.acquire().await.unwrap(), "owner@example.org").await;
    for (email, resend) in [("late@example.org", false), ("lost@example.org", true)] {
        let command = invite(email);
        let id: Uuid = serde_json::from_value(command["invitation_id"].clone()).unwrap();
        let command_id = Uuid::now_v7();
        let mut tx = db.begin().await.unwrap();
        execute(&mut tx, owner, command_id, &command).await.unwrap();
        let first = delivery::claim(&mut tx).await.unwrap().unwrap();
        sqlx::query!("UPDATE owner_invitations SET claimed_at=now()-interval '2 minutes' WHERE invitation_id=$1", id)
            .execute(&mut *tx).await.unwrap();
        assert!(delivery::claim(&mut tx).await.unwrap().is_none());
        let subject = account(&mut tx, email).await;
        sqlx::query!(
            "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
             VALUES ($1,$2,$3,$3,0)", Uuid::now_v7(), subject, subject.as_bytes().as_slice(),
        ).execute(&mut *tx).await.unwrap();
        accept_invitation(&mut tx, subject, email).await.unwrap();
        assert_eq!(
            card(&mut tx, subject).await["entitlement"]["plan_tier"],
            "rox_pilot"
        );
        tx.commit().await.unwrap();

        let mut tx = db.begin().await.unwrap();
        assert!(
            !invitations::recover(
                &mut tx,
                &crate::service::signup_policy::SignupPolicy::allow_all()
            )
            .await
            .unwrap()
        );
        let mail = if resend {
            let receipt = execute(
                &mut tx,
                owner,
                Uuid::now_v7(),
                &json!({"action":"resend","invitation_id":id}),
            )
            .await
            .unwrap();
            assert_eq!(receipt["invitation_id"], json!(id));
            let next = delivery::claim(&mut tx).await.unwrap().unwrap();
            delivery::finish(&mut tx, &first, true).await.unwrap();
            assert!(
                !invitations::recover(
                    &mut tx,
                    &crate::service::signup_policy::SignupPolicy::allow_all()
                )
                .await
                .unwrap()
            );
            next
        } else {
            first
        };
        delivery::finish(&mut tx, &mail, true).await.unwrap();
        tx.commit().await.unwrap();

        let mut tx = db.begin().await.unwrap();
        let policy = crate::service::signup_policy::SignupPolicy::allow_all();
        assert!(invitations::recover(&mut tx, &policy).await.unwrap());
        assert!(!invitations::recover(&mut tx, &policy).await.unwrap());
        let details = card(&mut tx, subject).await;
        assert_eq!(details["entitlement"]["plan_tier"], "business");
        assert_eq!(
            details["assignments"][0]["assignment_id"],
            json!(command_id)
        );
        let outbox = sqlx::query_scalar!(
            "SELECT aggregate_id FROM domain_outbox WHERE id=$1 AND event_type='account.entitlement.changed'",
            command_id,
        ).fetch_one(&mut *tx).await.unwrap();
        assert_eq!(outbox, subject);
        tx.commit().await.unwrap();
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn recovery_does_not_restore_cancelled_expired_or_revoked_signup(db: PgPool) {
    use crate::service::signup_policy::SignupPolicy;

    let owner = account(&mut *db.acquire().await.unwrap(), "owner@example.org").await;
    for (email, terminal) in [
        ("cancelled@example.org", "cancelled"),
        ("expired@example.org", "expired"),
        ("revoked@example.org", "conflict"),
    ] {
        let command = invite(email);
        let id: Uuid = serde_json::from_value(command["invitation_id"].clone()).unwrap();
        let mut tx = db.begin().await.unwrap();
        execute(&mut tx, owner, Uuid::now_v7(), &command)
            .await
            .unwrap();
        let mail = delivery::claim(&mut tx).await.unwrap().unwrap();
        let subject = account(&mut tx, email).await;
        sqlx::query!(
            "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
             VALUES ($1,$2,$3,$3,0)", Uuid::now_v7(), subject, subject.as_bytes().as_slice(),
        ).execute(&mut *tx).await.unwrap();
        accept_invitation(&mut tx, subject, email).await.unwrap();
        tx.commit().await.unwrap();

        let mut tx = db.begin().await.unwrap();
        delivery::finish(&mut tx, &mail, true).await.unwrap();
        match terminal {
            "cancelled" => {
                execute(
                    &mut tx,
                    owner,
                    Uuid::now_v7(),
                    &json!({"action":"cancel","invitation_id":id}),
                )
                .await
                .unwrap();
            }
            "expired" => {
                sqlx::query!(
                    "UPDATE owner_invitations SET created_at=now()-interval '2 days',
                    ends_at=now()-interval '1 day' WHERE invitation_id=$1",
                    id
                )
                .execute(&mut *tx)
                .await
                .unwrap();
            }
            _ => {
                sqlx::query!(
                    "UPDATE webauthn_credentials SET revoked_at=now() WHERE account_id=$1",
                    subject
                )
                .execute(&mut *tx)
                .await
                .unwrap();
            }
        }
        let policy = SignupPolicy::allow_all();
        assert_eq!(
            invitations::recover(&mut tx, &policy).await.unwrap(),
            terminal == "conflict"
        );
        let page = read(&mut tx, json!({"view":"invitations","search":email}))
            .await
            .unwrap();
        assert_eq!(page["items"][0]["state"], terminal);
        assert!(page["items"][0]["account_id"].is_null());
        assert_eq!(
            card(&mut tx, subject).await["entitlement"]["plan_tier"],
            "rox_pilot"
        );
        tx.commit().await.unwrap();
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn invitation_rechecks_team_and_never_moves_an_existing_member(db: PgPool) {
    use crate::service::owner_membership;
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let team = owner_membership::execute(
        &mut tx,
        owner,
        Uuid::now_v7(),
        &json!({
            "action":"create_team", "account_id":owner, "name":"Studio", "handle":"invitedgroup"
        }),
    )
    .await
    .unwrap()["team_id"]
        .take();
    let mut accepted_invite = Value::Null;
    for (email, occupied) in [("one@example.org", false), ("two@example.org", true)] {
        let mut command = invite(email);
        if !occupied {
            accepted_invite = command["invitation_id"].clone();
        }
        command["team_id"] = team.clone();
        execute(&mut tx, owner, Uuid::now_v7(), &command)
            .await
            .unwrap();
        let mail = delivery::claim(&mut tx).await.unwrap().unwrap();
        assert!(mail.html().contains("Studio"));
        delivery::finish(&mut tx, &mail, true).await.unwrap();
        let subject = account(&mut tx, email).await;
        let expected = if occupied {
            owner_membership::execute(&mut tx, owner, Uuid::now_v7(), &json!({
                "action":"create_team", "account_id":subject, "name":"Other", "handle":"othergroup"
            })).await.unwrap()["team_id"].take()
        } else {
            team.clone()
        };
        sqlx::query!(
            "INSERT INTO webauthn_credentials(id,account_id,credential_id,public_key_cose,sign_count)
             VALUES ($1,$2,$3,$3,0)", Uuid::now_v7(), subject, subject.as_bytes().as_slice()
        ).execute(&mut *tx).await.unwrap();
        accept_invitation(&mut tx, subject, email).await.unwrap();
        accept_invitation(&mut tx, subject, email).await.unwrap();
        let events: Vec<Value> = sqlx::query_scalar(
            "SELECT payload FROM owner_team_event_outbox
             WHERE team_id=$1 AND payload->>'event_type'='team.member_joined'",
        )
        .bind(serde_json::from_value::<Uuid>(team.clone()).unwrap())
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            events.len(),
            1,
            "only an accepted invitation adds a join event"
        );
        let event = &events[0]["metadata"];
        assert_eq!(event["member_id"], "macro|one@example.org");
        assert_eq!(event["teammate_ids"], json!(["macro|owner@example.org"]));
        assert_eq!(event["role"], "member");
        assert_eq!(event["join_method"]["invite_id"], accepted_invite);
        let subject = card(&mut tx, subject).await;
        assert_eq!(subject["teams"], json!([expected]));
        assert_eq!(
            subject["entitlement"]["plan_tier"],
            if occupied { "rox_pilot" } else { "business" }
        );
        let invitation = read(&mut tx, json!({"view":"invitations","search":email}))
            .await
            .unwrap();
        assert_eq!(
            invitation["items"][0]["state"],
            if occupied { "conflict" } else { "accepted" }
        );
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn key_search_returns_only_an_opaque_label_and_a_stable_account(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let id = account(&mut tx, "key@example.org").await;
    let key_id = Uuid::now_v7();
    sqlx::query!(
        r#"INSERT INTO "UserApiKey"(id,user_id,name,hash)
           VALUES ($1,'macro|key@example.org','private-key-name',digest('not-for-output','sha256'))"#,
        key_id
    ).execute(&mut *tx).await.unwrap();
    let label = format!("api-{}", &key_id.to_string()[28..]);
    let results = read(&mut tx, json!({"search":label})).await.unwrap();
    assert_eq!(results["items"][0]["account_id"], json!(id));
    assert_eq!(results["items"][0]["application_keys"][0]["label"], label);
    assert!(!results.to_string().contains("private-key-name"));
    assert!(!results.to_string().contains("key@example.org"));
    assert!(!results.to_string().contains("hash"));
    let other = account(&mut tx, "separate@example.org").await;
    sqlx::query!(r#"UPDATE "User" SET email='key2@example.org' WHERE email='key@example.org'"#)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query!(r#"UPDATE "User" SET email='key@example.org' WHERE email='separate@example.org'"#)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(matches!(
        preview(&mut tx, &invite("key@example.org")).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(card(&mut tx, other).await["application_keys"], json!([]));
}

async fn card(conn: &mut PgConnection, account_id: Uuid) -> Value {
    read(conn, json!({"account_id":account_id})).await.unwrap()["items"][0].take()
}

async fn wall_time(conn: &mut PgConnection) -> DateTime<Utc> {
    sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "instant!""#)
        .fetch_one(conn)
        .await
        .unwrap()
}

async fn effective_tier(conn: &mut PgConnection, id: Uuid, at: DateTime<Utc>) -> String {
    sqlx::query_scalar!(
        r#"SELECT plan_tier AS "plan!" FROM owner_effective_entitlement($1,$2)"#,
        id,
        at
    )
    .fetch_one(conn)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn manual_grant_is_half_open_and_revocation_restores_live_subscription(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let id = account(&mut tx, "plan@example.org").await;
    let now = sqlx::query_scalar!(r#"SELECT now() AS "now!""#)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let end = now + Duration::days(30);
    let grant = json!({"action":"assign", "account_id":id, "plan_tier":"max", "starts_at":now,"ends_at":end});
    let change = preview(&mut tx, &grant).await.unwrap();
    assert_eq!(change.before["effective"]["plan_tier"], "rox_pilot");
    sqlx::query!(r#"INSERT INTO "RolesOnUsers"("userId","roleId") VALUES ('macro|plan@example.org','sub_opus')"#)
        .execute(&mut *tx).await.unwrap();
    let change = preview(&mut tx, &grant).await.unwrap();
    assert_eq!(change.before["effective"]["plan_tier"], "premium");
    assert_eq!(change.after["effective"]["plan_tier"], "max");
    let receipt = execute(&mut tx, owner, Uuid::now_v7(), &grant)
        .await
        .unwrap();
    assert!(matches!(
        preview(&mut tx, &grant).await,
        Err(ChangeError::Conflict)
    ));
    for (at, expected) in [
        (wall_time(&mut tx).await, "max"),
        (end - Duration::microseconds(1), "max"),
        (end, "premium"),
    ] {
        assert_eq!(effective_tier(&mut tx, id, at).await, expected);
    }
    let revoke =
        json!({"action":"revoke", "account_id":id, "assignment_id":receipt["assignment_id"]});
    execute(&mut tx, owner, Uuid::now_v7(), &revoke)
        .await
        .unwrap();
    assert!(matches!(
        preview(&mut tx, &revoke).await,
        Err(ChangeError::Conflict)
    ));
    let details = card(&mut tx, id).await;
    assert_eq!(details["entitlement"]["plan_tier"], "premium");
    assert_eq!(details["entitlement"]["source"], "personal");
    let planned = json!({"action":"assign", "account_id":id, "plan_tier":"business",
                         "starts_at":end,"ends_at":end+Duration::days(7)});
    let comparison = preview(&mut tx, &planned).await.unwrap();
    assert_eq!(comparison.after["effective"]["plan_tier"], "premium");
    assert_eq!(comparison.after["during"]["plan_tier"], "business");
    execute(&mut tx, owner, Uuid::now_v7(), &planned)
        .await
        .unwrap();
    assert_eq!(
        card(&mut tx, id).await["entitlement"]["plan_tier"],
        "premium"
    );
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT plan_tier AS "tier!" FROM owner_effective_entitlement($1,$2)"#,
            id,
            end
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap(),
        "business"
    );
    assert!(details["assignments"][0]["revoked_at"].is_string());
    assert_eq!(
        sqlx::query_scalar!("SELECT plan_tier FROM accounts WHERE id=$1", id)
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
        "rox_pilot"
    );
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT "roleId" FROM "RolesOnUsers" WHERE "userId"='macro|plan@example.org'"#
        )
        .fetch_all(&mut *tx)
        .await
        .unwrap(),
        ["sub_opus"]
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn delayed_assignment_transaction_preserves_entitlement_history(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let id = account(&mut tx, "plan@example.org").await;
    let transaction_start = sqlx::query_scalar!(r#"SELECT now() AS "now!""#)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let assignment_id = Uuid::now_v7();
    let assign = json!({"action":"assign", "account_id":id, "plan_tier":"max",
        "starts_at":transaction_start, "ends_at":transaction_start+Duration::days(1)});
    let (change, prepared) = prepare(&mut tx, &assign).await.unwrap();
    assert_eq!(change.before["effective"]["plan_tier"], "rox_pilot");
    assert_eq!(change.after["effective"]["plan_tier"], "max");
    let before_grant_write = wall_time(&mut tx).await;
    prepared.apply(&mut tx, owner, assignment_id).await.unwrap();

    let active_at = wall_time(&mut tx).await;
    let revoke = json!({"action":"revoke", "account_id":id, "assignment_id":assignment_id});
    let (change, prepared) = prepare(&mut tx, &revoke).await.unwrap();
    assert_eq!(
        change.before["effective"]["assignment_id"],
        json!(assignment_id)
    );
    assert_eq!(change.after["effective"]["plan_tier"], "rox_pilot");
    let before_revoke_write = wall_time(&mut tx).await;
    prepared
        .apply(&mut tx, owner, Uuid::now_v7())
        .await
        .unwrap();

    let row = sqlx::query!(
        r#"SELECT created_at, revoked_at AS "revoked_at!" FROM owner_plan_assignments
           WHERE assignment_id=$1"#,
        assignment_id,
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(transaction_start < row.created_at && row.created_at <= before_grant_write);
    assert!(active_at < row.revoked_at && row.revoked_at <= before_revoke_write);
    for (at, expected) in [
        (transaction_start, "rox_pilot"),
        (row.created_at, "max"),
        (active_at, "max"),
        (row.revoked_at, "rox_pilot"),
    ] {
        assert_eq!(effective_tier(&mut tx, id, at).await, expected);
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn delayed_assignment_transaction_ignores_already_expired_grants(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let id = account(&mut tx, "plan@example.org").await;
    let assignment_id = Uuid::now_v7();
    let expired_at = wall_time(&mut tx).await;
    let starts_at = expired_at - Duration::days(1);
    sqlx::query!(
        "INSERT INTO owner_plan_assignments
            (assignment_id, account_id, created_by, plan_tier, starts_at, ends_at)
         VALUES ($1,$2,$3,'max',$4,$5)",
        assignment_id,
        id,
        owner,
        starts_at,
        expired_at,
    )
    .execute(&mut *tx)
    .await
    .unwrap();

    let revoke = json!({"action":"revoke", "account_id":id, "assignment_id":assignment_id});
    assert!(matches!(
        preview(&mut tx, &revoke).await,
        Err(ChangeError::Conflict)
    ));

    let mut assign = json!({"action":"assign", "account_id":id, "plan_tier":"business",
        "starts_at":starts_at, "ends_at":expired_at});
    assert!(matches!(
        preview(&mut tx, &assign).await,
        Err(ChangeError::Invalid)
    ));

    assign["ends_at"] = json!(expired_at + Duration::days(1));
    let change = preview(&mut tx, &assign).await.unwrap();
    assert_eq!(change.before["effective"]["plan_tier"], "rox_pilot");
    assert_eq!(change.after["effective"]["plan_tier"], "business");
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn manual_preview_compares_effective_rights_with_exceptions_and_denies(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let id = account(&mut tx, "plan@example.org").await;
    let now = sqlx::query_scalar!(r#"SELECT now() AS "now!""#)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    sqlx::query!(r#"INSERT INTO "RolesOnUsers"("userId","roleId") VALUES ('macro|plan@example.org','sub_opus')"#)
        .execute(&mut *tx).await.unwrap();
    let route = json!({"channel":"internal","path":"/v1/chat/completions","provider":"p",
        "actual_model":"m","price_micro_usd":0,"status":"available"});
    let policy = json!({"models":[
        {"id":"plan-access","family":"test","routes":[&route]},
        {"id":"exception","family":"test","routes":[&route]},
        {"id":"blocked","family":"test","routes":[&route]}
    ],"rules":[
        {"id":"base","level":"base","subject":"subscribed","access":"free",
            "limits":[{"period":"day","metric":"requests","value":10}]},
        {"id":"large","level":"plan","subject":"max","access":"included",
            "limits":[{"period":"day","metric":"requests","value":20}]},
        {"id":"exception","level":"account","subject":id,"model":"exception","access":"free",
            "limits":[{"period":"day","metric":"requests","value":30}]},
        {"id":"hard-deny","level":"plan","subject":"max","model":"blocked","mandatory":true,"access":"deny"}
    ]});
    sqlx::query!("INSERT INTO owner_policy_versions(version,revision,published_at,policy,command_id,actor_account_id)
        VALUES (1,1,now()-interval '2 days',$1,$2,$3)", policy, Uuid::now_v7(), owner)
        .execute(&mut *tx).await.unwrap();
    sqlx::query!("UPDATE owner_policy_head SET version=1,revision=1")
        .execute(&mut *tx)
        .await
        .unwrap();
    let grant = json!({"action":"assign", "account_id":id, "plan_tier":"max",
        "starts_at":now, "ends_at":now+Duration::days(2)});
    let change = preview(&mut tx, &grant).await.unwrap();
    fn right<'a>(point: &'a Value, model: &str) -> &'a Value {
        point["rights"]["rights"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["model"] == model)
            .unwrap()
    }
    assert_eq!(change.after["policy_version"], 1);
    assert_eq!(
        right(&change.before["effective"], "plan-access")["access"],
        "free"
    );
    assert_eq!(
        right(&change.after["effective"], "plan-access")["access"],
        "included"
    );
    assert_eq!(
        right(&change.after["during"], "exception")["limits"][0]["value"],
        30
    );
    assert_eq!(right(&change.after["during"], "blocked")["access"], "deny");
    assert_eq!(
        right(&change.after["after_end"], "plan-access")["access"],
        "free"
    );
    sqlx::query!("INSERT INTO owner_policy_versions(version,revision,published_at,policy,command_id,actor_account_id)
        SELECT 2,2,now()-interval '1 day',policy,$1,$2 FROM owner_policy_versions WHERE version=1",
        Uuid::now_v7(), owner,
    ).execute(&mut *tx).await.unwrap();
    sqlx::query!("UPDATE owner_policy_head SET version=2,revision=2")
        .execute(&mut *tx)
        .await
        .unwrap();
    let refreshed = preview(&mut tx, &grant).await.unwrap();
    assert_eq!(refreshed.after["policy_version"], 2);
    assert_eq!(
        refreshed.after["effective"]["plan_tier"],
        change.after["effective"]["plan_tier"]
    );
    assert_ne!(refreshed.after, change.after);
    let receipt = execute(&mut tx, owner, Uuid::now_v7(), &grant)
        .await
        .unwrap();
    let revoke =
        json!({"action":"revoke","account_id":id,"assignment_id":receipt["assignment_id"]});
    let change = preview(&mut tx, &revoke).await.unwrap();
    assert_eq!(
        right(&change.before["effective"], "plan-access")["access"],
        "included"
    );
    assert_eq!(
        right(&change.after["effective"], "plan-access")["access"],
        "free"
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn exact_company_evidence_and_profile_transitions_are_not_team_membership(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let id = account(&mut tx, "first@example.org").await;
    let other = account(&mut tx, "second@rox.one").await;
    let a =
        sqlx::query_scalar!(r#"INSERT INTO "Organization"(name) VALUES ('First') RETURNING id"#)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    let b =
        sqlx::query_scalar!(r#"INSERT INTO "Organization"(name) VALUES ('Second') RETURNING id"#)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    sqlx::query!(r#"INSERT INTO "OrganizationEmailMatches"(email,"organizationId") VALUES ('example.org',$1),('first@example.org',$2),('rox.one',$1)"#,a,b)
        .execute(&mut *tx).await.unwrap();
    assert_eq!(card(&mut tx, id).await["company_status"], "ambiguous");
    sqlx::query!(
        r#"UPDATE "User" SET "organizationId"=$1 WHERE email='first@example.org'"#,
        a
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    assert_eq!(card(&mut tx, id).await["company_status"], "conflict");
    let event = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO ai_usage(id,feature,user_id,model,input_tokens,output_tokens,created_at,total,count_usage)
         VALUES ($1,'chat','macro|first@example.org','test-model',11,7,clock_timestamp(),0.125,true)",
        event,
    ).execute(&mut *tx).await.unwrap();
    sqlx::query!(r#"UPDATE "User" SET "organizationId"=$1, email='renamed@other.org', name='Changed' WHERE email='first@example.org'"#,b)
        .execute(&mut *tx).await.unwrap();
    let result = read(
        &mut tx,
        json!({"search":"RENAMED@other.org","company_id":b}),
    )
    .await
    .unwrap();
    assert_eq!(result["items"][0]["account_id"], json!(id));
    assert_eq!(result["items"][0]["company_status"], "linked");
    assert_eq!(
        read(&mut tx, json!({"company_id":a})).await.unwrap()["items"],
        json!([])
    );
    let history = read(&mut tx, json!({"view":"history","account_id":id}))
        .await
        .unwrap();
    assert_eq!(history["items"][0]["company_id"], b);
    assert_eq!(history["items"][1]["company_id"], a);
    assert_eq!(
        history["items"][1]["valid_until"],
        history["items"][0]["valid_from"]
    );
    let usage = read(
        &mut tx,
        json!({"view":"usage","account_id":id,"company_id":a}),
    )
    .await
    .unwrap();
    assert_eq!(usage["items"][0]["usage_id"], json!(event));
    assert_eq!(usage["items"][0]["current_company_id"], b);
    assert_eq!(usage["items"][0]["company_id"], a);
    assert_eq!(usage["items"][0]["cost_usd"], 0.125);
    assert!(!usage.to_string().contains("example.org"));
    assert_eq!(
        read(&mut tx, json!({"view":"usage","company_id":b}))
            .await
            .unwrap()["items"],
        json!([])
    );
    assert_eq!(
        read(
            &mut tx,
            json!({"view":"usage","until":usage["items"][0]["occurred_at"]})
        )
        .await
        .unwrap()["items"],
        json!([])
    );
    let companies = read(&mut tx, json!({"view":"companies", "company_id":b}))
        .await
        .unwrap();
    assert_eq!(companies["items"][0]["members"], 1);
    let page = read(&mut tx, json!({"limit":1})).await.unwrap();
    assert_eq!(page["next_offset"], 1);
    let next = read(&mut tx, json!({"limit":1,"offset":1})).await.unwrap();
    assert_ne!(
        page["items"][0]["account_id"],
        next["items"][0]["account_id"]
    );
    assert_eq!(card(&mut tx, other).await["company_status"], "none");
    assert!(matches!(
        read(&mut tx, json!({"limit":101})).await,
        Err(ChangeError::Invalid)
    ));
}

/// Closes `person` the way the service does, on its own connection.
async fn close(db: &PgPool, person: Uuid, reason: &str) {
    use crate::service::account_lifecycle::{LastAdmin, close_account};
    use crate::service::owner_admins::sources::AdminSources;

    close_account(
        db,
        &AdminSources::default(),
        person,
        reason,
        None,
        LastAdmin::Refuse,
    )
    .await
    .unwrap();
}

/// Leaves the receipts of a cleanup whose every step succeeded.
async fn finish_cleanup(db: &PgPool, person: Uuid) {
    let finished = sqlx::query(
        "UPDATE account_erasure_receipt SET outcome='erased'
         WHERE account_id=$1 AND service LIKE 'closure\\_%'",
    )
    .bind(person)
    .execute(db)
    .await
    .unwrap();
    assert!(finished.rows_affected() > 0);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_closed_account_is_restored_once_and_only_inside_its_window(db: PgPool) {
    use crate::service::account_lifecycle::account_access;

    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let person = account(&mut tx, "closed@example.org").await;
    let restore = json!({"action":"restore_account", "account_id":person});
    let refused = |result: Result<Value, ChangeError>| {
        assert!(matches!(result, Err(ChangeError::Conflict)), "{result:?}");
    };
    refused(execute(&mut tx, owner, Uuid::now_v7(), &restore).await);
    tx.commit().await.unwrap();

    close(&db, person, "self_delete").await;
    finish_cleanup(&db, person).await;
    let mut tx = db.begin().await.unwrap();
    let change = preview(&mut tx, &restore).await.unwrap();
    assert_eq!(change.before["status"], "closed");
    assert_eq!(change.before["reason"], "self_delete");
    assert_eq!(change.after, json!({"status":"active"}));
    let receipt = execute(&mut tx, owner, Uuid::now_v7(), &restore)
        .await
        .unwrap();
    assert_eq!(receipt["account_id"], json!(person));
    assert!(receipt["restored_at"].is_string());
    refused(execute(&mut tx, owner, Uuid::now_v7(), &restore).await);
    tx.commit().await.unwrap();
    let access = account_access(&db, person).await.unwrap().unwrap();
    assert_eq!(
        (access.status.as_str(), access.access_generation),
        ("active", 2)
    );
    let actor = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT actor_account_id FROM account_lifecycle_audit
         WHERE account_id=$1 AND action='restored'",
    )
    .bind(person)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(actor, Some(owner));

    close(&db, person, "self_delete").await;
    finish_cleanup(&db, person).await;
    let mut tx = db.begin().await.unwrap();
    sqlx::query("UPDATE account_closure SET restore_deadline=now() WHERE account_id=$1")
        .bind(person)
        .execute(&mut *tx)
        .await
        .unwrap();
    refused(execute(&mut tx, owner, Uuid::now_v7(), &restore).await);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn a_restore_waits_until_the_cleanup_is_over(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let person = account(&mut tx, "person@example.org").await;
    tx.commit().await.unwrap();
    close(&db, person, "self_delete").await;

    let command_id = Uuid::now_v7();
    let restore = json!({"action":"restore_account", "account_id":person});
    let mut tx = db.begin().await.unwrap();
    let result = execute(&mut tx, owner, command_id, &restore).await;
    assert!(matches!(result, Err(ChangeError::Busy)), "{result:?}");
    tx.rollback().await.unwrap();
    finish_cleanup(&db, person).await;

    // The lock a cleanup step keeps while it deletes.
    let mut step = db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM account_closure WHERE account_id=$1 FOR SHARE")
        .bind(person)
        .execute(&mut *step)
        .await
        .unwrap();
    let mut tx = db.begin().await.unwrap();
    let result = execute(&mut tx, owner, command_id, &restore).await;
    assert!(matches!(result, Err(ChangeError::Busy)), "{result:?}");
    tx.rollback().await.unwrap();
    step.commit().await.unwrap();

    let mut tx = db.begin().await.unwrap();
    execute(&mut tx, owner, command_id, &restore).await.unwrap();
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn an_account_that_could_not_sign_in_again_is_not_restored(db: PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let never_activated = account(&mut tx, "pending@example.org").await;
    sqlx::query("UPDATE accounts SET status='pending', activated_at=NULL WHERE id=$1")
        .bind(never_activated)
        .execute(&mut *tx)
        .await
        .unwrap();
    let sign_in_deleted = account(&mut tx, "deleted@example.org").await;
    tx.commit().await.unwrap();
    for (person, reason) in [
        (never_activated, "self_delete"),
        (sign_in_deleted, "fusionauth_delete_webhook"),
    ] {
        close(&db, person, reason).await;
        let restore = json!({"action":"restore_account", "account_id":person});
        let mut tx = db.begin().await.unwrap();
        let result = execute(&mut tx, owner, Uuid::now_v7(), &restore).await;
        assert!(
            matches!(result, Err(ChangeError::Conflict)),
            "{reason}: {result:?}"
        );
        let status = sqlx::query_scalar::<_, String>("SELECT status FROM accounts WHERE id=$1")
            .bind(person)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(status, "closed");
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn an_account_whose_sign_in_is_deleted_after_closing_is_not_restored(db: PgPool) {
    use crate::service::account_lifecycle::record_sign_in_deleted;

    let mut tx = db.begin().await.unwrap();
    let owner = account(&mut tx, "owner@example.org").await;
    let person = account(&mut tx, "person@example.org").await;
    tx.commit().await.unwrap();
    assert!(!record_sign_in_deleted(&db, person).await.unwrap());
    close(&db, person, "self_delete").await;
    finish_cleanup(&db, person).await;
    assert!(record_sign_in_deleted(&db, person).await.unwrap());

    let restore = json!({"action":"restore_account", "account_id":person});
    let mut tx = db.begin().await.unwrap();
    let result = execute(&mut tx, owner, Uuid::now_v7(), &restore).await;
    assert!(matches!(result, Err(ChangeError::Conflict)), "{result:?}");
}
