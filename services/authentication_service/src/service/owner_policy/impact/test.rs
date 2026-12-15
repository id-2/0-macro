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
        impact.check_tier_profiles(&policy, times);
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
    impact.check_tier_profiles(&policy, &[at]);
    assert_eq!(impact.conflicts[0]["plan_tier"], "max");

    rules.push(json!({"id":"agent","level":"type","subject":"agent","access":"paid"}));
    let mut impact = Impact::default();
    let policy = parse_policy(&document(json!(rules))).unwrap();
    impact.check_tier_profiles(&policy, &[at]);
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
    impact.check_tier_profiles(&policy, &[at]);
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
