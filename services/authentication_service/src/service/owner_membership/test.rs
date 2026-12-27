use super::*;
use sqlx::PgPool;

pub(in crate::service) async fn person(db: &mut PgConnection) -> (Uuid, String) {
    let account = Uuid::now_v7();
    let subject = Uuid::now_v7();
    let email = format!("{subject}@example.com");
    let profile = format!("macro|{email}");
    sqlx::query!(
        "INSERT INTO rox_user(id,username,email,stripe_customer_id,signup_confirmed)
         VALUES ($1,$2,$2,$3,true)",
        subject,
        email,
        subject.to_string()
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id,email,rox_user_id) VALUES ($1,$2,$3)"#,
        profile,
        email,
        subject
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO accounts(id,status) VALUES ($1,'active')",
        account
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO account_user_links(account_id,user_profile_id,rox_user_id,is_primary)
         VALUES ($1,$2,$3,true)",
        account,
        profile,
        subject
    )
    .execute(&mut *db)
    .await
    .unwrap();
    (account, profile)
}

async fn apply(db: &mut PgConnection, owner: Uuid, command: Value) -> Value {
    execute(db, owner, Uuid::now_v7(), &command).await.unwrap()
}

async fn create(db: &mut PgConnection, owner: Uuid, handle: &str) -> Uuid {
    let command =
        json!({"action":"create_team","account_id":owner,"handle":handle,"name":"Studio"});
    let change = preview(db, &command).await.unwrap();
    assert_eq!(change.after, preview(db, &command).await.unwrap().after);
    assert_eq!(change.target, owner);
    let receipt = apply(db, owner, command).await;
    serde_json::from_value(receipt["team_id"].clone()).unwrap()
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn owner_creation_commits_the_native_event_and_the_provisioning_record(pool: PgPool) {
    use rox_event_broker_core::Event;
    use teams_core::events::TeamTopicEvent;

    let mut tx = pool.begin().await.unwrap();
    let (owner, profile) = person(&mut tx).await;
    let team = create(&mut tx, owner, "createdevent").await;
    tx.commit().await.unwrap();

    let event: serde_json::Value =
        sqlx::query_scalar("SELECT payload FROM owner_team_event_outbox WHERE team_id = $1")
            .bind(team)
            .fetch_one(&pool)
            .await
            .unwrap();
    let event = serde_json::from_value::<Event<TeamTopicEvent>>(event).unwrap();
    let TeamTopicEvent::Created(event) = event.event else {
        panic!("expected native team.created");
    };
    assert_eq!((event.team_id, event.name.as_str()), (team, "Studio"));
    assert_eq!(event.owner.as_ref(), profile.as_str());
    assert_eq!(event.slug, "CREATEDEVENT");
    assert!(!event.paid && !event.enterprise);
    assert!(sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM domain_outbox WHERE aggregate_id=$1 AND event_type='team.created')"
    ).bind(team).fetch_one(&pool).await.unwrap());
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn archive_revokes_provisioning_a_worker_already_claimed(pool: PgPool) {
    let mut tx = pool.begin().await.unwrap();
    let (owner, _) = person(&mut tx).await;
    let team = create(&mut tx, owner, "claimedteam").await;
    sqlx::query(
        "INSERT INTO provisioning_operations
            (id, owner_kind, owner_id, resource_kind, slot, operation_id, state, lease_until)
         VALUES ($1,'team',$2,'drive_folder','claimed',$1,'processing',now())",
    )
    .bind(Uuid::now_v7())
    .bind(team)
    .execute(&mut *tx)
    .await
    .unwrap();

    let archive = json!({"action":"archive_team","team_id":team});
    execute(&mut tx, owner, Uuid::now_v7(), &archive)
        .await
        .unwrap();

    let state: String = sqlx::query_scalar(
        "SELECT state FROM provisioning_operations WHERE owner_id=$1 AND slot='claimed'",
    )
    .bind(team)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(state, "revoked");
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn archive_blocks_hosted_computers_and_capacity_reservations(pool: PgPool) {
    let mut tx = pool.begin().await.unwrap();
    let (owner, profile) = person(&mut tx).await;
    let team = create(&mut tx, owner, "computerteam").await;
    let archive = json!({"action":"archive_team","team_id":team});
    preview(&mut tx, &archive).await.unwrap();
    let host = Uuid::now_v7();
    let computer = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO hosted_runtime_host (id, name, awake_capacity_units, sold_capacity_units)
         VALUES ($1,'archive-host',3,9)",
    )
    .bind(host)
    .execute(&mut *tx)
    .await
    .unwrap();
    let reserve = || {
        sqlx::query(
        "INSERT INTO computer_reservation
            (id, team_id, host_id, vcpus, memory_gib, disk_gib, catalog_entry, comp_reason,
             name, purchase_key, created_by, extra_items, expires_at)
         VALUES ($1,$2,$3,1,1,1,'small','test','Studio computer',$4,$5,'[]',now()+interval '1 hour')",
    )
    .bind(computer)
    .bind(team)
    .bind(host)
    .bind(computer.to_string())
    .bind(&profile)
    };
    reserve().execute(&mut *tx).await.unwrap();
    assert!(matches!(
        preview(&mut tx, &archive).await,
        Err(ChangeError::Conflict)
    ));
    sqlx::query("DELETE FROM computer_reservation WHERE id=$1")
        .bind(computer)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO hosted_runtime
            (id, team_id, host_id, vcpus, memory_gib, disk_gib, catalog_entry, comp_reason,
             name, purchase_key, created_by, state)
         VALUES ($1,$2,$3,1,1,1,'small','test','Studio computer',$4,$5,'{\"phase\":{\"phase\":\"running\"}}')",
    )
    .bind(computer).bind(team).bind(host).bind(computer.to_string()).bind(&profile)
    .execute(&mut *tx).await.unwrap();
    assert!(matches!(
        execute(&mut tx, owner, Uuid::now_v7(), &archive).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(
        read(&mut tx, json!({"team_id":team})).await.unwrap()["archived"],
        false
    );
    sqlx::query("DELETE FROM hosted_runtime WHERE id=$1")
        .bind(computer)
        .execute(&mut *tx)
        .await
        .unwrap();
    apply(&mut tx, owner, archive).await;
    tx.commit().await.unwrap();
    let err = reserve().execute(&pool).await.unwrap_err();
    assert_eq!(
        err.as_database_error().unwrap().constraint(),
        Some("active_team_for_computer")
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn ownership_is_explicit_and_archive_frees_members_without_reviving_old_access(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (member, profile) = person(&mut db).await;
    let team = create(&mut db, owner, "studio-one").await;
    let rename = json!({"action":"rename_team","team_id":team,"name":"New studio"});
    let original = preview(&mut db, &rename).await.unwrap();
    let add = json!({"action":"add_member","team_id":team,"account_id":member,"role":"member"});
    apply(&mut db, owner, add.clone()).await;
    assert_ne!(
        original.before,
        preview(&mut db, &rename).await.unwrap().before
    );
    apply(&mut db, owner, rename).await;
    assert!(matches!(
        preview(&mut db, &add).await,
        Err(ChangeError::Conflict)
    ));
    for invalid in [
        json!({"action":"remove_member","team_id":team,"account_id":owner}),
        json!({"action":"set_role","team_id":team,"account_id":owner,"role":"member"}),
        json!({"action":"set_role","team_id":team,"account_id":member,"role":"owner"}),
        json!({"action":"archive_team","team_id":team,"force":true}),
        json!({"action":"rename_team","team_id":team,"name":"  "}),
    ] {
        assert!(
            execute(&mut db, owner, Uuid::now_v7(), &invalid)
                .await
                .is_err()
        );
    }
    apply(
        &mut db,
        owner,
        json!({"action":"set_role","team_id":team,"account_id":member,"role":"admin"}),
    )
    .await;
    apply(
        &mut db,
        owner,
        json!({"action":"transfer_ownership","team_id":team,"account_id":member}),
    )
    .await;
    let details = read(&mut db, json!({"team_id":team})).await.unwrap();
    assert_eq!(details["owner_account_id"], json!(member));
    assert_eq!(details["name"], "New studio");
    // Every listed member comes with a name, so the page need not show an id.
    for id in [owner, member] {
        assert!(details["people"].get(id.to_string()).is_some());
    }
    assert!(!details.to_string().contains("@example.com"));
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT user_id FROM team_user WHERE team_id=$1 AND team_role='owner'",
            team
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        profile
    );
    assert!(
        execute(
            &mut db,
            owner,
            Uuid::now_v7(),
            &json!({"action":"remove_member","team_id":team,"account_id":member})
        )
        .await
        .is_err()
    );
    apply(
        &mut db,
        owner,
        json!({"action":"archive_team","team_id":team}),
    )
    .await;
    let archived = read(&mut db, json!({"team_id":team})).await.unwrap();
    assert_eq!(archived["archived"], true);
    assert!(archived["owner_account_id"].is_null());
    assert_eq!(archived["members"], json!([]));
    assert_eq!(archived["drive"]["writable"], false);
    assert!(validate_invited_team(&mut db, team).await.is_err());
    assert!(preview(&mut db, &add).await.is_err());
    let second = create(&mut db, member, "studio-two").await;
    assert_ne!(team, second);
    assert_eq!(
        read(&mut db, json!({"account_id":member,"limit":1}))
            .await
            .unwrap()["teams"][0]["team_id"],
        json!(second)
    );
    for (search, found) in [
        ("NEW stud", vec![team]),
        (second.to_string().as_str(), vec![second]),
        ("no such team", vec![]),
    ] {
        let page = read(&mut db, json!({"search":search})).await.unwrap();
        let ids: Vec<_> = page["teams"]
            .as_array()
            .unwrap()
            .iter()
            .map(|team| team["team_id"].clone())
            .collect();
        assert_eq!(json!(ids), json!(found), "search {search}");
    }
    assert!(
        read(&mut db, json!({"team_id":team,"search":"new"}))
            .await
            .is_err()
    );
    assert!(read(&mut db, json!({"limit":0})).await.is_err());
    assert!(
        read(&mut db, json!({"include_secrets":true}))
            .await
            .is_err()
    );
    db.commit().await.unwrap();
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn invites_are_private_unique_and_application_approval_never_steals_a_member(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (other, _) = person(&mut db).await;
    let (applicant, _) = person(&mut db).await;
    let first = create(&mut db, owner, "companyone").await;
    let second = create(&mut db, other, "companytwo").await;
    let invite = json!({"action":"invite","team_id":first,"email":"Alice@Example.com"});
    let change = preview(&mut db, &invite).await.unwrap();
    assert!(!json!(change).to_string().contains('@'));
    let receipt = apply(&mut db, owner, invite).await;
    assert!(!receipt.to_string().contains('@'));
    let repeated = apply(
        &mut db,
        owner,
        json!({"action":"invite","team_id":first,"email":"alice@example.com"}),
    )
    .await;
    assert_eq!(receipt["invite_id"], repeated["invite_id"]);
    let cancel = json!({"action":"cancel_invite","team_id":first,"invite_id":receipt["invite_id"]});
    let mut wrong_team = cancel.clone();
    wrong_team["team_id"] = json!(second);
    assert!(preview(&mut db, &wrong_team).await.is_err());
    apply(&mut db, owner, cancel).await;
    assert_eq!(
        sqlx::query_scalar!("SELECT count(*) FROM team_invite WHERE team_id=$1", first)
            .fetch_one(&mut *db)
            .await
            .unwrap(),
        Some(0)
    );
    let application = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team_join_applications(id,team_id,account_id) VALUES ($1,$2,$3)",
        application,
        second,
        applicant
    )
    .execute(&mut *db)
    .await
    .unwrap();
    assert!(
        add_invited_member(&mut db, first, applicant)
            .await
            .unwrap()
            .is_some()
    );
    let approve = json!({"action":"review_application","team_id":second,"application_id":application,"approve":true});
    assert!(matches!(
        preview(&mut db, &approve).await,
        Err(ChangeError::Conflict)
    ));
    assert!(matches!(
        add_invited_member(&mut db, second, applicant).await,
        Err(ChangeError::Conflict)
    ));
    apply(
        &mut db,
        owner,
        json!({"action":"remove_member","team_id":first,"account_id":applicant}),
    )
    .await;
    apply(&mut db, owner, approve.clone()).await;
    assert!(preview(&mut db, &approve).await.is_err());
    let rows = sqlx::query!(
        "SELECT team_id,valid_from,valid_until,version FROM owner_team_membership_history WHERE account_id=$1 ORDER BY version", applicant
    ).fetch_all(&mut *db).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].team_id, rows[1].team_id), (first, second));
    assert!(rows[0].valid_until.unwrap() <= rows[1].valid_from && rows[1].valid_until.is_none());
    let events = sqlx::query_scalar!(
        "SELECT payload FROM domain_outbox WHERE aggregate_id=$1 AND event_type='team.membership.changed' ORDER BY (payload->>'version')::bigint", applicant
    ).fetch_all(&mut *db).await.unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0]["version"], rows[0].version);
    assert!(events[1]["role"].is_null());
    assert_eq!(events[2]["version"], rows[1].version);
    assert!(!json!(events).to_string().contains('@'));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn team_invitation_outbox_retries_and_never_sends_after_cancellation_or_archive(
    pool: PgPool,
) {
    let mut db = pool.begin().await.unwrap();
    let (owner, sender) = person(&mut db).await;
    let team = create(&mut db, owner, "mailteam").await;
    let invitation = |email| json!({"action":"invite","team_id":team,"email":email});
    let first = invitation("first@example.com");
    let receipt = apply(&mut db, owner, first.clone()).await;
    let id: Uuid = serde_json::from_value(receipt["invite_id"].clone()).unwrap();
    assert_eq!(apply(&mut db, owner, first).await["invite_id"], json!(id));
    let cancelled: Uuid = serde_json::from_value(
        apply(&mut db, owner, invitation("cancel@example.com")).await["invite_id"].clone(),
    )
    .unwrap();
    let archived: Uuid = serde_json::from_value(
        apply(&mut db, owner, invitation("archived@example.com")).await["invite_id"].clone(),
    )
    .unwrap();
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM domain_outbox WHERE event_type=$1 AND aggregate_id=$2",
            TEAM_INVITE_NOTIFICATION,
            team
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        Some(3)
    );
    apply(
        &mut db,
        owner,
        json!({"action":"cancel_invite","team_id":team,"invite_id":cancelled}),
    )
    .await;
    db.commit().await.unwrap();

    publish_invitation(&pool, id, async |mail| {
        assert_eq!(mail.invited_by, sender);
        assert_eq!(mail.email, "first@example.com");
        assert_eq!(mail.team_id, team);
        false
    })
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar!(
            r#"SELECT (published_at IS NULL AND available_at>now()) AS "waiting!"
           FROM domain_outbox WHERE id=$1"#,
            id
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    );
    sqlx::query!(
        "UPDATE domain_outbox SET available_at=now() WHERE id=$1",
        id
    )
    .execute(&pool)
    .await
    .unwrap();
    publish_invitation(&pool, id, async |mail| {
        assert_eq!(mail.email, "first@example.com");
        true
    })
    .await
    .unwrap();
    for skip in [id, cancelled] {
        publish_invitation(&pool, skip, async |_| panic!("already sent or cancelled"))
            .await
            .unwrap();
    }

    let mut db = pool.begin().await.unwrap();
    apply(
        &mut db,
        owner,
        json!({"action":"archive_team","team_id":team}),
    )
    .await;
    db.commit().await.unwrap();
    publish_invitation(&pool, archived, async |_| panic!("team archived"))
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM domain_outbox WHERE event_type=$1
            AND aggregate_id=$2 AND published_at IS NULL",
            TEAM_INVITE_NOTIFICATION,
            team
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        Some(0)
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn departure_releases_capacity_reveals_orphans_and_keeps_usage_with_old_team(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, admin) = person(&mut db).await;
    let (member, profile) = person(&mut db).await;
    let (_, agent) = person(&mut db).await;
    let team = create(&mut db, owner, "projects").await;
    let channel = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO comms_channels(id, name, channel_type, owner_id, team_id, auto_join_team)
         VALUES ($1,'General','team',$2,$3,true)",
        channel,
        admin,
        team
    )
    .execute(&mut *db)
    .await
    .unwrap();
    assert!(
        add_invited_member(&mut db, team, member)
            .await
            .unwrap()
            .is_some()
    );
    let team_doc = Uuid::now_v7();
    let own_doc = Uuid::now_v7();
    sqlx::query!(
        r#"INSERT INTO entity_access(entity_id,entity_type,source_id,source_type,access_level)
           VALUES ($1,'document',$2::text,'team','view'),
                  ($3,'document',$4,'user','owner')"#,
        team_doc,
        team.to_string(),
        own_doc,
        profile
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO storage_accounts(owner_kind, owner_id, quota_bytes) VALUES ('account',$1,500)",
        member
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!("INSERT INTO team_storage_contributions(account_id,team_id,consented_cap_bytes,allocated_bytes) VALUES ($1,$2,500,150)", member, team)
        .execute(&mut *db).await.unwrap();
    sqlx::query!("UPDATE storage_accounts SET used_bytes=quota_bytes+100,reserved_bytes=50 WHERE owner_kind='team' AND owner_id=$1", team)
        .execute(&mut *db).await.unwrap();
    sqlx::query!(
        "INSERT INTO ai_usage(id,feature,user_id,model,input_tokens,output_tokens,created_at,count_usage)
         VALUES (gen_random_uuid(),'chat',$1,'model',11,4,clock_timestamp(),true)", profile
    ).execute(&mut *db).await.unwrap();
    sqlx::query!(r#"UPDATE "User" SET "isAgent"=true WHERE id=$1"#, agent)
        .execute(&mut *db)
        .await
        .unwrap();
    sqlx::query!("INSERT INTO team_user(user_id, team_id, team_role, seat_included) VALUES ($1,$2,'member',true)", agent, team)
        .execute(&mut *db).await.unwrap();
    sqlx::query!("INSERT INTO team_agents(user_id, team_id, created_by, persona_seed) VALUES ($1,$2,$3,'{}')", agent, team, profile)
        .execute(&mut *db).await.unwrap();
    sqlx::query!("INSERT INTO agent_repos(agent_user_id, team_id, token_hash) VALUES ($1,$2,'never-display')", agent, team)
        .execute(&mut *db).await.unwrap();
    sqlx::query!(
        "INSERT INTO agent_job_index(agent_user_id, job_id, blob_sha, commit_sha, label, status, queued_at, updated_at)
         VALUES ($1,'task','a','b','private title','paused',now(),now())", agent
    ).execute(&mut *db).await.unwrap();
    let before = read(&mut db, json!({"team_id":team})).await.unwrap();
    assert_eq!(before["orphaned_jobs"], json!([]));
    assert_eq!(before["drive"]["available_bytes"], 350);
    assert_eq!(before["channels"][0]["channel_id"], json!(channel));
    assert_eq!(before["agents"][0]["creator_account_id"], json!(member));
    let remove = json!({"action":"remove_member","team_id":team,"account_id":member});
    let effect = preview(&mut db, &remove).await.unwrap();
    assert_eq!(effect.after["orphaned_jobs"], 1);
    assert_eq!(effect.after["deficit_bytes"], 150);
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT allocated_bytes FROM team_storage_contributions WHERE account_id=$1",
            member
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        150
    );
    apply(&mut db, owner, remove).await;
    let next = create(&mut db, member, "projects2").await;
    let after = read(&mut db, json!({"team_id":team})).await.unwrap();
    assert_eq!(after["usage"]["input_tokens"], 11);
    assert_eq!(
        read(&mut db, json!({"team_id":next})).await.unwrap()["usage"]["input_tokens"],
        0
    );
    assert_eq!(after["drive"]["deficit_bytes"], 150);
    assert_eq!(after["drive"]["writable"], false);
    assert_eq!(after["orphaned_jobs"][0]["job_id"], "task");
    for secret in ["@example.com", "private title", "never-display"] {
        assert!(!after.to_string().contains(secret));
    }
    assert!(
        sqlx::query_scalar!(
            "SELECT left_at FROM comms_channel_participants WHERE channel_id=$1 AND user_id=$2",
            channel,
            profile
        )
        .fetch_one(&mut *db)
        .await
        .unwrap()
        .is_some()
    );
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM team_user WHERE team_id=$1 AND user_id=$2",
            team,
            profile
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        Some(0)
    );
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT source_id FROM entity_access WHERE entity_id=$1",
            own_doc
        )
        .fetch_all(&mut *db)
        .await
        .unwrap(),
        vec![profile.clone()]
    );
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT source_id FROM entity_access WHERE entity_id=$1",
            team_doc
        )
        .fetch_all(&mut *db)
        .await
        .unwrap(),
        vec![team.to_string()]
    );
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM team_storage_contributions WHERE account_id=$1",
            member
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        Some(0)
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn external_membership_is_visible_but_inactive_accounts_cannot_receive_access(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (candidate, profile) = person(&mut db).await;
    let team = create(&mut db, owner, "workgroup").await;
    sqlx::query!(
        "UPDATE accounts SET status='pending' WHERE id=$1",
        candidate
    )
    .execute(&mut *db)
    .await
    .unwrap();
    assert!(add_invited_member(&mut db, team, candidate).await.is_err());
    sqlx::query!("UPDATE accounts SET status='active' WHERE id=$1", candidate)
        .execute(&mut *db)
        .await
        .unwrap();
    sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'member')",
        profile,
        team
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let duplicate =
        json!({"action":"create_team","account_id":candidate,"handle":"newgroup","name":"Example"});
    assert!(matches!(
        preview(&mut db, &duplicate).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(sqlx::query_scalar!("SELECT team_id FROM owner_team_membership_history WHERE account_id=$1 AND valid_until IS NULL",candidate)
        .fetch_one(&mut *db).await.unwrap(),team);
    sqlx::query!(
        "DELETE FROM team_user WHERE team_id=$1 AND user_id=$2",
        team,
        profile
    )
    .execute(&mut *db)
    .await
    .unwrap();
    assert!(
        sqlx::query_scalar!(
            "SELECT valid_until FROM owner_team_membership_history WHERE account_id=$1",
            candidate
        )
        .fetch_one(&mut *db)
        .await
        .unwrap()
        .is_some()
    );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn concurrent_admission_and_secondary_profile_cannot_replace_membership(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (other, _) = person(&mut db).await;
    let (candidate, _) = person(&mut db).await;
    let (alias, alias_profile) = person(&mut db).await;
    let first = create(&mut db, owner, "firstteam").await;
    let second = create(&mut db, other, "secondteam").await;
    sqlx::query!(
        "UPDATE account_user_links SET account_id=$1,is_primary=false WHERE account_id=$2",
        candidate,
        alias
    )
    .execute(&mut *db)
    .await
    .unwrap();
    db.commit().await.unwrap();

    let admit = |team: Uuid| {
        let pool = pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            add_invited_member(&mut tx, team, candidate)
                .await
                .map_err(preview_lock_error)?
                .ok_or(ChangeError::Conflict)?;
            tx.commit().await?;
            Ok::<Uuid, ChangeError>(team)
        }
    };
    let (left, right) = tokio::join!(admit(first), admit(second));
    let (winner, loser) = match (left, right) {
        (Ok(team), Err(ChangeError::Conflict)) => (team, second),
        (Err(ChangeError::Conflict), Ok(team)) => (team, first),
        results => panic!("expected one successful admission and one conflict: {results:?}"),
    };
    let attempted = sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'member')",
        alias_profile,
        loser
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(attempted.as_database_error().unwrap().is_unique_violation());
    assert_eq!(sqlx::query_scalar!(
        "SELECT team_id FROM owner_team_membership_history WHERE account_id=$1 AND valid_until IS NULL",candidate
    ).fetch_all(&pool).await.unwrap(),[winner]);
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn legacy_moves_close_the_old_seat_without_writing_the_locked_source_team(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (other, _) = person(&mut db).await;
    let (member, profile) = person(&mut db).await;
    let first = create(&mut db, owner, "source-team").await;
    let second = create(&mut db, other, "target-team").await;
    assert!(
        add_invited_member(&mut db, first, member)
            .await
            .unwrap()
            .is_some()
    );
    let rename = json!({"action":"rename_team","team_id":first,"name":"After move"});
    let before = preview(&mut db, &rename).await.unwrap();
    db.commit().await.unwrap();

    let mut held = pool.begin().await.unwrap();
    sqlx::query!("SELECT id FROM team WHERE id=$1 FOR UPDATE", first)
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let mut writer = pool.begin().await.unwrap();
    sqlx::query!("SET LOCAL lock_timeout = '1s'")
        .execute(&mut *writer)
        .await
        .unwrap();
    sqlx::query!(
        "UPDATE team_user SET team_id=$1 WHERE user_id=$2",
        second,
        profile
    )
    .execute(&mut *writer)
    .await
    .unwrap();
    writer.commit().await.unwrap();
    assert_ne!(
        before.before,
        preview(&mut held, &rename).await.unwrap().before
    );
    held.commit().await.unwrap();

    sqlx::query!(
         "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'admin')
          ON CONFLICT (user_id) DO UPDATE SET team_id=EXCLUDED.team_id,team_role=EXCLUDED.team_role",
         profile,
         first
     )
     .execute(&pool)
     .await
     .unwrap();
    let rows = sqlx::query!(
        "SELECT team_id,role,valid_from,valid_until,version,ended_version
          FROM owner_team_membership_history WHERE account_id=$1 ORDER BY version",
        member
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (rows[0].team_id, rows[1].team_id, rows[2].team_id),
        (first, second, first)
    );
    assert_eq!(rows[2].role, "admin");
    assert!(rows[2].valid_until.is_none());
    let events = sqlx::query_scalar!(
         "SELECT payload FROM domain_outbox WHERE aggregate_id=$1 AND event_type='team.membership.changed' ORDER BY (payload->>'version')::bigint",
         member
     )
     .fetch_all(&pool)
     .await
     .unwrap();
    assert_eq!(events.len(), 5);
    for i in 0..2 {
        let ended = rows[i].ended_version.unwrap();
        assert!(rows[i].valid_until.unwrap() <= rows[i + 1].valid_from);
        assert!(rows[i].version < ended && ended < rows[i + 1].version);
        assert_eq!(events[2 * i + 1]["team_id"], json!(rows[i].team_id));
        assert_eq!(events[2 * i + 1]["version"], ended);
        assert!(events[2 * i + 1]["role"].is_null());
        assert_eq!(events[2 * i + 2]["version"], rows[i + 1].version);
    }
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn unfinished_admission_cannot_be_promoted_or_removed_while_live(pool: PgPool) {
    let mut setup = pool.begin().await.unwrap();
    let (owner, _) = person(&mut setup).await;
    let (member, profile) = person(&mut setup).await;
    let team = create(&mut setup, owner, "unfinished").await;
    let admission_id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team_user(team_id,user_id,team_role,admission_id)
            VALUES ($1,$2,'member',$3)",
        team,
        profile,
        admission_id
    )
    .execute(&mut *setup)
    .await
    .unwrap();
    setup.commit().await.unwrap();

    let promotion = json!({"action":"transfer_ownership","team_id":team,"account_id":member});
    let removal = json!({"action":"remove_member","team_id":team,"account_id":member});
    let mut admission = pool.acquire().await.unwrap();
    admission.close_on_drop();
    sqlx::query!(
        "SELECT pg_advisory_lock(hashtextextended('member-admission:' || $1, 0))",
        profile
    )
    .execute(&mut *admission)
    .await
    .unwrap();
    let mut command = pool.begin().await.unwrap();
    for input in [&promotion, &removal] {
        assert!(matches!(
            preview(&mut command, input).await,
            Err(ChangeError::Conflict)
        ));
    }
    command.rollback().await.unwrap();
    admission.close().await.unwrap();
    let mut command = pool.begin().await.unwrap();
    assert!(matches!(
        preview(&mut command, &promotion).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(
        preview(&mut command, &removal).await.unwrap().before["admission_pending"],
        true
    );
    apply(&mut command, owner, removal).await;
    assert!(matches!(
        preview(&mut command, &promotion).await,
        Err(ChangeError::Missing)
    ));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn concurrent_transfer_blocks_removal_and_role_changes_of_the_new_owner(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, _) = person(&mut db).await;
    let (member, profile) = person(&mut db).await;
    let team = create(&mut db, owner, "transition").await;
    assert!(
        add_invited_member(&mut db, team, member)
            .await
            .unwrap()
            .is_some()
    );
    db.commit().await.unwrap();
    let mut transfer = pool.begin().await.unwrap();
    apply(
        &mut transfer,
        owner,
        json!({"action":"transfer_ownership","team_id":team,"account_id":member}),
    )
    .await;
    let mut removal = pool.begin().await.unwrap();
    let mut demotion = pool.begin().await.unwrap();
    let remove = json!({"action":"remove_member","team_id":team,"account_id":member});
    let demote = json!({"action":"set_role","team_id":team,"account_id":member,"role":"admin"});
    let (removed, demoted, promoted) = tokio::join!(
        async {
            let result = execute(&mut removal, owner, Uuid::now_v7(), &remove).await;
            removal.commit().await.unwrap();
            result
        },
        async {
            let result = execute(&mut demotion, owner, Uuid::now_v7(), &demote).await;
            demotion.commit().await.unwrap();
            result
        },
        transfer.commit()
    );
    promoted.unwrap();
    assert!(matches!(removed, Err(ChangeError::Conflict)));
    assert!(matches!(demoted, Err(ChangeError::Conflict)));
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT m.user_id FROM team_user m JOIN team t ON t.id=m.team_id
              WHERE t.id=$1 AND m.user_id=t.owner_id AND m.team_role='owner'",
            team
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        profile
    );

    // Maintenance can delete a seat independently, but the stale owner_id must
    // not turn into a management grant or select a replacement implicitly.
    sqlx::query!(
        "DELETE FROM team_user WHERE team_id=$1 AND user_id=$2",
        team,
        profile
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut db = pool.begin().await.unwrap();
    assert!(matches!(
        validate_invited_team(&mut db, team).await,
        Err(ChangeError::Conflict)
    ));
    let state = read(&mut db, json!({"team_id":team})).await.unwrap();
    assert!(state["owner_account_id"].is_null());
    assert_eq!(state["owner_conflict"], true);
}

#[sqlx::test(migrations = false)]
async fn migration_reports_ambiguous_seats_until_the_previous_membership_is_ended(pool: PgPool) {
    use rox_db_migrator::ROX_DB_MIGRATIONS;
    use sqlx::migrate::Migrator;
    use std::borrow::Cow;

    // SQLx test databases may inherit the latest schema from template1.
    sqlx::raw_sql("DROP SCHEMA public CASCADE; CREATE SCHEMA public;")
        .execute(&pool)
        .await
        .unwrap();
    Migrator {
        migrations: Cow::Owned(
            ROX_DB_MIGRATIONS
                .iter()
                .filter(|migration| migration.version < 20261215041100)
                .cloned()
                .collect(),
        ),
        ..Migrator::DEFAULT
    }
    .run(&pool)
    .await
    .unwrap();
    let mut db = pool.begin().await.unwrap();
    let (member, primary) = person(&mut db).await;
    let (alias, secondary) = person(&mut db).await;
    sqlx::query!(
        "UPDATE account_user_links SET account_id=$1,is_primary=false WHERE account_id=$2",
        member,
        alias
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let first = Uuid::now_v7();
    let second = Uuid::now_v7();
    for (team, user) in [(first, &primary), (second, &secondary)] {
        let (_, owner) = person(&mut db).await;
        sqlx::query!(
            "INSERT INTO team(id,name,owner_id,slug) VALUES ($1,'Studio',$2,'STUDIO')",
            team,
            owner
        )
        .execute(&mut *db)
        .await
        .unwrap();
        sqlx::query!(
             "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$3,'owner'),($2,$3,'member')",
             owner,
             user,
             team
         )
         .execute(&mut *db)
         .await
         .unwrap();
    }
    db.commit().await.unwrap();
    ROX_DB_MIGRATIONS.run(&pool).await.unwrap();
    let mut db = pool.begin().await.unwrap();
    let transfer = json!({"action":"transfer_ownership","team_id":first,"account_id":member});
    let teams = read(&mut db, json!({"account_id":member})).await.unwrap();
    let teams = teams["teams"].as_array().unwrap();
    assert_eq!(teams.len(), 2);
    assert!(teams.iter().all(|t| t["membership_conflict"] == true));
    assert!(matches!(
        preview(&mut db, &transfer).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM owner_team_membership_history WHERE account_id=$1",
            member
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        Some(0)
    );
    let subject = sqlx::query_scalar!(
        "SELECT rox_user_id FROM account_user_links WHERE user_profile_id=$1",
        secondary
    )
    .fetch_one(&mut *db)
    .await
    .unwrap();
    let remove = json!({"action":"remove_member","team_id":second,"account_id":member});
    assert!(matches!(
        preview(&mut db, &remove).await,
        Err(ChangeError::Conflict)
    ));
    let mut remove = remove;
    remove["subject"] = json!(subject);
    let impact = preview(&mut db, &remove).await.unwrap();
    assert_eq!(impact.before["subject"], json!(subject));
    assert_eq!(impact.before["affected_members"], 1);
    apply(&mut db, member, remove).await;
    assert_eq!(
        preview(&mut db, &transfer).await.unwrap().after["owner_account_id"],
        json!(member)
    );
    assert_eq!(
         sqlx::query_scalar!(
             "SELECT team_id FROM owner_team_membership_history WHERE account_id=$1 AND valid_until IS NULL",
             member
         )
         .fetch_all(&mut *db)
         .await
         .unwrap(),
         [first]
     );
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn uncoordinated_billing_blocks_every_seat_change(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, owner_profile) = person(&mut db).await;
    let (member, _) = person(&mut db).await;
    let (applicant, _) = person(&mut db).await;
    let team = create(&mut db, owner, "billable").await;
    let application = Uuid::now_v7();
    let add = json!({"action":"add_member","team_id":team,"account_id":member,"role":"member"});
    apply(&mut db, owner, add).await;
    sqlx::query!(
        "INSERT INTO team_join_applications(id,team_id,account_id) VALUES ($1,$2,$3)",
        application,
        team,
        applicant
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let commands = [
        json!({"action":"review_application","team_id":team,"application_id":application,"approve":true}),
        json!({"action":"add_member","team_id":team,"account_id":applicant,"role":"member"}),
        json!({"action":"remove_member","team_id":team,"account_id":member}),
        json!({"action":"archive_team","team_id":team}),
        json!({"action":"transfer_ownership","team_id":team,"account_id":member}),
    ];
    // A lapsed bound team and an unbound team with a legacy Stripe customer
    // both require a billing decision this path cannot make.
    for subscription in [Some("sub_test"), None] {
        sqlx::query!(
            "UPDATE team SET subscription_id=$2 WHERE id=$1",
            team,
            subscription
        )
        .execute(&mut *db)
        .await
        .unwrap();
        if subscription.is_none() {
            sqlx::query!(
                r#"UPDATE "User" SET "stripeCustomerId"='cus_test' WHERE id=$1"#,
                owner_profile
            )
            .execute(&mut *db)
            .await
            .unwrap();
        }
        for command in &commands {
            assert!(matches!(
                preview(&mut db, command).await,
                Err(ChangeError::Conflict)
            ));
            assert!(matches!(
                execute(&mut db, owner, Uuid::now_v7(), command).await,
                Err(ChangeError::Conflict)
            ));
        }
        assert!(matches!(
            add_invited_member(&mut db, team, applicant).await,
            Err(ChangeError::Conflict)
        ));
    }
    assert_eq!(
        sqlx::query_scalar!("SELECT seat_count FROM team WHERE id=$1", team)
            .fetch_one(&mut *db)
            .await
            .unwrap(),
        2
    );
    let reject = json!({"action":"review_application","team_id":team,"application_id":application,"approve":false});
    apply(&mut db, owner, reject).await;
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn archive_closes_an_application_and_blocks_stale_writers(pool: PgPool) {
    let mut db = pool.begin().await.unwrap();
    let (owner, owner_profile) = person(&mut db).await;
    let (applicant, profile) = person(&mut db).await;
    let (_, agent) = person(&mut db).await;
    let team = create(&mut db, owner, "workdrive").await;
    let application = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team_join_applications(id,team_id,account_id) VALUES ($1,$2,$3)",
        application,
        team,
        applicant
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let reject = json!({"action":"review_application","team_id":team,"application_id":application,"approve":false});
    apply(&mut db, owner, reject).await;
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT status FROM team_join_applications WHERE id=$1",
            application
        )
        .fetch_one(&mut *db)
        .await
        .unwrap(),
        "rejected"
    );
    sqlx::query!("INSERT INTO team_join_applications(id,team_id,account_id) VALUES (gen_random_uuid(),$1,$2)", team, applicant)
        .execute(&mut *db).await.unwrap();
    let invite = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO owner_invitations(invitation_id,command_id,created_by,email,display_name,
             team_id,plan_tier,ends_at,delivery_id)
         VALUES ($1,$1,$2,'pending@example.com','Pending',$3,'premium',now()+interval '1 day',$1)",
        invite,
        owner,
        team
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let bot = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO bots(id,kind,team_id,name,handle) VALUES ($1,'owned',$2,'Bot',$3)",
        bot,
        team,
        bot.to_string()
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO bot_tokens(id,bot_id,token_hash,token_prefix) VALUES ($1,$1,decode('deadbeef','hex'),'test')",
        bot
    ).execute(&mut *db).await.unwrap();
    sqlx::query!(r#"UPDATE "User" SET "isAgent"=true WHERE id=$1"#, agent)
        .execute(&mut *db)
        .await
        .unwrap();
    sqlx::query!("INSERT INTO team_user(user_id,team_id,team_role,seat_included) VALUES ($1,$2,'member',true)", agent, team)
        .execute(&mut *db).await.unwrap();
    sqlx::query!(
        "INSERT INTO team_agents(user_id,team_id,created_by,persona_seed) VALUES ($1,$2,$3,'{}')",
        agent,
        team,
        owner_profile
    )
    .execute(&mut *db)
    .await
    .unwrap();
    let repo_hash = "1".repeat(64);
    sqlx::query!(
        "INSERT INTO agent_repos(agent_user_id,team_id,token_hash) VALUES ($1,$2,$3)",
        agent,
        team,
        repo_hash
    )
    .execute(&mut *db)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "UserApiKey"(id,name,user_id,hash)
        VALUES (gen_random_uuid(),'teammate',$1,sha256('fixture'::bytea))"#,
        agent
    )
    .execute(&mut *db)
    .await
    .unwrap();
    db.commit().await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let archive = json!({"action":"archive_team","team_id":team});
    let impact = preview(&mut tx, &archive).await.unwrap();
    assert_eq!(impact.before["pending_owner_invites"], 1);
    assert_eq!(impact.before["active_bots"], 1);
    assert_eq!(impact.before["agent_repositories"], 1);
    apply(&mut tx, owner, archive).await;
    tx.commit().await.unwrap();
    let closed = sqlx::query!(
        "SELECT state,resolved_at FROM owner_invitations WHERE invitation_id=$1",
        invite
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(closed.state, "cancelled");
    assert!(closed.resolved_at.is_some());
    assert!(
        sqlx::query_scalar!(
            r#"SELECT b.deleted_at IS NOT NULL AND bt.revoked_at IS NOT NULL AS "disabled!"
           FROM bots b JOIN bot_tokens bt ON bt.bot_id=b.id WHERE b.id=$1"#,
            bot
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    );
    let stale_bot = sqlx::query!(
        "INSERT INTO bots(id,kind,team_id,name,handle) VALUES ($1,'owned',$2,'Bot',$3)",
        Uuid::now_v7(),
        team,
        "late-bot"
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(stale_bot.as_database_error().unwrap().is_check_violation());
    assert_ne!(
        sqlx::query_scalar!(
            "SELECT token_hash FROM agent_repos WHERE agent_user_id=$1",
            agent
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        repo_hash
    );
    let stale_agent_key = sqlx::query!(
        r#"INSERT INTO "UserApiKey"(id,name,user_id,hash)
        VALUES (gen_random_uuid(),'late',$1,sha256('fixture'::bytea))"#,
        agent
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(
        stale_agent_key
            .as_database_error()
            .unwrap()
            .is_check_violation()
    );
    assert_eq!(
        sqlx::query_scalar!(
            r#"SELECT count(*) FROM "UserApiKey" WHERE user_id=$1"#,
            agent
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        Some(0)
    );
    let stale = sqlx::query!(
        "INSERT INTO team_user(user_id,team_id,team_role) VALUES ($1,$2,'member')",
        profile,
        team
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(stale.as_database_error().unwrap().is_check_violation());
    let upload = sqlx::query!("UPDATE storage_accounts SET reserved_bytes=reserved_bytes+1 WHERE owner_kind='team' AND owner_id=$1",team)
        .execute(&pool).await.unwrap_err();
    assert!(upload.as_database_error().unwrap().is_check_violation());
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT count(*) FROM team_join_applications WHERE team_id=$1 AND status='pending'",
            team
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        Some(0)
    );
}
