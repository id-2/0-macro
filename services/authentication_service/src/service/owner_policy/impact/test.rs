use super::*;

fn document(rules: Value) -> Value {
    json!({
        "models": [{"id":"m","family":"f","routes":[{
            "channel":"internal","path":"/v1/chat/completions","provider":"p",
            "actual_model":"m","status":"available"
        }]}],
        "rules": rules
    })
}

fn paid_rules() -> Value {
    json!([
        {"id":"specific-model","level":"plan","subject":"max","model":"m","access":"free"},
        {"id":"internal-family","level":"plan","subject":"max","family":"f","channel":"internal","access":"deny"}
    ])
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn fractional_policy_start_is_checked_at_database_precision(db: sqlx::PgPool) {
    let account = Uuid::now_v7();
    let mut tx = db.begin().await.unwrap();
    sqlx::query("INSERT INTO accounts (id,status) VALUES ($1,'active')")
        .bind(account)
        .execute(&mut *tx)
        .await
        .unwrap();
    let start = head(&mut tx, false).await.unwrap().now
        + chrono::Duration::hours(1)
        + chrono::Duration::nanoseconds(789);
    let policy = document(json!([
        {"id":"one","level":"account","subject":account,
         "limits":[{"period":"day","metric":"requests","value":1}]},
        {"id":"two","level":"account","subject":account,"starts_at":start,
         "limits":[{"period":"day","metric":"requests","value":2}]}
    ]));
    let draft =
        json!({"action":"draft","expected_version":0,"expected_revision":0,"policy":policy});
    let change = preview(&mut tx, &draft).await.unwrap();
    assert_eq!(change.after["publishable"], false);
    assert_eq!(change.after["conflicts"][0]["account_id"], json!(account));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn historical_team_context_belongs_to_the_seated_profile(db: sqlx::PgPool) {
    let mut tx = db.begin().await.unwrap();
    let account = Uuid::now_v7();
    let seated = Uuid::now_v7();
    let other = Uuid::now_v7();
    let team = Uuid::now_v7();
    let start = head(&mut tx, false).await.unwrap().now - chrono::Duration::days(2);
    let at = start + chrono::Duration::days(1);
    sqlx::query("INSERT INTO accounts (id,status,created_at) VALUES ($1,'active',$2)")
        .bind(account)
        .bind(start)
        .execute(&mut *tx)
        .await
        .unwrap();
    for (profile_id, subject, primary) in [("seat", seated, false), ("other", other, true)] {
        sqlx::query(
            "INSERT INTO owner_profile_history
            (user_profile_id,rox_user_id,account_id,is_primary,valid_from)
            VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(profile_id)
        .bind(subject)
        .bind(account)
        .bind(primary)
        .bind(start)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO owner_team_membership_history
        (account_id,user_profile_id,team_id,role,valid_from) VALUES ($1,'seat',$2,'member',$3)",
    )
    .bind(account)
    .bind(team)
    .bind(start)
    .execute(&mut *tx)
    .await
    .unwrap();

    let request = |user_id| {
        parse(&json!({
        "account_id":account,"user_id":user_id,"team_id":team,"channel":"internal","model":"m","at":at
    })).unwrap()
    };
    assert!(
        scenario(&mut tx, &request(seated), 0, None, at)
            .await
            .is_ok()
    );
    assert!(matches!(
        scenario(&mut tx, &request(other), 0, None, at).await,
        Err(ChangeError::Missing)
    ));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn new_catalog_checks_older_limits_until_their_window_resets(db: sqlx::PgPool) {
    let mut tx = db.begin().await.unwrap();
    let original: Stamp = "2030-03-01T00:00:00Z".parse().unwrap();
    let now: Stamp = "2030-03-10T18:00:00Z".parse().unwrap();
    let account = Uuid::now_v7();
    sqlx::query("INSERT INTO accounts (id,status,created_at) VALUES ($1,'active',$2)")
        .bind(account)
        .bind(original - Duration::days(365))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO owner_policy_versions
         (version,revision,published_at,policy,command_id,actor_account_id)
         SELECT n,n,$1::timestamptz-(270-n)*interval '1 day',$2,gen_random_uuid(),$3
         FROM generate_series(1,260) n",
    )
    .bind(original)
    .bind(json!({"models":[],"rules":[]}))
    .bind(account)
    .execute(&mut *tx)
    .await
    .unwrap();
    let rule = |id, value| {
        json!({
            "id":id,"level":"account","subject":account,"family":"f",
            "limits":[
                {"scope":"account","period":"month","metric":"requests","value":value},
                {"scope":"account","period":"5h","metric":"requests","value":value}
            ]
        })
    };
    let original_policy = json!({"models":[],"rules":[rule("one", 1),rule("two", 2)]});
    sqlx::query(
        "INSERT INTO owner_policy_versions
         (version,revision,published_at,policy,command_id,actor_account_id) VALUES
         (261,261,$1,$2,$3,$4),(262,262,$5,$6,$7,$4)",
    )
    .bind(original)
    .bind(&original_policy)
    .bind(Uuid::now_v7())
    .bind(account)
    .bind("2030-03-10T17:00:00Z".parse::<Stamp>().unwrap())
    .bind(json!({"models":[],"rules":[]}))
    .bind(Uuid::now_v7())
    .execute(&mut *tx)
    .await
    .unwrap();

    let before = Policy::default();
    let candidate = parse_policy(&document(json!([]))).unwrap();
    let overlapping = analyze(&mut tx, 262, &before, &candidate, now)
        .await
        .unwrap();
    assert_eq!(overlapping.conflicts[0]["policy_version"], 261);
    assert_eq!(
        overlapping.conflicts[0]["conflict"]["field"]["period"],
        "month"
    );
    assert_eq!(
        overlapping.conflicts[0]["conflict"]["rule_ids"],
        json!(["one", "two"])
    );

    let open_package = analyze(&mut tx, 262, &before, &candidate, now + Duration::hours(4))
        .await
        .unwrap();
    assert_eq!(open_package.conflicts[0]["policy_version"], 261);
    assert_eq!(
        open_package.conflicts[0]["conflict"]["field"]["period"],
        "5h"
    );

    let expired = analyze(
        &mut tx,
        262,
        &before,
        &candidate,
        "2030-03-31T10:00:00Z".parse().unwrap(),
    )
    .await
    .unwrap();
    assert!(expired.conflicts.is_empty());
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn impact_rejects_expansion_beyond_its_work_budget(db: sqlx::PgPool) {
    let mut tx = db.begin().await.unwrap();
    let now = head(&mut tx, false).await.unwrap().now;
    sqlx::query(
        "INSERT INTO accounts (id,status)
        SELECT gen_random_uuid(),'active' FROM generate_series(1, 256)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    let original = document(json!([]));
    let models: Vec<_> = (0..35)
        .map(|i| {
            let mut model = original["models"][0].clone();
            model["id"] = json!(format!("m-{i}"));
            model
        })
        .collect();
    let rules: Vec<_> = (0..35)
        .map(|i| {
            json!({
                "id":format!("r-{i}"),"level":"account","subject":Uuid::now_v7(),
                "access":"free","starts_at":now + chrono::Duration::hours(i + 1)
            })
        })
        .collect();
    let input = json!({"action":"draft","expected_version":0,"expected_revision":0,
        "policy":{"models":models,"rules":rules}});
    assert!(matches!(
        preview(&mut tx, &input).await,
        Err(ChangeError::Invalid)
    ));
}

#[sqlx::test(migrator = "rox_db_migrator::ROX_DB_MIGRATIONS")]
async fn unoccupied_tier_conflict_blocks_publish_without_counting_a_target(db: sqlx::PgPool) {
    let mut tx = db.begin().await.unwrap();
    let owner = Uuid::now_v7();
    let draft = json!({"action":"draft","expected_version":0,"expected_revision":0,
        "policy":document(paid_rules())});
    let previewed = preview(&mut tx, &draft).await.unwrap();
    assert_eq!(previewed.after["publishable"], false);
    assert_eq!(previewed.after["affected_accounts"], 0);
    assert_eq!(previewed.after["affected_channels"], 0);
    assert_eq!(previewed.after["conflicts"][0]["account_id"], Value::Null);
    assert_eq!(previewed.after["conflicts"][0]["plan_tier"], "max");
    assert_eq!(previewed.after["conflicts"][0]["channel"], "internal");
    let policies = [Policy::default(), parse_policy(&draft["policy"]).unwrap()];
    let mut legacy_hash = Sha256::new();
    legacy_hash.update(serde_json::to_vec(&policies).unwrap());
    legacy_hash.update(b"[]");
    assert_eq!(
        previewed.after["impact_hash"],
        format!("{:x}", legacy_hash.finalize())
    );

    execute(&mut tx, owner, Uuid::now_v7(), &draft)
        .await
        .unwrap();
    let publish = json!({"action":"publish","expected_version":0,"expected_revision":1});
    assert!(matches!(
        execute(&mut tx, owner, Uuid::now_v7(), &publish).await,
        Err(ChangeError::Conflict)
    ));
    assert_eq!(read(&mut tx, json!({})).await.unwrap()["version"], 0);
}

#[test]
fn tier_conflict_requires_an_exposed_winning_overlap_at_a_checkpoint() {
    let start: Stamp = "2026-03-01T10:00:00Z".parse().unwrap();
    let future: Stamp = "2026-04-01T10:00:00Z".parse().unwrap();
    let conflicts = |rules: Value, times: &[Stamp]| {
        let policy = parse_policy(&document(rules)).unwrap();
        let mut impact = Impact::default();
        impact.check_tier_profiles(&policy, times, None);
        impact.conflicts
    };
    let mut rules = paid_rules();
    rules[1]["starts_at"] = json!(future);
    assert!(conflicts(rules.clone(), &[start]).is_empty());
    assert_eq!(
        conflicts(rules.clone(), &[start, future])[0]["conflict"]["rule_ids"],
        json!(["internal-family", "specific-model"])
    );
    rules[0]["ends_at"] = json!(future);
    assert!(conflicts(rules.clone(), &[start, future]).is_empty());
    rules[0]["ends_at"] = Value::Null;
    rules[1]["priority"] = json!(1);
    assert!(conflicts(rules.clone(), &[start, future]).is_empty());
    rules[1]["priority"] = json!(0);
    rules[1]["channel"] = json!("external");
    assert!(conflicts(rules, &[start, future]).is_empty());
}

#[test]
fn higher_level_type_rule_must_cover_both_profiles_to_hide_tier_conflict() {
    let at = "2026-03-01T10:00:00Z".parse().unwrap();
    let mut rules = paid_rules();
    let rules = rules.as_array_mut().unwrap();
    rules.push(json!({"id":"person","level":"type","subject":"person","access":"paid"}));
    let mut impact = Impact::default();
    let policy = parse_policy(&document(json!(rules))).unwrap();
    impact.check_tier_profiles(&policy, &[at], None);
    assert_eq!(impact.conflicts[0]["plan_tier"], "max");

    rules.push(json!({"id":"agent","level":"type","subject":"agent","access":"paid"}));
    let mut impact = Impact::default();
    let policy = parse_policy(&document(json!(rules))).unwrap();
    impact.check_tier_profiles(&policy, &[at], None);
    assert!(impact.conflicts.is_empty());
}

#[test]
fn unoccupied_tier_conflict_can_require_a_collaboration_context() {
    let at = "2026-03-01T10:00:00Z".parse().unwrap();
    let team = Uuid::from_u128(42);
    let policy = parse_policy(&document(json!([
        {"id":"generic","level":"plan","subject":"business","channel":"internal",
            "limits":[{"scope":"workspace","period":"day","metric":"requests","value":20}]},
        {"id":"specific","level":"plan","subject":"business","channel":"internal",
            "limits":[{"scope":"workspace","id":team,"period":"day","metric":"requests","value":10}]}
    ])))
    .unwrap();
    let mut impact = Impact::default();
    impact.check_tier_profiles(&policy, &[at], None);
    assert_eq!(impact.conflicts[0]["plan_tier"], "business");
    assert_eq!(
        impact.conflicts[0]["conflict"]["field"]["scope"],
        "workspace"
    );
    assert_eq!(
        impact.conflicts[0]["conflict"]["rule_ids"],
        json!(["generic", "specific"])
    );
}
